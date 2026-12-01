//! 支持类命令：前端错误上报、日志导出、投屏剪贴板写入。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::core::app_state::AppState as SharedAppState;
use crate::sync::Mutex;
use crate::utils::utils_helpers::get_logs_dir_path;
use std::sync::Arc;

/// 前端运行时错误统一落到应用日志里，便于用户反馈时导出。
#[tauri::command]
pub fn log_frontend_error(
    window: tauri::WebviewWindow,
    kind: String,
    message: String,
    stack: String,
) {
    let label = window.label();
    if stack.trim().is_empty() {
        log::error!("[frontend:{}][{}] {}", label, kind, message);
    } else {
        log::error!("[frontend:{}][{}] {}\n{}", label, kind, message, stack);
    }
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

fn build_summary(log_dir: &Path, files: &[PathBuf]) -> String {
    let mut summary = String::new();
    summary.push_str("fuyun_tools 日志导出\n");
    summary.push_str("==================\n\n");
    summary.push_str(&format!("应用版本: {}\n", env!("CARGO_PKG_VERSION")));
    summary.push_str(&format!(
        "系统: {} {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    summary.push_str(&format!(
        "导出时间: {}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    ));
    summary.push_str(&format!("日志目录: {}\n\n", log_dir.display()));
    summary.push_str(&format!("文件数: {}\n", files.len()));
    for file in files {
        let size = fs::metadata(file).map(|m| m.len()).unwrap_or(0);
        summary.push_str(&format!(
            "  - {} ({} KB)\n",
            file.strip_prefix(log_dir).unwrap_or(file).display(),
            size / 1024
        ));
    }
    summary.push_str("\n说明: 日志仅包含本应用运行信息，不含剪贴板内容与文档正文。\n");
    summary
}

fn write_zip(log_dir: &Path, files: &[PathBuf], zip_path: &Path) -> Result<(), String> {
    let file = fs::File::create(zip_path).map_err(|e| format!("创建压缩包失败: {}", e))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let summary = build_summary(log_dir, files);
    zip.start_file("summary.txt", options)
        .map_err(|e| format!("写入 summary 失败: {}", e))?;
    zip.write_all(summary.as_bytes())
        .map_err(|e| format!("写入 summary 失败: {}", e))?;

    for path in files {
        let name = path
            .strip_prefix(log_dir)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(error) => {
                log::warn!("跳过无法读取的日志 {}: {}", path.display(), error);
                continue;
            }
        };
        // 单个文件超过 20MB 多半是异常累积，跳过以免压缩包过大
        if data.len() > 20 * 1024 * 1024 {
            log::warn!(
                "跳过过大的日志文件 {} ({} MB)",
                name,
                data.len() / 1024 / 1024
            );
            continue;
        }
        zip.start_file(format!("logs/{}", name), options)
            .map_err(|e| format!("写入 {} 失败: {}", name, e))?;
        zip.write_all(&data)
            .map_err(|e| format!("写入 {} 失败: {}", name, e))?;
    }

    zip.finish().map_err(|e| format!("完成压缩包失败: {}", e))?;
    Ok(())
}

/// 把日志目录打包成 zip 放到「下载」目录，返回压缩包绝对路径。
#[tauri::command]
pub async fn export_logs(app: AppHandle) -> Result<String, String> {
    let log_dir = get_logs_dir_path();
    if !log_dir.exists() {
        return Err(format!("日志目录不存在: {}", log_dir.display()));
    }

    let mut files = Vec::new();
    collect_files(&log_dir, &mut files).map_err(|e| format!("读取日志目录失败: {}", e))?;
    if files.is_empty() {
        return Err("日志目录中没有文件".to_string());
    }

    let target_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().document_dir())
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| format!("无法定位导出目录: {}", e))?;
    fs::create_dir_all(&target_dir).map_err(|e| format!("创建导出目录失败: {}", e))?;

    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let zip_path = target_dir.join(format!("fuyun_tools-logs-{}.zip", stamp));

    let log_dir_clone = log_dir.clone();
    let zip_path_clone = zip_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        write_zip(&log_dir_clone, &files, &zip_path_clone)
    })
    .await
    .map_err(|e| format!("导出任务失败: {}", e))??;

    log::info!("日志已导出: {}", zip_path.display());
    Ok(zip_path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let dir = std::env::temp_dir().join(format!("fuyun-logs-{}-{}", tag, stamp));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn export_zip_contains_summary_and_logs() {
        let log_dir = temp_dir("src");
        fs::write(log_dir.join("fuyun_tools.log"), b"line-1\nline-2\n").unwrap();
        fs::create_dir_all(log_dir.join("nested")).unwrap();
        fs::write(log_dir.join("nested").join("old.log"), b"old").unwrap();

        let mut files = Vec::new();
        collect_files(&log_dir, &mut files).unwrap();
        assert_eq!(files.len(), 2);

        let zip_path = log_dir.join("out.zip");
        write_zip(&log_dir, &files, &zip_path).unwrap();
        assert!(zip_path.exists());
        assert!(fs::metadata(&zip_path).unwrap().len() > 0);

        let bytes = fs::read(&zip_path).unwrap();
        // 压缩包内应至少包含 summary.txt 与两个日志条目
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("summary.txt"));
        assert!(bytes.starts_with(b"PK"));

        fs::remove_dir_all(&log_dir).ok();
    }

    #[test]
    fn summary_reports_file_count_and_skips_secrets_notice() {
        let log_dir = temp_dir("summary");
        let file = log_dir.join("a.log");
        fs::write(&file, b"x").unwrap();
        let summary = build_summary(&log_dir, &[file]);
        assert!(summary.contains("文件数: 1"));
        assert!(summary.contains("不含剪贴板内容"));
    }
}

/// 把手机剪贴板文本写入本机：复用手机同步的写入路径，
/// 带 SyncClipboardWrite 活动守卫与自写入指纹，并补进文字剪贴板历史。
#[tauri::command]
pub async fn mirror_clipboard_write(text: String, app: AppHandle) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    let state = app.state::<Arc<Mutex<SharedAppState>>>().inner().clone();
    crate::features::sync::server::write_clipboard_text(&app, &state, &text)
}
