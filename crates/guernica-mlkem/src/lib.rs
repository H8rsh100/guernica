//! # guernica-mlkem: the verified core
//!
//! A small, honest implementation surface for ML-KEM (FIPS 203) plus the
//! hybrid X25519+ML-KEM combiner used in real migrations.
//!
//! ## Status: scaffold
//!
//! Planned module layout (AGENTS.md §2 is binding for everything here):
//!
//! - `ct`: constant-time primitives (select, equality, barrier).
//! - `arith`: modular arithmetic (Barrett/Montgomery), exhaustively tested.
//! - `ntt`: number theoretic transform.
//! - `sample`: centered binomial distribution sampling.
//! - `kem`: K-PKE + Fujisaki-Okamoto transform → ML-KEM.
//! - `hybrid`: X25519+ML-KEM combiner (RFC-style, hybrid shared secret).
//!
//! ## Rules that never bend
//!
//! - No `unsafe` without written justification (workspace lint denies it).
//! - No secret-dependent branches or indices; all secret paths go through `ct`.
//! - No heap allocation in the core path; fixed-size arrays, `no_std`-ready.
//! - NIST KATs run in CI from the first line of `kem` code, not at the end.
//! - Never pitch as production-ready (README §Honest limitations).

#![cfg_attr(not(test), forbid(unsafe_code))]
// Tests may unwrap freely; production paths may not (AGENTS.md §2).
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod arith;
pub mod ct;
pub mod encode;
pub mod ntt;
pub mod params;
pub mod sample;
pub mod sha256;
pub mod shake;

pub use arith::{add_mod, barrett_reduce, mul_mod, sub_mod};
pub use ct::{ct_eq, ct_select};
pub use encode::{byte_decode, byte_encode, compress, decompress};
pub use ntt::{inv_ntt, multiply_ntts, ntt, poly_mul};
pub use params::KemParams;
pub use sample::{bytes_needed, cbd, prf, sample_ntt, to_mod_q, SampleError};
pub use sha256::sha256;
pub use shake::{shake128, shake256};
