//! 覆盖窗口（overlay：剪贴板 / 截图 / 预览 / 工具条等无边框浮层）的显示、隐藏与生命周期事件。
//!
//! 从 `window_manager.rs` 拆出，逻辑未改动。

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager};

use crate::core::app_state::{AppState, OverlayLifecycleRecord};
use crate::sync::{lock_arc_mutex, Mutex};

use super::window_gc::{clear_hidden_since, mark_hidden_since};
use super::input_simulation::now_ms;
use super::window_manager::{ensure_window_for_label, notify_window_visibility_changed};

pub(crate) fn set_active_overlay_window(app_handle: &AppHandle, label: Option<&str>) {
    let Some(state) = app_handle.try_state::<Arc<Mutex<AppState>>>() else {
        return;
    };
    let mut guard = lock_arc_mutex(state.inner());
    guard.active_overlay_window = label.map(|value| value.to_string());
}

fn emit_overlay_window_lifecycle(app_handle: &AppHandle, label: &str, action: &str, focused: bool) {
    if let Some(state) = app_handle.try_state::<Arc<Mutex<AppState>>>() {
        let mut guard = lock_arc_mutex(state.inner());
        let record = OverlayLifecycleRecord {
            label: label.to_string(),
            action: action.to_string(),
            focused,
            occurred_at: now_ms(),
        };
        guard.last_overlay_lifecycle = Some(record.clone());
        guard.overlay_lifecycle_history.push_back(record);
        if guard.overlay_lifecycle_history.len() > 6 {
            guard.overlay_lifecycle_history.pop_front();
        }
    }
    if let Err(e) = app_handle.emit(
        "overlay-window-lifecycle",
        serde_json::json!({
            "label": label,
            "action": action,
            "focused": focused,
        }),
    ) {
        log::warn!("发送覆盖窗口生命周期事件失败: {}", e);
    }
}

pub(crate) fn show_overlay_window(
    app_handle: &AppHandle,
    label: &str,
    window: &tauri::WebviewWindow,
    focus: bool,
) -> bool {
    clear_hidden_since(label);
    if window.show().is_err() {
        return false;
    }
    if focus {
        let _ = window.set_focus();
        set_active_overlay_window(app_handle, Some(label));
    } else {
        set_active_overlay_window(app_handle, Some(label));
    }
    emit_overlay_window_lifecycle(app_handle, label, "shown", focus);
    true
}

pub(crate) fn hide_overlay_window(app_handle: &AppHandle, label: &str, window: &tauri::WebviewWindow) {
    let _ = window.hide();
    // 截图窗口隐藏 = 退出截图模式：必须收尾长截图会话，
    // 否则用户未点「完成」就退出时，会话会占着槽位导致长截图永久不可用
    if label == "screenshot" {
        crate::features::screenshot::longshot::cancel_active_manual_longshot(app_handle);
    }
    mark_hidden_since(label);
    let should_clear = app_handle
        .try_state::<Arc<Mutex<AppState>>>()
        .map(|state| {
            let guard = lock_arc_mutex(state.inner());
            guard.active_overlay_window.as_deref() == Some(label)
        })
        .unwrap_or(false);
    if should_clear {
        set_active_overlay_window(app_handle, None);
    }
    emit_overlay_window_lifecycle(app_handle, label, "hidden", false);
}

