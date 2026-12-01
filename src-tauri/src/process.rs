//! Windows process flags shared by git reading and launching.

use std::process::Command;

/// No console window flashes when spawning console programs (git, vswhere).
#[cfg(windows)]
pub fn hide_console_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn hide_console_window(_command: &mut Command) {}

/// Gives a console program (the PowerShell fallback) its own new window.
#[cfg(windows)]
pub fn new_console_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    command.creation_flags(CREATE_NEW_CONSOLE);
}

#[cfg(not(windows))]
pub fn new_console_window(_command: &mut Command) {}
