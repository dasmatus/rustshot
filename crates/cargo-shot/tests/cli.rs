use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn cargo_shot() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cargo-shot"))
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|crates| crates.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos()
}

#[test]
fn help_exits_successfully() {
    let output = cargo_shot()
        .args(["shot", "--help"])
        .output()
        .expect("spawn cargo-shot");
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("cargo shot"), "{stderr}");
    assert!(stderr.contains("target/<bin>.mp4"), "{stderr}");
    assert!(stderr.contains("--dev"), "{stderr}");
    assert!(stderr.contains("release profile (default)"), "{stderr}");
}

#[test]
fn profile_flags_are_accepted_with_help() {
    for args in [
        ["shot", "--dev", "--help"].as_slice(),
        ["shot", "--debug", "--help"].as_slice(),
        ["shot", "--release", "--help"].as_slice(),
    ] {
        let output = cargo_shot().args(args).output().expect("spawn cargo-shot");
        assert!(
            output.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn parse_rejects_unknown_positional() {
    let output = cargo_shot()
        .args(["shot", "relay"])
        .output()
        .expect("spawn cargo-shot");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unexpected argument"), "{stderr}");
}

#[test]
fn binary_name_is_cargo_shot() {
    let path = PathBuf::from(env!("CARGO_BIN_EXE_cargo-shot"));
    assert_eq!(
        path.file_name().and_then(|name| name.to_str()),
        Some("cargo-shot")
    );
}

#[test]
fn multiple_film_crates_require_package_flag() {
    let root = workspace_root();
    let dir = std::env::temp_dir().join(format!("cargo-shot-multi-{}", stamp()));
    fs::create_dir_all(dir.join("alpha/src")).expect("alpha crate");
    fs::create_dir_all(dir.join("beta/src")).expect("beta crate");

    let rustshot = root.join("crates/rustshot");
    fs::write(
        dir.join("Cargo.toml"),
        "\
[workspace]
members = [\"alpha\", \"beta\"]
resolver = \"2\"
",
    )
    .expect("workspace manifest");
    write_film_crate(&dir.join("alpha"), "alpha", &rustshot);
    write_film_crate(&dir.join("beta"), "beta", &rustshot);

    let output = cargo_shot()
        .current_dir(&dir)
        .args(["shot"])
        .output()
        .expect("spawn cargo-shot");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("multiple film crates"), "{stderr}");
    assert!(stderr.contains("alpha"), "{stderr}");
    assert!(stderr.contains("beta"), "{stderr}");
    assert!(stderr.contains("-p"), "{stderr}");

    // A default that is not a film here is an error, not a silent fallback.
    let manifest = dir.join("Cargo.toml");
    let mut text = fs::read_to_string(&manifest).expect("manifest");
    text.push_str("\n[workspace.metadata.rustshot]\ndefault-film = \"gamma\"\n");
    fs::write(&manifest, text).expect("manifest");
    let output = cargo_shot()
        .current_dir(&dir)
        .args(["shot"])
        .output()
        .expect("spawn cargo-shot");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("gamma"), "{stderr}");

    let _ = fs::remove_dir_all(&dir);
}

fn write_film_crate(dir: &std::path::Path, name: &str, rustshot: &std::path::Path) {
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "\
[package]
name = \"{name}\"
version = \"0.1.0\"
edition = \"2021\"

[dependencies]
rustshot = {{ path = \"{}\" }}
",
            rustshot.display()
        ),
    )
    .expect("crate manifest");
    fs::write(dir.join("src/main.rs"), "fn main() {}\n").expect("crate main");
}
