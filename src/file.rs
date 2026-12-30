use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

pub fn resolve(path: &Path) -> Result<PathBuf> {
    let base = std::env::current_dir().context("Cannot read the current directory")?;
    resolve_from(path, &base)
}

pub fn resolve_from(path: &Path, base: &Path) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    let metadata = std::fs::metadata(&absolute)
        .with_context(|| format!("{} does not exist", absolute.display()))?;
    if !metadata.is_file() {
        bail!("{} is not a file", absolute.display());
    }
    Ok(absolute)
}

pub fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path)
        .with_context(|| format!("Cannot read {} as UTF-8 text", path.display()))
}
