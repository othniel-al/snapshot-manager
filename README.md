# Snapshot Manager

Manajer snapshot sistem yang ringan untuk **Ubuntu XFCE**, ditulis dengan Rust dan GTK3.
Buat snapshot, lihat riwayatnya, dan kembalikan (rollback) sistem bila update merusak sesuatu —
termasuk snapshot otomatis **sebelum `apt upgrade`**.

| Terang | Gelap |
|:---:|:---:|
| ![Tema terang](docs/screenshot-light.png) | ![Tema gelap](docs/screenshot-dark.png) |

## Fitur

- Riwayat snapshot (otomatis & manual) lengkap dengan tanggal, tipe, dan ukuran
- Snapshot otomatis sebelum `apt upgrade` (bisa dimatikan dengan satu saklar)
- Rollback ke snapshot mana pun, dengan snapshot pengaman lebih dulu
- Hemat ruang: `rsync --link-dest` (berkas yang tidak berubah di-hardlink)
- Tema **terang** dan **gelap**, menu samping yang bisa dibuka/ditutup, tampilan responsif
- Aman: GUI berjalan sebagai user biasa, hanya helper kecil yang berjalan sebagai root (polkit/pkexec)

## Instalasi

Unduh file `.deb` dari halaman [Releases](https://github.com/othniel-al/snapshot-manager/releases), lalu:

```bash
sudo apt install ./snapshot-manager_0.2.0-1_amd64.deb
```

Buka dari menu aplikasi atau jalankan `snapshot-manager`.

## Penggunaan

- **Menu samping** — klik ☰ untuk beralih antara ikon + teks dan ikon saja.
- **Tema** — klik ikon matahari/bulan di bawah menu, atau pilih di **Pengaturan**.
- **Jendela kecil** — daftar dan detail tampil bergantian; klik snapshot untuk melihat detailnya.

Lewat terminal:

```bash
sudo /usr/libexec/snapshot-manager/snapshot-manager-helper list
sudo /usr/libexec/snapshot-manager/snapshot-manager-helper create --name "Sebelum eksperimen"
sudo /usr/libexec/snapshot-manager/snapshot-manager-helper rollback 20261214-084200
```

## Konfigurasi

`/etc/snapshot-manager/config.toml` (semua opsional):

```toml
auto_snapshot        = true   # snapshot otomatis sebelum apt upgrade
max_auto_snapshots   = 10     # batas snapshot otomatis yang disimpan
min_interval_minutes = 10     # hindari snapshot ganda dalam satu sesi apt
include_home         = false  # sertakan /home (tidak disarankan)
snapshot_on_install  = false  # snapshot juga untuk instalasi paket baru
min_free_gb          = 2      # ruang kosong minimum
extra_excludes       = ["/var/lib/docker/*"]
```

## Build dari sumber

```bash
git clone https://github.com/othniel-al/snapshot-manager.git
cd snapshot-manager
sudo apt install -y build-essential pkg-config libgtk-3-dev rsync curl
make deb        # hasil: target/debian/snapshot-manager_<versi>_<arch>.deb
```

Perintah lain: `make build`, `make run`, `make test`, `make lint`, `make fmt`.

## Perlu diketahui

- Snapshot disimpan di disk yang sama dengan sistem. Ini melindungi dari update yang rusak,
  **bukan** dari kerusakan disk — tetap lakukan backup eksternal.
- `/home` tidak ikut snapshot dan rollback. Setelah rollback, **restart** komputer.
- Snapshot pertama menyalin seluruh sistem (bisa puluhan GB); berikutnya jauh lebih kecil.
- Hanya mendukung rsync (bukan Btrfs/LVM/ZFS).
- Menghapus paket ini tidak menghapus data snapshot: `sudo rm -rf /var/lib/snapshot-manager`.

## Rilis

Push tag versi untuk membuat rilis GitHub beserta `.deb` secara otomatis:

```bash
git tag v0.2.0 && git push origin v0.2.0
```

## Lisensi

[MIT](LICENSE)
