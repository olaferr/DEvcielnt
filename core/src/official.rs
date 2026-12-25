//! Profil w oficjalnym launcherze: on loguje gracza, DevClient dostarcza Fabric i mody.
use crate::{java::get, safe_join, Error, Result};
use serde_json::{json, Value};
use std::path::Path;

const FABRIC: &str = "https://meta.fabricmc.net/v2/versions/loader";

fn fail(message: &str) -> Error { Error::Unsupported(message.into()) }

pub async fn add_profile(http: &reqwest::Client, minecraft: &Path, game_dir: &Path, game: &str, ram_gb: u8) -> Result<()> {
    if !game.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return Err(Error::UnsafePath(game.into()));
    }
    let files: Vec<_> = ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"]
        .iter().map(|n| minecraft.join(n)).filter(|p| p.is_file()).collect();
    if files.is_empty() { return Err(fail("uruchom najpierw raz oficjalny Minecraft Launcher")); }

    let loaders = get(http, &format!("{FABRIC}/{game}")).await?;
    let list = loaders.as_array().ok_or_else(|| fail("błędna odpowiedź Fabric"))?;
    let loader = list.iter().find(|l| l["loader"]["stable"] == true).or(list.first())
        .and_then(|l| l["loader"]["version"].as_str())
        .ok_or_else(|| fail("Fabric nie obsługuje tej wersji"))?;
    let version = get(http, &format!("{FABRIC}/{game}/{loader}/profile/json")).await?;
    let id = version["id"].as_str().ok_or_else(|| fail("brak id wersji Fabric"))?;
    let dir = safe_join(&minecraft.join("versions"), id)?;
    tokio::fs::create_dir_all(&dir).await?;
    tokio::fs::write(dir.join(format!("{id}.json")), serde_json::to_vec(&version)?).await?;
    tokio::fs::create_dir_all(game_dir).await?;

    for file in files {
        let mut data: Value = serde_json::from_slice(&tokio::fs::read(&file).await?)?;
        let profiles = data.get_mut("profiles").and_then(Value::as_object_mut)
            .ok_or_else(|| fail("nieznany format profili"))?;
        profiles.insert(format!("devclient-{game}"), json!({
            "name": format!("DevClient {game}"), "type": "custom", "lastVersionId": id,
            "gameDir": game_dir, "javaArgs": format!("-Xmx{ram_gb}G -XX:+UseG1GC")
        }));
        tokio::fs::copy(&file, file.with_extension("json.devclient-bak")).await?;
        tokio::fs::write(&file, serde_json::to_vec_pretty(&data)?).await?;
    }
    Ok(())
}
