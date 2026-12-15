//! Preferensi tampilan per-pengguna (tema & keadaan menu samping).
//!
//! Disimpan di `$XDG_CONFIG_HOME/snapshot-manager/ui.json`
//! (atau `~/.config/snapshot-manager/ui.json`). Kegagalan baca/tulis tidak
//! pernah mengganggu aplikasi — nilai bawaan dipakai.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Prefs {
    /// `"light"` atau `"dark"`. `None` = ikuti tema sistem saat pertama kali.
    pub theme: Option<String>,
    /// `true` = menu samping menampilkan ikon + teks, `false` = ikon saja.
    pub sidebar_expanded: bool,
}

impl Prefs {
    pub fn dark(&self) -> Option<bool> {
        match self.theme.as_deref() {
            Some("dark") => Some(true),
            Some("light") => Some(false),
            _ => None,
        }
    }

    fn path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("snapshot-manager").join("ui.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        if let Some(dir) = path.parent() {
            if std::fs::create_dir_all(dir).is_err() {
                return;
            }
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}
