use rusty_radial_menu::apps::*;
use rusty_radial_menu::config::Action;

#[test]
fn strips_field_codes() {
    assert_eq!(strip_field_codes("firefox %u"), "firefox");
    assert_eq!(strip_field_codes("app --x %F --y"), "app --x --y");
    assert_eq!(strip_field_codes("echo 100%%"), "echo 100%");
}

#[test]
fn parses_only_the_desktop_entry_group() {
    let app = parse_desktop_entry(
        "[Desktop Entry]\nType=Application\nName=Files\nIcon=org.gnome.Nautilus\n\
         Exec=nautilus --new-window %U\n\
         [Desktop Action new]\nName=New Window\nExec=other\n",
        "files.desktop",
    )
    .unwrap();
    assert_eq!(app.name, "Files");
    assert_eq!(app.icon, "org.gnome.Nautilus");
    assert_eq!(app.exec, "nautilus --new-window");
}

#[test]
fn skips_hidden_and_non_applications() {
    assert!(parse_desktop_entry(
        "[Desktop Entry]\nType=Application\nName=X\nExec=x\nNoDisplay=true\n",
        "x"
    )
    .is_none());
    assert!(parse_desktop_entry("[Desktop Entry]\nType=Link\nName=X\nURL=x\n", "x").is_none());
}

#[test]
fn earlier_directories_win_and_duplicates_collapse() {
    let root = tempfile::tempdir().unwrap();
    let (user, system) = (root.path().join("user"), root.path().join("system"));
    std::fs::create_dir_all(&user).unwrap();
    std::fs::create_dir_all(&system).unwrap();
    let write = |p: std::path::PathBuf, name: &str, exec: &str| {
        std::fs::write(
            p,
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n"),
        )
        .unwrap();
    };
    write(user.join("a.desktop"), "Alpha User", "alpha");
    write(system.join("a.desktop"), "Alpha System", "alpha");
    write(system.join("b.desktop"), "beta", "beta");
    write(system.join("b2.desktop"), "beta", "beta");
    let apps = load_desktop_apps(&[user, system]);
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].name, "Alpha User");
    assert_eq!(apps[1].name, "beta");
}

#[test]
fn filter_puts_prefix_matches_first() {
    let app = |n: &str| DesktopApp {
        name: n.into(),
        ..Default::default()
    };
    let apps = vec![app("App Center"), app("Terminal"), app("Text Editor")];
    let names: Vec<&str> = filter_apps(&apps, "te")
        .iter()
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(names, ["Terminal", "Text Editor", "App Center"]);
}

#[test]
fn finds_the_app_an_entry_starts() {
    let app = |id: &str, icon: &str, exec: &str| DesktopApp {
        id: id.into(),
        icon: icon.into(),
        exec: exec.into(),
        ..Default::default()
    };
    let apps = [
        app("files.desktop", "nautilus", "nautilus --new-window"),
        app("term.desktop", "terminal", "term"),
        app("plain.desktop", "", "plain"),
    ];
    let id = |icon: &str, exec: &str| {
        let action = Action {
            icon: icon.into(),
            exec: exec.into(),
            ..Default::default()
        };
        app_of_action(&apps, &action).map(|a| a.id.as_str())
    };
    assert_eq!(id("other", "term"), Some("term.desktop"));
    assert_eq!(id("nautilus", "nautilus ~/Code"), Some("files.desktop"));
    assert_eq!(id("terminal", "make build"), None);
    assert_eq!(id("", "loginctl lock-session"), None);
}
