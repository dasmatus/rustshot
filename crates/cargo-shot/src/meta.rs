use crate::error::{Error, Result};
use crate::process::run_captured;
use crate::toolchain::cargo_command;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_root: PathBuf,
    target_directory: PathBuf,
}

#[derive(Debug, Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
    targets: Vec<Target>,
}

#[derive(Debug, Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct FilmPackage {
    pub name: String,
    pub bin: String,
    pub workspace_root: PathBuf,
    pub target_directory: PathBuf,
}

pub fn resolve_package(manifest_path: Option<&Path>, package: Option<&str>) -> Result<FilmPackage> {
    let mut command = cargo_command()?;
    command.args(["metadata", "--format-version", "1", "--no-deps"]);
    if let Some(path) = manifest_path {
        command.arg("--manifest-path").arg(path);
    }
    let output = run_captured(&mut command)?;
    let metadata: Metadata = serde_json::from_slice(&output.stdout)
        .map_err(|err| Error::meta(format!("failed to parse cargo metadata: {err}")))?;

    let selected = if let Some(name) = package {
        metadata
            .packages
            .iter()
            .find(|pkg| pkg.name == name)
            .ok_or_else(|| Error::meta(format!("package `{name}` was not found")))?
    } else {
        select_default_package(&metadata, manifest_path)?
    };

    let bin = selected
        .targets
        .iter()
        .find(|target| target.kind.iter().any(|kind| kind == "bin"))
        .map(|target| target.name.clone())
        .ok_or_else(|| {
            Error::meta(format!(
                "package `{}` has no binary target to render",
                selected.name
            ))
        })?;

    Ok(FilmPackage {
        name: selected.name.clone(),
        bin,
        workspace_root: metadata.workspace_root,
        target_directory: metadata.target_directory,
    })
}

fn select_default_package<'a>(
    metadata: &'a Metadata,
    manifest_path: Option<&Path>,
) -> Result<&'a Package> {
    if let Some(path) = manifest_path {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if let Some(pkg) = metadata.packages.iter().find(|pkg| {
            pkg.manifest_path
                .canonicalize()
                .unwrap_or_else(|_| pkg.manifest_path.clone())
                == canonical
        }) {
            return Ok(pkg);
        }
    }

    let cwd = std::env::current_dir()?;
    if let Some(pkg) = metadata.packages.iter().find(|pkg| {
        pkg.manifest_path
            .parent()
            .map(|dir| cwd.starts_with(dir) && dir != metadata.workspace_root)
            .unwrap_or(false)
    }) {
        return Ok(pkg);
    }

    let bins: Vec<&Package> = metadata
        .packages
        .iter()
        .filter(|pkg| {
            pkg.targets
                .iter()
                .any(|target| target.kind.iter().any(|kind| kind == "bin"))
        })
        .collect();
    match bins.as_slice() {
        [only] => Ok(*only),
        [] => Err(Error::meta(
            "no binary package found; pass -p <pkg> for the film crate",
        )),
        _ => Err(Error::meta(
            "workspace has multiple binary packages; pass -p <pkg>",
        )),
    }
}
