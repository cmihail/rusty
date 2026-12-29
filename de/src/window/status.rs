//! The icon, ring level and color of each status shown in the bar and the dock. The radial menu
//! reads the same values over D-Bus.

use gtk4::prelude::*;
use gtk4::Widget;

use crate::service::audio::Audio;
use crate::service::battery::{Battery, BatteryState};
use crate::service::bluetooth::Bluetooth;
use crate::service::brightness::Brightness;
use crate::service::network::{Network, NetworkState, NetworkType};
use crate::service::notifications::Notifications;
use crate::window::status_tooltip::{
    audio_text, battery_text, bluetooth_summary, current_network_text, summary,
};

/// The ring fills one step per notification, full from this count on.
const NOTIFICATIONS_FULL: usize = 10;
/// The volume at which the ring is full.
const MAX_VOLUME: f64 = 1.5;

pub const NOTIFICATIONS_ICON: &str = "preferences-system-notifications-symbolic";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Normal,
    Active,
    Warning,
    Critical,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Normal => "normal",
            Level::Active => "active",
            Level::Warning => "warning",
            Level::Critical => "critical",
        }
    }

    fn css_class(self) -> Option<&'static str> {
        match self {
            Level::Normal => None,
            Level::Active => Some("Active"),
            Level::Warning => Some("Warning"),
            Level::Critical => Some("Critical"),
        }
    }

    pub fn apply_css_class(self, widget: &impl IsA<Widget>) {
        for level in [Level::Active, Level::Warning, Level::Critical] {
            if let Some(class) = level.css_class() {
                widget.remove_css_class(class);
            }
        }
        if let Some(class) = self.css_class() {
            widget.add_css_class(class);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub icon: String,
    /// 0..1, how much of the ring is filled.
    pub progress: f64,
    pub level: Level,
}

/// How full the notification ring is for `count` notifications.
pub fn notifications_progress(count: usize) -> f64 {
    count.min(NOTIFICATIONS_FULL) as f64 / NOTIFICATIONS_FULL as f64
}

pub fn speaker_level(volume: f64, muted: bool) -> Level {
    if muted {
        Level::Critical
    } else if volume > 1.0 {
        Level::Warning
    } else {
        Level::Normal
    }
}

/// `lowest_battery` is that of the connected expected devices.
pub fn bluetooth_level(enabled: bool, lowest_battery: Option<u8>, has_missing: bool) -> Level {
    match lowest_battery {
        _ if !enabled => Level::Critical,
        Some(battery) if battery < 20 => Level::Critical,
        Some(battery) if battery < 40 => Level::Warning,
        Some(battery) if battery < 60 => Level::Active,
        Some(_) => Level::Normal,
        None if has_missing => Level::Warning,
        None => Level::Normal,
    }
}

pub fn battery_level(percentage: f64, state: BatteryState) -> Level {
    if matches!(state, BatteryState::Charging | BatteryState::FullyCharged) || percentage >= 0.60 {
        Level::Normal
    } else if percentage >= 0.40 {
        Level::Active
    } else if percentage >= 0.20 {
        Level::Warning
    } else {
        Level::Critical
    }
}

pub fn network_level(state: NetworkState) -> Level {
    match state {
        NetworkState::ConnectedSite | NetworkState::Connecting | NetworkState::Disconnecting => {
            Level::Warning
        }
        _ => Level::Normal,
    }
}

/// The ring of a settled connection. The bar animates it while connecting or disconnecting.
pub fn network_progress(state: NetworkState, primary: NetworkType, wifi_strength: u8) -> f64 {
    match (state, primary) {
        (NetworkState::ConnectedGlobal, NetworkType::Wifi) => wifi_strength as f64 / 100.0,
        (NetworkState::ConnectedGlobal, _) => 1.0,
        _ => 0.0,
    }
}

pub fn speaker(audio: &Audio) -> Status {
    Status {
        icon: audio.icon_name(),
        progress: audio.volume() / MAX_VOLUME,
        level: speaker_level(audio.volume(), audio.muted()),
    }
}

pub fn microphone(audio: &Audio) -> Status {
    Status {
        icon: audio.mic_icon_name(),
        progress: audio.mic_volume(),
        level: if audio.mic_muted() {
            Level::Critical
        } else {
            Level::Normal
        },
    }
}

pub fn bluetooth(bluetooth: &Bluetooth) -> Status {
    Status {
        icon: bluetooth.icon_name(),
        progress: bluetooth.expected_devices_percentage(),
        level: bluetooth_level(
            bluetooth.enabled(),
            bluetooth.lowest_connected_expected_battery(),
            bluetooth.has_missing_expected_devices(),
        ),
    }
}

pub fn battery(battery: &Battery) -> Status {
    Status {
        icon: battery.icon_name(),
        progress: battery.percentage(),
        level: battery_level(battery.percentage(), battery.state()),
    }
}

/// None without a screen whose backlight can be set.
pub fn brightness(brightness: &Brightness) -> Option<Status> {
    brightness.has_screen().then(|| Status {
        icon: brightness.icon_name(),
        progress: brightness.screen(),
        level: Level::Normal,
    })
}

/// `count` is the number shown to the user, 0 under do not disturb.
pub fn notifications(count: usize, dont_disturb: bool) -> Status {
    Status {
        icon: if dont_disturb {
            "notifications-disabled-symbolic".into()
        } else {
            NOTIFICATIONS_ICON.into()
        },
        progress: notifications_progress(count),
        level: if count > 0 {
            Level::Warning
        } else {
            Level::Normal
        },
    }
}

fn network(network: &Network) -> Status {
    let state = network.state();
    Status {
        icon: network.icon_name(),
        progress: network_progress(state, network.primary(), network.wifi().strength()),
        level: network_level(state),
    }
}

pub fn notifications_text(count: usize, dont_disturb: bool) -> String {
    match count {
        _ if dont_disturb => "Do not disturb".into(),
        0 => "No notifications".into(),
        1 => "1 notification".into(),
        n => format!("{n} notifications"),
    }
}

/// Id, icon name, ring progress, level name and summary, as sent over D-Bus.
pub type StatusEntry = (String, String, f64, String, String);

fn entry(id: &str, status: Status, text: String) -> StatusEntry {
    (
        id.into(),
        status.icon,
        status.progress.clamp(0.0, 1.0),
        status.level.name().into(),
        text,
    )
}

fn brightness_entry() -> Option<StatusEntry> {
    let screen = Brightness::instance();
    let text = format!("{:.0}%", screen.screen() * 100.0);
    brightness(&screen).map(|status| entry("brightness", status, text))
}

/// Every status. Must run on the GTK thread, where the services live.
pub fn all() -> Vec<StatusEntry> {
    let notifs = Notifications::instance();
    let dnd = notifs.dont_disturb();
    let count = if dnd { 0 } else { notifs.notifications().len() };
    let audio = Audio::instance();
    let bt = Bluetooth::instance();
    let bat = Battery::instance();
    let net = Network::instance();
    let mut entries = vec![
        entry(
            "notifications",
            notifications(count, dnd),
            notifications_text(count, dnd),
        ),
        entry(
            "speaker",
            speaker(&audio),
            summary(&audio_text("Volume", audio.volume(), audio.muted())),
        ),
        entry(
            "microphone",
            microphone(&audio),
            summary(&audio_text(
                "Microphone",
                audio.mic_volume(),
                audio.mic_muted(),
            )),
        ),
        entry(
            "bluetooth",
            bluetooth(&bt),
            bluetooth_summary(bt.enabled(), &bt.devices()),
        ),
        entry(
            "network",
            network(&net),
            summary(&current_network_text(&net)),
        ),
        entry(
            "battery",
            battery(&bat),
            summary(&battery_text(bat.percentage(), 0, 0)),
        ),
    ];
    entries.extend(brightness_entry());
    entries
}
