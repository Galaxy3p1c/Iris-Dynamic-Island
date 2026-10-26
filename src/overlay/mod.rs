use gtk4::prelude::*;
use adw::ApplicationWindow;

#[cfg(feature = "wayland")]
use gtk4_layer_shell::{LayerShell, Layer, Edge, KeyboardMode};

pub fn setup_overlay(window: &ApplicationWindow) {
    window.set_decorated(false);
    window.set_resizable(false);
    // Always-on-top hints are not exposed in gtk4-rs; configure below via CSS
    // and, on X11, the window manager.

    #[cfg(feature = "wayland")]
    {
        if gtk4_layer_shell::LayerShell::is_supported() {
            window.init_layer_shell();
            window.set_layer(Layer::Overlay);
            // Anchor only to the top so the surface sizes to its content and
            // centers horizontally. This avoids capturing input across the full
            // screen width when the island is collapsed.
            window.set_anchor(Edge::Top, true);
            window.set_anchor(Edge::Left, false);
            window.set_anchor(Edge::Right, false);
            window.set_margin(Edge::Top, 10);
            window.set_exclusive_zone(-1);
            window.set_keyboard_mode(KeyboardMode::None);
            println!("Dynamic Island configured as Wayland layer-shell overlay.");
            return;
        }
    }

    configure_x11_overlay(window);
}

fn configure_x11_overlay(window: &ApplicationWindow) {
    window.set_default_size(360, 60);
    println!("Dynamic Island configured with X11 fallback.");
}
