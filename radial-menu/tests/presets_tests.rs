use rusty_radial_menu::config::Config;
use rusty_radial_menu::presets::{builtin_icon, system_presets};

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
fn every_preset_icon_is_builtin() {
    for p in system_presets() {
        assert!(builtin_icon(&p.action.icon).is_some(), "{}", p.action.icon);
    }
}

#[test]
fn accent_defaults_to_the_theme() {
    assert_eq!(Config::default().accent, "");
}
