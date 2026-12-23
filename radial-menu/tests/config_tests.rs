use rusty_radial_menu::config::*;

#[test]
fn missing_file_is_the_default() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        load(&dir.path().join("none.toml")).unwrap(),
        Config::default()
    );
}

#[test]
fn round_trips_actions_and_settings() {
    let mut c = Config {
        trigger_buttons: [273, 275],
        chord_ms: 120,
        notifications_chord: true,
        max_actions: 6,
        ..Default::default()
    };
    c.actions.push(Action {
        label: "Say \"hi\"".into(),
        icon: "terminal".into(),
        exec: "echo 'a' \\ b\nc".into(),
        ..Default::default()
    });
    let text = serialize(&c).unwrap();
    assert!(text.starts_with("# Radial menu"));
    assert_eq!(parse(&text).unwrap(), c);
}

#[test]
fn partial_file_keeps_defaults() {
    let c = parse("[[actions]]\nlabel = \"T\"\n").unwrap();
    assert_eq!(c.trigger_buttons, [273, 274]);
    assert!(!c.notifications_chord);
    assert_eq!(c.actions[0].exec, "");
}

#[test]
fn unknown_keys_are_an_error() {
    assert!(parse("trigger = 3\n").is_err());
}

#[test]
fn last_exec_line_points_at_the_new_command() {
    let mut c = Config::default();
    for label in ["a", "b"] {
        c.actions.push(Action {
            label: label.into(),
            ..Default::default()
        });
    }
    let text = serialize(&c).unwrap();
    let line = last_exec_line(&text);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[line - 1].starts_with("exec"), "{}", lines[line - 1]);
    assert!(
        lines[line - 2..line].iter().any(|l| l.contains("\"b\""))
            || lines[line - 3].contains("\"b\"")
    );
}

#[test]
fn writes_atomically() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub/radial.toml");
    write_atomic(&path, "x = 1\n").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "x = 1\n");
    assert!(!dir.path().join("sub/radial.toml.tmp").exists());
}

#[test]
fn parses_colors() {
    assert_eq!(parse_color("#FF0000"), Some((1.0, 0.0, 0.0)));
    assert_eq!(parse_color("00ff00"), Some((0.0, 1.0, 0.0)));
    assert_eq!(parse_color("red"), None);
}

#[test]
fn shell_quotes_single_quotes() {
    assert_eq!(shell_quote("a'b"), "'a'\\''b'");
}
