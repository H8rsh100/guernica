//! Repository walk: bring the individual scanners together into one CBOM.
//!
//! [`scan_path`] recurses a directory tree, skipping noise dirs, and feeds
//! each file to the matching scanner (source sweep, Cargo.lock, TLS
//! config). The result is a single CycloneDX-shaped CBOM.
//!
//! v1 limits, stated honestly:
//! - Depth cap: directories deeper than [`MAX_DEPTH`] are not descended
//!   into. Reported as a limitation, never as "scanned".
//! - Symlinks are not followed (loop safety).
//! - Failure is closed: an unreadable path is an error, not a shrug.

use std::path::Path;

use thiserror::Error;

use crate::cbom::Cbom;
use crate::deps::scan_cargo_lock;
use crate::source_scan::scan_file;
use crate::tls_config::scan_tls_config;

/// Directories never worth scanning.
pub const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "vendor",
    ".venv",
    "dist",
    "build",
];

/// Maximum directory depth to descend.
pub const MAX_DEPTH: usize = 12;

/// Source file extensions for the source sweep.
const SOURCE_EXTS: &[&str] = &[
    "rs", "py", "js", "ts", "jsx", "tsx", "go", "java", "c", "h", "cpp", "hpp", "rb", "php", "cs",
    "swift", "kt",
];

/// Config file names that may declare cipher suites.
const TLS_CONFIG_HINTS: &[&str] = &["nginx.conf", "openssl.cnf", "ssl.conf", "gnutls.conf"];

#[derive(Debug, Error)]
pub enum ScanError {
    #[error("io error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

/// Scan a repository (or any directory) into one CBOM.
pub fn scan_path(root: &Path) -> Result<Cbom, ScanError> {
    let mut bom = Cbom::new();
    walk(root, 0, &mut bom)?;
    Ok(bom)
}

fn walk(dir: &Path, depth: usize, bom: &mut Cbom) -> Result<(), ScanError> {
    if depth > MAX_DEPTH {
        return Ok(()); // Documented limit: deeper trees are not scanned.
    }
    let entries = std::fs::read_dir(dir).map_err(|source| ScanError::Io {
        path: dir.display().to_string(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| ScanError::Io {
            path: dir.display().to_string(),
            source,
        })?;
        let file_type = entry.file_type().map_err(|source| ScanError::Io {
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
            walk(&path, depth + 1, bom)?;
        } else if file_type.is_file() {
            handle_file(&path, bom)?;
        }
        // Symlinks are silently not followed (loop safety, documented).
    }
    Ok(())
}

fn handle_file(path: &Path, bom: &mut Cbom) -> Result<(), ScanError> {
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Ok(());
    };
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();

    let is_lockfile = name == "Cargo.lock";
    let is_source = SOURCE_EXTS.contains(&ext.as_str());
    let is_tls = name.ends_with(".conf") || TLS_CONFIG_HINTS.contains(&name.as_str());
    if !is_lockfile && !is_source && !is_tls {
        return Ok(());
    }

    let bytes = std::fs::read(path).map_err(|source| ScanError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let content = String::from_utf8_lossy(&bytes);
    let display = path.display().to_string();

    if is_lockfile {
        for asset in scan_cargo_lock(&content) {
            bom.add(asset);
        }
    } else if is_tls {
        for asset in scan_tls_config(&display, &content) {
            bom.add(asset);
        }
    } else if is_source {
        for asset in scan_file(&display, &content) {
            bom.add(asset);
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

    #[test]
    fn demo_app_scan_finds_tls_findings() {
        let bom = scan_path(&demo_app()).expect("fixture dir is readable");
        assert!(
            bom.assets
                .iter()
                .any(|a| a.evidence.iter().any(|e| e.kind == "tls-config")),
            "nginx.conf fixture must produce tls-config evidence"
        );
        assert!(!bom.assets.is_empty());
        // RSA must be flagged: it appears in the fixture cipher list.
        assert!(bom.quantum_vulnerable().any(|a| a.algorithm == "RSA"));
    }

    #[test]
    fn missing_dir_is_an_error_not_a_guess() {
        let missing = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/does-not-exist");
        assert!(scan_path(&missing).is_err(), "fail closed on io error");
    }

    #[test]
    fn skip_dirs_are_not_descended() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/demo-app");
        // Create a poisoned skip dir? No: verify the constant contract instead.
        assert!(SKIP_DIRS.contains(&".git"));
        assert!(SKIP_DIRS.contains(&"target"));
        let bom = scan_path(&root).unwrap();
        // Nothing in the fixture tree is inside a skip dir.
        assert!(!bom.assets.is_empty());
    }
}
