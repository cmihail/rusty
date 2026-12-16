use gtk4::{Orientation, PositionType};
use rusty_de::config::DockPosition::{self, Bottom, Left, Right, Top};
use rusty_de::service::desktop_entry::{self, DesktopEntry};
use rusty_de::service::hyprland::{Client, Workspace};
use rusty_de::window::dock::{dock_entries, in_dock_area, is_notified, notifications_of};
use rusty_de::window::dock::{dock_orientation, handle_matrix, layer_namespace, popover_side};
use rusty_de::window::dock::{handle_color, handle_curve, item_badge, UrgentWindows};
use rusty_de::window::dock::{layout_icon, toggled_layout};
use rusty_de::window::dock::{main_connector, monitor_key};
use rusty_de::window::dock::{pin_entries, PinnedSlot};
use rusty_de::window::dock::{workspace_badge, MINIMIZED_WORKSPACE};

#[test]
fn test_handle_curve_is_slim_at_the_edges_and_full_height_in_the_middle() {
    let [start, first, second, end] = handle_curve(300.0, 8.0);
    let at_half = |a: f64, b: f64, c: f64, d: f64| (a + 3.0 * b + 3.0 * c + d) / 8.0;

    assert_eq!(start, (0.0, 7.0));
    assert_eq!(end, (300.0, 7.0));
    assert_eq!(at_half(start.0, first.0, second.0, end.0), 150.0);
    assert!(at_half(start.1, first.1, second.1, end.1).abs() < 1e-9);
}

#[test]
fn test_is_notified_matches_class_ignoring_case() {
    let classes = ["Slack".to_string(), "slack_slack".to_string()];

    assert!(is_notified("slack", &classes));
    assert!(!is_notified("Alacritty", &classes));
    assert!(!is_notified("slack", &[]));
}

#[test]
fn test_notifications_of_picks_the_ids_matching_the_class() {
    let notifications = vec![
        (1, vec!["Slack".to_string(), "slack_slack".to_string()]),
        (2, vec!["brave".to_string()]),
        (3, vec!["slack".to_string()]),
    ];

    assert_eq!(notifications_of("slack", &notifications), vec![1, 3]);
    assert!(notifications_of("Alacritty", &notifications).is_empty());
}

#[test]
fn test_handle_color_alerts_for_any_notification_or_urgent_window() {
    assert_eq!(handle_color(true, 0, 0), "theme_selected_bg_color");
    assert_eq!(handle_color(true, 1, 0), "warning_color");
    assert_eq!(handle_color(true, 0, 1), "warning_color");
}

#[test]
fn test_handle_color_prefers_offline_over_alerts() {
    assert_eq!(handle_color(false, 0, 0), "error_color");
    assert_eq!(handle_color(false, 3, 2), "error_color");
}

const MONITOR: (i32, i32, i32, i32) = (0, 0, 1920, 1200);

fn workspace(id: i32, name: &str) -> Workspace {
    Workspace {
        id,
        name: name.to_string(),
    }
}

#[test]
fn test_workspace_badge() {
    let badge = |id, name| workspace_badge(&workspace(id, name));

    assert_eq!(badge(1, "1").as_deref(), Some("1"));
    assert_eq!(badge(9, "9").as_deref(), Some("9"));
    assert_eq!(badge(10, "10").as_deref(), Some("+"));
    assert_eq!(badge(-99, "special:scratch").as_deref(), Some("S"));
    assert_eq!(badge(-98, MINIMIZED_WORKSPACE), None);
}

#[test]
fn test_item_badge_marks_an_urgent_window_without_a_workspace_badge() {
    let minimized = workspace(-98, MINIMIZED_WORKSPACE);

    assert_eq!(item_badge(&minimized, false), None);
    assert_eq!(item_badge(&minimized, true).as_deref(), Some("!"));
    assert_eq!(item_badge(&workspace(3, "3"), true).as_deref(), Some("3"));
}

