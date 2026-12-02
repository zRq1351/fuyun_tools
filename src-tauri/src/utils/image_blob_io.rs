//! 图片二进制读写与编码：RGBA → PNG/WebP、blob 读取（含大图分块读取）、废弃 blob 清理。
//!
//! 从 `utils/image_clipboard.rs` 拆出，逻辑未改动。

use std::time::UNIX_EPOCH;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use image::ImageEncoder;

use crate::core::error_codes::AppErrorKind;

use super::image_clipboard::{IMAGE_CHUNK_SIZE, IMAGE_PNG_BASE64_CACHE, LARGE_IMAGE_THRESHOLD};

pub(crate) fn rgba_to_lossless_webp_bytes(
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let mut encoded = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut encoded)
        .write_image(rgba, width, height, image::ColorType::Rgba8.into())
        .map_err(|e| AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e)))?;
    Ok(encoded)
}

pub(crate) fn rgba_to_png_bytes_for_storage(
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let mut encoded = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(
        &mut encoded,
        image::codecs::png::CompressionType::Best,
        image::codecs::png::FilterType::Adaptive,
    )
    .write_image(rgba, width, height, image::ColorType::Rgba8.into())
    .map_err(|e| AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e)))?;
    Ok(encoded)
}

pub(crate) fn rgba_to_png_bytes(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let mut encoded = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(
        &mut encoded,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::NoFilter,
    )
    .write_image(rgba, width, height, image::ColorType::Rgba8.into())
    .map_err(|e| AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e)))?;
    Ok(encoded)
}

pub(crate) fn rgba_to_png_base64(rgba: &[u8], width: u32, height: u32) -> Result<String, String> {
    rgba_to_png_bytes(rgba, width, height).map(|encoded| BASE64_STANDARD.encode(encoded))
}

pub(crate) fn read_image_blob(path: &str, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let file_size = std::fs::metadata(path)
        .map(|m| m.len() as usize)
        .unwrap_or(0);

    if file_size > LARGE_IMAGE_THRESHOLD {
        log::debug!(
            "检测到大图片文件 ({}MB)，启用分块处理优化",
            file_size / (1024 * 1024)
        );
        return read_large_image_blob_chunked(path, width, height);
    }

    let bytes = std::fs::read(path)
        .map_err(|e| AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e)))?;
    if bytes.is_empty() {
        return Err(AppErrorKind::SystemImageDataEmpty.to_frontend_json());
    }
    let decoded = image::load_from_memory(&bytes)
        .map_err(|e| AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e)))?;
    let rgba = decoded.to_rgba8();
    if rgba.width() != width || rgba.height() != height {
        return Err(format!(
            "图片尺寸异常: 期望 {}x{} 实际 {}x{}",
            width,
            height,
            rgba.width(),
            rgba.height()
        ));
    }
    Ok(rgba.into_raw())
}

/// 分块读取大图片文件，减少内存峰值使用
pub(crate) fn read_large_image_blob_chunked(
    path: &str,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    use std::io::Read;

    let file = std::fs::File::open(path)
        .map_err(|e| AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e)))?;
    let mut reader = std::io::BufReader::new(file);

    let mut bytes = Vec::new();
    let mut chunk = vec![0u8; IMAGE_CHUNK_SIZE];

    loop {
        let bytes_read = reader.read(&mut chunk).map_err(|e| {
            AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e))
        })?;
        if bytes_read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..bytes_read]);

        if bytes.len() > LARGE_IMAGE_THRESHOLD * 2 {
            // 属预期路径（大文件分块读取），debug 级避免刷屏
            log::debug!(
                "图片文件过大 ({}MB)，可能影响性能",
                bytes.len() / (1024 * 1024)
            );
        }
    }

    if bytes.is_empty() {
        return Err(AppErrorKind::SystemImageDataEmpty.to_frontend_json());
    }

    let decoded = image::load_from_memory(&bytes)
        .map_err(|e| AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e)))?;
    let rgba = decoded.to_rgba8();

    if rgba.width() != width || rgba.height() != height {
        return Err(format!(
            "大图片尺寸异常: 期望 {}x{} 实际 {}x{}",
            width,
            height,
            rgba.width(),
            rgba.height()
        ));
    }

    log::debug!("大图片分块读取完成: {} bytes", rgba.len());
    Ok(rgba.into_raw())
}

pub(crate) fn read_image_png_base64(path: &str) -> Result<String, String> {
    let stamp = read_file_change_stamp(path).unwrap_or(0);
    if let Some((cached_stamp, cached_payload)) = IMAGE_PNG_BASE64_CACHE.lock().get(path).cloned() {
        if cached_stamp == stamp {
            return Ok(cached_payload);
        }
    }
    let bytes = std::fs::read(path)
        .map_err(|e| AppErrorKind::InternalError.to_frontend_json_with_details(format!("{}", e)))?;
    if bytes.is_empty() {
        return Err(AppErrorKind::SystemImageDataEmpty.to_frontend_json());
    }
    let payload = BASE64_STANDARD.encode(&bytes);
    IMAGE_PNG_BASE64_CACHE
        .lock()
        .put(path.to_string(), (stamp, payload.clone()));
    Ok(payload)
}

pub(crate) fn read_file_change_stamp(path: &str) -> Option<u64> {
    let metadata = std::fs::metadata(path).ok()?;
    let len = metadata.len();
    let modified = metadata.modified().ok()?;
    let modified_ms = modified
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Some(len ^ modified_ms.rotate_left(13))
}

pub(crate) fn cleanup_image_blob_files(paths: Vec<String>) {
    for path in paths {
        if path.trim().is_empty() {
            continue;
        }
        let _ = std::fs::remove_file(path);
    }
}

pub(crate) fn cleanup_image_blob_files_async(paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }
    std::thread::spawn(move || cleanup_image_blob_files(paths));
}
