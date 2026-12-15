//! Tes integrasi memakai rsync sungguhan pada direktori sementara
//! (tidak menyentuh sistem asli).

use snapshot_manager::config::Config;
use snapshot_manager::engine::Engine;
use snapshot_manager::model::Kind;
use snapshot_manager::paths::Paths;
use snapshot_manager::store;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

fn rsync_available() -> bool {
    std::process::Command::new("rsync")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn setup() -> (tempfile::TempDir, Engine) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let store = tmp.path().join("store");
    fs::create_dir_all(root.join("etc")).unwrap();
    fs::create_dir_all(root.join("home/user")).unwrap();
    fs::create_dir_all(root.join("tmp")).unwrap();
    fs::write(root.join("etc/hosts"), "127.0.0.1 localhost\n").unwrap();
    fs::write(root.join("etc/big.bin"), vec![7u8; 200_000]).unwrap();
    fs::write(root.join("home/user/doc.txt"), "dokumen pribadi").unwrap();
    fs::write(root.join("tmp/junk"), "x").unwrap();
    let cfg = Config {
        min_free_gb: 0,
        ..Config::default()
    };
    let paths = Paths::new(&store, tmp.path().join("config.toml"), &root);
    (tmp, Engine::new(paths, cfg))
}

fn root_of(e: &Engine) -> &Path {
    &e.paths.root
}

#[test]
fn create_hardlink_delete_rollback() {
    if !rsync_available() {
        eprintln!("rsync tidak ada, tes dilewati");
        return;
    }
    let (_tmp, e) = setup();
    let noop = |_: &str| {};

    // Snapshot pertama
    let s1 = e.create("  Awal ", Kind::Manual, None, &noop).unwrap();
    assert_eq!(s1.name, "Awal");
    assert!(s1.size_bytes >= 200_000, "size={}", s1.size_bytes);
    let d1 = e.paths.snapshot_data(&s1.id);
    assert!(d1.join("etc/hosts").exists());
    assert!(!d1.join("tmp/junk").exists(), "/tmp harus di-exclude");
    assert!(!d1.join("home/user/doc.txt").exists(), "/home harus di-exclude");

    // Ubah satu berkas kecil, snapshot kedua harus hardlink berkas besar
    std::thread::sleep(std::time::Duration::from_millis(1100));
    fs::write(root_of(&e).join("etc/hosts"), "BERUBAH\n").unwrap();
    let s2 = e.create("Kedua", Kind::Auto, Some(3), &noop).unwrap();
    assert_ne!(s1.id, s2.id);
    assert_eq!(s2.packages_updated, Some(3));
    assert!(
        s2.size_bytes < 10_000,
        "hanya berkas berubah yang dihitung, size={}",
        s2.size_bytes
    );
    let d2 = e.paths.snapshot_data(&s2.id);
    let m1 = fs::metadata(d1.join("etc/big.bin")).unwrap();
    let m2 = fs::metadata(d2.join("etc/big.bin")).unwrap();
    assert_eq!(m1.ino(), m2.ino(), "berkas tak berubah harus hardlink");

    // Daftar: terbaru dulu
    let list = store::list(&e.paths);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, s2.id);

    // Rollback ke s1: isi hosts kembali, berkas baru terhapus, /home aman
    fs::write(root_of(&e).join("etc/baru.conf"), "baru").unwrap();
    e.rollback(&s1.id, &noop).unwrap();
    assert_eq!(
        fs::read_to_string(root_of(&e).join("etc/hosts")).unwrap(),
        "127.0.0.1 localhost\n"
    );
    assert!(!root_of(&e).join("etc/baru.conf").exists());
    assert!(
        root_of(&e).join("home/user/doc.txt").exists(),
        "/home tidak boleh tersentuh"
    );
    // Snapshot pengaman dibuat
    let after = store::list(&e.paths);
    assert_eq!(after.len(), 3);
    assert!(after.iter().any(|s| s.name.starts_with("Sebelum rollback")));

    // Hapus s1: s2 tetap utuh (hardlink)
    e.delete(&s1.id, &noop).unwrap();
    assert!(!d1.exists());
    assert!(store::get(&e.paths, &s1.id).is_none());
    assert_eq!(fs::read(d2.join("etc/big.bin")).unwrap().len(), 200_000);
}

#[test]
fn prune_old_auto_snapshots() {
    if !rsync_available() {
        return;
    }
    let (_tmp, mut e) = setup();
    e.cfg.max_auto_snapshots = 2;
    let noop = |_: &str| {};
    let manual = e.create("Manual", Kind::Manual, None, &noop).unwrap();
    for i in 0..4 {
        std::thread::sleep(std::time::Duration::from_millis(1100));
        e.create(&format!("Auto {i}"), Kind::Auto, None, &noop).unwrap();
    }
    let list = store::list(&e.paths);
    let autos: Vec<_> = list.iter().filter(|s| s.kind == Kind::Auto).collect();
    assert_eq!(autos.len(), 2);
    assert!(
        list.iter().any(|s| s.id == manual.id),
        "snapshot manual tidak boleh dipangkas"
    );
}

#[test]
fn rejects_bad_ids() {
    let (_tmp, e) = setup();
    let noop = |_: &str| {};
    assert!(e.delete("../../etc", &noop).is_err());
    assert!(e.rollback("../x", &noop).is_err());
}
