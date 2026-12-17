//! Switches the active workspace between tiling and scrolling, as rusty-de's dock does.

use serde::Deserialize;

use crate::hyprland::hyprctl;

pub const TOGGLE_FLAG: &str = "--toggle-layout";
pub const TOGGLE_EXEC: &str = "rusty-radial-menu --toggle-layout";

const SCROLLING: &str = "scrolling";
const FALLBACK_TILING: &str = "dwindle";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WorkspaceLayout {
    pub id: i64,
    #[serde(rename = "tiledLayout")]
    pub layout: String,
}

#[derive(Deserialize)]
struct LayoutOption {
    str: Option<String>,
}

impl WorkspaceLayout {
    pub fn icon(&self) -> &'static str {
        if self.layout == SCROLLING {
            "layout-scrolling"
        } else {
            "layout-tiling"
        }
    }
}

/// Reads `hyprctl activeworkspace -j`. Named workspaces have no number to match a workspace rule
/// by, so they are left out.
pub fn parse_active(json: &str) -> Option<WorkspaceLayout> {
    serde_json::from_str::<WorkspaceLayout>(json)
        .ok()
        .filter(|w| w.id > 0)
}

/// Scrolling from any tiling layout, and back to the default one, or to dwindle when scrolling is
/// the default.
pub fn toggled<'a>(current: &str, default: &'a str) -> &'a str {
    if current != SCROLLING {
        SCROLLING
    } else if default != SCROLLING {
        default
    } else {
        FALLBACK_TILING
    }
}

pub fn active() -> Option<WorkspaceLayout> {
    parse_active(&hyprctl(&["activeworkspace", "-j"])?)
}

/// Lasts until the Hyprland config is reloaded. The rule merges into the workspace's existing one,
/// so its monitor and other settings stay.
pub fn toggle_active() -> Result<(), String> {
    let workspace = active().ok_or("no numbered workspace is active")?;
    let default = hyprctl(&["getoption", "general:layout", "-j"])
        .and_then(|json| serde_json::from_str::<LayoutOption>(&json).ok())
        .and_then(|option| option.str)
        .unwrap_or_else(|| FALLBACK_TILING.to_string());
    let lua = format!(
        "hl.workspace_rule({{ workspace = '{}', layout = '{}' }})",
        workspace.id,
        toggled(&workspace.layout, &default)
    );
    match hyprctl(&["eval", &lua]).as_deref().map(str::trim) {
        Some("ok") => Ok(()),
        other => Err(format!(
            "hyprctl rejected the layout rule: {}",
            other.unwrap_or("hyprctl failed")
        )),
    }
}
