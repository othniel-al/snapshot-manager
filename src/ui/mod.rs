//! Jendela utama GTK3: menu samping (bisa dibuka/tutup), halaman, tema terang/gelap,
//! dan tata letak responsif.

mod client;
mod icons;
mod prefs;

use client::Event;
use gtk::glib;
use gtk::prelude::*;
use icons::{icon, Icon};
use prefs::Prefs;
use snapshot_manager::config::Config;
use snapshot_manager::fmt::{format_size, format_timestamp};
use snapshot_manager::model::{Kind, Snapshot};
use snapshot_manager::paths::Paths;
use snapshot_manager::store;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const CSS_BASE: &str = include_str!("style.css");
const CSS_LIGHT: &str = include_str!("theme-light.css");
const CSS_DARK: &str = include_str!("theme-dark.css");

const REPO_URL: &str = "https://github.com/othniel-al/snapshot-manager";

/// Lebar area konten (px) di bawah ini → mode sempit: daftar & detail bergantian.
const NARROW_BELOW: i32 = 780;
/// Lebar area konten (px) di bawah ini → jarak & huruf dikecilkan.
const COMPACT_BELOW: i32 = 560;
/// Lebar jendela (px) di bawah ini → menu samping otomatis menjadi ikon saja.
const AUTO_COLLAPSE_BELOW: i32 = 720;
/// Lebar tetap panel detail (px) pada mode lebar.
const DETAIL_WIDTH: i32 = 340;
/// Lebar daftar (px) di bawah ini → lencana & ukuran pada baris bertumpuk.
const STACK_ROWS_BELOW: i32 = 600;

struct App {
    win: gtk::ApplicationWindow,
    paths: Paths,
    provider: gtk::CssProvider,
    prefs: RefCell<Prefs>,
    snapshots: RefCell<Vec<Snapshot>>,
    busy: Cell<bool>,
    updating_switch: Cell<bool>,

    // keadaan tata letak
    dark: Cell<bool>,
    expanded: Cell<bool>,
    narrow: Cell<bool>,
    compact: Cell<bool>,
    stacked: Cell<bool>,
    small_window: Cell<bool>,
    detail_open: Cell<bool>,
    layout_pending: Cell<bool>,
    laid_out: Cell<bool>,

    // menu samping
    stack: gtk::Stack,
    nav: Vec<(&'static str, gtk::Button)>,
    labels: Vec<gtk::Revealer>,
    toggle_btn: gtk::Button,
    theme_btn: gtk::Button,
    theme_icons: gtk::Stack,
    theme_label: gtk::Label,
    seg_light: gtk::Button,
    seg_dark: gtk::Button,

    // halaman Snapshot
    snap_page: gtk::Box,
    left: gtk::Box,
    right: gtk::Box,
    head: gtk::Box,
    back_btn: gtk::Button,
    subtitle: gtk::Label,
    auto_switch: gtk::Switch,
    auto_state: gtk::Label,
    list: gtk::ListBox,
    btn_create: gtk::Button,

    detail_content: gtk::Box,
    detail_empty: gtk::Label,
    d_name: gtk::Label,
    d_created: gtk::Label,
    d_type: gtk::Label,
    d_size: gtk::Label,
    d_pkgs: gtk::Label,
    btn_rollback: gtk::Button,
    btn_delete: gtk::Button,

    // halaman Pengaturan
    info: Vec<gtk::Label>,
}

/// Tutup & hancurkan dialog. Pada GtkDialog, `close()` hanya memancarkan sinyal
/// `response` dan tidak menghancurkan jendela, jadi harus `destroy()`.
fn dismiss(dialog: &impl IsA<gtk::Widget>) {
    // SAFETY: dialog tidak dipakai lagi setelah ini.
    unsafe { dialog.destroy() };
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    for c in classes {
        l.style_context().add_class(c);
    }
    l
}

/// Label yang boleh turun baris agar tidak memaksa jendela melebar.
fn wrapped(text: &str, classes: &[&str]) -> gtk::Label {
    let l = label(text, classes);
    l.set_line_wrap(true);
    l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
    l.set_max_width_chars(1);
    l.set_width_chars(1);
    l
}

fn button(text: &str, class: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.style_context().add_class(class);
    b.set_can_focus(true);
    b
}

fn message(win: &gtk::ApplicationWindow, kind: gtk::MessageType, title: &str, text: &str) {
    let d = gtk::MessageDialog::new(Some(win), gtk::DialogFlags::MODAL, kind, gtk::ButtonsType::Close, title);
    d.style_context().add_class("sm-dialog");
    d.set_secondary_text(Some(text));
    d.connect_response(|d, _| dismiss(d));
    d.show();
}

/// Tombol menu samping: ikon + teks (teks muncul/hilang dengan animasi).
fn nav_item(kind: Icon, text: &str) -> (gtk::Button, gtk::Revealer) {
    let b = gtk::Button::new();
    b.style_context().add_class("nav");
    b.set_tooltip_text(Some(text));
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    row.pack_start(&icon(kind, 22), false, false, 0);
    let rev = gtk::Revealer::new();
    rev.set_transition_type(gtk::RevealerTransitionType::SlideRight);
    rev.set_transition_duration(180);
    let l = label(text, &[]);
    l.set_margin_start(12);
    l.set_margin_end(4);
    rev.add(&l);
    row.pack_start(&rev, true, true, 0);
    b.add(&row);
    (b, rev)
}

fn card_box() -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 10);
    b.style_context().add_class("card");
    b.set_border_width(0);
    b
}

