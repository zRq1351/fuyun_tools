//! 窗口定位：剪贴板窗口贴任务栏、任务栏安全边距（多屏 / 任务栏在顶部也兼容）。
//!
//! 从 `window_manager.rs` 拆出，逻辑未改动。

use crate::core::config::CLIPBOARD_WINDOW_BOTTOM_EXTRA_MARGIN;

#[cfg(target_os = "windows")]
use windows::Win32::Foundation::{POINT, RECT};
#[cfg(target_os = "windows")]
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SystemParametersInfoW, SM_CYSCREEN, SPI_GETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

/// 设置窗口位置和大小
pub fn set_window_position(window: &tauri::WebviewWindow, bottom_offset: i32) {
    if let Ok(Some(monitor)) = window.current_monitor() {
        let monitor_position = monitor.position();
        let screen_size = monitor.size();
        let scale_factor = monitor.scale_factor();
        // 多显示器：按目标显示器工作区计算任务栏安全边距，而非主屏 SPI_GETWORKAREA
        let taskbar_safe_offset = get_taskbar_safe_offset_for_monitor(
            monitor_position.x,
            monitor_position.y,
            screen_size.width as i32,
            screen_size.height as i32,
        ) + bottom_offset.max(0);

        // 使用逻辑宽度（物理宽度 / 缩放因子）
        let window_width = (screen_size.width as f64 / scale_factor) as u32;
        let window_height = 360u32;

        let _ = window.set_size(tauri::LogicalSize::new(window_width, window_height));

        // 使用物理坐标计算位置
        let target_x = monitor_position.x;
        let target_y = monitor_position.y + screen_size.height as i32
            - (window_height as f64 * scale_factor) as i32
            - taskbar_safe_offset;
        let _ = window.set_position(tauri::PhysicalPosition::new(target_x, target_y));
    }
}

/// 获取任务栏安全偏移量（物理像素）
/// 根据目标显示器矩形查询该显示器 work area，兼容多屏/不同任务栏位置
#[cfg(target_os = "windows")]
fn get_taskbar_safe_offset_for_monitor(mon_x: i32, mon_y: i32, mon_w: i32, mon_h: i32) -> i32 {
    unsafe {
        let center = POINT {
            x: mon_x + mon_w / 2,
            y: mon_y + mon_h / 2,
        };
        let hmon = MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            // 任务栏在底部：monitor.bottom - work.bottom；在顶部：work.top - monitor.top
            let bottom_inset = mi.rcMonitor.bottom - mi.rcWork.bottom;
            let top_inset = mi.rcWork.top - mi.rcMonitor.top;
            return bottom_inset.max(top_inset).max(0) + CLIPBOARD_WINDOW_BOTTOM_EXTRA_MARGIN;
        }
        // 回退：主屏 work area
        let mut work_area: RECT = std::mem::zeroed();
        if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut work_area as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
        {
            let screen_height = GetSystemMetrics(SM_CYSCREEN);
            return (screen_height - work_area.bottom).max(0)
                + CLIPBOARD_WINDOW_BOTTOM_EXTRA_MARGIN;
        }
    }
    CLIPBOARD_WINDOW_BOTTOM_EXTRA_MARGIN
}

/// 获取任务栏安全偏移量
#[cfg(not(target_os = "windows"))]
fn get_taskbar_safe_offset_for_monitor(_mon_x: i32, _mon_y: i32, _mon_w: i32, _mon_h: i32) -> i32 {
    CLIPBOARD_WINDOW_BOTTOM_EXTRA_MARGIN
}
