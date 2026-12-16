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

use guernica_scan::Cbom;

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
     \x20 guernica debt <path> --migration-years <Y> --crqc-years <Z> [--json]\n\n\
     ORACLES:\n\
     \x20 output is generated from scans, never asserted from memory\n"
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

fn cmd_debt(_args: &[String]) -> i32 {
    eprintln!("guernica debt: not wired yet (pipeline lands next commit)");
    1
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
}
