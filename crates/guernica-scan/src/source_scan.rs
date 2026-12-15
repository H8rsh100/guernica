//! Source sweep: find crypto where the code says so.
//!
//! v1 is deliberately a transparent line-oriented sweep over a known list of
//! algorithm names (AGENTS.md §3: auditable beats clever). False positives
//! are acceptable; silent misses are not, so every hit carries evidence.

use crate::algorithm::registry;
use crate::cbom::{CryptoAsset, Evidence};

/// Scan one file's content, returning assets for every registry hit.
///
/// A hit is a registry algorithm name appearing as a whole word, in a
/// case-insensitive match, outside comment lines.
pub fn scan_file(path: &str, content: &str) -> Vec<CryptoAsset> {
    let reg = registry();
    let mut out = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }
        for alg in &reg {
            if line_contains_word(&line.to_ascii_lowercase(), &alg.name.to_ascii_lowercase()) {
                out.push(CryptoAsset::from_algorithm(
                    alg,
                    Evidence {
                        kind: "source".to_string(),
                        location: path.to_string(),
                        line: Some(idx as u32 + 1),
                    },
                ));
            }
        }
    }
    out
}

/// Whole-word match against an already-lowercased haystack/needle.
fn line_contains_word(haystack: &str, needle: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = haystack[from..].find(needle) {
        let start = from + pos;
        let end = start + needle.len();
        let before_ok = start == 0 || !haystack.as_bytes()[start - 1].is_ascii_alphanumeric();
        let after_ok = end == haystack.len() || !haystack.as_bytes()[end].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        from = end;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_rsa_with_evidence() {
        let hits = scan_file("src/main.rs", "let key = rsa::generate(2048);");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].algorithm, "RSA");
        assert_eq!(hits[0].evidence[0].line, Some(1));
        assert_eq!(hits[0].evidence[0].location, "src/main.rs");
    }

    #[test]
    fn ignores_comments() {
        assert!(scan_file("a.rs", "// use RSA here").is_empty());
        assert!(scan_file("a.py", "# no RSA here").is_empty());
    }

    #[test]
    fn whole_word_only() {
        // "rsaes" must not match "RSA".
        assert!(scan_file("a.rs", "let rsaes = 1;").is_empty());
        // But "RSA-PKCS1" should (dash is a boundary).
        let hits = scan_file("a.rs", "let mode = RSA-PKCS1;");
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn case_insensitive() {
        let hits = scan_file("a.rs", "ecdsa::sign()");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].algorithm, "ECDSA");
    }

    #[test]
    fn multiple_hits_multiple_assets() {
        let src = "use rsa::Rsa;\nuse ecdsa::SigningKey;";
        let hits = scan_file("lib.rs", src);
        assert_eq!(hits.len(), 2);
    }
}
