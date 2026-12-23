//! The mouse chords the radial-menu Hyprland plugin listens for.

use crate::config::Config;

pub const BUTTON_CHOICES: [(&str, [u32; 2]); 2] = [
    ("Right + Middle", [273, 274]),
    ("Left + Middle", [272, 274]),
];

/// The first choice that does not open the menu, as its label and buttons.
pub fn other_chord(menu: [u32; 2]) -> (&'static str, [u32; 2]) {
    let [a, b] = menu;
    let [first, second] = BUTTON_CHOICES;
    if first.1 == [a, b] || first.1 == [b, a] {
        second
    } else {
        first
    }
}

/// The Lua call that gives the plugin its chords and window.
pub fn set_trigger_call(config: &Config) -> String {
    let [a, b] = config.trigger_buttons;
    let ms = config.chord_ms;
    let notifications = if config.notifications_chord {
        let (_, [c, d]) = other_chord(config.trigger_buttons);
        format!(", {c}, {d}")
    } else {
        String::new()
    };
    format!("hl.plugin.radial_menu.set_trigger({a}, {b}, {ms}{notifications})")
}
