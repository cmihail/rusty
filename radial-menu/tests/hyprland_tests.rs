use rusty_radial_menu::hyprland::*;

const OLD: &str = "efb5_1796900637_1546973816";
const NEW: &str = "efb5_1796995673_1230785173";

fn instance(signature: &str, pid: u32, display: &str) -> Instance {
    Instance {
        signature: signature.into(),
        lock: format!("{pid}\n{display}\n"),
    }
}

fn alive(pids: &'static [u32]) -> impl Fn(u32) -> bool {
    move |pid| pids.contains(&pid)
}

#[test]
fn lock_gives_pid_and_display() {
    assert_eq!(parse_lock("12805\nwayland-1\n"), Some((12805, "wayland-1")));
    assert_eq!(parse_lock("12805\n"), Some((12805, "")));
    assert_eq!(parse_lock(""), None);
    assert_eq!(parse_lock("abc\nwayland-1\n"), None);
}

#[test]
fn keeps_inherited_signature_while_it_runs() {
    let all = [instance(OLD, 1, "wayland-1"), instance(NEW, 2, "wayland-1")];
    assert_eq!(
        live_signature(Some(OLD), &all, Some("wayland-1"), alive(&[1, 2])),
        Some(OLD.into())
    );
}

#[test]
fn replaces_dead_inherited_signature_with_running_instance() {
    let all = [instance(OLD, 1, "wayland-1"), instance(NEW, 2, "wayland-1")];
    assert_eq!(
        live_signature(Some(OLD), &all, Some("wayland-1"), alive(&[2])),
        Some(NEW.into())
    );
    assert_eq!(
        live_signature(None, &all, Some("wayland-1"), alive(&[2])),
        Some(NEW.into())
    );
}

#[test]
fn prefers_instance_on_own_display_then_newest() {
    let all = [instance(OLD, 1, "wayland-1"), instance(NEW, 2, "wayland-2")];
    assert_eq!(
        live_signature(None, &all, Some("wayland-1"), alive(&[1, 2])),
        Some(OLD.into())
    );
    assert_eq!(
        live_signature(None, &all, Some("wayland-9"), alive(&[1, 2])),
        Some(NEW.into())
    );
}

#[test]
fn none_when_nothing_runs() {
    let all = [instance(OLD, 1, "wayland-1")];
    assert_eq!(
        live_signature(Some(OLD), &all, Some("wayland-1"), alive(&[])),
        None
    );
}
