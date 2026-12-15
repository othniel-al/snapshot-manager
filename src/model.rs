use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Auto,
    Manual,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Auto => "Otomatis",
            Kind::Manual => "Manual",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// `YYYYMMDD-HHMMSS` (opsional akhiran `-N` bila bentrok).
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Unix timestamp (detik).
    pub created_at: i64,
    /// Ukuran data *baru* yang disalin saat snapshot dibuat (byte).
    /// Berkas yang tidak berubah di-hardlink dan tidak dihitung lagi.
    pub size_bytes: u64,
    /// Jumlah paket yang diperbarui (hanya untuk snapshot dari hook apt).
    #[serde(default)]
    pub packages_updated: Option<u32>,
}

/// Validasi ID snapshot. WAJIB dipanggil untuk setiap ID dari luar karena
/// helper berjalan sebagai root (mencegah path traversal).
pub fn is_valid_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    match parts.as_slice() {
        [d, t] => digits(d, 8) && digits(t, 6),
        [d, t, n] => {
            digits(d, 8) && digits(t, 6) && !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit())
        }
        _ => false,
    }
}

/// Bersihkan nama dari karakter kontrol dan batasi panjangnya.
pub fn sanitize_name(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    let cleaned: String = cleaned.trim().chars().take(80).collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_ids() {
        assert!(is_valid_id("20261214-084200"));
        assert!(is_valid_id("20261214-084200-2"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id("../etc"));
        assert!(!is_valid_id("20261214-084200/.."));
        assert!(!is_valid_id("20261214-08420"));
        assert!(!is_valid_id("20261214-084200-"));
        assert!(!is_valid_id("20261214-084200-1234"));
    }

    #[test]
    fn names() {
        assert_eq!(sanitize_name("  Install Docker \n", "x"), "Install Docker");
        assert_eq!(sanitize_name("   ", "Snapshot manual"), "Snapshot manual");
        assert_eq!(sanitize_name(&"a".repeat(200), "x").chars().count(), 80);
    }
}
