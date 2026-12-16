use rusty_de::service::network::NetworkState;
use rusty_de::window::cursor_alert::{alert_lua, cursor_alert, CursorAlert};

#[test]
fn test_cursor_alert_warns_for_any_notification_or_urgent_window() {
    let online = NetworkState::ConnectedGlobal;
    assert_eq!(cursor_alert(online, 0, 0), CursorAlert::None);
    assert_eq!(cursor_alert(online, 1, 0), CursorAlert::Warning);
    assert_eq!(cursor_alert(online, 0, 1), CursorAlert::Warning);
}

#[test]
fn test_cursor_alert_prefers_offline_over_warnings() {
    assert_eq!(
        cursor_alert(NetworkState::Disconnected, 0, 0),
        CursorAlert::Error
    );
    assert_eq!(
        cursor_alert(NetworkState::ConnectedSite, 3, 2),
        CursorAlert::Error
    );
}

#[test]
fn test_cursor_alert_does_not_count_an_unknown_network_as_offline() {
    let unknown = NetworkState::Unknown;
    assert_eq!(cursor_alert(unknown, 0, 0), CursorAlert::None);
    assert_eq!(cursor_alert(unknown, 1, 0), CursorAlert::Warning);
}

#[test]
fn test_alert_lua_skips_a_missing_plugin() {
    assert_eq!(
        alert_lua(CursorAlert::Error),
        "if hl.plugin.cursor_alert then hl.plugin.cursor_alert.dispatch('error') end"
    );
}
