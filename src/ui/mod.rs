pub mod basket;
pub mod compact;
pub mod island;
pub mod media;
pub mod tasks;

use gtk4 as gtk;
use gtk::prelude::*;

pub fn apply_styles() {
    let Some(display) = gtk::gdk::Display::default() else {
        eprintln!("[iris] no display available; styles not loaded");
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("style.css"));
    // Brand icons (iris-*-symbolic) bundled in the binary's resources.
    gtk::IconTheme::for_display(&display).add_resource_path("/io/github/galaxy3p1c/Iris/icons");
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Small helper: a flat button with a symbolic icon and a tooltip.
pub fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    button.set_tooltip_text(Some(tooltip));
    button.add_css_class("flat");
    button.set_valign(gtk::Align::Center);
    button
}
