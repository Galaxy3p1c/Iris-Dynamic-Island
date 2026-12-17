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

/// Declares a visible part of the island: `widget` drawn as a rounded
/// rectangle of `radius` (clamped to half its height, so a large value
/// means a pill), optionally clipped to `clip`'s bounds (e.g. a revealer
/// mid-animation).
///
/// On X11 without a compositor, transparency is not available and the
/// window's transparent margins would show up as a black rectangle; there
/// the window is cut to the union of these shapes (XShape) instead.
#[allow(unused_variables)]
pub fn add_shape(widget: &impl IsA<gtk::Widget>, clip: Option<&gtk::Widget>, radius: f32) {
    #[cfg(feature = "x11")]
    x11::SHAPES.with(|s| {
        s.borrow_mut().push(x11::ShapePart {
            widget: widget.upcast_ref::<gtk::Widget>().downgrade(),
            clip: clip.map(|c| c.downgrade()),
            radius,
        })
    });
}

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
            window.set_namespace("iris");
            window.set_layer(Layer::Overlay);
            // Anchored only to the top edge: the compositor centers the
            // surface horizontally and sizes it to its content.
            window.set_anchor(Edge::Top, true);
            window.set_margin(Edge::Top, TOP_MARGIN);
            window.set_exclusive_zone(-1);
            // OnDemand: the island receives keyboard input when clicked (so
            // the task entry works) without stealing focus on its own.
            window.set_keyboard_mode(KeyboardMode::OnDemand);
            eprintln!("[iris] Wayland layer-shell overlay enabled");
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
            eprintln!("[iris] X11 overlay enabled");
            return;
        }
    }

    eprintln!(
        "[iris] this compositor does not support wlr-layer-shell; \
         running as a regular window"
    );
}

#[cfg(feature = "x11")]
mod x11 {
    use super::*;
    use gdk4_x11::X11Surface;
    use std::cell::Cell;
    use std::rc::Rc;
    use x11rb::connection::{Connection, RequestConnection};
    use x11rb::protocol::xproto::{
        AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, PropMode,
    };
    use std::cell::RefCell;
    use x11rb::protocol::shape::{self, ConnectionExt as _};
    use x11rb::protocol::xproto::{ClipOrdering, Rectangle};
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    const NET_WM_STATE_ADD: u32 = 1;

    pub struct ShapePart {
        pub widget: gtk::glib::WeakRef<gtk::Widget>,
        pub clip: Option<gtk::glib::WeakRef<gtk::Widget>>,
        pub radius: f32,
    }

    thread_local! {
        pub static SHAPES: RefCell<Vec<ShapePart>> = const { RefCell::new(Vec::new()) };
    }

    /// Bounds of `w` in `window`'s surface coordinates.
    fn bounds_in_surface(w: &gtk::Widget, window: &ApplicationWindow) -> Option<gtk::graphene::Rect> {
        let b = w.compute_bounds(window)?;
        let (ox, oy) = window.surface_transform();
        Some(gtk::graphene::Rect::new(b.x() + ox as f32, b.y() + oy as f32, b.width(), b.height()))
    }

    /// The window shape: every registered part as a rounded rectangle,
    /// approximated by one X rectangle per run of rows with equal insets.
    fn shape_rects(window: &ApplicationWindow, scale: f32) -> Vec<Rectangle> {
        let mut out = Vec::new();
        SHAPES.with(|parts| {
            for part in parts.borrow().iter() {
                let Some(w) = part.widget.upgrade() else { continue };
                if !w.is_drawable() {
                    continue;
                }
                let Some(mut r) = bounds_in_surface(&w, window) else { continue };
                if let Some(clip) = part.clip.as_ref().and_then(|c| c.upgrade()) {
                    let Some(c) = bounds_in_surface(&clip, window) else { continue };
                    match r.intersection(&c) {
                        Some(i) => r = i,
                        None => continue,
                    }
                }
                let x = (r.x() * scale).round() as i32;
                let y = (r.y() * scale).round() as i32;
                let w = (r.width() * scale).round() as i32;
                let h = (r.height() * scale).round() as i32;
                if w <= 0 || h <= 0 {
                    continue;
                }
                let rad = (part.radius * scale).min(w as f32 / 2.0).min(h as f32 / 2.0);
                let inset = |row: i32| -> i32 {
                    let d = if (row as f32) < rad {
                        rad - row as f32 - 0.5
                    } else if (row as f32) >= h as f32 - rad {
                        row as f32 + 0.5 - (h as f32 - rad)
                    } else {
                        return 0;
                    };
                    (rad - (rad * rad - d * d).max(0.0).sqrt()).round() as i32
                };
                let mut row = 0;
                while row < h {
                    let dx = inset(row);
                    let mut end = row + 1;
                    while end < h && inset(end) == dx {
                        end += 1;
                    }
                    if w - 2 * dx > 0 {
                        out.push(Rectangle {
                            x: (x + dx) as i16,
                            y: (y + row) as i16,
                            width: (w - 2 * dx) as u16,
                            height: (end - row) as u16,
                        });
                    }
                    row = end;
                }
            }
        });
        out
    }

    /// Keeps the window cut to the island's silhouette while the display is
    /// not composited; restores the full rectangle when it is.
    fn track_shape(window: &ApplicationWindow, surface: &gtk::gdk::Surface, conn: Rc<RustConnection>, xid: u32) {
        if conn.extension_information(shape::X11_EXTENSION_NAME).ok().flatten().is_none() {
            return;
        }
        let clock = surface.frame_clock();
        let last: RefCell<Option<Vec<(i16, i16, u16, u16)>>> = RefCell::new(None);
        let window_weak = window.downgrade();
        let surface_weak = surface.downgrade();
        clock.connect_after_paint(move |_| {
            let (Some(window), Some(surface)) = (window_weak.upgrade(), surface_weak.upgrade()) else {
                return;
            };
            let composited = WidgetExt::display(&window).is_composited();
            if composited {
                window.remove_css_class("no-compositor");
                if last.borrow_mut().take().is_some() {
                    let _ = conn.shape_mask(shape::SO::SET, shape::SK::BOUNDING, xid, 0, 0, x11rb::NONE);
                    let _ = conn.flush();
                }
                return;
            }
            window.add_css_class("no-compositor");
            let rects = shape_rects(&window, surface.scale_factor() as f32);
            let key: Vec<_> = rects.iter().map(|r| (r.x, r.y, r.width, r.height)).collect();
            if rects.is_empty() || last.borrow().as_ref() == Some(&key) {
                return;
            }
            let _ = conn.shape_rectangles(
                shape::SO::SET,
                shape::SK::BOUNDING,
                ClipOrdering::UNSORTED,
                xid,
                0,
                0,
                &rects,
            );
            let _ = conn.flush();
            last.replace(Some(key));
        });
    }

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
                eprintln!("[iris] could not open an X11 connection");
                return;
            };
            let conn = Rc::new(conn);
            let root = conn.setup().roots[screen].root;

            if let Err(e) = keep_above_and_sticky(&conn, root, xid) {
                eprintln!("[iris] failed to set X11 window state: {e}");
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
            track_shape(window, &gdk_surface, conn.clone(), xid);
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
