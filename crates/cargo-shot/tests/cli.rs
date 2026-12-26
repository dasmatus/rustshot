use std::path::PathBuf;
use std::process::Command;

fn cargo_shot() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cargo-shot"))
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
