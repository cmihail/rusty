use gdk4::Display;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box, EventControllerKey, GestureClick, Label,
    Orientation, PolicyType, ScrolledWindow,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::OnceCell;
use std::rc::Rc;

use crate::service::hyprland::Hyprland;
use crate::service::notifications::Notifications as NotificationsService;
use crate::widget::notifications::Notifications;

const PANEL_WIDTH: i32 = 380;
const MAX_LIST_HEIGHT: i32 = 600;
/// Smallest gap kept between the panel and the monitor's edges.
pub const EDGE_GAP: i32 = 12;

thread_local! {
    static PANEL: OnceCell<Rc<NotificationsPanel>> = const { OnceCell::new() };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Top-left corner, relative to the monitor, of a panel centered on the cursor and kept inside
/// the monitor. `cursor` is in global layout coordinates.
pub fn panel_origin(cursor: (i32, i32), monitor: Rect, size: (i32, i32)) -> (i32, i32) {
    let axis = |cursor: i32, start: i32, extent: i32, size: i32| {
        let max = (extent - size - EDGE_GAP).max(EDGE_GAP);
        (cursor - start - size / 2).clamp(EDGE_GAP, max)
    };
    (
        axis(cursor.0, monitor.x, monitor.width, size.0),
        axis(cursor.1, monitor.y, monitor.height, size.1),
    )
}

/// The monitor holding `point`, or the first one.
pub fn monitor_at(monitors: &[Rect], point: (i32, i32)) -> Option<usize> {
    monitors
        .iter()
        .position(|m| {
            point.0 >= m.x && point.0 < m.x + m.width && point.1 >= m.y && point.1 < m.y + m.height
        })
        .or(if monitors.is_empty() { None } else { Some(0) })
}

struct NotificationsPanel {
    window: ApplicationWindow,
    panel: Box,
    empty: Label,
}

pub fn init(app: &Application) {
    let panel = NotificationsPanel::new(app);
    PANEL.with(|cell| {
        let _ = cell.set(panel);
    });
}

/// Shows the panel at the cursor, or hides it when it is already open.
pub fn toggle() {
    PANEL.with(|cell| {
        if let Some(panel) = cell.get() {
            if panel.window.is_visible() {
                panel.window.set_visible(false);
            } else {
                panel.show();
            }
        }
    });
}

impl NotificationsPanel {
    fn new(app: &Application) -> Rc<Self> {
        let window = ApplicationWindow::builder()
            .application(app)
            .decorated(false)
            .visible(false)
            .build();
        window.init_layer_shell();
        window.set_layer(Layer::Overlay);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.set_namespace(Some("NotificationsPanel"));
        window.add_css_class("NotificationsPanel");

        let (panel, empty, scrolled) = build_content();
        // Start alignment and margins place the panel at its natural size. A Fixed would
        // give it its minimum size, which cuts the scrolled list down to almost nothing.
        panel.set_halign(Align::Start);
        panel.set_valign(Align::Start);
        window.set_child(Some(&panel));

        let this = Rc::new(Self {
            window,
            panel,
            empty,
        });
        scrolled.set_child(Some(this.build_list().widget()));
        this.connect_close_handlers();
        this
    }

    fn build_list(self: &Rc<Self>) -> Notifications {
        let refresh = {
            let weak = Rc::downgrade(self);
            move || {
                if let Some(this) = weak.upgrade() {
                    this.refresh_empty();
                }
            }
        };
        let hide = {
            let window = self.window.downgrade();
            move || {
                if let Some(window) = window.upgrade() {
                    window.set_visible(false);
                }
            }
        };
        // Dismissing the last card leaves nothing to look at, so close the panel with it.
        let emptied = {
            let refresh = refresh.clone();
            let hide = hide.clone();
            move || {
                refresh();
                hide();
            }
        };
        Notifications::new(
            |notification| notification.app_name.clone(),
            true,
            false,
            Some(hide),
            Some(refresh),
            Some(emptied),
        )
    }

    fn connect_close_handlers(self: &Rc<Self>) {
        let keys = EventControllerKey::new();
        let window = self.window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk4::Key::Escape {
                if let Some(window) = window.upgrade() {
                    window.set_visible(false);
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        self.window.add_controller(keys);

        // The window covers the monitor, so a click outside the panel lands on it. An empty
        // panel has nothing to click, so any click closes it.
        let click = GestureClick::new();
        click.set_button(0);
        let weak = Rc::downgrade(self);
        click.connect_pressed(move |_, _, x, y| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            let inside = this
                .panel
                .compute_bounds(&this.window)
                .is_some_and(|b| b.contains_point(&gtk4::graphene::Point::new(x as f32, y as f32)));
            if !inside || this.empty.is_visible() {
                this.window.set_visible(false);
            }
        });
        self.window.add_controller(click);
    }

    fn refresh_empty(&self) {
        let empty = NotificationsService::instance().notifications().is_empty();
        self.empty.set_visible(empty);
    }

    fn show(&self) {
        self.refresh_empty();

        let monitors = gdk_monitors();
        let rects: Vec<Rect> = monitors.iter().map(|(_, r)| *r).collect();
        let cursor = Hyprland::instance().and_then(|h| h.cursor_position());
        let point = cursor.unwrap_or_default();
        let Some(index) = monitor_at(&rects, point) else {
            return;
        };
        let (monitor, rect) = &monitors[index];
        self.window.set_monitor(Some(monitor));

        // measure() counts margins, so clear the ones left from the last show.
        self.panel.set_margin_start(0);
        self.panel.set_margin_top(0);
        let (_, width, _, _) = self.panel.measure(Orientation::Horizontal, -1);
        let (_, height, _, _) = self.panel.measure(Orientation::Vertical, width);
        let center = cursor.unwrap_or((rect.x + rect.width / 2, rect.y + rect.height / 2));
        let (x, y) = panel_origin(center, *rect, (width, height));
        self.panel.set_margin_start(x);
        self.panel.set_margin_top(y);

        self.window.set_visible(true);
    }
}

fn gdk_monitors() -> Vec<(gdk4::Monitor, Rect)> {
    let Some(display) = Display::default() else {
        return Vec::new();
    };
    let list = display.monitors();
    (0..list.n_items())
        .filter_map(|i| list.item(i)?.downcast::<gdk4::Monitor>().ok())
        .map(|monitor| {
            let g = monitor.geometry();
            let rect = Rect {
                x: g.x(),
                y: g.y(),
                width: g.width(),
                height: g.height(),
            };
            (monitor, rect)
        })
        .collect()
}

/// The panel box, its empty-state label and the scrolled area that holds the list.
fn build_content() -> (Box, Label, ScrolledWindow) {
    let panel = Box::new(Orientation::Vertical, 0);
    panel.add_css_class("NotificationsPanelContent");
    panel.set_size_request(PANEL_WIDTH, -1);

    let empty = Label::new(Some("No notifications"));
    empty.add_css_class("NotificationsPanelEmpty");
    panel.append(&empty);

    let scrolled = ScrolledWindow::new();
    scrolled.set_hscrollbar_policy(PolicyType::Never);
    scrolled.set_vscrollbar_policy(PolicyType::Automatic);
    scrolled.set_propagate_natural_height(true);
    scrolled.set_max_content_height(MAX_LIST_HEIGHT);
    panel.append(&scrolled);

    (panel, empty, scrolled)
}
