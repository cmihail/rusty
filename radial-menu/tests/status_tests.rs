use rusty_radial_menu::config::{parse, serialize, Action, Config};
use rusty_radial_menu::icons::IconCache;
use rusty_radial_menu::presets::status_presets;
use rusty_radial_menu::status::{from_reply, status_id, Level};

fn entry(progress: f64, level: &str) -> (String, String, f64, String, String) {
    (
        "speaker".into(),
        "icon".into(),
        progress,
        level.into(),
        "45%".into(),
    )
}

#[test]
fn reply_is_clamped_and_unknown_levels_are_normal() {
    let s = &from_reply(vec![entry(1.7, "critical")])["speaker"];
    assert_eq!((s.progress, s.level), (1.0, Level::Critical));
    let s = &from_reply(vec![entry(f64::NAN, "new-level")])["speaker"];
    assert_eq!((s.progress, s.level), (0.0, Level::Normal));
}

#[test]
fn notifications_entries_without_a_status_still_show_it() {
    let mut a = Action {
        exec: "rusty-de --toggle-notifications".into(),
        ..Default::default()
    };
    assert_eq!(status_id(&a), Some("notifications"));
    a.exec = "alacritty".into();
    assert_eq!(status_id(&a), None);
    a.status = "battery".into();
    assert_eq!(status_id(&a), Some("battery"));
}

#[test]
fn status_is_saved_only_when_set() {
    let config = Config {
        actions: vec![Action::default(), status_presets().remove(1).action],
        ..Default::default()
    };
    let content = serialize(&config).unwrap();
    assert_eq!(content.matches("\nstatus = ").count(), 1);
    assert_eq!(parse(&content).unwrap(), config);
}

#[test]
fn icons_only_rusty_de_has_are_bundled() {
    let mut icons = IconCache::new("no-such-theme");
    assert!(icons
        .get("audio-headset-mic-muted-symbolic", 26, "ffffff")
        .is_some());
}

#[test]
fn reply_has_the_type_rusty_de_sends() {
    use gtk4::glib::variant::StaticVariantType;
    use rusty_radial_menu::status::StatusEntry;
    let reply = <(Vec<StatusEntry>,)>::static_variant_type();
    assert_eq!(reply.as_str(), "(a(ssdss))");
}
