//! 录制会话的错误文案与输出路径：ffmpeg stderr 摘要、退出错误、WGC 不可用提示、片段路径。
//!
//! 从 `recorder_service.rs` 拆出，逻辑未改动。

use std::path::PathBuf;

use crate::core::app_state::AppState as SharedAppState;
use crate::core::error::{AppError, ErrorCode};
use crate::core::error_codes::AppErrorKind;

pub(crate) fn push_stderr_tail(
    runtime: &mut crate::features::recording::state::RecordingRuntime,
    line: &str,
) {
    let text = line.trim();
    if text.is_empty() {
        return;
    }
    runtime.ffmpeg_stderr_tail.push_back(text.to_string());
    while runtime.ffmpeg_stderr_tail.len() > 6 {
        runtime.ffmpeg_stderr_tail.pop_front();
    }
}

pub(crate) fn build_exit_error_with_stderr(
    status_text: String,
    runtime: &crate::features::recording::state::RecordingRuntime,
) -> String {
    if runtime.ffmpeg_stderr_tail.is_empty() {
        return format!("录制进程异常退出: {}", status_text);
    }
    let tail = runtime
        .ffmpeg_stderr_tail
        .iter()
        .rev()
        .take(3)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" | ");
    format!("录制进程异常退出: {}；stderr: {}", status_text, tail)
}

// fn set_process_threads_suspended removed since it is no longer used and caused video corruption.

pub(crate) fn resolve_output_dir(
    state: &SharedAppState,
    request_output_dir: Option<String>,
) -> Result<PathBuf, AppError> {
    if let Some(dir) = request_output_dir {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    if !state.settings.recording_output_dir.trim().is_empty() {
        return Ok(PathBuf::from(state.settings.recording_output_dir.trim()));
    }
    let mut base = std::env::current_exe().map_err(|e| {
        AppError::new(
            ErrorCode::IoError,
            AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e)),
        )
    })?;
    let _ = base.pop();
    Ok(base.join("recordings"))
}

pub(crate) fn build_window_segment_path(
    output_dir: &std::path::Path,
    session_id: &str,
    segment_index: usize,
) -> PathBuf {
    output_dir.join(format!("{}.video.{}.tmp.mp4", session_id, segment_index))
}

pub(crate) fn is_benign_wgc_stop_error(details: &str) -> bool {
    let lower = details.to_lowercase();
    lower.contains("already stopped")
        || lower.contains("already stopped the capture")
        || lower.contains("capture has been closed")
        || lower.contains("operation is not valid in the current state")
        || lower.contains("borderconfigunsupported")
        || lower.contains("graphicscaptureapierror(borderconfigunsupported)")
}

pub(crate) fn build_window_capture_unavailable_details(details: &str) -> String {
    let trimmed = details.trim();
    if trimmed.is_empty() {
        "请确认目标窗口未最小化；若窗口包含受保护视频、硬件加速覆盖层或系统限制内容，请改用区域录制或全屏录制".to_string()
    } else {
        format!(
            "{}；请确认目标窗口未最小化；若窗口包含受保护视频、硬件加速覆盖层或系统限制内容，请改用区域录制或全屏录制",
            trimmed
        )
    }
}

pub(crate) fn build_window_capture_unavailable_error(details: &str) -> AppError {
    AppError::new(ErrorCode::ValidationError, "当前窗口不可录制")
        .with_details(build_window_capture_unavailable_details(details))
}

// ====================================================================
//  音频设备捕获管理
// ====================================================================
