//! Renders menu frames to PNG files for visual checks: cargo run --example preview -- <dir>

use rusty_radial_menu::config::Action;
use rusty_radial_menu::layout::{Point, Rect};
use rusty_radial_menu::menu::{Color, Menu, Style};
use rusty_radial_menu::presets::status_presets;
use rusty_radial_menu::status::{from_reply, StatusEntry};

fn shot(m: &mut Menu, now: f64, path: &str) {
    m.tick(now);
    let surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 900, 640).unwrap();
    let cr = cairo::Context::new(&surf).unwrap();
    cr.set_source_rgb(0.08, 0.08, 0.08);
    cr.paint().unwrap();
    m.draw(&cr, 1.0);
    drop(cr);
    surf.write_to_png(&mut std::fs::File::create(path).unwrap())
        .unwrap();
}

fn sample_actions() -> Vec<Action> {
    let a = |l: &str, i: &str, e: &str| Action {
        label: l.into(),
        icon: i.into(),
        exec: e.into(),
        ..Default::default()
    };
    vec![
        a("Terminal", "Alacritty", "alacritty"),
        a("Files", "org.gnome.Nautilus", "nautilus"),
        a("Chrome", "google-chrome", "google-chrome"),
        a("Lock screen", "lock", "loginctl lock-session"),
        a("Screenshot", "screenshot", "rusty-screenshot"),
        a("Suspend", "suspend", "systemctl suspend"),
    ]
}

fn sample_statuses() -> Vec<StatusEntry> {
    [
        (
            "notifications",
            "preferences-system-notifications-symbolic",
            0.3,
            "warning",
            "3 notifications",
        ),
        (
            "speaker",
            "audio-volume-medium-symbolic",
            0.3,
            "normal",
            "45%",
        ),
        (
            "microphone",
            "microphone-sensitivity-muted-symbolic",
            0.8,
            "critical",
            "Muted (80%)",
        ),
        (
            "brightness",
            "display-brightness-high-symbolic",
            0.7,
            "normal",
            "70%",
        ),
        (
            "bluetooth",
            "bluetooth-active-symbolic",
            1.0,
            "normal",
            "Mouse 85%, Keyboard 90%",
        ),
        (
            "network",
            "network-wireless-signal-good-symbolic",
            0.7,
            "normal",
            "Wi-Fi Home",
        ),
        ("battery", "battery-level-50-symbolic", 0.5, "active", "50%"),
    ]
    .map(|(id, icon, p, level, text)| (id.into(), icon.into(), p, level.into(), text.into()))
    .into()
}

fn battery_shots(m: &mut Menu, dir: &str) {
    for (name, icon, progress, level, text) in [
        ("normal", "battery-level-90-symbolic", 0.82, "normal", "82%"),
        (
            "warning",
            "battery-level-40-symbolic",
            0.34,
            "warning",
            "34%",
        ),
        (
            "critical",
            "battery-level-20-symbolic",
            0.14,
            "critical",
            "14%",
        ),
        (
            "charging",
            "battery-level-90-charging-symbolic",
            1.0,
            "normal",
            "100%",
        ),
    ] {
        m.statuses = from_reply(vec![(
            "battery".into(),
            icon.into(),
            progress,
            level.into(),
            text.into(),
        )]);
        shot(m, 6400.0, &format!("{dir}/battery_{name}.png"));
    }
    m.pointer_move(m.center());
    m.tick(6500.0);
    shot(m, 7000.0, &format!("{dir}/battery_hover.png"));
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let style = Style {
        accent: Color::rgba(0.914, 0.329, 0.125, 1.0),
        font: "Ubuntu".into(),
        icon_theme: String::new(),
        ..Style::default()
    };
    let mon = Rect::new(0.0, 0.0, 900.0, 640.0);
    let mut m = Menu::new(style);
    m.actions = sample_actions();
    m.time = "14:32".into();
    m.open(Point::new(450.0, 300.0), mon, 0.0);
    shot(&mut m, 80.0, &format!("{dir}/opening_080.png"));
    shot(&mut m, 1000.0, &format!("{dir}/ring.png"));
    m.pointer_move(m.slot_pos(1));
    shot(&mut m, 1300.0, &format!("{dir}/hover.png"));
    m.click(m.center(), 1400.0);
    shot(&mut m, 2400.0, &format!("{dir}/settings.png"));
    m.click(m.slot_pos(0), 2410.0);
    let held = m.slot_pos(2);
    m.pointer_move(Point::new(held.x + 10.0, held.y - 14.0));
    shot(&mut m, 2450.0, &format!("{dir}/dragging.png"));
    m.release(held, 2460.0);
    m.actions.rotate_right(1);
    m.click(m.center(), 2500.0);
    m.click(m.slot_pos(6), 2600.0);
    shot(&mut m, 3600.0, &format!("{dir}/add.png"));
    m.click(m.slot_pos(0), 3700.0);
    shot(&mut m, 4700.0, &format!("{dir}/apps.png"));

    let others = std::mem::take(&mut m.actions);
    m.actions = status_presets().into_iter().map(|p| p.action).collect();
    m.actions.extend(others);
    m.statuses = from_reply(sample_statuses());
    m.notification_count = 3;
    m.open(Point::new(450.0, 300.0), mon, 5000.0);
    m.tick(6000.0);
    m.pointer_move(m.slot_pos(1));
    shot(&mut m, 6300.0, &format!("{dir}/status.png"));
    battery_shots(&mut m, &dir);
}
