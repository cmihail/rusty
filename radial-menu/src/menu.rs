//! The menu's state, animation, hit testing and drawing. Everything is in logical pixels relative
//! to the monitor, and nothing here depends on a window, so frames can be rendered offline.

use gtk4::cairo::{self, Context, RadialGradient};
use gtk4::pango;
use std::collections::HashMap;

use crate::apps::{filter_apps, DesktopApp};
use crate::config::Action;
use crate::icons::IconCache;
use crate::layout::{
    clamp_center, compute_layout, hit_test, slot_towards, unwrap_angle, Hit, Layout, Point, Rect,
    HUB_RADIUS, ITEM_SIZE,
};
use crate::notifications::{badge_text, opens_notifications};
use crate::presets::{
    builtin_icon, installed, launcher_preset, status_presets, system_presets, Preset,
};
use crate::status::{battery, control, status_id, Level, Status};
use crate::trigger::{other_chord, BUTTON_CHOICES};
use crate::workspace_layout::{WorkspaceLayout, TOGGLE_EXEC};

const OPEN_MS: f64 = 260.0;
const STAGGER_MS: f64 = 14.0;
const PLATE_OPEN_MS: f64 = 240.0;
const CLOSE_MS: f64 = 150.0;
const PICK_MS: f64 = 260.0;
const DIM_MS: f64 = 180.0;
const DIM_ALPHA: f64 = 0.32;
const HUB_SIZE: f64 = 56.0;
const HUB_RING_WIDTH: f64 = 2.5;
const BADGE_RADIUS: f64 = 7.5;
const BUILTIN_ICON_SIZE: f64 = 18.0;
const SLOT_BORDER_WIDTH: f64 = 1.5;
const PANEL_W: f64 = 272.0;
const APP_CELL_W: f64 = 84.0;
const APP_CELL_H: f64 = 92.0;
const APP_PAD: f64 = 16.0;
const APP_SEARCH_H: f64 = 40.0;
const APP_COLUMNS: usize = 6;
const APP_ROWS: usize = 4;
const DRAG_THRESHOLD: f64 = 6.0;
/// Larger outside edit mode, so a click whose hand drifts still runs the entry.
const MAIN_DRAG_THRESHOLD: f64 = 15.0;
const SETTINGS_PANEL_H: f64 = 354.0;

/// panel_hover of the notifications chord switch.
const NOTIFICATIONS_OPTION: usize = 9;
pub const WINDOW_CHOICES: [u32; 4] = [80, 120, 160, 240];
pub const MAX_ACTION_CHOICES: [usize; 4] = [6, 10, 12, 18];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Color {
    pub const fn rgba(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }
}

const TEXT: Color = Color::rgba(0.969, 0.969, 0.969, 1.0);
const TEXT_DIM: Color = Color::rgba(0.66, 0.66, 0.66, 1.0);
/// Theme glyphs are solid, so they need a darker shade than the outlined built-in icons to look
/// equally bright.
const STATUS_ICON: Color = Color::rgba(0.78, 0.78, 0.78, 1.0);
const RED: Color = Color::rgba(0.78, 0.086, 0.169, 1.0);
const BADGE_NEUTRAL: Color = Color::rgba(0.353, 0.353, 0.353, 1.0);
/// White is unreadable on the warning color.
const BADGE_DARK_TEXT: Color = Color::rgba(0.125, 0.063, 0.0, 1.0);

#[derive(Debug, Clone)]
pub struct Style {
    pub accent: Color,
    /// The notification badge's fill and the warning level, the theme's warning color as rusty-de's
    /// dock uses.
    pub warning: Color,
    pub critical: Color,
    pub active: Color,
    pub font: String,
    pub icon_theme: String,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            accent: Color::rgba(0.914, 0.329, 0.125, 1.0),
            warning: Color::rgba(0.976, 0.608, 0.067, 1.0),
            critical: Color::rgba(0.78, 0.086, 0.169, 1.0),
            active: Color::rgba(0.149, 0.635, 0.412, 1.0),
            font: "Sans".into(),
            icon_theme: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Main,
    Settings,
    Add,
    System,
    Status,
    Apps,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    Escape,
    Backspace,
    Enter,
    Char(char),
}

/// What the caller must do after an input event.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Effect {
    /// Entry whose command to spawn; the menu is closing.
    pub run: Option<Action>,
    /// Actions or settings changed, write the file.
    pub save: bool,
    /// A stub action was added, open it in the editor.
    pub edit_command: bool,
}

struct SlotItem {
    label: String,
    sub: String,
    icon: String,
    is_plus: bool,
    has_image: bool,
    badge: Option<String>,
    status: Option<Status>,
}

impl SlotItem {
    fn new(label: &str, sub: &str, icon: &str) -> Self {
        Self {
            label: label.into(),
            sub: sub.into(),
            icon: icon.into(),
            is_plus: false,
            has_image: false,
            badge: None,
            status: None,
        }
    }

    /// Draws the live status in place of the icon.
    fn with_status(mut self, status: Option<&Status>) -> Self {
        if let Some(s) = status {
            self.icon = s.icon.clone();
            self.sub = s.text.clone();
            self.has_image = true;
            self.status = Some(s.clone());
        }
        self
    }

    /// Draws the current layout in place of the icon.
    fn with_layout(mut self, workspace: Option<&WorkspaceLayout>) -> Self {
        if let Some(w) = workspace {
            self.icon = w.icon().into();
            self.sub = w.layout.clone();
            self.has_image = false;
        }
        self
    }
}

/// Where a slot is drawn this frame, before hover growth.
#[derive(Clone, Copy)]
struct Pose {
    x: f64,
    y: f64,
    s: f64,
    alpha: f64,
}

#[derive(Default, Clone, Copy)]
struct Anim {
    /// Displayed offset from the center.
    x: f64,
    y: f64,
    hover: f64,
    placed: bool,
}

/// A pressed entry. A drag moves it. A release without one runs it, or removes it in edit mode.
#[derive(Clone, Copy)]
struct Drag {
    index: usize,
    origin: usize,
    start: Point,
    moving: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum AppHover {
    None,
    Back,
    Cell(usize),
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// Overshoots slightly before settling, which reads as a spring.
fn ease_out_back(t: f64) -> f64 {
    let c1 = 1.70158 * 0.9;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn ease_in_quad(t: f64) -> f64 {
    t * t
}

fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}

/// Moves value towards target with time constant tau_ms, independent of frame rate.
fn approach(value: f64, target: f64, dt_ms: f64, tau_ms: f64) -> f64 {
    target + (value - target) * (-dt_ms / tau_ms).exp()
}

fn set_color(cr: &Context, c: Color, alpha_mul: f64) {
    cr.set_source_rgba(c.r, c.g, c.b, c.a * alpha_mul);
}

fn mix_white(c: Color, t: f64) -> (f64, f64, f64) {
    (
        1.0 + (c.r - 1.0) * t,
        1.0 + (c.g - 1.0) * t,
        1.0 + (c.b - 1.0) * t,
    )
}

fn rounded_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::PI;
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * PI / 2.0);
    cr.close_path();
}

fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

fn app_action(app: &DesktopApp) -> Action {
    Action {
        label: app.name.clone(),
        icon: if app.icon.is_empty() {
            "apps".into()
        } else {
            app.icon.clone()
        },
        exec: app.exec.clone(),
        status: String::new(),
    }
}

pub struct Menu {
    pub actions: Vec<Action>,
    pub trigger_buttons: [u32; 2],
    pub chord_ms: u32,
    pub notifications_chord: bool,
    pub max_actions: usize,
    /// Shown as a badge on the entry that opens the notifications panel.
    pub notification_count: u32,
    /// rusty-de's statuses by id. Empty when it is not running.
    pub statuses: HashMap<String, Status>,
    /// Shown in the hub, such as "14:32". The caller keeps it current.
    pub time: String,
    /// Shown on the entry that toggles the layout. None until Hyprland answers.
    pub workspace_layout: Option<WorkspaceLayout>,

