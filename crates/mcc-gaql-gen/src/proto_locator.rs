//! Proto file locator for googleads-rs proto files.
//!
//! This module locates the proto files from the googleads-rs crate, which contain
//! authoritative field-level documentation for the Google Ads API.

use anyhow::Result;
use mcc_gaql_common::GOOGLEADS_API_VERSION;
use std::path::{Path, PathBuf};

/// googleads-rs git rev pinned in Cargo.lock at build time (`build.rs`).
/// `None` when the build script could not read the lock file.
pub fn pinned_rev() -> Option<&'static str> {
    option_env!("MCC_GAQL_GOOGLEADS_RS_REV")
}

/// Locates the googleads-rs proto directory containing the current API version's proto files.
///
/// Tries multiple strategies in order:
/// 1. Check if googleads-rs is a path dependency
/// 2. Find in cargo git cache
/// 3. Use environment variable override
pub fn find_googleads_proto_dir() -> Result<PathBuf> {
    // Strategy 1: Check for environment variable override
    if let Ok(proto_dir) = std::env::var("GOOGLEADS_PROTO_DIR") {
        let path = PathBuf::from(proto_dir);
        if path.exists() {
            return Ok(path);
        }
    }

    // Strategy 2: Check cargo git cache
    if let Some(path) = find_in_cargo_cache() {
        return Ok(path);
    }

    anyhow::bail!(
        "Could not locate googleads-rs proto files. \n\
         Either set GOOGLEADS_PROTO_DIR environment variable, or ensure \n\
         googleads-rs dependency is fetched. Proto files should be in: \n\
         $CARGO_HOME/git/checkouts/googleads-rs-*/proto/google/ads/googleads/{}/",
        GOOGLEADS_API_VERSION
    )
}

/// Attempts to find proto directory in cargo git cache.
fn find_in_cargo_cache() -> Option<PathBuf> {
    // Get cargo home directory
    let cargo_home = if let Ok(home) = std::env::var("CARGO_HOME") {
        PathBuf::from(home)
    } else if let Some(home) = dirs::home_dir() {
        home.join(".cargo")
    } else {
        return None;
    };

    let checkouts_dir = cargo_home.join("git/checkouts");

    if !checkouts_dir.exists() {
        return None;
    }

    let mut candidates: Vec<(PathBuf, String)> = Vec::new();
    for entry in std::fs::read_dir(&checkouts_dir).ok()?.flatten() {
        let dir_name = entry.file_name().to_string_lossy().to_string();
        if !dir_name.starts_with("googleads-rs-") {
            continue;
        }
        // Cargo git checkouts have an extra subdirectory (the short rev)
        // e.g., googleads-rs-8474eea31d345ffd/c24dbfb/proto/...
        if let Ok(subdirs) = std::fs::read_dir(entry.path()) {
            for subdir in subdirs.flatten() {
                let proto_path = subdir.path().join(format!(
                    "proto/google/ads/googleads/{GOOGLEADS_API_VERSION}"
                ));
                if proto_path.exists() {
                    candidates.push((proto_path, subdir.file_name().to_string_lossy().to_string()));
                }
            }
        }
    }

    select_checkout(candidates, pinned_rev())
}

/// Pick the proto directory belonging to the pinned googleads-rs rev. Cargo
/// keeps checkouts of previous revs side by side, so without this preference a
/// parse after an upgrade can silently use the previous upgrade's protos.
/// Returns `None` when the pin is known but its checkout is absent (the caller
/// then bails with the `GOOGLEADS_PROTO_DIR` hint) and the first candidate when
/// the pin is unknown.
fn select_checkout(candidates: Vec<(PathBuf, String)>, pinned: Option<&str>) -> Option<PathBuf> {
    match pinned {
        Some(pinned) => candidates
            .into_iter()
            .find(|(_, commit)| pinned.starts_with(commit.as_str()))
            .map(|(path, _)| path),
        None => candidates.into_iter().next().map(|(path, _)| path),
    }
}

/// Returns the path to a specific proto subdirectory.
pub fn get_resources_dir(proto_root: &Path) -> Result<PathBuf> {
    let resources = proto_root.join("resources");
    if !resources.exists() {
        anyhow::bail!("Resources directory not found at {:?}", resources);
    }
    Ok(resources)
}

/// Returns the path to the enums proto subdirectory.
pub fn get_enums_dir(proto_root: &Path) -> Result<PathBuf> {
    let enums = proto_root.join("enums");
    if !enums.exists() {
        anyhow::bail!("Enums directory not found at {:?}", enums);
    }
    Ok(enums)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_select_checkout_prefers_pinned_rev() {
        let candidates = vec![
            (PathBuf::from("/checkouts/a84d547"), "a84d547".to_string()),
            (PathBuf::from("/checkouts/0a563c5"), "0a563c5".to_string()),
        ];
        assert_eq!(
            select_checkout(
                candidates.clone(),
                Some("0a563c5a785fa76cf7cf58f6f3e3eb52f614c91a")
            ),
            Some(PathBuf::from("/checkouts/0a563c5"))
        );
        assert_eq!(select_checkout(candidates.clone(), Some("fffffff")), None);
        assert_eq!(
            select_checkout(candidates, None),
            Some(PathBuf::from("/checkouts/a84d547"))
        );
    }

    /// Checks if proto files are available (googleads-rs dependency fetched)
    fn proto_files_available() -> bool {
        find_googleads_proto_dir().is_ok()
    }

    #[test]
    #[ignore = "requires googleads-rs proto files to be fetched (not available in CI)"]
    fn test_find_googleads_proto_dir() {
        // This test requires the googleads-rs crate to be in cargo's git cache
        let result = find_googleads_proto_dir();
        if let Ok(path) = result {
            assert!(path.exists());
            assert!(path.join("resources").exists());
            assert!(path.join("enums").exists());
        }
    }

    #[test]
    #[ignore = "requires googleads-rs proto files to be fetched (not available in CI)"]
    fn test_proto_dir_structure() {
        // Skip this test in CI where proto files aren't available
        if !proto_files_available() {
            eprintln!("Skipping test: googleads-rs proto files not available");
            return;
        }

        let proto_dir = find_googleads_proto_dir().expect("Proto dir should exist");
        let resources = get_resources_dir(&proto_dir).expect("Resources dir should exist");
        let enums = get_enums_dir(&proto_dir).expect("Enums dir should exist");

        // Check expected file counts
        let resource_files: Vec<_> = std::fs::read_dir(resources)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().map_or(false, |ext| ext == "proto"))
            .collect();

        let enum_files: Vec<_> = std::fs::read_dir(enums)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().map_or(false, |ext| ext == "proto"))
            .collect();

        // Per spec: 182 resources, 360 enums
        assert!(
            resource_files.len() > 100,
            "Should have >100 resource protos"
        );
        assert!(enum_files.len() > 200, "Should have >200 enum protos");
    }
}
