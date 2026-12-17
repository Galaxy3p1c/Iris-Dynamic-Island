//! Minimal MPRIS client over the D-Bus session bus.
//!
//! A single [`MediaClient`] keeps one session-bus connection open and is
//! polled by the UI. When several players are running, the one that is
//! currently playing wins, then a paused one, then any other.

use std::collections::HashMap;

use zbus::fdo::DBusProxy;
use zbus::zvariant::OwnedValue;
use zbus::{CacheProperties, Connection, Result};

const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";

#[zbus::proxy(
    interface = "org.mpris.MediaPlayer2.Player",
    default_path = "/org/mpris/MediaPlayer2",
    assume_defaults = false
)]
trait Player {
    #[zbus(property)]
    fn metadata(&self) -> zbus::Result<HashMap<String, OwnedValue>>;

    #[zbus(property)]
    fn playback_status(&self) -> zbus::Result<String>;

    fn play_pause(&self) -> zbus::Result<()>;
    fn next(&self) -> zbus::Result<()>;
    fn previous(&self) -> zbus::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    PlayPause,
    Next,
    Previous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Playing,
    Paused,
    Stopped,
}

impl Status {
    fn parse(s: &str) -> Self {
        match s {
            "Playing" => Status::Playing,
            "Paused" => Status::Paused,
            _ => Status::Stopped,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerState {
    pub bus_name: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub art_url: Option<String>,
    pub status: Status,
}

impl PlayerState {
    pub fn is_playing(&self) -> bool {
        self.status == Status::Playing
    }
}

#[derive(Clone)]
pub struct MediaClient {
    conn: Connection,
}

impl MediaClient {
    pub async fn new() -> Result<Self> {
        Ok(MediaClient {
            conn: Connection::session().await?,
        })
    }

    async fn player_names(&self) -> Result<Vec<String>> {
        let dbus = DBusProxy::new(&self.conn).await?;
        Ok(dbus
            .list_names()
            .await?
            .into_iter()
            .map(|n| n.to_string())
            .filter(|n| n.starts_with(MPRIS_PREFIX))
            // playerctld just mirrors other players; skip it to avoid duplicates.
            .filter(|n| n != "org.mpris.MediaPlayer2.playerctld")
            .collect())
    }

    async fn proxy(&self, bus_name: &str) -> Result<PlayerProxy<'static>> {
        PlayerProxy::builder(&self.conn)
            .destination(bus_name.to_owned())?
            .cache_properties(CacheProperties::No)
            .build()
            .await
    }

    async fn read_player(&self, bus_name: &str) -> Result<PlayerState> {
        let proxy = self.proxy(bus_name).await?;
        let status = proxy
            .playback_status()
            .await
            .map(|s| Status::parse(&s))
            .unwrap_or(Status::Stopped);
        let metadata = proxy.metadata().await.unwrap_or_default();

        Ok(PlayerState {
            bus_name: bus_name.to_owned(),
            title: string_entry(&metadata, "xesam:title"),
            artist: artist_entry(&metadata),
            art_url: string_entry(&metadata, "mpris:artUrl"),
            status,
        })
    }

    /// Returns the most relevant player, if any is running.
    pub async fn current(&self) -> Result<Option<PlayerState>> {
        let mut best: Option<PlayerState> = None;
        for name in self.player_names().await? {
            let Ok(state) = self.read_player(&name).await else {
                continue;
            };
            if best.as_ref().is_none_or(|b| state.status < b.status) {
                best = Some(state);
            }
        }
        Ok(best)
    }

    pub async fn control(&self, bus_name: &str, action: Action) -> Result<()> {
        let proxy = self.proxy(bus_name).await?;
        match action {
            Action::PlayPause => proxy.play_pause().await,
            Action::Next => proxy.next().await,
            Action::Previous => proxy.previous().await,
        }
    }
}

fn string_entry(metadata: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    let value = metadata.get(key)?;
    let s = value.downcast_ref::<String>().ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn artist_entry(metadata: &HashMap<String, OwnedValue>) -> Option<String> {
    let value = metadata.get("xesam:artist")?;
    // The spec says `as`, but some players send a plain string.
    if let Ok(s) = value.downcast_ref::<String>() {
        return (!s.trim().is_empty()).then(|| s.trim().to_owned());
    }
    let list: Vec<String> = value.try_clone().ok()?.try_into().ok()?;
    let joined = list
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    (!joined.is_empty()).then_some(joined)
}
