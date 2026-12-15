//! Konfigurasi di `/etc/snapshot-manager/config.toml`.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    /// Buat snapshot otomatis sebelum `apt upgrade`.
    pub auto_snapshot: bool,
    /// Jumlah maksimum snapshot otomatis yang disimpan (yang lama dihapus).
    pub max_auto_snapshots: usize,
    /// Jarak minimum (menit) antar snapshot otomatis.
    pub min_interval_minutes: i64,
    /// Sertakan /home dalam snapshot & rollback (default: tidak).
    pub include_home: bool,
    /// Buat snapshot juga saat hanya ada instalasi paket baru (tanpa upgrade).
    pub snapshot_on_install: bool,
    /// Ruang kosong minimum (GB) yang dibutuhkan untuk membuat snapshot.
    pub min_free_gb: u64,
    /// Pola exclude rsync tambahan, mis. "/var/lib/docker/*".
    pub extra_excludes: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            auto_snapshot: true,
            max_auto_snapshots: 10,
            min_interval_minutes: 10,
            include_home: false,
            snapshot_on_install: false,
            min_free_gb: 2,
            extra_excludes: Vec::new(),
        }
    }
}

impl Config {
    /// Baca konfigurasi; berkas hilang/rusak → nilai default.
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
                eprintln!("Peringatan: config tidak valid ({e}), memakai default");
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }
}

/// Ubah `auto_snapshot` di berkas config tanpa menghilangkan komentar.
pub fn set_auto_snapshot(path: &Path, enabled: bool) -> Result<()> {
    let new_line = format!("auto_snapshot = {enabled}");
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let mut found = false;
    let mut lines: Vec<String> = existing
        .lines()
        .map(|l| {
            let t = l.trim_start();
            if !found && t.starts_with("auto_snapshot") && t["auto_snapshot".len()..].trim_start().starts_with('=') {
                found = true;
                new_line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(new_line);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("membuat {}", dir.display()))?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, lines.join("\n") + "\n")?;
    std::fs::rename(&tmp, path).with_context(|| format!("menulis {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_missing() {
        let c = Config::load(Path::new("/nonexistent/x.toml"));
        assert!(c.auto_snapshot);
        assert_eq!(c.max_auto_snapshots, 10);
    }

    #[test]
    fn partial_file_uses_defaults() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("c.toml");
        std::fs::write(&p, "include_home = true\n").unwrap();
        let c = Config::load(&p);
        assert!(c.include_home);
        assert!(c.auto_snapshot);
    }

    #[test]
    fn toggle_preserves_comments() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("c.toml");
        std::fs::write(&p, "# komentar\nauto_snapshot = true\nmax_auto_snapshots = 5\n").unwrap();
        set_auto_snapshot(&p, false).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.contains("# komentar"));
        assert!(t.contains("auto_snapshot = false"));
        assert!(t.contains("max_auto_snapshots = 5"));
        assert!(!Config::load(&p).auto_snapshot);
    }

    #[test]
    fn toggle_creates_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sub/c.toml");
        set_auto_snapshot(&p, true).unwrap();
        assert!(Config::load(&p).auto_snapshot);
    }
}
