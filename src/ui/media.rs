//! Expanded media page: artwork, title/artist, transport controls, volume.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use super::icon_button;
use crate::mpris::{Action, MediaClient, PlayerState};
use crate::volume;

/// Shared handle to the MPRIS client and the player currently shown.
#[derive(Default)]
pub struct MediaHandle {
    pub client: RefCell<Option<MediaClient>>,
    pub current: RefCell<Option<PlayerState>>,
}

impl MediaHandle {
    pub fn send(self: &Rc<Self>, action: Action) {
        let client = self.client.borrow().clone();
        let bus = self.current.borrow().as_ref().map(|s| s.bus_name.clone());
        let (Some(client), Some(bus)) = (client, bus) else { return };
        glib::spawn_future_local(async move {
            if let Err(e) = client.control(&bus, action).await {
                eprintln!("[iris] MPRIS {action:?} failed: {e}");
            }
        });
    }
}

/// Loads album art from an MPRIS `mpris:artUrl` (file:// or, with gvfs,
/// http(s)://) and caches the last result so it is only fetched once.
#[derive(Default)]
pub struct ArtCache {
    url: RefCell<Option<String>>,
    texture: RefCell<Option<gdk::Texture>>,
}

impl ArtCache {
    pub fn load(self: &Rc<Self>, url: Option<&str>, apply: impl Fn(Option<&gdk::Texture>) + 'static) {
        if self.url.borrow().as_deref() == url {
            apply(self.texture.borrow().as_ref());
            return;
        }
        self.url.replace(url.map(str::to_owned));
        self.texture.replace(None);
        apply(None);

        let Some(url) = url else { return };
        let file = gio::File::for_uri(url);
        let this = self.clone();
        let url = url.to_owned();
        glib::spawn_future_local(async move {
            let Ok((bytes, _)) = file.load_bytes_future().await else { return };
            let Ok(texture) = gdk::Texture::from_bytes(&bytes) else { return };
            // Ignore if the track changed while loading.
            if this.url.borrow().as_deref() == Some(url.as_str()) {
                this.texture.replace(Some(texture.clone()));
                apply(Some(&texture));
            }
        });
    }
}

pub fn set_art(image: &gtk::Image, texture: Option<&gdk::Texture>) {
    match texture {
        Some(t) => image.set_paintable(Some(t)),
        None => image.set_icon_name(Some("iris-music-symbolic")),
    }
}

pub struct MediaView {
    pub widget: gtk::Box,
    art: gtk::Image,
    art_cache: Rc<ArtCache>,
    title: gtk::Label,
    artist: gtk::Label,
    controls: gtk::Box,
    play: gtk::Button,
    volume_row: gtk::Box,
    volume_scale: gtk::Scale,
    mute: gtk::Button,
    syncing_volume: Cell<bool>,
    last_user_volume: Cell<Option<Instant>>,
}

impl MediaView {
    pub fn new(handle: Rc<MediaHandle>) -> Rc<Self> {
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .margin_top(6)
            .build();

        // Artwork + text
        let header = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(14)
            .build();
        let art = gtk::Image::builder().pixel_size(64).build();
        art.add_css_class("media-art");
        set_art(&art, None);

        let text = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .spacing(2)
            .hexpand(true)
            .build();
        let title = gtk::Label::builder()
            .label("Nada sonando")
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(26)
            .build();
        title.add_css_class("media-title");
        let artist = gtk::Label::builder()
            .label("Abre un reproductor para controlarlo aquí")
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(30)
            .build();
        artist.add_css_class("media-artist");
        text.append(&title);
        text.append(&artist);
        header.append(&art);
        header.append(&text);

        // Transport controls
        let controls = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .halign(gtk::Align::Center)
            .spacing(18)
            .build();
        let prev = icon_button("media-skip-backward-symbolic", "Anterior");
        let play = icon_button("media-playback-start-symbolic", "Reproducir/Pausa");
        let next = icon_button("media-skip-forward-symbolic", "Siguiente");
        for b in [&prev, &next] {
            b.add_css_class("media-control-button");
        }
        play.add_css_class("media-control-button");
        play.add_css_class("media-play-button");
        controls.append(&prev);
        controls.append(&play);
        controls.append(&next);

        // Volume
        let volume_row = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(8)
            .visible(false)
            .build();
        let mute = icon_button("audio-volume-high-symbolic", "Silenciar");
        mute.add_css_class("volume-button");
        let volume_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
        volume_scale.set_hexpand(true);
        volume_scale.set_draw_value(false);
        volume_scale.add_css_class("volume-scale");
        volume_row.append(&mute);
        volume_row.append(&volume_scale);

        widget.append(&header);
        widget.append(&controls);
        widget.append(&volume_row);

        let view = Rc::new(MediaView {
            widget,
            art,
            art_cache: Rc::default(),
            title,
            artist,
            controls,
            play,
            volume_row,
            volume_scale,
            mute,
            syncing_volume: Cell::new(false),
            last_user_volume: Cell::new(None),
        });

        prev.connect_clicked({
            let handle = handle.clone();
            move |_| handle.send(Action::Previous)
        });
        next.connect_clicked({
            let handle = handle.clone();
            move |_| handle.send(Action::Next)
        });
        view.play.connect_clicked({
            let handle = handle.clone();
            let view = Rc::downgrade(&view);
            move |_| {
                handle.send(Action::PlayPause);
                // Optimistic update; the next poll confirms it.
                if let (Some(view), Some(state)) = (view.upgrade(), handle.current.borrow_mut().as_mut()) {
                    state.status = if state.is_playing() {
                        crate::mpris::Status::Paused
                    } else {
                        crate::mpris::Status::Playing
                    };
                    view.set_play_icon(state.is_playing());
                }
            }
        });

        view.connect_volume();
        view.poll_volume();
        view
    }

