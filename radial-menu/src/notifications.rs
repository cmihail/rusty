//! The count badge on the entry that opens rusty-de's notifications panel.

use std::path::Path;

/// Whether `exec` toggles rusty-de's notifications panel, by name or by path.
pub fn opens_notifications(exec: &str) -> bool {
    let mut words = exec.split_whitespace();
    let is_rusty_de = words
        .next()
        .is_some_and(|cmd| Path::new(cmd).file_name().is_some_and(|f| f == "rusty-de"));
    is_rusty_de && words.any(|w| w == "--toggle-notifications")
}

/// The badge text for `count` notifications, or None when there are none.
pub fn badge_text(count: u32) -> Option<String> {
    match count {
        0 => None,
        1..=9 => Some(count.to_string()),
        _ => Some("9+".into()),
    }
}
