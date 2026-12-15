//! Lokasi berkas/direktori yang dipakai aplikasi.
//!
//! Layout penyimpanan:
//! ```text
//! /var/lib/snapshot-manager/        (0755)
//! ├── meta/<id>.json                (0644)  metadata, boleh dibaca GUI
//! ├── data/                         (0700)  hanya root
//! │   └── <id>/                     salinan sistem (rsync + hardlink)
//! └── lock                          kunci agar operasi tidak bentrok
//! ```

use std::path::{Path, PathBuf};

pub const DEFAULT_STORE: &str = "/var/lib/snapshot-manager";
pub const DEFAULT_CONFIG: &str = "/etc/snapshot-manager/config.toml";
/// Lokasi helper saat terpasang lewat paket .deb.
pub const HELPER_INSTALLED: &str = "/usr/libexec/snapshot-manager/snapshot-manager-helper";

#[derive(Clone, Debug)]
pub struct Paths {
    /// Direktori penyimpanan snapshot.
    pub store: PathBuf,
    /// Berkas konfigurasi.
    pub config: PathBuf,
    /// Root sistem yang di-snapshot (selalu `/` pada produksi).
    pub root: PathBuf,
}

impl Paths {
    pub fn new(store: impl Into<PathBuf>, config: impl Into<PathBuf>, root: impl Into<PathBuf>) -> Self {
        Self {
            store: store.into(),
            config: config.into(),
            root: root.into(),
        }
    }

    /// Path produksi. Pada build *debug* dapat di-override lewat variabel
    /// lingkungan (`SNAPSHOT_MANAGER_STORE`, `_CONFIG`, `_ROOT`) untuk pengujian
    /// aman tanpa menyentuh sistem sungguhan. Build *release* mengabaikannya.
    pub fn system() -> Self {
        #[allow(unused_mut)]
        let mut p = Self::new(DEFAULT_STORE, DEFAULT_CONFIG, "/");
        #[cfg(debug_assertions)]
        {
            if let Some(v) = std::env::var_os("SNAPSHOT_MANAGER_STORE") {
                p.store = v.into();
            }
            if let Some(v) = std::env::var_os("SNAPSHOT_MANAGER_CONFIG") {
                p.config = v.into();
            }
            if let Some(v) = std::env::var_os("SNAPSHOT_MANAGER_ROOT") {
                p.root = v.into();
            }
        }
        p
    }

    pub fn meta_dir(&self) -> PathBuf {
        self.store.join("meta")
    }
    pub fn data_dir(&self) -> PathBuf {
        self.store.join("data")
    }
    pub fn lock_file(&self) -> PathBuf {
        self.store.join("lock")
    }
    pub fn snapshot_data(&self, id: &str) -> PathBuf {
        self.data_dir().join(id)
    }
    pub fn meta_file(&self, id: &str) -> PathBuf {
        self.meta_dir().join(format!("{id}.json"))
    }
}

/// Lokasi helper untuk dipanggil GUI: versi terpasang jika ada, jika tidak
/// helper di samping executable (berguna saat `cargo run`).
pub fn helper_path() -> PathBuf {
    let installed = Path::new(HELPER_INSTALLED);
    if installed.exists() {
        return installed.to_path_buf();
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("snapshot-manager-helper");
            if sibling.exists() {
                return sibling;
            }
        }
    }
    installed.to_path_buf()
}
