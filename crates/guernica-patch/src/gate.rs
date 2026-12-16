//! The gate: a patch carries only when every oracle passes.
//!
//! Rules encoded here, from oracles/README.md:
//! 1. Any Fail rejects.
//! 2. Any NotRun rejects (not executed is not passed).
//! 3. An empty gate rejects (zero oracles proves nothing, ever).
//!
//! This exists because published 2026 evidence shows green builds are not
//! evidence of a real migration: build-green concealed regressions pass
//! tests while still calling RSA underneath.

use serde::{Deserialize, Serialize};

use crate::oracle::{Oracle, OracleResult, Verdict};

/// What happens to the patch after evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    /// Every oracle passed: the patch may carry its evidence bundle.
    Carry,
    /// Something failed or did not run: the patch is rejected.
    Reject,
}

/// Full record of a gate evaluation. This is the evidence a patch carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateReport {
    pub decision: Decision,
    pub results: Vec<OracleResult>,
}

impl GateReport {
    /// Names of the oracles that stopped the patch (fails + not-runs).
    pub fn blocking(&self) -> Vec<&str> {
        self.results
            .iter()
            .filter(|r| r.verdict != Verdict::Pass)
            .map(|r| r.oracle.as_str())
            .collect()
    }
}

/// The all-or-nothing gate.
#[derive(Default)]
pub struct Gate {
    oracles: Vec<Box<dyn Oracle>>,
}

impl Gate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register an oracle. Order does not matter: the gate is all-or-nothing.
    pub fn add(&mut self, oracle: Box<dyn Oracle>) -> &mut Self {
        self.oracles.push(oracle);
        self
    }

    /// Run every oracle and decide. Fail closed, including on an empty gate.
    pub fn evaluate(&self) -> GateReport {
        let mut results: Vec<OracleResult> = self.oracles.iter().map(|o| o.run()).collect();
        if results.is_empty() {
            results.push(OracleResult::not_run(
                "gate",
                "no oracles registered: nothing was proven",
            ));
        }
        let decision = if results.iter().all(|r| r.verdict == Verdict::Pass) {
            Decision::Carry
        } else {
            Decision::Reject
        };
        GateReport { decision, results }
    }
}