    style: Style,
    icons: IconCache,
    layout: Layout,
    anim: Vec<Anim>,
    cursor: Point,
    center: Point,
    monitor: Rect,
    mode: Mode,
    visible: bool,
    closing: bool,
    picked: Option<usize>,
    hover: Hit,
    phase_start: f64,
    close_start: f64,
    last_tick: f64,
    wedge_angle: f64,
    wedge_target: f64,
    wedge_alpha: f64,
    wedge_ring: usize,
    hub_hover: f64,
    dim: f64,
    open_t: f64,
    close_t: f64,
    pointer: Point,

    apps: Vec<DesktopApp>,
    apps_loaded: bool,
    app_loader: Box<dyn Fn() -> Vec<DesktopApp>>,
    query: String,
    app_scroll: usize,
    app_hover: AppHover,
    /// Settings panel option under the pointer: 0..2 buttons, 9 notifications chord,
    /// 10..14 windows, 20..24 max entries.
    panel_hover: Option<usize>,
    drag: Option<Drag>,
}

impl Menu {
    pub fn new(style: Style) -> Self {
        let icons = IconCache::new(&style.icon_theme);
        Self {
            actions: Vec::new(),
            trigger_buttons: [273, 274],
            chord_ms: 80,
            notifications_chord: false,
            max_actions: 10,
            notification_count: 0,
            workspace_layout: None,
            statuses: HashMap::new(),
            time: String::new(),
            style,
            icons,
            layout: Layout::default(),
            anim: Vec::new(),
            cursor: Point::default(),
            center: Point::default(),
            monitor: Rect::default(),
            mode: Mode::Main,
            visible: false,
            closing: false,
            picked: None,
            hover: Hit::None,
            phase_start: 0.0,
            close_start: 0.0,
            last_tick: 0.0,
            wedge_angle: -90.0,
            wedge_target: -90.0,
            wedge_alpha: 0.0,
            wedge_ring: 0,
            hub_hover: 0.0,
            dim: 0.0,
            open_t: 0.0,
            close_t: 0.0,
            pointer: Point::default(),
            apps: Vec::new(),
            apps_loaded: false,
            app_loader: Box::new(|| {
                crate::apps::load_desktop_apps(&crate::apps::application_dirs())
            }),
            query: String::new(),
            app_scroll: 0,
            app_hover: AppHover::None,
            panel_hover: None,
            drag: None,
        }
    }

