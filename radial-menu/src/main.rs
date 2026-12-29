//! Daemon that shows the radial menu. The radial-menu Hyprland plugin detects the mouse chord and
//! sends `open <monitor> <x> <y>` over a datagram socket; the menu is drawn in a full-screen
//! layer-shell surface on that monitor.

use gtk4::prelude::*;
use gtk4::{gdk, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixDatagram;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use rusty_radial_menu::apps;
use rusty_radial_menu::config::{self, Action, Config};
use rusty_radial_menu::hyprland;
use rusty_radial_menu::ipc::{self, Message};
use rusty_radial_menu::launch;
use rusty_radial_menu::layout::{Point, Rect, MAX_SLOTS};
use rusty_radial_menu::menu::{Color, Effect, Key, Menu, Style};
use rusty_radial_menu::notifications::{opens_notifications, TOGGLE_COMMAND};
use rusty_radial_menu::search_path;
use rusty_radial_menu::status::{self, StatusEntry};
use rusty_radial_menu::trigger::set_trigger_call;
use rusty_radial_menu::windows;
use rusty_radial_menu::workspace_layout;

const APP_ID: &str = "io.github.cmihail.RustyRadialMenu";
const NAMESPACE: &str = "rusty-radial-menu";
const SPINNER_TIMEOUT_MS: i32 = 200;
/// Long enough for rusty-de to notice a volume or brightness change.
const STATUS_REFRESH_DELAY: Duration = Duration::from_millis(300);

struct Surface {
    window: gtk4::ApplicationWindow,
    area: gtk4::DrawingArea,
    connector: String,
}

struct Daemon {
    app: gtk4::Application,
    config_path: PathBuf,
    config: Config,
    config_mtime: Option<SystemTime>,
    menu: Option<Menu>,
    style_key: String,
    surface: Option<Surface>,
    ticking: bool,
    clock_running: bool,
    status_refresh: Option<glib::SourceId>,
    /// Never shown. Its CSS color is the theme's selection color, as the bar uses.
    theme_probe: gtk4::Label,
    warning_probe: gtk4::Label,
    critical_probe: gtk4::Label,
    active_probe: gtk4::Label,
}

type Shared = Rc<RefCell<Daemon>>;

fn now_ms() -> f64 {
    glib::monotonic_time() as f64 / 1000.0
}

fn notify(text: &str) {
    eprintln!("rusty-radial-menu: {text}");
    let _ = Command::new("notify-send")
        .args(["Radial menu", text])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(reap);
}

/// Waits for the child on a thread so it never stays a zombie.
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

/// Waits for a command on a thread, as `reap` does, and notifies the user if it failed.
fn watch(mut child: std::process::Child, cmd: String) {
    let started = Instant::now();
    std::thread::spawn(move || {
        let Ok(status) = child.wait() else { return };
        if let Some(text) = launch::failure_message(&cmd, status.code(), started.elapsed()) {
            notify(&text);
        }
    });
}

/// Runs cmd through sh in its own process group, so it outlives the daemon.
fn spawn_shell(cmd: &str) {
    match hyprland::target_live(&mut Command::new("sh"))
        .arg("-c")
        .arg(cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
    {
        Ok(child) => watch(child, cmd.to_string()),
        Err(e) => notify(&format!("could not start {cmd}: {e}")),
    }
}

/// Asks rusty-de to show its launch spinner when `action` starts an installed app. Does nothing
/// when rusty-de isn't running.
fn show_launch_spinner(action: &Action) {
    let apps = apps::load_desktop_apps(&apps::application_dirs());
    let Some(app) = apps::app_of_action(&apps, action) else {
        return;
    };
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return;
    };
    let _ = bus.call_sync(
        Some("com.cmihail.RustyDE"),
        "/com/cmihail/RustyDE",
        "com.cmihail.RustyDE.Launcher",
        "Show",
        Some(&(app.id.as_str(),).to_variant()),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        SPINNER_TIMEOUT_MS,
        gio::Cancellable::NONE,
    );
}

/// Tells the plugin which buttons and window to use. It keeps them until it is unloaded.
fn push_trigger(config: &Config) {
    let lua = set_trigger_call(config);
    let child = hyprland::target_live(&mut Command::new("hyprctl"))
        .args(["eval", &lua])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    match child {
        Ok(child) => {
            std::thread::spawn(move || match child.wait_with_output() {
                Ok(out) => {
                    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !out.status.success() || text.starts_with("error") {
                        eprintln!("rusty-radial-menu: set_trigger failed: {text}");
                    }
                }
                Err(e) => eprintln!("rusty-radial-menu: hyprctl failed: {e}"),
            });
        }
        Err(e) => eprintln!("rusty-radial-menu: cannot run hyprctl: {e}"),
    }
}

fn probe_color(probe: &gtk4::Label) -> Color {
    let c = probe.color();
    Color::rgba(c.red().into(), c.green().into(), c.blue().into(), 1.0)
}

fn theme_probe(class: &str) -> gtk4::Label {
    gtk4::Label::builder().css_classes([class]).build()
}

fn mtime(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Daemon {
    /// Re-reads the file if it changed since the last read. Keeps the last good config on errors.
    fn reload_config(&mut self) {
        let current = mtime(&self.config_path);
        if current.is_some() && current == self.config_mtime {
            return;
        }
        match config::load(&self.config_path) {
            Ok(mut c) => {
                c.max_actions = c.max_actions.clamp(1, MAX_SLOTS);
                if c.actions.len() > c.max_actions {
                    notify(&format!(
                        "only the first {} actions are shown",
                        c.max_actions
                    ));
                    c.actions.truncate(c.max_actions);
                }
                let trigger_changed = set_trigger_call(&c) != set_trigger_call(&self.config);
                self.config = c;
                self.config_mtime = current;
                if trigger_changed {
                    push_trigger(&self.config);
                }
            }
            Err(e) => {
                self.config_mtime = current;
                notify(&format!("{}: {e}", self.config_path.display()));
            }
        }
    }

    fn style(&self) -> Style {
        let defaults = Style::default();
        let accent = if self.config.accent.trim().is_empty() {
            probe_color(&self.theme_probe)
        } else {
            config::parse_color(&self.config.accent)
                .map(|(r, g, b)| Color::rgba(r, g, b, 1.0))
                .unwrap_or(defaults.accent)
        };
        Style {
            accent,
            warning: probe_color(&self.warning_probe),
            critical: probe_color(&self.critical_probe),
            active: probe_color(&self.active_probe),
            font: self.config.font.clone(),
            icon_theme: self.config.icon_theme.clone(),
        }
    }

    fn save(&mut self, edit_command: bool) {
        let Some(menu) = &self.menu else { return };
        let old_trigger = set_trigger_call(&self.config);
        self.config.actions = menu.actions.clone();
        self.config.trigger_buttons = menu.trigger_buttons;
        self.config.chord_ms = menu.chord_ms;
        self.config.notifications_chord = menu.notifications_chord;
        self.config.max_actions = menu.max_actions;

        let content = match config::serialize(&self.config) {
            Ok(c) => c,
            Err(e) => return notify(&format!("cannot serialize the config: {e}")),
        };
        if let Err(e) = config::write_atomic(&self.config_path, &content) {
            return notify(&format!("cannot write {}: {e}", self.config_path.display()));
        }
        self.config_mtime = mtime(&self.config_path);
        if set_trigger_call(&self.config) != old_trigger {
            push_trigger(&self.config);
        }
        if edit_command {
            let file = config::shell_quote(&self.config_path.to_string_lossy());
            let line = config::last_exec_line(&content).to_string();
            spawn_shell(
                &self
                    .config
                    .editor_command
                    .replace("{file}", &file)
                    .replace("{line}", &line),
            );
        }
    }
}

fn find_monitor(connector: &str) -> Option<gdk::Monitor> {
    let display = gdk::Display::default()?;
    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|i| monitors.item(i).and_downcast::<gdk::Monitor>())
        .find(|m| m.connector().is_some_and(|c| c == connector))
}

fn apply_effect(state: &Shared, effect: Effect) {
    let mut d = state.borrow_mut();
    if effect.save {
        d.save(effect.edit_command);
    }
    drop(d);
    if let Some(action) = effect.run {
        std::thread::spawn(move || {
            if windows::raise_hidden(&action.exec) {
                return;
            }
            // Before the start, since a window that opens first would never hide the spinner.
            show_launch_spinner(&action);
            spawn_shell(&action.exec);
        });
    }
    ensure_ticking(state);
}

/// Keeps a frame callback running while anything moves, and hides the surface once the menu closed.
fn ensure_ticking(state: &Shared) {
    let mut d = state.borrow_mut();
    let Some(area) = d.surface.as_ref().map(|s| s.area.clone()) else {
        return;
    };
    area.queue_draw();
    if d.ticking {
        return;
    }
    d.ticking = true;
    drop(d);
    let state = state.clone();
    area.add_tick_callback(move |area, clock| {
        let now = clock.frame_time() as f64 / 1000.0;
        let mut d = state.borrow_mut();
        let moving = d.menu.as_mut().is_some_and(|m| m.tick(now));
        let visible = d.menu.as_ref().is_some_and(|m| m.visible());
        area.queue_draw();
        if !visible {
            if let Some(s) = &d.surface {
                s.window.set_visible(false);
            }
        }
        if moving && visible {
            glib::ControlFlow::Continue
        } else {
            d.ticking = false;
            glib::ControlFlow::Break
        }
    });
}

fn create_surface(state: &Shared, monitor: &gdk::Monitor, connector: &str) -> Surface {
    let app = state.borrow().app.clone();
    let window = new_overlay_window(&app, monitor);

    let area = gtk4::DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    window.set_child(Some(&area));

    connect_draw(state, &area);
    connect_motion(state, &area);
    connect_click(state, &area);
    connect_release(state, &area);
    connect_scroll(state, &area);
    connect_keys(state, &window);
    connect_click_on_other_monitor(state, &window);

    Surface {
        window,
        area,
        connector: connector.to_string(),
    }
}

fn new_overlay_window(app: &gtk4::Application, monitor: &gdk::Monitor) -> gtk4::ApplicationWindow {
    let window = gtk4::ApplicationWindow::new(app);
    window.add_css_class("radial-menu");
    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    window.set_namespace(Some(NAMESPACE));
    for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        window.set_anchor(edge, true);
    }
    window.set_exclusive_zone(-1);
    window.set_keyboard_mode(KeyboardMode::Exclusive);
    window.set_monitor(Some(monitor));
    window
}

