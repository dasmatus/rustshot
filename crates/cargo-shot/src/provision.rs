use crate::error::{Error, Result};
use std::fs;
use std::path::{Path, PathBuf};

pub const TARGET_TRIPLE: &str = "x86_64-unknown-rustshot-mp4";
const TARGET_SPEC: &str = include_str!("../spec/x86_64-unknown-rustshot-mp4.json");

pub fn materialize_target_spec(target_dir: &Path) -> Result<PathBuf> {
    let dir = target_dir.join("rustshot").join("targets");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{TARGET_TRIPLE}.json"));
    fs::write(&path, TARGET_SPEC)?;
    if path.is_file() {
        Ok(dir)
    } else {
        Err(Error::io(format!(
            "failed to materialize target spec at {}",
            path.display()
        )))
    }
}
