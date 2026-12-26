use crate::cli::ShotCli;
use crate::error::{Error, Result};
use crate::linker::LINKER_ENV;
use crate::meta::{resolve_package, FilmPackage};
use crate::process::run_inherit;
use crate::provision::{materialize_target_spec, TARGET_TRIPLE};
use crate::toolchain::{cargo_command, ensure_build_std_sources};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tracing::info;

pub fn run_shot(cli: &ShotCli) -> Result<()> {
    let package = resolve_package(cli.manifest_path.as_deref(), cli.package.as_deref())?;
    let target_dir = cli
        .target_dir
        .clone()
        .unwrap_or_else(|| package.target_directory.clone());

    if let Some(frame) = cli.still.as_deref() {
        return render_still(cli, &package, &target_dir, frame);
    }
    render_mp4(cli, &package, &target_dir)
}

fn render_mp4(cli: &ShotCli, package: &FilmPackage, target_dir: &Path) -> Result<()> {
    ensure_build_std_sources()?;
    let spec_dir = materialize_target_spec(target_dir)?;
    let linker = env::current_exe()
        .map_err(|err| Error::io(format!("failed to resolve cargo-shot path: {err}")))?;
    let profile = if cli.release { "release" } else { "debug" };

    info!(
        package = %package.name,
        target = TARGET_TRIPLE,
        "building film to mp4"
    );

    let mut command = cargo_command()?;
    command.arg("build");
    command.arg("-p").arg(&package.name);
    if cli.release {
        command.arg("--release");
    }
    if let Some(manifest) = cli.manifest_path.as_ref() {
        command.arg("--manifest-path").arg(manifest);
    }
    command.arg("--target-dir").arg(target_dir);
    command.arg("--target").arg(TARGET_TRIPLE);
    command.args(["-Z", "json-target-spec", "-Z", "build-std"]);
    command.args(&cli.cargo_args);
    command.current_dir(&package.workspace_root);
    command.env("RUST_TARGET_PATH", &spec_dir);
    command.env(LINKER_ENV, "1");
    command.env(
        "CARGO_TARGET_X86_64_UNKNOWN_RUSTSHOT_MP4_LINKER",
        linker.as_os_str(),
    );
    command.env(
        "CARGO_TARGET_X86_64_UNKNOWN_RUSTSHOT_MP4_RUSTFLAGS",
        "-Zunstable-options",
    );
    if !cli.sets.is_empty() {
        command.env("RUSTSHOT_SET", cli.sets.join("\n"));
    }
    run_inherit(&mut command)?;

    let artifact = target_dir
        .join(TARGET_TRIPLE)
        .join(profile)
        .join(format!("{}.mp4", package.bin));
    if !artifact.is_file() {
        return Err(Error::io(format!(
            "cargo finished but {} is missing",
            artifact.display()
        )));
    }

    let delivered = deliver(&artifact, cli.out.as_deref())?;
    info!(path = %delivered.display(), "wrote mp4");
    println!("{}", delivered.display());
    Ok(())
}

fn render_still(
    cli: &ShotCli,
    package: &FilmPackage,
    target_dir: &Path,
    frame: &str,
) -> Result<()> {
    let profile = if cli.release { "release" } else { "debug" };
    let mut command = cargo_command()?;
    command.arg("build");
    command.arg("-p").arg(&package.name);
    if cli.release {
        command.arg("--release");
    }
    if let Some(manifest) = cli.manifest_path.as_ref() {
        command.arg("--manifest-path").arg(manifest);
    }
    command.arg("--target-dir").arg(target_dir);
    command.args(&cli.cargo_args);
    command.current_dir(&package.workspace_root);
    run_inherit(&mut command)?;

    let binary = target_dir.join(profile).join(&package.bin);
    if !binary.is_file() {
        return Err(Error::io(format!(
            "host build finished but {} is missing",
            binary.display()
        )));
    }

    let out = cli.out.clone().unwrap_or_else(|| {
        target_dir.join(format!("{}-{}.png", package.bin, normalize_frame(frame)))
    });
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let mut film = Command::new(&binary);
    film.args([
        "--still",
        &out.to_string_lossy(),
        "--at",
        &normalize_at(frame),
    ]);
    cli.sets.iter().for_each(|assignment| {
        film.args(["--set", assignment]);
    });
    run_inherit(&mut film)?;
    info!(path = %out.display(), frame, "wrote still");
    println!("{}", out.display());
    Ok(())
}

fn deliver(artifact: &Path, out: Option<&Path>) -> Result<PathBuf> {
    match out {
        Some(path) => {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)?;
                }
            }
            fs::copy(artifact, path)?;
            Ok(path.to_path_buf())
        }
        None => Ok(artifact.to_path_buf()),
    }
}

fn normalize_frame(frame: &str) -> String {
    if frame.starts_with('f') || frame.ends_with("ms") || frame.ends_with('s') {
        frame.to_string()
    } else {
        format!("f{frame}")
    }
}

fn normalize_at(frame: &str) -> String {
    normalize_frame(frame)
}