fn connect_draw(state: &Shared, area: &gtk4::DrawingArea) {
    let state = state.clone();
    area.set_draw_func(move |area, cr, _, _| {
        let scale = area
            .native()
            .and_then(|n| n.surface())
            .map(|s| s.scale())
            .unwrap_or(1.0);
        if let Some(menu) = state.borrow_mut().menu.as_mut() {
            menu.draw(cr, scale);
        }
    });
}

fn connect_motion(state: &Shared, area: &gtk4::DrawingArea) {
    let motion = gtk4::EventControllerMotion::new();
    {
        let state = state.clone();
        motion.connect_motion(move |_, x, y| {
            let changed = state
                .borrow_mut()
                .menu
                .as_mut()
                .is_some_and(|m| m.pointer_move(Point::new(x, y)));
            if changed {
                ensure_ticking(&state);
            }
        });
    }
    area.add_controller(motion);
}

fn connect_click(state: &Shared, area: &gtk4::DrawingArea) {
    let click = gtk4::GestureClick::new();
    click.set_button(0);
    {
        let state = state.clone();
        click.connect_pressed(move |gesture, _, x, y| {
            let button = gesture.current_button();
            let effect = {
                let mut d = state.borrow_mut();
                let Some(menu) = d.menu.as_mut() else { return };
                if button == gdk::BUTTON_PRIMARY {
                    menu.click(Point::new(x, y), now_ms())
                } else {
                    menu.close(now_ms(), None);
                    Effect::default()
                }
            };
            apply_effect(&state, effect);
        });
    }
    area.add_controller(click);
}

