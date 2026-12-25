//! Kopie światów i konfiguracji instancji.
use crate::{Error, Result};
use std::{fs, path::Path, time::{SystemTime, UNIX_EPOCH}};

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() { copy(&entry.path(), &target)?; }
        else if kind.is_file() { fs::copy(entry.path(), target)?; }
    }
    Ok(())
}

pub fn create(instance: &Path, backups: &Path) -> Result<String> {
    let parts: Vec<_> = ["saves", "config"].into_iter().filter(|p| instance.join(p).is_dir()).collect();
    if parts.is_empty() { return Err(Error::Unsupported("nie ma jeszcze światów ani konfiguracji".into())); }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let target = backups.join(stamp.to_string());
    for part in parts { copy(&instance.join(part), &target.join(part))?; }
    Ok(target.display().to_string())
}