#[test]
fn test_urgent_windows_until_focused_or_closed() {
    let mut urgent = UrgentWindows::default();

    assert!(urgent.track("urgent", "a1"));
    assert!(urgent.track("urgent", "b2"));
    assert!(!urgent.track("urgent", "a1"));
    assert!(!urgent.track("openwindow", "a1"));
    assert!(urgent.contains("a1"));
    assert!(urgent.track("activewindowv2", "a1"));
    assert!(!urgent.contains("a1"));
    assert!(urgent.track("closewindow", "b2"));
    assert_eq!(urgent.count(), 0);
}

#[test]
fn test_urgent_windows_ignore_the_focused_window() {
    let mut urgent = UrgentWindows::new("a1".to_string());

    assert!(!urgent.track("urgent", "a1"));
    assert!(!urgent.track("activewindowv2", "b2"));
    assert!(!urgent.track("urgent", "b2"));
    assert!(urgent.track("urgent", "a1"));
    assert_eq!(urgent.count(), 1);
}

#[test]
fn test_in_dock_area_covers_the_dock() {
    assert!(in_dock_area((960, 1199), MONITOR, (600, 56), Bottom));
    assert!(in_dock_area((660, 1144), MONITOR, (600, 56), Bottom));
    assert!(!in_dock_area((960, 1143), MONITOR, (600, 56), Bottom));
    assert!(!in_dock_area((300, 1199), MONITOR, (600, 56), Bottom));
}

#[test]
fn test_in_dock_area_covers_the_strip_beside_a_short_dock() {
    // A 150px dock is narrower than the 400px strip that opened it.
    assert!(in_dock_area((760, 1199), MONITOR, (150, 56), Bottom));
    assert!(in_dock_area((1159, 1199), MONITOR, (150, 56), Bottom));
    assert!(!in_dock_area((759, 1199), MONITOR, (150, 56), Bottom));
    assert!(!in_dock_area((1160, 1199), MONITOR, (150, 56), Bottom));
}

#[test]
fn test_in_dock_area_uses_the_monitor_offset() {
    let second = (1920, 100, 2560, 1440);

    assert!(in_dock_area((3200, 1539), second, (300, 56), Bottom));
    assert!(!in_dock_area((3200, 1540), second, (300, 56), Bottom));
    assert!(!in_dock_area((2999, 1539), second, (300, 56), Bottom));
}

#[test]
fn test_in_dock_area_before_the_dock_has_a_size() {
    assert!(in_dock_area((960, 1199), MONITOR, (0, 0), Bottom));
    assert!(!in_dock_area((960, 1198), MONITOR, (0, 0), Bottom));
}

fn client(address: &str, workspace_id: i32, workspace_name: &str, x: i32) -> Client {
    Client {
        address: address.to_string(),
        x,
        y: 0,
        width: 100,
        height: 100,
        title: address.to_string(),
        class: "app".to_string(),
        workspace: Workspace {
            id: workspace_id,
            name: workspace_name.to_string(),
        },
        monitor: 0,
        pid: 0,
    }
}

fn addresses(clients: Vec<Client>) -> Vec<String> {
    dock_entries(clients)
        .into_iter()
        .map(|entry| entry.client.address)
        .collect()
}

#[test]
fn test_dock_entries_sort_by_workspace_then_position() {
    let clients = vec![
        client("b", 2, "2", 0),
        client("a2", 1, "1", 500),
        client("a1", 1, "1", 0),
    ];

    assert_eq!(addresses(clients), vec!["a1", "a2", "b"]);
}

#[test]
fn test_dock_entries_put_minimized_last_and_mark_them() {
    let clients = vec![
        client("min", -98, MINIMIZED_WORKSPACE, 0),
        client("scratch", -99, "special:scratch", 0),
        client("normal", 3, "3", 0),
    ];

    let entries = dock_entries(clients);
    let order: Vec<&str> = entries.iter().map(|e| e.client.address.as_str()).collect();

    assert_eq!(order, vec!["normal", "scratch", "min"]);
    assert_eq!(
        entries.iter().map(|e| e.minimized).collect::<Vec<_>>(),
        vec![false, false, true]
    );
}

fn app_client(address: &str, class: &str, workspace_id: i32, workspace_name: &str) -> Client {
    Client {
        class: class.to_string(),
        ..client(address, workspace_id, workspace_name, 0)
    }
}

