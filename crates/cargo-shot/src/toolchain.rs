use crate::error::{Error, Result};
use crate::process::run_captured;
use std::env;
use std::path::PathBuf;
use std::process::Command;

pub const PINNED_NIGHTLY: &str = "nightly-2026-12-26";

pub fn cargo_command() -> Result<Command> {
    let mut command = Command::new(cargo_program());
    if !active_rustc_is_nightly()? {
        ensure_pinned_nightly()?;
        command.env("RUSTUP_TOOLCHAIN", PINNED_NIGHTLY);
    }
    Ok(command)
}

pub fn ensure_build_std_sources() -> Result<()> {
    if rust_src_present(selected_toolchain()?)? {
        Ok(())
    } else {
        Err(Error::cli(format!(
            "rust-src is required for the MP4 target; install it with `rustup component add rust-src --toolchain {PINNED_NIGHTLY}`"
        )))
    }
}

fn cargo_program() -> String {
    env::var("CARGO").unwrap_or_else(|_| "cargo".to_string())
}

fn rustc_program() -> String {
    env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string())
}

fn selected_toolchain() -> Result<Option<&'static str>> {
    if active_rustc_is_nightly()? {
        Ok(None)
    } else {
        Ok(Some(PINNED_NIGHTLY))
    }
}

fn active_rustc_is_nightly() -> Result<bool> {
    release_is_nightly(&rustc_program(), None)
}

fn release_is_nightly(rustc: &str, toolchain: Option<&str>) -> Result<bool> {
    let mut command = Command::new(rustc);
    if let Some(toolchain) = toolchain {
        command.env("RUSTUP_TOOLCHAIN", toolchain);
    }
    command.arg("-vV");
    let output = run_captured(&mut command)?;
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text
        .lines()
        .any(|line| line.starts_with("release:") && line.contains("nightly")))
}

fn rust_src_present(toolchain: Option<&str>) -> Result<bool> {
    let mut command = if toolchain.is_some() {
        Command::new("rustc")
    } else {
        Command::new(rustc_program())
    };
    if let Some(toolchain) = toolchain {
        command.env("RUSTUP_TOOLCHAIN", toolchain);
    }
    command.args(["--print", "sysroot"]);
    let output = run_captured(&mut command)?;
    let sysroot = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let core = PathBuf::from(sysroot).join("lib/rustlib/src/rust/library/core/src/lib.rs");
    Ok(core.is_file())
}

fn ensure_pinned_nightly() -> Result<()> {
    match release_is_nightly("rustc", Some(PINNED_NIGHTLY)) {
        Ok(true) => {
            if rust_src_present(Some(PINNED_NIGHTLY))? {
                Ok(())
            } else {
                Err(Error::cli(format!(
                    "toolchain {PINNED_NIGHTLY} is installed but rust-src is missing; run `rustup component add rust-src --toolchain {PINNED_NIGHTLY}`"
                )))
            }
        }
        Ok(false) | Err(_) => Err(Error::cli(format!(
            "the MP4 target needs nightly Rust with rust-src; install `{PINNED_NIGHTLY}` or run cargo shot from a crate that pins it in rust-toolchain.toml"
        ))),
    }
}