/// Hyprland sends every click to the surface with exclusive keyboard focus, so one on another
/// monitor arrives here with a position outside the window, where no child widget gets it.
fn connect_click_on_other_monitor(state: &Shared, window: &gtk4::ApplicationWindow) {
    let legacy = gtk4::EventControllerLegacy::new();
    let state = state.clone();
    legacy.connect_event(move |_, event| {
        if event.event_type() != gdk::EventType::ButtonPress {
            return glib::Propagation::Proceed;
        }
        let closed = event.position().is_some_and(|(x, y)| {
            let mut d = state.borrow_mut();
            d.menu
                .as_mut()
                .is_some_and(|m| m.close_if_outside_monitor(Point::new(x, y), now_ms()))
        });
        if closed {
            ensure_ticking(&state);
        }
        glib::Propagation::Proceed
    });
    window.add_controller(legacy);
}

/// GestureClick drops its release once the pointer moves, so a drag's release is read here.
fn connect_release(state: &Shared, area: &gtk4::DrawingArea) {
    let legacy = gtk4::EventControllerLegacy::new();
    {
        let state = state.clone();
        legacy.connect_event(move |_, event| {
            let primary = event
                .downcast_ref::<gdk::ButtonEvent>()
                .is_some_and(|b| b.button() == gdk::BUTTON_PRIMARY);
            if event.event_type() != gdk::EventType::ButtonRelease || !primary {
                return glib::Propagation::Proceed;
            }
            let Some((x, y)) = event.position() else {
                return glib::Propagation::Proceed;
            };
            let effect = {
                let mut d = state.borrow_mut();
                let Some(menu) = d.menu.as_mut() else {
                    return glib::Propagation::Proceed;
                };
                menu.release(Point::new(x, y), now_ms())
            };
            apply_effect(&state, effect);
            glib::Propagation::Proceed
        });
    }
    area.add_controller(legacy);
}

