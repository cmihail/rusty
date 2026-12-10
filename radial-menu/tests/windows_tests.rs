use rusty_radial_menu::windows::*;

fn client(class: &str, pid: i32, workspace: &str) -> Client {
    Client {
        address: "0xabc".into(),
        class: class.into(),
        pid,
        workspace: Workspace {
            id: -98,
            name: workspace.into(),
        },
    }
}

#[test]
fn program_skips_env_assignments_and_paths() {
    assert_eq!(
        command_program("proton-authenticator"),
        Some("proton-authenticator")
    );
    assert_eq!(command_program("/snap/bin/slack --x"), Some("slack"));
    assert_eq!(command_program("GDK_BACKEND=x11 foo -a"), Some("foo"));
    assert_eq!(command_program("  "), None);
}

#[test]
fn finds_a_minimized_window_by_class() {
    let clients = [
        client("proton-authenticator", 1, "4"),
        client("Proton-Authenticator", 2, MINIMIZED_WORKSPACE),
    ];
    let found = hidden_window("proton-authenticator", &clients, |_| None).unwrap();
    assert_eq!(found.pid, 2);
}

#[test]
fn finds_a_hidden_window_by_its_process() {
    let clients = [client("org.gnome.Nautilus", 7, "special:scratch")];
    let exe = |pid| (pid == 7).then(|| "nautilus".to_string());
    assert!(hidden_window("nautilus --new-window", &clients, exe).is_some());
}

#[test]
fn ignores_windows_on_regular_workspaces() {
    let clients = [client("alacritty", 1, "2")];
    assert!(hidden_window("alacritty", &clients, |_| None).is_none());
}

#[test]
fn minimized_window_moves_to_the_active_workspace_then_focuses() {
    let d = restore_dispatches(&client("x", 1, MINIMIZED_WORKSPACE), 3);
    assert_eq!(d.len(), 2);
    assert!(d[0].contains("workspace = '3'"));
    assert!(d[0].contains("window = 'address:0xabc'"));
    assert_eq!(d[1], "hl.dsp.focus({ window = 'address:0xabc' })");
}

#[test]
fn other_special_windows_are_only_focused() {
    let d = restore_dispatches(&client("x", 1, "special:scratch"), 3);
    assert_eq!(d, ["hl.dsp.focus({ window = 'address:0xabc' })"]);
}