pub fn bind_overlay_window_events(
    window: &tauri::WebviewWindow,
    app_handle: AppHandle,
    label: impl Into<String>,
) {
    let label = label.into();
    let window_clone = window.clone();
    // 判断是否为结果窗口（翻译/解释/自定义提示词）
    let is_result_window = label.starts_with("result_");

    window.on_window_event(move |event| match event {
        tauri::WindowEvent::CloseRequested { api, .. } if !is_result_window => {
            api.prevent_close();
            hide_overlay_window(&app_handle, &label, &window_clone);
        }
        tauri::WindowEvent::Destroyed => {
            if label == "screenshot" {
                crate::features::screenshot::longshot::cancel_active_manual_longshot(&app_handle);
            }
            let (should_clear, visibility_cleared) = app_handle
                .try_state::<Arc<Mutex<AppState>>>()
                .map(|state| {
                    let mut guard = lock_arc_mutex(state.inner());
                    let clear = guard.active_overlay_window.as_deref() == Some(label.as_str());
                    if clear {
                        guard.active_overlay_window = None;
                    }
                    let cleared = match label.as_str() {
                        "clipboard" => {
                            guard.is_visible = false;
                            true
                        }
                        "image_clipboard" => {
                            guard.is_image_visible = false;
                            true
                        }
                        _ => false,
                    };
                    let record = OverlayLifecycleRecord {
                        label: label.clone(),
                        action: "destroyed".to_string(),
                        focused: false,
                        occurred_at: now_ms(),
                    };
                    guard.last_overlay_lifecycle = Some(record.clone());
                    guard.overlay_lifecycle_history.push_back(record);
                    if guard.overlay_lifecycle_history.len() > 6 {
                        guard.overlay_lifecycle_history.pop_front();
                    }
                    (clear, cleared)
                })
                .unwrap_or((false, false));
            if visibility_cleared {
                notify_window_visibility_changed();
            }
            if should_clear {
                let _ = app_handle.emit(
                    "overlay-window-lifecycle",
                    serde_json::json!({
                        "label": label,
                        "action": "destroyed",
                        "focused": false,
                    }),
                );
            }
        }
        _ => {}
    });
}

pub fn show_overlay_window_by_label(
    app_handle: &AppHandle,
    label: &str,
    focus: bool,
) -> Result<(), String> {
    ensure_window_for_label(app_handle, label).map_err(|e| {
        // 区分「功能禁用」与「窗口不存在」，便于诊断
        if e.contains("功能已禁用") {
            e
        } else {
            format!("窗口不存在: {}", label)
        }
    })?;
    let window = app_handle
        .get_webview_window(label)
        .ok_or_else(|| format!("窗口不存在: {}", label))?;
    if show_overlay_window(app_handle, label, &window, focus) {
        Ok(())
    } else {
        Err(format!("显示窗口失败: {}", label))
    }
}

pub fn hide_overlay_window_by_label(app_handle: &AppHandle, label: &str) -> Result<(), String> {
    if let Some(window) = app_handle.get_webview_window(label) {
        hide_overlay_window(app_handle, label, &window);
    }
    Ok(())
}

pub fn focus_overlay_window_by_label(app_handle: &AppHandle, label: &str) -> Result<(), String> {
    let window = app_handle
        .get_webview_window(label)
        .ok_or_else(|| format!("窗口不存在: {}", label))?;
    window
        .set_focus()
        .map_err(|e| format!("设置窗口焦点失败 {}: {}", label, e))?;
    set_active_overlay_window(app_handle, Some(label));
    emit_overlay_window_lifecycle(app_handle, label, "focused", true);
    Ok(())
}

pub fn bind_standard_window_close_to_hide(window: &tauri::WebviewWindow) {
    let window_clone = window.clone();
    let label = window.label().to_string();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window_clone.hide();
            mark_hidden_since(&label);
        }
    });
}

pub fn show_standard_window_by_label(app_handle: &AppHandle, label: &str) -> Result<(), String> {
    ensure_window_for_label(app_handle, label)?;
    clear_hidden_since(label);
    let window = app_handle
        .get_webview_window(label)
        .ok_or_else(|| format!("窗口不存在: {}", label))?;
    window
        .show()
        .map_err(|e| format!("显示窗口失败 {}: {}", label, e))?;
    window
        .set_focus()
        .map_err(|e| format!("设置窗口焦点失败 {}: {}", label, e))?;
    Ok(())
}
