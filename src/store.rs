//! Membaca metadata snapshot (aman dipanggil dari GUI tanpa root).

use crate::model::{is_valid_id, Snapshot};
use crate::paths::Paths;
use anyhow::{Context, Result};
use std::path::Path;

/// Daftar snapshot, terbaru lebih dulu.
pub fn list(paths: &Paths) -> Vec<Snapshot> {
    let mut out: Vec<Snapshot> = Vec::new();
    let Ok(rd) = std::fs::read_dir(paths.meta_dir()) else {
        return out;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(s) = read_meta(&path) {
            if is_valid_id(&s.id) {
                out.push(s);
            }
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));
    out
}

pub fn get(paths: &Paths, id: &str) -> Option<Snapshot> {
    if !is_valid_id(id) {
        return None;
    }
    read_meta(&paths.meta_file(id)).ok()
}

pub fn read_meta(path: &Path) -> Result<Snapshot> {
    let text = std::fs::read_to_string(path).with_context(|| format!("membaca {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

pub fn total_size(snaps: &[Snapshot]) -> u64 {
    snaps.iter().map(|s| s.size_bytes).sum()
}
