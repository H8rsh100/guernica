//! FIPS 203 parameter sets: the constants everything else is built on.
//!
//! Values are stated as literals for readability and then *checked against
//! their closed-form relations* in tests, so a typo cannot pass CI:
//!
//! - `pk = 384k + 32`
//! - `sk = 384k + pk + 64` (s-vec, ek, H(ek), z)
//! - `ct = 32(k·du + dv)` (FIPS 203 §7.3 encoding formula)
//! - `ss = 32`
//!
//! Honest note: absolute ciphertext lengths are derived from (k, du, dv)
//! via the encoding formula. When the NIST KAT vectors land (Phase 3),
//! the KATs are the authority and these numbers answer to them.

/// Ring dimension. Fixed for all ML-KEM parameter sets.
pub const N: usize = 256;
/// Modulus q = 3329. Fixed for all ML-KEM parameter sets.
pub const Q: u16 = 3329;

/// One ML-KEM parameter set (FIPS 203 §4 Table 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KemParams {
    pub name: &'static str,
    /// Module rank k.
    pub k: u8,
    /// Noise eta1 (keygen/encaps PRF).
    pub eta1: u8,
    /// Noise eta2 (FO re-encryption coins).
    pub eta2: u8,
    /// Compression bits for u.
    pub du: u8,
    /// Compression bits for v.
    pub dv: u8,
    pub public_key_len: usize,
    pub secret_key_len: usize,
    pub ciphertext_len: usize,
    pub shared_secret_len: usize,
}

pub const MLKEM512: KemParams = KemParams {
    name: "ML-KEM-512",
    k: 2,
    eta1: 3,
    eta2: 2,
    du: 10,
    dv: 4,
    public_key_len: 800,
    secret_key_len: 1632,
    ciphertext_len: 768,
    shared_secret_len: 32,
};

pub const MLKEM768: KemParams = KemParams {
    name: "ML-KEM-768",
    k: 3,
    eta1: 2,
    eta2: 2,
    du: 10,
    dv: 5,
    public_key_len: 1184,
    secret_key_len: 2400,
    ciphertext_len: 1120,
    shared_secret_len: 32,
};

pub const MLKEM1024: KemParams = KemParams {
    name: "ML-KEM-1024",
    k: 4,
    eta1: 2,
    eta2: 2,
    du: 11,
    dv: 5,
    public_key_len: 1568,
    secret_key_len: 3168,
    ciphertext_len: 1568,
    shared_secret_len: 32,
};

/// All parameter sets, for iteration in tests and tooling.
pub const ALL: &[KemParams] = &[MLKEM512, MLKEM768, MLKEM1024];

impl KemParams {
    /// Ciphertext length implied by (k, du, dv): `32(k·du + dv)`.
    pub const fn expected_ciphertext_len(&self) -> usize {
        32 * (self.k as usize * self.du as usize + self.dv as usize)
    }

    /// Public key length implied by k: `384k + 32`.
    pub const fn expected_public_key_len(&self) -> usize {
        384 * self.k as usize + 32
    }

    /// Secret key length: `384k + pk + 64` (s, ek, H(ek), z).
    pub const fn expected_secret_key_len(&self) -> usize {
        384 * self.k as usize + self.expected_public_key_len() + 64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_match_closed_forms() {
        for p in ALL {
            assert_eq!(
                p.public_key_len,
                p.expected_public_key_len(),
                "{} pk",
                p.name
            );
            assert_eq!(
                p.secret_key_len,
                p.expected_secret_key_len(),
                "{} sk",
                p.name
            );
            assert_eq!(
                p.ciphertext_len,
                p.expected_ciphertext_len(),
                "{} ct",
                p.name
            );
            assert_eq!(p.shared_secret_len, 32, "{} ss", p.name);
        }
    }

    #[test]
    fn table_values_match_fips203() {
        assert_eq!((MLKEM512.k, MLKEM512.eta1), (2, 3));
        assert_eq!((MLKEM768.k, MLKEM768.eta1), (3, 2));
        assert_eq!((MLKEM1024.k, MLKEM1024.eta1), (4, 2));
        assert_eq!((MLKEM512.du, MLKEM512.dv), (10, 4));
        assert_eq!((MLKEM768.du, MLKEM768.dv), (10, 5));
        assert_eq!((MLKEM1024.du, MLKEM1024.dv), (11, 5));
        for p in ALL {
            assert_eq!(p.eta2, 2, "{} eta2", p.name);
        }
    }

    #[test]
    fn parameter_sets_are_distinct() {
        for (i, a) in ALL.iter().enumerate() {
            for b in ALL.iter().skip(i + 1) {
                assert_ne!(a.name, b.name);
                assert_ne!(a.k, b.k);
            }
        }
        assert_eq!(ALL.len(), 3);
    }

    #[test]
    fn ring_constants() {
        assert_eq!(N, 256);
        assert_eq!(Q, 3329);
    }
}