    pub fn visible(&self) -> bool {
        self.visible
    }
    pub fn closing(&self) -> bool {
        self.closing
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn layout(&self) -> &Layout {
        &self.layout
    }
    pub fn center(&self) -> Point {
        self.center
    }
    pub fn app_query(&self) -> &str {
        &self.query
    }
    /// 0..1, for the full-screen dim.
    pub fn dim_alpha(&self) -> f64 {
        self.dim
    }

    pub fn set_apps(&mut self, apps: Vec<DesktopApp>) {
        self.apps = apps;
        self.apps_loaded = true;
    }

    /// Slot position of item i in monitor coordinates.
    pub fn slot_pos(&self, i: usize) -> Point {
        let s = self.layout.slots[i];
        Point::new(self.center.x + s.x, self.center.y + s.y)
    }

    fn available_presets(&self) -> Vec<Preset> {
        system_presets()
            .into_iter()
            .filter(|p| {
                !self.actions.iter().any(|a| a.exec == p.action.exec) && installed(p.requires)
            })
            .collect()
    }

    fn available_statuses(&self) -> Vec<Preset> {
        status_presets()
            .into_iter()
            .filter(|p| {
                let id = status_id(&p.action);
                !self.actions.iter().any(|a| status_id(a) == id) && installed(p.requires)
            })
            .collect()
    }

    /// Kept last in the add ring so hiding it never moves the other choices.
    fn available_launcher(&self) -> Option<Action> {
        let p = launcher_preset();
        (!self.actions.iter().any(|a| a.exec == p.action.exec) && installed(p.requires))
            .then_some(p.action)
    }

    fn slot_items(&self) -> Vec<SlotItem> {
        match self.mode {
            Mode::Main | Mode::Settings => self.action_items(),
            Mode::Add => {
                let mut items = vec![
                    SlotItem::new("App", "pick an installed app", "apps"),
                    SlotItem::new("System action", "lock, suspend, screenshot", "power"),
                    SlotItem::new("Command", "opens the actions file in your editor", "code"),
                    SlotItem::new("Status icon", "sound, brightness, battery", "gauge"),
                ];
                if let Some(a) = self.available_launcher() {
                    items.push(SlotItem::new(&a.label, "universal search", &a.icon));
                }
                items
            }
            Mode::System => self
                .available_presets()
                .iter()
                .map(|p| {
                    SlotItem::new(
                        &p.action.label,
                        &shorten(&p.action.exec, 40),
                        &p.action.icon,
                    )
                })
                .collect(),
            Mode::Status => self
                .available_statuses()
                .iter()
                .map(|p| {
                    let a = &p.action;
                    SlotItem {
                        has_image: true,
                        ..SlotItem::new(&a.label, &shorten(&a.exec, 40), &a.icon)
                    }
                    .with_status(self.statuses.get(&a.status))
                })
                .collect(),
            Mode::Apps => Vec::new(),
        }
    }

    fn action_items(&self) -> Vec<SlotItem> {
        let mut items: Vec<SlotItem> = self
            .actions
            .iter()
            .map(|a| {
                let sub = if a.exec.is_empty() {
                    "no command yet".into()
                } else {
                    shorten(&a.exec, 40)
                };
                SlotItem {
                    has_image: builtin_icon(&a.icon).is_none(),
                    badge: opens_notifications(&a.exec)
                        .then(|| badge_text(self.notification_count))
                        .flatten(),
                    ..SlotItem::new(&a.label, &sub, &a.icon)
                }
                .with_status(status_id(a).and_then(|id| self.statuses.get(id)))
                .with_layout(
                    self.workspace_layout
                        .as_ref()
                        .filter(|_| a.exec == TOGGLE_EXEC),
                )
            })
            .collect();
        if self.actions.len() < self.max_actions {
            items.push(SlotItem {
                is_plus: true,
                ..SlotItem::new("Add action", "", "plus")
            });
        }
        items
    }

    fn relayout(&mut self) {
        let n = self.slot_items().len();
        self.layout = compute_layout(n.max(1));
        self.layout.slots.truncate(n);
        self.center = clamp_center(&self.layout, self.cursor, self.monitor);
        if self.mode == Mode::Apps {
            let p = self.apps_panel_size();
            let m = self.monitor;
            self.center.x = self.cursor.x.clamp(
                m.x + p.0 / 2.0 + 12.0,
                (m.x + p.0 / 2.0 + 12.0).max(m.x + m.w - p.0 / 2.0 - 12.0),
            );
            self.center.y = self.cursor.y.clamp(
                m.y + p.1 / 2.0 + 12.0,
                (m.y + p.1 / 2.0 + 12.0).max(m.y + m.h - p.1 / 2.0 - 12.0),
            );
        }
        self.anim.resize(self.layout.slots.len(), Anim::default());
    }

    pub fn open(&mut self, cursor: Point, monitor: Rect, now_ms: f64) {
        self.cursor = cursor;
        self.monitor = monitor;
        self.visible = true;
        self.closing = false;
        self.picked = None;
        self.query.clear();
        self.app_scroll = 0;
        self.dim = 0.0;
        self.last_tick = now_ms;
        self.anim.clear();
        self.switch_mode(Mode::Main, now_ms);
    }

    fn switch_mode(&mut self, mode: Mode, now_ms: f64) {
        self.mode = mode;
        self.hover = Hit::None;
        self.app_hover = AppHover::None;
        self.panel_hover = None;
        self.drag = None;
        self.wedge_alpha = 0.0;
        self.hub_hover = 0.0;
        self.open_t = 0.0;
        self.phase_start = now_ms;
        self.anim.clear();
        self.relayout();
    }

    pub fn close(&mut self, now_ms: f64, picked: Option<usize>) {
        if !self.visible || self.closing {
            return;
        }
        self.closing = true;
        self.close_start = now_ms;
        self.picked = picked;
        self.drag = None;
        self.hover = Hit::None;
        self.app_hover = AppHover::None;
    }

    /// Closes on a press at p beyond the menu's monitor. Returns whether it did.
    pub fn close_if_outside_monitor(&mut self, p: Point, now_ms: f64) -> bool {
        if !self.visible || self.closing || self.monitor.contains(p) {
            return false;
        }
        self.close(now_ms, None);
        true
    }

    fn hit_slot(&self, p: Point) -> Hit {
        if self.mode == Mode::Apps || self.layout.slots.is_empty() {
            return Hit::None;
        }
        hit_test(&self.layout, p.x - self.center.x, p.y - self.center.y)
    }

    /// Returns whether the menu must be redrawn.
    pub fn pointer_move(&mut self, p: Point) -> bool {
        if !self.visible || self.closing {
            return false;
        }
        self.pointer = p;

        if self.drag.is_some() {
            return self.drag_move(p);
        }

        if self.mode == Mode::Apps {
            let hover = self.app_hover_at(p);
            let changed = hover != self.app_hover;
            self.app_hover = hover;
            return changed;
        }

        let panel_hover = self.panel_hover_at(p);
        let panel_changed = panel_hover != self.panel_hover;
        self.panel_hover = panel_hover;

        let in_panel = self.mode == Mode::Settings && self.settings_panel().contains(p);
        let hit = if panel_hover.is_some() || in_panel {
            Hit::None
        } else {
            self.hit_slot(p)
        };
        if hit == self.hover {
            return panel_changed;
        }
        self.set_hover(hit);
        true
    }

    fn set_hover(&mut self, hit: Hit) {
        self.hover = hit;
        if let Hit::Slot(i) = hit {
            let slot = self.layout.slots[i];
            self.wedge_target = unwrap_angle(self.wedge_angle, slot.angle);
            if self.wedge_alpha < 0.05 {
                self.wedge_angle = self.wedge_target;
            }
            self.wedge_ring = slot.ring;
        }
    }

    fn dragging(&self) -> Option<usize> {
        self.drag.filter(|d| d.moving).map(|d| d.index)
    }

    fn drag_move(&mut self, p: Point) -> bool {
        let Some(mut d) = self.drag else {
            return false;
        };
        if !d.moving {
            let threshold = if self.mode == Mode::Settings {
                DRAG_THRESHOLD
            } else {
                MAIN_DRAG_THRESHOLD
            };
            if p.distance(d.start) < threshold {
                return false;
            }
            d.moving = true;
        }
        let target = self.drag_target(p, d.index);
        if target != d.index {
            let a = self.actions.remove(d.index);
            self.actions.insert(target, a);
            let anim = self.anim.remove(d.index);
            self.anim.insert(target, anim);
            d.index = target;
        }
        self.drag = Some(d);
        self.set_hover(Hit::Slot(target));
        true
    }

    /// The action slot whose direction is closest to p, on the ring p is over. The + slot is never
    /// a target.
    fn drag_target(&self, p: Point, current: usize) -> usize {
        let (dx, dy) = (p.x - self.center.x, p.y - self.center.y);
        let n = self.actions.len();
        if dx.hypot(dy) < HUB_RADIUS || n == 0 {
            return current;
        }
        // None when + is alone on the outer ring, which is past the last entry.
        slot_towards(&self.layout, n, dx, dy).unwrap_or(n - 1)
    }

    /// A primary-button release at p. Finishes a move, or runs or removes the pressed entry.
    pub fn release(&mut self, p: Point, now_ms: f64) -> Effect {
        let Some(d) = self.drag.take() else {
            return Effect::default();
        };
        if !self.visible || self.closing {
            return Effect::default();
        }
        if d.moving {
            self.hover = Hit::None;
            self.pointer_move(p);
            return Effect {
                save: d.index != d.origin,
                ..Default::default()
            };
        }
        if self.mode == Mode::Main {
            return self.run_action(d.index, now_ms);
        }
        if self.hit_slot(p) == Hit::Slot(d.index) {
            return self.remove_action(d.index, p);
        }
        Effect::default()
    }

    fn app_hover_at(&self, p: Point) -> AppHover {
        let mut hover = AppHover::None;
        for i in 0..self.visible_apps().len() {
            if self.app_cell_rect(i).contains(p) {
                hover = AppHover::Cell(i);
            }
        }
        if self.apps_back_rect().contains(p) {
            hover = AppHover::Back;
        }
        hover
    }

    fn panel_hover_at(&self, p: Point) -> Option<usize> {
        let mut panel_hover = None;
        if self.mode == Mode::Settings {
            for i in 0..BUTTON_CHOICES.len() {
                if self.settings_button_rect(i).contains(p) {
                    panel_hover = Some(i);
                }
            }
            if self.settings_notifications_rect().contains(p) {
                panel_hover = Some(NOTIFICATIONS_OPTION);
            }
            for i in 0..4 {
                if self.settings_window_rect(i).contains(p) {
                    panel_hover = Some(10 + i);
                }
                if self.max_action_choice_enabled(i) && self.settings_max_rect(i).contains(p) {
                    panel_hover = Some(20 + i);
                }
            }
        }
        panel_hover
    }

    fn add_action(&mut self, a: Action, now_ms: f64) -> Effect {
        self.actions.push(a);
        self.switch_mode(Mode::Main, now_ms);
        Effect {
            save: true,
            ..Default::default()
        }
    }

    /// A primary-button press at p.
    pub fn click(&mut self, p: Point, now_ms: f64) -> Effect {
        if !self.visible || self.closing {
            return Effect::default();
        }
        self.pointer_move(p);

        if self.mode == Mode::Apps {
            return self.click_apps(p, now_ms);
        }

        if self.mode == Mode::Settings {
            if let Some(h) = self.panel_hover {
                return self.pick_setting(h);
            }
            if self.settings_panel().contains(p) {
                return Effect::default();
            }
        }

        match self.hover {
            Hit::None => {
                self.close(now_ms, None);
                Effect::default()
            }
            Hit::Hub => {
                self.click_hub(now_ms);
                Effect::default()
            }
            Hit::Slot(i) => self.click_slot(i, p, now_ms),
        }
    }

    fn click_apps(&mut self, p: Point, now_ms: f64) -> Effect {
        match self.app_hover {
            AppHover::Back => self.switch_mode(Mode::Add, now_ms),
            AppHover::Cell(i) => {
                let action = app_action(self.visible_apps()[i]);
                return self.add_action(action, now_ms);
            }
            AppHover::None => {
                if !self.apps_panel().contains(p) {
                    self.close(now_ms, None);
                }
            }
        }
        Effect::default()
    }

    /// A limit below the current entry count is not offered, so no entry is ever dropped.
    fn max_action_choice_enabled(&self, i: usize) -> bool {
        MAX_ACTION_CHOICES[i] >= self.actions.len()
    }

    fn pick_setting(&mut self, h: usize) -> Effect {
        if h == NOTIFICATIONS_OPTION {
            self.notifications_chord = !self.notifications_chord;
        } else if h < 10 {
            self.trigger_buttons = BUTTON_CHOICES[h].1;
        } else if h < 20 {
            self.chord_ms = WINDOW_CHOICES[h - 10];
        } else {
            self.max_actions = MAX_ACTION_CHOICES[h - 20];
            self.relayout_in_place();
        }
        Effect {
            save: true,
            ..Default::default()
        }
    }

    fn click_hub(&mut self, now_ms: f64) {
        // Main and Settings show the same slots, so the ring stays where it is.
        match self.mode {
            Mode::Main => self.mode = Mode::Settings,
            Mode::Settings => self.mode = Mode::Main,
            Mode::System | Mode::Status => self.switch_mode(Mode::Add, now_ms),
            _ => self.switch_mode(Mode::Main, now_ms),
        }
    }

    fn click_slot(&mut self, idx: usize, p: Point, now_ms: f64) -> Effect {
        let items = self.slot_items();
        if idx >= items.len() {
            return Effect::default();
        }
        let is_plus = items[idx].is_plus;
        match self.mode {
            Mode::Main | Mode::Settings if is_plus => {
                self.switch_mode(Mode::Add, now_ms);
                Effect::default()
            }
            Mode::Main | Mode::Settings => {
                self.drag = Some(Drag {
                    index: idx,
                    origin: idx,
                    start: p,
                    moving: false,
                });
                Effect::default()
            }
            Mode::Add => self.click_add_choice(idx, now_ms),
            Mode::System => match self.available_presets().into_iter().nth(idx) {
                Some(preset) => self.add_action(preset.action, now_ms),
                None => Effect::default(),
            },
            Mode::Status => match self.available_statuses().into_iter().nth(idx) {
                Some(preset) => self.add_action(preset.action, now_ms),
                None => Effect::default(),
            },
            Mode::Apps => Effect::default(),
        }
    }

    fn run_action(&mut self, idx: usize, now_ms: f64) -> Effect {
        let mut e = Effect::default();
        let action = &self.actions[idx];
        if !action.exec.is_empty() {
            e.run = Some(action.clone());
        }
        self.close(now_ms, Some(idx));
        e
    }

    fn relayout_in_place(&mut self) {
        let before = self.center;
        self.relayout();
        // Keep slots sliding from where they were, even if the clamped center moved.
        for a in &mut self.anim {
            a.x += before.x - self.center.x;
            a.y += before.y - self.center.y;
        }
    }

    fn remove_action(&mut self, idx: usize, p: Point) -> Effect {
        self.actions.remove(idx);
        if idx < self.anim.len() {
            self.anim.remove(idx);
        }
        self.hover = Hit::None;
        self.relayout_in_place();
        self.pointer_move(p);
        Effect {
            save: true,
            ..Default::default()
        }
    }

    fn click_add_choice(&mut self, idx: usize, now_ms: f64) -> Effect {
        match idx {
            0 => {
                self.ensure_apps();
                self.switch_mode(Mode::Apps, now_ms);
            }
            1 => self.switch_mode(Mode::System, now_ms),
            2 => {
                self.actions.push(Action {
                    label: "New command".into(),
                    icon: "code".into(),
                    exec: String::new(),
                    status: String::new(),
                });
                self.close(now_ms, None);
                return Effect {
                    save: true,
                    edit_command: true,
                    ..Default::default()
                };
            }
            3 => self.switch_mode(Mode::Status, now_ms),
            _ => {
                if let Some(a) = self.available_launcher() {
                    return self.add_action(a, now_ms);
                }
            }
        }
        Effect::default()
    }

    pub fn key(&mut self, key: Key, now_ms: f64) -> Effect {
        let e = Effect::default();
        if !self.visible || self.closing {
            return e;
        }
        if key == Key::Escape {
            match self.mode {
                Mode::Apps | Mode::System | Mode::Status => self.switch_mode(Mode::Add, now_ms),
                Mode::Add | Mode::Settings => self.switch_mode(Mode::Main, now_ms),
                Mode::Main => self.close(now_ms, None),
            }
            return e;
        }
        if self.mode != Mode::Apps {
            return e;
        }
        match key {
            Key::Backspace => {
                self.query.pop();
                self.app_scroll = 0;
            }
            Key::Enter => {
                if let Some(app) = self.visible_apps().first() {
                    let action = app_action(app);
                    return self.add_action(action, now_ms);
                }
            }
            Key::Char(c) if !c.is_control() => {
                self.query.push(c);
                self.app_scroll = 0;
                self.app_hover = AppHover::None;
            }
            _ => {}
        }
        e
    }

    /// Returns whether the menu must be redrawn.
    pub fn scroll(&mut self, delta: f64) -> bool {
        if !self.visible || self.mode != Mode::Apps {
            return false;
        }
        self.ensure_apps();
        let total = filter_apps(&self.apps, &self.query).len();
        let rows = total.div_ceil(APP_COLUMNS);
        let max_row = rows.saturating_sub(APP_ROWS);
        let next = if delta > 0.0 {
            (self.app_scroll + 1).min(max_row)
        } else {
            self.app_scroll.saturating_sub(1)
        };
        let changed = next != self.app_scroll;
        self.app_scroll = next;
        if changed {
            self.pointer_move(self.pointer);
        }
        changed
    }

    /// Steps the level of the entry under the pointer. Returns the command that sets it, or None
    /// when the wheel does not change that entry.
    pub fn scroll_status(&mut self, delta: f64) -> Option<String> {
        if !self.visible || self.closing || self.mode != Mode::Main || self.drag.is_some() {
            return None;
        }
        let Hit::Slot(i) = self.hover else {
            return None;
        };
        if delta == 0.0 {
            return None;
        }
        let id = status_id(self.actions.get(i)?)?;
        let control = control(id)?;
        Some(self.statuses.get_mut(id)?.step(&control, delta < 0.0))
    }

    fn ensure_apps(&mut self) {
        if !self.apps_loaded {
            self.apps = (self.app_loader)();
            self.apps_loaded = true;
        }
    }

    fn visible_apps(&self) -> Vec<&DesktopApp> {
        filter_apps(&self.apps, &self.query)
            .into_iter()
            .skip(self.app_scroll * APP_COLUMNS)
            .take(APP_COLUMNS * APP_ROWS)
            .collect()
    }

    /// Advances animations. Returns true while anything is still moving.
    pub fn tick(&mut self, now_ms: f64) -> bool {
        if !self.visible {
            return false;
        }
        let dt = (now_ms - self.last_tick).max(0.0);
        self.last_tick = now_ms;

        if self.closing {
            return self.tick_closing(now_ms);
        }

        let t = now_ms - self.phase_start;
        self.open_t = clamp01(t / PLATE_OPEN_MS);
        self.dim = self.dim.max(DIM_ALPHA * clamp01(t / DIM_MS));
        let mut moving = self.open_t < 1.0 || self.dim < DIM_ALPHA;
        moving |= self.tick_slots(t, dt);
        moving |= self.tick_wedge_and_hub(dt);
        moving
    }

    fn tick_closing(&mut self, now_ms: f64) -> bool {
        let dur = if self.picked.is_some() {
            PICK_MS
        } else {
            CLOSE_MS
        };
        self.close_t = clamp01((now_ms - self.close_start) / dur);
        self.dim = DIM_ALPHA * (1.0 - self.close_t);
        if self.close_t >= 1.0 {
            self.visible = false;
            self.closing = false;
            self.dim = 0.0;
            return false;
        }
        true
    }

    fn tick_slots(&mut self, t: f64, dt: f64) -> bool {
        let mut moving = false;
        let dragging = self.dragging();
        let held = Point::new(
            self.pointer.x - self.center.x,
            self.pointer.y - self.center.y,
        );
        for (i, (a, slot)) in self.anim.iter_mut().zip(&self.layout.slots).enumerate() {
            if dragging == Some(i) {
                a.placed = true;
                a.x = held.x;
                a.y = held.y;
                a.hover = approach(a.hover, 1.0, dt, 35.0);
                moving |= (a.hover - 1.0).abs() > 0.01;
                continue;
            }
            let ti = clamp01((t - i as f64 * STAGGER_MS) / OPEN_MS);
            if !a.placed {
                if ti >= 1.0 {
                    a.placed = true;
                }
                a.x = slot.x * ease_out_back(ti);
                a.y = slot.y * ease_out_back(ti);
                moving |= ti < 1.0;
            } else {
                a.x = approach(a.x, slot.x, dt, 45.0);
                a.y = approach(a.y, slot.y, dt, 45.0);
                moving |= (a.x - slot.x).hypot(a.y - slot.y) > 0.3;
            }
            let target = if self.hover == Hit::Slot(i) { 1.0 } else { 0.0 };
            a.hover = approach(a.hover, target, dt, 35.0);
            moving |= (a.hover - target).abs() > 0.01;
        }
        moving
    }

    fn tick_wedge_and_hub(&mut self, dt: f64) -> bool {
        let wedge_target = if matches!(self.hover, Hit::Slot(_)) {
            1.0
        } else {
            0.0
        };
        let hub_target = if self.hover == Hit::Hub { 1.0 } else { 0.0 };
        self.wedge_alpha = approach(self.wedge_alpha, wedge_target, dt, 35.0);
        self.wedge_angle = approach(self.wedge_angle, self.wedge_target, dt, 40.0);
        self.hub_hover = approach(self.hub_hover, hub_target, dt, 35.0);
        (self.wedge_alpha - wedge_target).abs() > 0.01
            || (self.wedge_angle - self.wedge_target).abs() > 0.2
            || (self.hub_hover - hub_target).abs() > 0.01
    }

    fn settings_panel(&self) -> Rect {
        let h = SETTINGS_PANEL_H;
        let m = self.monitor;
        let mut x = self.center.x + self.layout.plate + 24.0;
        if x + PANEL_W > m.x + m.w - 8.0 {
            x = self.center.x - self.layout.plate - 24.0 - PANEL_W;
        }
        x = x.clamp(m.x + 8.0, (m.x + 8.0).max(m.x + m.w - PANEL_W - 8.0));
        let y = (self.center.y - h / 2.0).clamp(m.y + 16.0, (m.y + 16.0).max(m.y + m.h - h - 16.0));
        Rect::new(x, y, PANEL_W, h)
    }

    fn settings_button_rect(&self, i: usize) -> Rect {
        let p = self.settings_panel();
        let w = (PANEL_W - 36.0 - 6.0) / 2.0;
        Rect::new(
            p.x + 18.0 + i as f64 * (w + 6.0),
            p.y + 74.0,
            w,
            32.0,
        )
    }

    fn settings_notifications_rect(&self) -> Rect {
        let p = self.settings_panel();
        Rect::new(p.x + 18.0, p.y + 112.0, PANEL_W - 36.0, 32.0)
    }

    fn settings_window_rect(&self, i: usize) -> Rect {
        let p = self.settings_panel();
        let w = (PANEL_W - 36.0 - 18.0) / 4.0;
        Rect::new(p.x + 18.0 + i as f64 * (w + 6.0), p.y + 184.0, w, 32.0)
    }

    fn settings_max_rect(&self, i: usize) -> Rect {
        let r = self.settings_window_rect(i);
        Rect::new(r.x, r.y + 68.0, r.w, r.h)
    }

    fn apps_panel_size(&self) -> (f64, f64) {
        (
            APP_COLUMNS as f64 * APP_CELL_W + 2.0 * APP_PAD,
            APP_PAD + APP_SEARCH_H + 12.0 + APP_ROWS as f64 * APP_CELL_H + APP_PAD,
        )
    }

    fn apps_panel(&self) -> Rect {
        let (w, h) = self.apps_panel_size();
        Rect::new(self.center.x - w / 2.0, self.center.y - h / 2.0, w, h)
    }

    fn apps_back_rect(&self) -> Rect {
        let p = self.apps_panel();
        Rect::new(p.x + APP_PAD, p.y + APP_PAD, APP_SEARCH_H, APP_SEARCH_H)
    }

    fn app_cell_rect(&self, i: usize) -> Rect {
        let p = self.apps_panel();
        Rect::new(
            p.x + APP_PAD + (i % APP_COLUMNS) as f64 * APP_CELL_W,
            p.y + APP_PAD + APP_SEARCH_H + 12.0 + (i / APP_COLUMNS) as f64 * APP_CELL_H,
            APP_CELL_W,
            APP_CELL_H,
        )
    }

    fn font(&self, px: f64, bold: bool) -> pango::FontDescription {
        let mut desc = pango::FontDescription::from_string(&self.style.font);
        desc.set_absolute_size(px * pango::SCALE as f64);
        desc.set_weight(if bold {
            pango::Weight::Medium
        } else {
            pango::Weight::Normal
        });
        desc
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &self,
        cr: &Context,
        text: &str,
        x: f64,
        y: f64,
        max_w: f64,
        px: f64,
        bold: bool,
        c: Color,
        center: bool,
    ) {
        let layout = pangocairo::functions::create_layout(cr);
        layout.set_font_description(Some(&self.font(px, bold)));
        layout.set_text(text);
        if max_w > 0.0 {
            layout.set_width((max_w * pango::SCALE as f64) as i32);
            layout.set_ellipsize(pango::EllipsizeMode::End);
        }
        if center {
            layout.set_alignment(pango::Alignment::Center);
        }
        set_color(cr, c, 1.0);
        cr.move_to(
            if center && max_w > 0.0 {
                x - max_w / 2.0
            } else {
                x
            },
            y,
        );
        pangocairo::functions::show_layout(cr, &layout);
        // Text leaves a current point behind, which the next arc would join with a line.
        cr.new_path();
    }

    /// A pill in the warning color with `text` centered on (bx, by), ringed like the remove badge.
    fn draw_count_badge(&self, cr: &Context, text: &str, bx: f64, by: f64) {
        let half = (self.text_width(cr, text, 11.0, true) / 2.0 - BADGE_RADIUS + 3.0).max(0.0);
        draw_badge_pill(cr, bx, by, half, self.style.warning);
        self.draw_centered_text(cr, text, bx, by, 11.0, TEXT);
    }

    fn draw_centered_text(&self, cr: &Context, text: &str, x: f64, y: f64, px: f64, c: Color) {
        let layout = pangocairo::functions::create_layout(cr);
        layout.set_font_description(Some(&self.font(px, true)));
        layout.set_text(text);
        let (w, h) = layout.pixel_size();
        set_color(cr, c, 1.0);
        cr.move_to(x - w as f64 / 2.0, y - h as f64 / 2.0);
        pangocairo::functions::show_layout(cr, &layout);
        cr.new_path();
    }

    fn text_width(&self, cr: &Context, text: &str, px: f64, bold: bool) -> f64 {
        let layout = pangocairo::functions::create_layout(cr);
        layout.set_font_description(Some(&self.font(px, bold)));
        layout.set_text(text);
        layout.pixel_size().0 as f64
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_icon(
        &mut self,
        cr: &Context,
        name: &str,
        cx: f64,
        cy: f64,
        size: f64,
        scale: f64,
        stroke_hex: &str,
    ) {
        let px = ((size * scale).round() as i32).max(1);
        let Some(surf) = self
            .icons
            .get(name, px, stroke_hex)
            .or_else(|| self.icons.get("apps", px, stroke_hex))
        else {
            return;
        };
        let w = surf.width() as f64 / scale;
        let h = surf.height() as f64 / scale;
        let _ = cr.save();
        cr.translate(cx - w / 2.0, cy - h / 2.0);
        cr.scale(1.0 / scale, 1.0 / scale);
        let _ = cr.set_source_surface(&surf, 0.0, 0.0);
        let _ = cr.paint();
        let _ = cr.restore();
    }

    /// Draws the whole monitor-sized frame, dim included. `scale` is the surface scale, used to
    /// load icons at full resolution.
    pub fn draw(&mut self, cr: &Context, scale: f64) {
        if !self.visible {
            return;
        }
        if self.dim > 0.001 {
            cr.set_source_rgba(0.0, 0.0, 0.0, self.dim);
            let _ = cr.paint();
        }
        if self.mode == Mode::Apps {
            self.draw_apps_panel(cr, scale);
        } else {
            self.draw_ring(cr, scale);
        }
    }

    fn draw_ring(&mut self, cr: &Context, scale: f64) {
        let items = self.slot_items();
        let (plate_scale, plate_alpha) = self.plate_scale_alpha();
        self.draw_plate(cr, plate_scale, plate_alpha);

        // Slots.
        self.draw_slots(cr, scale, &items);

        // Hub.
        self.draw_hub(cr, scale, plate_alpha);

        // Label under the ring.
        let (main, sub) = self.ring_caption(&items);
        if !main.is_empty() && !self.closing && plate_alpha > 0.5 {
            self.draw_caption(cr, &main, &sub, plate_alpha);
        }

        if self.mode == Mode::Settings && !self.closing {
            self.draw_settings_panel(cr);
        }
    }

    fn plate_scale_alpha(&self) -> (f64, f64) {
        if self.closing {
            (1.0 - 0.4 * ease_in_quad(self.close_t), 1.0 - self.close_t)
        } else {
            (
                0.5 + 0.5 * ease_out_back(self.open_t),
                clamp01(self.open_t * 1.6),
            )
        }
    }

    fn draw_plate(&self, cr: &Context, plate_scale: f64, plate_alpha: f64) {
        use std::f64::consts::PI;
        // Plate with a soft shadow.
        let _ = cr.save();
        cr.translate(self.center.x, self.center.y);
        cr.scale(plate_scale, plate_scale);
        let r_plate = self.layout.plate;
        let shadow = RadialGradient::new(0.0, 8.0, r_plate - 6.0, 0.0, 8.0, r_plate + 30.0);
        shadow.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.45 * plate_alpha);
        shadow.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.0);
        let _ = cr.set_source(&shadow);
        cr.arc(0.0, 8.0, r_plate + 30.0, 0.0, 2.0 * PI);
        let _ = cr.fill();
        cr.arc(0.0, 0.0, r_plate, 0.0, 2.0 * PI);
        cr.set_source_rgba(0.125, 0.125, 0.125, 0.9 * plate_alpha);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08 * plate_alpha);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        // Hover wedge.
        if self.wedge_alpha > 0.01 && !self.closing && self.wedge_ring < self.layout.rings.len() {
            self.draw_hover_wedge(cr, plate_alpha);
        }
        let _ = cr.restore();
    }

    /// Expects the plate's transform, with the origin at the ring center.
    fn draw_hover_wedge(&self, cr: &Context, plate_alpha: f64) {
        let edit = self.mode == Mode::Settings;
        let ring = &self.layout.rings[self.wedge_ring];
        let half = (179.9f64).min(180.0 / ring.count as f64 - 1.2).to_radians();
        let a = self.wedge_angle.to_radians();
        cr.new_path();
        cr.arc(0.0, 0.0, ring.hit_outer, a - half, a + half);
        cr.arc_negative(0.0, 0.0, ring.hit_inner, a + half, a - half);
        cr.close_path();
        let red = edit && self.dragging().is_none();
        let wc = if red { RED } else { self.style.accent };
        let alpha = if red { 0.16 } else { 0.22 };
        cr.set_source_rgba(wc.r, wc.g, wc.b, alpha * self.wedge_alpha * plate_alpha);
        let _ = cr.fill();
    }

    fn draw_slots(&mut self, cr: &Context, scale: f64, items: &[SlotItem]) {
        let dragging = self.dragging();
        // The dragged entry is drawn last, above the ones it passes.
        let order = (0..items.len())
            .filter(|&i| Some(i) != dragging)
            .chain(dragging);
        for i in order {
            let Some(a) = self.anim.get(i).copied() else {
                continue;
            };
            let pose = self.slot_pose(i, a);
            if pose.alpha <= 0.01 {
                continue;
            }
            self.draw_slot(cr, scale, &items[i], pose, a.hover, dragging == Some(i));
        }
    }

    fn slot_pose(&self, i: usize, a: Anim) -> Pose {
        let (cx, cy) = (self.center.x, self.center.y);
        let t = clamp01((self.last_tick - self.phase_start - i as f64 * STAGGER_MS) / OPEN_MS);
        let (mut x, mut y) = (cx + a.x, cy + a.y);
        let mut s = if a.placed {
            1.0
        } else {
            0.2 + 0.8 * ease_out_back(t)
        };
        let mut alpha = if a.placed { 1.0 } else { clamp01(t * 1.6) };
        if self.closing {
            if self.picked == Some(i) {
                s = 1.0 + 0.35 * ease_out_cubic(self.close_t);
            } else {
                let e = ease_in_quad(self.close_t);
                x = cx + a.x * (1.0 - e);
                y = cy + a.y * (1.0 - e);
                s = 1.0 - 0.7 * e;
            }
            alpha = 1.0 - self.close_t;
        }
        Pose { x, y, s, alpha }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_slot(
        &mut self,
        cr: &Context,
        scale: f64,
        it: &SlotItem,
        pose: Pose,
        h: f64,
        dragged: bool,
    ) {
        let edit = self.mode == Mode::Settings;
        let (x, y) = (pose.x, pose.y);
        let mut s = pose.s;
        s *= 1.0 + 0.12 * h;
        let r = ITEM_SIZE / 2.0 * s;

        cr.push_group();
        self.draw_slot_disc(cr, it, x, y, r, h, dragged);

        let icon_size = s * if it.has_image && it.status.is_none() {
            ITEM_SIZE * 0.66
        } else {
            BUILTIN_ICON_SIZE
        };
        let stroke = match &it.status {
            Some(status) => {
                let color = self.level_color(status.level);
                cr.set_line_width(SLOT_BORDER_WIDTH);
                draw_status_ring(cr, x, y, r, status.progress, color, h);
                if status.level == Level::Normal && h <= 0.5 {
                    hex(STATUS_ICON)
                } else {
                    hex(color)
                }
            }
            None if h > 0.5 => "ffffff".into(),
            None => "f0f0f0".into(),
        };
        self.draw_icon(cr, &it.icon, x, y, icon_size, scale, &stroke);

        if edit && !it.is_plus && !dragged {
            draw_remove_badge(cr, x + r * 0.72, y - r * 0.72);
        } else if let (false, Some(text)) = (edit, &it.badge) {
            self.draw_count_badge(cr, text, x + r * 0.72, y - r * 0.72);
        }
        let _ = cr.pop_group_to_source();
        let _ = cr.paint_with_alpha(pose.alpha);
    }

    fn level_color(&self, level: Level) -> Color {
        match level {
            Level::Normal => TEXT,
            Level::Active => self.style.active,
            Level::Warning => self.style.warning,
            Level::Critical => self.style.critical,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_slot_disc(
        &self,
        cr: &Context,
        it: &SlotItem,
        x: f64,
        y: f64,
        r: f64,
        h: f64,
        dragged: bool,
    ) {
        use std::f64::consts::PI;
        let edit = self.mode == Mode::Settings && !dragged;
        cr.new_path();
        cr.arc(x, y, r, 0.0, 2.0 * PI);
        let hot = if edit && !it.is_plus {
            RED
        } else {
            self.style.accent
        };
        let (hr, hg, hb) = mix_white(hot, h);
        if it.is_plus {
            cr.set_source_rgba(hot.r, hot.g, hot.b, 0.9 * h);
            let _ = cr.fill_preserve();
            cr.set_dash(&[4.0, 3.0], 0.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.38 + 0.4 * h);
        } else {
            let hot_alpha = if it.has_image && !edit { 0.5 } else { 1.0 };
            cr.set_source_rgba(hr, hg, hb, 0.07 + (hot_alpha - 0.07) * h);
            let _ = cr.fill_preserve();
            if it.status.is_some() {
                // The status ring is the border.
                cr.new_path();
                return;
            }
            cr.set_source_rgba(hr, hg, hb, 0.13 + 0.87 * h);
        }
        cr.set_line_width(SLOT_BORDER_WIDTH);
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);
    }

    fn draw_hub(&mut self, cr: &Context, scale: f64, plate_alpha: f64) {
        use std::f64::consts::PI;
        let (cx, cy) = (self.center.x, self.center.y);
        let accent = self.style.accent;
        let mut hs = if self.closing {
            1.0 - 0.5 * ease_in_quad(self.close_t)
        } else {
            0.5 + 0.5 * ease_out_back(self.open_t)
        };
        let ha = plate_alpha;
        hs *= 1.0 + 0.08 * self.hub_hover;
        let h = self.hub_hover;
        cr.new_path();
        cr.arc(cx, cy, HUB_SIZE / 2.0 * hs, 0.0, 2.0 * PI);
        let base = 0.169;
        cr.set_source_rgba(
            base + (accent.r - base) * h,
            base + (accent.g - base) * h,
            base + (accent.b - base) * h,
            ha,
        );
        let _ = cr.fill_preserve();
        if self.mode == Mode::Main && battery(&self.statuses).is_some() {
            // The battery ring is the border.
            cr.new_path();
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.14 * ha);
            cr.set_line_width(1.5);
            let _ = cr.stroke();
        }
        cr.push_group();
        match self.mode {
            Mode::Main => {
                cr.translate(cx, cy);
                cr.scale(hs, hs);
                self.draw_clock(cr);
            }
            Mode::Settings => self.draw_icon(cr, "check", cx, cy, 20.0 * hs, scale, "f7f7f7"),
            _ => self.draw_icon(cr, "back", cx, cy, 20.0 * hs, scale, "f7f7f7"),
        }
        let _ = cr.pop_group_to_source();
        let _ = cr.paint_with_alpha(ha);
    }

    /// The time, with the battery charge as the hub's border and as a badge on its lower edge.
    /// Expects the origin at the hub center.
    fn draw_clock(&self, cr: &Context) {
        self.draw_centered_text(cr, &self.time, 0.0, 0.0, 17.0, TEXT);
        let Some(status) = battery(&self.statuses) else {
            return;
        };
        // The level colors do not stand out on the hub's accent fill.
        let color = if self.hub_hover > 0.5 {
            TEXT
        } else {
            self.level_color(status.level)
        };
        cr.set_line_width(HUB_RING_WIDTH);
        let r = HUB_SIZE / 2.0;
        draw_status_ring(cr, 0.0, 0.0, r, status.progress, color, self.hub_hover);
        self.draw_battery_badge(cr, status);
    }

    fn draw_battery_badge(&self, cr: &Context, status: &Status) {
        let y = HUB_SIZE / 2.0;
        let bolt_w = if status.charging() { 9.0 } else { 0.0 };
        let text_w = self.text_width(cr, &status.text, 11.0, true);
        let half = ((text_w + bolt_w) / 2.0 - BADGE_RADIUS + 5.0).max(0.0);
        let (fill, text_color) = match status.level {
            Level::Normal => (BADGE_NEUTRAL, TEXT),
            Level::Warning => (self.style.warning, BADGE_DARK_TEXT),
            level => (self.level_color(level), TEXT),
        };
        draw_badge_pill(cr, 0.0, y, half, fill);
        self.draw_centered_text(cr, &status.text, bolt_w / 2.0, y, 11.0, text_color);
        if status.charging() {
            draw_bolt(cr, -text_w / 2.0 - 1.0, y, text_color);
        }
    }

    fn ring_caption(&self, items: &[SlotItem]) -> (String, String) {
        let edit = self.mode == Mode::Settings;
        match self.hover {
            Hit::Hub => (
                match self.mode {
                    Mode::Main => "Menu settings",
                    Mode::Settings => "Done",
                    _ => "Back",
                }
                .into(),
                String::new(),
            ),
            Hit::Slot(i) if i < items.len() && self.dragging().is_some() => {
                (format!("Move {}", items[i].label), String::new())
            }
            Hit::Slot(i) if i < items.len() => {
                if edit && !items[i].is_plus {
                    (format!("Remove {}", items[i].label), String::new())
                } else {
                    (items[i].label.clone(), items[i].sub.clone())
                }
            }
            _ => (
                match self.mode {
                    Mode::Add => "Add an action",
                    Mode::System if items.is_empty() => {
                        "All system actions are already in the menu"
                    }
                    Mode::System => "Pick a system action",
                    Mode::Status if items.is_empty() => "All status icons are already in the menu",
                    Mode::Status => "Pick a status icon",
                    Mode::Settings => "Click an entry to remove it, drag it to move it",
                    _ => "",
                }
                .into(),
                String::new(),
            ),
        }
    }

    fn draw_caption(&self, cr: &Context, main: &str, sub: &str, plate_alpha: f64) {
        let (cx, cy) = (self.center.x, self.center.y);
        let sep_sub = format!("  ·  {sub}");
        let mw = self.text_width(cr, main, 13.0, true);
        let sw = if sub.is_empty() {
            0.0
        } else {
            self.text_width(cr, &sep_sub, 13.0, false)
        };
        let w = (mw + sw).min(420.0) + 28.0;
        let top = cy + self.layout.plate + 12.0;
        rounded_rect(cr, cx - w / 2.0, top, w, 30.0, 15.0);
        cr.set_source_rgba(0.078, 0.078, 0.078, 0.92 * plate_alpha);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.1 * plate_alpha);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
        let main_w = mw.min(420.0);
        self.draw_text(
            cr,
            main,
            cx - w / 2.0 + 14.0,
            top + 6.0,
            main_w + 1.0,
            13.0,
            true,
            TEXT,
            false,
        );
        if !sub.is_empty() && main_w < 420.0 {
            self.draw_text(
                cr,
                &sep_sub,
                cx - w / 2.0 + 14.0 + main_w,
                top + 6.0,
                420.0 - main_w,
                13.0,
                false,
                TEXT_DIM,
                false,
            );
        }
    }

    fn draw_settings_panel(&self, cr: &Context) {
        let p = self.settings_panel();
        rounded_rect(cr, p.x, p.y, p.w, p.h, 14.0);
        cr.set_source_rgba(0.11, 0.11, 0.11, 0.96);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.1);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        self.draw_text(
            cr,
            "Menu settings",
            p.x + 18.0,
            p.y + 18.0,
            p.w - 36.0,
            15.0,
            true,
            TEXT,
            false,
        );
        self.draw_settings_label(cr, p, 52.0, "Trigger (press both buttons)");
        self.draw_trigger_choices(cr);
        self.draw_settings_label(cr, p, 162.0, "Chord window (ms)");
        for (i, ms) in WINDOW_CHOICES.iter().enumerate() {
            self.draw_settings_option(
                cr,
                self.settings_window_rect(i),
                *ms == self.chord_ms,
                self.panel_hover == Some(10 + i),
                &ms.to_string(),
            );
        }
        self.draw_settings_label(cr, p, 230.0, "Max entries");
        self.draw_max_action_choices(cr);
        self.draw_settings_label(cr, p, 298.0, "Click an entry on the ring to remove it.");
        self.draw_settings_label(cr, p, 316.0, "Drag an entry to move it.");
    }

    fn draw_trigger_choices(&self, cr: &Context) {
        for (i, (label, codes)) in BUTTON_CHOICES.iter().enumerate() {
            self.draw_settings_option(
                cr,
                self.settings_button_rect(i),
                *codes == self.trigger_buttons,
                self.panel_hover == Some(i),
                label,
            );
        }
        let (label, _) = other_chord(self.trigger_buttons);
        self.draw_settings_option(
            cr,
            self.settings_notifications_rect(),
            self.notifications_chord,
            self.panel_hover == Some(NOTIFICATIONS_OPTION),
            &format!("{label} opens notifications"),
        );
    }

    fn draw_max_action_choices(&self, cr: &Context) {
        for (i, n) in MAX_ACTION_CHOICES.iter().enumerate() {
            let enabled = self.max_action_choice_enabled(i);
            if !enabled {
                cr.push_group();
            }
            self.draw_settings_option(
                cr,
                self.settings_max_rect(i),
                *n == self.max_actions,
                self.panel_hover == Some(20 + i),
                &n.to_string(),
            );
            if !enabled {
                let _ = cr.pop_group_to_source();
                let _ = cr.paint_with_alpha(0.35);
            }
        }
    }

    fn draw_settings_label(&self, cr: &Context, p: Rect, dy: f64, text: &str) {
        self.draw_text(
            cr,
            text,
            p.x + 18.0,
            p.y + dy,
            p.w - 36.0,
            12.0,
            false,
            TEXT_DIM,
            false,
        );
    }

    fn draw_settings_option(
        &self,
        cr: &Context,
        r: Rect,
        active: bool,
        hovered: bool,
        label: &str,
    ) {
        rounded_rect(cr, r.x, r.y, r.w, r.h, 8.0);
        if active {
            set_color(cr, self.style.accent, 1.0);
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, if hovered { 0.14 } else { 0.07 });
        }
        let _ = cr.fill();
        self.draw_text(
            cr,
            label,
            r.x + r.w / 2.0,
            r.y + 8.0,
            r.w,
            12.5,
            false,
            TEXT,
            true,
        );
    }

    fn draw_apps_panel(&mut self, cr: &Context, scale: f64) {
        let p = self.apps_panel();
        let (alpha, s) = if self.closing {
            (1.0 - self.close_t, 1.0 - 0.06 * ease_in_quad(self.close_t))
        } else {
            (
                clamp01(self.open_t * 1.6),
                0.94 + 0.06 * ease_out_back(self.open_t),
            )
        };

        cr.push_group();
        cr.translate(self.center.x, self.center.y);
        cr.scale(s, s);
        cr.translate(-self.center.x, -self.center.y);

        draw_apps_backdrop(cr, p);

        // Back button and search field.
        let back = self.draw_apps_back_button(cr, scale);
        self.draw_apps_search(cr, scale, p, back);

        self.draw_app_cells(cr, scale, p);
        self.draw_apps_scrollbar(cr, p);

        let _ = cr.pop_group_to_source();
        let _ = cr.paint_with_alpha(alpha);
    }

    fn draw_apps_back_button(&mut self, cr: &Context, scale: f64) -> Rect {
        let back = self.apps_back_rect();
        rounded_rect(cr, back.x, back.y, back.w, back.h, 10.0);
        if self.app_hover == AppHover::Back {
            set_color(cr, self.style.accent, 1.0);
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.07);
        }
        let _ = cr.fill();
        self.draw_icon(
            cr,
            "back",
            back.x + back.w / 2.0,
            back.y + back.h / 2.0,
            20.0,
            scale,
            "f7f7f7",
        );
        back
    }

    fn draw_apps_search(&mut self, cr: &Context, scale: f64, p: Rect, back: Rect) {
        let field = Rect::new(
            back.x + back.w + 8.0,
            back.y,
            p.w - 2.0 * APP_PAD - back.w - 8.0,
            APP_SEARCH_H,
        );
        rounded_rect(cr, field.x, field.y, field.w, field.h, 10.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.07);
        let _ = cr.fill();
        self.draw_icon(
            cr,
            "search",
            field.x + 20.0,
            field.y + field.h / 2.0,
            18.0,
            scale,
            "a8a8a8",
        );
        self.draw_search_text(cr, field);
    }

    fn draw_search_text(&self, cr: &Context, field: Rect) {
        let caret_x = if self.query.is_empty() {
            field.x + 36.0
        } else {
            field.x + 39.0 + self.text_width(cr, &self.query, 14.0, false)
        };
        set_color(cr, self.style.accent, 1.0);
        cr.rectangle(caret_x, field.y + 10.0, 2.0, 20.0);
        let _ = cr.fill();
        if self.query.is_empty() {
            self.draw_text(
                cr,
                "Type to filter apps",
                field.x + 38.0,
                field.y + 11.0,
                field.w - 50.0,
                14.0,
                false,
                TEXT_DIM,
                false,
            );
        } else {
            self.draw_text(
                cr,
                &self.query,
                field.x + 38.0,
                field.y + 11.0,
                field.w - 50.0,
                14.0,
                false,
                TEXT,
                false,
            );
        }
    }

    fn visible_app_cells(&self) -> Vec<(String, String)> {
        self.visible_apps()
            .iter()
            .map(|a| {
                let icon = if a.icon.is_empty() {
                    "apps".to_string()
                } else {
                    a.icon.clone()
                };
                (a.name.clone(), icon)
            })
            .collect()
    }

    fn draw_app_cells(&mut self, cr: &Context, scale: f64, p: Rect) {
        let vis = self.visible_app_cells();
        if vis.is_empty() {
            let msg = if self.apps_loaded {
                "No app matches"
            } else {
                "Loading apps"
            };
            self.draw_text(
                cr,
                msg,
                p.x + p.w / 2.0,
                p.y + p.h / 2.0,
                p.w,
                14.0,
                false,
                TEXT_DIM,
                true,
            );
        }
        for (i, (name, icon)) in vis.iter().enumerate() {
            self.draw_app_cell(cr, scale, i, name, icon);
        }
    }

    fn draw_app_cell(&mut self, cr: &Context, scale: f64, i: usize, name: &str, icon: &str) {
        let accent = self.style.accent;
        let r = self.app_cell_rect(i);
        let hovered = self.app_hover == AppHover::Cell(i);
        if hovered || (i == 0 && !self.query.is_empty() && self.app_hover == AppHover::None) {
            rounded_rect(cr, r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0, 12.0);
            cr.set_source_rgba(
                accent.r,
                accent.g,
                accent.b,
                if hovered { 0.4 } else { 0.2 },
            );
            let _ = cr.fill();
        }
        self.draw_icon(cr, icon, r.x + r.w / 2.0, r.y + 32.0, 44.0, scale, "f0f0f0");
        self.draw_text(
            cr,
            name,
            r.x + r.w / 2.0,
            r.y + 62.0,
            r.w - 8.0,
            11.5,
            false,
            TEXT,
            true,
        );
    }

    fn draw_apps_scrollbar(&self, cr: &Context, p: Rect) {
        let total = filter_apps(&self.apps, &self.query).len();
        let rows = total.div_ceil(APP_COLUMNS);
        if rows > APP_ROWS {
            let track_h = APP_ROWS as f64 * APP_CELL_H - 8.0;
            let top = p.y + APP_PAD + APP_SEARCH_H + 16.0;
            let thumb_h = (track_h * APP_ROWS as f64 / rows as f64).max(24.0);
            let thumb_y = top
                + (track_h - thumb_h) * self.app_scroll as f64 / (rows - APP_ROWS).max(1) as f64;
            rounded_rect(cr, p.x + p.w - 8.0, thumb_y, 3.0, thumb_h, 1.5);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.25);
            let _ = cr.fill();
        }
    }
}

