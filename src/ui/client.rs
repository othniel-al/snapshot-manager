//! Menjalankan helper berhak root lewat `pkexec` di thread terpisah.

use async_channel::Sender;
use snapshot_manager::paths::helper_path;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};

pub enum Event {
    /// Teks tahap yang sedang berjalan.
    Status(String),
    /// Selesai: Ok atau pesan error siap tampil.
    Done(Result<(), String>),
}

pub fn spawn(args: Vec<String>, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let result = run(&args, &tx);
        let _ = tx.send_blocking(Event::Done(result));
    });
}

fn run(args: &[String], tx: &Sender<Event>) -> Result<(), String> {
    let mut child = Command::new("pkexec")
        .arg(helper_path())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Tidak dapat menjalankan pkexec: {e}. Pastikan paket 'pkexec' terpasang."))?;

    let stderr = child.stderr.take().expect("stderr piped");
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut s);
        s
    });

    let stdout = child.stdout.take().expect("stdout piped");
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if let Some(msg) = line.strip_prefix("STATUS ") {
            let _ = tx.send_blocking(Event::Status(msg.to_string()));
        }
    }

    let status = child.wait().map_err(|e| e.to_string())?;
    let err = err_reader.join().unwrap_or_default();
    match status.code() {
        Some(0) => Ok(()),
        // pkexec: 126 = dialog autentikasi ditutup / tidak berwenang
        Some(126) => Err("Autentikasi dibatalkan atau tidak diizinkan.".into()),
        _ => {
            let msg = err
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("Terjadi kesalahan yang tidak diketahui.")
                .trim()
                .trim_start_matches("Error: ")
                .to_string();
            Err(msg)
        }
    }
}
