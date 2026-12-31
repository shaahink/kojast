//! Rules of `docs/engineering.md` sections 2 and 3 about packages, read from `cargo
//! metadata`: what may be depended on, under which licences, and which compiler.

use std::error::Error;
use std::process::Command;

use serde_json::Value;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Our packages and what each may depend on directly. A new name is the owner's
/// decision, and gets a line in `docs/engineering.md` section 3.
#[rustfmt::skip]
const MAY_USE: &[(&str, &[&str])] = &[
    ("kojast", &["kojast-core", "rustix", "serde", "serde_json", "windows-sys"]),
    ("kojast-core", &["memchr", "serde"]),
    ("xtask", &["serde_json"]),
];

#[rustfmt::skip]
const LICENCES: &[&str] = &[
    "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "Unicode-3.0",
    "Unicode-DFS-2016",
];

/// Every package in `Cargo.lock`, for all systems.
fn packages() -> Result<Vec<Value>> {
    let cargo = std::env::var_os("CARGO").unwrap_or("cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--locked", "--format-version", "1"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    let mut metadata: Value = serde_json::from_slice(&output.stdout)?;
    match metadata["packages"].take() {
        Value::Array(packages) => Ok(packages),
        _ => Err("cargo metadata lists no packages".into()),
    }
}

/// Our own, without the throwaway ones.
fn is_ours(package: &Value) -> bool {
    let manifest = package["manifest_path"].as_str().unwrap_or("");
    package["source"].is_null() && !manifest.replace('\\', "/").contains("/spikes/")
}

/// The direct dependencies of a package that it may not have, of every kind.
fn not_allowed(package: &Value) -> Vec<String> {
    let name = package["name"].as_str().unwrap_or("");
    let listed = MAY_USE.iter().find(|(ours, _)| *ours == name);
    let Some((_, may_use)) = listed else {
        return vec![format!("{name} is not on the list of our packages")];
    };
    let uses = package["dependencies"].as_array().into_iter().flatten();
    uses.filter_map(|used| used["name"].as_str())
        .filter(|used| !may_use.contains(used))
        .map(|used| format!("{name} may not depend on {used}"))
        .collect()
}

/// Whether a licence expression can be met with the licences of the list alone. One that
/// is not understood cannot.
fn is_permissive(expression: &str) -> bool {
    let spaced = expression.replace('(', " ( ").replace(')', " ) ");
    let mut words: Vec<&str> = spaced.split_whitespace().rev().collect();
    either(&mut words) && words.is_empty()
}

/// The parts of an expression, taken off the end of `words`: `AND` binds before `OR`.
fn either(words: &mut Vec<&str>) -> bool {
    let mut met = both(words);
    while words.pop_if(|word| *word == "OR").is_some() {
        met |= both(words);
    }
    met
}

fn both(words: &mut Vec<&str>) -> bool {
    let mut met = one(words);
    while words.pop_if(|word| *word == "AND").is_some() {
        met &= one(words);
    }
    met
}

fn one(words: &mut Vec<&str>) -> bool {
    match words.pop() {
        Some("(") => either(words) & (words.pop() == Some(")")),
        Some(licence) => {
            // With an exception it is another licence, and none such is listed.
            let has_exception = words.pop_if(|word| *word == "WITH").is_some();
            !(has_exception && words.pop().is_some()) && LICENCES.contains(&licence)
        }
        None => false,
    }
}

#[test]
fn direct_dependencies_are_listed() -> Result<()> {
    let packages = packages()?;
    let ours: Vec<&Value> = packages.iter().filter(|package| is_ours(package)).collect();
    let wrong: Vec<String> = ours
        .iter()
        .flat_map(|package| not_allowed(package))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(ours.len(), MAY_USE.len(), "a listed package is gone");
    Ok(())
}

#[test]
fn licences_are_permissive() -> Result<()> {
    let packages = packages()?;
    let licence = |package: &Value| package["license"].as_str().unwrap_or("none").to_string();
    let wrong: Vec<String> = packages
        .iter()
        .filter(|package| !is_permissive(&licence(package)))
        .map(|package| format!("{}: licence {}", package["name"], licence(package)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(packages.len() > 10, "only {} packages", packages.len());
    Ok(())
}

#[test]
fn rust_version_is_the_toolchain() -> Result<()> {
    let toolchain = include_str!("../../rust-toolchain.toml");
    let channel = toolchain
        .lines()
        .find_map(|line| line.strip_prefix("channel = "));
    let channel = channel
        .ok_or("rust-toolchain.toml names no channel")?
        .trim_matches('"');
    for package in packages()?.iter().filter(|package| is_ours(package)) {
        let (name, version) = (&package["name"], &package["rust_version"]);
        assert_eq!(
            version, channel,
            "rust-version of {name}, and the toolchain"
        );
    }
    Ok(())
}

/// The line in this section of a manifest that gives the version.
fn version_in<'a>(manifest: &'a str, section: &str) -> Option<&'a str> {
    let lines = manifest.lines().skip_while(|line| *line != section).skip(1);
    lines
        .take_while(|line| !line.starts_with('['))
        .find(|line| line.starts_with("version"))
}

/// What breaks the rule of `docs/versions.md`: the number stands in the root manifest, our
/// packages take it from there, and the desktop, a workspace of its own, repeats it.
fn wrong_versions(root: &str, members: &[&str], desktop: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    let version = version_in(root, "[workspace.package]");
    if version.is_none() {
        wrong.push("the root manifest gives no version".to_string());
    }
    for member in members {
        let theirs = version_in(member, "[package]");
        if theirs != Some("version.workspace = true") {
            wrong.push(format!("a package has a number of its own: {theirs:?}"));
        }
    }
    let theirs = version_in(desktop, "[package]");
    if theirs != version {
        wrong.push(format!("desktop has {theirs:?}, the root {version:?}"));
    }
    wrong
}

#[test]
fn the_repository_has_one_version() {
    let members = [
        include_str!("../../crates/kojast/Cargo.toml"),
        include_str!("../../crates/kojast-core/Cargo.toml"),
        include_str!("../Cargo.toml"),
    ];
    let root = include_str!("../../Cargo.toml");
    let wrong = wrong_versions(root, &members, include_str!("../../desktop/Cargo.toml"));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    // The rule sees each way to break it.
    let root = "[workspace.package]\nversion = \"1.2.3\"\n";
    let own = |version: &str| format!("[package]\nname = \"a\"\n{version}\n[lints]\n");
    let (taken, same) = (own("version.workspace = true"), own("version = \"1.2.3\""));
    assert!(wrong_versions(root, &[&taken], &same).is_empty());
    let older = own("version = \"1.2.2\"");
    assert_eq!(wrong_versions(root, &[&taken], &older).len(), 1);
    assert_eq!(wrong_versions(root, &[&same], &same).len(), 1);
    assert_eq!(wrong_versions("[workspace]\n", &[&taken], &same).len(), 2);
}

/// The number of the protocol in the text of a source file.
fn protocol_in(source: &str) -> Option<&str> {
    let start = "pub const PROTOCOL: u32 = ";
    let number = source.lines().find_map(|line| line.strip_prefix(start));
    number?.strip_suffix(';')
}

/// The desktop window has a constant of its own, and refuses an engine of another number.
#[test]
fn the_desktop_speaks_the_protocol_of_the_engine() {
    let engine = protocol_in(include_str!("../../crates/kojast/src/protocol.rs"));
    let desktop = protocol_in(include_str!("../../desktop/src/answers.rs"));
    assert!(engine.is_some(), "protocol.rs has no number");
    assert_eq!(engine, desktop, "the engine's number, and the desktop's");

    let other = "//! a\npub const PROTOCOL: u32 = 2;\n";
    assert_eq!(protocol_in(other), Some("2"));
    assert_eq!(protocol_in("const PROTOCOLS: u32 = 2;"), None);
}

#[test]
fn a_dependency_that_is_not_listed_is_seen() {
    let uses = |name: &str, used: &str| {
        not_allowed(&serde_json::json!({"name": name, "dependencies": [{"name": used}]}))
    };
    assert!(uses("kojast", "serde").is_empty());
    assert_eq!(uses("kojast", "rayon"), ["kojast may not depend on rayon"]);
    assert_eq!(uses("xtask", "kojast"), ["xtask may not depend on kojast"]);
    assert_eq!(
        uses("new", "serde"),
        ["new is not on the list of our packages"]
    );
}

#[test]
#[rustfmt::skip]
fn a_licence_that_is_not_permissive_is_seen() {
    for good in [
        "MIT", "Unlicense OR MIT", "(MIT OR Apache-2.0) AND Unicode-3.0",
        "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT", "MIT OR GPL-3.0-only AND ISC",
    ] {
        assert!(is_permissive(good), "{good}");
    }
    for bad in [
        "", "none", "GPL-3.0-only", "MIT AND GPL-3.0-only", "(MIT OR GPL-3.0-only) AND MPL-2.0",
        "Apache-2.0 WITH LLVM-exception", "MIT/Apache-2.0", "(MIT", "MIT ISC",
    ] {
        assert!(!is_permissive(bad), "{bad}");
    }
}
