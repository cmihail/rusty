use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::service::hyprland::Hyprland;
use crate::service::network::{Network, NetworkState};
use crate::service::notifications::Notifications;
use crate::window::dock::{focused_address, visible_notification_count, UrgentWindows};

/// The cursor colors of the cursor-alert Hyprland plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorAlert {
    None,
    Warning,
    Error,
}

impl CursorAlert {
    fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// Being offline outranks an open notification or an urgent window. The network is unknown
/// until NetworkManager answers, which is not an alert.
pub fn cursor_alert(network: NetworkState, notifications: usize, urgent: usize) -> CursorAlert {
    match network {
        NetworkState::ConnectedGlobal | NetworkState::Unknown => {
            if notifications > 0 || urgent > 0 {
                CursorAlert::Warning
            } else {
                CursorAlert::None
            }
        }
        _ => CursorAlert::Error,
    }
}

/// The plugin is optional, so without it this does nothing.
pub fn alert_lua(alert: CursorAlert) -> String {
    format!(
        "if hl.plugin.cursor_alert then hl.plugin.cursor_alert.dispatch('{}') end",
        alert.as_str()
    )
}

struct State {
    urgent: RefCell<UrgentWindows>,
    shown: Cell<Option<CursorAlert>>,
}

/// Colors the cursor by the network, the open notifications and the urgent windows.
pub fn init() {
    let Some(hyprland) = Hyprland::instance() else {
        return;
    };
    let state = Rc::new(State {
        urgent: RefCell::new(UrgentWindows::new(focused_address())),
        shown: Cell::new(None),
    });

    let events = state.clone();
    hyprland.connect_local("event", false, move |args| {
        let event = args.get(1).and_then(|v| v.get::<String>().ok())?;
        let data = args.get(2).and_then(|v| v.get::<String>().ok());
        // A reload can also reload the plugin, which forgets its color.
        let reloaded = event == "configreloaded";
        if reloaded {
            events.shown.set(None);
        }
        let urgent_changed = events
            .urgent
            .borrow_mut()
            .track(&event, data.as_deref().unwrap_or_default());
        if reloaded || urgent_changed {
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

fn update(state: &State) {
    let alert = cursor_alert(
        Network::instance().state(),
        visible_notification_count(),
        state.urgent.borrow().count(),
    );
    if state.shown.get() == Some(alert) {
        return;
    }
    let Some(hyprland) = Hyprland::instance() else {
        return;
    };
    match hyprland.eval(&alert_lua(alert)) {
        Ok(()) => state.shown.set(Some(alert)),
        Err(e) => log::warn!("cursor alert: {}", e),
    }
}
