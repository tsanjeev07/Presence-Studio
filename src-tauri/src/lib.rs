mod rpc;
mod storage;
mod watcher;

use rpc::RpcManager;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use storage::{load_config, save_config, verify_offline_key, AppConfig, PresenceData, Preset};
use tauri::{
    menu::{Menu, MenuBuilder, MenuItem, SubmenuBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State, WebviewWindowBuilder,
};

const TRAY_ID: &str = "main-tray";

pub struct AppState {
    pub rpc: Mutex<RpcManager>,
    pub config: Mutex<AppConfig>,
}

#[derive(Serialize)]
struct StatusResponse {
    connected: bool,
    paused: bool,
}

fn build_tray_menu(
    app: &AppHandle,
    presets: &[Preset],
    paused: bool,
) -> tauri::Result<Menu<tauri::Wry>> {
    let mut presets_sub = SubmenuBuilder::with_id(app, "quick_switch", "Quick Switch Preset");

    if presets.is_empty() {
        let empty = MenuItem::with_id(app, "preset_none", "No presets saved", false, None::<&str>)?;
        presets_sub = presets_sub.item(&empty);
    } else {
        for preset in presets {
            let item_id = format!("preset::{}", preset.id);
            let item = MenuItem::with_id(app, item_id, &preset.name, true, None::<&str>)?;
            presets_sub = presets_sub.item(&item);
        }
    }

    let presets_submenu = presets_sub.build()?;
    let toggle_label = if paused { "Resume RPC" } else { "Pause RPC" };

    MenuBuilder::new(app)
        .text("open", "Open Dashboard")
        .separator()
        .item(&presets_submenu)
        .separator()
        .text("toggle", toggle_label)
        .text("quit", "Quit Completely")
        .build()
}

fn refresh_tray_menu(app: &AppHandle, presets: &[Preset], paused: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(menu) = build_tray_menu(app, presets, paused) {
            let _ = tray.set_menu(Some(menu));
        }
    }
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
    let presets = config.presets.clone();
    {
        let mut locked = state.config.lock().map_err(|_| "State lock error")?;
        *locked = config;
    }
    let paused = state.rpc.lock().map(|r| r.paused).unwrap_or(false);
    refresh_tray_menu(&app, &presets, paused);
    Ok(())
}

#[tauri::command]
fn apply_presence(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    app_id: String,
    presence: PresenceData,
) -> Result<StatusResponse, String> {
    let presets = {
        let mut cfg = state.config.lock().map_err(|_| "State lock error")?;
        cfg.app_id = app_id.clone();
        cfg.active_presence = presence.clone();
        save_config(&app, &cfg)?;
        cfg.presets.clone()
    };

    let status = {
        let mut rpc = state.rpc.lock().map_err(|_| "RPC lock error")?;
        rpc.paused = false;
        rpc.set_presence(&app_id, &presence)?;
        StatusResponse {
            connected: rpc.connected,
            paused: rpc.paused,
        }
    };

    refresh_tray_menu(&app, &presets, status.paused);
    Ok(status)
}

#[tauri::command]
fn clear_presence(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<StatusResponse, String> {
    let status = {
        let mut rpc = state.rpc.lock().map_err(|_| "RPC lock error")?;
        rpc.clear();
        rpc.paused = true;
        StatusResponse {
            connected: rpc.connected,
            paused: rpc.paused,
        }
    };

    let presets = state
        .config
        .lock()
        .map(|c| c.presets.clone())
        .unwrap_or_default();
    refresh_tray_menu(&app, &presets, status.paused);

    Ok(status)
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
        if let Ok(window) = WebviewWindowBuilder::from_config(app, win_cfg).and_then(|b| b.build())
        {
            let _ = window.set_focus();
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .setup(|app| {
            let initial_config = load_config(app.handle());
            let initial_presets = initial_config.presets.clone();
            let mut rpc_mgr = RpcManager::new();

            // Auto-resume saved Rich Presence on startup if App ID exists
            if !initial_config.app_id.trim().is_empty() {
                let _ =
                    rpc_mgr.set_presence(&initial_config.app_id, &initial_config.active_presence);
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

            // Build Dynamic System Tray
            let menu = build_tray_menu(app.handle(), &initial_presets, false)?;

            TrayIconBuilder::with_id(TRAY_ID)
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Presence Studio")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    let id = event.id.as_ref();

                    if let Some(preset_id) = id.strip_prefix("preset::") {
                        if let Some(state) = app.try_state::<Arc<AppState>>() {
                            let target = {
                                if let Ok(mut cfg) = state.config.lock() {
                                    if let Some(preset) =
                                        cfg.presets.iter().find(|p| p.id == preset_id).cloned()
                                    {
                                        cfg.active_presence = preset.presence.clone();
                                        let _ = save_config(app, &cfg);
                                        Some((
                                            cfg.app_id.clone(),
                                            preset.presence,
                                            cfg.presets.clone(),
                                        ))
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                }
                            };

                            if let Some((app_id, presence, presets)) = target {
                                if let Ok(mut rpc) = state.rpc.lock() {
                                    rpc.paused = false;
                                    let _ = rpc.set_presence(&app_id, &presence);
                                }
                                refresh_tray_menu(app, &presets, false);
                            }
                        }
                        return;
                    }

                    match id {
                        "open" => open_or_create_main_window(app),
                        "toggle" => {
                            if let Some(state) = app.try_state::<Arc<AppState>>() {
                                let (app_id, active, presets) = {
                                    let Ok(cfg) = state.config.lock() else {
                                        return;
                                    };
                                    (
                                        cfg.app_id.clone(),
                                        cfg.active_presence.clone(),
                                        cfg.presets.clone(),
                                    )
                                };

                                let paused = {
                                    let Ok(mut rpc) = state.rpc.lock() else {
                                        return;
                                    };
                                    rpc.paused = !rpc.paused;
                                    if rpc.paused {
                                        rpc.clear();
                                    } else {
                                        let _ = rpc.set_presence(&app_id, &active);
                                    }
                                    rpc.paused
                                };

                                refresh_tray_menu(app, &presets, paused);
                            }
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    }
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
