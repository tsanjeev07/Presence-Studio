mod rpc;
mod storage;
mod watcher;

use rpc::RpcManager;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use storage::{load_config, save_config, verify_offline_key, AppConfig, PresenceData};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State, WebviewWindowBuilder,
};

pub struct AppState {
    pub rpc: Mutex<RpcManager>,
    pub config: Mutex<AppConfig>,
}

#[derive(Serialize)]
struct StatusResponse {
    connected: bool,
    paused: bool,
}

#[tauri::command]
fn get_config(state: State<'_, Arc<AppState>>) -> Result<AppConfig, String> {
    state
        .config
        .lock()
        .map(|c| c.clone())
        .map_err(|_| "State lock error".into())
}

#[tauri::command]
fn save_app_config(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    config: AppConfig,
) -> Result<(), String> {
    save_config(&app, &config)?;
    let mut locked = state.config.lock().map_err(|_| "State lock error")?;
    *locked = config;
    Ok(())
}

#[tauri::command]
fn apply_presence(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    app_id: String,
    presence: PresenceData,
) -> Result<StatusResponse, String> {
    // Save latest state to disk first
    {
        let mut cfg = state.config.lock().map_err(|_| "State lock error")?;
        cfg.app_id = app_id.clone();
        cfg.active_presence = presence.clone();
        save_config(&app, &cfg)?;
    }

    let mut rpc = state.rpc.lock().map_err(|_| "RPC lock error")?;
    rpc.paused = false;
    rpc.set_presence(&app_id, &presence)?;

    Ok(StatusResponse {
        connected: rpc.connected,
        paused: rpc.paused,
    })
}

#[tauri::command]
fn clear_presence(state: State<'_, Arc<AppState>>) -> Result<StatusResponse, String> {
    let mut rpc = state.rpc.lock().map_err(|_| "RPC lock error")?;
    rpc.clear();
    rpc.paused = true;
    Ok(StatusResponse {
        connected: rpc.connected,
        paused: rpc.paused,
    })
}

#[tauri::command]
fn get_status(state: State<'_, Arc<AppState>>) -> Result<StatusResponse, String> {
    let rpc = state.rpc.lock().map_err(|_| "RPC lock error")?;
    Ok(StatusResponse {
        connected: rpc.connected,
        paused: rpc.paused,
    })
}

#[tauri::command]
fn check_license_key(key: String) -> bool {
    verify_offline_key(&key)
}

fn open_or_create_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    } else if let Some(win_cfg) = app.config().app.windows.first() {
        if let Ok(window) =
            WebviewWindowBuilder::from_config(app, win_cfg).and_then(|b| b.build())
        {
            let _ = window.set_focus();
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .setup(|app| {
            let initial_config = load_config(app.handle());
            let mut rpc_mgr = RpcManager::new();

            // Auto-resume saved Rich Presence on startup if App ID exists
            if !initial_config.app_id.trim().is_empty() {
                let _ = rpc_mgr.set_presence(
                    &initial_config.app_id,
                    &initial_config.active_presence,
                );
            }

            let state = Arc::new(AppState {
                rpc: Mutex::new(rpc_mgr),
                config: Mutex::new(initial_config),
            });

            app.manage(state.clone());
            watcher::spawn_auto_switch_watcher(state);

            // If launched on Windows boot with --minimized, destroy UI immediately
            if std::env::args().any(|arg| arg == "--minimized") {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.close();
                }
            }

            // Build System Tray
            let open_item = MenuItem::with_id(app, "open", "Open Dashboard", true, None::<&str>)?;
            let toggle_item =
                MenuItem::with_id(app, "toggle", "Pause / Resume RPC", true, None::<&str>)?;
            let quit_item =
                MenuItem::with_id(app, "quit", "Quit Completely", true, None::<&str>)?;

            let menu = Menu::with_items(app, &[&open_item, &toggle_item, &quit_item])?;

            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Presence Studio")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => open_or_create_main_window(app),
                    "toggle" => {
                        if let Some(state) = app.try_state::<Arc<AppState>>() {
                            if let (Ok(mut rpc), Ok(cfg)) =
                                (state.rpc.lock(), state.config.lock())
                            {
                                rpc.paused = !rpc.paused;
                                if rpc.paused {
                                    rpc.clear();
                                } else {
                                    let _ = rpc.set_presence(&cfg.app_id, &cfg.active_presence);
                                }
                            }
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        open_or_create_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_app_config,
            apply_presence,
            clear_presence,
            get_status,
            check_license_key
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    // User closed window with X -> destroy WebView2, keep Rust tray alive
                    api.prevent_exit();
                } else if let Some(state) = app_handle.try_state::<Arc<AppState>>() {
                    // User clicked "Quit Completely" -> cleanly disconnect Discord IPC
                    if let Ok(mut rpc) = state.rpc.lock() {
                        rpc.disconnect();
                    }
                }
            }
        });
}