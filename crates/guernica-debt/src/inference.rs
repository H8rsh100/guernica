//! Data half-life inference — reading X out of the code instead of a questionnaire.
//!
//! This is the differentiating piece of Guernica. Every existing HNDL tool asks a
//! human "how long must this data stay secret?"; here we try to *derive* it from
//! evidence in the repository.
//!
//! ## v1 spike: evidence extractors
//!
//! Each extractor inspects a repository file's content and returns candidate
//! inferences with an explicit confidence. Extractors are deliberately dumb and
//! transparent — a regex over a retention config is auditable; a model's guess
//! is not.
//!
//! ## Status
//!
//! Spike. Extractors below cover retention/TTL-shaped config lines only. The
//! roadmap adds: backup schedules, log rotation, git-history ciphertext age,
//! TLS session ticket lifetimes, schema annotation scanning, and DB TTLs.

use serde::{Deserialize, Serialize};

/// How much we believe an inference. Ordered least → most certain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Confidence {
    /// The extractor found nothing. Valid answer, never fabricate past this.
    Unknown,
    /// Pattern matched but interpretation is ambiguous.
    Low,
    /// Pattern matched a recognized config key.
    Medium,
    /// Pattern matched an explicit, unambiguous retention setting.
    High,
}

/// One inferred candidate for "how long must this data stay confidential".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inference {
    /// What the inference is about (e.g. "session cookies", "audit logs").
    pub subject: String,
    /// Inferred lifetime in years. `None` when confidence is `Unknown`.
    pub lifetime_years: Option<f64>,
    pub confidence: Confidence,
    /// Human-readable provenance: file + what matched. Never empty for
    /// non-Unknown confidence (AGENTS.md: fabricated certainty is not allowed).
    pub evidence: String,
}

/// Recognized retention-ish keys and their default unit interpretation.
const RETENTION_KEYS: &[(&str, f64)] = &[
    // (config key fragment, multiply value by this to get YEARS)
    ("retention_days", 1.0 / 365.25),
    ("retention_hours", 1.0 / (24.0 * 365.25)),
    ("retention_months", 1.0 / 12.0),
    ("retention_years", 1.0),
    ("ttl_days", 1.0 / 365.25),
    ("ttl_hours", 1.0 / (24.0 * 365.25)),
    ("ttl_seconds", 1.0 / (365.25 * 24.0 * 3600.0)),
    ("max_age_days", 1.0 / 365.25),
    ("expire_days", 1.0 / 365.25),
];

/// Scan a single config-ish file's content for retention settings.
///
/// Returns an empty vector when nothing matches — **an empty result is the
/// honest outcome and must not be papered over.**
pub fn infer_from_config(subject: &str, filename: &str, content: &str) -> Vec<Inference> {
    let mut out = Vec::new();
    for line in content.lines() {
        let lower = line.to_ascii_lowercase();
        // Skip comments.
        let trimmed = lower.trim_start();
        if trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        for (key, to_years) in RETENTION_KEYS {
            if let Some(value) = extract_numeric_after(&lower, key) {
                out.push(Inference {
                    subject: subject.to_string(),
                    lifetime_years: Some(value * to_years),
                    confidence: Confidence::High,
                    evidence: format!("{filename}: matched `{key}` = {value}"),
                });
            }
        }
    }
    out
}

/// Pull the first number appearing after `key` in `line` (handles `key = 30`,
/// `key: 30`, `key: "30d"`-style prefixes).
fn extract_numeric_after(line: &str, key: &str) -> Option<f64> {
    let idx = line.find(key)?;
    let rest = &line[idx + key.len()..];
    let digits: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_digit() && *c != '.')
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<f64>().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_retention_days() {
        let cfg = "logging:\n  retention_days: 365\n";
        let found = infer_from_config("audit logs", "logging.yaml", cfg);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].confidence, Confidence::High);
        let years = found[0].lifetime_years.unwrap();
        assert!((years - 1.0).abs() < 0.01, "expected ~1y, got {years}");
        assert!(found[0].evidence.contains("logging.yaml"));
    }

    #[test]
    fn comments_are_ignored() {
        let cfg = "# retention_days: 9999\n";
        assert!(infer_from_config("x", "c.conf", cfg).is_empty());
    }

    #[test]
    fn no_match_is_empty_not_fabricated() {
        let found = infer_from_config("mystery", "app.conf", "timeout = 5\n");
        assert!(found.is_empty(), "must return empty, never a guess");
    }

    #[test]
    fn ttl_seconds_scales_correctly() {
        let found = infer_from_config("session", "s.toml", "ttl_seconds = 86400\n");
        assert_eq!(found.len(), 1);
        let years = found[0].lifetime_years.unwrap();
        assert!((years - (1.0 / 365.25)).abs() < 1e-9, "1 day in years");
    }
}
