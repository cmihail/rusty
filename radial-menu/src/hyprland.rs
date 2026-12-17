//! Finds the running Hyprland instance. The daemon can outlive the Hyprland that started it, or be
//! started from a shell older than the running Hyprland, so its inherited
//! HYPRLAND_INSTANCE_SIGNATURE can name a dead instance and every hyprctl call would fail.

use std::path::{Path, PathBuf};
use std::process::Command;

pub const SIGNATURE_VAR: &str = "HYPRLAND_INSTANCE_SIGNATURE";

/// An instance directory under $XDG_RUNTIME_DIR/hypr with its hyprland.lock contents.
#[derive(Debug, Clone)]
pub struct Instance {
    pub signature: String,
    pub lock: String,
}

/// The pid and Wayland display a hyprland.lock records, one per line.
pub fn parse_lock(lock: &str) -> Option<(u32, &str)> {
    let mut lines = lock.lines();
    let pid = lines.next()?.trim().parse().ok()?;
    Some((pid, lines.next().unwrap_or("").trim()))
}

/// The start time a signature carries: `<hash>_<unix seconds>_<random>`.
fn started(signature: &str) -> u64 {
    signature
        .split('_')
        .nth(1)
        .and_then(|t| t.parse().ok())
        .unwrap_or(0)
}

/// The signature of a running instance: `current` while it still runs, otherwise the newest one on
/// `wayland_display`, otherwise the newest one. None when no instance runs.
pub fn live_signature(
    current: Option<&str>,
    instances: &[Instance],
    wayland_display: Option<&str>,
    alive: impl Fn(u32) -> bool,
) -> Option<String> {
    let live: Vec<(&Instance, &str)> = instances
        .iter()
        .filter_map(|i| {
            let (pid, display) = parse_lock(&i.lock)?;
            alive(pid).then_some((i, display))
        })
        .collect();
    if let Some(c) = current {
        if live.iter().any(|(i, _)| i.signature == c) {
            return Some(c.to_string());
        }
    }
    let newest = |on_display: bool| {
        live.iter()
            .filter(|(_, d)| !on_display || Some(*d) == wayland_display)
            .max_by_key(|(i, _)| started(&i.signature))
            .map(|(i, _)| i.signature.clone())
    };
    newest(true).or_else(|| newest(false))
}

fn instances(dir: &Path) -> Vec<Instance> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let signature = e.file_name().into_string().ok()?;
            let lock = std::fs::read_to_string(e.path().join("hyprland.lock")).ok()?;
            Some(Instance { signature, lock })
        })
        .collect()
}

fn runtime_hypr_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|d| !d.is_empty())
        .map(|d| PathBuf::from(d).join("hypr"))
}

/// The signature of the running Hyprland, read fresh on every call.
pub fn signature() -> Option<String> {
    let current = std::env::var(SIGNATURE_VAR).ok();
    let display = std::env::var("WAYLAND_DISPLAY").ok();
    live_signature(
        current.as_deref(),
        &instances(&runtime_hypr_dir()?),
        display.as_deref(),
        |pid| Path::new(&format!("/proc/{pid}")).exists(),
    )
}

/// Points `cmd`, and anything it starts, at the running Hyprland.
pub fn target_live(cmd: &mut Command) -> &mut Command {
    if let Some(sig) = signature() {
        cmd.env(SIGNATURE_VAR, sig);
    }
    cmd
}

/// The output of hyprctl, or None when it fails.
pub fn hyprctl(args: &[&str]) -> Option<String> {
    let out = target_live(&mut Command::new("hyprctl"))
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
