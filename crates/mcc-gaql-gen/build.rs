use std::path::Path;
use std::process::Command;

fn main() {
    // Generate GIT_HASH
    let git_hash = get_git_hash();
    println!("cargo:rustc-env=GIT_HASH={}", git_hash);
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/index");
    println!("cargo:rerun-if-changed=../../resources/domain_knowledge.md");

    // Generate BUILD_TIME (ISO 8601 UTC)
    let build_time = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    println!("cargo:rustc-env=BUILD_TIME={}", build_time);

    // Embed the googleads-rs rev pinned in the workspace Cargo.lock so the proto
    // docs cache can be keyed to it rather than to whatever checkout is found.
    println!("cargo:rerun-if-changed=../../Cargo.lock");
    if let Some(rev) = googleads_rs_rev() {
        println!("cargo:rustc-env=MCC_GAQL_GOOGLEADS_RS_REV={}", rev);
    }
}

/// googleads-rs git rev pinned in the workspace Cargo.lock
/// (`source = "git+https://github.com/mhuang74/googleads-rs?rev=<sha>#<sha>"`).
fn googleads_rs_rev() -> Option<String> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").ok()?;
    let lock = std::fs::read_to_string(Path::new(&manifest_dir).join("../../Cargo.lock")).ok()?;
    let mut in_package = false;
    for line in lock.lines().map(str::trim) {
        if line == "[[package]]" {
            in_package = false;
        } else if line == "name = \"googleads-rs\"" {
            in_package = true;
        } else if in_package && line.starts_with("source = \"") {
            let rev = line.split('#').nth(1).unwrap_or("").trim_end_matches('"');
            if rev.len() >= 7 && rev.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(rev.to_string());
            }
        }
    }
    None
}

/// Get the short git hash, with optional -dirty suffix
fn get_git_hash() -> String {
    // Get the git hash
    let output = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output();

    let git_hash = match output {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }
        _ => "unknown".to_string(),
    };

    // Check for uncommitted changes
    let dirty_output = Command::new("git").args(["status", "--porcelain"]).output();

    let is_dirty = match dirty_output {
        Ok(output) => !output.stdout.is_empty(),
        _ => false,
    };

    if is_dirty {
        format!("{}-dirty", git_hash)
    } else {
        git_hash
    }
}
