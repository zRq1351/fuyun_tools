//! 异步预览生成器：提交任务 → 后台线程缩放并编码 PNG → 落库 + 广播 `preview-ready`。
//!
//! 从 `utils/image_clipboard.rs` 拆出，逻辑未改动。

use std::num::NonZeroUsize;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, LazyLock};

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use image::imageops::FilterType;
use image::{DynamicImage, RgbaImage};
use lru::LruCache;
use tauri::Emitter;

use crate::sync::{lock_arc_mutex, Mutex};
use crate::utils::image_store;

use super::image_blob_io::rgba_to_png_bytes_for_storage;

/// 预览图长边上限（像素）
const IMAGE_PREVIEW_MAX_EDGE: u32 = 240;

/// 获取异步生成的预览（全局访问）
/// 缓存与 DB I/O 分开持锁，避免全局预览锁被 SQLite 阻塞
pub fn get_async_preview(item_id: &str) -> Option<(u32, u32, String)> {
    {
        let generator = PREVIEW_GENERATOR
            .lock()
            .unwrap_or_else(|never| match never {});
        if let Some(preview) = generator.peek_cache(item_id) {
            return Some(preview);
        }
    }
    if let Ok(Some(preview)) = image_store::load_async_preview(item_id) {
        let generator = PREVIEW_GENERATOR
            .lock()
            .unwrap_or_else(|never| match never {});
        generator.put_cache(item_id.to_string(), preview.clone());
        return Some(preview);
    }
    None
}

/// 提交一张图去生成预览（主文件 add_image 路径调用）
pub(crate) fn submit_preview_task(item_id: String, rgba: Arc<Vec<u8>>, width: u32, height: u32) {
    let generator = PREVIEW_GENERATOR
        .lock()
        .unwrap_or_else(|never| match never {});
    generator.submit_task(PreviewGenerationTask {
        item_id,
        rgba,
        width,
        height,
    });
}

/// 检查预览是否已就绪（全局访问）
pub fn is_preview_ready(item_id: &str) -> bool {
    get_async_preview(item_id).is_some()
}

#[derive(Clone)]
pub(crate) struct PendingImageData {
    pub(crate) rgba: Arc<Vec<u8>>,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// 预览生成任务
struct PreviewGenerationTask {
    item_id: String,
    rgba: Arc<Vec<u8>>,
    width: u32,
    height: u32,
}

struct PreviewPersistTask {
    item_id: String,
    preview_width: u32,
    preview_height: u32,
    preview_base64: String,
}

/// 异步预览生成器
static PREVIEW_GENERATOR: LazyLock<Arc<Mutex<PreviewGenerator>>> =
    LazyLock::new(|| Arc::new(Mutex::new(PreviewGenerator::new(None))));

/// 带 AppHandle 的预览生成器初始化
pub fn init_preview_generator_with_app_handle(app_handle: tauri::AppHandle) {
    let mut generator = PREVIEW_GENERATOR
        .lock()
        .unwrap_or_else(|never| match never {});
    *generator = PreviewGenerator::new(Some(app_handle));
}

type PreviewCacheValue = (u32, u32, String);
type PreviewCache = Arc<Mutex<LruCache<String, PreviewCacheValue>>>;

struct PreviewGenerator {
    task_tx: SyncSender<PreviewGenerationTask>,
    _persist_tx: SyncSender<PreviewPersistTask>,
    preview_cache: PreviewCache,
}

impl PreviewGenerator {
    fn new(app_handle: Option<tauri::AppHandle>) -> Self {
        let (task_tx, task_rx) = sync_channel::<PreviewGenerationTask>(10);
        let (persist_tx, persist_rx) = sync_channel::<PreviewPersistTask>(32);
        let preview_cache = Arc::new(Mutex::new(LruCache::new(
            NonZeroUsize::new(100).unwrap_or(NonZeroUsize::MIN),
        )));

        let cache_clone = preview_cache.clone();
        let app_handle_clone = app_handle.clone();
        let persist_tx_clone = persist_tx.clone();
        std::thread::spawn(move || {
            while let Ok(task) = task_rx.recv() {
                let (preview_width, preview_height, preview_base64) =
                    build_preview_from_rgba(&task.rgba, task.width, task.height);
                let item_id = task.item_id.clone();

                let mut cache = lock_arc_mutex(&cache_clone);
                cache.put(
                    item_id.clone(),
                    (preview_width, preview_height, preview_base64.clone()),
                );
                drop(cache);

                if let Some(ref handle) = app_handle_clone {
                    let preview_url = format!("data:image/png;base64,{}", preview_base64);
                    let _ = handle.emit(
                        "preview-ready",
                        serde_json::json!({
                            "itemId": item_id,
                            "previewUrl": preview_url
                        }),
                    );
                    log::debug!("已发送预览就绪事件: {}", item_id);
                }

                let persist_task = PreviewPersistTask {
                    item_id: item_id.clone(),
                    preview_width,
                    preview_height,
                    preview_base64,
                };
                if let Err(e) = persist_tx_clone.send(persist_task) {
                    log::error!("发送预览落库任务失败: {}", e);
                }

                log::debug!(
                    "异步生成预览完成: {} ({}x{})",
                    item_id,
                    preview_width,
                    preview_height
                );
            }
        });

        std::thread::spawn(move || {
            while let Ok(task) = persist_rx.recv() {
                if let Err(e) = image_store::save_async_preview(
                    &task.item_id,
                    task.preview_width,
                    task.preview_height,
                    &task.preview_base64,
                ) {
                    log::error!("保存异步预览到数据库失败: {}", e);
                }
            }
        });

        Self {
            task_tx,
            _persist_tx: persist_tx,
            preview_cache,
        }
    }

    fn submit_task(&self, task: PreviewGenerationTask) {
        if let Err(e) = self.task_tx.try_send(task) {
            log::warn!("提交预览生成任务失败: {}", e);
        }
    }

    fn peek_cache(&self, item_id: &str) -> Option<(u32, u32, String)> {
        self.preview_cache
            .lock()
            .unwrap_or_else(|never| match never {})
            .get(item_id)
            .cloned()
    }

    fn put_cache(&self, item_id: String, preview: (u32, u32, String)) {
        self.preview_cache
            .lock()
            .unwrap_or_else(|never| match never {})
            .put(item_id, preview);
    }
}

fn build_preview_from_rgba(rgba: &[u8], width: u32, height: u32) -> (u32, u32, String) {
    if width == 0 || height == 0 {
        return (0, 0, String::new());
    }
    let Some(image) = RgbaImage::from_raw(width, height, rgba.to_vec()) else {
        return (0, 0, String::new());
    };
    let mut dynamic = DynamicImage::ImageRgba8(image);
    if width > IMAGE_PREVIEW_MAX_EDGE || height > IMAGE_PREVIEW_MAX_EDGE {
        dynamic = dynamic.resize(
            IMAGE_PREVIEW_MAX_EDGE,
            IMAGE_PREVIEW_MAX_EDGE,
            FilterType::Triangle,
        );
    }
    let preview = dynamic.to_rgba8();
    let preview_width = preview.width();
    let preview_height = preview.height();
    if preview_width == 0 || preview_height == 0 {
        return (0, 0, String::new());
    }

    let png_bytes =
        match rgba_to_png_bytes_for_storage(preview.as_raw(), preview_width, preview_height) {
            Ok(bytes) => bytes,
            Err(_) => return (0, 0, String::new()),
        };
    let payload = BASE64_STANDARD.encode(png_bytes);
    (preview_width, preview_height, payload)
}
