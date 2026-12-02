//! 闲置窗口回收（降低 WebView2 常驻内存）。
//!
//! 隐藏超过 TTL 的功能窗口会被 destroy，下次使用时由 `ensure_*_window` 懒创建。
//! 从 `window_manager.rs` 拆出，逻辑未改动。

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{LazyLock, Mutex as StdMutex};
use tauri::{AppHandle, Manager};

use super::window_manager::destroy_window_by_label;

fn hidden_since_map() -> &'static StdMutex<HashMap<String, std::time::Instant>> {
    static MAP: LazyLock<StdMutex<HashMap<String, std::time::Instant>>> =
        LazyLock::new(|| StdMutex::new(HashMap::new()));
    &MAP
}

fn last_gc_destroyed_map() -> &'static StdMutex<HashMap<String, std::time::Instant>> {
    static MAP: LazyLock<StdMutex<HashMap<String, std::time::Instant>>> =
        LazyLock::new(|| StdMutex::new(HashMap::new()));
    &MAP
}

fn recently_recreated_labels() -> &'static StdMutex<HashSet<String>> {
    static SET: LazyLock<StdMutex<HashSet<String>>> =
        LazyLock::new(|| StdMutex::new(HashSet::new()));
    &SET
}

fn idle_gc_stats_store() -> &'static StdMutex<IdleGcStats> {
    static STORE: LazyLock<StdMutex<IdleGcStats>> = LazyLock::new(|| {
        StdMutex::new(IdleGcStats {
            scan_count: 0,
            destroyed_count: 0,
            skipped_visible: 0,
            skipped_missing: 0,
            thrash_deferred: 0,
            last_events: VecDeque::new(),
        })
    });
    &STORE
}

