//! System actions offered by "+" and the built-in stroke icons the menu uses.

use crate::config::Action;
use crate::workspace_layout;

/// SVG path data in a 24x24 box, drawn as a 1.8 px stroke.
const BUILTIN_ICONS: &[(&str, &str)] = &[
    ("lock", "M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3"),
    (
        "suspend",
        "M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z",
    ),
    (
        "logout",
        "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9",
    ),
    (
        "screenshot",
        "M6 2v14a2 2 0 0 0 2 2h14M18 22V8a2 2 0 0 0-2-2H2",
    ),
    (
        "pipette",
        "M12 9l-8 8v3h3l8-8M14 7l3-3a2 2 0 0 1 3 3l-3 3M11 6l7 7",
    ),
    ("mute", "M11 5L6 9H2v6h4l5 4zM22 9l-6 6M16 9l6 6"),
    (
        "overview",
        "M3 3h7v7H3zM14 3h7v7h-7zM14 14h7v7h-7zM3 14h7v7H3z",
    ),
    (
        "layout-tiling",
        "M3 4h8v16H3zM14 4h7v6.5h-7zM14 13.5h7V20h-7z",
    ),
    ("layout-scrolling", "M8 4h8v16H8zM5 7H2v10h3M19 7h3v10h-3"),
    (
        "close-window",
        concat!(
            "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
            "M3 8h18M9.5 11.5l5 5M14.5 11.5l-5 5",
        ),
    ),
    ("restart", "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5"),
    ("power", "M18.4 6.6a9 9 0 1 1-12.8 0M12 2v10"),
    ("code", "M16 18l6-6-6-6M8 6l-6 6 6 6"),
    ("terminal", "M4 17l6-6-6-6M12 19h8"),
    ("plus", "M12 5v14M5 12h14"),
    ("gauge", "M5.6 18.4a9 9 0 1 1 12.8 0M12 13l4-4"),
    ("back", "M19 12H5M12 19l-7-7 7-7"),
    ("check", "M20 6L9 17l-5-5"),
    (
        "apps",
        concat!(
            "M4 5a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
            "M11 5a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
            "M18 5a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
            "M4 12a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
            "M11 12a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
            "M18 12a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
            "M4 19a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
            "M11 19a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
            "M18 19a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
        ),
    ),
    ("close", "M6 6l12 12M18 6L6 18"),
    ("search", "M11 18a7 7 0 1 0 0-14a7 7 0 1 0 0 14M21 21l-5-5"),
    (
        "bell",
        "M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9M13.7 21a2 2 0 0 1-3.4 0",
    ),
];

pub fn builtin_icon(name: &str) -> Option<&'static str> {
    BUILTIN_ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, path)| *path)
}

pub fn builtin_svg(path: &str, rgb_hex: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" \
         viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#{rgb_hex}\" stroke-width=\"1.8\" \
         stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{path}\"/></svg>"
    )
}

pub struct Preset {
    pub action: Action,
    /// Program that must be on PATH, or a path under HOME when it starts with "~/".
    pub requires: &'static str,
}

fn preset(label: &str, icon: &str, exec: &str, requires: &'static str) -> Preset {
    Preset {
        action: Action {
            label: label.into(),
            icon: icon.into(),
            exec: exec.into(),
            status: String::new(),
        },
        requires,
    }
}

/// Universal search, the same program the dock's launcher button starts.
pub fn launcher_preset() -> Preset {
    preset(
        "Launcher",
        "search",
        "\"$HOME/.local/bin/rusty-universal-search-wrapped\"",
        "~/.local/bin/rusty-universal-search-wrapped",
    )
}

pub fn system_presets() -> Vec<Preset> {
    vec![
        preset("Lock screen", "lock", "loginctl lock-session", "loginctl"),
        preset("Suspend", "suspend", "systemctl suspend", "systemctl"),
        preset(
            "Log out",
            "logout",
            "hyprctl dispatch 'hl.dsp.exit()'",
            "hyprctl",
        ),
        preset(
            "Screenshot",
            "screenshot",
            "grim -g \"$(slurp)\" - | wl-copy",
            "grim",
        ),
        preset(
            "Close window",
            "close-window",
            "hyprctl dispatch 'hl.dsp.window.close()'",
            "hyprctl",
        ),
        preset("Color picker", "pipette", "hyprpicker -a", "hyprpicker"),
        preset(
            "Mute",
            "mute",
            "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle",
            "wpctl",
        ),
        preset(
            "Overview",
            "overview",
            "hyprctl eval 'hl.plugin.workspace_overview.dispatch(\"toggle\")'",
            "hyprctl",
        ),
        preset(
            "Toggle layout",
            "layout-tiling",
            workspace_layout::TOGGLE_EXEC,
            "rusty-radial-menu",
        ),
        preset("Restart", "restart", "systemctl reboot", "systemctl"),
        preset("Power off", "power", "systemctl poweroff", "systemctl"),
    ]
}

const CONTROL_CENTER: &str = "rusty-de --toggle-control-center";

/// Status, label, icon and command of each status preset.
const STATUS_PRESETS: &[(&str, &str, &str, &str)] = &[
    (
        "notifications",
        "Notifications",
        "preferences-system-notifications-symbolic",
        "rusty-de --toggle-notifications",
    ),
    (
        "speaker",
        "Sound",
        "audio-volume-high-symbolic",
        "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle",
    ),
    (
        "microphone",
        "Microphone",
        "microphone-sensitivity-high-symbolic",
        "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle",
    ),
    (
        "brightness",
        "Brightness",
        "display-brightness-high-symbolic",
        CONTROL_CENTER,
    ),
    (
        "bluetooth",
        "Bluetooth",
        "bluetooth-active-symbolic",
        CONTROL_CENTER,
    ),
    (
        "network",
        "Network",
        "network-transmit-receive-symbolic",
        CONTROL_CENTER,
    ),
    (
        "battery",
        "Battery",
        "battery-level-100-symbolic",
        CONTROL_CENTER,
    ),
];

/// Live icons drawn from rusty-de's state. Their icons show until rusty-de answers.
pub fn status_presets() -> Vec<Preset> {
    STATUS_PRESETS
        .iter()
        .map(|&(status, label, icon, exec)| {
            let mut p = preset(label, icon, exec, "rusty-de");
            p.action.status = status.into();
            p
        })
        .collect()
}

pub fn installed(requires: &str) -> bool {
    match requires.strip_prefix("~/") {
        Some(rel) => std::env::var_os("HOME")
            .is_some_and(|home| std::path::Path::new(&home).join(rel).exists()),
        None => on_path(requires),
    }
}

pub fn on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).exists()))
}
