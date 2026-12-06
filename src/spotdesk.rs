//! SpotDesk desktop command.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod entrypoint;

fn main() -> eframe::Result<()> {
    if let Some(code) = spotcore::host::run_embedded_launcher() {
        std::process::exit(i32::from(code));
    }
    spotcore::host::enable_embedded_launcher()
        .map_err(|error| eframe::Error::AppCreation(Box::new(error)))?;
    entrypoint::run()
}
