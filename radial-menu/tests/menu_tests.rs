use rusty_radial_menu::apps::DesktopApp;
use rusty_radial_menu::config::Action;
use rusty_radial_menu::layout::{Point, Rect};
use rusty_radial_menu::menu::{Color, Key, Menu, Mode, Style};
use rusty_radial_menu::status::{Level, Status};
use rusty_radial_menu::workspace_layout::{WorkspaceLayout, TOGGLE_EXEC};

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
        ..Default::default()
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
    assert_eq!(e.run.map(|a| a.exec).as_deref(), Some("cmd1"));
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
fn press_on_another_monitor_closes() {
    for p in [
        Point::new(-1018.0, 499.0),
        Point::new(1920.0, 540.0),
        Point::new(960.0, -1.0),
        Point::new(960.0, 1080.0),
    ] {
        let mut m = open_menu(3);
        assert!(m.close_if_outside_monitor(p, 1000.0));
        assert!(m.closing());
        assert!(!m.close_if_outside_monitor(p, 1001.0));
    }

    let mut m = open_menu(3);
    m.click(m.center(), 1000.0);
    assert_eq!(m.mode(), Mode::Settings);
    assert!(m.close_if_outside_monitor(Point::new(2000.0, 540.0), 1001.0));
}

#[test]
fn press_on_the_menu_monitor_is_left_to_the_click_handler() {
    let mut m = open_menu(3);
    assert!(!m.close_if_outside_monitor(Point::new(10.0, 10.0), 1000.0));
    assert!(!m.closing());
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
        Point::new(px + 18.0 + 130.0, m.center().y - 177.0 + 74.0 + 10.0),
        1100.0,
    );
    assert!(e.save);
    assert_eq!(m.trigger_buttons, [272, 274]);
    let e = m.click(
        Point::new(
            px + 18.0 + 3.0 * 60.0 + 10.0,
            m.center().y - 177.0 + 184.0 + 10.0,
        ),
        1200.0,
    );
    assert!(e.save);
    assert_eq!(m.chord_ms, 240);
}

#[test]
fn settings_panel_switches_the_notifications_chord() {
    let mut m = open_menu(2);
    m.click(m.center(), 1000.0);
    let px = m.center().x + m.layout().plate + 24.0;
    let p = Point::new(px + 100.0, m.center().y - 177.0 + 112.0 + 10.0);
    let e = m.click(p, 1100.0);
    assert!(e.save);
    assert!(m.notifications_chord);
    assert_eq!(m.trigger_buttons, [273, 274]);
    m.click(p, 1200.0);
    assert!(!m.notifications_chord);
}

fn click_max_choice(m: &mut Menu, i: usize) -> rusty_radial_menu::menu::Effect {
    let px = m.center().x + m.layout().plate + 24.0;
    let y = m.center().y - 177.0 + 252.0 + 10.0;
    m.click(Point::new(px + 18.0 + i as f64 * 60.0 + 10.0, y), 1100.0)
}

#[test]
fn settings_panel_changes_max_entries() {
    let mut m = open_menu(7);
    m.click(m.center(), 1000.0);
    let slots = m.layout().slots.len();
    let e = click_max_choice(&mut m, 0);
    assert!(!e.save, "6 is below the 7 entries, so it is not offered");
    assert_eq!(m.max_actions, 10);
    let e = click_max_choice(&mut m, 2);
    assert!(e.save);
    assert_eq!(m.max_actions, 12);
    assert_eq!(m.actions.len(), 7);
    assert_eq!(m.layout().slots.len(), slots);
    let e = click_max_choice(&mut m, 3);
    assert!(e.save);
    assert_eq!(m.max_actions, 18);
}

