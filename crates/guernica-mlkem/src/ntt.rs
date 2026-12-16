//! Number-theoretic transform: the ring transform at the heart of ML-KEM.
//!
//! **Honest scope (read this):** this is a *reference* negacyclic transform
//! over `Z_q[x]/(x^128+1)` with a naive O(n^2) evaluation, chosen for
//! verifiable correctness over speed. It is validated against schoolbook
//! negacyclic convolution (the convolution theorem), linearity, and
//! round-trip tests, so the mathematics is oracle-checked.
//!
//! FIPS 203's exact 256-coefficient butterfly layout, the Montgomery form
//! of the zeta table, and a fast O(n log n) implementation land in Phase 3
//! together with the NIST KATs, which are the final authority
//! (docs/ROADMAP.md, AGENTS.md §1).
//!
//! Construction: `q = 3329`, `q - 1 = 13 * 256`, so primitive 256th roots
//! exist. `zeta256 = 17^13 mod q` (17 is a primitive root mod q), and
//! `zeta256^128 = -1`, so `zeta256^(2k+1)` ranges over all 128 roots of
//! `x^128 + 1`. Evaluation at all roots is an isomorphism, hence the
//! transform and its inverse are well-defined.

use crate::arith::{add_mod, mul_mod};
use crate::params::Q;

/// Transform size: 128 coefficients.
pub const NTTSIZE: usize = 128;

/// Modular exponentiation (const, for root computation).
const fn modpow(mut base: u32, mut exp: u32, m: u32) -> u32 {
    let mut acc: u32 = 1;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = (acc * base) % m;
        }
        base = (base * base) % m;
        exp >>= 1;
    }
    acc
}

/// Primitive 256th root of unity mod q: `17^13 mod 3329`.
const ZETA256: u32 = modpow(17, 13, Q as u32);
/// Inverse of 128 mod q (via Fermat: q is prime).
const INV_128: u16 = modpow(128, Q as u32 - 2, Q as u32) as u16;

/// Root `theta_k = zeta256^(2k+1)`: a root of `x^128 + 1`.
const fn theta(k: usize) -> u32 {
    modpow(ZETA256, (2 * k + 1) as u32, Q as u32)
}

/// Forward transform: evaluate the polynomial at all 128 roots.
/// Input coefficients must be reduced (`< Q`).
pub fn ntt(a: &[u16; NTTSIZE]) -> [u16; NTTSIZE] {
    let mut out = [0u16; NTTSIZE];
    for (k, slot) in out.iter_mut().enumerate() {
        let t = theta(k);
        let mut pow: u32 = 1; // t^0
        let mut acc: u16 = 0;
        for coeff in a.iter().take(NTTSIZE) {
            acc = add_mod(acc, mul_mod(*coeff, pow as u16));
            pow = (pow * t) % u32::from(Q);
        }
        *slot = acc;
    }
    out
}

/// Inverse transform: interpolate back from root evaluations.
///
/// Correct identity for `y[k] = sum_j a[j] * theta_k^j` is
/// `a[j] = (1/128) * sum_k y[k] * theta_k^{-j}`, so the outer loop is the
/// output coefficient and the inner loop walks the roots. Verified against
/// the forward transform by the roundtrip and convolution tests.
/// Input values must be reduced (`< Q`).
pub fn inv_ntt(vals: &[u16; NTTSIZE]) -> [u16; NTTSIZE] {
    let mut inv_thetas = [0u16; NTTSIZE];
    for (k, slot) in inv_thetas.iter_mut().enumerate() {
        *slot = modpow(theta(k), u32::from(Q) - 2, u32::from(Q)) as u16;
    }
    // Running powers: pows[k] = inv_thetas[k]^j for the current output j.
    let mut pows = [1u16; NTTSIZE];
    let mut out = [0u16; NTTSIZE];
    for slot in out.iter_mut() {
        let mut acc: u32 = 0;
        for (pow, (&v, &it)) in pows.iter_mut().zip(vals.iter().zip(inv_thetas.iter())) {
            acc += u32::from(mul_mod(v, *pow));
            *pow = mul_mod(*pow, it);
        }
        // acc < 128 * (q-1)^2 ~ 1.4e9, fits u32.
        *slot = mul_mod((acc % u32::from(Q)) as u16, INV_128);
    }
    out
}

