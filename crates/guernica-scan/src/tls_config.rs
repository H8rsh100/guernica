//! TLS configuration discovery: quantum-vulnerable cipher suites on disk.
//!
//! Scans nginx/OpenSSL-style configuration for cipher suite declarations
//! and splits each suite into tokens mapped to registry algorithms
//! (`ECDHE-RSA-AES128-GCM-SHA256` yields ECDH, RSA, and so on).
//!
//! v1 limits, stated honestly:
//! - OpenSSH/OpenVPN-style directives and IANA `TLS_...` names: not yet.
//! - `ssl_protocols` versions are context, not crypto assets: not emitted.
//! - Token mapping only; a suite we cannot tokenize maps to nothing rather
//!   than to a guess (AGENTS.md §3).

use crate::algorithm::registry;
use crate::cbom::{CryptoAsset, Evidence};

/// Cipher-suite token (uppercase) to canonical registry algorithm name.
/// Checked in order; `DES` maps to 3DES because OpenSSL's `DES-CBC3-SHA`
/// is Triple DES, the only DES variant still in the registry.
const TOKEN_MAP: &[(&str, &str)] = &[
    ("ECDHE", "ECDH"),
    ("ECDH", "ECDH"),
    ("DHE", "DH"),
    ("RSA", "RSA"),
    ("ECDSA", "ECDSA"),
    ("DSA", "DSA"),
    ("DES", "3DES"),
    ("SHA", "SHA-1"),
    ("RC4", "RC4"),
];

/// Scan one config file's content for cipher directives.
///
/// Directives recognized in v1: `ssl_ciphers` (nginx) and `ciphers =`
/// (OpenSSL-style). One asset per algorithm per line.
pub fn scan_tls_config(filename: &str, content: &str) -> Vec<CryptoAsset> {
    let reg = registry();
    let mut out = Vec::new();

    for (idx, line) in content.lines().enumerate() {
        let Some(value) = cipher_value(line) else {
            continue;
        };
        let mut seen: Vec<&str> = Vec::new();
        for suite in value.split(':').map(str::trim) {
            for token in suite.split('-') {
                let upper = token.to_ascii_uppercase();
                let Some((_, alg_name)) = TOKEN_MAP.iter().find(|(t, _)| *t == upper) else {
                    continue;
                };
                if seen.contains(alg_name) {
                    continue;
                }
                if let Some(alg) = reg.iter().find(|a| a.name == *alg_name) {
                    seen.push(alg_name);
                    out.push(CryptoAsset::from_algorithm(
                        alg,
                        Evidence {
                            kind: "tls-config".to_string(),
                            location: filename.to_string(),
                            line: Some(idx as u32 + 1),
                        },
                    ));
                }
            }
        }
    }
    out
}

/// Extract the cipher list value from a recognized directive line.
fn cipher_value(line: &str) -> Option<&str> {
    let t = line.trim();
    if let Some(rest) = t.strip_prefix("ssl_ciphers") {
        return rest.trim().trim_end_matches(';').trim_matches('"').into();
    }
    if let Some(rest) = t.strip_prefix("ciphers") {
        let rest = rest.trim_start().strip_prefix('=')?;
        return Some(rest.trim().trim_end_matches(';').trim_matches('"'));
    }
    // Ignore commented-out directives.
    if t.starts_with('#') || t.starts_with("//") {
        return None;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_yields_expected_algorithms() {
        let content = include_str!("../../../fixtures/demo-app/nginx.conf");
        let hits = scan_tls_config("nginx.conf", content);
        let mut names: Vec<&str> = hits.iter().map(|h| h.algorithm.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names, vec!["3DES", "ECDH", "ECDSA", "RSA", "SHA-1"]);
    }

    #[test]
    fn no_cipher_directive_yields_nothing() {
        let conf = "server {\n    listen 443;\n    ssl_protocols TLSv1.3;\n}\n";
        assert!(scan_tls_config("n.conf", conf).is_empty());
    }

    #[test]
    fn commented_directives_are_ignored() {
        let conf = "# ssl_ciphers ECDHE-RSA-AES128-GCM-SHA256;\n";
        assert!(scan_tls_config("n.conf", conf).is_empty());
    }

    #[test]
    fn sha256_is_not_sha1() {
        let conf = "ssl_ciphers AES128-GCM-SHA256;\n";
        let hits = scan_tls_config("n.conf", conf);
        assert!(hits.is_empty(), "SHA256 token must not map to SHA-1");
    }

    #[test]
    fn dedupes_within_a_line() {
        let conf = "ssl_ciphers ECDHE-RSA-AES128-GCM-SHA256:ECDHE-RSA-AES256-SHA384;\n";
        let hits = scan_tls_config("n.conf", conf);
        let ecdh_count = hits.iter().filter(|h| h.algorithm == "ECDH").count();
        assert_eq!(ecdh_count, 1, "one ECDH asset per line");
    }
}
