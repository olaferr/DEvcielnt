#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use devclient_core::{backup, minecraft, mods, news, official, safe_join};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

fn text(e: impl std::fmt::Display) -> String { e.to_string() }
fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().user_agent("DevClient/0.1").https_only(true).build().map_err(text)
}
fn root(app: &AppHandle) -> Result<PathBuf, String> { app.path().app_data_dir().map_err(text) }

#[tauri::command]
async fn list_versions() -> Result<Vec<String>, String> {
    let manifest = minecraft::manifest(&http()?).await.map_err(text)?;
    Ok(manifest.versions.into_iter().filter(|v| v.kind == "release").map(|v| v.id).collect())
}

#[tauri::command]
async fn install_version(app: AppHandle, id: String) -> Result<u32, String> {
    let events = app.clone();
    minecraft::install(&http()?, &root(&app)?, &id, move |done, total| {
        if done % 20 == 0 || done == total { let _ = events.emit("progress", (done, total)); }
    })
    .await
    .map_err(text)
}

#[tauri::command]
async fn search_mods(query: String, game: String, kind: String) -> Result<Vec<mods::Hit>, String> {
    mods::search(&http()?, &query, &game, &kind).await.map_err(text)
}

#[tauri::command]
async fn install_mod(app: AppHandle, project: String, game: String, kind: String) -> Result<Vec<String>, String> {
    let instance = safe_join(&root(&app)?.join("instances"), &game).map_err(text)?;
    mods::install(&http()?, &instance, &project, &game, &kind).await.map_err(text)
}

#[tauri::command]
async fn latest_videos() -> Result<Vec<news::Video>, String> {
    news::latest(&http()?).await.map_err(text)
}

#[tauri::command]
fn watch(id: String) -> Result<(), String> {
    if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') { return Err("błędny identyfikator".into()); }
    open::that(format!("https://www.youtube.com/watch?v={id}")).map_err(text)
}

#[tauri::command]
async fn add_profile(app: AppHandle, game: String, ram: u8) -> Result<(), String> {
    let base = app.path().data_dir().map_err(text)?;
    let minecraft = if cfg!(target_os = "windows") { base.join(".minecraft") }
        else if cfg!(target_os = "macos") { base.join("minecraft") }
        else { app.path().home_dir().map_err(text)?.join(".minecraft") };
    let instance = safe_join(&root(&app)?.join("instances"), &game).map_err(text)?;
    official::add_profile(&http()?, &minecraft, &instance, &game, ram.clamp(2, 16)).await.map_err(text)
}

#[tauri::command]
async fn backup_worlds(app: AppHandle, game: String) -> Result<String, String> {
    let root = root(&app)?;
    let instance = safe_join(&root.join("instances"), &game).map_err(text)?;
    let target = safe_join(&root.join("backups"), &game).map_err(text)?;
    tauri::async_runtime::spawn_blocking(move || backup::create(&instance, &target))
        .await.map_err(text)?.map_err(text)
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![list_versions, install_version, search_mods, install_mod, latest_videos, watch, add_profile, backup_worlds])
        .run(tauri::generate_context!())
        .expect("nie udało się uruchomić DevClienta");
}
