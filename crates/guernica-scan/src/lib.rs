//! # guernica-scan: discovery → CycloneDX CBOM
//!
//! Builds a Cryptographic Bill of Materials from three sources:
//!
//! 1. **Source**: regex/AST-lite sweep for algorithm identifiers and crypto
//!    API calls (see [`source_scan`]).
//! 2. **Dependencies**: lockfile and manifest inspection (roadmap).
//! 3. **Live TLS**: handshake observation against endpoints (roadmap).
//!
//! Emission targets the CycloneDX CBOM model (v1.7 / ECMA-424): we emit the
//! standard shape, we do not invent a private format (AGENTS.md §3).
//!
//! The model here is a deliberately small subset of CycloneDX: enough to
//! represent algorithms, their quantum security level, and where we found
//! them. It grows as scan sources land.

// Tests may unwrap freely; production paths may not (AGENTS.md §2).
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod algorithm;
pub mod cbom;
pub mod deps;
pub mod source_scan;
pub mod tls_config;
pub mod walk;

pub use algorithm::{Algorithm, QuantumSecurityLevel};
pub use cbom::{Cbom, CryptoAsset, Evidence};
pub use deps::scan_cargo_lock;
pub use tls_config::scan_tls_config;
pub use walk::scan_path;
