use rusty_radial_menu::config::Config;
use rusty_radial_menu::presets::{builtin_icon, status_presets, system_presets};

#[test]
fn close_window_preset_uses_its_builtin_icon() {
    let preset = system_presets()
        .into_iter()
        .find(|p| p.action.label == "Close window")
        .expect("Close window preset");
    assert_eq!(preset.action.icon, "close-window");
    assert_eq!(
        preset.action.exec,
        "hyprctl dispatch 'hl.dsp.window.close()'"
    );
    assert_eq!(preset.requires, "hyprctl");
    assert!(builtin_icon("close-window").is_some());
}

#[test]
fn every_preset_icon_is_builtin_or_symbolic() {
    for p in system_presets() {
        let icon = &p.action.icon;
        assert!(
            builtin_icon(icon).is_some() || icon.ends_with("-symbolic"),
            "{icon}"
        );
    }
}

#[test]
fn apps_and_overview_icons_differ() {
    assert_ne!(
        builtin_icon("apps").unwrap(),
        builtin_icon("overview").unwrap()
    );
}

#[test]
fn accent_defaults_to_the_theme() {
    assert_eq!(Config::default().accent, "");
}

#[test]
fn launcher_preset_runs_the_dock_launcher() {
    let preset = rusty_radial_menu::presets::launcher_preset();
    assert_eq!(
        preset.action.exec,
        "\"$HOME/.local/bin/rusty-universal-search-wrapped\""
    );
    assert_eq!(
        preset.requires,
        "~/.local/bin/rusty-universal-search-wrapped"
    );
    assert!(builtin_icon(&preset.action.icon).is_some());
    assert!(system_presets()
        .iter()
        .all(|p| p.action.label != "Launcher"));
}

#[test]
fn installed_resolves_home_relative_paths() {
    assert!(rusty_radial_menu::presets::installed("sh"));
    assert!(!rusty_radial_menu::presets::installed(
        "~/.no-such-radial-menu-launcher"
    ));
}

#[test]
fn notifications_preset_toggles_the_rusty_de_panel() {
    let preset = status_presets()
        .into_iter()
        .find(|p| p.action.label == "Notifications")
        .expect("Notifications preset");
    assert_eq!(preset.action.exec, "rusty-de --toggle-notifications");
    assert_eq!(preset.requires, "rusty-de");
    assert_eq!(
        preset.action.icon,
        "preferences-system-notifications-symbolic"
    );
}
