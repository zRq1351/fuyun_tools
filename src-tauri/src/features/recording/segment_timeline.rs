//! 音频分段与视频分段的时间轴校准（多段窗口录制）。
//!
//! 从 `recorder_service.rs` 拆出，逻辑未改动。

use std::sync::atomic::Ordering;

/// 停止采集时为活动音频分段标记终点（仅标记未设终点的最后一个分段）。
/// 每个分段只标记一次（第一个 end_ms 为 None 的段），合并阶段据此裁剪尾部，
/// 避免 2s 静音填充 + 采集队列残留与后续分段重叠（声音叠加）或超出视频时长。
pub(crate) fn mark_active_segment_end(
    segments: &mut [crate::features::recording::state::AudioSegment],
    end_ms: u64,
) {
    if let Some(seg) = segments.iter_mut().rev().find(|s| s.end_ms.is_none()) {
        seg.end_ms = Some(end_ms);
    }
}

/// 将音频分段整体前移 offset_ms（单锚点全局校正，与历史行为一致）。
pub(crate) fn shift_audio_segments_global(
    segments: &mut [crate::features::recording::state::AudioSegment],
    offset_ms: u64,
) {
    for seg in segments.iter_mut() {
        if seg.start_ms < offset_ms {
            seg.trim_start_ms = seg.trim_start_ms.saturating_add(offset_ms - seg.start_ms);
            seg.start_ms = 0;
        } else {
            seg.start_ms -= offset_ms;
            seg.trim_start_ms = 0;
        }
        if let Some(end_ms) = seg.end_ms.as_mut() {
            *end_ms = end_ms.saturating_sub(offset_ms);
        }
    }
}

/// 计算窗口录制各视频分段的 U→拼接时间轴 偏移表 δ_k：
/// 位于第 k 个分段 U 区间 [S_k, E_k) 的音频事件，其拼接后位置 = U − δ_k。
/// 分段时长优先使用容器实测值（measured_durations_ms）——模型推算值
/// (E_k−S_k)−A_k 不含停止信号轮询/编码器收尾的尾部延迟，每个暂停边界
/// 会累积 0~150ms 偏差，多次暂停后表现为渐进音画失步。
/// 推导：第 k 段内容的拼接起点 B_k = Σ_{j<k} D_k，故 V(u) = B_k + (u − S_k − A_k)。
/// last_calibrated_anchor 为停止时实时读取的末段锚点（含安全裕量），
/// total_u_ms 为录制结束时 U 时钟值（末段右边界 E_N）。
pub(crate) fn compute_window_segment_shifts(
    segments_meta: &[crate::features::recording::state::WindowVideoSegment],
    measured_durations_ms: &[Option<u64>],
    last_calibrated_anchor: u64,
    total_u_ms: u64,
) -> Vec<u64> {
    let mut shifts = Vec::with_capacity(segments_meta.len());
    let mut base_ms = 0u64;
    for (k, seg) in segments_meta.iter().enumerate() {
        let s_k = seg.u_start_ms;
        let e_k = segments_meta
            .get(k + 1)
            .map(|n| n.u_start_ms)
            .unwrap_or(total_u_ms)
            .max(s_k);
        let span = e_k.saturating_sub(s_k);
        let raw_anchor = seg
            .first_frame_anchor
            .as_ref()
            .map(|a| a.load(Ordering::Relaxed))
            .unwrap_or(0);
        // 末段以停止时实时读到的值为准；u64::MAX 表示该段从未出帧，按 0 处理避免负时长
        let a_k = if k + 1 == segments_meta.len() && raw_anchor != u64::MAX {
            last_calibrated_anchor
        } else if raw_anchor == u64::MAX {
            0
        } else {
            raw_anchor
        };
        // 时长来源：容器实测（含尾部收尾的真实长度）优先；探测失败回退模型推算。
        // 实测值做合理性钳制：不可能比 U 跨度长出太多（防止损坏头导致后续偏移爆炸）。
        let d_k = match measured_durations_ms.get(k).copied().flatten() {
            Some(d) => d.min(span.saturating_add(500)),
            None => span.saturating_sub(a_k),
        };
        shifts.push(s_k.saturating_add(a_k).saturating_sub(base_ms));
        base_ms = base_ms.saturating_add(d_k);
    }
    shifts
}

/// 找到 U 位置所属的视频分段序号（最后一个 u_start <= pos 的段；早于首段归 0）
pub(crate) fn find_window_cycle_index(
    segments_meta: &[crate::features::recording::state::WindowVideoSegment],
    u_pos: u64,
) -> usize {
    let mut idx = 0usize;
    for (k, seg) in segments_meta.iter().enumerate() {
        if seg.u_start_ms <= u_pos {
            idx = k;
        } else {
            break;
        }
    }
    idx
}

/// 按音频分段所属视频分段的偏移量校准其时间轴（多段窗口录制）
pub(crate) fn apply_window_cycle_shifts(
    segments: &mut [crate::features::recording::state::AudioSegment],
    segments_meta: &[crate::features::recording::state::WindowVideoSegment],
    shifts: &[u64],
) {
    if segments_meta.is_empty() || shifts.len() != segments_meta.len() {
        return;
    }
    for seg in segments.iter_mut() {
        let idx = find_window_cycle_index(segments_meta, seg.start_ms);
        let delta = shifts[idx];
        if seg.start_ms < delta {
            seg.trim_start_ms = seg.trim_start_ms.saturating_add(delta - seg.start_ms);
            seg.start_ms = 0;
        } else {
            seg.start_ms -= delta;
            seg.trim_start_ms = 0;
        }
        if let Some(end_ms) = seg.end_ms.as_mut() {
            *end_ms = end_ms.saturating_sub(delta);
        }
    }
}