fn connect_scroll(state: &Shared, area: &gtk4::DrawingArea) {
    let scroll = gtk4::EventControllerScroll::new(
        gtk4::EventControllerScrollFlags::VERTICAL | gtk4::EventControllerScrollFlags::DISCRETE,
    );
    {
        let state = state.clone();
        scroll.connect_scroll(move |_, _, dy| {
            let step_command = state
                .borrow_mut()
                .menu
                .as_mut()
                .and_then(|m| m.scroll_status(dy));
            if let Some(cmd) = step_command {
                spawn_shell(&cmd);
                refresh_statuses_later(&state);
                ensure_ticking(&state);
                return glib::Propagation::Stop;
            }
            let changed = state
                .borrow_mut()
                .menu
                .as_mut()
                .is_some_and(|m| m.scroll(dy));
            if changed {
                ensure_ticking(&state);
            }
            glib::Propagation::Stop
        });
    }
    area.add_controller(scroll);
}

fn connect_keys(state: &Shared, window: &gtk4::ApplicationWindow) {
    let keys = gtk4::EventControllerKey::new();
    {
        let state = state.clone();
        keys.connect_key_pressed(move |_, keyval, _, _| {
            let Some(key) = menu_key(keyval) else {
                return glib::Propagation::Stop;
            };
            let effect = {
                let mut d = state.borrow_mut();
                let Some(menu) = d.menu.as_mut() else {
                    return glib::Propagation::Stop;
                };
                menu.key(key, now_ms())
            };
            apply_effect(&state, effect);
            glib::Propagation::Stop
        });
    }
    window.add_controller(keys);
}

fn menu_key(keyval: gdk::Key) -> Option<Key> {
    Some(match keyval {
        gdk::Key::Escape => Key::Escape,
        gdk::Key::BackSpace => Key::Backspace,
        gdk::Key::Return | gdk::Key::KP_Enter => Key::Enter,
        k => Key::Char(k.to_unicode()?),
    })
}

fn open_menu(state: &Shared, connector: &str, x: f64, y: f64) {
    let Some(monitor) = find_monitor(connector) else {
        eprintln!("rusty-radial-menu: no monitor named {connector}");
        return;
    };
    {
        let mut d = state.borrow_mut();
        if d.menu.as_ref().is_some_and(|m| m.visible() && !m.closing()) {
            return;
        }
        d.reload_config();
        let style = d.style();
        let style_key = format!("{style:?}");
        if d.menu.is_none() || d.style_key != style_key {
            d.menu = Some(Menu::new(style));
            d.style_key = style_key;
        }
        let same_monitor = d.surface.as_ref().is_some_and(|s| s.connector == connector);
        if !same_monitor {
            if let Some(old) = d.surface.take() {
                old.window.destroy();
            }
        }
    }
    if state.borrow().surface.is_none() {
        let surface = create_surface(state, &monitor, connector);
        state.borrow_mut().surface = Some(surface);
    }

    let geometry = monitor.geometry();
    let mut d = state.borrow_mut();
    let config = d.config.clone();
    let menu = d.menu.as_mut().expect("menu was created above");
    menu.actions = config.actions;
    menu.max_actions = config.max_actions;
    menu.trigger_buttons = config.trigger_buttons;
    menu.chord_ms = config.chord_ms;
    menu.notifications_chord = config.notifications_chord;
    menu.time = current_time();
    menu.open(
        Point::new(x, y),
        Rect::new(0.0, 0.0, geometry.width() as f64, geometry.height() as f64),
        now_ms(),
    );
    if let Some(s) = &d.surface {
        s.window.present();
    }
    drop(d);
    ensure_ticking(state);
}

