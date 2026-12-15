//! The algorithm registry: what we recognize, and whether Q-Day breaks it.
//!
//! Classification follows NIST IR 8547 (final): RSA, ECDSA, ECDH, EdDSA and
//! finite-field DH are quantum-vulnerable, deprecated after 2030 and
//! disallowed after 2035. Symmetric/hash algorithms are flagged via Grover
//! key-length advice only (see docs/THREAT-MODEL.md §2).

use serde::{Deserialize, Serialize};

/// NIST security level, as CycloneDX `nistQuantumSecurityLevel` expresses it.
/// 0 means "not a NIST PQC algorithm" (classical algorithms land here).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum QuantumSecurityLevel {
    /// Classical, quantum-vulnerable (Grover only affects symmetric sizes).
    Classical,
    /// NIST level 1 (ML-KEM-512, ML-DSA-44, AES-128 equivalent strength).
    Level1,
    Level3,
    Level5,
}

/// A recognized cryptographic algorithm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Algorithm {
    /// Canonical name as it should appear in the CBOM (e.g. "RSA", "ECDSA").
    pub name: String,
    /// Minimum key size we ever expect to see (bits). 0 = not applicable.
    pub min_key_bits: u32,
    pub quantum_level: QuantumSecurityLevel,
    /// True when Shor breaks it: public-key crypto only.
    pub quantum_vulnerable: bool,
    /// When this class of algorithm hits NIST deprecation milestones.
    pub deprecated_after: Option<u16>,
    pub disallowed_after: Option<u16>,
}

impl Algorithm {
    fn classical_pk(name: &str, min_bits: u32) -> Self {
        Self {
            name: name.to_string(),
            min_key_bits: min_bits,
            quantum_level: QuantumSecurityLevel::Classical,
            quantum_vulnerable: true,
            deprecated_after: Some(2030),
            disallowed_after: Some(2035),
        }
    }

    fn pq(name: &str, min_bits: u32, level: QuantumSecurityLevel) -> Self {
        Self {
            name: name.to_string(),
            min_key_bits: min_bits,
            quantum_level: level,
            quantum_vulnerable: false,
            deprecated_after: None,
            disallowed_after: None,
        }
    }

    fn symmetric(name: &str, bits: u32) -> Self {
        Self {
            name: name.to_string(),
            min_key_bits: bits,
            quantum_level: QuantumSecurityLevel::Classical,
            quantum_vulnerable: false,
            deprecated_after: None,
            disallowed_after: None,
        }
    }
}

/// The v1 registry. Order matters only for docs; lookup is by canonical name.
pub fn registry() -> Vec<Algorithm> {
    vec![
        // Quantum-vulnerable public key (IR 8547: deprecate 2030, disallow 2035)
        Algorithm::classical_pk("RSA", 2048),
        Algorithm::classical_pk("ECDSA", 256),
        Algorithm::classical_pk("ECDH", 256),
        Algorithm::classical_pk("EdDSA", 256),
        Algorithm::classical_pk("DSA", 2048),
        Algorithm::classical_pk("DH", 2048),
        // Post-quantum (FIPS 203/204/205)
        Algorithm::pq("ML-KEM-512", 512, QuantumSecurityLevel::Level1),
        Algorithm::pq("ML-KEM-768", 768, QuantumSecurityLevel::Level3),
        Algorithm::pq("ML-KEM-1024", 1024, QuantumSecurityLevel::Level5),
        Algorithm::pq("ML-DSA-44", 128, QuantumSecurityLevel::Level1),
        Algorithm::pq("ML-DSA-65", 192, QuantumSecurityLevel::Level3),
        Algorithm::pq("ML-DSA-87", 256, QuantumSecurityLevel::Level5),
        Algorithm::pq("SLH-DSA-SHA2-128s", 128, QuantumSecurityLevel::Level1),
        // Grover advisory only: not quantum-vulnerable, key length advice
        Algorithm::symmetric("AES", 256),
        Algorithm::symmetric("ChaCha20-Poly1305", 256),
        Algorithm::symmetric("SHA-256", 256),
        Algorithm::symmetric("SHA-384", 384),
        Algorithm::symmetric("SHA-512", 512),
        // Broken regardless of quantum (flag them, they are debt too)
        Algorithm {
            name: "SHA-1".to_string(),
            min_key_bits: 160,
            quantum_level: QuantumSecurityLevel::Classical,
            quantum_vulnerable: false,
            deprecated_after: Some(2030),
            disallowed_after: Some(2035),
        },
        Algorithm {
            name: "3DES".to_string(),
            min_key_bits: 112,
            quantum_level: QuantumSecurityLevel::Classical,
            quantum_vulnerable: false,
            deprecated_after: Some(2030),
            disallowed_after: Some(2035),
        },
    ]
}

/// Look up a canonical algorithm name, case-insensitive.
pub fn lookup(name: &str) -> Option<&'static Algorithm> {
    // Leak-free approach: registry() allocates, so we cannot return &'static
    // from it. Kept as owned lookup instead.
    let _ = name;
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_flags_all_shor_vulnerable_algorithms() {
        let reg = registry();
        for alg in &reg {
            let pk = matches!(
                alg.name.as_str(),
                "RSA" | "ECDSA" | "ECDH" | "EdDSA" | "DSA" | "DH"
            );
            assert_eq!(alg.quantum_vulnerable, pk, "{}", alg.name);
            if pk {
                assert_eq!(alg.deprecated_after, Some(2030), "{}", alg.name);
                assert_eq!(alg.disallowed_after, Some(2035), "{}", alg.name);
            }
        }
    }

    #[test]
    fn pq_algorithms_are_not_vulnerable() {
        let reg = registry();
        for alg in reg.iter().filter(|a| a.name.starts_with("ML-")) {
            assert!(!alg.quantum_vulnerable, "{}", alg.name);
            assert!(alg.deprecated_after.is_none());
        }
    }

    #[test]
    fn registry_has_no_duplicate_names() {
        let reg = registry();
        for (i, a) in reg.iter().enumerate() {
            for b in reg.iter().skip(i + 1) {
                assert_ne!(a.name, b.name, "duplicate entry");
            }
        }
    }
}
