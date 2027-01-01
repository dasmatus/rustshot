use crate::error::{Error, Result};
use crate::process::run_captured;
use crate::toolchain::cargo_command;
use serde::Deserialize;
use std::path::{Path, PathBuf};

const TOOLING_PACKAGES: &[&str] = &["cargo-shot", "mp4-linker"];

#[derive(Debug, Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_root: PathBuf,
    target_directory: PathBuf,
    /// The `[workspace.metadata]` table.
    #[serde(default, rename = "metadata")]
    custom: serde_json::Value,
}

impl Metadata {
    /// The film to render when nothing else picks one:
    /// `[workspace.metadata.rustshot] default-film = "name"`.
    fn default_film(&self) -> Option<&str> {
        self.custom.get("rustshot")?.get("default-film")?.as_str()
    }
}

#[derive(Debug, Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
    targets: Vec<Target>,
    #[serde(default)]
    dependencies: Vec<Dependency>,
}

#[derive(Debug, Deserialize)]
struct Dependency {
    name: String,
    #[serde(default)]
    kind: Option<String>,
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

pub fn resolve_package(
    manifest_path: Option<&Path>,
    package: Option<&str>,
    bin: Option<&str>,
) -> Result<FilmPackage> {
    let mut command = cargo_command()?;
    command.args(["metadata", "--format-version", "1", "--no-deps"]);
    if let Some(path) = manifest_path {
        command.arg("--manifest-path").arg(path);
    }
    let output = run_captured(&mut command)?;
    let metadata: Metadata = serde_json::from_slice(&output.stdout)
        .map_err(|err| Error::meta(format!("failed to parse cargo metadata: {err}")))?;

    let films = film_packages(&metadata);
    let selected = if let Some(name) = package {
        metadata
            .packages
            .iter()
            .find(|pkg| pkg.name == name)
            .ok_or_else(|| Error::meta(format!("package `{name}` was not found")))?
    } else if let Some(bin_name) = bin {
        select_by_bin(&metadata, &films, bin_name)?
    } else {
        select_default_package(&metadata, &films, manifest_path)?
    };

    let bin = select_bin(selected, bin)?;

    Ok(FilmPackage {
        name: selected.name.clone(),
        bin,
        workspace_root: metadata.workspace_root,
        target_directory: metadata.target_directory,
    })
}

fn select_default_package<'a>(
    metadata: &'a Metadata,
    films: &[&'a Package],
    manifest_path: Option<&Path>,
) -> Result<&'a Package> {
    if let Some(path) = manifest_path {
        if let Some(pkg) = find_package_by_manifest(metadata, path) {
            if is_film_package(pkg) {
                return Ok(pkg);
            }
        }
    }

    let cwd = std::env::current_dir()?;
    if let Some(pkg) = films.iter().copied().find(|pkg| {
        pkg.manifest_path
            .parent()
            .map(|dir| cwd.starts_with(dir) && dir != metadata.workspace_root)
            .unwrap_or(false)
    }) {
        return Ok(pkg);
    }

    if let Some(name) = metadata.default_film() {
        return films
            .iter()
            .copied()
            .find(|pkg| pkg.name == name)
            .ok_or_else(|| {
                Error::meta(format!(
                    "default-film `{name}` is not a film crate in this workspace"
                ))
            });
    }

    match films {
        [only] => Ok(*only),
        [] => Err(Error::meta(
            "no film crate found (a binary that depends on rustshot); pass `-p <pkg>` or run from the film crate",
        )),
        many => Err(Error::ambiguous_film(format!(
            "workspace has multiple film crates: {}",
            package_names(many)
        ))),
    }
}

fn select_by_bin<'a>(
    metadata: &'a Metadata,
    films: &[&'a Package],
    bin: &str,
) -> Result<&'a Package> {
    let in_films: Vec<&Package> = films
        .iter()
        .copied()
        .filter(|pkg| has_bin_named(pkg, bin))
        .collect();
    match in_films.as_slice() {
        [only] => Ok(*only),
        [] => {
            let all: Vec<&Package> = metadata
                .packages
                .iter()
                .filter(|pkg| has_bin_named(pkg, bin))
                .collect();
            match all.as_slice() {
                [only] => Ok(*only),
                [] => Err(Error::meta(format!("no package provides binary `{bin}`"))),
                many => Err(Error::ambiguous_film(format!(
                    "multiple packages provide binary `{bin}`: {}",
                    package_names(many)
                ))),
            }
        }
        many => Err(Error::ambiguous_film(format!(
            "multiple film crates provide binary `{bin}`: {}",
            package_names(many)
        ))),
    }
}

fn select_bin(package: &Package, requested: Option<&str>) -> Result<String> {
    let bins: Vec<&str> = package
        .targets
        .iter()
        .filter(|target| is_bin_target(target))
        .map(|target| target.name.as_str())
        .collect();
    if let Some(name) = requested {
        if bins.contains(&name) {
            return Ok(name.to_string());
        }
        return Err(Error::meta(format!(
            "package `{}` has no binary `{name}`",
            package.name
        )));
    }
    match bins.as_slice() {
        [only] => Ok((*only).to_string()),
        [] => Err(Error::meta(format!(
            "package `{}` has no binary target to render",
            package.name
        ))),
        many => many
            .iter()
            .copied()
            .find(|bin| *bin == package.name)
            .map(str::to_string)
            .ok_or_else(|| {
                Error::meta(format!(
                    "package `{}` has multiple binaries ({}); pass `--bin <name>`",
                    package.name,
                    many.join(", ")
                ))
            }),
    }
}

fn film_packages(metadata: &Metadata) -> Vec<&Package> {
    let mut films: Vec<&Package> = metadata
        .packages
        .iter()
        .filter(|pkg| is_film_package(pkg))
        .collect();
    films.sort_by(|left, right| left.name.cmp(&right.name));
    films
}

fn is_film_package(pkg: &Package) -> bool {
    if TOOLING_PACKAGES.iter().any(|name| pkg.name == *name) {
        return false;
    }
    has_bin(pkg) && depends_on_rustshot(pkg)
}

fn has_bin(pkg: &Package) -> bool {
    pkg.targets.iter().any(is_bin_target)
}

fn has_bin_named(pkg: &Package, name: &str) -> bool {
    pkg.targets
        .iter()
        .any(|target| is_bin_target(target) && target.name == name)
}

fn is_bin_target(target: &Target) -> bool {
    target.kind.iter().any(|kind| kind == "bin")
}

fn depends_on_rustshot(pkg: &Package) -> bool {
    pkg.dependencies.iter().any(|dep| {
        dep.name == "rustshot" && !matches!(dep.kind.as_deref(), Some("dev") | Some("build"))
    })
}

fn find_package_by_manifest<'a>(metadata: &'a Metadata, path: &Path) -> Option<&'a Package> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    metadata.packages.iter().find(|pkg| {
        pkg.manifest_path
            .canonicalize()
            .unwrap_or_else(|_| pkg.manifest_path.clone())
            == canonical
    })
}

fn package_names(packages: &[&Package]) -> String {
    packages
        .iter()
        .map(|pkg| pkg.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
