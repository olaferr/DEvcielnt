//! Instalacja Minecraft Vanilla z oficjalnych serwerów Mojang.
use crate::{download, safe_join, Error, Result};
use serde::{de::DeserializeOwned, Deserialize};
use std::{collections::HashMap, path::Path};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const RESOURCES: &str = "https://resources.download.minecraft.net";

#[derive(Deserialize)]
pub struct Manifest { pub versions: Vec<VersionRef> }
#[derive(Deserialize)]
pub struct VersionRef {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub sha1: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version { downloads: Downloads, libraries: Vec<Library>, asset_index: Remote, java_version: Java }
#[derive(Deserialize)]
struct Downloads { client: Remote }
#[derive(Deserialize)]
struct Remote {
    url: String,
    sha1: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    path: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Java { major_version: u32, component: String }
#[derive(Deserialize)]
struct Library {
    name: String,
    downloads: LibDownloads,
    #[serde(default)]
    rules: Vec<Rule>,
    natives: Option<serde_json::Value>,
}
#[derive(Deserialize)]
struct LibDownloads { artifact: Option<Remote> }
#[derive(Deserialize)]
struct Rule { action: String, os: Option<Os>, features: Option<serde_json::Value> }
#[derive(Deserialize)]
struct Os { name: Option<String>, arch: Option<String> }
#[derive(Deserialize)]
struct AssetIndex { objects: HashMap<String, Asset> }
#[derive(Deserialize)]
struct Asset { hash: String }

fn current_os() -> &'static str {
    match std::env::consts::OS { "macos" => "osx", other => other }
}

/// Reguły Mojang: ostatnia pasująca wygrywa. Reguły `arch` dotyczą 32 bitów, więc je pomijamy.
fn allowed(rules: &[Rule], os: &str) -> bool {
    let mut ok = rules.is_empty();
    for r in rules {
        let matches = r.features.is_none()
            && r.os.as_ref().is_none_or(|o| o.arch.is_none() && o.name.as_deref().is_none_or(|n| n == os));
        if matches { ok = r.action == "allow"; }
    }
    ok
}

pub async fn manifest(http: &reqwest::Client) -> Result<Manifest> {
    Ok(http.get(MANIFEST).send().await?.error_for_status()?.json().await?)
}

async fn get_json<T: DeserializeOwned>(http: &reqwest::Client, url: &str, dest: &Path, sha1: &str) -> Result<T> {
    download(http, url, dest, sha1).await?;
    Ok(serde_json::from_slice(&tokio::fs::read(dest).await?)?)
}

/// Instaluje wersję i zwraca wymaganą wersję Javy. `progress(gotowe, wszystkie)`.
pub async fn install(
    http: &reqwest::Client,
    root: &Path,
    id: &str,
    mut progress: impl FnMut(usize, usize),
) -> Result<u32> {
    let list = manifest(http).await?;
    let found = list.versions.iter().find(|v| v.id == id)
        .ok_or_else(|| Error::Unsupported(format!("nie ma wersji {id}")))?;
    let dir = safe_join(&root.join("versions"), id)?;
    let version: Version = get_json(http, &found.url, &dir.join(format!("{id}.json")), &found.sha1).await?;

    // Klucz = ścieżka docelowa, żeby ten sam plik nie był pobierany dwa razy naraz.
    let mut jobs = HashMap::new();
    let client = version.downloads.client;
    jobs.insert(dir.join(format!("{id}.jar")), (client.url, client.sha1));

    for lib in version.libraries.into_iter().filter(|l| allowed(&l.rules, current_os())) {
        if lib.natives.is_some() {
            return Err(Error::Unsupported(format!("stary format natives ({})", lib.name)));
        }
        if let Some(a) = lib.downloads.artifact {
            jobs.insert(safe_join(&root.join("libraries"), &a.path)?, (a.url, a.sha1));
        }
    }

    let ai = version.asset_index;
    let path = safe_join(&root.join("assets/indexes"), &format!("{}.json", ai.id))?;
    let index: AssetIndex = get_json(http, &ai.url, &path, &ai.sha1).await?;
    for a in index.objects.into_values() {
        if a.hash.len() != 40 || !a.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Checksum(a.hash));
        }
        let rel = format!("{}/{}", &a.hash[..2], a.hash);
        jobs.insert(root.join("assets/objects").join(&rel), (format!("{RESOURCES}/{rel}"), a.hash));
    }

    crate::download_all(http, jobs, &mut progress).await?;
    crate::java::install(http, root, &version.java_version.component, &mut progress).await?;
    Ok(version.java_version.major_version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_filter_by_os() {
        let rules: Vec<Rule> = serde_json::from_str(r#"[{"action":"allow","os":{"name":"osx"}}]"#).unwrap();
        assert!(allowed(&rules, "osx"));
        assert!(!allowed(&rules, "windows"));
    }
}
