//! Aggregation: per-asset Mosca verdicts → a codebase-wide debt report.

use serde::{Deserialize, Serialize};

use crate::inference::{Confidence, Inference};
use crate::mosca::{MoscaInputs, MoscaVerdict};

/// One crypto asset's contribution to quantum debt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuantumDebt {
    /// Asset identifier (e.g. "POST /sessions token signing (RSA-2048)").
    pub asset: String,
    /// Algorithm in use, as it appears in the CBOM (e.g. "RSA", "ECDSA P-256").
    pub algorithm: String,
    /// Inferred data half-life feeding X.
    pub inference: Inference,
    /// Mosca verdict once X is known.
    pub verdict: Option<MoscaVerdict>,
}

/// The balance sheet. This is the artifact the demo opens with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DebtReport {
    pub assets: Vec<QuantumDebt>,
    /// Y input applied uniformly in v1 (per-asset migration cost is roadmap).
    pub migration_years: f64,
    /// Z input: CRQC arrival scenario.
    pub crqc_years: f64,
}

impl DebtReport {
    /// Build a report, scoring every asset whose inference produced a lifetime.
    ///
    /// Assets with `Confidence::Unknown` or no lifetime stay in the report with
    /// `verdict: None` — **visible gaps, not silent drops.**
    pub fn score(assets: Vec<QuantumDebt>, migration_years: f64, crqc_years: f64) -> Self {
        let assets = assets
            .into_iter()
            .map(|mut d| {
                if let Some(x) = d.inference.lifetime_years {
                    if d.inference.confidence > Confidence::Unknown {
                        d.verdict = Some(
                            MoscaInputs {
                                data_lifetime_years: x,
                                migration_years,
                                crqc_years,
                            }
                            .evaluate(),
                        );
                    }
                }
                d
            })
            .collect();
        Self {
            assets,
            migration_years,
            crqc_years,
        }
    }

    /// Assets where X + Y > Z — the migration priority order (worst first).
    pub fn exposed(&self) -> impl Iterator<Item = &QuantumDebt> {
        self.assets
            .iter()
            .filter(|d| d.verdict.map(|v| v.exposed).unwrap_or(false))
    }

    /// Assets we could NOT score — the honest gaps in the report.
    pub fn unscored(&self) -> impl Iterator<Item = &QuantumDebt> {
        self.assets.iter().filter(|d| d.verdict.is_none())
    }

    /// Sum of positive margins, in record-years-of-exposure if each asset is
    /// weighted 1. Unit is "asset-years of exposure" until per-asset data
    /// volume weighting lands (roadmap).
    pub fn total_exposure_asset_years(&self) -> f64 {
        self.exposed()
            .map(|d| d.verdict.map(|v| v.margin_years).unwrap_or(0.0))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inference::{Confidence, Inference};

    fn debt(asset: &str, years: Option<f64>, conf: Confidence) -> QuantumDebt {
        QuantumDebt {
            asset: asset.to_string(),
            algorithm: "RSA-2048".to_string(),
            inference: Inference {
                subject: asset.to_string(),
                lifetime_years: years,
                confidence: conf,
                evidence: "test fixture".to_string(),
            },
            verdict: None,
        }
    }

    #[test]
    fn exposed_assets_sort_to_the_top() {
        let report = DebtReport::score(
            vec![
                debt("health records", Some(30.0), Confidence::High),
                debt("session cookie", Some(0.01), Confidence::Medium),
                debt("mystery blob", None, Confidence::Unknown),
            ],
            7.0,
            10.0,
        );
        let exposed: Vec<_> = report.exposed().map(|d| d.asset.as_str()).collect();
        assert_eq!(exposed, vec!["health records"]);
        // The unknown stays visible, not dropped.
        assert_eq!(report.unscored().count(), 1);
        // 30 + 7 − 10 = 27 asset-years.
        assert!((report.total_exposure_asset_years() - 27.0).abs() < 1e-9);
    }

    #[test]
    fn unknown_confidence_never_scores() {
        let report = DebtReport::score(
            vec![debt("x", Some(100.0), Confidence::Unknown)],
            7.0,
            10.0,
        );
        assert!(report.exposed().count() == 0);
        assert_eq!(report.unscored().count(), 1);
    }

    #[test]
    fn report_serde_roundtrip() {
        let report = DebtReport::score(vec![debt("a", Some(30.0), Confidence::High)], 7.0, 10.0);
        let json = serde_json::to_string_pretty(&report).unwrap();
        let back: DebtReport = serde_json::from_str(&json).unwrap();
        assert_eq!(report, back);
    }
}