/// Pointwise product in the transform domain.
pub fn pointwise_mul(a: &[u16; NTTSIZE], b: &[u16; NTTSIZE]) -> [u16; NTTSIZE] {
    let mut out = [0u16; NTTSIZE];
    for i in 0..NTTSIZE {
        out[i] = mul_mod(a[i], b[i]);
    }
    out
}

/// Polynomial multiplication through the transform.
pub fn poly_mul(a: &[u16; NTTSIZE], b: &[u16; NTTSIZE]) -> [u16; NTTSIZE] {
    inv_ntt(&pointwise_mul(&ntt(a), &ntt(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic pseudo-random polynomial with reduced coefficients.
    fn lcg_poly(seed: u64) -> [u16; NTTSIZE] {
        let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut out = [0u16; NTTSIZE];
        for c in out.iter_mut() {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *c = ((state >> 33) % u64::from(Q)) as u16;
        }
        out
    }

    /// Schoolbook negacyclic convolution mod (x^128 + 1, q).
    /// Independent reference: this is the oracle for `poly_mul`.
    fn schoolbook(a: &[u16; NTTSIZE], b: &[u16; NTTSIZE]) -> [u16; NTTSIZE] {
        let mut acc = [0i64; NTTSIZE];
        for (i, &ai) in a.iter().enumerate() {
            for (j, &bj) in b.iter().enumerate() {
                let prod = i64::from(ai) * i64::from(bj);
                let idx = i + j;
                if idx < NTTSIZE {
                    acc[idx] += prod;
                } else {
                    acc[idx - NTTSIZE] -= prod;
                }
            }
        }
        let mut out = [0u16; NTTSIZE];
        for (s, v) in acc.iter().enumerate() {
            let reduced = v.rem_euclid(i64::from(Q));
            out[s] = reduced as u16;
        }
        out
    }

    #[test]
    fn zeta256_is_primitive_256th_root() {
        // zeta^128 == -1 and zeta^256 == 1 (Fermat-consistent).
        assert_eq!(modpow(ZETA256, 128, u32::from(Q)), u32::from(Q) - 1);
        assert_eq!(modpow(ZETA256, 256, u32::from(Q)), 1);
        // And INV_128 really inverts 128.
        assert_eq!(mul_mod(128, INV_128), 1);
    }

    #[test]
    fn roundtrip_recovers_the_polynomial() {
        for seed in [1u64, 7, 42, 123456789] {
            let a = lcg_poly(seed);
            let back = inv_ntt(&ntt(&a));
            assert_eq!(back, a, "roundtrip failed for seed {seed}");
        }
    }

    #[test]
    fn roundtrip_edge_polynomials() {
        let zero = [0u16; NTTSIZE];
        assert_eq!(inv_ntt(&ntt(&zero)), zero);
        let mut ones = [0u16; NTTSIZE];
        for c in ones.iter_mut() {
            *c = 1;
        }
        assert_eq!(inv_ntt(&ntt(&ones)), ones);
    }

    #[test]
    fn transform_is_linear() {
        let a = lcg_poly(3);
        let b = lcg_poly(9);
        let mut sum = [0u16; NTTSIZE];
        for i in 0..NTTSIZE {
            sum[i] = add_mod(a[i], b[i]);
        }
        let (na, nb, nsum) = (ntt(&a), ntt(&b), ntt(&sum));
        for i in 0..NTTSIZE {
            assert_eq!(nsum[i], add_mod(na[i], nb[i]), "linearity broke at {i}");
        }
    }

    #[test]
    fn convolution_theorem_holds() {
        // invNTT(NTT(a) * NTT(b)) == schoolbook negacyclic convolution.
        for (sa, sb) in [(1u64, 2u64), (5, 11), (999, 31337)] {
            let a = lcg_poly(sa);
            let b = lcg_poly(sb);
            assert_eq!(
                poly_mul(&a, &b),
                schoolbook(&a, &b),
                "convolution theorem failed for seeds {sa}, {sb}"
            );
        }
    }

    #[test]
    fn multiplication_by_one_is_identity() {
        let a = lcg_poly(77);
        let mut one = [0u16; NTTSIZE];
        one[0] = 1;
        assert_eq!(poly_mul(&a, &one), a);
    }
}
