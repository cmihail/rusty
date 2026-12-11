//! Brings back an app's window from a special workspace instead of starting the app again, as the
//! dock does. Single-instance apps ignore a second start and leave their window hidden.

use serde::Deserialize;
use std::process::Command;

/// Where the dock parks minimized windows.
pub const MINIMIZED_WORKSPACE: &str = "special:minimized";

#[derive(Debug, Clone, Deserialize)]
pub struct Workspace {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Client {
    pub address: String,
    pub class: String,
    pub pid: i32,
    pub workspace: Workspace,
}

/// The program a command starts: its first word that is not an environment assignment.
pub fn command_program(exec: &str) -> Option<&str> {
    let word = exec.split_whitespace().find(|w| !w.contains('='))?;
    let name = word.rsplit('/').next()?;
    (!name.is_empty()).then_some(name)
}

/// A window of `program` on a special workspace. `exe_of` gives the program a pid runs.
pub fn hidden_window<'a>(
    exec: &str,
    clients: &'a [Client],
    exe_of: impl Fn(i32) -> Option<String>,
) -> Option<&'a Client> {
    let program = command_program(exec)?;
    clients.iter().find(|c| {
        c.workspace.name.starts_with("special:")
            && (c.class.eq_ignore_ascii_case(program) || exe_of(c.pid).as_deref() == Some(program))
    })
}

/// Lua dispatches that move a minimized window to `active` and focus it. Focusing a window on
/// another special workspace makes Hyprland show that workspace.
pub fn restore_dispatches(client: &Client, active: i64) -> Vec<String> {
    let window = format!("address:{}", client.address);
    let mut out = Vec::new();
    if client.workspace.name == MINIMIZED_WORKSPACE {
        out.push(format!(
            "hl.dsp.window.move({{ workspace = '{active}', follow = false, window = '{window}' }})"
        ));
    }
    out.push(format!("hl.dsp.focus({{ window = '{window}' }})"));
    out
}

fn hyprctl(args: &[&str]) -> Option<String> {
    let out = crate::hyprland::target_live(&mut Command::new("hyprctl"))
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn process_program(pid: i32) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    let name = exe.file_name()?.to_str()?;
    Some(name.trim_end_matches(" (deleted)").to_string())
}

/// Restores the hidden window of the program `exec` starts. False when there is none.
pub fn raise_hidden(exec: &str) -> bool {
    let Some(clients) = hyprctl(&["clients", "-j"])
        .and_then(|json| serde_json::from_str::<Vec<Client>>(&json).ok())
    else {
        return false;
    };
    let Some(client) = hidden_window(exec, &clients, process_program) else {
        return false;
    };
    let Some(active) = hyprctl(&["activeworkspace", "-j"])
        .and_then(|json| serde_json::from_str::<Workspace>(&json).ok())
    else {
        return false;
    };
    for lua in restore_dispatches(client, active.id) {
        let ok = hyprctl(&["dispatch", &lua]).is_some_and(|out| out.trim() == "ok");
        if !ok {
            eprintln!("rusty-radial-menu: hyprctl dispatch failed: {lua}");
            return false;
        }
    }
    true
}
