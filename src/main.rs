#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod config;
mod core;
mod i18n;
mod platform;
mod tray;

use crate::config::{Config, SharedState};
use std::sync::mpsc;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    #[cfg(target_os = "windows")]
    if args.iter().any(|arg| arg == "--settings-ui") {
        platform::windows::settings_ui::run_settings_modal();
        return;
    }

    let open_settings_on_start = args.iter().any(|arg| arg == "--settings");

    let initial_config = Config::load();
    let _ = initial_config.save();
    let state = SharedState::new(initial_config);

    let (cmd_tx, cmd_rx) = mpsc::channel();
    let _tray_handle = tray::init_tray(state.clone(), cmd_tx);

    #[cfg(target_os = "linux")]
    platform::linux::run(state, cmd_rx, open_settings_on_start);

    #[cfg(target_os = "windows")]
    platform::windows::run(state, cmd_rx, open_settings_on_start);
}
