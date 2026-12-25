//! Rdzeń DevClienta: bezpieczne pobieranie i instalacja Minecrafta.
pub mod backup;
pub mod java;
pub mod official;
pub mod minecraft;
pub mod news;
pub mod mods;

use sha1::{Digest, Sha1};
use std::path::{Component, Path, PathBuf};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("błąd sieci: {0}")]
    Net(#[from] reqwest::Error),
    #[error("błąd pliku: {0}")]
    Io(#[from] std::io::Error),
    #[error("błędne dane JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("niebezpieczna ścieżka: {0}")]
    UnsafePath(String),
    #[error("błędna suma SHA-1: {0}")]
    Checksum(String),
    #[error("nieobsługiwane: {0}")]
    Unsupported(String),
}
pub type Result<T> = std::result::Result<T, Error>;

/// Łączy ścieżki i nie pozwala wyjść poza katalog bazowy.
pub fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    let ok = !rel.is_empty()
        && !rel.contains(['\\', ':'])
        && Path::new(rel).components().all(|c| matches!(c, Component::Normal(_)));
    if ok { Ok(base.join(rel)) } else { Err(Error::UnsafePath(rel.into())) }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

async fn file_sha1(path: &Path) -> Result<String> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

/// Pobiera do pliku .part, weryfikuje sumę i dopiero wtedy podmienia plik.
/// Poprawne pliki są pomijane, więc przerwaną instalację można wznowić.
pub async fn download(http: &reqwest::Client, url: &str, dest: &Path, sha1: &str) -> Result<()> {
    if file_sha1(dest).await.is_ok_and(|h| h == sha1) { return Ok(()); }
    if let Some(dir) = dest.parent() { tokio::fs::create_dir_all(dir).await?; }
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);

    let mut res = http.get(url).send().await?.error_for_status()?;
    let mut file = tokio::fs::File::create(&part).await?;
    let mut hasher = Sha1::new();
    while let Some(chunk) = res.chunk().await? {
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    drop(file);

    if hex(&hasher.finalize()) != sha1 {
        tokio::fs::remove_file(&part).await?;
        return Err(Error::Checksum(url.into()));
    }
    tokio::fs::rename(&part, dest).await?;
    Ok(())
}

/// Pobiera wiele plików (ścieżka -> (url, sha1)), maksymalnie 16 naraz.
pub async fn download_all(
    http: &reqwest::Client,
    jobs: std::collections::HashMap<PathBuf, (String, String)>,
    progress: &mut impl FnMut(usize, usize),
) -> Result<()> {
    let total = jobs.len();
    let mut jobs = jobs.into_iter();
    let mut set = tokio::task::JoinSet::new();
    let mut done = 0;
    loop {
        while set.len() < 16 {
            let Some((dest, (url, sha1))) = jobs.next() else { break };
            let http = http.clone();
            set.spawn(async move { download(&http, &url, &dest, &sha1).await });
        }
        let Some(result) = set.join_next().await else { return Ok(()) };
        result.map_err(std::io::Error::other)??;
        done += 1;
        progress(done, total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_path_traversal() {
        let base = Path::new("data");
        for bad in ["", "../x", "a/../../x", "/etc/passwd", "C:\\x", "..\\x"] {
            assert!(safe_join(base, bad).is_err(), "{bad}");
        }
        assert!(safe_join(base, "libraries/a/b.jar").is_ok());
    }
}
