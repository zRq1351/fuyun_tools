//! 系统音频 / 麦克风采集启动：设备选择、失败回退、流启动时刻对齐与错误上报。
//!
//! 从 `recorder_service.rs` 拆出，逻辑未改动。

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tauri::AppHandle;

use crate::core::error_codes::AppErrorKind;
use crate::features::recording::error_codes::AUDIO_DEVICE_NOT_FOUND;
use crate::features::recording::events::{
    emit_recording_effective_audio_device, emit_recording_error,
};
use crate::features::recording::native_wasapi::{
    start_microphone_wav_with_device, start_process_loopback_wavs,
    start_system_loopback_aac_with_device,
};
use super::session_params::derive_audio_segment_start_ms;

pub(crate) fn ensure_system_audio_capture_started(
    app: &AppHandle,
    runtime: &mut crate::features::recording::state::RecordingRuntime,
    output_dir: &std::path::Path,
    session_id: &str,
    emit_error_on_fail: bool,
) -> Result<(), String> {
    // 确保 enabled_flag 和 pause_flag 始终存在，即使提前返回
    if runtime.system_audio_enabled_flag.is_none() {
        runtime.system_audio_enabled_flag = Some(Arc::new(AtomicBool::new(false)));
    }
    if runtime.recording_pause_flag.is_none() {
        runtime.recording_pause_flag = Some(Arc::new(AtomicBool::new(false)));
    }
    if !runtime.system_audio_threads.is_empty() {
        return Ok(());
    }
    let enabled_flag = runtime
        .system_audio_enabled_flag
        .get_or_insert_with(|| Arc::new(AtomicBool::new(false)))
        .clone();
    let pause_flag = runtime
        .recording_pause_flag
        .get_or_insert_with(|| Arc::new(AtomicBool::new(false)))
        .clone();
    // 设备错误槽位：采集线程 err_fn 写入、stats_loop 周期读取上报（原生路径无 stderr 可解析）
    let error_slot: crate::features::recording::state::AudioDeviceErrorSlot =
        Arc::new(std::sync::Mutex::new(None));
    runtime.system_audio_error_slot = Some(error_slot.clone());
    let seg_idx = runtime.system_audio_segments.len();
    if !runtime.system_audio_process_ids.is_empty() {
        let process_ids = runtime.system_audio_process_ids.clone();
        let output_paths = process_ids
            .iter()
            .enumerate()
            .map(|(idx, pid)| {
                output_dir.join(format!(
                    "{}.sys.proc{}.seg{}.wav",
                    session_id,
                    pid,
                    seg_idx + idx
                ))
            })
            .collect::<Vec<_>>();
        let first_try = start_process_loopback_wavs(
            process_ids,
            output_paths.clone(),
            enabled_flag.clone(),
            pause_flag.clone(),
            error_slot.clone(),
        );
        return match first_try {
            Ok(handle) => {
                let stream_start_ms = handle.stream_start_unix_ms;
                runtime.system_audio_stop_flag = Some(handle.stop_flag.clone());
                runtime.system_audio_threads = handle.joins;
                // 用采集线程回传的精确流启动时刻对齐时间轴，避免音频段整体偏早/偏晚
                let actual_start_ms = derive_audio_segment_start_ms(runtime, stream_start_ms);
                runtime.system_audio_stream_start_ms = Some(actual_start_ms);
                for p in output_paths {
                    runtime.system_audio_segments.push(
                        crate::features::recording::state::AudioSegment {
                            path: p,
                            start_ms: actual_start_ms,
                            trim_start_ms: 0,
                            end_ms: None,
                        },
                    );
                }
                Ok(())
            }
            Err(e) => {
                if emit_error_on_fail {
                    emit_recording_error(app, Some(session_id), AUDIO_DEVICE_NOT_FOUND, e.as_str());
                }
                Err(e)
            }
        };
    }
    let sys_wav = if seg_idx == 0 {
        output_dir.join(format!("{}.sys.wav", session_id))
    } else {
        output_dir.join(format!("{}.sys.{}.wav", session_id, seg_idx))
    };

    let sys_aac = sys_wav.with_extension("aac");
    let mut system_fell_back_to_default = false;
    let first_try = start_system_loopback_aac_with_device(
        runtime.system_audio_device_id.clone(),
        sys_aac.clone(),
        enabled_flag.clone(),
        pause_flag.clone(),
        Some(runtime.audio_bitrate_kbps.max(32)),
        error_slot.clone(),
    );
    let start_result = match first_try {
        Ok(h) => Ok(h),
        Err(first_err) => {
            if runtime.system_audio_device_id.is_some() {
                runtime.system_audio_device_id = None;
                system_fell_back_to_default = true;
                start_system_loopback_aac_with_device(
                    None,
                    sys_aac.clone(),
                    enabled_flag,
                    pause_flag,
                    Some(runtime.audio_bitrate_kbps.max(32)),
                    error_slot,
                )
                .map_err(|second_err| format!("{}；回退默认设备失败: {}", first_err, second_err))
            } else {
                Err(first_err)
            }
        }
    };
    match start_result {
        Ok(handle) => {
            if system_fell_back_to_default {
                // 通知前端实际生效设备已变为默认：消除双侧状态脱节
                emit_recording_effective_audio_device(app, Some(session_id), "system", None);
            }
            let stream_start_ms = handle.stream_start_unix_ms;
            runtime.system_audio_wav_path = Some(sys_aac);
            runtime.system_audio_stop_flag = Some(handle.stop_flag.clone());
            runtime.system_audio_threads = handle.join.into_iter().collect();
            // 用采集线程回传的精确流启动时刻对齐时间轴（含设备初始化/回退的实际延迟）
            let actual_start_ms = derive_audio_segment_start_ms(runtime, stream_start_ms);
            runtime.system_audio_stream_start_ms = Some(actual_start_ms);
            if let Some(path) = runtime.system_audio_wav_path.clone() {
                runtime.system_audio_segments.push(
                    crate::features::recording::state::AudioSegment {
                        path,
                        start_ms: actual_start_ms,
                        trim_start_ms: 0,
                        end_ms: None,
                    },
                );
            } else {
                return Err(AppErrorKind::InternalError.to_frontend_json());
            }
            Ok(())
        }
        Err(e) => {
            if emit_error_on_fail {
                emit_recording_error(app, Some(session_id), AUDIO_DEVICE_NOT_FOUND, e.as_str());
            }
            Err(e)
        }
    }
}

