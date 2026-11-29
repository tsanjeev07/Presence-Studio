use crate::AppState;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[cfg(windows)]
pub fn get_active_window_title() -> Option<String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
pub fn get_active_window_title() -> Option<String> {
    None
}

pub fn spawn_auto_switch_watcher(state: Arc<AppState>) {
    thread::spawn(move || {
        let mut active_rule_preset: Option<String> = None;

        loop {
            thread::sleep(Duration::from_secs(3));

            let Some(title) = get_active_window_title() else {
                continue;
            };
            let title_lower = title.to_lowercase();

            let (app_id, matched_preset, fallback_presence) = {
                let Ok(cfg) = state.config.lock() else {
                    continue;
                };
                if cfg.app_id.trim().is_empty() || cfg.auto_rules.is_empty() {
                    continue;
                }

                let matched = cfg
                    .auto_rules
                    .iter()
                    .find(|r| {
                        r.enabled
                            && !r.keyword.trim().is_empty()
                            && title_lower.contains(&r.keyword.trim().to_lowercase())
                    })
                    .and_then(|rule| {
                        cfg.presets
                            .iter()
                            .find(|p| p.id == rule.preset_id)
                            .cloned()
                    });

                (cfg.app_id.clone(), matched, cfg.active_presence.clone())
            };

            let matched_id = matched_preset.as_ref().map(|p| p.id.clone());
            if matched_id == active_rule_preset {
                continue;
            }

            if let Ok(mut rpc) = state.rpc.lock() {
                if rpc.paused {
                    continue;
                }
                match matched_preset {
                    Some(preset) => {
                        if rpc.set_presence(&app_id, &preset.presence).is_ok() {
                            active_rule_preset = Some(preset.id);
                        }
                    }
                    None => {
                        if active_rule_preset.is_some() {
                            let _ = rpc.set_presence(&app_id, &fallback_presence);
                            active_rule_preset = None;
                        }
                    }
                }
            }
        }
    });
}