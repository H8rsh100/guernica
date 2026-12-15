//! CycloneDX CBOM emission: the standard shape, not a private format.
//!
//! This models the subset of CycloneDX 1.7 / ECMA-424 CBOM we need for v1:
//! a BOM document wrapping cryptographic assets, each asset carrying its
//! algorithm, quantum security level, and where it was found.
//!
//! Field names follow CycloneDX JSON naming so output can be validated
//! against the standard schema later (roadmap: schema validation job).

use serde::{Deserialize, Serialize};

use crate::algorithm::{Algorithm, QuantumSecurityLevel};

/// Where an asset was discovered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    /// "source" | "dependency" | "tls" (v1 ships "source").
    pub kind: String,
    /// File path, URL, or dependency coordinate.
    pub location: String,
    /// Optional line number for source findings.
    pub line: Option<u32>,
}

/// One cryptographic asset in the bill of materials.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CryptoAsset {
    /// Canonical algorithm name (e.g. "RSA", "ML-KEM-768").
    pub algorithm: String,
    /// Key size in bits when the source stated one, else None.
    pub key_bits: Option<u32>,
    /// CycloneDX `nistQuantumSecurityLevel` equivalent (0 = classical).
    pub nist_quantum_security_level: u8,
    /// Shor-breakable today.
    pub quantum_vulnerable: bool,
    /// IR 8547 milestones, when applicable.
    pub deprecated_after: Option<u16>,
    pub disallowed_after: Option<u16>,
    /// Every place this asset was found (a CBOM with no evidence is noise).
    pub evidence: Vec<Evidence>,
}

impl CryptoAsset {
    /// Build an asset from a registry algorithm, at a given location.
    pub fn from_algorithm(alg: &Algorithm, evidence: Evidence) -> Self {
        Self {
            algorithm: alg.name.clone(),
            key_bits: None,
            nist_quantum_security_level: match alg.quantum_level {
                QuantumSecurityLevel::Classical => 0,
                QuantumSecurityLevel::Level1 => 1,
                QuantumSecurityLevel::Level3 => 3,
                QuantumSecurityLevel::Level5 => 5,
            },
            quantum_vulnerable: alg.quantum_vulnerable,
            deprecated_after: alg.deprecated_after,
            disallowed_after: alg.disallowed_after,
            evidence: vec![evidence],
        }
    }
}

/// The BOM document itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cbom {
    /// Serial number / version bookkeeping (roadmap: real UUID v4 URN).
    pub serial_number: String,
    /// Spec version we claim conformance to.
    pub spec_version: String,
    pub assets: Vec<CryptoAsset>,
}

impl Cbom {
    /// Fresh, empty BOM.
    pub fn new() -> Self {
        Self {
            serial_number: "urn:uuid:00000000-0000-0000-0000-000000000000".to_string(),
            spec_version: "1.7".to_string(),
            assets: Vec::new(),
        }
    }

    /// Add an asset, merging evidence when the same algorithm already exists.
    pub fn add(&mut self, asset: CryptoAsset) {
        if let Some(existing) = self
            .assets
            .iter_mut()
            .find(|a| a.algorithm == asset.algorithm && a.key_bits == asset.key_bits)
        {
            existing.evidence.extend(asset.evidence);
        } else {
            self.assets.push(asset);
        }
    }

    /// Only the assets Q-Day breaks.
    pub fn quantum_vulnerable(&self) -> impl Iterator<Item = &CryptoAsset> {
        self.assets.iter().filter(|a| a.quantum_vulnerable)
    }
}

impl Default for Cbom {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::algorithm::{registry, QuantumSecurityLevel};

    fn ev() -> Evidence {
        Evidence {
            kind: "source".to_string(),
            location: "src/main.rs".to_string(),
            line: Some(42),
        }
    }

    #[test]
    fn merge_preserves_distinct_algorithms_and_merges_duplicates() {
        let reg = registry();
        let rsa = reg.iter().find(|a| a.name == "RSA").unwrap();
        let mut bom = Cbom::new();
        bom.add(CryptoAsset::from_algorithm(rsa, ev()));
        let mut second_ev = ev();
        second_ev.line = Some(99);
        bom.add(CryptoAsset::from_algorithm(rsa, second_ev));
        assert_eq!(bom.assets.len(), 1);
        assert_eq!(bom.assets[0].evidence.len(), 2);
    }

    #[test]
    fn classical_gets_security_level_zero() {
        let alg = crate::algorithm::Algorithm {
            name: "RSA".to_string(),
            min_key_bits: 2048,
            quantum_level: QuantumSecurityLevel::Classical,
            quantum_vulnerable: true,
            deprecated_after: Some(2030),
            disallowed_after: Some(2035),
        };
        let asset = CryptoAsset::from_algorithm(&alg, ev());
        assert_eq!(asset.nist_quantum_security_level, 0);
        assert!(asset.quantum_vulnerable);
        assert_eq!(asset.deprecated_after, Some(2030));
    }

    #[test]
    fn quantum_vulnerable_iterator_filters() {
        let reg = registry();
        let mut bom = Cbom::new();
        for alg in &reg {
            bom.add(CryptoAsset::from_algorithm(alg, ev()));
        }
        let count = bom.quantum_vulnerable().count();
        assert_eq!(count, 6, "six Shor-vulnerable algorithms in registry");
    }

    #[test]
    fn serde_roundtrip() {
        let reg = registry();
        let rsa = reg.iter().find(|a| a.name == "RSA").unwrap();
        let mut bom = Cbom::new();
        bom.add(CryptoAsset::from_algorithm(rsa, ev()));
        let json = serde_json::to_string(&bom).unwrap();
        let back: Cbom = serde_json::from_str(&json).unwrap();
        assert_eq!(bom, back);
    }
}
