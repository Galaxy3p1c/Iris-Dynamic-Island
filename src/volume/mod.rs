//! System output volume through `wpctl` (PipeWire/WirePlumber) with a
//! fallback to `pactl` (PulseAudio or pipewire-pulse).
//!
//! These calls block on a child process: run them off the GTK main thread
//! (for example with `gio::spawn_blocking`).

use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volume {
    /// 0–100 (may exceed 100 if the user boosted it elsewhere).
    pub percent: u32,
    pub muted: bool,
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Parses `wpctl get-volume` output, e.g. `Volume: 0.45 [MUTED]`.
fn parse_wpctl(out: &str) -> Option<Volume> {
    let rest = out.trim().strip_prefix("Volume:")?.trim();
    let number = rest.split_whitespace().next()?;
    let value: f64 = number.parse().ok()?;
    Some(Volume {
        percent: (value * 100.0).round().max(0.0) as u32,
        muted: rest.contains("[MUTED]"),
    })
}

/// Extracts the first `NN%` from `pactl get-sink-volume` output.
fn parse_pactl_volume(out: &str) -> Option<u32> {
    out.split_whitespace()
        .find_map(|tok| tok.strip_suffix('%')?.parse().ok())
}

pub fn get() -> Option<Volume> {
    if let Some(v) = run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).and_then(|o| parse_wpctl(&o)) {
        return Some(v);
    }
    let percent = parse_pactl_volume(&run("pactl", &["get-sink-volume", "@DEFAULT_SINK@"])?)?;
    let muted = run("pactl", &["get-sink-mute", "@DEFAULT_SINK@"])
        .map(|o| o.contains("yes"))
        .unwrap_or(false);
    Some(Volume { percent, muted })
}

/// Sets the absolute volume, clamped to 0–100.
pub fn set(percent: u32) -> bool {
    let percent = percent.min(100);
    let frac = format!("{:.2}", percent as f64 / 100.0);
    run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &frac]).is_some()
        || run("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &format!("{percent}%")]).is_some()
}

/// Changes the volume by `delta` percentage points, never above 100%.
pub fn step(delta: i32) -> bool {
    let current = get().map(|v| v.percent as i32).unwrap_or(50);
    set((current + delta).clamp(0, 100) as u32)
}

pub fn toggle_mute() -> bool {
    run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]).is_some()
        || run("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "toggle"]).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wpctl() {
        assert_eq!(
            parse_wpctl("Volume: 0.45\n"),
            Some(Volume { percent: 45, muted: false })
        );
        assert_eq!(
            parse_wpctl("Volume: 1.00 [MUTED]\n"),
            Some(Volume { percent: 100, muted: true })
        );
        assert_eq!(parse_wpctl("garbage"), None);
    }

    #[test]
    fn parses_pactl() {
        let out = "Volume: front-left: 29491 /  45% / -20.81 dB,   front-right: 29491 /  45% / -20.81 dB\n";
        assert_eq!(parse_pactl_volume(out), Some(45));
    }
}
