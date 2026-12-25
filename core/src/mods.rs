//! Mody z Modrinth: wyszukiwanie i instalacja razem z wymaganymi zależnościami.
use crate::{download, safe_join, Error, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

const API: &str = "https://api.modrinth.com/v2";

#[derive(Serialize, Deserialize)]
pub struct Hit { pub project_id: String, pub title: String, pub author: String, pub description: String, pub downloads: u64 }
#[derive(Deserialize)]
struct Search { hits: Vec<Hit> }
#[derive(Deserialize)]
struct Release { project_id: String, version_type: String, files: Vec<File>, dependencies: Vec<Dep> }
#[derive(Deserialize)]
struct File { url: String, filename: String, primary: bool, hashes: Hashes }
#[derive(Deserialize)]
struct Hashes { sha1: String }
#[derive(Deserialize)]
struct Dep { project_id: Option<String>, dependency_type: String }

/// (loader na Modrinth, folder instancji) dla typu treści.
fn target(kind: &str) -> Result<(&'static str, &'static str)> {
    match kind {
        "mod" => Ok(("fabric", "mods")),
        "shader" => Ok(("iris", "shaderpacks")),
        "resourcepack" => Ok(("minecraft", "resourcepacks")),
        other => Err(Error::Unsupported(other.into())),
    }
}

pub async fn search(http: &reqwest::Client, query: &str, game: &str, kind: &str) -> Result<Vec<Hit>> {
    let (loader, _) = target(kind)?;
    let mut facets = vec![[format!("project_type:{kind}")], [format!("versions:{game}")]];
    if kind != "resourcepack" { facets.push([format!("categories:{loader}")]); }
    let facets = serde_json::to_string(&facets)?;
    let res = http.get(format!("{API}/search"))
        .query(&[("query", query), ("facets", &facets), ("limit", "20")])
        .send().await?.error_for_status()?;
    Ok(res.json::<Search>().await?.hits)
}

/// Instaluje mod Fabric do `dir`. Zwraca nazwy zapisanych plików.
pub async fn install(http: &reqwest::Client, dir: &Path, project: &str, game: &str, kind: &str) -> Result<Vec<String>> {
    let (loader, folder) = target(kind)?;
    let dir = dir.join(folder);
    let mut queue = vec![project.to_string()];
    let mut seen = HashSet::new();
    let mut saved = Vec::new();
    while let Some(id) = queue.pop() {
        if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(Error::UnsafePath(id));
        }
        let releases: Vec<Release> = http.get(format!("{API}/project/{id}/version"))
            .query(&[("loaders", format!(r#"["{loader}"]"#)), ("game_versions", serde_json::to_string(&[game])?)])
            .send().await?.error_for_status()?.json().await?;
        let index = releases.iter().position(|r| r.version_type == "release").unwrap_or(0);
        let release = releases.into_iter().nth(index)
            .ok_or_else(|| Error::Unsupported(format!("{id}: brak zgodnej wersji dla {game}")))?;
        if !seen.insert(release.project_id) { continue; }
        let file = release.files.iter().find(|f| f.primary).or(release.files.first())
            .ok_or_else(|| Error::Unsupported(format!("{id}: wydanie bez plików")))?;
        download(http, &file.url, &safe_join(&dir, &file.filename)?, &file.hashes.sha1).await?;
        saved.push(file.filename.clone());
        queue.extend(release.dependencies.into_iter()
            .filter(|d| d.dependency_type == "required")
            .filter_map(|d| d.project_id));
    }
    Ok(saved)
}
