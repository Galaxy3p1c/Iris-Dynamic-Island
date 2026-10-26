use zbus::{Connection, Result};
use zbus::fdo::{DBusProxy, Error as FdoError};
use zbus::zvariant::{Array, OwnedValue};
use std::collections::HashMap;

#[zbus::proxy(
    interface = "org.mpris.MediaPlayer2.Player",
    default_path = "/org/mpris/MediaPlayer2",
    assume_defaults = false,
)]
trait MprisPlayer {
    #[zbus(property)]
    fn metadata(&self) -> zbus::Result<HashMap<String, OwnedValue>>;

    fn PlayPause(&self) -> zbus::Result<()>;
    fn Next(&self) -> zbus::Result<()>;
    fn Previous(&self) -> zbus::Result<()>;
    fn Stop(&self) -> zbus::Result<()>;
    fn Play(&self) -> zbus::Result<()>;
}

pub struct MediaClient {
    conn: Connection,
}

impl MediaClient {
    pub async fn new() -> Result<Self> {
        let conn = Connection::session().await?;
        Ok(MediaClient { conn })
    }

    async fn find_active_player(&self) -> Result<Option<String>> {
        let dbus_proxy = DBusProxy::new(&self.conn).await?;
        let names = dbus_proxy.list_names().await?;

        let player = names
            .into_iter()
            .map(|n| n.to_string())
            .find(|n| n.starts_with("org.mpris.MediaPlayer2."));

        Ok(player)
    }

    pub async fn control_playback(&self, action: &str) -> Result<()> {
        let Some(player) = self.find_active_player().await? else {
            return Err(zbus::Error::FDO(Box::new(FdoError::Failed(
                "No active MPRIS player found".into()
            ))));
        };

        let proxy = MprisPlayerProxy::new(&self.conn, player).await?;

        match action {
            "PlayPause" => proxy.PlayPause().await?,
            "Next" => proxy.Next().await?,
            "Previous" => proxy.Previous().await?,
            "Stop" => proxy.Stop().await?,
            "Play" => proxy.Play().await?,
            _ => return Err(zbus::Error::FDO(Box::new(FdoError::Failed(
                format!("Unsupported action: {}", action)
            )))),
        };

        Ok(())
    }

    pub async fn get_current_metadata(&self) -> Result<(Option<String>, Option<String>)> {
        let Some(player) = self.find_active_player().await? else {
            return Ok((None, None));
        };

        let proxy = MprisPlayerProxy::new(&self.conn, player).await?;
        let metadata = proxy.metadata().await?;

        let title = metadata.get("xesam:title")
            .and_then(|v| v.downcast_ref::<String>().ok());

        let artist = metadata.get("xesam:artist").and_then(|v| {
            let array: Array<'static> = v.try_clone().ok()?.try_into().ok()?;
            Some(
                array.inner()
                    .iter()
                    .filter_map(|val| val.downcast_ref::<String>().ok())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        });

        Ok((title, artist))
    }
}
