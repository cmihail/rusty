use rusty_de::window::notifications_panel::{monitor_at, panel_origin, Rect, EDGE_GAP};

const MONITOR: Rect = Rect {
    x: 1920,
    y: 0,
    width: 1920,
    height: 1080,
};

#[test]
fn centers_the_panel_on_the_cursor() {
    assert_eq!(panel_origin((2880, 540), MONITOR, (400, 200)), (760, 440));
}

#[test]
fn keeps_the_panel_inside_the_monitor() {
    assert_eq!(
        panel_origin((1925, 5), MONITOR, (400, 200)),
        (EDGE_GAP, EDGE_GAP)
    );
    assert_eq!(
        panel_origin((3835, 1075), MONITOR, (400, 200)),
        (1920 - 400 - EDGE_GAP, 1080 - 200 - EDGE_GAP)
    );
}

#[test]
fn pins_a_panel_taller_than_the_monitor_to_the_top() {
    assert_eq!(panel_origin((2880, 540), MONITOR, (400, 2000)).1, EDGE_GAP);
}

#[test]
fn picks_the_monitor_under_the_cursor() {
    let left = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    assert_eq!(monitor_at(&[left, MONITOR], (2000, 10)), Some(1));
    assert_eq!(monitor_at(&[left, MONITOR], (10, 10)), Some(0));
    assert_eq!(monitor_at(&[left, MONITOR], (-5, -5)), Some(0));
    assert_eq!(monitor_at(&[], (0, 0)), None);
}
