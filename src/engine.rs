//! Mesin snapshot (butuh root pada penggunaan sungguhan).
//!
//! Snapshot = salinan rsync dari `/` ke `data/<id>/`, memakai `--link-dest`
//! ke snapshot sebelumnya sehingga berkas yang tidak berubah hanya di-hardlink.

use crate::config::Config;
use crate::model::{is_valid_id, sanitize_name, Kind, Snapshot};
use crate::paths::Paths;
use crate::store;
use anyhow::{bail, Context, Result};
use std::ffi::{CString, OsString};
use std::fs::{File, OpenOptions};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::process::Command;

pub type Progress<'a> = &'a dyn Fn(&str);

pub struct Engine {
    pub paths: Paths,
    pub cfg: Config,
}

#[allow(dead_code)] // field dipegang agar flock tetap aktif sampai drop
struct LockGuard(File);

fn acquire_lock(path: &Path) -> Result<LockGuard> {
    let f = OpenOptions::new().create(true).truncate(false).write(true).open(path)?;
    // SAFETY: fd valid selama `f` hidup.
    let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        bail!("Operasi snapshot lain sedang berjalan. Coba lagi nanti.");
    }
    Ok(LockGuard(f))
}

fn available_bytes(path: &Path) -> Result<u64> {
    let c = CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: struct di-zero, pointer valid.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut s) };
    if rc != 0 {
        bail!("Tidak dapat membaca ruang disk: {}", std::io::Error::last_os_error());
    }
    #[allow(clippy::unnecessary_cast)]
    Ok((s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

/// Ambil "Total transferred file size" dari keluaran `rsync --stats`.
pub fn parse_transferred_size(stats: &str) -> Option<u64> {
    for line in stats.lines() {
        if let Some(rest) = line.trim().strip_prefix("Total transferred file size:") {
            let digits: String = rest
                .chars()
                .take_while(|c| *c != 'b')
                .filter(|c| c.is_ascii_digit())
                .collect();
            return digits.parse().ok();
        }
    }
    None
}

fn with_trailing_slash(p: &Path) -> OsString {
    let mut s = p.as_os_str().to_os_string();
    if !s.as_bytes().ends_with(b"/") {
        s.push("/");
    }
    s
}

fn tail(s: &str, n: usize) -> String {
    let t = s.trim();
    let count = t.chars().count();
    if count <= n {
        t.to_string()
    } else {
        t.chars().skip(count - n).collect()
    }
}

impl Engine {
    pub fn new(paths: Paths, cfg: Config) -> Self {
        Self { paths, cfg }
    }

    /// Pola exclude rsync (anchored terhadap root transfer).
    pub fn excludes(&self) -> Vec<String> {
        let mut ex: Vec<String> = [
            "/dev/*",
            "/proc/*",
            "/sys/*",
            "/run/*",
            "/tmp/*",
            "/var/tmp/*",
            "/mnt/*",
            "/media/*",
            "/lost+found",
            "/swapfile",
            "/swap.img",
            "/etc/snapshot-manager/*",
            "/var/cache/apt/archives/*.deb",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        if let Ok(rel) = self.paths.store.strip_prefix(&self.paths.root) {
            let rel = rel.to_string_lossy();
            if !rel.is_empty() {
                ex.push(format!("/{rel}/*"));
            }
        }
        if !self.cfg.include_home {
            ex.push("/home/*".into());
        }
        ex.extend(self.cfg.extra_excludes.iter().cloned());
        ex
    }

    fn ensure_dirs(&self) -> Result<()> {
        let set = |p: &Path, mode: u32| -> Result<()> {
            std::fs::create_dir_all(p).with_context(|| format!("membuat {}", p.display()))?;
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode))?;
            Ok(())
        };
        set(&self.paths.store, 0o755)?;
        set(&self.paths.meta_dir(), 0o755)?;
        set(&self.paths.data_dir(), 0o700)?;
        Ok(())
    }

    fn run_rsync(&self, args: Vec<OsString>) -> Result<String> {
        let out = Command::new("rsync")
            .env("LC_ALL", "C")
            .args(&args)
            .output()
            .context("Gagal menjalankan rsync. Apakah paket 'rsync' sudah terpasang?")?;
        let code = out.status.code().unwrap_or(-1);
        // 24 = berkas hilang saat disalin (wajar pada sistem yang berjalan)
        if code != 0 && code != 24 {
            let err = String::from_utf8_lossy(&out.stderr);
            bail!("rsync gagal (kode {code}): {}", tail(&err, 600));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn new_id(&self) -> String {
        let base = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let mut id = base.clone();
        let mut n = 2;
        while self.paths.meta_file(&id).exists() || self.paths.snapshot_data(&id).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    /// Buat snapshot baru.
    pub fn create(&self, name: &str, kind: Kind, packages: Option<u32>, progress: Progress) -> Result<Snapshot> {
        self.ensure_dirs()?;
        let _lock = acquire_lock(&self.paths.lock_file())?;
        let snap = self.create_locked(name, kind, packages, progress)?;
        if kind == Kind::Auto {
            self.prune_locked(progress);
        }
        Ok(snap)
    }

    fn create_locked(&self, name: &str, kind: Kind, packages: Option<u32>, progress: Progress) -> Result<Snapshot> {
        let free = available_bytes(&self.paths.data_dir())?;
        let need = self.cfg.min_free_gb.saturating_mul(1_000_000_000);
        if free < need {
            bail!(
                "Ruang disk kurang: tersisa {}, dibutuhkan minimal {}.",
                crate::fmt::format_size(free),
                crate::fmt::format_size(need)
            );
        }

        let fallback = if kind == Kind::Auto {
            "Snapshot otomatis"
        } else {
            "Snapshot manual"
        };
        let name = sanitize_name(name, fallback);
        let id = self.new_id();
        let dest = self.paths.snapshot_data(&id);

        // Snapshot terbaru yang datanya masih ada → basis hardlink.
        let prev = store::list(&self.paths)
            .into_iter()
            .find(|s| self.paths.snapshot_data(&s.id).is_dir());

        progress("Menyalin berkas sistem…");
        let mut args: Vec<OsString> = vec![
            "-aAXH".into(),
            "--one-file-system".into(),
            "--numeric-ids".into(),
            "--no-human-readable".into(),
            "--stats".into(),
        ];
        if let Some(p) = &prev {
            let mut l = OsString::from("--link-dest=");
            l.push(self.paths.snapshot_data(&p.id));
            args.push(l);
        }
        for e in self.excludes() {
            args.push(format!("--exclude={e}").into());
        }
        args.push(with_trailing_slash(&self.paths.root));
        args.push(with_trailing_slash(&dest));

        let stats = match self.run_rsync(args) {
            Ok(s) => s,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dest);
                return Err(e);
            }
        };

        progress("Menyimpan metadata…");
        let snap = Snapshot {
            id: id.clone(),
            name,
            kind,
            created_at: chrono::Utc::now().timestamp(),
            size_bytes: parse_transferred_size(&stats).unwrap_or(0),
            packages_updated: packages,
        };
        self.write_meta(&snap).inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&dest);
        })?;
        Ok(snap)
    }

    fn write_meta(&self, snap: &Snapshot) -> Result<()> {
        let path = self.paths.meta_file(&snap.id);
        let tmp = self.paths.meta_dir().join(format!(".{}.tmp", snap.id));
        std::fs::write(&tmp, serde_json::to_vec_pretty(snap)?)?;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644))?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// Hapus snapshot.
    pub fn delete(&self, id: &str, progress: Progress) -> Result<()> {
        if !is_valid_id(id) {
            bail!("ID snapshot tidak valid");
        }
        self.ensure_dirs()?;
        let _lock = acquire_lock(&self.paths.lock_file())?;
        self.delete_locked(id, progress)
    }

    fn delete_locked(&self, id: &str, progress: Progress) -> Result<()> {
        if !self.paths.meta_file(id).exists() && !self.paths.snapshot_data(id).exists() {
            bail!("Snapshot {id} tidak ditemukan");
        }
        progress("Menghapus snapshot…");
        // Metadata dulu agar langsung hilang dari daftar GUI.
        match std::fs::remove_file(self.paths.meta_file(id)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        match std::fs::remove_dir_all(self.paths.snapshot_data(id)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e).context("menghapus data snapshot"),
        }
    }

    /// Hapus snapshot otomatis tertua di atas batas `max_auto_snapshots`.
    fn prune_locked(&self, progress: Progress) {
        let autos: Vec<Snapshot> = store::list(&self.paths)
            .into_iter()
            .filter(|s| s.kind == Kind::Auto)
            .collect();
        for old in autos.into_iter().skip(self.cfg.max_auto_snapshots.max(1)) {
            progress("Merapikan snapshot otomatis lama…");
            if let Err(e) = self.delete_locked(&old.id, progress) {
                eprintln!("Gagal menghapus snapshot lama {}: {e:#}", old.id);
            }
        }
    }

    /// Kembalikan sistem ke kondisi snapshot. Sebelumnya dibuat snapshot
    /// pengaman "Sebelum rollback" agar langkah ini bisa dibatalkan.
    pub fn rollback(&self, id: &str, progress: Progress) -> Result<()> {
        if !is_valid_id(id) {
            bail!("ID snapshot tidak valid");
        }
        self.ensure_dirs()?;
        let _lock = acquire_lock(&self.paths.lock_file())?;
        let snap = store::get(&self.paths, id).with_context(|| format!("Snapshot {id} tidak ditemukan"))?;
        let src = self.paths.snapshot_data(id);
        if !src.is_dir() {
            bail!("Data snapshot hilang: {}", src.display());
        }

        progress("Membuat snapshot pengaman…");
        let safety = format!("Sebelum rollback ke “{}”", snap.name);
        self.create_locked(&safety, Kind::Auto, None, progress)
            .context("Gagal membuat snapshot pengaman; rollback dibatalkan")?;

        progress("Mengembalikan berkas sistem…");
        let mut args: Vec<OsString> = vec![
            "-aAXH".into(),
            "--one-file-system".into(),
            "--numeric-ids".into(),
            "--delete".into(),
            "--no-human-readable".into(),
        ];
        for e in self.excludes() {
            args.push(format!("--exclude={e}").into());
        }
        args.push(with_trailing_slash(&src));
        args.push(with_trailing_slash(&self.paths.root));
        self.run_rsync(args)?;

        progress("Menyinkronkan disk…");
        // SAFETY: sync() tidak punya argumen.
        unsafe { libc::sync() };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_stats() {
        let s = "Number of files: 3\nTotal file size: 99 bytes\nTotal transferred file size: 1,234,567 bytes\n";
        assert_eq!(parse_transferred_size(s), Some(1_234_567));
        assert_eq!(parse_transferred_size("nothing"), None);
    }

    #[test]
    fn tail_works() {
        assert_eq!(tail("  abc  ", 10), "abc");
        assert_eq!(tail("abcdef", 3), "def");
    }
}