/// Asks rusty-de how many notifications it holds and redraws the menu with that badge. The
/// call is async so a busy or missing rusty-de never delays the menu, which shows no badge then.
fn fetch_notification_count(state: &Shared) {
    let actions = &state.borrow().config.actions;
    if !actions.iter().any(|a| opens_notifications(&a.exec)) {
        return;
    }
    call_rusty_de::<(u32,)>(
        state,
        "com.cmihail.RustyDE.Notifications",
        "Count",
        |menu, reply| menu.notification_count = reply.map_or(0, |(count,)| count),
    );
}

/// Asks rusty-de for its status icons. Read on every opening, so the "+" list can preview them.
fn fetch_statuses(state: &Shared) {
    call_rusty_de::<(Vec<StatusEntry>,)>(
        state,
        "com.cmihail.RustyDE.Status",
        "Get",
        |menu, reply| {
            menu.statuses = reply
                .map(|(entries,)| status::from_reply(entries))
                .unwrap_or_default();
        },
    );
}

/// Waits for the last wheel step, since an earlier reply would move the ring back.
fn refresh_statuses_later(state: &Shared) {
    let source = {
        let state = state.clone();
        glib::timeout_add_local_once(STATUS_REFRESH_DELAY, move || {
            state.borrow_mut().status_refresh = None;
            fetch_statuses(&state);
        })
    };
    if let Some(previous) = state.borrow_mut().status_refresh.replace(source) {
        previous.remove();
    }
}

fn current_time() -> String {
    glib::DateTime::now_local()
        .and_then(|t| t.format("%H:%M"))
        .map(|t| t.to_string())
        .unwrap_or_default()
}

/// Updates the time and the battery each minute while the menu is open.
fn run_clock(state: &Shared) {
    let mut d = state.borrow_mut();
    if d.clock_running {
        return;
    }
    d.clock_running = true;
    drop(d);
    let state = state.clone();
    glib::timeout_add_seconds_local(1, move || {
        let time = current_time();
        let mut d = state.borrow_mut();
        let Some(menu) = d.menu.as_mut().filter(|m| m.visible()) else {
            d.clock_running = false;
            return glib::ControlFlow::Break;
        };
        if menu.time != time {
            menu.time = time;
            if let Some(s) = &d.surface {
                s.area.queue_draw();
            }
            drop(d);
            fetch_statuses(&state);
        }
        glib::ControlFlow::Continue
    });
}

/// Reads the workspace layout off the main thread, so a slow Hyprland never delays the menu.
fn fetch_workspace_layout(state: &Shared) {
    let state = state.clone();
    glib::spawn_future_local(async move {
        let layout = gio::spawn_blocking(workspace_layout::active)
            .await
            .ok()
            .flatten();
        let mut d = state.borrow_mut();
        if let Some(menu) = d.menu.as_mut() {
            menu.workspace_layout = layout;
        }
        if let Some(s) = &d.surface {
            s.area.queue_draw();
        }
    });
}

/// Calls rusty-de and redraws the menu after `apply`, which gets None when the call failed.
fn call_rusty_de<T: glib::variant::FromVariant + 'static>(
    state: &Shared,
    interface: &str,
    method: &str,
    apply: impl FnOnce(&mut Menu, Option<T>) + 'static,
) {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return;
    };
    let state = state.clone();
    bus.call(
        Some("com.cmihail.RustyDE"),
        "/com/cmihail/RustyDE",
        interface,
        method,
        None,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        1000,
        gio::Cancellable::NONE,
        move |reply| {
            let reply = reply.ok().and_then(|v| v.get::<T>());
            let mut d = state.borrow_mut();
            if let Some(menu) = d.menu.as_mut() {
                apply(menu, reply);
            }
            if let Some(s) = &d.surface {
                s.area.queue_draw();
            }
        },
    );
}

