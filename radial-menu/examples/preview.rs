//! Renders menu frames to PNG files for visual checks: cargo run --example preview -- <dir>

use rusty_radial_menu::config::Action;
use rusty_radial_menu::layout::{Point, Rect};
use rusty_radial_menu::menu::{Color, Menu, Style};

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

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let style = Style {
        accent: Color::rgba(0.914, 0.329, 0.125, 1.0),
        font: "Ubuntu".into(),
        icon_theme: String::new(),
        ..Style::default()
    };
    let a = |l: &str, i: &str, e: &str| Action {
        label: l.into(),
        icon: i.into(),
        exec: e.into(),
    };
    let actions = vec![
        a("Terminal", "Alacritty", "alacritty"),
        a("Files", "org.gnome.Nautilus", "nautilus"),
        a("Chrome", "google-chrome", "google-chrome"),
        a("Lock screen", "lock", "loginctl lock-session"),
        a("Screenshot", "screenshot", "rusty-screenshot"),
        a("Suspend", "suspend", "systemctl suspend"),
    ];
    let mon = Rect::new(0.0, 0.0, 900.0, 640.0);
    let mut m = Menu::new(style);
    m.actions = actions;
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
}
