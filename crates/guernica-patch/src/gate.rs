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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle::Oracle;

    /// Deterministic fake oracle: verdict fixed at construction.
    struct StaticOracle {
        name: &'static str,
        verdict: Verdict,
    }

    impl Oracle for StaticOracle {
        fn name(&self) -> &str {
            self.name
        }

        fn run(&self) -> OracleResult {
            match self.verdict {
                Verdict::Pass => OracleResult::pass(self.name, "ok"),
                Verdict::Fail => OracleResult::fail(self.name, "broken"),
                Verdict::NotRun => OracleResult::not_run(self.name, "not executable"),
            }
        }
    }

    fn oracle(name: &'static str, verdict: Verdict) -> Box<dyn Oracle> {
        Box::new(StaticOracle { name, verdict })
    }

    #[test]
    fn all_pass_carries() {
        let mut gate = Gate::new();
        gate.add(oracle("kats", Verdict::Pass))
            .add(oracle("kani", Verdict::Pass))
            .add(oracle("dudect", Verdict::Pass));
        let report = gate.evaluate();
        assert_eq!(report.decision, Decision::Carry);
        assert!(report.blocking().is_empty());
    }

    #[test]
    fn single_fail_rejects_regardless_of_position() {
        let mut first = Gate::new();
        first
            .add(oracle("failing", Verdict::Fail))
            .add(oracle("passing", Verdict::Pass));
        assert_eq!(first.evaluate().decision, Decision::Reject);

        let mut last = Gate::new();
        last.add(oracle("passing", Verdict::Pass))
            .add(oracle("failing", Verdict::Fail));
        let report = last.evaluate();
        assert_eq!(report.decision, Decision::Reject);
        assert_eq!(report.blocking(), vec!["failing"]);
    }

    #[test]
    fn not_run_is_never_a_pass() {
        // The rule that makes build-green "we didn't check" patches reject.
        let mut gate = Gate::new();
        gate.add(oracle("kats", Verdict::Pass))
            .add(oracle("interop", Verdict::NotRun));
        let report = gate.evaluate();
        assert_eq!(report.decision, Decision::Reject);
        assert_eq!(report.blocking(), vec!["interop"]);
    }

    #[test]
    fn empty_gate_rejects_because_nothing_was_proven() {
        let gate = Gate::new();
        let report = gate.evaluate();
        assert_eq!(report.decision, Decision::Reject);
        assert_eq!(report.blocking(), vec!["gate"]);
        assert!(report.results[0].detail.contains("no oracles"));
    }

    #[test]
    fn report_serde_roundtrip() {
        let mut gate = Gate::new();
        gate.add(oracle("kats", Verdict::Pass));
        let report = gate.evaluate();
        let json = serde_json::to_string(&report).unwrap();
        let back: GateReport = serde_json::from_str(&json).unwrap();
        assert_eq!(report, back);
    }
}
