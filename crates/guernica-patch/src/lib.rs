//! # guernica-patch: proof-carrying migrations
//!
//! The pipeline that takes an agent's proposed migration and refuses to keep
//! it unless hard oracles say the migration is *real*.
//!
//! ## Why this crate exists
//!
//! Published 2026 evidence (Computers 15(9):625; arXiv 2512.12989) shows
//! coding agents produce "build-green concealed regressions": artifacts that
//! compile, pass tests, and are reported complete while still calling RSA
//! underneath. Green tests are therefore *not* a gate here (AGENTS.md §3).
//!
//! ## Status: scaffold
//!
//! Planned modules:
//!
//! - `oracle`: the `Oracle` trait + the standard oracle set (KATs, Kani,
//!   dudect, fuzz, external interop, project tests).
//! - `gate`: all-or-nothing aggregation; a patch ships only when every
//!   required oracle passes, and the result is attached as evidence.
//! - `carry`: serialization of the evidence bundle (the "proof" the patch
//!   carries).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
