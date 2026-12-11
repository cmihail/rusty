use rusty_radial_menu::apps::DesktopApp;
use rusty_radial_menu::config::Action;
use rusty_radial_menu::layout::{Point, Rect};
use rusty_radial_menu::menu::{Key, Menu, Mode, Style};

const MON: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 1920.0,
    h: 1080.0,
};

fn action(label: &str, icon: &str, exec: &str) -> Action {
    Action {
        label: label.into(),
        icon: icon.into(),
        exec: exec.into(),
    }
}

fn open_menu(n: usize) -> Menu {
    let mut m = Menu::new(Style::default());
    m.actions = (0..n)
        .map(|i| action(&format!("A{i}"), "terminal", &format!("cmd{i}")))
        .collect();
    m.open(Point::new(960.0, 540.0), MON, 0.0);
    m.tick(1000.0);
    m
}

fn app(id: &str, name: &str, icon: &str, exec: &str) -> DesktopApp {
    DesktopApp {
        id: id.into(),
        name: name.into(),
        icon: icon.into(),
        exec: exec.into(),
    }
}

#[test]
fn plus_slot_is_added_below_the_maximum() {
    assert_eq!(open_menu(3).layout().slots.len(), 4);
    assert_eq!(open_menu(9).layout().slots.len(), 10);
    assert_eq!(open_menu(10).layout().slots.len(), 10);
    assert_eq!(open_menu(0).layout().slots.len(), 1);
}

#[test]
fn clicking_an_action_runs_it_and_closes() {
    let mut m = open_menu(3);
    let e = m.click(m.slot_pos(1), 1000.0);
    assert!(e.run.is_none());
    assert!(!m.closing());
    let e = m.release(m.slot_pos(1), 1050.0);
    assert_eq!(e.run.as_deref(), Some("cmd1"));
    assert!(m.closing());
    m.tick(2000.0);
    assert!(!m.visible());
}

#[test]
fn action_without_command_closes_without_running() {
    let mut m = open_menu(0);
    m.actions.push(action("New", "code", ""));
    m.open(Point::new(960.0, 540.0), MON, 0.0);
    m.tick(1000.0);
    m.click(m.slot_pos(0), 1000.0);
    let e = m.release(m.slot_pos(0), 1050.0);
    assert!(e.run.is_none());
    assert!(m.closing());
}

#[test]
fn hovering_just_past_the_ring_highlights_nothing_and_a_click_closes() {
    let mut m = open_menu(3);
    let p = m.slot_pos(1);
    let (dx, dy) = (p.x - m.center().x, p.y - m.center().y);
    let k = (m.layout().outer + 30.0) / dx.hypot(dy);
    let past = Point::new(m.center().x + dx * k, m.center().y + dy * k);
    m.pointer_move(p);
    assert!(m.pointer_move(past));
    let e = m.click(past, 1000.0);
    assert!(e.run.is_none());
    assert!(m.closing());
}

#[test]
fn click_outside_closes() {
    let mut m = open_menu(3);
    let e = m.click(Point::new(10.0, 10.0), 1000.0);
    assert!(e.run.is_none());
    assert!(m.closing());
}

#[test]
fn hub_toggles_settings_and_settings_remove_entries() {
    let mut m = open_menu(3);
    m.click(m.center(), 1000.0);
    assert_eq!(m.mode(), Mode::Settings);
    let e = m.click(m.slot_pos(0), 1100.0);
    assert!(!e.save);
    let e = m.release(m.slot_pos(0), 1150.0);
    assert!(e.save);
    assert_eq!(m.actions.len(), 2);
    assert_eq!(m.actions[0].label, "A1");
    m.click(m.center(), 1200.0);
    assert_eq!(m.mode(), Mode::Main);
}

#[test]
fn plus_opens_the_add_ring_and_command_adds_a_stub() {
    let mut m = open_menu(2);
    m.click(m.slot_pos(2), 1000.0);
    assert_eq!(m.mode(), Mode::Add);
    m.tick(2000.0);
    let e = m.click(m.slot_pos(2), 2000.0);
    assert!(e.save);
    assert!(e.edit_command);
    assert_eq!(m.actions.len(), 3);
    assert_eq!(m.actions.last().unwrap().exec, "");
    assert!(m.closing());
}

#[test]
fn app_picker_filters_by_typing_and_enter_adds() {
    let mut m = open_menu(1);
    m.set_apps(vec![
        app("t", "Terminal", "utilities-terminal", "alacritty"),
        app("f", "Files", "folder", "nautilus"),
    ]);
    m.click(m.slot_pos(1), 1000.0);
    m.tick(2000.0);
    m.click(m.slot_pos(0), 2000.0);
    assert_eq!(m.mode(), Mode::Apps);
    m.key(Key::Char('f'), 2100.0);
    assert_eq!(m.app_query(), "f");
    let e = m.key(Key::Enter, 2100.0);
    assert!(e.save);
    assert_eq!(m.mode(), Mode::Main);
    assert_eq!(m.actions.len(), 2);
    assert_eq!(m.actions[1].exec, "nautilus");
}

#[test]
fn escape_steps_back_then_closes() {
    let mut m = open_menu(1);
    m.click(m.slot_pos(1), 1000.0);
    assert_eq!(m.mode(), Mode::Add);
    m.key(Key::Escape, 1100.0);
    assert_eq!(m.mode(), Mode::Main);
    m.key(Key::Escape, 1200.0);
    assert!(m.closing());
}

