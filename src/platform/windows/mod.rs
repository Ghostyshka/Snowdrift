pub mod overlay;
pub mod settings_ui;
pub mod win_tracker;

use crate::config::{AppCommand, Config, SharedState};
use crate::platform::windows::overlay::Win32Overlay;
use crate::platform::windows::win_tracker::Win32WindowTracker;
use crate::platform::{DesktopSnapshot, WindowTracker};
use std::fs;
use std::process::{Child, Command};
use std::ptr::null_mut;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage, WM_QUIT,
};

pub fn run(state: SharedState, cmd_rx: Receiver<AppCommand>, open_settings_on_start: bool) {
    let mut overlay = Win32Overlay::new(&state.config());
    let mut tracker = Win32WindowTracker::new();
    let mut snapshot = DesktopSnapshot::default();
    let mut settings_child: Option<Child> = None;

    if open_settings_on_start {
        settings_child = spawn_settings_subprocess(settings_child);
    }

    let mut last_tick = Instant::now();
    let mut last_window_poll = Instant::now() - Duration::from_secs(1);
    let mut last_config_poll = Instant::now();
    let mut last_file_mtime: Option<SystemTime> = config_mtime();
    let mut last_clear_counter = state.clear_counter();
    let mut last_cat_counter = state.cat_counter();

    'main_loop: loop {
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break 'main_loop;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        crate::tray::poll_windows_tray_events(&state);

        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                AppCommand::OpenSettings => {
                    settings_child = spawn_settings_subprocess(settings_child);
                }
                AppCommand::TogglePause => {
                    state.toggle_pause();
                }
                AppCommand::SummonCat => {
                    state.summon_cat();
                }
                AppCommand::ClearSnow => {
                    state.request_clear_snow();
                }
                AppCommand::Quit => break 'main_loop,
            }
        }

        let now = Instant::now();
        if now.duration_since(last_config_poll) >= Duration::from_millis(200) {
            last_config_poll = now;
            let current_mtime = config_mtime();
            if current_mtime != last_file_mtime {
                last_file_mtime = current_mtime;
                let fresh = Config::load();
                state.update_config(|c| *c = fresh);
            }
        }

        let cfg = state.config();
        let current_clear = state.clear_counter();
        if current_clear != last_clear_counter {
            last_clear_counter = current_clear;
            overlay.clear_snow();
        }

        let current_cat = state.cat_counter();
        if current_cat != last_cat_counter {
            last_cat_counter = current_cat;
            overlay.summon_cat();
        }

        if now.duration_since(last_window_poll) >= Duration::from_millis(80) {
            last_window_poll = now;
            snapshot = tracker.poll(&[overlay.hwnd_id()]);
        }

        let dt = now.duration_since(last_tick).as_secs_f32();
        last_tick = now;

        let paused_or_hidden =
            state.is_paused() || (cfg.pause_on_fullscreen && snapshot.fullscreen_active);

        overlay.step(dt, &cfg, paused_or_hidden, &snapshot.windows_top_to_bottom);

        let frame_budget = Duration::from_millis(16);
        let elapsed = Instant::now().duration_since(now);
        if elapsed < frame_budget {
            thread::sleep(frame_budget - elapsed);
        }
    }

    if let Some(mut child) = settings_child {
        let _ = child.kill();
    }
}

fn config_mtime() -> Option<SystemTime> {
    let path = Config::config_path()?;
    fs::metadata(path).ok()?.modified().ok()
}

fn spawn_settings_subprocess(existing: Option<Child>) -> Option<Child> {
    if let Some(mut child) = existing
        && let Ok(None) = child.try_wait()
    {
        return Some(child);
    }
    let exe = std::env::current_exe().ok()?;
    Command::new(exe).arg("--settings-ui").spawn().ok()
}