fn build_row(s: &Snapshot, stacked: bool) -> gtk::ListBoxRow {
    let card = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    card.style_context().add_class("snap-card");

    let icon_wrap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    icon_wrap.style_context().add_class("icon-wrap");
    icon_wrap.set_valign(gtk::Align::Center);
    icon_wrap.pack_start(&icon(Icon::Clock, 24), true, true, 0);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_valign(gtk::Align::Center);
    let title = label(&s.name, &["snap-title"]);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.set_width_chars(4);
    text.pack_start(&title, false, false, 0);
    let date = label(&format_timestamp(s.created_at), &["snap-date"]);
    date.set_ellipsize(gtk::pango::EllipsizeMode::End);
    date.set_width_chars(4);
    text.pack_start(&date, false, false, 0);

    let badge_class = if s.kind == Kind::Auto {
        "badge-auto"
    } else {
        "badge-manual"
    };
    let badge = label(s.kind.label(), &["badge", badge_class]);
    badge.set_valign(gtk::Align::Center);

    let size = label(&format_size(s.size_bytes), &["snap-size"]);
    size.set_xalign(1.0);
    size.set_width_chars(7);
    size.set_valign(gtk::Align::Center);

    card.pack_start(&icon_wrap, false, false, 0);
    card.pack_start(&text, true, true, 0);
    if stacked {
        // Ruang daftar sempit: lencana & ukuran bertumpuk agar judul punya ruang lebih.
        let side = gtk::Box::new(gtk::Orientation::Vertical, 4);
        side.set_valign(gtk::Align::Center);
        badge.set_halign(gtk::Align::End);
        size.set_width_chars(-1);
        side.pack_start(&badge, false, false, 0);
        side.pack_start(&size, false, false, 0);
        card.pack_start(&side, false, false, 0);
    } else {
        card.pack_start(&badge, false, false, 0);
        card.pack_start(&size, false, false, 0);
    }

    let row = gtk::ListBoxRow::new();
    row.add(&card);
    row.show_all();
    row
}

/// Grid "kunci — nilai" untuk halaman Pengaturan.
fn info_grid(keys: &[&str]) -> (gtk::Grid, Vec<gtk::Label>) {
    let grid = gtk::Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(16);
    let mut vals = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        let k = wrapped(key, &["detail-key"]);
        k.set_hexpand(true);
        let v = label("", &["detail-val"]);
        v.set_xalign(1.0);
        v.set_halign(gtk::Align::End);
        v.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        v.set_selectable(true);
        grid.attach(&k, 0, i as i32, 1, 1);
        grid.attach(&v, 1, i as i32, 1, 1);
        vals.push(v);
    }
    (grid, vals)
}

fn scrolled(child: &impl IsA<gtk::Widget>, extra_class: Option<&str>) -> gtk::ScrolledWindow {
    let s = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .hexpand(true)
        .min_content_height(60)
        .build();
    s.style_context().add_class("sm-scroll");
    if let Some(c) = extra_class {
        s.style_context().add_class(c);
    }
    s.add(child);
    s
}

fn system_prefers_dark() -> bool {
    let Some(s) = gtk::Settings::default() else {
        return false;
    };
    s.is_gtk_application_prefer_dark_theme()
        || s.gtk_theme_name()
            .map(|n| n.to_lowercase().contains("dark"))
            .unwrap_or(false)
}

impl App {
    fn selected(&self) -> Option<Snapshot> {
        let row = self.list.selected_row()?;
        let idx = usize::try_from(row.index()).ok()?;
        self.snapshots.borrow().get(idx).cloned()
    }

    // ------------------------------------------------------------ tema

    fn apply_theme(&self, dark: bool, persist: bool) {
        self.dark.set(dark);
        let css = format!("{}\n{}", if dark { CSS_DARK } else { CSS_LIGHT }, CSS_BASE);
        if let Err(e) = self.provider.load_from_data(css.as_bytes()) {
            eprintln!("CSS tidak valid: {e}");
        }
        if let Some(s) = gtk::Settings::default() {
            s.set_gtk_application_prefer_dark_theme(dark);
        }
        // Tombol pintasan di menu samping menunjukkan tema tujuan.
        let (txt, page) = if dark {
            ("Tema terang", "sun")
        } else {
            ("Tema gelap", "moon")
        };
        self.theme_label.set_text(txt);
        self.theme_btn.set_tooltip_text(Some(txt));
        self.theme_icons.set_visible_child_name(page);
        for (btn, on) in [(&self.seg_light, !dark), (&self.seg_dark, dark)] {
            let ctx = btn.style_context();
            if on {
                ctx.add_class("selected");
            } else {
                ctx.remove_class("selected");
            }
        }
        if persist {
            let mut p = self.prefs.borrow_mut();
            p.theme = Some(if dark { "dark" } else { "light" }.into());
            p.save();
        }
    }

    // ------------------------------------------------------------ menu samping

