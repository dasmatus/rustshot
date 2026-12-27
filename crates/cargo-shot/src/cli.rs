use crate::error::{Error, Result};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct ShotCli {
    pub package: Option<String>,
    pub bin: Option<String>,
    pub release: bool,
    pub out: Option<PathBuf>,
    pub still: Option<String>,
    pub sets: Vec<String>,
    pub manifest_path: Option<PathBuf>,
    pub target_dir: Option<PathBuf>,
    pub cargo_args: Vec<String>,
    pub help: bool,
}

impl Default for ShotCli {
    fn default() -> Self {
        Self {
            package: None,
            bin: None,
            release: true,
            out: None,
            still: None,
            sets: Vec::new(),
            manifest_path: None,
            target_dir: None,
            cargo_args: Vec::new(),
            help: false,
        }
    }
}

impl ShotCli {
    pub fn parse<I, S>(args: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut args: Vec<String> = args
            .into_iter()
            .map(|arg| arg.as_ref().to_string())
            .collect();
        if args.first().map(String::as_str) == Some("shot") {
            args.remove(0);
        }
        Self::parse_flags(args.into_iter())
    }

    fn parse_flags(iter: impl Iterator<Item = String>) -> Result<Self> {
        let mut cli = Self::default();
        let mut iter = iter.peekable();
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "-h" | "--help" => cli.help = true,
                "-p" | "--package" => {
                    cli.package = Some(next_value(&mut iter, &arg)?);
                }
                "--bin" => {
                    cli.bin = Some(next_value(&mut iter, "--bin")?);
                }
                "--release" | "-r" => cli.release = true,
                "--dev" | "--debug" => cli.release = false,
                "--out" => cli.out = Some(PathBuf::from(next_value(&mut iter, "--out")?)),
                "--still" => cli.still = Some(next_value(&mut iter, "--still")?),
                "--set" => cli.sets.push(next_value(&mut iter, "--set")?),
                "--manifest-path" => {
                    cli.manifest_path =
                        Some(PathBuf::from(next_value(&mut iter, "--manifest-path")?));
                }
                "--target-dir" => {
                    cli.target_dir = Some(PathBuf::from(next_value(&mut iter, "--target-dir")?));
                }
                other if other.starts_with("--set=") => {
                    cli.sets
                        .push(other.trim_start_matches("--set=").to_string());
                }
                other if other.starts_with("--out=") => {
                    cli.out = Some(PathBuf::from(other.trim_start_matches("--out=")));
                }
                other if other.starts_with("--still=") => {
                    cli.still = Some(other.trim_start_matches("--still=").to_string());
                }
                other if other.starts_with("--package=") => {
                    cli.package = Some(other.trim_start_matches("--package=").to_string());
                }
                other if other.starts_with("--bin=") => {
                    cli.bin = Some(other.trim_start_matches("--bin=").to_string());
                }
                other if other.starts_with("--manifest-path=") => {
                    cli.manifest_path =
                        Some(PathBuf::from(other.trim_start_matches("--manifest-path=")));
                }
                other if other.starts_with("--target-dir=") => {
                    cli.target_dir = Some(PathBuf::from(other.trim_start_matches("--target-dir=")));
                }
                other if other.starts_with('-') => {
                    cli.cargo_args.push(other.to_string());
                    if takes_value(other) {
                        cli.cargo_args.push(next_value(&mut iter, other)?);
                    }
                }
                other => {
                    return Err(Error::cli(format!("unexpected argument `{other}`")));
                }
            }
        }
        Ok(cli)
    }
}

fn next_value(
    iter: &mut std::iter::Peekable<impl Iterator<Item = String>>,
    flag: &str,
) -> Result<String> {
    iter.next()
        .ok_or_else(|| Error::cli(format!("{flag} requires a value")))
}

fn takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "--features"
            | "--profile"
            | "--jobs"
            | "-j"
            | "--target"
            | "--config"
            | "-Z"
            | "--color"
            | "--message-format"
            | "--example"
            | "--exclude"
            | "--target-dir"
    )
}

pub fn print_help() {
    eprintln!(
        "\
Build a Rustshot film crate into an MP4.

Usage:
  cargo shot
  cargo shot [-p <pkg>] [--dev] [--out <path>] [--still <frame>] [--set key=value]

Bare `cargo shot` selects the film crate, builds it in release mode, and writes
target/<bin>.mp4.

Flags:
  -p, --package <pkg>     Package to build (auto-detected if omitted)
  --bin <name>            Binary target to build
  --release               Build with the release profile (default)
  --dev, --debug          Build with the debug profile
  --out <path>            Copy the MP4 or still to this path
                          (default: target/<bin>.mp4)
  --still <frame>         Write a PNG still (fN, N, Nms, or Ns) instead of an MP4
  --set key=value         Typed film parameter override
  --manifest-path <path>  Path to Cargo.toml
  --target-dir <path>     Cargo target directory
  -h, --help              Show this message

Other Cargo selection flags such as --offline, --locked, --features, and -v
are forwarded to cargo.
"
    );
}
