//! 输入模拟：enigo 实例生命周期、Ctrl 键强制释放、外部前台窗口快照。
//!
//! 从 `window_manager.rs` 拆出，逻辑未改动。

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::core::app_state::{AppState, ForegroundTargetSnapshot};
use crate::core::config::CTRL_KEY;
use crate::core::error_codes::AppErrorKind;
use crate::sync::{lock_arc_mutex, Mutex};

use super::window_manager::{foreground_window_info, ENIGO_INSTANCE};

#[cfg(target_os = "windows")]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYEVENTF_KEYUP, VK_CONTROL, VK_LCONTROL, VK_RCONTROL,
};

pub fn cleanup_enigo_instance() {
    let mut enigo_guard = lock_arc_mutex(&ENIGO_INSTANCE);
    *enigo_guard = None;
    log::info!("已清理ENIGO实例资源");
}

#[cfg(target_os = "windows")]
fn release_ctrl_key_winapi() {
    const FUYUN_MARKER: usize = 0x46555955;
    unsafe {
        keybd_event(VK_CONTROL.0 as u8, 0, KEYEVENTF_KEYUP, FUYUN_MARKER);
        keybd_event(VK_LCONTROL.0 as u8, 0, KEYEVENTF_KEYUP, FUYUN_MARKER);
        keybd_event(VK_RCONTROL.0 as u8, 0, KEYEVENTF_KEYUP, FUYUN_MARKER);
    }
}

#[cfg(not(target_os = "windows"))]
fn release_ctrl_key_winapi() {}

pub fn release_ctrl_key_with_fallback(enigo: &mut enigo::Enigo) -> Result<(), String> {
    use enigo::{Direction, Keyboard};
    let enigo_result = enigo.key(CTRL_KEY, Direction::Release).map_err(|e| {
        AppErrorKind::SelectionCtrlReleaseFailed.to_frontend_json_with_details(format!("{}", e))
    });
    // Windows 下额外补发通用/左右 Ctrl 的 keyup，尽量消除偶发“Ctrl 卡住”。
    release_ctrl_key_winapi();
    enigo_result
}

pub(crate) fn release_ctrl_key_once(enigo: &mut enigo::Enigo) -> Result<(), String> {
    release_ctrl_key_with_fallback(enigo)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundWindowInfo {
    pub title: String,
    pub pid: u32,
    pub hwnd: isize,
}

pub fn remember_external_foreground_window(app_handle: &AppHandle) {
    let Some(state) = app_handle.try_state::<Arc<Mutex<AppState>>>() else {
        return;
    };
    let (is_fuyun, info) = foreground_window_info();
    if is_fuyun || info.pid == 0 {
        return;
    }
    let mut guard = lock_arc_mutex(state.inner());
    guard.last_external_foreground = Some(ForegroundTargetSnapshot {
        title: info.title,
        pid: info.pid,
        hwnd: info.hwnd,
    });
}

pub fn clear_external_foreground_snapshot(app_handle: &AppHandle) {
    let Some(state) = app_handle.try_state::<Arc<Mutex<AppState>>>() else {
        return;
    };
    let mut guard = lock_arc_mutex(state.inner());
    guard.last_external_foreground = None;
}

pub fn force_release_ctrl_key() -> Result<(), String> {
    use enigo::{Enigo, Settings};
    let mut last_error = None;
    for attempt in 0..2 {
        let release_result = {
            let mut enigo_guard = lock_arc_mutex(&ENIGO_INSTANCE);
            if enigo_guard.is_none() {
                *enigo_guard = Some(
                    Enigo::new(&Settings::default())
                        .map_err(|e| format!("初始化输入器失败: {}", e))?,
                );
            }
            let enigo = enigo_guard
                .as_mut()
                .ok_or_else(|| "输入器不可用".to_string())?;
            release_ctrl_key_once(enigo)
        };
        match release_result {
            Ok(_) => return Ok(()),
            Err(e) => {
                last_error = Some(e);
                if attempt < 1 {
                    thread::sleep(Duration::from_millis(8));
                }
            }
        }
    }
    Err(last_error.unwrap_or_else(|| AppErrorKind::SelectionCtrlReleaseFailed.to_frontend_json()))
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