    fn set_expanded(&self, expanded: bool, persist: bool) {
        self.expanded.set(expanded);
        for r in &self.labels {
            r.set_reveal_child(expanded);
        }
        self.toggle_btn
            .set_tooltip_text(Some(if expanded { "Ciutkan menu" } else { "Buka menu" }));
        if persist {
            let mut p = self.prefs.borrow_mut();
            p.sidebar_expanded = expanded;
            p.save();
        }
    }

    fn go(&self, page: &str) {
        self.stack.set_visible_child_name(page);
        for (name, b) in &self.nav {
            let ctx = b.style_context();
            if *name == page {
                ctx.add_class("active");
            } else {
                ctx.remove_class("active");
            }
        }
    }

    // ------------------------------------------------------------ responsif

    /// Dipanggil (ditunda) saat ukuran area konten berubah. Hanya bekerja bila
    /// salah satu mode berubah — jika tidak, mengubah tata letak akan memicu
    /// alokasi ukuran baru dan berputar tanpa henti.
    fn on_resize(&self) {
        self.layout_pending.set(false);
        let content_w = self.stack.allocated_width();
        let win_w = self.win.allocated_width();
        if content_w <= 1 {
            return;
        }

        // Histeresis kecil agar tidak bolak-balik di sekitar ambang.
        let slack = 20;
        let narrow = if self.narrow.get() {
            content_w < NARROW_BELOW + slack
        } else {
            content_w < NARROW_BELOW
        };
        let compact = if self.compact.get() {
            content_w < COMPACT_BELOW + slack
        } else {
            content_w < COMPACT_BELOW
        };
        // Baris daftar: lencana & ukuran bertumpuk bila lebar daftar kurang dari ~600px.
        let list_w = if narrow { content_w } else { content_w - DETAIL_WIDTH };
        let stacked = if self.stacked.get() {
            list_w < STACK_ROWS_BELOW + slack
        } else {
            list_w < STACK_ROWS_BELOW
        };
        let small = win_w < AUTO_COLLAPSE_BELOW;

        let first = !self.laid_out.replace(true);
        let mut relayout = first;

        if compact != self.compact.get() || first {
            self.compact.set(compact);
            let ctx = self.win.style_context();
            if compact {
                ctx.add_class("compact");
            } else {
                ctx.remove_class("compact");
            }
            relayout = true;
        }

        // Menu samping menciut otomatis saat jendela sempit (tanpa mengubah pilihan tersimpan).
        if small != self.small_window.get() {
            self.small_window.set(small);
            if small && self.expanded.get() {
                self.set_expanded(false, false);
            }
        }

        if narrow != self.narrow.get() {
            self.narrow.set(narrow);
            self.detail_open.set(false);
            relayout = true;
        }

        if stacked != self.stacked.get() {
            self.stacked.set(stacked);
            if !self.busy.get() {
                self.refresh(None);
            }
        }

        if relayout {
            self.apply_layout();
        }
    }

    /// Atur panel daftar/detail sesuai mode lebar atau sempit.
    fn apply_layout(&self) {
        let narrow = self.narrow.get();
        let compact = self.compact.get();

        self.head.set_orientation(if compact {
            gtk::Orientation::Vertical
        } else {
            gtk::Orientation::Horizontal
        });
        self.head.set_spacing(if compact { 10 } else { 12 });
        self.btn_create
            .set_halign(if compact { gtk::Align::Start } else { gtk::Align::End });

        // Lebar: panel detail tetap 340px. Sempit: panel yang tampil memenuhi lebar.
        self.snap_page
            .set_child_packing(&self.right, narrow, narrow, 0, gtk::PackType::Start);
        if !narrow {
            self.left.show();
            self.right.show();
            self.back_btn.hide();
            self.right.set_size_request(DETAIL_WIDTH, -1);
        } else {
            self.right.set_size_request(-1, -1);
            if self.detail_open.get() && self.selected().is_some() {
                self.left.hide();
                self.right.show();
                self.back_btn.show();
            } else {
                self.detail_open.set(false);
                self.left.show();
                self.right.hide();
            }
        }
    }

    fn schedule_layout(self: &Rc<Self>) {
        if self.layout_pending.replace(true) {
            return;
        }
        let this = self.clone();
        glib::idle_add_local_once(move || this.on_resize());
    }

    fn open_detail(&self) {
        if self.narrow.get() && self.selected().is_some() {
            self.detail_open.set(true);
            self.apply_layout();
        }
    }

    fn close_detail(&self) {
        self.detail_open.set(false);
        self.apply_layout();
    }

    // ------------------------------------------------------------ data

    /// Muat ulang daftar dari disk; pertahankan pilihan (atau pilih `select`).
    fn refresh(&self, select: Option<&str>) {
        let keep = select.map(str::to_string).or_else(|| self.selected().map(|s| s.id));
        let snaps = store::list(&self.paths);

        for child in self.list.children() {
            self.list.remove(&child);
        }
        for s in &snaps {
            self.list.add(&build_row(s, self.stacked.get()));
        }
        let total = store::total_size(&snaps);
        self.subtitle.set_text(&format!(
            "{} snapshot tersimpan · {} terpakai",
            snaps.len(),
            format_size(total)
        ));

        let idx = keep
            .and_then(|id| snaps.iter().position(|s| s.id == id))
            .or(if snaps.is_empty() { None } else { Some(0) });
        *self.snapshots.borrow_mut() = snaps;
        if let Some(i) = idx {
            if let Some(row) = self.list.row_at_index(i as i32) {
                self.list.select_row(Some(&row));
            }
        }

        let cfg = Config::load(&self.paths.config);
        self.set_switch_visual(cfg.auto_snapshot);
        self.fill_info(&cfg);
        self.update_detail();
    }

