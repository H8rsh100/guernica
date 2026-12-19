//! # guernica CLI
//!
//! Point Guernica at a repository:
//!
//! ```text
//! guernica scan <path> [--json]
//! guernica debt <path> --migration-years Y --crqc-years Z [--json]
//! ```
//!
//! Design rules: never panic on user input, always fail closed with a
//! message on stderr and a nonzero exit code (docs/THREAT-MODEL.md §6).

// Tests may unwrap freely (AGENTS.md §2).
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::path::Path;

use guernica_debt::{report_for_repo, DebtReport, DebtScenario};
use guernica_scan::Cbom;

/// The single-file HTML report renderer (`web/base.css` is compiled in).
mod html;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&args));
}

/// Parse args and execute. Returns a process exit code.
/// Split from `main` so tests can drive it without spawning.
fn run(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("scan") => cmd_scan(&args[1..]),
        Some("debt") => cmd_debt(&args[1..]),
        Some("--help") | Some("-h") | Some("help") => {
            print!("{}", usage());
            0
        }
        Some(other) => {
            eprintln!("guernica: unknown command `{other}`\n");
            eprint!("{}", usage());
            1
        }
        None => {
            eprint!("{}", usage());
            1
        }
    }
}

fn usage() -> String {
    "guernica: quantum debt for any repository\n\n\
     USAGE:\n\
     \x20 guernica scan <path> [--json]\n\
     \x20 guernica debt <path> --migration-years <Y> --crqc-years <Z> [--json | --html]\n\n\
     ORACLES:\n\
     \x20 output is generated from scans, never asserted from memory\n\
     \x20 --html writes one self-contained document to stdout, no network needed\n"
        .to_string()
}

fn cmd_scan(args: &[String]) -> i32 {
    let json = args.iter().any(|a| a == "--json");
    let Some(path) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("guernica scan: missing <path>");
        return 1;
    };
    match guernica_scan::scan_path(Path::new(path)) {
        Ok(bom) => {
            if json {
                match serde_json::to_string_pretty(&bom) {
                    Ok(s) => println!("{s}"),
                    Err(e) => {
                        eprintln!("guernica scan: serialize failed: {e}");
                        return 1;
                    }
                }
            } else {
                print!("{}", summarize(&bom));
            }
            0
        }
        Err(e) => {
            eprintln!("guernica scan: {e}");
            1
        }
    }
}

fn cmd_debt(args: &[String]) -> i32 {
    let Some((path, migration_years, crqc_years, json, as_html)) = parse_debt_args(args) else {
        eprintln!("guernica debt: expected <path> --migration-years <Y> --crqc-years <Z>");
        return 1;
    };
    if json && as_html {
        // Two serializations of one report: pick one. Guessing would mean
        // silently ignoring a flag the user actually typed.
        eprintln!("guernica debt: --json and --html are mutually exclusive");
        return 1;
    }
    if !(migration_years.is_finite() && crqc_years.is_finite())
        || migration_years < 0.0
        || crqc_years < 0.0
    {
        eprintln!("guernica debt: scenario values must be finite and nonnegative");
        return 1;
    }
    let scenario = DebtScenario {
        migration_years,
        crqc_years,
    };
    match report_for_repo(Path::new(&path), scenario) {
        Ok(report) => {
            if json {
                match serde_json::to_string_pretty(&report) {
                    Ok(s) => println!("{s}"),
                    Err(e) => {
                        eprintln!("guernica debt: serialize failed: {e}");
                        return 1;
                    }
                }
            } else if as_html {
                print!("{}", html::render(&report, &path));
            } else {
                print!("{}", debt_text(&report, &path, scenario));
            }
            0
        }
        Err(e) => {
            eprintln!("guernica debt: {e}");
            1
        }
    }
}

/// Parse `debt` arguments: positional path, two required flags, optional
/// `--json` or `--html`. Any unknown flag, missing value, or unparseable
/// number is a hard error (None), never a defaulted guess.
fn parse_debt_args(args: &[String]) -> Option<(String, f64, f64, bool, bool)> {
    let mut path: Option<&str> = None;
    let mut migration: Option<f64> = None;
    let mut crqc: Option<f64> = None;
    let mut json = false;
    let mut html = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json = true;
                i += 1;
            }
            "--html" => {
                html = true;
                i += 1;
            }
            "--migration-years" => {
                migration = Some(args.get(i + 1)?.parse::<f64>().ok()?);
                i += 2;
            }
            "--crqc-years" => {
                crqc = Some(args.get(i + 1)?.parse::<f64>().ok()?);
                i += 2;
            }
            other if !other.starts_with("--") && path.is_none() => {
                path = Some(other);
                i += 1;
            }
            _ => return None,
        }
    }
    Some((path?.to_string(), migration?, crqc?, json, html))
}

