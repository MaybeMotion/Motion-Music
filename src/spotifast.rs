//! Motion Music desktop command.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod entrypoint;

fn main() -> eframe::Result<()> {
    entrypoint::run()
}
