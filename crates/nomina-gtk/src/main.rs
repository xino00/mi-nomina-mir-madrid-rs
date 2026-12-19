mod helpers;
mod monthly_panel;
mod profile_panel;
mod receipt_panel;
mod window;

use gtk4::prelude::*;
use libadwaita as adw;

const APP_ID: &str = "io.github.xino00.MiNominaMirMadrid";
const STYLE_CSS: &str = include_str!("../../../assets/style.css");

fn main() -> gtk4::glib::ExitCode {
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .build();

    app.connect_startup(|_| {
        if let Some(display) = gtk4::gdk::Display::default() {
            let provider = gtk4::CssProvider::new();
            provider.load_from_string(STYLE_CSS);
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });

    app.connect_activate(window::build_window);
    app.run()
}