    fn fill_info(&self, cfg: &Config) {
        let yn = |b: bool| if b { "Ya" } else { "Tidak" };
        let vals = [
            format!("{}", cfg.max_auto_snapshots),
            format!("{} menit", cfg.min_interval_minutes),
            format!("{} GB", cfg.min_free_gb),
            yn(cfg.include_home).to_string(),
            self.paths.store.display().to_string(),
            self.paths.config.display().to_string(),
        ];
        for (l, v) in self.info.iter().zip(vals.iter()) {
            l.set_text(v);
            l.set_tooltip_text(Some(v));
        }
    }

    fn set_switch_visual(&self, enabled: bool) {
        self.updating_switch.set(true);
        self.auto_switch.set_active(enabled);
        self.updating_switch.set(false);
        let ctx = self.auto_state.style_context();
        self.auto_state.set_text(if enabled { "Aktif" } else { "Nonaktif" });
        ctx.remove_class(if enabled { "state-off" } else { "state-on" });
        ctx.add_class(if enabled { "state-on" } else { "state-off" });
    }

    fn update_detail(&self) {
        match self.selected() {
            Some(s) => {
                self.d_name.set_text(&s.name);
                self.d_created.set_text(&format_timestamp(s.created_at));
                self.d_type.set_text(s.kind.label());
                self.d_size.set_text(&format_size(s.size_bytes));
                self.d_pkgs.set_text(
                    &s.packages_updated
                        .map(|n| format!("{n} paket"))
                        .unwrap_or_else(|| "—".into()),
                );
                self.detail_content.show();
                self.detail_empty.hide();
            }
            None => {
                self.detail_content.hide();
                self.detail_empty.show();
            }
        }
        let can_act = self.selected().is_some() && !self.busy.get();
        self.btn_rollback.set_sensitive(can_act);
        self.btn_delete.set_sensitive(can_act);
        self.btn_create.set_sensitive(!self.busy.get());
        self.auto_switch.set_sensitive(!self.busy.get());
    }

    /// Jalankan helper (pkexec) dengan dialog progres modal.
    fn run_task(
        self: &Rc<Self>,
        title: &str,
        args: Vec<String>,
        done: impl FnOnce(&Rc<App>, Result<(), String>) + 'static,
    ) {
        if self.busy.get() {
            return;
        }
        self.busy.set(true);
        self.update_detail();

        let dlg = gtk::Dialog::new();
        dlg.set_transient_for(Some(&self.win));
        dlg.set_modal(true);
        dlg.set_title(title);
        dlg.set_resizable(false);
        dlg.set_deletable(false);
        dlg.style_context().add_class("sm-dialog");
        let finished = Rc::new(Cell::new(false));
        {
            let finished = finished.clone();
            dlg.connect_delete_event(move |_, _| {
                if finished.get() {
                    glib::Propagation::Proceed
                } else {
                    glib::Propagation::Stop
                }
            });
        }
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        content.set_border_width(24);
        let spinner = gtk::Spinner::new();
        spinner.set_size_request(36, 36);
        spinner.start();
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 4);
        texts.pack_start(&label(title, &["progress-title"]), false, false, 0);
        let status = label("Menunggu otorisasi…", &["progress-status"]);
        status.set_width_chars(34);
        texts.pack_start(&status, false, false, 0);
        content.pack_start(&spinner, false, false, 0);
        content.pack_start(&texts, true, true, 0);
        dlg.content_area().add(&content);
        dlg.show_all();

        let (tx, rx) = async_channel::unbounded();
        client::spawn(args, tx);

