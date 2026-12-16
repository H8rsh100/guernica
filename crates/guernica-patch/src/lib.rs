//! # guernica-patch: proof-carrying migrations
//!
//! The pipeline that takes an agent's proposed migration and refuses to
//! keep it unless hard oracles say the migration is *real*.
//!
//! ## Why this crate exists
//!
//! Published 2026 evidence (Computers 15(9):625; arXiv 2512.12989) shows
//! coding agents produce build-green concealed regressions: artifacts that
//! compile, pass tests, and are reported complete while still calling RSA
//! underneath. Green tests are therefore *not* a gate here (AGENTS.md §3).
//!
//! ## Modules
//!
//! - [`oracle`]: the `Oracle` trait, verdicts. NotRun is never a pass.
//! - [`gate`]: all-or-nothing aggregation; empty gate rejects.
//! - `carry` (roadmap): evidence bundle serialization attached to patches.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod gate;
pub mod oracle;

pub use gate::{Decision, Gate, GateReport};
pub use oracle::{Oracle, OracleResult, Verdict};
