use rusty_radial_menu::ipc::{parse, Message};

#[test]
fn parses_every_message() {
    assert_eq!(
        parse(b"open DP-1 812.5 40\n"),
        Some(Message::Open {
            monitor: "DP-1".into(),
            x: 812.5,
            y: 40.0
        })
    );
    assert_eq!(parse(b"hello"), Some(Message::Hello));
    assert_eq!(parse(b"notifications"), Some(Message::Notifications));
}

#[test]
fn rejects_malformed_messages() {
    for bad in [
        &b"open DP-1 1"[..],
        b"open DP-1 1 2 3",
        b"open DP-1 x 2",
        b"open DP-1 NaN 2",
        b"hello there",
        b"notifications now",
        b"close",
        b"",
        b"\xff\xfe",
    ] {
        assert_eq!(parse(bad), None, "{:?}", String::from_utf8_lossy(bad));
    }
}