        let this = self.clone();
        let mut done = Some(done);
        glib::spawn_future_local(async move {
            while let Ok(ev) = rx.recv().await {
                match ev {
                    Event::Status(s) => status.set_text(&s),
                    Event::Done(res) => {
                        finished.set(true);
                        dismiss(&dlg);
                        this.busy.set(false);
                        if let Some(cb) = done.take() {
                            cb(&this, res);
                        }
                        this.update_detail();
                        break;
                    }
                }
            }
        });
    }

    fn on_create(self: &Rc<Self>) {
        let dlg = gtk::Dialog::with_buttons(
            Some("Buat Snapshot"),
            Some(&self.win),
            gtk::DialogFlags::MODAL,
            &[
                ("Batal", gtk::ResponseType::Cancel),
                ("Buat", gtk::ResponseType::Accept),
            ],
        );
        dlg.style_context().add_class("sm-dialog");
        dlg.set_default_response(gtk::ResponseType::Accept);
        if let Some(b) = dlg.widget_for_response(gtk::ResponseType::Accept) {
            b.style_context().add_class("suggested-action");
        }
        let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
        body.set_border_width(18);
        body.pack_start(&label("Nama snapshot", &["card-title"]), false, false, 0);
        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("mis. Sebelum install Docker"));
        entry.set_activates_default(true);
        entry.set_width_chars(36);
        entry.set_max_length(80);
        body.pack_start(&entry, false, false, 0);
        body.pack_start(
            &label(
                "Snapshot pertama menyalin seluruh sistem sehingga bisa memakan waktu beberapa menit.",
                &["card-subtitle"],
            ),
            false,
            false,
            0,
        );
        dlg.content_area().add(&body);
        dlg.show_all();

        let this = self.clone();
        dlg.connect_response(move |d, resp| {
            let name = entry.text().to_string();
            dismiss(d);
            if resp != gtk::ResponseType::Accept {
                return;
            }
            let args = vec!["create".into(), "--name".into(), name, "--kind".into(), "manual".into()];
            this.run_task("Membuat snapshot…", args, |app, res| match res {
                Ok(()) => {
                    let newest = store::list(&app.paths).first().map(|s| s.id.clone());
                    app.refresh(newest.as_deref());
                }
                Err(e) => message(&app.win, gtk::MessageType::Error, "Gagal membuat snapshot", &e),
            });
        });
    }

    fn on_delete(self: &Rc<Self>) {
        let Some(snap) = self.selected() else { return };
        let dlg = gtk::MessageDialog::new(
            Some(&self.win),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Warning,
            gtk::ButtonsType::None,
            &format!("Hapus snapshot “{}”?", snap.name),
        );
        dlg.style_context().add_class("sm-dialog");
        dlg.set_secondary_text(Some("Snapshot yang dihapus tidak dapat dikembalikan."));
        dlg.add_button("Batal", gtk::ResponseType::Cancel);
        let del = dlg.add_button("Hapus", gtk::ResponseType::Accept);
        del.style_context().add_class("destructive-action");

        let this = self.clone();
        dlg.connect_response(move |d, resp| {
            dismiss(d);
            if resp != gtk::ResponseType::Accept {
                return;
            }
            let args = vec!["delete".into(), snap.id.clone()];
            this.run_task("Menghapus snapshot…", args, |app, res| match res {
                Ok(()) => {
                    app.refresh(None);
                    app.close_detail();
                }
                Err(e) => message(&app.win, gtk::MessageType::Error, "Gagal menghapus snapshot", &e),
            });
        });
        dlg.show();
    }

    fn on_rollback(self: &Rc<Self>) {
        let Some(snap) = self.selected() else { return };
        let dlg = gtk::MessageDialog::new(
            Some(&self.win),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Warning,
            gtk::ButtonsType::None,
            &format!("Rollback ke “{}”?", snap.name),
        );
        dlg.style_context().add_class("sm-dialog");
        dlg.set_secondary_text(Some(&format!(
            "Sistem akan dikembalikan ke kondisi {}. Perubahan setelah itu pada berkas sistem akan hilang \
             (folder /home tidak disentuh). Snapshot pengaman dibuat lebih dulu, dan komputer perlu restart setelah selesai.\n\n\
             Simpan pekerjaan Anda dan tutup aplikasi lain sebelum melanjutkan.",
            format_timestamp(snap.created_at)
        )));
        dlg.add_button("Batal", gtk::ResponseType::Cancel);
        let go = dlg.add_button("Rollback", gtk::ResponseType::Accept);
        go.style_context().add_class("destructive-action");

        let this = self.clone();
        dlg.connect_response(move |d, resp| {
            dismiss(d);
            if resp != gtk::ResponseType::Accept {
                return;
            }
            let args = vec!["rollback".into(), snap.id.clone()];
            this.run_task("Mengembalikan sistem…", args, |app, res| match res {
                Ok(()) => {
                    app.refresh(None);
                    app.offer_restart();
                }
                Err(e) => message(&app.win, gtk::MessageType::Error, "Rollback gagal", &e),
            });
        });
        dlg.show();
    }

    fn offer_restart(&self) {
        let dlg = gtk::MessageDialog::new(
            Some(&self.win),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Info,
            gtk::ButtonsType::None,
            "Rollback selesai",
        );
        dlg.style_context().add_class("sm-dialog");
        dlg.set_secondary_text(Some(
            "Restart komputer sekarang agar semua perubahan berlaku sepenuhnya.",
        ));
        dlg.add_button("Nanti", gtk::ResponseType::Cancel);
        let restart = dlg.add_button("Restart Sekarang", gtk::ResponseType::Accept);
        restart.style_context().add_class("suggested-action");
        dlg.connect_response(|d, resp| {
            dismiss(d);
            if resp == gtk::ResponseType::Accept {
                let _ = std::process::Command::new("systemctl").arg("reboot").spawn();
            }
        });
        dlg.show();
    }

    fn on_toggle_auto(self: &Rc<Self>) {
        if self.updating_switch.get() || self.busy.get() {
            return;
        }
        let want = self.auto_switch.is_active();
        self.set_switch_visual(want);
        let args = vec!["set-auto".into(), if want { "on" } else { "off" }.into()];
        self.run_task("Menyimpan pengaturan…", args, move |app, res| {
            if let Err(e) = res {
                app.set_switch_visual(!want);
                message(&app.win, gtk::MessageType::Error, "Gagal menyimpan pengaturan", &e);
            }
        });
    }
}

fn page_scroller(content: &gtk::Box) -> gtk::ScrolledWindow {
    content.style_context().add_class("page-pad");
    scrolled(content, Some("page-bg"))
}