/// The balance sheet, as text.
fn debt_text(report: &DebtReport, path: &str, scenario: DebtScenario) -> String {
    let mut out = String::new();
    out.push_str("QUANTUM DEBT BALANCE SHEET\n");
    out.push_str(&format!("  repo: {path}\n"));
    out.push_str(&format!(
        "  scenario: Y={}y migration, Z={}y to CRQC\n",
        scenario.migration_years, scenario.crqc_years
    ));
    out.push_str(&format!(
        "  assets: {} | exposed: {} | unscored: {}\n",
        report.assets.len(),
        report.exposed().count(),
        report.unscored().count()
    ));
    out.push_str(&format!(
        "  total exposure: {:.1} asset-years\n",
        report.total_exposure_asset_years()
    ));
    for a in &report.assets {
        match a.verdict {
            Some(v) if v.exposed => out.push_str(&format!(
                "  [EXPOSED] {:34} margin {:+.1}y\n",
                a.asset, v.margin_years
            )),
            Some(v) => out.push_str(&format!(
                "  [safe   ] {:34} margin {:+.1}y\n",
                a.asset, v.margin_years
            )),
            None => out.push_str(&format!("  [unknown] {:34} no lifetime signal\n", a.asset)),
        }
    }
    out
}

/// Human-readable CBOM summary: one line per algorithm, count + first hit.
fn summarize(bom: &Cbom) -> String {
    let mut out = String::new();
    let vuln = bom.quantum_vulnerable().count();
    out.push_str(&format!(
        "CBOM: {} assets, {} quantum-vulnerable\n",
        bom.assets.len(),
        vuln
    ));
    // First-seen order, grouped by algorithm.
    let mut groups: Vec<(String, usize, bool, String)> = Vec::new();
    for a in &bom.assets {
        match groups.iter_mut().find(|g| g.0 == a.algorithm) {
            Some(g) => g.1 += 1,
            None => {
                let loc = a
                    .evidence
                    .first()
                    .map(|e| e.location.clone())
                    .unwrap_or_default();
                groups.push((a.algorithm.clone(), 1, a.quantum_vulnerable, loc));
            }
        }
    }
    for (name, count, is_vuln, loc) in groups {
        let flag = if is_vuln { "Q-VULN" } else { "ok    " };
        out.push_str(&format!("  [{flag}] {name:16} x{count}  {loc}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn fixtures() -> String {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/demo-app")
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn scan_fixture_repo_succeeds() {
        assert_eq!(run(&args(&["scan", &fixtures()])), 0);
    }

    #[test]
    fn scan_json_succeeds() {
        assert_eq!(run(&args(&["scan", &fixtures(), "--json"])), 0);
    }

    #[test]
    fn scan_without_path_fails() {
        assert_eq!(run(&args(&["scan"])), 1);
    }

    #[test]
    fn scan_missing_dir_fails_closed() {
        assert_eq!(run(&args(&["scan", "definitely/not/here"])), 1);
    }

    #[test]
    fn unknown_command_and_no_args_fail() {
        assert_eq!(run(&args(&["frobnicate"])), 1);
        assert_eq!(run(&[]), 1);
        assert_eq!(run(&args(&["--help"])), 0);
    }

    #[test]
    fn summarize_flags_vulnerable_entries() {
        let bom = guernica_scan::scan_path(Path::new(&fixtures())).unwrap();
        let s = summarize(&bom);
        assert!(s.contains("Q-VULN"), "RSA must be flagged:\n{s}");
        assert!(s.contains("RSA"));
    }

    #[test]
    fn debt_command_scores_and_reports() {
        let exit = run(&args(&[
            "debt",
            &fixtures(),
            "--migration-years",
            "7",
            "--crqc-years",
            "1",
        ]));
        assert_eq!(exit, 0);
        let exit = run(&args(&[
            "debt",
            &fixtures(),
            "--migration-years",
            "7",
            "--crqc-years",
            "10",
            "--json",
        ]));
        assert_eq!(exit, 0);
    }

    #[test]
    fn debt_html_flag_renders_and_refuses_to_guess() {
        assert_eq!(
            run(&args(&[
                "debt",
                &fixtures(),
                "--migration-years",
                "7",
                "--crqc-years",
                "10",
                "--html",
            ])),
            0,
            "--html must render"
        );
        assert_eq!(
            run(&args(&[
                "debt",
                &fixtures(),
                "--migration-years",
                "7",
                "--crqc-years",
                "10",
                "--json",
                "--html",
            ])),
            1,
            "two serializations of one report: the user picks one"
        );
    }

    #[test]
    fn debt_command_rejects_missing_or_bad_flags() {
        assert_eq!(run(&args(&["debt", &fixtures()])), 1, "missing flags");
        assert_eq!(
            run(&args(&[
                "debt",
                &fixtures(),
                "--migration-years",
                "seven",
                "--crqc-years",
                "1"
            ])),
            1,
            "unparseable number"
        );
        assert_eq!(
            run(&args(&[
                "debt",
                &fixtures(),
                "--migration-years",
                "NaN",
                "--crqc-years",
                "1"
            ])),
            1,
            "NaN must not score"
        );
        assert_eq!(run(&args(&["debt"])), 1, "no path");
    }

    #[test]
    fn debt_text_marks_exposure_state() {
        let path = fixtures();
        let scenario = DebtScenario {
            migration_years: 7.0,
            crqc_years: 1.0,
        };
        let report = report_for_repo(Path::new(&path), scenario).unwrap();
        let text = debt_text(&report, &path, scenario);
        assert!(text.contains("BALANCE SHEET"));
        assert!(
            text.contains("EXPOSED"),
            "tight CRQC window exposes:\n{text}"
        );
    }
}