fn hex(c: Color) -> String {
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
}

/// A border at radius `r` in the current line width, with `progress` of it brighter, clockwise from
/// the top.
fn draw_status_ring(cr: &Context, x: f64, y: f64, r: f64, progress: f64, c: Color, hover: f64) {
    use std::f64::consts::PI;
    const EMPTY: f64 = 0.13;
    const FILLED: f64 = 0.38;
    cr.new_path();
    cr.arc(x, y, r, 0.0, 2.0 * PI);
    set_color(cr, c, EMPTY);
    let _ = cr.stroke();
    if progress > 0.001 {
        let top = -PI / 2.0;
        cr.arc(x, y, r, top, top + progress * 2.0 * PI);
        set_color(cr, c, FILLED + (1.0 - FILLED) * hover);
        let _ = cr.stroke();
    }
}

/// A horizontal pill: two half circles of `radius` whose centers are `half` from (cx, cy).
fn pill(cr: &Context, cx: f64, cy: f64, half: f64, radius: f64) {
    use std::f64::consts::PI;
    cr.new_sub_path();
    cr.arc(cx + half, cy, radius, -PI / 2.0, PI / 2.0);
    cr.arc(cx - half, cy, radius, PI / 2.0, 3.0 * PI / 2.0);
    cr.close_path();
}

