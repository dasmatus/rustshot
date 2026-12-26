use crate::error::{Error, Result};
use crate::process::run_captured;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const LINKER_ENV: &str = "RUSTSHOT_AS_LINKER";

pub fn linker_mode_requested() -> bool {
    env::var_os(LINKER_ENV).is_some()
}

pub fn run_as_linker(args: impl IntoIterator<Item = String>) -> Result<()> {
    let args: Vec<String> = args.into_iter().collect();
    let out = find_output(&args);
    let cc = env::var("RUSTSHOT_CC").unwrap_or_else(|_| "cc".to_string());

    match out {
        Some(path) if path.ends_with(".mp4") => link_and_render(&cc, &args, Path::new(&path)),
        _ => {
            let status = Command::new(&cc)
                .args(&args)
                .status()
                .map_err(|err| Error::io(format!("failed to spawn {cc}: {err}")))?;
            if status.success() {
                Ok(())
            } else {
                Err(Error::process(cc, status, "host link failed"))
            }
        }
    }
}

fn link_and_render(cc: &str, args: &[String], out_path: &Path) -> Result<()> {
    let tmp_bin = filmbin_path(out_path);
    let link_args = rewrite_output(args, &tmp_bin)?;
    run_captured(Command::new(cc).args(&link_args))?;

    if !tmp_bin.is_file() {
        return Err(Error::io(format!(
            "host link succeeded but {} is missing",
            tmp_bin.display()
        )));
    }
    let mut perms = fs::metadata(&tmp_bin)?.permissions();
    perms.set_mode(perms.mode() | 0o111);
    fs::set_permissions(&tmp_bin, perms)?;

    let mut film = Command::new(&tmp_bin);
    film.env("RUSTSHOT_MP4_OUT", out_path);
    run_captured(&mut film)?;

    let _ = fs::remove_file(&tmp_bin);
    if out_path.is_file() {
        Ok(())
    } else {
        Err(Error::io(format!(
            "film binary exited 0 but did not write {}",
            out_path.display()
        )))
    }
}

fn filmbin_path(out_path: &Path) -> PathBuf {
    let name = out_path
        .file_name()
        .map(|name| format!("{}.filmbin", name.to_string_lossy()))
        .unwrap_or_else(|| "film.filmbin".to_string());
    out_path.with_file_name(name)
}

fn find_output(args: &[String]) -> Option<String> {
    args.iter().enumerate().find_map(|(i, arg)| {
        if arg == "-o" {
            args.get(i + 1).cloned()
        } else if let Some(path) = arg.strip_prefix("-o") {
            if path.is_empty() {
                None
            } else {
                Some(path.to_string())
            }
        } else {
            None
        }
    })
}

fn rewrite_output(args: &[String], new_out: &Path) -> Result<Vec<String>> {
    let new_out = new_out.to_string_lossy().into_owned();
    let mut rewritten = Vec::with_capacity(args.len());
    let mut replaced = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "-o" {
            rewritten.push("-o".to_string());
            rewritten.push(new_out.clone());
            let _ = iter.next();
            replaced = true;
        } else if arg.starts_with("-o") && arg != "-o" {
            rewritten.push(format!("-o{new_out}"));
            replaced = true;
        } else {
            rewritten.push(arg.clone());
        }
    }
    if replaced {
        Ok(rewritten)
    } else {
        Err(Error::cli("link line is missing -o <artifact>"))
    }
}