#[test]
fn plus_is_hidden_at_max_entries() {
    let mut m = Menu::new(Style::default());
    m.actions = (0..6)
        .map(|i| action(&format!("A{i}"), "terminal", &format!("cmd{i}")))
        .collect();
    m.max_actions = 6;
    m.open(Point::new(960.0, 540.0), MON, 0.0);
    assert_eq!(m.layout().slots.len(), 6);
    m.max_actions = 8;
    m.open(Point::new(960.0, 540.0), MON, 0.0);
    assert_eq!(m.layout().slots.len(), 7);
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
fn dragging_moves_an_entry_between_the_rings() {
    let mut m = open_menu(9);
    m.click(m.center(), 1000.0);
    m.click(m.slot_pos(0), 1100.0);
    m.pointer_move(m.slot_pos(7));
    let e = m.release(m.slot_pos(7), 1150.0);
    assert!(e.save);
    assert_eq!(
        labels(&m),
        ["A1", "A2", "A3", "A4", "A5", "A6", "A7", "A0", "A8"]
    );
}

#[test]
fn dragging_onto_a_plus_alone_on_the_outer_ring_moves_to_the_end() {
    let mut m = open_menu(6);
    m.click(m.center(), 1000.0);
    m.click(m.slot_pos(0), 1100.0);
    m.pointer_move(m.slot_pos(6));
    m.release(m.slot_pos(6), 1150.0);
    assert_eq!(labels(&m), ["A1", "A2", "A3", "A4", "A5", "A0"]);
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
    assert_eq!(e.run.map(|a| a.exec).as_deref(), Some("cmd1"));
    assert_eq!(labels(&m), ["A0", "A1", "A2"]);
}

#[test]
fn launcher_is_the_last_add_choice_when_installed() {
    let home = std::env::temp_dir().join(format!("radial-menu-home-{}", std::process::id()));
    let bin = home.join(".local/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("rusty-universal-search-wrapped"), "").unwrap();
    // No other test in this binary reads HOME.
    std::env::set_var("HOME", &home);

    let mut m = open_menu(1);
    m.click(m.slot_pos(1), 1000.0);
    m.tick(2000.0);
    let e = m.click(m.slot_pos(4), 2000.0);
    std::fs::remove_dir_all(&home).unwrap();

    assert!(e.save);
    assert_eq!(m.mode(), Mode::Main);
    assert_eq!(m.actions.len(), 2);
    assert_eq!(m.actions[1].label, "Launcher");
    assert_eq!(m.actions[1].icon, "search");
}

fn render_with_count(exec: &str, count: u32) -> Vec<u8> {
    let mut m = Menu::new(Style::default());
    m.actions = vec![action("Entry", "terminal", exec)];
    m.notification_count = count;
    m.open(Point::new(960.0, 540.0), MON, 0.0);
    m.tick(1000.0);
    let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 1920, 1080).unwrap();
    let cr = cairo::Context::new(&surf).unwrap();
    m.draw(&cr, 1.0);
    drop(cr);
    let pixels = surf.data().unwrap().to_vec();
    pixels
}

#[test]
fn count_badge_is_drawn_only_on_the_notifications_entry() {
    let exec = "rusty-de --toggle-notifications";
    assert!(render_with_count(exec, 0) != render_with_count(exec, 3));
    assert!(render_with_count("cmd", 0) == render_with_count("cmd", 3));
}

fn render_speaker(status: Option<(f64, Level)>) -> Vec<u8> {
    let mut m = Menu::new(Style::default());
    m.actions = vec![Action {
        status: "speaker".into(),
        ..action("Sound", "terminal", "cmd")
    }];
    if let Some((progress, level)) = status {
        m.statuses.insert(
            "speaker".into(),
            Status {
                icon: "terminal".into(),
                progress,
                level,
                text: "45%".into(),
            },
        );
    }
    m.open(Point::new(960.0, 540.0), MON, 0.0);
    m.tick(1000.0);
    let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 1920, 1080).unwrap();
    let cr = cairo::Context::new(&surf).unwrap();
    m.draw(&cr, 1.0);
    drop(cr);
    let pixels = surf.data().unwrap().to_vec();
    pixels
}

#[test]
fn status_ring_follows_the_progress_and_level() {
    let quiet = render_speaker(Some((0.2, Level::Normal)));
    assert!(quiet != render_speaker(None));
    assert!(quiet != render_speaker(Some((0.8, Level::Normal))));
    assert!(quiet != render_speaker(Some((0.2, Level::Critical))));
}

#[test]
fn status_icon_choice_opens_its_own_ring() {
    let mut m = open_menu(1);
    m.click(m.slot_pos(1), 1000.0);
    m.tick(2000.0);
    m.click(m.slot_pos(3), 2000.0);
    assert_eq!(m.mode(), Mode::Status);
    m.key(Key::Escape, 2100.0);
    assert_eq!(m.mode(), Mode::Add);
}

fn render_with_layout(exec: &str, workspace: Option<(i64, &str)>) -> Vec<u8> {
    let mut m = Menu::new(Style::default());
    m.actions = vec![action("Toggle layout", "layout-tiling", exec)];
    m.workspace_layout = workspace.map(|(id, layout)| WorkspaceLayout {
        id,
        layout: layout.into(),
    });
    m.open(Point::new(960.0, 540.0), MON, 0.0);
    m.tick(1000.0);
    let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 1920, 1080).unwrap();
    let cr = cairo::Context::new(&surf).unwrap();
    m.draw(&cr, 1.0);
    drop(cr);
    let pixels = surf.data().unwrap().to_vec();
    pixels
}

#[test]
fn layout_entry_shows_the_layout() {
    let tiling = render_with_layout(TOGGLE_EXEC, Some((1, "dwindle")));
    assert!(tiling != render_with_layout(TOGGLE_EXEC, Some((1, "scrolling"))));
    assert!(tiling == render_with_layout(TOGGLE_EXEC, Some((2, "dwindle"))));
    assert!(render_with_layout("cmd", None) == render_with_layout("cmd", Some((1, "scrolling"))));
}

