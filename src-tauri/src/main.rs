// Keeps Windows from opening a console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use botcore::{
    BotConfig, CoreEvent, EventSink, LogLine, Manager, QuickAction, Snapshot, Store,
    auth::{self, AccountView},
    check_syntax,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager as _, RunEvent, State};

type App<'a> = State<'a, Arc<Manager>>;
/// Errors reach the window as text that can be shown as it is.
type Reply<T> = Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Serialize)]
struct BotView {
    config: BotConfig,
    snapshot: Snapshot,
}

#[tauri::command]
fn list_bots(app: App) -> Vec<BotView> {
    app.bots()
        .into_iter()
        .map(|(config, snapshot)| BotView { config, snapshot })
        .collect()
}

#[tauri::command]
fn save_bot(app: App, config: BotConfig) -> Reply<BotConfig> {
    app.save_bot(config).map_err(text)
}

#[tauri::command]
fn delete_bot(app: App, id: &str) -> Reply<()> {
    app.delete_bot(id).map_err(text)
}

#[tauri::command]
fn connect(app: App, id: &str) -> Reply<()> {
    app.connect(id).map_err(text)
}

#[tauri::command]
fn disconnect(app: App, id: &str) -> Reply<()> {
    app.disconnect(id).map_err(text)
}

#[tauri::command]
fn chat(app: App, id: &str, message: &str) -> Reply<()> {
    app.chat(id, message).map_err(text)
}

#[tauri::command]
fn bot_log(app: App, id: &str) -> Reply<Vec<LogLine>> {
    app.log(id).map_err(text)
}

#[tauri::command]
fn run_script(app: App, id: &str, name: &str) -> Reply<()> {
    app.run_script(id, name).map_err(text)
}

#[tauri::command]
fn stop_script(app: App, id: &str) -> Reply<()> {
    app.stop_script(id).map_err(text)
}

#[tauri::command]
fn quick_action(app: App, id: &str, action: QuickAction) -> Reply<()> {
    app.quick_action(id, &action).map_err(text)
}

#[tauri::command]
fn list_scripts(app: App) -> Reply<Vec<String>> {
    app.store().list_scripts().map_err(text)
}

#[tauri::command]
fn read_script(app: App, name: &str) -> Reply<String> {
    app.store().read_script(name).map_err(text)
}

#[tauri::command]
fn create_script(app: App, name: &str, source: &str) -> Reply<()> {
    app.store().create_script(name, source).map_err(text)
}

/// Saves even when there is a mistake in it, and returns the mistake.
#[tauri::command]
fn save_script(app: App, name: &str, source: &str) -> Reply<Option<String>> {
    app.store().save_script(name, source).map_err(text)?;
    Ok(check_syntax(source).err())
}

#[tauri::command]
fn delete_script(app: App, name: &str) -> Reply<()> {
    app.store().delete_script(name).map_err(text)
}

#[tauri::command]
fn list_accounts(app: App) -> Reply<Vec<AccountView>> {
    auth::list(app.store()).map_err(text)
}

#[tauri::command]
fn remove_account(app: App, uuid: &str) -> Reply<()> {
    auth::remove(app.store(), uuid).map_err(text)
}

#[derive(Serialize)]
struct SignInCode {
    code: String,
    url: String,
}

#[derive(Clone, Serialize)]
struct SignInResult {
    code: String,
    account: Option<AccountView>,
    error: Option<String>,
}

/// Returns the code to show. A `sign-in` event follows once the user has
/// entered it, or it has expired.
#[tauri::command]
async fn begin_sign_in(handle: AppHandle, app: App<'_>) -> Reply<SignInCode> {
    let pending = auth::begin().await.map_err(text)?;
    let reply = SignInCode {
        code: pending.code.clone(),
        url: pending.url.clone(),
    };
    let store = app.store().clone();
    tauri::async_runtime::spawn(async move {
        let code = pending.code.clone();
        let (account, error) = match pending.finish(&store).await {
            Ok(account) => (Some(account), None),
            Err(e) => (None, Some(e.to_string())),
        };
        let _ = handle.emit(
            "sign-in",
            SignInResult {
                code,
                account,
                error,
            },
        );
    });
    Ok(reply)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let handle = app.handle().clone();
            let sink: EventSink = Arc::new(move |event: CoreEvent| {
                let _ = handle.emit("bot", event);
            });
            let manager = Manager::new(Store::open(dir)?, sink)?;
            app.manage(Arc::new(manager));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_bots,
            save_bot,
            delete_bot,
            connect,
            disconnect,
            chat,
            bot_log,
            run_script,
            stop_script,
            quick_action,
            list_scripts,
            read_script,
            create_script,
            save_script,
            delete_script,
            list_accounts,
            remove_account,
            begin_sign_in,
        ])
        .build(tauri::generate_context!())
        .expect("the app couldn't start")
        .run(|handle, event| {
            if let RunEvent::Exit = event
                && let Some(manager) = handle.try_state::<Arc<Manager>>()
            {
                manager.shut_down();
            }
        });
}
