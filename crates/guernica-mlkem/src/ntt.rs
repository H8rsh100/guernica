//! Number-theoretic transform: FIPS 203 Algorithms 9, 10, 11 and 12.
//!
//! ML-KEM multiplies in `R_q = Z_q[x]/(x^256+1)`. Because `q - 1 = 2^8 * 13`,
//! `Z_q` has a primitive 256th root of unity (`zeta = 17`) but no primitive
//! 512th root, so `x^256 + 1` splits into **128 quadratic factors**, not 256
//! linear ones. The transform is therefore partial: it produces 128 pairs of
//! coefficients, each a degree-1 polynomial modulo `x^2 - gamma_i`, stored in
//! one 256-entry array (`g[2i]`, `g[2i+1]` per FIPS 203 §2.4.4 eq. 2.7).
//!
//! Consequences, stated rather than discovered later:
//!
//! - 7 butterfly layers (128 down to 2), not 8.
//! - Domain multiplication is **not** pointwise: `multiply_ntts` runs
//!   `base_case_multiply` over each pair (Algorithms 11 and 12).
//! - Twiddles are indexed `zeta^BitRev7(i)`, so no explicit bit-reversal
//!   permutation of the array is needed.
//!
//! **Verification stance (AGENTS.md §3):** four independent oracles, none of
//! them this file's own logic.
//!
//! 1. The 128-entry zeta table is checked value-by-value against FIPS 203
//!    Appendix A, transcribed from the NIST PDF.
//! 2. `inv_ntt(ntt(f)) == f` over deterministic pseudo-random inputs.
//! 3. `inv_ntt(multiply_ntts(ntt(a), ntt(b)))` equals a schoolbook
//!    negacyclic convolution written from the ring definition.
//! 4. An independent Python implementation of the same four algorithms
//!    supplies a full 256-coefficient known-answer vector.
//!
//! Honest scope: the NIST ML-KEM KAT vectors (the final authority) are not
//! wired in yet, so this is spec-conformance, not KAT conformance. Phase 3
//! still owes those (docs/ROADMAP.md).

use crate::arith::{add_mod, mul_mod, sub_mod};
use crate::params::{N, Q};

/// `zeta = 17`, a primitive 256th root of unity mod `q` (FIPS 203 §4.3).
const ZETA: u16 = 17;
/// `128^-1 mod q = 3303`, the closing scale of Algorithm 10 line 14.
const INV_128: u16 = 3303;

/// Reverse the low 7 bits of `i` (`BitRev7`).
const fn bitrev7(mut i: u32) -> u32 {
    let mut out = 0u32;
    let mut bit = 0;
    while bit < 7 {
        out = (out << 1) | (i & 1);
        i >>= 1;
        bit += 1;
    }
    out
}

/// Modular exponentiation (const, so the tables are built at compile time).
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

/// `ZETAS[i] = zeta^BitRev7(i) mod q`, the twiddles of Algorithms 9 and 10.
/// FIPS 203 Appendix A lists all 128 of these; the test compares against that
/// list, so a wrong exponent here cannot pass CI.
const ZETAS: [u16; 128] = {
    let mut t = [0u16; 128];
    let mut i = 0;
    while i < 128 {
        t[i] = modpow(ZETA as u32, bitrev7(i as u32), Q as u32) as u16;
        i += 1;
    }
    t
};

/// `GAMMAS[i] = zeta^(2*BitRev7(i) + 1) mod q`, the 128 quadratic factors
/// `x^2 - GAMMAS[i]` of `x^256 + 1`, used only by `multiply_ntts`.
const GAMMAS: [u16; 128] = {
    let mut t = [0u16; 128];
    let mut i = 0;
    while i < 128 {
        t[i] = modpow(ZETA as u32, 2 * bitrev7(i as u32) + 1, Q as u32) as u16;
        i += 1;
    }
    t
};