pub fn build(app: &gtk::Application) {
    if let Some(w) = app.active_window() {
        w.present();
        return;
    }
    gtk::Window::set_default_icon_name("snapshot-manager");

    let prefs = Prefs::load();
    let dark = prefs.dark().unwrap_or_else(system_prefers_dark);

    let win = gtk::ApplicationWindow::new(app);
    win.set_title("Snapshot Manager");
    win.set_default_size(1040, 700);
    win.style_context().add_class("sm-window");
    let header = gtk::HeaderBar::new();
    header.set_title(Some("Snapshot Manager"));
    header.set_show_close_button(true);
    header.style_context().add_class("sm-header");
    win.set_titlebar(Some(&header));

    // ================= Menu samping =================
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 4);
    sidebar.style_context().add_class("sidebar");

    let mut labels = Vec::new();
    let (toggle_btn, rev) = nav_item(Icon::Menu, "Menu");
    labels.push(rev);
    sidebar.pack_start(&toggle_btn, false, false, 0);
    let sep = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    sep.style_context().add_class("sidebar-sep");
    sidebar.pack_start(&sep, false, false, 0);

    let mut nav = Vec::new();
    for (name, kind, text) in [
        ("snapshots", Icon::Clock, "Snapshot"),
        ("settings", Icon::Sliders, "Pengaturan"),
        ("about", Icon::Info, "Tentang"),
    ] {
        let (b, rev) = nav_item(kind, text);
        sidebar.pack_start(&b, false, false, 0);
        nav.push((name, b));
        labels.push(rev);
    }
    sidebar.pack_start(&gtk::Box::new(gtk::Orientation::Vertical, 0), true, true, 0);

    // Pintasan tema: ikon matahari/bulan + teks.
    let theme_btn = gtk::Button::new();
    theme_btn.style_context().add_class("nav");
    let theme_icons = gtk::Stack::new();
    theme_icons.add_named(&icon(Icon::Sun, 22), "sun");
    theme_icons.add_named(&icon(Icon::Moon, 22), "moon");
    let theme_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    theme_row.pack_start(&theme_icons, false, false, 0);
    let theme_rev = gtk::Revealer::new();
    theme_rev.set_transition_type(gtk::RevealerTransitionType::SlideRight);
    theme_rev.set_transition_duration(180);
    let theme_label = label("", &[]);
    theme_label.set_margin_start(12);
    theme_label.set_margin_end(4);
    theme_rev.add(&theme_label);
    theme_row.pack_start(&theme_rev, true, true, 0);
    theme_btn.add(&theme_row);
    labels.push(theme_rev);
    sidebar.pack_start(&theme_btn, false, false, 0);

    // ================= Halaman: Snapshot =================
    let left = gtk::Box::new(gtk::Orientation::Vertical, 18);
    left.style_context().add_class("left-pane");
    left.set_hexpand(true);

    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let head_text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let title = label("Riwayat Snapshot", &["page-title"]);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    head_text.pack_start(&title, false, false, 0);
    let subtitle = wrapped("", &["page-subtitle"]);
    head_text.pack_start(&subtitle, false, false, 0);
    let btn_create = button("+ Buat Snapshot", "outline");
    btn_create.set_valign(gtk::Align::Start);
    head.pack_start(&head_text, true, true, 0);
    head.pack_end(&btn_create, false, false, 0);
    left.pack_start(&head, false, false, 0);

    let scroll_body = gtk::Box::new(gtk::Orientation::Vertical, 18);

    let auto_card = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    auto_card.style_context().add_class("card");
    let card_inner = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    card_inner.set_border_width(18);
    let card_text = gtk::Box::new(gtk::Orientation::Vertical, 3);
    card_text.pack_start(
        &wrapped("Snapshot otomatis sebelum update sistem", &["card-title"]),
        false,
        false,
        0,
    );
    card_text.pack_start(
        &wrapped("Buat snapshot setiap kali menjalankan apt upgrade", &["card-subtitle"]),
        false,
        false,
        0,
    );
    let auto_state = label("Aktif", &["state-on"]);
    auto_state.set_valign(gtk::Align::Center);
    let auto_switch = gtk::Switch::new();
    auto_switch.set_valign(gtk::Align::Center);
    card_inner.pack_start(&card_text, true, true, 0);
    card_inner.pack_end(&auto_switch, false, false, 0);
    card_inner.pack_end(&auto_state, false, false, 4);
    auto_card.pack_start(&card_inner, true, true, 0);
    scroll_body.pack_start(&auto_card, false, false, 0);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.style_context().add_class("snap-list");
    let empty = wrapped(
        "Belum ada snapshot.\nKlik “+ Buat Snapshot” untuk membuat yang pertama.",
        &["placeholder"],
    );
    empty.set_justify(gtk::Justification::Center);
    empty.set_xalign(0.5);
    empty.show();
    list.set_placeholder(Some(&empty));
    scroll_body.pack_start(&list, false, false, 0);

    left.pack_start(&scrolled(&scroll_body, None), true, true, 0);

    // ---- panel detail ----
    let right = gtk::Box::new(gtk::Orientation::Vertical, 12);
    right.style_context().add_class("right-pane");

    let back_btn = gtk::Button::new();
    back_btn.style_context().add_class("back");
    back_btn.set_halign(gtk::Align::Start);
    let back_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    back_row.pack_start(&icon(Icon::Back, 18), false, false, 0);
    back_row.pack_start(&label("Kembali ke daftar", &[]), false, false, 0);
    back_btn.add(&back_row);
    right.pack_start(&back_btn, false, false, 0);

    right.pack_start(&label("DETAIL SNAPSHOT", &["section-label"]), false, false, 0);

    let detail_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let detail_content = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let d_name = wrapped("", &["detail-name"]);
    d_name.set_margin_top(2);
    detail_content.pack_start(&d_name, false, false, 0);
    detail_content.pack_start(&gtk::Separator::new(gtk::Orientation::Horizontal), false, false, 4);

    let grid = gtk::Grid::new();
    grid.set_row_spacing(12);
    grid.set_column_spacing(12);
    let mut value_labels = Vec::new();
    for (i, key) in ["Dibuat", "Tipe", "Ukuran", "Paket diperbarui"].iter().enumerate() {
        let k = label(key, &["detail-key"]);
        let v = label("", &["detail-val"]);
        v.set_xalign(1.0);
        v.set_hexpand(true);
        v.set_halign(gtk::Align::End);
        grid.attach(&k, 0, i as i32, 1, 1);
        grid.attach(&v, 1, i as i32, 1, 1);
        value_labels.push(v);
    }
    detail_content.pack_start(&grid, false, false, 0);
    detail_content.pack_start(&gtk::Separator::new(gtk::Orientation::Horizontal), false, false, 4);

    let warn_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    warn_box.style_context().add_class("warning-box");
    warn_box.pack_start(
        &wrapped(
            "Rollback mengembalikan sistem ke kondisi snapshot ini. Komputer akan restart setelah proses selesai.",
            &["warning-text"],
        ),
        false,
        false,
        0,
    );
    detail_content.pack_start(&warn_box, false, false, 0);
    detail_box.pack_start(&detail_content, false, false, 0);

    let detail_empty = wrapped("Pilih snapshot untuk melihat detailnya.", &["placeholder"]);
    detail_box.pack_start(&detail_empty, false, false, 0);
    right.pack_start(&scrolled(&detail_box, None), true, true, 0);

    let btn_rollback = button("Rollback ke Snapshot Ini", "primary");
    let btn_delete = button("Hapus Snapshot", "danger-outline");
    let buttons = gtk::Box::new(gtk::Orientation::Vertical, 10);
    buttons.pack_start(&btn_rollback, false, false, 0);
    buttons.pack_start(&btn_delete, false, false, 0);
    right.pack_start(&buttons, false, false, 0);

    let snap_page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    snap_page.pack_start(&left, true, true, 0);
    snap_page.pack_start(&right, false, false, 0);

    // ================= Halaman: Pengaturan =================
    let settings = gtk::Box::new(gtk::Orientation::Vertical, 18);
    settings.pack_start(&label("Pengaturan", &["page-title"]), false, false, 0);

    let theme_card = card_box();
    let tc = gtk::Box::new(gtk::Orientation::Vertical, 12);
    tc.set_border_width(18);
    tc.pack_start(&wrapped("Tema aplikasi", &["card-title"]), false, false, 0);
    tc.pack_start(
        &wrapped("Pilih tampilan terang atau gelap.", &["card-subtitle"]),
        false,
        false,
        0,
    );
    let seg_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let mk_seg = |kind: Icon, text: &str| {
        let b = gtk::Button::new();
        b.style_context().add_class("seg");
        let r = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        r.set_halign(gtk::Align::Center);
        r.pack_start(&icon(kind, 18), false, false, 0);
        r.pack_start(&label(text, &[]), false, false, 0);
        b.add(&r);
        b
    };
    let seg_light = mk_seg(Icon::Sun, "Terang");
    let seg_dark = mk_seg(Icon::Moon, "Gelap");
    seg_row.pack_start(&seg_light, true, true, 0);
    seg_row.pack_start(&seg_dark, true, true, 0);
    tc.pack_start(&seg_row, false, false, 0);
    theme_card.pack_start(&tc, true, true, 0);
    settings.pack_start(&theme_card, false, false, 0);

    let info_card = card_box();
    let ic = gtk::Box::new(gtk::Orientation::Vertical, 12);
    ic.set_border_width(18);
    ic.pack_start(&wrapped("Konfigurasi sistem", &["card-title"]), false, false, 0);
    let (info_grid_w, info) = info_grid(&[
        "Maks. snapshot otomatis",
        "Jarak minimum antar snapshot",
        "Ruang kosong minimum",
        "Sertakan /home",
        "Lokasi penyimpanan",
        "Berkas konfigurasi",
    ]);
    ic.pack_start(&info_grid_w, false, false, 0);
    ic.pack_start(
        &wrapped(
            "Ubah nilai-nilai ini lewat berkas konfigurasi di atas (perlu hak root).",
            &["card-subtitle"],
        ),
        false,
        false,
        0,
    );
    info_card.pack_start(&ic, true, true, 0);
    settings.pack_start(&info_card, false, false, 0);

    // ================= Halaman: Tentang =================
    let about = gtk::Box::new(gtk::Orientation::Vertical, 10);
    about.pack_start(&label("Tentang", &["page-title"]), false, false, 0);
    let logo = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    logo.style_context().add_class("about-logo");
    logo.set_halign(gtk::Align::Start);
    logo.set_margin_top(8);
    logo.pack_start(&icon(Icon::Clock, 40), true, true, 0);
    about.pack_start(&logo, false, false, 0);
    about.pack_start(&wrapped("Snapshot Manager", &["about-title"]), false, false, 0);
    about.pack_start(
        &wrapped(&format!("Versi {}", env!("CARGO_PKG_VERSION")), &["about-version"]),
        false,
        false,
        0,
    );
    let desc = wrapped(
        "Manajer snapshot sistem yang ringan untuk Ubuntu XFCE. Buat snapshot, lihat riwayat, \
         rollback bila update merusak sesuatu, dan snapshot otomatis sebelum apt upgrade.",
        &["card-subtitle"],
    );
    desc.set_margin_top(6);
    about.pack_start(&desc, false, false, 0);
    let link = gtk::LinkButton::with_label(REPO_URL, "github.com/othniel-al/snapshot-manager");
    link.set_halign(gtk::Align::Start);
    link.set_margin_top(6);
    about.pack_start(&link, false, false, 0);
    about.pack_start(&wrapped("Lisensi MIT", &["about-version"]), false, false, 0);

    // ================= Susun =================
    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(150);
    stack.set_hhomogeneous(false);
    stack.set_vhomogeneous(false);
    stack.set_hexpand(true);
    stack.add_named(&snap_page, "snapshots");
    stack.add_named(&page_scroller(&settings), "settings");
    stack.add_named(&page_scroller(&about), "about");

    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.pack_start(&sidebar, false, false, 0);
    root.pack_start(&stack, true, true, 0);
    win.add(&root);

    let provider = gtk::CssProvider::new();
    if let Some(screen) = gtk::gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(&screen, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    let expanded = prefs.sidebar_expanded;
    let state = Rc::new(App {
        win: win.clone(),
        paths: Paths::system(),
        provider,
        prefs: RefCell::new(prefs),
        snapshots: RefCell::new(Vec::new()),
        busy: Cell::new(false),
        updating_switch: Cell::new(false),
        dark: Cell::new(dark),
        expanded: Cell::new(false),
        narrow: Cell::new(false),
        compact: Cell::new(false),
        stacked: Cell::new(false),
        small_window: Cell::new(false),
        detail_open: Cell::new(false),
        layout_pending: Cell::new(false),
        laid_out: Cell::new(false),
        stack,
        nav,
        labels,
        toggle_btn,
        theme_btn,
        theme_icons,
        theme_label,
        seg_light,
        seg_dark,
        snap_page,
        left,
        right,
        head,
        back_btn,
        subtitle,
        auto_switch,
        auto_state,
        list,
        btn_create,
        detail_content,
        detail_empty,
        d_name,
        d_created: value_labels[0].clone(),
        d_type: value_labels[1].clone(),
        d_size: value_labels[2].clone(),
        d_pkgs: value_labels[3].clone(),
        btn_rollback,
        btn_delete,
        info,
    });

    // ---- sinyal ----
    {
        let s = state.clone();
        state
            .toggle_btn
            .connect_clicked(move |_| s.set_expanded(!s.expanded.get(), true));
    }
    for (name, b) in &state.nav {
        let s = state.clone();
        let name = *name;
        b.connect_clicked(move |_| s.go(name));
    }
    {
        let s = state.clone();
        state
            .theme_btn
            .connect_clicked(move |_| s.apply_theme(!s.dark.get(), true));
    }
    {
        let s = state.clone();
        state.seg_light.connect_clicked(move |_| s.apply_theme(false, true));
    }
    {
        let s = state.clone();
        state.seg_dark.connect_clicked(move |_| s.apply_theme(true, true));
    }
    {
        let s = state.clone();
        state.back_btn.connect_clicked(move |_| s.close_detail());
    }
    {
        let s = state.clone();
        state.list.connect_row_selected(move |_, _| s.update_detail());
    }
    {
        let s = state.clone();
        state.list.connect_row_activated(move |_, _| s.open_detail());
    }
    {
        let s = state.clone();
        state.btn_create.connect_clicked(move |_| s.on_create());
    }
    {
        let s = state.clone();
        state.btn_rollback.connect_clicked(move |_| s.on_rollback());
    }
    {
        let s = state.clone();
        state.btn_delete.connect_clicked(move |_| s.on_delete());
    }
    {
        let s = state.clone();
        state.auto_switch.connect_active_notify(move |_| s.on_toggle_auto());
    }
    {
        let s = state.clone();
        state.stack.connect_size_allocate(move |_, _| s.schedule_layout());
    }
    {
        // Segarkan daftar saat jendela kembali fokus (mis. setelah apt membuat snapshot).
        let s = state.clone();
        win.connect_focus_in_event(move |_, _| {
            if !s.busy.get() {
                s.refresh(None);
            }
            glib::Propagation::Proceed
        });
    }

    state.apply_theme(dark, false);
    state.set_expanded(expanded, false);
    // Menu samping langsung dalam keadaan akhir (tanpa animasi saat start).
    for r in &state.labels {
        r.set_transition_duration(0);
        r.set_reveal_child(expanded);
    }
    state.refresh(None);
    win.show_all();
    state.apply_theme(dark, false); // ulang: ikon Stack baru bisa dipilih setelah tampil
    state.go("snapshots");
    state.update_detail();
    state.apply_layout();
    for r in &state.labels {
        r.set_transition_duration(180);
    }
}
