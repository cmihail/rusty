//! Messages from the radial-menu Hyprland plugin, one per datagram:
//! `open <monitor> <x> <y>` with monitor-local logical coordinates, `close` when a button other
//! than left is pressed while the menu is open, and `hello` when the plugin loads.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Open { monitor: String, x: f64, y: f64 },
    Close,
    Hello,
}

pub fn parse(datagram: &[u8]) -> Option<Message> {
    let text = std::str::from_utf8(datagram).ok()?.trim_end_matches('\n');
    let mut parts = text.split(' ');
    match parts.next()? {
        "hello" => parts.next().is_none().then_some(Message::Hello),
        "close" => parts.next().is_none().then_some(Message::Close),
        "open" => {
            let monitor = parts.next()?.to_string();
            let x: f64 = parts.next()?.parse().ok()?;
            let y: f64 = parts.next()?.parse().ok()?;
            if parts.next().is_some() || monitor.is_empty() || !x.is_finite() || !y.is_finite() {
                return None;
            }
            Some(Message::Open { monitor, x, y })
        }
        _ => None,
    }
}

/// Must match the path the plugin sends to.
pub fn socket_path() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|d| !d.is_empty())
        .map(|d| PathBuf::from(d).join("rusty-radial-menu.sock"))
}