/// FIPS 203 Algorithm 9: `NTT(f)`.
///
/// Cooley-Tukey butterflies over 7 layers, computing in place on a copy.
/// Input and output are both 256-entry arrays; the output is an element of
/// `T_q`, whose 128 pairs are stored as `out[2i], out[2i+1]`.
/// Coefficients must already be reduced (`< Q`).
pub fn ntt(f: &[u16; N]) -> [u16; N] {
    let mut out = *f;
    let mut i = 1usize;
    let mut len = 128usize;
    while len >= 2 {
        let mut start = 0usize;
        while start < N {
            let zeta = ZETAS[i];
            i += 1;
            for j in start..start + len {
                let t = mul_mod(zeta, out[j + len]);
                out[j + len] = sub_mod(out[j], t);
                out[j] = add_mod(out[j], t);
            }
            start += 2 * len;
        }
        len /= 2;
    }
    out
}

/// FIPS 203 Algorithm 10: `NTT^-1(f_hat)`.
///
/// Gentleman-Sande butterflies in the opposite layer order, then one final
/// scale by `3303 = 128^-1 mod q`. Each of the 7 layers doubles every
/// coefficient, which is exactly what that scale undoes.
pub fn inv_ntt(f_hat: &[u16; N]) -> [u16; N] {
    let mut out = *f_hat;
    let mut i = 127usize;
    let mut len = 2usize;
    while len <= 128 {
        let mut start = 0usize;
        while start < N {
            let zeta = ZETAS[i];
            i -= 1;
            for j in start..start + len {
                let t = out[j];
                out[j] = add_mod(t, out[j + len]);
                out[j + len] = mul_mod(zeta, sub_mod(out[j + len], t));
            }
            start += 2 * len;
        }
        len *= 2;
    }
    for c in out.iter_mut() {
        *c = mul_mod(*c, INV_128);
    }
    out
}

/// FIPS 203 Algorithm 12: `BaseCaseMultiply(a0, a1, b0, b1, gamma)`.
///
/// Multiplies two degree-1 polynomials modulo `x^2 - gamma`:
/// `(a0 + a1 x)(b0 + b1 x) = (a0 b0 + a1 b1 gamma) + (a0 b1 + a1 b0) x`.
fn base_case_multiply(a0: u16, a1: u16, b0: u16, b1: u16, gamma: u16) -> (u16, u16) {
    let c0 = add_mod(mul_mod(a0, b0), mul_mod(mul_mod(a1, b1), gamma));
    let c1 = add_mod(mul_mod(a0, b1), mul_mod(a1, b0));
    (c0, c1)
}

/// FIPS 203 Algorithm 11: `MultiplyNTTs(f_hat, g_hat)`.
///
/// Not pointwise: each of the 128 pairs lives in its own quadratic factor,
/// so each pair needs `base_case_multiply` with that factor's `gamma`.
pub fn multiply_ntts(f: &[u16; N], g: &[u16; N]) -> [u16; N] {
    let mut out = [0u16; N];
    for i in 0..128 {
        let (c0, c1) =
            base_case_multiply(f[2 * i], f[2 * i + 1], g[2 * i], g[2 * i + 1], GAMMAS[i]);
        out[2 * i] = c0;
        out[2 * i + 1] = c1;
    }
    out
}

