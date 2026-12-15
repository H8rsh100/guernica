//! Integration test: run the inference engine over the demo fixtures.
//!
//! The fixtures stand in for a real repository: Guernica must read data
//! half-life out of config files, with evidence, and must return nothing
//! for files that say nothing (AGENTS.md §3).

// Integration tests are their own crate; allow test-only unwraps.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use guernica_debt::inference::{infer_from_config, Confidence};
use std::fs;
use std::path::PathBuf;

fn fixture(name: &str) -> (String, String) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/demo-app")
        .join(name);
    let content =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {name} unreadable: {e}"));
    (name.to_string(), content)
}

#[test]
fn logging_fixture_yields_about_one_year() {
    let (name, content) = fixture("logging.yaml");
    let found = infer_from_config("audit logs", &name, &content);
    assert_eq!(found.len(), 1, "exactly one retention key expected");
    assert_eq!(found[0].confidence, Confidence::High);
    let years = found[0].lifetime_years.unwrap();
    assert!(
        (years - 1.0).abs() < 0.01,
        "365 days should be ~1y, got {years}"
    );
    assert!(found[0].evidence.contains("logging.yaml"));
}

#[test]
fn session_fixture_yields_one_day() {
    let (name, content) = fixture("session.toml");
    let found = infer_from_config("session token", &name, &content);
    assert_eq!(found.len(), 1);
    let years = found[0].lifetime_years.unwrap();
    assert!(
        (years - 1.0 / 365.25).abs() < 1e-9,
        "24h should be ~1 day in years, got {years}"
    );
}

#[test]
fn comment_only_file_yields_nothing() {
    // The fixtures both contain a comment line mentioning retention keys;
    // the engine must not fabricate an inference from comments.
    let (name, content) = fixture("logging.yaml");
    let first_line = content.lines().next().unwrap();
    let comment_only = format!("{first_line}\n");
    let found = infer_from_config("x", &name, &comment_only);
    assert!(found.is_empty(), "comments must never produce inferences");
}
