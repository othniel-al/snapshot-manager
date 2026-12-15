//! Snapshot Manager — GUI GTK3 untuk Ubuntu XFCE.

mod ui;

use gtk::prelude::*;

const APP_ID: &str = "id.snapshotmanager.App";

fn main() -> gtk::glib::ExitCode {
    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_activate(ui::build);
    app.run()
}