fn pins(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn slot_names(slots: &[PinnedSlot]) -> Vec<String> {
    slots
        .iter()
        .map(|slot| match slot {
            PinnedSlot::Running(entry) => entry.client.address.clone(),
            PinnedSlot::Idle(id) => format!("idle:{}", id),
        })
        .collect()
}

fn split(clients: Vec<Client>, pinned: &[&str]) -> (Vec<String>, Vec<String>) {
    let (slots, windows) = pin_entries(dock_entries(clients), &pins(pinned), |client| {
        Some(client.class.clone())
    });
    let windows = windows.into_iter().map(|e| e.client.address).collect();
    (slot_names(&slots), windows)
}

#[test]
fn test_pin_entries_keep_pin_order_and_mark_apps_without_windows_idle() {
    let clients = vec![
        app_client("term", "kitty", 1, "1"),
        app_client("web", "firefox", 2, "2"),
    ];

    let (slots, windows) = split(clients, &["firefox", "slack", "kitty"]);

    assert_eq!(slots, vec!["web", "idle:slack", "term"]);
    assert!(windows.is_empty());
}

#[test]
fn test_pin_entries_pin_only_the_first_window_of_an_app() {
    let clients = vec![
        app_client("web2", "firefox", 3, "3"),
        app_client("web1", "firefox", 1, "1"),
        app_client("term", "kitty", 2, "2"),
    ];

    let (slots, windows) = split(clients, &["firefox"]);

    assert_eq!(slots, vec!["web1"]);
    assert_eq!(windows, vec!["term", "web2"]);
}

#[test]
fn test_pin_entries_keep_a_minimized_window_pinned() {
    let clients = vec![
        app_client("web", "firefox", -98, MINIMIZED_WORKSPACE),
        app_client("term", "kitty", 1, "1"),
    ];

    let (slots, windows) = split(clients, &["firefox"]);

    assert_eq!(slots, vec!["web"]);
    assert_eq!(windows, vec!["term"]);
}

#[test]
fn test_pin_entries_ignore_duplicate_pins_and_unknown_apps() {
    let (slots, windows) = pin_entries(
        dock_entries(vec![app_client("unknown", "x", 1, "1")]),
        &pins(&["slack", "slack"]),
        |_| None,
    );

    assert_eq!(slot_names(&slots), vec!["idle:slack"]);
    assert_eq!(windows.len(), 1);
}

#[test]
fn test_parse_desktop_entry_icon() {
    let entry = desktop_entry::parse("[Desktop Entry]\nName=Calc\nIcon=org.gnome.Calculator\n");

    assert_eq!(entry.icon.as_deref(), Some("org.gnome.Calculator"));
}

fn entry(wm_class: Option<&str>, icon: &str) -> DesktopEntry {
    DesktopEntry {
        name: None,
        startup_wm_class: wm_class.map(str::to_string),
        icon: Some(icon.to_string()),
        exec: None,
    }
}

fn exec_entry(exec: &str, icon: &str) -> DesktopEntry {
    DesktopEntry {
        exec: Some(exec.to_string()),
        ..entry(None, icon)
    }
}

#[test]
fn test_parse_desktop_entry_exec_ignores_actions() {
    let entry = desktop_entry::parse(
        "[Desktop Entry]\nExec=alacritty\n[Desktop Action New]\nExec=alacritty --new\n",
    );

    assert_eq!(entry.exec.as_deref(), Some("alacritty"));
}

#[test]
fn test_exec_program_strips_path_quotes_and_args() {
    assert_eq!(
        desktop_entry::exec_program("/snap/bin/brave %U"),
        Some("brave")
    );
    assert_eq!(
        desktop_entry::exec_program("\"/opt/My App/app\" %f"),
        Some("app")
    );
    assert_eq!(
        desktop_entry::exec_program("\"/usr/bin/foo\" %f"),
        Some("foo")
    );
    assert_eq!(desktop_entry::exec_program("alacritty"), Some("alacritty"));
    assert_eq!(desktop_entry::exec_program(""), None);
}

#[test]
fn test_match_executable_by_exec_program() {
    let entries = vec![
        (
            "Alacritty".to_string(),
            exec_entry("alacritty", "Alacritty"),
        ),
        (
            "brave_brave".to_string(),
            exec_entry("/snap/bin/brave %U", "brave-logo"),
        ),
    ];

    let icon =
        |program| desktop_entry::match_executable(program, &entries).and_then(|(_, e)| e.icon);

    assert_eq!(icon("alacritty").as_deref(), Some("Alacritty"));
    assert_eq!(icon("brave").as_deref(), Some("brave-logo"));
    assert_eq!(icon("kitty"), None);
    assert_eq!(icon(""), None);
}

#[test]
fn test_match_window_class_prefers_startup_wm_class() {
    let entries = vec![
        ("1password".to_string(), entry(None, "by-id")),
        (
            "1password_1password".to_string(),
            entry(Some("1Password"), "by-wm-class"),
        ),
    ];

    let matched = desktop_entry::match_window_class("1password", &entries);

    assert_eq!(
        matched.and_then(|(_, e)| e.icon).as_deref(),
        Some("by-wm-class")
    );
}

#[test]
fn test_match_window_class_falls_back_to_desktop_id() {
    let entries = vec![("org.gnome.Calculator".to_string(), entry(None, "calc"))];

    let matched = desktop_entry::match_window_class("org.gnome.Calculator", &entries);

    assert_eq!(matched.and_then(|(_, e)| e.icon).as_deref(), Some("calc"));
}

#[test]
fn test_match_window_class_no_match() {
    let entries = vec![("slack".to_string(), entry(Some("Slack"), "slack"))];

    assert_eq!(desktop_entry::match_window_class("brave", &entries), None);
    assert_eq!(desktop_entry::match_window_class("", &entries), None);
}

#[test]
fn test_toggled_layout_switches_tiling_to_scrolling() {
    assert_eq!(toggled_layout("dwindle", "dwindle"), "scrolling");
    assert_eq!(toggled_layout("master", "dwindle"), "scrolling");
}

#[test]
fn test_toggled_layout_returns_to_default_tiling() {
    assert_eq!(toggled_layout("scrolling", "master"), "master");
    assert_eq!(toggled_layout("scrolling", "scrolling"), "dwindle");
}

#[test]
fn test_layout_icon_matches_layout() {
    assert_eq!(layout_icon("scrolling"), "workspace-scrolling-symbolic");
    assert_eq!(layout_icon("dwindle"), "workspace-tiling-symbolic");
}

#[test]
fn test_launch_data_dirs_appends_missing_snap_and_flatpak_dirs() {
    let dirs = desktop_entry::launch_data_dirs(Some("/usr/local/share/:/usr/share/"));
    assert_eq!(
        dirs,
        "/usr/local/share/:/usr/share/:/var/lib/snapd/desktop:/var/lib/flatpak/exports/share"
    );
}

#[test]
fn test_launch_data_dirs_keeps_present_dirs_once() {
    let current = "/var/lib/snapd/desktop:/usr/share:/home/u/.nix-profile/share";
    let dirs = desktop_entry::launch_data_dirs(Some(current));
    assert_eq!(
        dirs,
        format!(
            "{}:/var/lib/flatpak/exports/share:/usr/local/share",
            current
        )
    );
}

#[test]
fn test_launch_data_dirs_uses_spec_default_when_unset() {
    for current in [None, Some("")] {
        assert_eq!(
            desktop_entry::launch_data_dirs(current),
            "/usr/local/share:/usr/share:/var/lib/snapd/desktop:/var/lib/flatpak/exports/share"
        );
    }
}

#[test]
fn test_in_dock_area_covers_only_the_handle_strip() {
    // The handle is 8px tall, so a cursor above it is not on the strip.
    assert!(in_dock_area((960, 1192), MONITOR, (600, 8), Bottom));
    assert!(!in_dock_area((960, 1191), MONITOR, (600, 8), Bottom));
}

#[test]
fn test_in_dock_area_follows_the_top_edge() {
    assert!(in_dock_area((960, 0), MONITOR, (600, 56), Top));
    assert!(in_dock_area((660, 55), MONITOR, (600, 56), Top));
    assert!(!in_dock_area((960, 56), MONITOR, (600, 56), Top));
    assert!(!in_dock_area((960, 1199), MONITOR, (600, 56), Top));
}

#[test]
fn test_in_dock_area_follows_the_side_edges() {
    // A 56px wide, 150px tall dock is shorter than the 400px strip that opened it.
    assert!(in_dock_area((0, 400), MONITOR, (56, 150), Left));
    assert!(in_dock_area((55, 799), MONITOR, (56, 150), Left));
    assert!(!in_dock_area((56, 600), MONITOR, (56, 150), Left));
    assert!(!in_dock_area((0, 399), MONITOR, (56, 150), Left));
    assert!(in_dock_area((1919, 600), MONITOR, (56, 150), Right));
    assert!(in_dock_area((1864, 600), MONITOR, (56, 150), Right));
    assert!(!in_dock_area((1863, 600), MONITOR, (56, 150), Right));
    assert!(!in_dock_area((1919, 800), MONITOR, (56, 150), Right));
}

#[test]
fn test_popovers_open_away_from_the_dock_edge() {
    assert_eq!(popover_side(Top), PositionType::Bottom);
    assert_eq!(popover_side(Bottom), PositionType::Top);
    assert_eq!(popover_side(Left), PositionType::Right);
    assert_eq!(popover_side(Right), PositionType::Left);
}

#[test]
fn test_dock_orientation_runs_along_the_edge() {
    assert_eq!(dock_orientation(Top), Orientation::Horizontal);
    assert_eq!(dock_orientation(Bottom), Orientation::Horizontal);
    assert_eq!(dock_orientation(Left), Orientation::Vertical);
    assert_eq!(dock_orientation(Right), Orientation::Vertical);
}

/// Where a point of the bottom handle, `length` along and `depth` down, lands.
fn handle_point(position: DockPosition, along: f64, depth: f64) -> (f64, f64) {
    let [xx, yx, xy, yy, x0, y0] = handle_matrix(position, 8.0);
    (xx * along + xy * depth + x0, yx * along + yy * depth + y0)
}

#[test]
fn test_handle_matrix_puts_the_filled_side_on_the_screen_edge() {
    // The bottom handle is filled at depth 8, its screen edge.
    assert_eq!(handle_point(Bottom, 10.0, 8.0), (10.0, 8.0));
    assert_eq!(handle_point(Top, 10.0, 8.0), (10.0, 0.0));
    assert_eq!(handle_point(Left, 10.0, 8.0), (0.0, 10.0));
    assert_eq!(handle_point(Right, 10.0, 8.0), (8.0, 10.0));
}

#[test]
fn test_layer_namespace_names_the_edge() {
    assert_eq!(layer_namespace("Dock", DockPosition::Left), "Dock-left");
    assert_eq!(
        layer_namespace("DockTrigger", DockPosition::Top),
        "DockTrigger-top"
    );
}

fn connectors(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn test_main_connector_prefers_the_built_in_panel() {
    assert_eq!(
        main_connector(&connectors(&["DP-3", "eDP-1"])),
        Some("eDP-1")
    );
    assert_eq!(
        main_connector(&connectors(&["HDMI-A-1", "DSI-1"])),
        Some("DSI-1")
    );
}

#[test]
fn test_main_connector_falls_back_to_the_first_monitor() {
    assert_eq!(
        main_connector(&connectors(&["", "DP-3", "DP-4"])),
        Some("DP-3")
    );
    assert_eq!(main_connector(&[]), None);
}

#[test]
fn test_monitor_key_uses_make_and_model_then_connector() {
    assert_eq!(
        monitor_key(Some("Dell Inc."), Some("DELL U2723QE"), "DP-3"),
        "Dell Inc. DELL U2723QE"
    );
    assert_eq!(monitor_key(None, Some(" U2723QE "), "DP-3"), "U2723QE");
    assert_eq!(monitor_key(Some(""), None, "DP-3"), "DP-3");
}
