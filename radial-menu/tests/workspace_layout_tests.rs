use rusty_radial_menu::presets::{builtin_icon, system_presets};
use rusty_radial_menu::workspace_layout::{parse_active, toggled, TOGGLE_EXEC, TOGGLE_FLAG};

#[test]
fn toggles_between_scrolling_and_the_default_tiling() {
    assert_eq!(toggled("dwindle", "dwindle"), "scrolling");
    assert_eq!(toggled("master", "dwindle"), "scrolling");
    assert_eq!(toggled("scrolling", "master"), "master");
    assert_eq!(toggled("scrolling", "scrolling"), "dwindle");
}

#[test]
fn reads_the_active_workspace_and_skips_named_ones() {
    let w = parse_active(r#"{"id": 4, "name": "4", "tiledLayout": "scrolling"}"#).unwrap();
    assert_eq!((w.id, w.layout.as_str()), (4, "scrolling"));
    assert_eq!(
        parse_active(r#"{"id": -1337, "name": "web", "tiledLayout": "dwindle"}"#),
        None
    );
    assert_eq!(parse_active("not json"), None);
}

#[test]
fn each_layout_has_its_own_builtin_icon() {
    let icon = |layout: &str| {
        let json = format!(r#"{{"id": 1, "tiledLayout": "{layout}"}}"#);
        parse_active(&json).unwrap().icon()
    };
    assert_ne!(icon("scrolling"), icon("dwindle"));
    assert_eq!(icon("master"), icon("dwindle"));
    assert!(builtin_icon(icon("scrolling")).is_some());
    assert!(builtin_icon(icon("dwindle")).is_some());
}

#[test]
fn system_actions_offer_the_toggle() {
    assert!(TOGGLE_EXEC.ends_with(TOGGLE_FLAG));
    assert!(system_presets()
        .iter()
        .any(|p| p.action.exec == TOGGLE_EXEC && p.requires == "rusty-radial-menu"));
}