fn close_menu(state: &Shared) {
    if let Some(menu) = state.borrow_mut().menu.as_mut() {
        if !menu.visible() || menu.closing() {
            return;
        }
        menu.close(now_ms(), None);
    }
    ensure_ticking(state);
}

fn handle(state: &Shared, msg: Message) {
    match msg {
        Message::Open { monitor, x, y } => {
            open_menu(state, &monitor, x, y);
            fetch_notification_count(state);
            fetch_statuses(state);
            fetch_workspace_layout(state);
            run_clock(state);
        }
        Message::Notifications => {
            close_menu(state);
            spawn_shell(TOGGLE_COMMAND);
        }
        Message::Hello => push_trigger(&state.borrow().config),
    }
}

fn listen(state: &Shared) -> Result<(), String> {
    let path = ipc::socket_path().ok_or("XDG_RUNTIME_DIR is not set")?;
    // Only one daemon runs (the GTK application is unique), so a leftover file is stale.
    let _ = std::fs::remove_file(&path);
    let socket = UnixDatagram::bind(&path).map_err(|e| format!("bind {}: {e}", path.display()))?;
    socket
        .set_nonblocking(true)
        .map_err(|e| format!("set_nonblocking: {e}"))?;
    let fd = socket.as_raw_fd();
    let state = state.clone();
    glib::unix_fd_add_local(fd, glib::IOCondition::IN, move |_, _| {
        let mut buf = [0u8; 512];
        loop {
            match socket.recv(&mut buf) {
                Ok(n) => match ipc::parse(&buf[..n]) {
                    Some(msg) => handle(&state, msg),
                    None => eprintln!("rusty-radial-menu: ignoring malformed message"),
                },
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    eprintln!("rusty-radial-menu: recv: {e}");
                    break;
                }
            }
        }
        glib::ControlFlow::Continue
    });
    Ok(())
}

fn activate(app: &gtk4::Application) {
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(
        "window.radial-menu { background: transparent; } \
         label.radial-menu-theme-probe { color: @theme_selected_bg_color; } \
         label.radial-menu-warning-probe { color: @warning_color; } \
         label.radial-menu-critical-probe { color: @error_color; } \
         label.radial-menu-active-probe { color: @success_color; }",
    );
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let state: Shared = Rc::new(RefCell::new(Daemon {
        app: app.clone(),
        config_path: config::config_path(),
        config: Config::default(),
        config_mtime: None,
        menu: None,
        style_key: String::new(),
        surface: None,
        ticking: false,
        clock_running: false,
        status_refresh: None,
        theme_probe: theme_probe("radial-menu-theme-probe"),
        warning_probe: theme_probe("radial-menu-warning-probe"),
        critical_probe: theme_probe("radial-menu-critical-probe"),
        active_probe: theme_probe("radial-menu-active-probe"),
    }));
    state.borrow_mut().reload_config();
    push_trigger(&state.borrow().config);

    if let Err(e) = listen(&state) {
        notify(&e);
        app.quit();
        return;
    }
    // The daemon has no window most of the time; keep the application alive regardless.
    std::mem::forget(app.hold());
}

fn extend_path() {
    let Some(argv0) = std::env::args_os().next() else {
        return;
    };
    let current = std::env::var_os("PATH");
    if let Some(path) = search_path::with_own_dir(current.as_deref(), argv0.as_ref()) {
        std::env::set_var("PATH", path);
    }
}

fn main() -> glib::ExitCode {
    if std::env::args().nth(1).as_deref() == Some(workspace_layout::TOGGLE_FLAG) {
        return match workspace_layout::toggle_active() {
            Ok(()) => glib::ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("rusty-radial-menu: {e}");
                glib::ExitCode::FAILURE
            }
        };
    }
    // Before GTK starts any thread, since changing the environment is not thread-safe.
    extend_path();
    let app = gtk4::Application::builder().application_id(APP_ID).build();
    app.connect_activate(activate);
    app.run_with_args::<&str>(&[])
}
