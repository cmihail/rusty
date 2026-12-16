//! Decides when a command an entry ran has failed in a way the user should hear about.

use std::time::Duration;

/// Later failures are not reported: the program did start, and tools such as a color picker also
/// exit with an error when the user cancels them.
pub const QUICK_EXIT: Duration = Duration::from_secs(1);

/// The text to show when `cmd`, run by sh, ended with `code` after `ran`. None when it worked, was
/// stopped by a signal (no code) or failed only after it had been running.
pub fn failure_message(cmd: &str, code: Option<i32>, ran: Duration) -> Option<String> {
    match code? {
        0 => None,
        126 => Some(format!("{cmd}: not executable")),
        127 => Some(format!("{cmd}: command not found")),
        code if ran < QUICK_EXIT => Some(format!("{cmd}: failed with exit code {code}")),
        _ => None,
    }
}
