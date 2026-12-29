//! The menu's actions and settings, in ~/.config/rusty/radial-menu.toml. The menu writes the whole
//! file back when it changes, so the file stays the only source of truth.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub label: String,
    /// Icon theme name, absolute path, or a built-in icon name.
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub exec: String,
    /// The rusty-de status drawn in place of the icon: notifications, speaker, microphone,
    /// brightness, bluetooth, network or battery. Empty for a plain icon.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Mouse buttons pressed together to open the menu (evdev codes, 273 right, 274 middle).
    pub trigger_buttons: [u32; 2],
    /// Longest gap between the two presses.
    pub chord_ms: u32,
    /// Whether the chord the menu does not use opens the notifications panel.
    pub notifications_chord: bool,
    /// Most entries on the ring, at most layout::MAX_SLOTS.
    pub max_actions: usize,
    /// "#RRGGBB", or empty for the GTK theme's selection color.
    pub accent: String,
    pub font: String,
    /// Empty for the GTK setting.
    pub icon_theme: String,
    /// Opens {file} at {line} when a command action is added.
    pub editor_command: String,
    pub actions: Vec<Action>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trigger_buttons: [273, 274],
            chord_ms: 80,
            notifications_chord: false,
            max_actions: 10,
            accent: String::new(),
            font: "Sans".into(),
            icon_theme: String::new(),
            editor_command: "alacritty -e ${EDITOR:-vi} +{line} {file}".into(),
            actions: Vec::new(),
        }
    }
}

const HEADER: &str = "\
# Radial menu actions and settings, read by rusty-radial-menu.
# The menu rewrites this file when it changes, so comments here are not kept.
# icon: an icon theme name (as in a .desktop file), an absolute path, or a built-in name:
# lock, suspend, logout, screenshot, pipette, mute, overview, close-window, restart, power,
# code, terminal, bell, layout-tiling, layout-scrolling.
# status: a live rusty-de icon with a level ring instead of icon: notifications, speaker,
# microphone, brightness, bluetooth, network, battery.

";

pub fn config_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".config/rusty/radial-menu.toml")
}

/// A missing file is an empty menu. A file that does not parse is an error, so the menu never
/// overwrites a file the user is in the middle of editing.
pub fn load(path: &Path) -> Result<Config, String> {
    match std::fs::read_to_string(path) {
        Ok(content) => parse(&content),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

pub fn parse(content: &str) -> Result<Config, String> {
    toml::from_str(content).map_err(|e| e.to_string())
}

pub fn serialize(config: &Config) -> Result<String, String> {
    toml::to_string(config)
        .map(|body| format!("{HEADER}{body}"))
        .map_err(|e| e.to_string())
}

/// Writes to a temporary file and renames it over path so a reader never sees a partial file.
pub fn write_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, content)
        .and_then(|_| std::fs::rename(&tmp, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
}

/// 1-based line of the last action's exec, so the editor opens on the command to fill in.
pub fn last_exec_line(content: &str) -> usize {
    let mut in_action = false;
    let mut line = 0;
    for (i, l) in content.lines().enumerate() {
        let l = l.trim();
        if l.starts_with('[') {
            in_action = l == "[[actions]]";
            if in_action {
                line = i + 1;
            }
        } else if in_action && l.starts_with("exec") {
            line = i + 1;
        }
    }
    line
}

/// Parses "#RRGGBB" or "RRGGBB" into 0..1 components.
pub fn parse_color(s: &str) -> Option<(f64, f64, f64)> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    let c = |shift: u32| ((v >> shift) & 0xff) as f64 / 255.0;
    Some((c(16), c(8), c(0)))
}

pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