/// GC 销毁后短时间又重建 → 下一轮 GC 推迟销毁，避免 thrash
const GC_THRASH_WINDOW: std::time::Duration = std::time::Duration::from_secs(60);

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdleGcEvent {
    pub at_ms: i64,
    pub label: String,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdleGcStatsSnapshot {
    pub scan_count: u64,
    pub destroyed_count: u64,
    pub skipped_visible: u64,
    pub skipped_missing: u64,
    pub thrash_deferred: u64,
    pub last_events: Vec<IdleGcEvent>,
}

#[derive(Debug)]
struct IdleGcStats {
    scan_count: u64,
    destroyed_count: u64,
    skipped_visible: u64,
    skipped_missing: u64,
    thrash_deferred: u64,
    last_events: VecDeque<IdleGcEvent>,
}

fn push_idle_gc_event(label: &str, action: &str, detail: &str) {
    let mut stats = idle_gc_stats_store()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    match action {
        "destroyed" => stats.destroyed_count += 1,
        "skip_visible" => stats.skipped_visible += 1,
        "skip_missing" => stats.skipped_missing += 1,
        "thrash_defer" => stats.thrash_deferred += 1,
        _ => {}
    }
    stats.last_events.push_back(IdleGcEvent {
        at_ms: crate::ui::commands::now_unix_ms() as i64,
        label: label.to_string(),
        action: action.to_string(),
        detail: detail.to_string(),
    });
    while stats.last_events.len() > 20 {
        stats.last_events.pop_front();
    }
}

/// 纯函数：是否因「GC 后快速重建」而推迟本轮销毁
pub(crate) fn should_defer_gc_for_thrash(recently_recreated: bool) -> bool {
    recently_recreated
}

pub fn get_idle_window_gc_stats() -> IdleGcStatsSnapshot {
    let stats = idle_gc_stats_store()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    IdleGcStatsSnapshot {
        scan_count: stats.scan_count,
        destroyed_count: stats.destroyed_count,
        skipped_visible: stats.skipped_visible,
        skipped_missing: stats.skipped_missing,
        thrash_deferred: stats.thrash_deferred,
        last_events: stats.last_events.iter().cloned().collect(),
    }
}

pub(crate) fn mark_hidden_since(label: &str) {
    let mut map = hidden_since_map().lock().unwrap_or_else(|p| p.into_inner());
    map.insert(label.to_string(), std::time::Instant::now());
}

pub(crate) fn clear_hidden_since(label: &str) {
    let mut map = hidden_since_map().lock().unwrap_or_else(|p| p.into_inner());
    map.remove(label);
}

/// 懒创建路径调用：若距上次 GC 销毁在 thrash 窗口内，标记本轮 GC 推迟
pub(crate) fn note_window_recreate_if_after_gc(label: &str) {
    let destroyed_at = {
        let map = last_gc_destroyed_map()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        map.get(label).copied()
    };
    if let Some(at) = destroyed_at {
        if at.elapsed() <= GC_THRASH_WINDOW {
            let mut set = recently_recreated_labels()
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            set.insert(label.to_string());
        }
    }
}

/// 可闲置销毁的功能窗口（settings 常驻，不销毁）
/// document_manager_widget / selection_toolbar：高频唤起，销毁重建体验差
fn idle_gc_eligible(label: &str) -> bool {
    matches!(
        label,
        "clipboard"
            | "text_preview"
            | "image_clipboard"
            | "image_preview"
            | "screenshot"
            | "longshot_toolbar"
            | "longshot_border"
            | "recording_toolbar"
            | "launcher"
            | "document_manager"
    )
}

fn idle_gc_ttl(label: &str) -> std::time::Duration {
    match label {
        // 会话型工具条：用完较快回收
        "longshot_toolbar" | "longshot_border" | "recording_toolbar" => {
            std::time::Duration::from_secs(120)
        }
        // 高频但可重建
        "clipboard" | "image_clipboard" => std::time::Duration::from_secs(300),
        _ => std::time::Duration::from_secs(180),
    }
}

/// 启动后台扫描：隐藏且闲置超时的功能窗口将被 destroy，再次使用时懒创建
pub fn start_idle_window_gc(app_handle: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            {
                let mut stats = idle_gc_stats_store()
                    .lock()
                    .unwrap_or_else(|p| p.into_inner());
                stats.scan_count += 1;
            }
            let now = std::time::Instant::now();
            let expired: Vec<String> = {
                let map = hidden_since_map().lock().unwrap_or_else(|p| p.into_inner());
                map.iter()
                    .filter(|(label, since)| {
                        idle_gc_eligible(label) && now.duration_since(**since) >= idle_gc_ttl(label)
                    })
                    .map(|(label, _)| label.clone())
                    .collect()
            };
            for label in expired {
                // thrash 防护：GC 后 60s 内又打开过的窗口，本轮跳过销毁
                let recently_recreated = {
                    let mut set = recently_recreated_labels()
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    set.remove(&label)
                };
                if should_defer_gc_for_thrash(recently_recreated) {
                    push_idle_gc_event(&label, "thrash_defer", "GC 后快速重建，本轮跳过销毁");
                    // 重置隐藏计时，避免下一轮立刻再判过期
                    mark_hidden_since(&label);
                    continue;
                }

                let Some(window) = app_handle.get_webview_window(&label) else {
                    clear_hidden_since(&label);
                    push_idle_gc_event(&label, "skip_missing", "窗口不存在");
                    continue;
                };
                // 仍可见则不销毁
                if matches!(window.is_visible(), Ok(true)) {
                    clear_hidden_since(&label);
                    push_idle_gc_event(&label, "skip_visible", "窗口仍可见");
                    continue;
                }
                destroy_window_by_label(&app_handle, &label);
                {
                    let mut map = last_gc_destroyed_map()
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    map.insert(label.clone(), std::time::Instant::now());
                }
                push_idle_gc_event(&label, "destroyed", "闲置窗口已销毁");
            }
        }
    });
}

#[cfg(test)]
mod idle_gc_tests {
    use super::*;

    #[test]
    fn test_should_defer_gc_for_thrash() {
        assert!(should_defer_gc_for_thrash(true));
        assert!(!should_defer_gc_for_thrash(false));
    }

    #[test]
    fn test_idle_gc_eligible_excludes_widget_and_settings() {
        assert!(idle_gc_eligible("clipboard"));
        assert!(idle_gc_eligible("launcher"));
        assert!(!idle_gc_eligible("document_manager_widget"));
        assert!(!idle_gc_eligible("settings"));
    }

    #[test]
    fn test_idle_gc_stats_snapshot_events_capped() {
        let snap = get_idle_window_gc_stats();
        assert!(snap.last_events.len() <= 20);
    }
}
