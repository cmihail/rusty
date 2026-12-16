use rusty_radial_menu::launch::{failure_message, QUICK_EXIT};
use std::time::Duration;

const CMD: &str = "rusty-de --toggle-notifications";

#[test]
fn reports_a_command_that_cannot_start() {
    let late = QUICK_EXIT * 10;
    assert_eq!(
        failure_message(CMD, Some(127), late).as_deref(),
        Some("rusty-de --toggle-notifications: command not found")
    );
    assert_eq!(
        failure_message(CMD, Some(126), late).as_deref(),
        Some("rusty-de --toggle-notifications: not executable")
    );
}

#[test]
fn reports_other_errors_only_right_after_the_start() {
    assert_eq!(
        failure_message(CMD, Some(1), Duration::ZERO).as_deref(),
        Some("rusty-de --toggle-notifications: failed with exit code 1")
    );
    assert_eq!(failure_message(CMD, Some(1), QUICK_EXIT), None);
}

#[test]
fn stays_quiet_on_success_or_a_signal() {
    assert_eq!(failure_message(CMD, Some(0), Duration::ZERO), None);
    assert_eq!(failure_message(CMD, None, Duration::ZERO), None);
}
