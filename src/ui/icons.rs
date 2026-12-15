//! Ikon vektor digambar dengan Cairo — tidak bergantung pada tema ikon sistem,
//! dan otomatis mengikuti warna teks (`color`) dari CSS sehingga ikut berubah
//! saat tema terang/gelap berganti.

use gtk::prelude::*;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Menu,
    Clock,
    Sliders,
    Info,
    Sun,
    Moon,
    Back,
}

pub fn icon(kind: Icon, size: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(size, size);
    area.set_halign(gtk::Align::Center);
    area.set_valign(gtk::Align::Center);
    area.connect_draw(move |w, cr| {
        let ctx = w.style_context();
        let c = ctx.color(w.state_flags());
        cr.set_source_rgba(c.red(), c.green(), c.blue(), c.alpha());
        let s = w.allocated_width().min(w.allocated_height()) as f64;
        cr.translate(
            (w.allocated_width() as f64 - s) / 2.0,
            (w.allocated_height() as f64 - s) / 2.0,
        );
        cr.set_line_width((s / 12.0).max(1.6));
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        draw(kind, cr, s);
        gtk::glib::Propagation::Proceed
    });
    area
}

fn draw(kind: Icon, cr: &gtk::cairo::Context, s: f64) {
    let (cx, cy) = (s / 2.0, s / 2.0);
    match kind {
        Icon::Menu => {
            for y in [0.27, 0.5, 0.73] {
                cr.move_to(s * 0.16, s * y);
                cr.line_to(s * 0.84, s * y);
            }
            let _ = cr.stroke();
        }
        Icon::Clock => {
            let r = s / 2.0 - 2.0;
            cr.arc(cx, cy, r, 0.0, TAU);
            let _ = cr.stroke();
            cr.move_to(cx, cy - r * 0.55);
            cr.line_to(cx, cy);
            cr.line_to(cx + r * 0.42, cy + r * 0.3);
            let _ = cr.stroke();
        }
        Icon::Sliders => {
            for (y, knob) in [(0.26, 0.68), (0.5, 0.32), (0.74, 0.6)] {
                cr.move_to(s * 0.14, s * y);
                cr.line_to(s * 0.86, s * y);
                let _ = cr.stroke();
                cr.arc(s * knob, s * y, s * 0.11, 0.0, TAU);
                let _ = cr.fill();
            }
        }
        Icon::Info => {
            let r = s / 2.0 - 2.0;
            cr.arc(cx, cy, r, 0.0, TAU);
            let _ = cr.stroke();
            cr.move_to(cx, cy - r * 0.05);
            cr.line_to(cx, cy + r * 0.5);
            let _ = cr.stroke();
            cr.arc(cx, cy - r * 0.45, s / 24.0 + 0.8, 0.0, TAU);
            let _ = cr.fill();
        }
        Icon::Sun => {
            cr.arc(cx, cy, s * 0.2, 0.0, TAU);
            let _ = cr.stroke();
            for i in 0..8 {
                let a = f64::from(i) * PI / 4.0;
                cr.move_to(cx + a.cos() * s * 0.33, cy + a.sin() * s * 0.33);
                cr.line_to(cx + a.cos() * s * 0.45, cy + a.sin() * s * 0.45);
            }
            let _ = cr.stroke();
        }
        Icon::Moon => {
            // Bulan sabit = lingkaran besar dikurangi lingkaran kecil (clip even-odd).
            let _ = cr.save();
            cr.new_path();
            cr.rectangle(0.0, 0.0, s, s);
            cr.arc(s * 0.66, s * 0.36, s * 0.34, 0.0, TAU);
            cr.set_fill_rule(gtk::cairo::FillRule::EvenOdd);
            cr.clip();
            cr.new_path();
            cr.arc(cx, cy, s * 0.38, 0.0, TAU);
            let _ = cr.fill();
            let _ = cr.restore();
        }
        Icon::Back => {
            cr.move_to(s * 0.84, cy);
            cr.line_to(s * 0.18, cy);
            cr.move_to(s * 0.46, s * 0.22);
            cr.line_to(s * 0.18, cy);
            cr.line_to(s * 0.46, s * 0.78);
            let _ = cr.stroke();
        }
    }
}