    fn set_play_icon(&self, playing: bool) {
        self.play.set_icon_name(if playing {
            "media-playback-pause-symbolic"
        } else {
            "media-playback-start-symbolic"
        });
    }

    pub fn update(&self, state: Option<&PlayerState>) {
        match state {
            Some(s) => {
                self.title
                    .set_label(s.title.as_deref().unwrap_or("Título desconocido"));
                self.artist
                    .set_label(s.artist.as_deref().unwrap_or("Artista desconocido"));
                self.set_play_icon(s.is_playing());
                self.controls.set_sensitive(true);
            }
            None => {
                self.title.set_label("Nada sonando");
                self.artist.set_label("Abre un reproductor para controlarlo aquí");
                self.set_play_icon(false);
                self.controls.set_sensitive(false);
            }
        }
        let art = self.art.clone();
        self.art_cache
            .load(state.and_then(|s| s.art_url.as_deref()), move |t| set_art(&art, t));
    }

    // ------------------------------------------------------------- Volume

    fn connect_volume(self: &Rc<Self>) {
        // Only the latest requested value is applied; while one `set` is
        // running further changes are coalesced.
        let pending: Rc<Cell<Option<u32>>> = Rc::default();
        let busy = Rc::new(Cell::new(false));

        let weak = Rc::downgrade(self);
        self.volume_scale.connect_value_changed(move |scale| {
            let Some(view) = weak.upgrade() else { return };
            if view.syncing_volume.get() {
                return;
            }
            view.last_user_volume.set(Some(Instant::now()));
            view.set_volume_icon(scale.value() as u32, false);
            pending.set(Some(scale.value().round() as u32));
            if busy.get() {
                return;
            }
            busy.set(true);
            let pending = pending.clone();
            let busy = busy.clone();
            glib::spawn_future_local(async move {
                while let Some(value) = pending.take() {
                    let _ = gio::spawn_blocking(move || volume::set(value)).await;
                }
                busy.set(false);
            });
        });

        let weak = Rc::downgrade(self);
        self.mute.connect_clicked(move |_| {
            let weak = weak.clone();
            glib::spawn_future_local(async move {
                let _ = gio::spawn_blocking(volume::toggle_mute).await;
                if let Some(view) = weak.upgrade() {
                    view.refresh_volume().await;
                }
            });
        });
    }

    fn set_volume_icon(&self, percent: u32, muted: bool) {
        let icon = match (muted, percent) {
            (true, _) | (_, 0) => "audio-volume-muted-symbolic",
            (_, 1..=33) => "audio-volume-low-symbolic",
            (_, 34..=66) => "audio-volume-medium-symbolic",
            _ => "audio-volume-high-symbolic",
        };
        self.mute.set_icon_name(icon);
        self.mute
            .set_tooltip_text(Some(if muted { "Activar sonido" } else { "Silenciar" }));
    }

    pub async fn refresh_volume(&self) {
        let Ok(vol) = gio::spawn_blocking(volume::get).await else { return };
        let Some(vol) = vol else {
            self.volume_row.set_visible(false);
            return;
        };
        self.volume_row.set_visible(true);
        // Don't fight the user while they are dragging the slider.
        let recently_touched = self
            .last_user_volume
            .get()
            .is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        if !recently_touched {
            self.syncing_volume.set(true);
            self.volume_scale.set_value(vol.percent.min(100) as f64);
            self.syncing_volume.set(false);
        }
        self.set_volume_icon(vol.percent, vol.muted);
    }

    fn poll_volume(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            loop {
                let Some(view) = weak.upgrade() else { break };
                // Only poll while the page is actually on screen.
                if view.widget.is_mapped() || !view.volume_row.is_visible() {
                    view.refresh_volume().await;
                }
                drop(view);
                glib::timeout_future(Duration::from_secs(2)).await;
            }
        });
    }
}

/// Changes the system volume in 5% steps (used by scrolling on the pill).
pub fn step_volume(up: bool) {
    glib::spawn_future_local(async move {
        let _ = gio::spawn_blocking(move || volume::step(if up { 5 } else { -5 })).await;
    });
}
