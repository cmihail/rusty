//! Lets entries start the other rusty programs by name. They are installed next to the daemon, in a
//! directory that a session started by a display manager may not have on PATH.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// `path` with the directory of `argv0` added last. None when it needs no change. argv0 is used
/// because the resolved executable is in a Nix store directory of its own.
pub fn with_own_dir(path: Option<&OsStr>, argv0: &Path) -> Option<OsString> {
    let own = argv0.parent().filter(|dir| dir.is_absolute())?;
    let mut dirs: Vec<PathBuf> = std::env::split_paths(path?).collect();
    if dirs.iter().any(|dir| dir == own) {
        return None;
    }
    dirs.push(own.to_path_buf());
    std::env::join_paths(dirs).ok()
}
