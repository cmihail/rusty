use rusty_radial_menu::notifications::{badge_text, opens_notifications};

#[test]
fn recognizes_the_notifications_command() {
    assert!(opens_notifications("rusty-de --toggle-notifications"));
    assert!(opens_notifications(
        "  /home/u/.nix-profile/bin/rusty-de --toggle-notifications"
    ));
}

#[test]
fn ignores_other_commands() {
    assert!(!opens_notifications(""));
    assert!(!opens_notifications("rusty-de --toggle-control-center"));
    assert!(!opens_notifications("echo rusty-de --toggle-notifications"));
    assert!(!opens_notifications("not-rusty-de --toggle-notifications"));
}

#[test]
fn badge_text_hides_zero_and_caps_at_nine() {
    assert_eq!(badge_text(0), None);
    assert_eq!(badge_text(1).as_deref(), Some("1"));
    assert_eq!(badge_text(9).as_deref(), Some("9"));
    assert_eq!(badge_text(10).as_deref(), Some("9+"));
}