/// A `fill` pill with a border in the plate's color, which separates it from what it overlaps.
fn draw_badge_pill(cr: &Context, bx: f64, by: f64, half: f64, fill: Color) {
    let plate = Color::rgba(0.125, 0.125, 0.125, 1.0);
    for (radius, color) in [(BADGE_RADIUS + 1.5, plate), (BADGE_RADIUS, fill)] {
        pill(cr, bx, by, half, radius);
        set_color(cr, color, 1.0);
        let _ = cr.fill();
    }
}

fn draw_bolt(cr: &Context, x: f64, y: f64, c: Color) {
    cr.new_path();
    for (dx, dy) in [
        (1.0, -5.0),
        (-3.0, 1.0),
        (0.0, 1.0),
        (-1.0, 5.0),
        (3.0, -1.0),
        (0.0, -1.0),
    ] {
        cr.line_to(x + dx, y + dy);
    }
    cr.close_path();
    set_color(cr, c, 1.0);
    let _ = cr.fill();
}

fn draw_remove_badge(cr: &Context, bx: f64, by: f64) {
    use std::f64::consts::PI;
    cr.arc(bx, by, 9.0, 0.0, 2.0 * PI);
    cr.set_source_rgba(0.125, 0.125, 0.125, 1.0);
    let _ = cr.fill();
    cr.arc(bx, by, 7.5, 0.0, 2.0 * PI);
    set_color(cr, RED, 1.0);
    let _ = cr.fill();
    cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
    cr.set_line_width(1.6);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.move_to(bx - 3.0, by - 3.0);
    cr.line_to(bx + 3.0, by + 3.0);
    cr.move_to(bx + 3.0, by - 3.0);
    cr.line_to(bx - 3.0, by + 3.0);
    let _ = cr.stroke();
}

fn draw_apps_backdrop(cr: &Context, p: Rect) {
    for i in 0..6 {
        let i = i as f64;
        rounded_rect(
            cr,
            p.x - i * 3.0,
            p.y - i * 3.0 + 10.0,
            p.w + i * 6.0,
            p.h + i * 6.0,
            16.0 + i * 3.0,
        );
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.06);
        let _ = cr.fill();
    }
    rounded_rect(cr, p.x, p.y, p.w, p.h, 16.0);
    cr.set_source_rgba(0.11, 0.11, 0.11, 0.97);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.1);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}
