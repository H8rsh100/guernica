//! Oracles: mechanical judges (AGENTS.md §1, agents generate, oracles judge).
//!
//! An oracle is a hard pass/fail signal with no judgment in the loop.
//! [`Verdict::NotRun`] exists so an oracle that could not execute is
//! reported honestly; **NotRun is never a pass** (oracles/README.md).

use serde::{Deserialize, Serialize};

/// Mechanical verdict of one oracle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Pass,
    Fail,
    /// The oracle did not execute. Never counted as a pass.
    NotRun,
}

/// Result of running one oracle, with a machine-readable reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OracleResult {
    pub oracle: String,
    pub verdict: Verdict,
    pub detail: String,
}

impl OracleResult {
    pub fn pass(name: &str, detail: &str) -> Self {
        Self {
            oracle: name.to_string(),
            verdict: Verdict::Pass,
            detail: detail.to_string(),
        }
    }

    pub fn fail(name: &str, detail: &str) -> Self {
        Self {
            oracle: name.to_string(),
            verdict: Verdict::Fail,
            detail: detail.to_string(),
        }
    }

    pub fn not_run(name: &str, reason: &str) -> Self {
        Self {
            oracle: name.to_string(),
            verdict: Verdict::NotRun,
            detail: reason.to_string(),
        }
    }
}

/// A judge. Implementations must be deterministic and mechanical: no
/// heuristics, no vibes, no "looks fine to me".
pub trait Oracle {
    fn name(&self) -> &str;
    fn run(&self) -> OracleResult;
}
