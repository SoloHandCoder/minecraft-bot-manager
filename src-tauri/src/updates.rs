//! New versions come from the project's releases on GitHub. Each is signed, and
//! one with a wrong signature is refused.

use std::sync::Arc;

use botcore::{Manager, Status};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager as _};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{Reply, text};

#[derive(Serialize)]
pub struct NewVersion {
    version: String,
    notes: String,
}

#[derive(Clone, Serialize)]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

async fn find(app: &AppHandle) -> Reply<Option<Update>> {
    let updater = app.updater().map_err(text)?;
    updater
        .check()
        .await
        .map_err(|e| format!("Couldn't look for a new version: {e}"))
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Reply<Option<NewVersion>> {
    Ok(find(&app).await?.map(|update| NewVersion {
        version: update.version.clone(),
        notes: update.body.clone().unwrap_or_default(),
    }))
}

async fn download(app: &AppHandle, update: &Update) -> Reply<Vec<u8>> {
    let mut downloaded = 0;
    let progress = |size: usize, total| {
        downloaded += size as u64;
        let _ = app.emit("update", Progress { downloaded, total });
    };
    update
        .download(progress, || {})
        .await
        .map_err(|e| format!("Couldn't download the new version: {e}"))
}

/// The bots leave their servers first, since the app closes.
fn install(app: &AppHandle, update: &Update, file: Vec<u8>) -> Reply<()> {
    app.state::<Arc<Manager>>().shut_down();
    update
        .install(file)
        .map_err(|e| format!("Couldn't install the new version: {e}"))?;
    app.restart();
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Reply<()> {
    let update = find(&app).await?.ok_or("This is the newest version.")?;
    let file = download(&app, &update).await?;
    install(&app, &update, file)
}

/// Updates when the app opens, unless a bot is already busy by the time the new
/// version is there. Then it waits for the next time.
pub fn update_at_start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let Ok(Some(update)) = find(&app).await else {
            return;
        };
        let Ok(file) = download(&app, &update).await else {
            return;
        };
        let bots = app.state::<Arc<Manager>>().bots();
        if bots.iter().all(|(_, now)| now.status == Status::Offline) {
            let _ = install(&app, &update, file);
        }
    });
}
