//! Live icons for the sound, microphone, network and other states rusty-de tracks. rusty-de sends
//! the icon, color level and ring progress its own bar shows.

use std::collections::HashMap;

use crate::config::Action;
use crate::notifications::opens_notifications;

pub const NOTIFICATIONS: &str = "notifications";
pub const BATTERY: &str = "battery";

/// How much one wheel step changes a level, in percent.
const WHEEL_STEP: f64 = 5.0;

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

    /// Shows a wheel step before rusty-de reports the new level. Returns the command that sets it.
    pub fn step(&mut self, control: &Control, up: bool) -> String {
        let step = if up { WHEEL_STEP } else { -WHEEL_STEP };
        let percent = (self.progress * control.max + step).clamp(control.min, control.max);
        self.progress = percent / control.max;
        self.text = if self.level == Level::Critical {
            format!("Muted ({percent:.0}%)")
        } else {
            format!("{percent:.0}%")
        };
        control.command(percent, up)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Target {
    /// A wpctl node.
    Volume(&'static str),
    Brightness,
}

/// A level the wheel changes, in percent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Control {
    target: Target,
    min: f64,
    /// The percentage at which rusty-de draws the ring full.
    max: f64,
}

impl Control {
    fn command(&self, percent: f64, up: bool) -> String {
        match self.target {
            Target::Volume(node) => format!(
                "wpctl set-volume -l {:.1} {node} {WHEEL_STEP}%{}",
                self.max / 100.0,
                if up { '+' } else { '-' }
            ),
            // brightnessctl takes its minimum only in device units, so the clamped level is sent.
            Target::Brightness => format!("brightnessctl -q -c backlight set {percent:.0}%"),
        }
    }
}

/// None for the statuses that only report a level, such as the battery.
pub fn control(status_id: &str) -> Option<Control> {
    let (target, min, max) = match status_id {
        "speaker" => (Target::Volume("@DEFAULT_AUDIO_SINK@"), 0.0, 150.0),
        "microphone" => (Target::Volume("@DEFAULT_AUDIO_SOURCE@"), 0.0, 100.0),
        // Some panels turn off at 0.
        "brightness" => (Target::Brightness, WHEEL_STEP, 100.0),
        _ => return None,
    };
    Some(Control { target, min, max })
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
