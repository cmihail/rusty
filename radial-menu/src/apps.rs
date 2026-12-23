//! Installed apps from .desktop files, for the app picker.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::config::Action;
use crate::presets::builtin_icon;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DesktopApp {
    /// Desktop file id, e.g. org.gnome.Nautilus.desktop.
    pub id: String,
    pub name: String,
    pub icon: String,
    pub exec: String,
}

/// Drops %f, %U and the other field codes, which only make sense when files are passed in.
pub fn strip_field_codes(exec: &str) -> String {
    let mut out = String::new();
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            if let Some(next) = chars.next() {
                if next == '%' {
                    out.push('%');
                }
            }
            continue;
        }
        out.push(c);
    }
    out.split(' ')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parses the [Desktop Entry] group. Returns None for files the picker should not list.
pub fn parse_desktop_entry(content: &str, id: &str) -> Option<DesktopApp> {
    let mut app = DesktopApp {
        id: id.to_string(),
        ..Default::default()
    };
    let (mut in_entry, mut hidden, mut is_app) = (false, false, false);
    for line in content.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "Name" => app.name = value.to_string(),
            "Icon" => app.icon = value.to_string(),
            "Exec" => app.exec = strip_field_codes(value),
            "Type" => is_app = value == "Application",
            "NoDisplay" | "Hidden" if value == "true" => hidden = true,
            _ => {}
        }
    }
    (is_app && !hidden && !app.name.is_empty() && !app.exec.is_empty()).then_some(app)
}

pub fn application_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").ok();
    let user_data = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| home.map(|h| format!("{h}/.local/share")));
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());

    let mut dirs = Vec::new();
    if let Some(u) = user_data {
        dirs.push(PathBuf::from(u).join("applications"));
    }
    dirs.extend(
        system
            .split(':')
            .filter(|d| !d.is_empty())
            .map(|d| PathBuf::from(d).join("applications")),
    );
    dirs
}

fn desktop_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            desktop_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "desktop") {
            out.push(path);
        }
    }
}

/// Earlier directories win, as in the XDG spec, so a user override hides the system file.
pub fn load_desktop_apps(dirs: &[PathBuf]) -> Vec<DesktopApp> {
    let mut apps = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut seen_launchers = HashSet::new();
    for dir in dirs {
        let mut files = Vec::new();
        desktop_files(dir, &mut files);
        files.sort();
        for path in files {
            let Ok(rel) = path.strip_prefix(dir) else {
                continue;
            };
            let id = rel.to_string_lossy().replace('/', "-");
            if !seen_ids.insert(id.clone()) {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            // Some apps ship the same launcher under two ids.
            if let Some(app) = parse_desktop_entry(&content, &id) {
                if seen_launchers.insert((app.name.clone(), app.exec.clone())) {
                    apps.push(app);
                }
            }
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// The app an entry starts: the one with its command, otherwise the one with its icon, for entries
/// whose command was edited.
pub fn app_of_action<'a>(apps: &'a [DesktopApp], action: &Action) -> Option<&'a DesktopApp> {
    let by_icon = || {
        let own_icon = !action.icon.is_empty() && builtin_icon(&action.icon).is_none();
        apps.iter().find(|a| own_icon && a.icon == action.icon)
    };
    apps.iter().find(|a| a.exec == action.exec).or_else(by_icon)
}

/// Names that start with the query come first, then names that contain it elsewhere.
pub fn filter_apps<'a>(apps: &'a [DesktopApp], query: &str) -> Vec<&'a DesktopApp> {
    let q = query.to_lowercase();
    let (mut prefix, mut rest) = (Vec::new(), Vec::new());
    for a in apps {
        let name = a.name.to_lowercase();
        if name.starts_with(&q) {
            prefix.push(a);
        } else if name.contains(&q) {
            rest.push(a);
        }
    }
    prefix.extend(rest);
    prefix
}
