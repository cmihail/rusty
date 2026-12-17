use rusty_de::service::battery::BatteryState;
use rusty_de::service::network::{NetworkState, NetworkType};
use rusty_de::window::status::{
    battery_level, bluetooth_level, network_level, network_progress, notifications,
    notifications_text, speaker_level, Level,
};
use rusty_de::window::status_tooltip::summary;

#[test]
fn speaker_is_critical_when_muted_and_warns_above_full_volume() {
    assert_eq!(speaker_level(0.5, false), Level::Normal);
    assert_eq!(speaker_level(1.2, false), Level::Warning);
    assert_eq!(speaker_level(1.2, true), Level::Critical);
}

#[test]
fn bluetooth_battery_outranks_a_missing_device() {
    assert_eq!(bluetooth_level(false, Some(90), false), Level::Critical);
    assert_eq!(bluetooth_level(true, Some(10), false), Level::Critical);
    assert_eq!(bluetooth_level(true, Some(30), false), Level::Warning);
    assert_eq!(bluetooth_level(true, Some(50), true), Level::Active);
    assert_eq!(bluetooth_level(true, Some(90), true), Level::Normal);
    assert_eq!(bluetooth_level(true, None, true), Level::Warning);
    assert_eq!(bluetooth_level(true, None, false), Level::Normal);
}

#[test]
fn battery_has_no_color_while_charging() {
    assert_eq!(battery_level(0.1, BatteryState::Charging), Level::Normal);
    assert_eq!(battery_level(0.6, BatteryState::Discharging), Level::Normal);
    assert_eq!(battery_level(0.4, BatteryState::Discharging), Level::Active);
    assert_eq!(
        battery_level(0.2, BatteryState::Discharging),
        Level::Warning
    );
    assert_eq!(
        battery_level(0.1, BatteryState::Discharging),
        Level::Critical
    );
}

#[test]
fn network_ring_shows_the_wifi_strength() {
    let online = NetworkState::ConnectedGlobal;
    assert_eq!(network_progress(online, NetworkType::Wifi, 40), 0.4);
    assert_eq!(network_progress(online, NetworkType::Wired, 0), 1.0);
    assert_eq!(
        network_progress(NetworkState::Disconnected, NetworkType::Wifi, 40),
        0.0
    );
    assert_eq!(network_level(NetworkState::Connecting), Level::Warning);
    assert_eq!(network_level(online), Level::Normal);
}

#[test]
fn notifications_warn_only_when_there_are_some() {
    assert_eq!(notifications(0, false).level, Level::Normal);
    assert_eq!(notifications(3, false).level, Level::Warning);
    assert_eq!(
        notifications(0, true).icon,
        "notifications-disabled-symbolic"
    );
    assert_eq!(notifications_text(1, false), "1 notification");
    assert_eq!(notifications_text(0, true), "Do not disturb");
}

#[test]
fn summary_is_the_first_line_without_its_name() {
    assert_eq!(summary("Network: Wi-Fi Home\n  Signal: 80%"), "Wi-Fi Home");
    assert_eq!(summary("Muted"), "Muted");
}

#[test]
fn reply_has_the_type_the_radial_menu_reads() {
    use rusty_de::window::status::StatusEntry;
    use zbus::zvariant::Type;
    assert_eq!(Vec::<StatusEntry>::signature().as_str(), "a(ssdss)");
}
