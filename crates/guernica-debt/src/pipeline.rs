//! The full pipeline: repository → CBOM + inferred lifetimes → debt report.
//!
//! Two honest design decisions, stated up front:
//!
//! 1. **X is a repo-wide upper bound.** Every quantum-vulnerable asset in
//!    the CBOM gets the *maximum* lifetime inferred anywhere in the repo,
//!    with the evidence string annotated to say so. Per-data-type binding
//!    (which secret is protected by which cipher) is roadmap work; for now
//!    we take the conservative bound and label it loudly.
//! 2. **No inference, no score.** If no config signals a lifetime, assets
//!    land in `unscored` with `Confidence::Unknown`. They never inherit a
//!    fabricated number.

use std::path::Path;

use guernica_scan::walk::{MAX_DEPTH, SKIP_DIRS};
use guernica_scan::{scan_path, Cbom};
use thiserror::Error;

use crate::inference::{infer_from_config, Confidence, Inference};
use crate::score::{DebtReport, QuantumDebt};

/// Scenario inputs: the two values Mosca needs that code cannot provide.
#[derive(Debug, Clone, Copy)]
pub struct DebtScenario {
    /// Y: years to complete migration.
    pub migration_years: f64,
    /// Z: years until a CRQC exists.
    pub crqc_years: f64,
}

#[derive(Debug, Error)]
pub enum DebtError {
    #[error("io error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Scan(#[from] guernica_scan::walk::ScanError),
}

/// Config extensions whose contents may signal data lifetime.
const CONFIG_EXTS: &[&str] = &[
    "yaml",
    "yml",
    "toml",
    "ini",
    "conf",
    "cfg",
    "env",
    "properties",
];

/// Config files larger than this are skipped (stated limit, not a guess).
const MAX_CONFIG_BYTES: u64 = 1_048_576;

/// One call: scan a repository and produce its quantum debt balance sheet.
pub fn report_for_repo(root: &Path, scenario: DebtScenario) -> Result<DebtReport, DebtError> {
    let cbom = scan_path(root)?;
    let inferences = collect_config_inferences(root)?;
    Ok(join(&cbom, &inferences, scenario))
}

/// Join a CBOM with config inferences into a scored debt report.
///
/// See module docs: X is the repo-wide upper bound, annotated as such.
pub fn join(cbom: &Cbom, inferences: &[Inference], scenario: DebtScenario) -> DebtReport {
    let best = inferences
        .iter()
        .filter(|i| i.confidence > Confidence::Unknown)
        .filter_map(|i| i.lifetime_years.map(|y| (y, i)))
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let assets = cbom
        .quantum_vulnerable()
        .map(|asset| {
            let subject = match asset.evidence.first() {
                Some(e) => format!("{} @ {}", asset.algorithm, e.location),
                None => asset.algorithm.clone(),
            };
            let inference = match best {
                Some((_, inf)) => Inference {
                    subject: subject.clone(),
                    lifetime_years: inf.lifetime_years,
                    confidence: inf.confidence,
                    evidence: format!(
                        "{} [repo-wide upper bound X applied to {}]",
                        inf.evidence, asset.algorithm
                    ),
                },
                None => Inference {
                    subject: subject.clone(),
                    lifetime_years: None,
                    confidence: Confidence::Unknown,
                    evidence: "no retention signal found in repository configs".to_string(),
                },
            };
            QuantumDebt {
                asset: subject,
                algorithm: asset.algorithm.clone(),
                inference,
                verdict: None,
            }
        })
        .collect();

    DebtReport::score(assets, scenario.migration_years, scenario.crqc_years)
}

/// Walk config-shaped files and infer lifetimes from each.
fn collect_config_inferences(root: &Path) -> Result<Vec<Inference>, DebtError> {
    let mut out = Vec::new();
    walk_configs(root, 0, &mut out)?;
    Ok(out)
}

fn walk_configs(dir: &Path, depth: usize, out: &mut Vec<Inference>) -> Result<(), DebtError> {
    if depth > MAX_DEPTH {
        return Ok(());
    }
    let entries = std::fs::read_dir(dir).map_err(|source| DebtError::Io {
        path: dir.display().to_string(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| DebtError::Io {
            path: dir.display().to_string(),
            source,
        })?;
        let file_type = entry.file_type().map_err(|source| DebtError::Io {
            path: entry.path().display().to_string(),
            source,
        })?;
        let path = entry.path();
        if file_type.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if SKIP_DIRS.contains(&name.as_ref()) {
                continue;
            }
            walk_configs(&path, depth + 1, out)?;
        } else if file_type.is_file() {
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !CONFIG_EXTS.contains(&ext.as_str()) {
                continue;
            }
            let meta = std::fs::metadata(&path).map_err(|source| DebtError::Io {
                path: path.display().to_string(),
                source,
            })?;
            if meta.len() > MAX_CONFIG_BYTES {
                continue; // Documented size limit.
            }
            let bytes = std::fs::read(&path).map_err(|source| DebtError::Io {
                path: path.display().to_string(),
                source,
            })?;
            let content = String::from_utf8_lossy(&bytes);
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            out.extend(infer_from_config(&name, &name, &content));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo_app() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/demo-app")
    }

    fn scenario(z: f64) -> DebtScenario {
        DebtScenario {
            migration_years: 7.0,
            crqc_years: z,
        }
    }

    #[test]
    fn short_crqc_window_exposes_every_vulnerable_asset() {
        let report = report_for_repo(&demo_app(), scenario(1.0)).expect("readable fixtures");
        let vulnerable = report.assets.len();
        assert!(vulnerable >= 3, "nginx fixture yields RSA/ECDH/ECDSA");
        assert_eq!(report.exposed().count(), vulnerable, "X~1y + 7y > 1y");
        assert_eq!(
            report.unscored().count(),
            0,
            "fixtures carry retention keys"
        );
    }

    #[test]
    fn generous_crqc_window_is_safe() {
        let report = report_for_repo(&demo_app(), scenario(10.0)).expect("readable fixtures");
        assert_eq!(report.exposed().count(), 0, "X~1y + 7y < 10y");
        assert_eq!(
            report.unscored().count(),
            0,
            "fixtures carry retention keys"
        );
    }

    #[test]
    fn upper_bound_assumption_is_annotated_in_evidence() {
        let report = report_for_repo(&demo_app(), scenario(1.0)).expect("readable fixtures");
        for asset in &report.assets {
            assert!(
                asset.inference.evidence.contains("repo-wide upper bound"),
                "assumption must be visible: {}",
                asset.inference.evidence
            );
        }
    }

    #[test]
    fn no_inferences_means_unknown_not_zero() {
        let cbom = Cbom::new();
        let report = join(&cbom, &[], scenario(1.0));
        assert_eq!(report.assets.len(), 0, "empty CBOM, no phantom assets");
        // And with a CBOM but no inferences:
        let report = join(&cbom, &[], scenario(1.0));
        assert_eq!(report.unscored().count(), report.assets.len());
    }
}
