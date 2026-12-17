//! Turns the GTK window into a floating overlay at the top-center of the
//! screen.
//!
//! - Wayland with `wlr-layer-shell` (Sway, Hyprland, KDE Plasma, river,
//!   niri, …): a layer surface on the overlay layer, anchored to the top.
//! - X11: an undecorated window kept above others, on every workspace, out
//!   of the taskbar, and re-centered whenever its size changes.
//! - Anything else (e.g. GNOME on Wayland, which lacks layer-shell): a plain
//!   undecorated window; the compositor decides where it goes.

use adw::prelude::*;
use adw::ApplicationWindow;
use gtk4 as gtk;

pub const TOP_MARGIN: i32 = 8;

pub fn setup_overlay(window: &ApplicationWindow) {
    window.set_decorated(false);
    window.set_resizable(false);

    #[cfg(feature = "wayland")]
    {
        use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

        // Only probe layer-shell on Wayland: on X11 the check itself logs a
        // GTK critical.
        let is_wayland = gtk::gdk::Display::default()
            .is_some_and(|d| d.type_().name() == "GdkWaylandDisplay");
        if is_wayland && gtk4_layer_shell::is_supported() {
            window.init_layer_shell();
            window.set_namespace("dynamic-island");
            window.set_layer(Layer::Overlay);
            // Anchored only to the top edge: the compositor centers the
            // surface horizontally and sizes it to its content.
            window.set_anchor(Edge::Top, true);
            window.set_margin(Edge::Top, TOP_MARGIN);
            window.set_exclusive_zone(-1);
            // OnDemand: the island receives keyboard input when clicked (so
            // the task entry works) without stealing focus on its own.
            window.set_keyboard_mode(KeyboardMode::OnDemand);
            eprintln!("[island] Wayland layer-shell overlay enabled");
            return;
        }
    }

    #[cfg(feature = "x11")]
    {
        let is_x11 = gtk::gdk::Display::default()
            .map(|d| d.is::<gdk4_x11::X11Display>())
            .unwrap_or(false);
        if is_x11 {
            x11::setup(window);
            eprintln!("[island] X11 overlay enabled");
            return;
        }
    }

    eprintln!(
        "[island] this compositor does not support wlr-layer-shell; \
         running as a regular window"
    );
}

#[cfg(feature = "x11")]
mod x11 {
    use super::*;
    use gdk4_x11::X11Surface;
    use std::cell::Cell;
    use std::rc::Rc;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, PropMode,
    };
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    const NET_WM_STATE_ADD: u32 = 1;

    pub fn setup(window: &ApplicationWindow) {
        window.connect_realize(|window| {
            if let Some(surface) = x11_surface(window) {
                surface.set_skip_taskbar_hint(true);
                surface.set_skip_pager_hint(true);
            }
        });

        window.connect_map(|window| {
            let Some(surface) = x11_surface(window) else { return };
            let xid = surface.xid() as u32;
            let Ok((conn, screen)) = RustConnection::connect(None) else {
                eprintln!("[island] could not open an X11 connection");
                return;
            };
            let conn = Rc::new(conn);
            let root = conn.setup().roots[screen].root;

            if let Err(e) = keep_above_and_sticky(&conn, root, xid) {
                eprintln!("[island] failed to set X11 window state: {e}");
            }

            // Re-center every time GTK resizes the surface (the island
            // grows and shrinks as it expands and collapses).
            let last = Rc::new(Cell::new((i32::MIN, i32::MIN)));
            let window_weak = window.downgrade();
            let gdk_surface: gtk::gdk::Surface = surface.upcast();
            let center = {
                let conn = conn.clone();
                move |surface: &gtk::gdk::Surface, width: i32| {
                    let Some(window) = window_weak.upgrade() else { return };
                    let display = WidgetExt::display(&window);
                    let Some(monitor) = display.monitor_at_surface(surface) else { return };
                    let geo = monitor.geometry();
                    let scale = surface.scale_factor();
                    let x = (geo.x() + (geo.width() - width) / 2) * scale;
                    let y = (geo.y() + TOP_MARGIN) * scale;
                    if last.get() == (x, y) {
                        return;
                    }
                    last.set((x, y));
                    let aux = ConfigureWindowAux::new().x(x).y(y);
                    let _ = conn.configure_window(xid, &aux);
                    let _ = conn.flush();
                }
            };
            center(&gdk_surface, gdk_surface.width());
            gdk_surface.connect_layout(move |s, w, _h| center(s, w));
        });
    }

    fn x11_surface(window: &ApplicationWindow) -> Option<X11Surface> {
        window.surface()?.downcast::<X11Surface>().ok()
    }

    fn keep_above_and_sticky(
        conn: &RustConnection,
        root: u32,
        xid: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let atom = |name: &str| -> Result<u32, Box<dyn std::error::Error>> {
            Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
        };
        let wm_state = atom("_NET_WM_STATE")?;
        let above = atom("_NET_WM_STATE_ABOVE")?;
        let sticky = atom("_NET_WM_STATE_STICKY")?;
        let desktop = atom("_NET_WM_DESKTOP")?;

        // EWMH: ask the window manager to change the state of a mapped window.
        for state in [above, sticky] {
            let event = ClientMessageEvent::new(32, xid, wm_state, [NET_WM_STATE_ADD, state, 0, 1, 0]);
            conn.send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )?;
        }
        // Show on every workspace.
        let all_desktops = ClientMessageEvent::new(32, xid, desktop, [0xFFFF_FFFF, 1, 0, 0, 0]);
        conn.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            all_desktops,
        )?;
        // Without a window manager nobody handles the messages above; set
        // the property directly as well so the hint is still visible.
        conn.change_property32(PropMode::REPLACE, xid, wm_state, AtomEnum::ATOM, &[above, sticky])?;
        conn.flush()?;
        Ok(())
    }
}
