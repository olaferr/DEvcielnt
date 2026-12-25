//! Pobiera Javę z oficjalnych serwerów Mojang, więc gracz nie musi jej instalować.
use crate::{download_all, safe_join, Error, Result};
use serde_json::Value;
use std::{collections::HashMap, path::Path};

const ALL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

fn platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "aarch64") => "windows-arm64",
        ("windows", _) => "windows-x64",
        ("macos", "aarch64") => "mac-os-arm64",
        ("macos", _) => "mac-os",
        _ => "linux",
    }
}

pub(crate) async fn get(http: &reqwest::Client, url: &str) -> Result<Value> {
    Ok(http.get(url).send().await?.error_for_status()?.json().await?)
}

pub async fn install(
    http: &reqwest::Client,
    root: &Path,
    component: &str,
    progress: &mut impl FnMut(usize, usize),
) -> Result<()> {
    let all = get(http, ALL).await?;
    let url = all[platform()][component][0]["manifest"]["url"].as_str()
        .ok_or_else(|| Error::Unsupported(format!("brak Javy {component} dla {}", platform())))?;
    let manifest = get(http, url).await?;
    let dir = safe_join(&root.join("java"), component)?;
    let files = manifest["files"].as_object()
        .ok_or_else(|| Error::Unsupported("pusty manifest Javy".into()))?;

    let mut jobs = HashMap::new();
    for (name, entry) in files.iter().filter(|(_, e)| e["type"] == "file") {
        let raw = &entry["downloads"]["raw"];
        let (Some(url), Some(sha1)) = (raw["url"].as_str(), raw["sha1"].as_str()) else {
            return Err(Error::Unsupported(format!("brak danych pliku {name}")));
        };
        jobs.insert(safe_join(&dir, name)?, (url.to_string(), sha1.to_string()));
    }
    download_all(http, jobs, progress).await?;

    #[cfg(unix)]
    for (name, entry) in files {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let path = safe_join(&dir, name)?;
        if entry["executable"] == true {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        }
        if let (true, Some(target)) = (entry["type"] == "link", entry["target"].as_str()) {
            if !link_stays_inside(name, target) { return Err(Error::UnsafePath(target.into())); }
            if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
            if path.symlink_metadata().is_err() { symlink(target, &path)?; }
        }
    }
    Ok(())
}

/// Czy względne dowiązanie nie wychodzi poza katalog Javy.
#[cfg(any(unix, test))]
fn link_stays_inside(name: &str, target: &str) -> bool {
    let mut depth = name.split('/').count() - 1;
    for part in target.split('/') {
        match part {
            ".." => match depth.checked_sub(1) { Some(d) => depth = d, None => return false },
            "." | "" => {}
            _ => depth += 1,
        }
    }
    !target.starts_with('/')
}

#[cfg(test)]
mod tests {
    #[test]
    fn links_cannot_escape() {
        assert!(super::link_stays_inside("a/b/c", "../d"));
        assert!(!super::link_stays_inside("a/b", "../../x"));
        assert!(!super::link_stays_inside("a/b", "/etc"));
    }
}