/// Polynomial multiplication through the transform: `NTT^-1(NTT(a) * NTT(b))`.
pub fn poly_mul(a: &[u16; N], b: &[u16; N]) -> [u16; N] {
    inv_ntt(&multiply_ntts(&ntt(a), &ntt(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic pseudo-random polynomial with reduced coefficients.
    fn lcg_poly(seed: u64) -> [u16; N] {
        let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut out = [0u16; N];
        for c in out.iter_mut() {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *c = ((state >> 33) % u64::from(Q)) as u16;
        }
        out
    }

    /// Schoolbook negacyclic convolution mod (x^256 + 1, q).
    /// Independent reference: this is the oracle for `poly_mul`.
    fn schoolbook(a: &[u16; N], b: &[u16; N]) -> [u16; N] {
        let mut acc = [0i64; N];
        for (i, &ai) in a.iter().enumerate() {
            for (j, &bj) in b.iter().enumerate() {
                let prod = i64::from(ai) * i64::from(bj);
                let idx = i + j;
                if idx < N {
                    acc[idx] += prod;
                } else {
                    acc[idx - N] -= prod;
                }
            }
        }
        let mut out = [0u16; N];
        for (s, v) in acc.iter().enumerate() {
            out[s] = v.rem_euclid(i64::from(Q)) as u16;
        }
        out
    }

    /// The 128 values of `zeta^BitRev7(i) mod q` for `i` in 0..128, copied
    /// from FIPS 203 Appendix A in the NIST PDF. This is the standard's own
    /// precomputed table, so it checks both the exponent and the bit
    /// reversal, not just internal consistency.
    const APPENDIX_A: [u16; 128] = [
        1, 1729, 2580, 3289, 2642, 630, 1897, 848, 1062, 1919, 193, 797, 2786, 3260, 569, 1746,
        296, 2447, 1339, 1476, 3046, 56, 2240, 1333, 1426, 2094, 535, 2882, 2393, 2879, 1974, 821,
        289, 331, 3253, 1756, 1197, 2304, 2277, 2055, 650, 1977, 2513, 632, 2865, 33, 1320, 1915,
        2319, 1435, 807, 452, 1438, 2868, 1534, 2402, 2647, 2617, 1481, 648, 2474, 3110, 1227, 910,
        17, 2761, 583, 2649, 1637, 723, 2288, 1100, 1409, 2662, 3281, 233, 756, 2156, 3015, 3050,
        1703, 1651, 2789, 1789, 1847, 952, 1461, 2687, 939, 2308, 2437, 2388, 733, 2337, 268, 641,
        1584, 2298, 2037, 3220, 375, 2549, 2090, 1645, 1063, 319, 2773, 757, 2099, 561, 2466, 2594,
        2804, 1092, 403, 1026, 1143, 2150, 2775, 886, 1722, 1212, 1874, 1029, 2110, 2935, 885,
        2154,
    ];

    /// KAT input: `f[i] = little_endian(SHAKE256("guernica ntt kat"))[i] mod q`.
    /// Derived with this crate's SHAKE (which has its own OpenSSL KATs), so the
    /// input is reproducible by the independent Python oracle.
    fn kat_input() -> [u16; N] {
        let stream = crate::shake::shake256(b"guernica ntt kat", 2 * N);
        let mut out = [0u16; N];
        for (i, c) in out.iter_mut().enumerate() {
            *c = (u16::from_le_bytes([stream[2 * i], stream[2 * i + 1]])) % Q;
        }
        out
    }

    /// Expected `NTT(f)` for `kat_input()`, from the independent Python
    /// implementation of Algorithm 9.
    const NTT_KAT_OUTPUT: [u16; N] = [
        1569, 3102, 2950, 137, 782, 593, 750, 1599, 3022, 337, 877, 806, 2679, 653, 2732, 562, 740,
        2617, 2740, 2283, 2905, 1006, 1846, 699, 2743, 2960, 2614, 2522, 340, 880, 2395, 975, 2465,
        3045, 869, 889, 701, 557, 274, 1095, 3256, 20, 1353, 2917, 119, 314, 3065, 1075, 1125,
        1576, 1975, 1853, 3007, 1202, 1597, 2154, 1658, 2299, 2382, 2303, 1715, 1770, 1320, 171,
        3074, 2193, 1815, 315, 3181, 1113, 2547, 2416, 3170, 375, 3009, 430, 1529, 1406, 436, 3213,
        926, 1898, 3113, 2940, 1256, 1161, 2838, 3036, 68, 2485, 2238, 370, 1059, 2050, 884, 3311,
        2614, 3197, 2441, 107, 1271, 436, 57, 1722, 1683, 1733, 1966, 170, 2993, 1606, 2534, 1048,
        113, 990, 596, 887, 2789, 826, 1944, 2863, 657, 3298, 2606, 1825, 1537, 1238, 1729, 2831,
        945, 2741, 346, 412, 1336, 2082, 286, 512, 2243, 1723, 2164, 2561, 2621, 2226, 1698, 2641,
        473, 1789, 853, 1501, 2766, 420, 2401, 2245, 1406, 1381, 1990, 2486, 852, 2340, 1901, 264,
        2876, 3220, 1370, 249, 2929, 12, 1582, 685, 1377, 1853, 561, 101, 2706, 412, 1577, 2797,
        2644, 1573, 2729, 2541, 1905, 2020, 1458, 2456, 3189, 2395, 2054, 1323, 2746, 2052, 2936,
        2676, 1062, 1768, 422, 1321, 253, 583, 3241, 1375, 42, 2129, 925, 183, 1926, 1747, 3203,
        325, 318, 3087, 1305, 2510, 879, 3051, 424, 3140, 2397, 2593, 1791, 1259, 2419, 1212, 2247,
        2211, 802, 2144, 461, 2307, 962, 2743, 1512, 2611, 36, 2165, 2455, 3187, 2706, 2021, 2519,
        784, 2574, 2418, 797, 789, 1937, 112, 1617, 28, 2049, 1021, 2218, 5, 2799, 2030, 52, 2712,
    ];

    /// Expected `NTT^-1(NTT(f) * NTT(g))`, i.e. the schoolbook product of
    /// `kat_input()` and `SHAKE256("guernica ntt kat g")`, from the
    /// independent Python implementation of Algorithms 10 and 11.
    const PRODUCT_KAT_OUTPUT: [u16; N] = [
        2713, 2959, 3008, 485, 982, 3255, 1631, 3103, 3094, 1140, 447, 2830, 2417, 1116, 2196,
        2161, 193, 3107, 41, 250, 3102, 2500, 2312, 653, 3200, 1092, 2398, 791, 1057, 432, 1359,
        109, 2928, 809, 2871, 2121, 1279, 1179, 1753, 3186, 1416, 3207, 1867, 1627, 2562, 2937, 97,
        849, 288, 2463, 1138, 143, 2080, 2458, 1428, 1011, 2793, 1846, 249, 3117, 1671, 2395, 2987,
        1918, 2287, 2955, 1156, 2859, 1887, 1682, 2270, 362, 2096, 1901, 733, 852, 1756, 541, 2560,
        2583, 1511, 1137, 1500, 1504, 1, 587, 1997, 1057, 1005, 271, 1664, 1981, 2793, 2816, 2678,
        656, 1894, 3037, 247, 1215, 2674, 2432, 1308, 63, 712, 2154, 3008, 1935, 1593, 3007, 538,
        1478, 919, 2788, 550, 1153, 1070, 2113, 1161, 2331, 2872, 574, 1945, 1725, 1563, 3250,
        3321, 633, 803, 576, 2805, 2588, 937, 1448, 464, 411, 216, 709, 317, 1746, 3243, 2649, 739,
        2942, 1619, 2826, 2493, 693, 3012, 528, 2001, 1681, 3187, 2929, 3029, 1982, 121, 2595,
        1270, 2211, 2832, 2195, 170, 402, 1829, 1060, 1357, 2407, 1202, 986, 3057, 1047, 1766,
        1767, 520, 2350, 1178, 1633, 862, 627, 894, 1901, 1338, 593, 786, 3260, 2306, 2005, 2512,
        2554, 2440, 2644, 2738, 1127, 2883, 1139, 353, 2796, 869, 2252, 390, 1245, 1225, 1800,
        1379, 1371, 1403, 2185, 234, 427, 821, 81, 323, 3211, 504, 2336, 2471, 1050, 897, 2, 1867,
        3270, 2335, 2865, 1263, 699, 2063, 2743, 1655, 3259, 467, 1287, 3316, 2164, 2923, 148,
        2958, 3014, 383, 947, 1772, 1172, 2409, 2648, 3008, 1107, 182, 1626, 2570, 2489, 2441,
        2975, 1285, 878, 1071, 2449,
    ];

    #[test]
    fn zeta_table_matches_fips203_appendix_a() {
        // All 128 values, not a sample: the standard's own precomputed
        // table is the authority for both the exponent and BitRev7.
        assert_eq!(ZETAS, APPENDIX_A, "zeta table diverged from Appendix A");
    }

    #[test]
    fn zeta_is_primitive_256th_root_and_scale_is_correct() {
        // zeta^128 == -1 and zeta^256 == 1 (Fermat-consistent).
        assert_eq!(modpow(ZETA as u32, 128, u32::from(Q)), u32::from(Q) - 1);
        assert_eq!(modpow(ZETA as u32, 256, u32::from(Q)), 1);
        // The closing scale of Algorithm 10 really inverts 128.
        assert_eq!(mul_mod(128, INV_128), 1);
        // And every zeta is a unit below q.
        assert!(ZETAS.iter().all(|&z| z < Q));
        assert!(GAMMAS.iter().all(|&g| g < Q));
    }

    #[test]
    fn gammas_are_the_odd_powers_of_zeta() {
        // x^256 + 1 = prod_i (x^2 - gamma_i) requires the gammas to be
        // exactly the 128 odd powers of zeta (squaring the 512th roots of
        // -1 lands on the primitive 256th roots of unity).
        let mut got: Vec<u16> = GAMMAS.to_vec();
        let mut want: Vec<u16> = (1..256u32)
            .step_by(2)
            .map(|k| modpow(ZETA as u32, k, Q as u32) as u16)
            .collect();
        got.sort_unstable();
        want.sort_unstable();
        assert_eq!(got, want, "gamma set is not the odd powers of zeta");
    }

    #[test]
    fn ntt_matches_independent_python_oracle() {
        let f = kat_input();
        assert_eq!(ntt(&f), NTT_KAT_OUTPUT, "Algorithm 9 KAT");
    }

    #[test]
    fn ntt_inverse_matches_independent_python_oracle() {
        // The oracle computed NTT^-1(NTT(f)) directly; it equals the input,
        // which is also what the roundtrip property demands.
        let f = kat_input();
        assert_eq!(inv_ntt(&ntt(&f)), f, "Algorithm 10 KAT");
    }

    #[test]
    fn product_matches_independent_python_oracle() {
        let f = kat_input();
        let mut g_stream = crate::shake::shake256(b"guernica ntt kat g", 2 * N);
        g_stream.truncate(2 * N);
        let mut g = [0u16; N];
        for (i, c) in g.iter_mut().enumerate() {
            *c = (u16::from_le_bytes([g_stream[2 * i], g_stream[2 * i + 1]])) % Q;
        }
        assert_eq!(poly_mul(&f, &g), PRODUCT_KAT_OUTPUT, "Algorithms 10+11 KAT");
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
        let zero = [0u16; N];
        assert_eq!(inv_ntt(&ntt(&zero)), zero);
        let mut ones = [0u16; N];
        for c in ones.iter_mut() {
            *c = 1;
        }
        assert_eq!(inv_ntt(&ntt(&ones)), ones);
        // A delta at the top degree exercises the negacyclic wrap.
        let mut delta = [0u16; N];
        delta[N - 1] = 1234;
        assert_eq!(inv_ntt(&ntt(&delta)), delta);
    }

    #[test]
    fn transform_is_linear() {
        let a = lcg_poly(3);
        let b = lcg_poly(9);
        let mut sum = [0u16; N];
        for i in 0..N {
            sum[i] = add_mod(a[i], b[i]);
        }
        let (na, nb, nsum) = (ntt(&a), ntt(&b), ntt(&sum));
        for i in 0..N {
            assert_eq!(nsum[i], add_mod(na[i], nb[i]), "linearity broke at {i}");
        }
    }

    #[test]
    fn convolution_theorem_holds() {
        // invNTT(multiplyNTTs(NTT(a), NTT(b))) == schoolbook negacyclic
        // convolution mod (x^256 + 1). This is the oracle that would catch
        // a wrong gamma table or a wrong twiddle pairing.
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
        let mut one = [0u16; N];
        one[0] = 1;
        assert_eq!(poly_mul(&a, &one), a);
    }

    #[test]
    fn domain_multiplication_is_not_pointwise() {
        // Guards the whole reason `multiply_ntts` exists: multiplying the
        // 256 entries pairwise is *not* the ring product, because each pair
        // lives in a different quadratic factor. If someone "simplifies"
        // Algorithm 11 into a pointwise product, this test fails.
        let a = lcg_poly(13);
        let b = lcg_poly(29);
        let (na, nb) = (ntt(&a), ntt(&b));
        let mut pointwise = [0u16; N];
        for i in 0..N {
            pointwise[i] = mul_mod(na[i], nb[i]);
        }
        assert_ne!(
            inv_ntt(&pointwise),
            schoolbook(&a, &b),
            "pointwise multiply unexpectedly matched the ring product"
        );
        assert_eq!(
            inv_ntt(&multiply_ntts(&na, &nb)),
            schoolbook(&a, &b),
            "base case multiply must give the ring product"
        );
    }
}
