//! The collapsed pill. Shows the current track while music plays, otherwise
//! the clock and the number of pending tasks.

use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::glib;

use super::media::{set_art, ArtCache};
use crate::mpris::PlayerState;

pub struct CompactView {
    pub widget: gtk::Box,
    mark: gtk::Image,
    art: gtk::Image,
    art_cache: Rc<ArtCache>,
    label: gtk::Label,
    status_icon: gtk::Image,
    badge: gtk::Label,
}

impl CompactView {
    pub fn new() -> Rc<Self> {
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .halign(gtk::Align::Center)
            .spacing(10)
            .build();
        widget.add_css_class("island-pill");
        widget.set_cursor_from_name(Some("pointer"));

        // The Iris mark, shown next to the clock when nothing is playing.
        let mark = gtk::Image::from_icon_name("iris-symbolic");
        mark.set_pixel_size(16);
        mark.add_css_class("pill-mark");

        let art = gtk::Image::builder().pixel_size(22).visible(false).build();
        art.add_css_class("pill-art");

        let label = gtk::Label::builder()
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(28)
            .build();
        label.add_css_class("island-pill-label");

        let status_icon = gtk::Image::builder().pixel_size(14).visible(false).build();
        status_icon.add_css_class("pill-status");

        let badge = gtk::Label::builder().visible(false).build();
        badge.add_css_class("pill-badge");

        widget.append(&mark);
        widget.append(&art);
        widget.append(&label);
        widget.append(&status_icon);
        widget.append(&badge);

        let view = Rc::new(CompactView {
            widget,
            mark,
            art,
            art_cache: Rc::default(),
            label,
            status_icon,
            badge,
        });
        view.update(None, 0);
        view
    }

    pub fn update(&self, media: Option<&PlayerState>, pending_tasks: i64) {
        let media = media.filter(|m| m.title.is_some());
        match media {
            Some(m) => {
                let text = match (&m.title, &m.artist) {
                    (Some(t), Some(a)) => format!("{t} — {a}"),
                    (Some(t), None) => t.clone(),
                    _ => String::new(),
                };
                self.label.set_label(&text);
                self.status_icon.set_icon_name(Some(if m.is_playing() {
                    "media-playback-start-symbolic"
                } else {
                    "media-playback-pause-symbolic"
                }));
                self.status_icon.set_visible(true);
                if m.is_playing() {
                    self.status_icon.remove_css_class("paused");
                } else {
                    self.status_icon.add_css_class("paused");
                }
                self.widget.add_css_class("has-media");
                self.art.set_visible(true);
                self.mark.set_visible(false);
            }
            None => {
                let time = glib::DateTime::now_local()
                    .and_then(|d| d.format("%H:%M"))
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                self.label.set_label(&time);
                self.status_icon.set_visible(false);
                self.widget.remove_css_class("has-media");
                self.art.set_visible(false);
                self.mark.set_visible(true);
            }
        }

        let art = self.art.clone();
        self.art_cache
            .load(media.and_then(|m| m.art_url.as_deref()), move |t| set_art(&art, t));

        self.badge.set_visible(pending_tasks > 0);
        self.badge.set_label(&format!("✓ {pending_tasks}"));
        self.badge.set_tooltip_text(Some(&format!("{pending_tasks} tarea(s) pendiente(s)")));
    }
}
