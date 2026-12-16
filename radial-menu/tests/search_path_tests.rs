use rusty_radial_menu::search_path::with_own_dir;
use std::ffi::{OsStr, OsString};
use std::path::Path;

const DAEMON: &str = "/home/u/.nix-profile/bin/rusty-radial-menu";

#[test]
fn adds_the_daemons_directory_last() {
    assert_eq!(
        with_own_dir(Some(OsStr::new("/usr/bin:/bin")), Path::new(DAEMON)),
        Some(OsString::from("/usr/bin:/bin:/home/u/.nix-profile/bin"))
    );
}

#[test]
fn keeps_a_path_that_already_has_the_directory() {
    let path = OsStr::new("/home/u/.nix-profile/bin:/usr/bin");
    assert_eq!(with_own_dir(Some(path), Path::new(DAEMON)), None);
}

#[test]
fn ignores_a_relative_or_bare_program_name() {
    let path = Some(OsStr::new("/usr/bin"));
    assert_eq!(with_own_dir(path, Path::new("rusty-radial-menu")), None);
    assert_eq!(with_own_dir(path, Path::new("./rusty-radial-menu")), None);
}
