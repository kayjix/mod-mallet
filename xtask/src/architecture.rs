//! Checks that the crates depend on each other only as the architecture
//! allows.
//!
//! The rules are explained in `docs/src/architecture/crates.md`. Keeping
//! them here as data means a pull request that bends the architecture has to
//! change this file, where a reviewer will see it.

use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::tools;

/// Prefix of the crates that belong to Mod Mallet itself.
const OWN_PREFIX: &str = "mallet-";

/// For each restricted crate, the workspace crates it may depend on.
///
/// Crates that are not listed (the engine, the shells and `xtask`) wire the
/// others together and may depend on anything.
const RULES: &[(&str, &[&str])] = &[
    ("mallet-core", &[]),
    ("mallet-analysis", &["mallet-core"]),
    ("mallet-messages", &["mallet-core"]),
    ("mallet-store", &["mallet-core"]),
    ("mallet-formats-bethesda", &[]),
    ("mallet-format-fomod", &["mallet-core"]),
    ("mallet-unpack", &[]),
    (
        "mallet-game-bethesda",
        &["mallet-core", "mallet-formats-bethesda"],
    ),
    ("mallet-source-vortex", &["mallet-core"]),
    ("mallet-source-mo2", &["mallet-core"]),
    ("mallet-knowledge", &["mallet-core"]),
];

/// The readers the fuzz crate in `fuzz/` may depend on. It is not a member of
/// the workspace (it needs a nightly compiler), so `cargo metadata` does not
/// list it and its manifest is read here instead.
const FUZZ_MAY_USE: &[&str] = &[
    "mallet-format-fomod",
    "mallet-formats-bethesda",
    "mallet-game-bethesda",
];

/// Crates that may depend on anything in the workspace.
const UNRESTRICTED: &[&str] = &["mallet-engine", "mallet-cli", "mallet-desktop", "xtask"];

pub(crate) fn check(root: &Path) -> Result<()> {
    let mut metadata = tools::cargo();
    metadata
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--no-deps"]);
    let json = tools::capture(metadata, "cargo metadata")?;
    let metadata: Value =
        serde_json::from_str(&json).context("cargo metadata printed invalid JSON")?;
    let packages = metadata
        .get("packages")
        .and_then(Value::as_array)
        .context("cargo metadata lists no packages")?;

    let mut violations = Vec::new();
    for package in packages {
        let Some(name) = package.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some((_, allowed)) = RULES.iter().find(|(restricted, _)| *restricted == name) else {
            if !UNRESTRICTED.contains(&name) {
                violations.push(format!(
                    "`{name}` is not covered by the architecture rules; add it to xtask/src/architecture.rs"
                ));
            }
            continue;
        };
        for dependency in own_dependencies(package) {
            if !allowed.contains(&dependency) {
                violations.push(format!("`{name}` must not depend on `{dependency}`"));
            }
        }
    }

    violations.extend(fuzz_violations(root));

    if violations.is_empty() {
        println!("{} crates respect the architecture rules", packages.len());
        Ok(())
    } else {
        bail!(
            "architecture rules violated (see docs/src/architecture/crates.md):\n  {}",
            violations.join("\n  ")
        );
    }
}

/// The workspace crates `package` depends on outside its tests.
fn own_dependencies(package: &Value) -> Vec<&str> {
    package
        .get("dependencies")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|dependency| dependency.get("kind").and_then(Value::as_str) != Some("dev"))
        .filter_map(|dependency| dependency.get("name").and_then(Value::as_str))
        .filter(|name| name.starts_with(OWN_PREFIX))
        .collect()
}

/// What is wrong with the manifest of the fuzz crate: it depends on a
/// workspace crate besides the readers it feeds, or is not kept out of the
/// workspace. Nothing if the folder does not exist.
fn fuzz_violations(root: &Path) -> Vec<String> {
    let Ok(manifest) = std::fs::read_to_string(root.join("fuzz").join("Cargo.toml")) else {
        return Vec::new();
    };
    check_fuzz_manifest(&manifest, root)
}

fn check_fuzz_manifest(manifest: &str, root: &Path) -> Vec<String> {
    let mut violations = Vec::new();
    for line in manifest.lines() {
        let Some((name, _)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if name.starts_with(OWN_PREFIX) && !FUZZ_MAY_USE.contains(&name) {
            violations.push(format!(
                "the fuzz crate must not depend on `{name}`; add it to FUZZ_MAY_USE only if it is a reader"
            ));
        }
    }
    let excluded = std::fs::read_to_string(root.join("Cargo.toml")).is_ok_and(|text| {
        text.lines()
            .any(|line| line.starts_with("exclude") && line.contains("\"fuzz\""))
    });
    if !excluded {
        violations.push("the root Cargo.toml must exclude `fuzz` from the workspace".to_owned());
    }
    violations
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fuzz_crate_may_feed_readers_only() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let readers =
            "mallet-formats-bethesda = { path = \"../crates/mallet-formats-bethesda\" }\n";
        assert_eq!(check_fuzz_manifest(readers, &root).len(), 0);
        let real =
            std::fs::read_to_string(root.join("fuzz").join("Cargo.toml")).unwrap_or_default();
        assert_eq!(check_fuzz_manifest(&real, &root), Vec::<String>::new());
        let engine = "mallet-engine = { path = \"../crates/mallet-engine\" }\n";
        assert_eq!(check_fuzz_manifest(engine, &root).len(), 1);
    }
}
