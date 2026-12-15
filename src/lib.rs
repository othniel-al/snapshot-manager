//! Inti logika Snapshot Manager.
//!
//! Library ini dipakai bersama oleh:
//! * `snapshot-manager`         – aplikasi GUI GTK3 (user biasa)
//! * `snapshot-manager-helper`  – CLI berhak root (dipanggil pkexec & hook apt)

pub mod apt;
pub mod config;
pub mod engine;
pub mod fmt;
pub mod model;
pub mod paths;
pub mod store;

/// Nama aplikasi yang ditampilkan ke pengguna.
pub const APP_NAME: &str = "Snapshot Manager";
