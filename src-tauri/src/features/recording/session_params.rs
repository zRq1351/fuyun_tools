//! 录制目标解析与区域归一化：窗口/区域/整屏 target 字符串 → 采集参数。
//!
//! 从 `recorder_service.rs` 拆出，逻辑未改动。

#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use crate::features::recording::wgc_capture::{
    enumerate_monitors_with_rects, pick_monitor_and_local_rect,
};
use super::recorder_service::now_unix_ms;

pub(crate) fn derive_audio_segment_start_ms(
    runtime: &crate::features::recording::state::RecordingRuntime,
    stream_start_unix_ms: Option<u64>,
) -> u64 {
    let elapsed_now_ms = runtime.snapshot().elapsed_ms;
    match stream_start_unix_ms {
        Some(start_unix) => {
            let now_ms_i64 = now_unix_ms();
            let age_ms = if now_ms_i64 > 0 && (now_ms_i64 as u64) >= start_unix {
                (now_ms_i64 as u64) - start_unix
            } else {
                0
            };
            elapsed_now_ms.saturating_sub(age_ms)
        }
        None => elapsed_now_ms,
    }
}

pub(crate) fn parse_region_target(target_id: &str) -> Option<(i32, i32, u32, u32)> {
    let parts: Vec<&str> = target_id.split(',').map(|s| s.trim()).collect();
    if parts.len() != 4 {
        return None;
    }
    let x = parts[0].parse::<i32>().ok()?;
    let y = parts[1].parse::<i32>().ok()?;
    let width = parts[2].parse::<u32>().ok()?;
    let height = parts[3].parse::<u32>().ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    Some((x, y, width, height))
}

/// WGC 托管目标（窗口/单屏/区域）统一判定：这些模式的视频由 WGC 线程产出，
/// 暂停/恢复/停止走 WGC 语义而非 ffmpeg 进程语义。
pub(crate) fn is_wgc_target(target_type: &str) -> bool {
    matches!(target_type, "window" | "wgc_screen" | "wgc_region")
}

/// 解析显示器目标编码：
/// - "wgc_screen" + "mon=0" → (0, None)
/// - "wgc_region" + "mon=1,crop=100,200,800,600" → (1, Some((100,200,800,600)))，局部非负坐标
pub(crate) type WgcMonitorTarget = Option<(usize, Option<(u32, u32, u32, u32)>)>;

pub(crate) fn parse_wgc_monitor_target(target_type: &str, target_id: &str) -> WgcMonitorTarget {
    if target_type != "wgc_screen" && target_type != "wgc_region" {
        return None;
    }
    let (mon_part, rest) = match target_id.trim().split_once(',') {
        Some((m, r)) => (m, Some(r)),
        None => (target_id.trim(), None),
    };
    let index = mon_part
        .strip_prefix("mon=")?
        .trim()
        .parse::<usize>()
        .ok()?;
    match (target_type, rest) {
        ("wgc_screen", None) => Some((index, None)),
        ("wgc_region", Some(rest)) => {
            let crop = rest.trim().strip_prefix("crop=")?;
            let (x, y, w, h) = parse_region_target(crop)?;
            if x < 0 || y < 0 {
                return None;
            }
            Some((index, Some((x as u32, y as u32, w, h))))
        }
        _ => None,
    }
}

/// 解析 screen 模式显式指定的显示器目标："mon=N" / "monitor=N"（大小写不敏感）；未指定返回 None
pub(crate) fn parse_screen_explicit_monitor(target_id: &str) -> Option<usize> {
    let raw = target_id.trim().to_lowercase();
    let value = raw
        .strip_prefix("mon=")
        .or_else(|| raw.strip_prefix("monitor="))?;
    value.trim().parse::<usize>().ok()
}

#[cfg(target_os = "windows")]
pub(crate) fn resolve_wgc_monitor_start_params(target_type: &str, target_id: &str) -> WgcMonitorTarget {
    match target_type {
        "region" => {
            let rect = parse_region_target(target_id)?;
            let normalized = normalize_region_to_virtual_screen(rect.0, rect.1, rect.2, rect.3)?;
            pick_monitor_and_local_rect(normalized, &enumerate_monitors_with_rects())
                .map(|(idx, lx, ly, w, h)| (idx, Some((lx, ly, w, h))))
        }
        _ => parse_wgc_monitor_target(target_type, target_id),
    }
}

#[cfg(not(target_os = "windows"))]
fn resolve_wgc_monitor_start_params(
    _target_type: &str,
    _target_id: &str,
) -> Option<(usize, Option<(u32, u32, u32, u32)>)> {
    None
}

#[cfg(target_os = "windows")]
pub(crate) fn normalize_region_to_virtual_screen(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Option<(i32, i32, u32, u32)> {
    let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
    let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
    if vw <= 0 || vh <= 0 {
        return None;
    }
    let min_x = vx as i64;
    let min_y = vy as i64;
    let max_x = min_x + vw as i64;
    let max_y = min_y + vh as i64;
    let raw_x = x as i64;
    let raw_y = y as i64;
    let raw_w = width as i64;
    let raw_h = height as i64;
    let clamped_x = raw_x.max(min_x).min(max_x - 1);
    let clamped_y = raw_y.max(min_y).min(max_y - 1);
    let available_w = (max_x - clamped_x).max(1);
    let available_h = (max_y - clamped_y).max(1);
    let clamped_w = raw_w.max(1).min(available_w);
    let clamped_h = raw_h.max(1).min(available_h);
    Some((
        clamped_x as i32,
        clamped_y as i32,
        clamped_w as u32,
        clamped_h as u32,
    ))
}

#[cfg(not(target_os = "windows"))]
fn normalize_region_to_virtual_screen(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Option<(i32, i32, u32, u32)> {
    Some((x, y, width.max(1), height.max(1)))
}