pub(crate) fn ensure_mic_capture_started(
    app: &AppHandle,
    runtime: &mut crate::features::recording::state::RecordingRuntime,
    output_dir: &std::path::Path,
    session_id: &str,
    emit_error_on_fail: bool,
) -> Result<(), String> {
    if runtime.mic_audio_enabled_flag.is_none() {
        runtime.mic_audio_enabled_flag = Some(Arc::new(AtomicBool::new(false)));
    }
    if runtime.recording_pause_flag.is_none() {
        runtime.recording_pause_flag = Some(Arc::new(AtomicBool::new(false)));
    }
    if runtime.mic_audio_thread.is_some() {
        return Ok(());
    }
    let enabled_flag = runtime
        .mic_audio_enabled_flag
        .get_or_insert_with(|| Arc::new(AtomicBool::new(false)))
        .clone();
    let pause_flag = runtime
        .recording_pause_flag
        .get_or_insert_with(|| Arc::new(AtomicBool::new(false)))
        .clone();
    // 设备错误槽位：采集线程 err_fn 写入、stats_loop 周期读取上报
    let error_slot: crate::features::recording::state::AudioDeviceErrorSlot =
        Arc::new(std::sync::Mutex::new(None));
    runtime.mic_audio_error_slot = Some(error_slot.clone());
    let seg_idx = runtime.mic_audio_segments.len();
    let mic_wav = if seg_idx == 0 {
        output_dir.join(format!("{}.mic.wav", session_id))
    } else {
        output_dir.join(format!("{}.mic.{}.wav", session_id, seg_idx))
    };
    let mut mic_fell_back_to_default = false;
    let first_try = start_microphone_wav_with_device(
        runtime.mic_audio_device_id.clone(),
        mic_wav.clone(),
        enabled_flag.clone(),
        pause_flag.clone(),
        error_slot.clone(),
    );
    let start_result = match first_try {
        Ok(h) => Ok(h),
        Err(first_err) => {
            if runtime.mic_audio_device_id.is_some() {
                runtime.mic_audio_device_id = None;
                mic_fell_back_to_default = true;
                start_microphone_wav_with_device(
                    None,
                    mic_wav.clone(),
                    enabled_flag,
                    pause_flag,
                    error_slot,
                )
                .map_err(|second_err| format!("{}；回退默认设备失败: {}", first_err, second_err))
            } else {
                Err(first_err)
            }
        }
    };
    match start_result {
        Ok(handle) => {
            if mic_fell_back_to_default {
                emit_recording_effective_audio_device(app, Some(session_id), "mic", None);
            }
            let stream_start_ms = handle.stream_start_unix_ms;
            runtime.mic_audio_wav_path = Some(mic_wav);
            runtime.mic_audio_stop_flag = Some(handle.stop_flag.clone());
            runtime.mic_audio_thread = handle.joins.into_iter().next();
            // 用采集线程回传的精确流启动时刻对齐时间轴，避免麦克风相对系统音频提前/滞后
            let actual_start_ms = derive_audio_segment_start_ms(runtime, stream_start_ms);
            runtime.mic_audio_stream_start_ms = Some(actual_start_ms);
            if let Some(path) = runtime.mic_audio_wav_path.clone() {
                runtime
                    .mic_audio_segments
                    .push(crate::features::recording::state::AudioSegment {
                        path,
                        start_ms: actual_start_ms,
                        trim_start_ms: 0,
                        end_ms: None,
                    });
            } else {
                return Err(AppErrorKind::InternalError.to_frontend_json());
            }
            Ok(())
        }
        Err(e) => {
            if emit_error_on_fail {
                emit_recording_error(app, Some(session_id), AUDIO_DEVICE_NOT_FOUND, e.as_str());
            }
            Err(e)
        }
    }
}
