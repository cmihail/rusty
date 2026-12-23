use rusty_radial_menu::config::Config;
use rusty_radial_menu::trigger::{other_chord, set_trigger_call};

#[test]
fn other_chord_is_the_one_the_menu_does_not_use() {
    assert_eq!(other_chord([273, 274]).1, [272, 274]);
    assert_eq!(other_chord([274, 273]).1, [272, 274]);
    assert_eq!(other_chord([272, 274]).1, [273, 274]);
    assert_eq!(other_chord([275, 276]).1, [273, 274]);
}

#[test]
fn notifications_chord_is_sent_only_when_on() {
    let mut c = Config {
        trigger_buttons: [272, 274],
        chord_ms: 240,
        ..Default::default()
    };
    assert_eq!(
        set_trigger_call(&c),
        "hl.plugin.radial_menu.set_trigger(272, 274, 240)"
    );
    c.notifications_chord = true;
    assert_eq!(
        set_trigger_call(&c),
        "hl.plugin.radial_menu.set_trigger(272, 274, 240, 273, 274)"
    );
}
