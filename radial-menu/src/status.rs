//! Live icons for the sound, microphone, network and other states rusty-de tracks. rusty-de sends
//! the icon, color level and ring progress its own bar shows.

use std::collections::HashMap;

use crate::config::Action;
use crate::notifications::opens_notifications;

pub const NOTIFICATIONS: &str = "notifications";
pub const BATTERY: &str = "battery";

/// One entry of rusty-de's reply: id, icon name, progress, level name and summary.
pub type StatusEntry = (String, String, f64, String, String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Normal,
    Active,
    Warning,
    Critical,
}

impl Level {
    fn from_name(name: &str) -> Self {
        match name {
            "active" => Level::Active,
            "warning" => Level::Warning,
            "critical" => Level::Critical,
            _ => Level::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub icon: String,
    /// 0..1, how much of the ring is filled.
    pub progress: f64,
    pub level: Level,
    /// Shown next to the label, such as "45%".
    pub text: String,
}

impl Status {
    /// rusty-de sends the charging state only as part of the battery's icon name.
    pub fn charging(&self) -> bool {
        self.icon.ends_with("-charging-symbolic")
    }
}

/// None without a battery, which rusty-de reports as a charge of 0.
pub fn battery(statuses: &HashMap<String, Status>) -> Option<&Status> {
    statuses.get(BATTERY).filter(|s| s.progress > 0.0)
}

pub fn from_reply(entries: Vec<StatusEntry>) -> HashMap<String, Status> {
    entries
        .into_iter()
        .map(|(id, icon, progress, level, text)| {
            let progress = if progress.is_finite() {
                progress.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let level = Level::from_name(&level);
            (
                id,
                Status {
                    icon,
                    progress,
                    level,
                    text,
                },
            )
        })
        .collect()
}

/// The status an entry shows. The notifications entry has one even when its config names none.
pub fn status_id(action: &Action) -> Option<&str> {
    if !action.status.is_empty() {
        Some(&action.status)
    } else if opens_notifications(&action.exec) {
        Some(NOTIFICATIONS)
    } else {
        None
    }
}
