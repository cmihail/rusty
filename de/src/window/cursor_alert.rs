use gtk4::glib;
use gtk4::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use crate::config::{Config, CursorConfig};
use crate::service::hyprland::Hyprland;
use crate::service::network::{Network, NetworkState};
use crate::service::notifications::Notifications;
use crate::window::dock::visible_notification_count;

/// Longer than Hyprland's 500 ms tick for hiding the cursor.
const REDRAW_HIDE: Duration = Duration::from_millis(600);

/// The badge on the cursor: none, a bell or a red Wi-Fi sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorAlert {
    None,
    Warning,
    Error,
}

impl CursorAlert {
    /// The theme `cursors/make-themes.py` wrote for this alert, or `base` itself without one.
    pub fn theme(self, base: &str) -> String {
        match self {
            Self::None => base.to_string(),
            Self::Warning => format!("{}-warning", base),
            Self::Error => format!("{}-error", base),
        }
    }
}

/// Being offline outranks an open notification. The network is unknown until NetworkManager
/// answers, which is not an alert.
pub fn cursor_alert(network: NetworkState, notifications: usize) -> CursorAlert {
    match network {
        NetworkState::ConnectedGlobal | NetworkState::Unknown => {
            if notifications > 0 {
                CursorAlert::Warning
            } else {
                CursorAlert::None
            }
        }
        _ => CursorAlert::Error,
    }
}

struct State {
    cursor: CursorConfig,
    shown: Cell<Option<CursorAlert>>,
    redraw: Cell<Option<glib::SourceId>>,
}

/// Badges the cursor by the network and the open notifications.
pub fn init() {
    let Some(hyprland) = Hyprland::instance() else {
        return;
    };
    let Some(cursor) = Config::read().cursor else {
        return;
    };
    let state = Rc::new(State {
        cursor,
        shown: Cell::new(None),
        redraw: Cell::new(None),
    });

    let events = state.clone();
    hyprland.connect_local("event", false, move |args| {
        let event = args.get(1).and_then(|v| v.get::<String>().ok())?;
        // A reload can set another cursor theme.
        if event == "configreloaded" {
            events.shown.set(None);
            update(&events);
        }
        None
    });

    let notifications = Notifications::instance();
    for signal in ["notified", "resolved"] {
        let state = state.clone();
        notifications.connect_local(signal, false, move |_| {
            update(&state);
            None
        });
    }
    let dont_disturb = state.clone();
    notifications.connect_notify_local(Some("dont-disturb"), move |_, _| update(&dont_disturb));

    let network = state.clone();
    Network::instance().connect_notify_local(Some("state"), move |_, _| update(&network));

    update(&state);
}

fn update(state: &Rc<State>) {
    let alert = cursor_alert(Network::instance().state(), visible_notification_count());
    if state.shown.get() == Some(alert) {
        return;
    }
    let Some(hyprland) = Hyprland::instance() else {
        return;
    };
    let theme = alert.theme(&state.cursor.theme);
    match hyprland.set_cursor(&theme, state.cursor.size) {
        Ok(()) => {
            state.shown.set(Some(alert));
            redraw(state, &hyprland);
        }
        Err(e) => log::warn!("cursor alert: {}", e),
    }
}

/// Hides the cursor briefly, as Hyprland keeps drawing the old theme on a cursor whose shape
/// does not change.
fn redraw(state: &Rc<State>, hyprland: &Hyprland) {
    if let Some(pending) = state.redraw.take() {
        pending.remove();
    }
    if let Err(e) = hyprland.set_cursor_invisible(true) {
        log::warn!("cursor alert: {}", e);
    }
    let (state_ref, hyprland) = (state.clone(), hyprland.clone());
    let show = glib::timeout_add_local_once(REDRAW_HIDE, move || {
        state_ref.redraw.set(None);
        if let Err(e) = hyprland.set_cursor_invisible(false) {
            log::warn!("cursor alert: {}", e);
        }
    });
    state.redraw.set(Some(show));
}
