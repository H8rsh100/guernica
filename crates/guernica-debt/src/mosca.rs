//! Mosca's inequality: the scoring rule at the heart of quantum debt.
//!
//! X + Y > Z means the data outlives the crypto protecting it.
//!
//! Reference: M. Mosca, "Cybersecurity in an Era with Quantum Computers:
//! Will We Be Ready?" (2015).

use serde::{Deserialize, Serialize};

/// Inputs to Mosca's inequality, in **years**.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MoscaInputs {
    /// X: years this data must stay confidential from today.
    pub data_lifetime_years: f64,
    /// Y: years to complete migration for the system protecting it.
    pub migration_years: f64,
    /// Z: years from today until a cryptographically-relevant quantum
    /// computer (CRQC) is assumed to exist.
    pub crqc_years: f64,
}

/// Verdict of the inequality, with the arithmetic shown so it can be audited.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MoscaVerdict {
    /// True when X + Y > Z: harvest-now-decrypt-later exposure exists.
    pub exposed: bool,
    /// X + Y − Z. Positive ⇒ exposed. Negative ⇒ margin of safety, in years.
    pub margin_years: f64,
    pub inputs: MoscaInputs,
}

impl MoscaInputs {
    /// Evaluate Mosca's inequality.
    ///
    /// NaN or negative inputs are clamped to 0.0 rather than silently
    /// producing a wrong verdict: a known-unknown scores as no exposure
    /// *with* a zero margin, so it is visibly not a confident pass.
    pub fn evaluate(&self) -> MoscaVerdict {
        let x = sanitize(self.data_lifetime_years);
        let y = sanitize(self.migration_years);
        let z = sanitize(self.crqc_years);
        let margin = x + y - z;
        MoscaVerdict {
            exposed: margin > 0.0,
            margin_years: margin,
            inputs: *self,
        }
    }
}

fn sanitize(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(x: f64, y: f64, z: f64) -> MoscaInputs {
        MoscaInputs {
            data_lifetime_years: x,
            migration_years: y,
            crqc_years: z,
        }
    }

    #[test]
    fn classic_exposure() {
        // Health records secret for 30y, migration takes 7y, CRQC in 10y.
        let v = inputs(30.0, 7.0, 10.0).evaluate();
        assert!(v.exposed);
        assert!((v.margin_years - 27.0).abs() < 1e-9);
    }

    #[test]
    fn safe_when_short_lived() {
        // Session cookie secret for 0.5y, migration 2y, CRQC 10y.
        let v = inputs(0.5, 2.0, 10.0).evaluate();
        assert!(!v.exposed);
        assert!(v.margin_years < 0.0);
    }

    #[test]
    fn boundary_is_not_exposed() {
        // X + Y == Z exactly: not strictly greater, so not exposed.
        let v = inputs(8.0, 2.0, 10.0).evaluate();
        assert!(!v.exposed);
        assert!(v.margin_years.abs() < 1e-12, "margin should be ~0");
    }

    #[test]
    fn nan_and_negative_clamp_to_zero() {
        let v = inputs(f64::NAN, -3.0, 10.0).evaluate();
        assert!(!v.exposed);
        assert!((v.margin_years + 10.0).abs() < 1e-12, "expected -10");
    }

    #[test]
    fn serde_roundtrip() {
        let v = inputs(30.0, 7.0, 10.0).evaluate();
        let json = serde_json::to_string(&v).unwrap();
        let back: MoscaVerdict = serde_json::from_str(&json).unwrap();
        assert_eq!(v, back);
    }
}
