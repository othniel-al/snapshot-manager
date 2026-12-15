//! `snapshot-manager-helper` — CLI berhak root.
//!
//! Dipanggil oleh GUI lewat `pkexec` dan oleh hook apt. Semua input dari luar
//! (ID, nama) divalidasi karena proses ini berjalan sebagai root.

use anyhow::{bail, Result};
use clap::{Parser, Subcommand, ValueEnum};
use snapshot_manager::config::{self, Config};
use snapshot_manager::engine::Engine;
use snapshot_manager::model::Kind;
use snapshot_manager::paths::Paths;
use snapshot_manager::{apt, fmt, store};
use std::io::{IsTerminal, Read, Write};

#[derive(Parser)]
#[command(
    name = "snapshot-manager-helper",
    version,
    about = "Helper berhak root untuk Snapshot Manager"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum KindArg {
    Manual,
    Auto,
}

#[derive(Clone, Copy, ValueEnum)]
enum OnOff {
    On,
    Off,
}

#[derive(Subcommand)]
enum Cmd {
    /// Buat snapshot baru
    Create {
        #[arg(long)]
        name: String,
        #[arg(long, value_enum, default_value = "manual")]
        kind: KindArg,
        #[arg(long)]
        packages: Option<u32>,
    },
    /// Hapus snapshot
    Delete { id: String },
    /// Kembalikan sistem ke snapshot
    Rollback { id: String },
    /// Aktif/nonaktifkan snapshot otomatis sebelum apt upgrade
    SetAuto {
        #[arg(value_enum)]
        state: OnOff,
    },
    /// Dipanggil oleh apt (DPkg::Pre-Install-Pkgs); data paket dibaca dari stdin
    AptHook,
    /// Tampilkan daftar snapshot
    List {
        #[arg(long)]
        json: bool,
    },
}

fn require_root() -> Result<()> {
    // SAFETY: geteuid selalu aman dipanggil.
    if unsafe { libc::geteuid() } != 0 {
        bail!("Perintah ini harus dijalankan sebagai root (gunakan pkexec atau sudo).");
    }
    Ok(())
}

/// Protokol ke GUI: satu baris `STATUS <teks>` per tahap.
fn status(msg: &str) {
    println!("STATUS {msg}");
    let _ = std::io::stdout().flush();
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let paths = Paths::system();
    let cfg = Config::load(&paths.config);

    match cli.cmd {
        Cmd::Create { name, kind, packages } => {
            require_root()?;
            let kind = match kind {
                KindArg::Manual => Kind::Manual,
                KindArg::Auto => Kind::Auto,
            };
            let snap = Engine::new(paths, cfg).create(&name, kind, packages, &status)?;
            println!("OK {}", snap.id);
        }
        Cmd::Delete { id } => {
            require_root()?;
            Engine::new(paths, cfg).delete(&id, &status)?;
            println!("OK {id}");
        }
        Cmd::Rollback { id } => {
            require_root()?;
            Engine::new(paths, cfg).rollback(&id, &status)?;
            println!("OK {id}");
        }
        Cmd::SetAuto { state } => {
            require_root()?;
            status("Menyimpan pengaturan…");
            config::set_auto_snapshot(&paths.config, matches!(state, OnOff::On))?;
            println!("OK");
        }
        Cmd::AptHook => {
            // Hook TIDAK boleh menggagalkan apt: semua error hanya dicetak.
            if let Err(e) = apt_hook(paths, cfg) {
                eprintln!("[Snapshot Manager] Snapshot otomatis dilewati: {e:#}");
            }
        }
        Cmd::List { json } => {
            let snaps = store::list(&paths);
            if json {
                println!("{}", serde_json::to_string_pretty(&snaps)?);
            } else if snaps.is_empty() {
                println!("Belum ada snapshot.");
            } else {
                for s in &snaps {
                    println!(
                        "{:<18} {:<9} {:>9}  {}",
                        s.id,
                        s.kind.label(),
                        fmt::format_size(s.size_bytes),
                        s.name
                    );
                }
            }
        }
    }
    Ok(())
}

fn apt_hook(paths: Paths, cfg: Config) -> Result<()> {
    if !cfg.auto_snapshot {
        return Ok(());
    }
    require_root()?;

    let mut input = String::new();
    if !std::io::stdin().is_terminal() {
        std::io::stdin().read_to_string(&mut input).ok();
    }
    let sum = apt::parse_pre_install(&input);
    let wanted = sum.upgraded > 0 || (cfg.snapshot_on_install && sum.installed > 0);
    if !wanted {
        return Ok(());
    }

    // apt bisa memanggil dpkg beberapa kali dalam satu sesi → jangan duplikat.
    let now = chrono::Utc::now().timestamp();
    let recent = store::list(&paths)
        .iter()
        .any(|s| s.kind == Kind::Auto && now - s.created_at < cfg.min_interval_minutes * 60);
    if recent {
        return Ok(());
    }

    let name = if sum.upgraded > 0 {
        "Sebelum update sistem"
    } else {
        "Sebelum install paket"
    };
    eprintln!("[Snapshot Manager] Membuat snapshot otomatis (bisa memakan waktu beberapa menit)…");
    let snap = Engine::new(paths, cfg).create(name, Kind::Auto, Some(sum.upgraded), &|m| {
        eprintln!("[Snapshot Manager] {m}")
    })?;
    eprintln!("[Snapshot Manager] Snapshot {} selesai.", snap.id);
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}