#[test]
fn settings_panel_changes_button_and_window() {
    let mut m = open_menu(2);
    m.click(m.center(), 1000.0);
    // The panel sits to the right of the ring when there is room.
    let px = m.center().x + m.layout().plate + 24.0;
    let e = m.click(
        Point::new(px + 18.0 + 130.0, m.center().y - 143.0 + 74.0 + 10.0),
        1100.0,
    );
    assert!(e.save);
    assert_eq!(m.trigger_buttons, [273, 275]);
    let e = m.click(
        Point::new(
            px + 18.0 + 3.0 * 60.0 + 10.0,
            m.center().y - 143.0 + 184.0 + 10.0,
        ),
        1200.0,
    );
    assert!(e.save);
    assert_eq!(m.chord_ms, 160);
}

#[test]
fn draws_every_mode_without_panicking() {
    let surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 1920, 1080).unwrap();
    let cr = cairo::Context::new(&surf).unwrap();
    let mut m = open_menu(5);
    m.set_apps(vec![app(
        "t",
        "Terminal",
        "utilities-terminal",
        "alacritty",
    )]);
    m.draw(&cr, 1.0);
    m.click(m.center(), 1000.0);
    m.draw(&cr, 1.0);
    m.click(m.center(), 1100.0);
    m.click(m.slot_pos(5), 1200.0);
    m.draw(&cr, 1.5);
    m.click(m.slot_pos(0), 1300.0);
    m.tick(1400.0);
    m.draw(&cr, 2.0);
}

fn labels(m: &Menu) -> Vec<&str> {
    m.actions.iter().map(|a| a.label.as_str()).collect()
}

#[test]
fn dragging_an_entry_in_settings_moves_it() {
    let mut m = open_menu(4);
    m.click(m.center(), 1000.0);
    m.click(m.slot_pos(0), 1100.0);
    m.pointer_move(m.slot_pos(1));
    m.pointer_move(m.slot_pos(2));
    assert_eq!(labels(&m), ["A1", "A2", "A0", "A3"]);
    let e = m.release(m.slot_pos(2), 1150.0);
    assert!(e.save);
    assert_eq!(labels(&m), ["A1", "A2", "A0", "A3"]);
    assert_eq!(m.mode(), Mode::Settings);
}

#[test]
fn dragging_onto_the_plus_slot_stops_at_an_end() {
    let mut m = open_menu(3);
    m.click(m.center(), 1000.0);
    m.click(m.slot_pos(1), 1100.0);
    m.pointer_move(m.slot_pos(3));
    assert_eq!(m.actions.len(), 3);
    assert!(labels(&m) == ["A0", "A2", "A1"] || labels(&m) == ["A1", "A0", "A2"]);
}

#[test]
fn dragging_back_to_the_start_saves_nothing() {
    let mut m = open_menu(3);
    m.click(m.center(), 1000.0);
    m.click(m.slot_pos(0), 1100.0);
    m.pointer_move(m.slot_pos(1));
    m.pointer_move(m.slot_pos(0));
    let e = m.release(m.slot_pos(0), 1150.0);
    assert!(!e.save);
    assert_eq!(labels(&m), ["A0", "A1", "A2"]);
}

#[test]
fn releasing_away_from_a_pressed_entry_after_a_drag_keeps_it() {
    let mut m = open_menu(3);
    m.click(m.center(), 1000.0);
    m.click(m.slot_pos(0), 1100.0);
    m.pointer_move(m.slot_pos(1));
    m.release(m.slot_pos(1), 1150.0);
    assert_eq!(m.actions.len(), 3);
}

#[test]
fn draws_while_dragging_without_panicking() {
    let surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 1920, 1080).unwrap();
    let cr = cairo::Context::new(&surf).unwrap();
    let mut m = open_menu(5);
    m.click(m.center(), 1000.0);
    m.click(m.slot_pos(0), 1100.0);
    m.pointer_move(m.slot_pos(2));
    m.tick(1200.0);
    m.draw(&cr, 1.0);
}

#[test]
fn dragging_an_entry_outside_edit_mode_moves_it_without_running_it() {
    let mut m = open_menu(4);
    m.click(m.slot_pos(0), 1000.0);
    m.pointer_move(m.slot_pos(1));
    let e = m.release(m.slot_pos(1), 1100.0);
    assert!(e.save);
    assert!(e.run.is_none());
    assert!(!m.closing());
    assert_eq!(labels(&m), ["A1", "A0", "A2", "A3"]);
}

#[test]
fn a_small_drift_outside_edit_mode_still_runs_the_entry() {
    let mut m = open_menu(3);
    let p = m.slot_pos(1);
    m.click(p, 1000.0);
    m.pointer_move(Point::new(p.x + 10.0, p.y));
    let e = m.release(Point::new(p.x + 10.0, p.y), 1100.0);
    assert_eq!(e.run.as_deref(), Some("cmd1"));
    assert_eq!(labels(&m), ["A0", "A1", "A2"]);
}

#[test]
fn launcher_is_the_fourth_add_choice_when_installed() {
    let home = std::env::temp_dir().join(format!("radial-menu-home-{}", std::process::id()));
    let bin = home.join(".local/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("rusty-universal-search-wrapped"), "").unwrap();
    // No other test in this binary reads HOME.
    std::env::set_var("HOME", &home);

    let mut m = open_menu(1);
    m.click(m.slot_pos(1), 1000.0);
    m.tick(2000.0);
    let e = m.click(m.slot_pos(3), 2000.0);
    std::fs::remove_dir_all(&home).unwrap();

    assert!(e.save);
    assert_eq!(m.mode(), Mode::Main);
    assert_eq!(m.actions.len(), 2);
    assert_eq!(m.actions[1].label, "Launcher");
    assert_eq!(m.actions[1].icon, "search");
}
