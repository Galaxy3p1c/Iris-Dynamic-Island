//! Assembles the island: the compact pill and the expandable panel.

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk4 as gtk;
use gtk::{gdk, glib};

use super::basket::BasketView;
use super::compact::CompactView;
use super::media::{step_volume, MediaHandle, MediaView};
use super::tasks::TasksView;
use crate::mpris::MediaClient;
use crate::overlay;
use crate::storage::Storage;

pub struct Island {
    pub window: adw::ApplicationWindow,
    revealer: gtk::Revealer,
    stack: gtk::Stack,
    // The views hold the state behind their widgets' callbacks (which only
    // keep weak references), so the island must own them.
    _compact: Rc<CompactView>,
    _media: Rc<MediaView>,
    _tasks: Rc<TasksView>,
    _basket: Rc<BasketView>,
}

impl Island {
    pub fn toggle(&self) {
        self.set_expanded(!self.revealer.reveals_child());
    }

    pub fn set_expanded(&self, expanded: bool) {
        if expanded {
            // The panel is hidden while collapsed so that it does not keep
            // the window as wide as the expanded island.
            self.revealer.set_visible(true);
            self.window.add_css_class("expanded");
        }
        self.revealer.set_reveal_child(expanded);
    }

    pub fn show_page(&self, name: &str) {
        self.stack.set_visible_child_name(name);
        self.set_expanded(true);
    }
}

fn open_storage() -> Rc<Storage> {
    match Storage::new() {
        Ok(s) => Rc::new(s),
        Err(e) => {
            eprintln!("[island] could not open storage ({e}); using a temporary one");
            let tmp = std::env::temp_dir().join("dynamic-island");
            Rc::new(
                Storage::open_at(Path::new(":memory:"), &tmp.join("basket"))
                    .expect("in-memory storage"),
            )
        }
    }
}

pub fn build(app: &adw::Application) -> Rc<Island> {
    let storage = open_storage();

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Dynamic Island")
        .build();
    window.add_css_class("island-window");

    super::apply_styles();
    overlay::setup_overlay(&window);
    follow_color_scheme(&window);

    // --- Views
    let media_handle = Rc::new(MediaHandle::default());
    let compact = CompactView::new();
    let media = MediaView::new(media_handle.clone());
    let tasks = TasksView::new(storage.clone());
    let basket = BasketView::new(storage.clone());

    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::SlideLeftRight)
        .transition_duration(220)
        .vhomogeneous(false)
        .interpolate_size(true)
        .build();
    stack
        .add_titled(&media.widget, Some("media"), "Media")
        .set_icon_name("audio-x-generic-symbolic");
    stack
        .add_titled(&tasks.widget, Some("tasks"), "Tasks")
        .set_icon_name("object-select-symbolic");
    stack
        .add_titled(&basket.widget, Some("basket"), "Basket")
        .set_icon_name("folder-symbolic");

    let switcher = gtk::StackSwitcher::builder()
        .stack(&stack)
        .halign(gtk::Align::Center)
        .build();
    switcher.add_css_class("island-switcher");

    let panel = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .width_request(380)
        .build();
    panel.add_css_class("island-expanded");
    panel.append(&switcher);
    panel.append(&stack);

    let revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .transition_duration(250)
        .child(&panel)
        .visible(false)
        .build();

    let root = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Start)
        .spacing(8)
        .build();
    root.append(&compact.widget);
    root.append(&revealer);
    window.set_content(Some(&root));

    let island = Rc::new(Island {
        window: window.clone(),
        revealer: revealer.clone(),
        stack: stack.clone(),
        _compact: compact.clone(),
        _media: media.clone(),
        _tasks: tasks.clone(),
        _basket: basket.clone(),
    });

    // After collapsing, let the window shrink back to the pill.
    revealer.connect_child_revealed_notify({
        let window = window.downgrade();
        move |rev| {
            if let Some(window) = window.upgrade() {
                if !rev.is_child_revealed() && !rev.reveals_child() {
                    rev.set_visible(false);
                    window.remove_css_class("expanded");
                    window.set_default_size(-1, -1);
                    window.queue_resize();
                }
            }
        }
    });

    // --- Interaction

    let click = gtk::GestureClick::new();
    click.connect_released({
        let island = Rc::downgrade(&island);
        move |_, _, _, _| {
            if let Some(island) = island.upgrade() {
                island.toggle();
            }
        }
    });
    compact.widget.add_controller(click);

    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    scroll.connect_scroll(|_, _, dy| {
        if dy != 0.0 {
            step_volume(dy < 0.0);
        }
        glib::Propagation::Stop
    });
    compact.widget.add_controller(scroll);

    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed({
        let island = Rc::downgrade(&island);
        move |_, key, _, _| {
            if key == gdk::Key::Escape {
                if let Some(island) = island.upgrade() {
                    island.set_expanded(false);
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
    });
    window.add_controller(keys);

    // Dropping files anywhere on the island stashes them in the basket.
    let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    drop.connect_enter({
        let island = Rc::downgrade(&island);
        move |_, _, _| {
            if let Some(island) = island.upgrade() {
                island.show_page("basket");
            }
            gdk::DragAction::COPY
        }
    });
    drop.connect_drop({
        let basket = basket.clone();
        move |_, value, _, _| {
            let Ok(list) = value.get::<gdk::FileList>() else { return false };
            let paths: Vec<_> = list.files().iter().filter_map(|f| f.path()).collect();
            basket.add_paths(&paths);
            !paths.is_empty()
        }
    });
    root.add_controller(drop);

    // --- Live updates (media + clock + pending task count)
    let pending = {
        let storage = storage.clone();
        move || storage.pending_count().unwrap_or(0)
    };
    glib::spawn_future_local({
        let compact = compact.clone();
        let media = media.clone();
        let handle = media_handle.clone();
        async move {
            loop {
                if handle.client.borrow().is_none() {
                    match MediaClient::new().await {
                        Ok(c) => {
                            handle.client.replace(Some(c));
                        }
                        Err(e) => eprintln!("[island] D-Bus session bus unavailable: {e}"),
                    }
                }
                let client = handle.client.borrow().clone();
                let state = match client {
                    Some(c) => c.current().await.unwrap_or_else(|e| {
                        eprintln!("[island] MPRIS query failed: {e}");
                        None
                    }),
                    None => None,
                };
                if *handle.current.borrow() != state || state.is_none() {
                    media.update(state.as_ref());
                }
                compact.update(state.as_ref(), pending());
                handle.current.replace(state);

                let delay = if handle.client.borrow().is_some() { 1 } else { 5 };
                glib::timeout_future(Duration::from_secs(delay)).await;
            }
        }
    });

    window.present();
    island
}

/// Adds a `light` class when the desktop prefers a light color scheme.
fn follow_color_scheme(window: &adw::ApplicationWindow) {
    let manager = adw::StyleManager::default();
    let apply = {
        let window = window.downgrade();
        move |m: &adw::StyleManager| {
            if let Some(w) = window.upgrade() {
                if m.is_dark() {
                    w.remove_css_class("light");
                } else {
                    w.add_css_class("light");
                }
            }
        }
    };
    apply(&manager);
    manager.connect_dark_notify(apply);
}
