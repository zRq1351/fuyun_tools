//! 图片历史裁剪：按条数裁剪（可保护已分组项）与按磁盘上限裁剪两种策略。
//!
//! 从 `utils/image_clipboard.rs` 拆出，逻辑未改动。

use std::collections::{HashMap, HashSet};

use super::image_clipboard::ImageHistoryItem;

pub(crate) fn compact_item_for_persist(item: &ImageHistoryItem) -> ImageHistoryItem {
    ImageHistoryItem {
        id: item.id.clone(),
        width: item.width,
        height: item.height,
        image_path: item.image_path.clone(),
        rgba_bytes: Vec::new(),
        signature: item.signature.clone(),
        lazy_load: true,
        cached_signature: None,
    }
}

pub(crate) fn build_signature_index(history: &[ImageHistoryItem]) -> HashMap<String, usize> {
    history
        .iter()
        .enumerate()
        .map(|(idx, item)| (item.signature.clone(), idx))
        .collect()
}

pub(crate) fn shrink_image_history_with_group_protection(
    history: &mut Vec<ImageHistoryItem>,
    max_items: usize,
    categories: &mut HashMap<String, String>,
    pinned_items: &[String],
    grouped_items_protected_from_limit: bool,
) -> Vec<String> {
    if !grouped_items_protected_from_limit {
        if history.len() > max_items {
            let removed = history.split_off(max_items);
            return removed
                .into_iter()
                .map(|entry| {
                    categories.remove(&entry.id);
                    entry.image_path
                })
                .collect::<Vec<_>>();
        }
        return Vec::new();
    }
    let excess = history.len().saturating_sub(max_items);
    if excess == 0 {
        return Vec::new();
    }

    let mut removed_count = 0;
    let mut to_remove = HashSet::new();
    let pinned_set: HashSet<&String> = pinned_items.iter().collect();

    for (i, item) in history.iter().enumerate().rev() {
        if !categories.contains_key(&item.id) && !pinned_set.contains(&item.id) {
            to_remove.insert(i);
            removed_count += 1;
            if removed_count == excess {
                break;
            }
        }
    }

    let mut removed_paths = Vec::new();
    if removed_count > 0 {
        let mut idx = 0;
        history.retain(|entry| {
            let keep = !to_remove.contains(&idx);
            if !keep {
                categories.remove(&entry.id);
                removed_paths.push(entry.image_path.clone());
            }
            idx += 1;
            keep
        });
    }
    removed_paths
}

pub(crate) fn shrink_image_history_by_disk_limit(
    history: &mut Vec<ImageHistoryItem>,
    categories: &mut HashMap<String, String>,
    pinned_items: &mut Vec<String>,
    disk_limit_bytes: u64,
) -> Vec<String> {
    if disk_limit_bytes == 0 {
        return Vec::new();
    }
    let mut total = history.iter().fold(0u64, |acc, item| {
        acc.saturating_add(file_size_bytes(&item.image_path))
    });
    if total <= disk_limit_bytes {
        return Vec::new();
    }

    let mut to_remove = HashSet::new();
    let pinned_set: HashSet<&String> = pinned_items.iter().collect();

    for (i, item) in history.iter().enumerate().rev() {
        if !pinned_set.contains(&item.id) {
            to_remove.insert(i);
            total = total.saturating_sub(file_size_bytes(&item.image_path));
            if total <= disk_limit_bytes {
                break;
            }
        }
    }

    let mut removed_paths = Vec::new();
    if !to_remove.is_empty() {
        let mut idx = 0;
        history.retain(|item| {
            let keep = !to_remove.contains(&idx);
            if !keep {
                categories.remove(&item.id);
                pinned_items.retain(|id| id != &item.id);
                removed_paths.push(item.image_path.clone());
            }
            idx += 1;
            keep
        });
    }
    removed_paths
}

pub(crate) fn file_size_bytes(path: &str) -> u64 {
    std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}