fn render_empty_app_search(accent: Color) -> Vec<u8> {
    let mut m = Menu::new(Style {
        accent,
        ..Style::default()
    });
    m.actions = vec![action("Entry", "terminal", "cmd")];
    m.set_apps(vec![app("t", "Terminal", "utilities-terminal", "alacritty")]);
    m.open(Point::new(960.0, 540.0), MON, 0.0);
    m.tick(1000.0);
    m.click(m.slot_pos(1), 1000.0);
    m.tick(2000.0);
    m.click(m.slot_pos(0), 2000.0);
    m.tick(3000.0);
    assert_eq!(m.mode(), Mode::Apps);
    let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 1920, 1080).unwrap();
    let cr = cairo::Context::new(&surf).unwrap();
    m.draw(&cr, 1.0);
    drop(cr);
    let pixels = surf.data().unwrap().to_vec();
    pixels
}

#[test]
fn empty_app_search_shows_the_caret() {
    let blue = Color::rgba(0.1, 0.2, 0.9, 1.0);
    assert!(render_empty_app_search(Style::default().accent) != render_empty_app_search(blue));
}

/// The (r, g, b) at `dx`, `dy` from the hub center.
fn hub_pixel(m: &mut Menu, dx: i32, dy: i32) -> (u8, u8, u8) {
    let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 1920, 1080).unwrap();
    let cr = cairo::Context::new(&surf).unwrap();
    m.draw(&cr, 1.0);
    drop(cr);
    let (x, y) = (m.center().x as i32 + dx, m.center().y as i32 + dy);
    let i = (y * surf.stride() + x * 4) as usize;
    let data = surf.data().unwrap();
    (data[i + 2], data[i + 1], data[i])
}

#[test]
fn hub_ring_is_filled_up_to_the_battery_charge() {
    let mut m = open_menu(3);
    let plain = hub_pixel(&mut m, 27, 0);
    m.statuses.insert(
        "battery".into(),
        Status {
            icon: "battery-level-50-symbolic".into(),
            progress: 0.5,
            level: Level::Critical,
            text: "50%".into(),
        },
    );
    let filled = hub_pixel(&mut m, 27, 0);
    let empty = hub_pixel(&mut m, -28, 0);
    assert!(filled.0 > empty.0 + 30, "{filled:?} {empty:?}");
    assert!(filled.0 > 2 * filled.1, "{filled:?}");
    assert!(plain.0.abs_diff(plain.1) < 5, "{plain:?}");

    m.click(m.center(), 1000.0);
    assert_eq!(m.mode(), Mode::Settings);
    assert_eq!(hub_pixel(&mut m, 27, 0), plain);
}

fn status_menu(id: &str, progress: f64, level: Level) -> Menu {
    let mut m = Menu::new(Style::default());
    m.actions = vec![Action {
        status: id.into(),
        ..action("Status", "terminal", "cmd")
    }];
    m.statuses.insert(
        id.into(),
        Status {
            icon: "terminal".into(),
            progress,
            level,
            text: String::new(),
        },
    );
    m.open(Point::new(960.0, 540.0), MON, 0.0);
    m.tick(1000.0);
    m
}

#[test]
fn wheel_over_the_sound_entry_steps_its_volume() {
    let mut m = status_menu("speaker", 0.3, Level::Normal);
    assert_eq!(m.scroll_status(-1.0), None);

    m.pointer_move(m.slot_pos(0));
    assert_eq!(
        m.scroll_status(-1.0).as_deref(),
        Some("wpctl set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ 5%+")
    );
    assert_eq!(m.statuses["speaker"].text, "50%");
    assert!((m.statuses["speaker"].progress - 50.0 / 150.0).abs() < 1e-9);
    assert_eq!(
        m.scroll_status(1.0).as_deref(),
        Some("wpctl set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ 5%-")
    );
    assert_eq!(m.statuses["speaker"].text, "45%");
    assert!(m.visible() && !m.closing());
}

#[test]
fn wheel_keeps_the_microphone_within_its_limit_and_muted() {
    let mut m = status_menu("microphone", 0.98, Level::Critical);
    m.pointer_move(m.slot_pos(0));
    assert_eq!(
        m.scroll_status(-1.0).as_deref(),
        Some("wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SOURCE@ 5%+")
    );
    assert_eq!(m.statuses["microphone"].text, "Muted (100%)");
    assert_eq!(m.statuses["microphone"].progress, 1.0);
}

#[test]
fn wheel_over_the_brightness_entry_never_turns_the_screen_off() {
    let mut m = status_menu("brightness", 0.7, Level::Normal);
    m.pointer_move(m.slot_pos(0));
    assert_eq!(
        m.scroll_status(-1.0).as_deref(),
        Some("brightnessctl -q -c backlight set 75%")
    );
    assert_eq!(m.statuses["brightness"].text, "75%");
    for _ in 0..30 {
        m.scroll_status(1.0);
    }
    assert_eq!(
        m.scroll_status(1.0).as_deref(),
        Some("brightnessctl -q -c backlight set 5%")
    );
    assert_eq!(m.statuses["brightness"].text, "5%");
}

#[test]
fn wheel_ignores_statuses_that_only_report_a_level() {
    let mut m = status_menu("battery", 0.5, Level::Normal);
    m.pointer_move(m.slot_pos(0));
    assert_eq!(m.scroll_status(-1.0), None);
    assert_eq!(m.statuses["battery"].progress, 0.5);
}
