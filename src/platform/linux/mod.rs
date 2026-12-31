pub mod cosmic_tracker;
pub mod overlay;
pub mod settings_ui;
pub mod x11_tracker;

use crate::config::{AppCommand, SharedState};
use crate::platform::WindowTracker;
use crate::platform::linux::cosmic_tracker::CosmicWindowTracker;
use crate::platform::linux::overlay::{MonitorOverlay, SharedOverlayEnv};
use crate::platform::linux::settings_ui::SettingsWindowController;
use crate::platform::linux::x11_tracker::X11WindowTracker;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

pub fn run(state: SharedState, cmd_rx: Receiver<AppCommand>, open_settings_on_start: bool) {
    gtk::init().expect("Failed to initialize GTK3");

    let env = Rc::new(RefCell::new(SharedOverlayEnv {
        config: state.config(),
        paused_or_hidden: state.is_paused(),
        windows_top_to_bottom: Vec::new(),
    }));

    let display = gdk::Display::default().expect("No GDK display available");
    let overlays = Rc::new(RefCell::new(build_overlays(&display, &env)));

    {
        let overlays_ref = Rc::clone(&overlays);
        let env_ref = Rc::clone(&env);
        let rebuild = move |disp: &gdk::Display| {
            let mut list = overlays_ref.borrow_mut();
            for item in list.drain(..) {
                item.destroy();
            }
            *list = build_overlays(disp, &env_ref);
        };
        let rebuild_removed = rebuild.clone();
        display.connect_monitor_added(move |disp, _| rebuild(disp));
        display.connect_monitor_removed(move |disp, _| rebuild_removed(disp));
    }

    let settings = Rc::new(SettingsWindowController::new());
    if open_settings_on_start {
        settings.present(state.clone());
    }

    let mut tracker: Option<Box<dyn WindowTracker>> = CosmicWindowTracker::try_new()
        .map(|t| Box::new(t) as Box<dyn WindowTracker>)
        .or_else(|| X11WindowTracker::try_new().map(|t| Box::new(t) as Box<dyn WindowTracker>));

    let mut cached_snapshot = crate::platform::DesktopSnapshot::default();
    let mut last_window_poll = Instant::now() - Duration::from_secs(1);
    let mut last_clear_counter = state.clear_counter();
    let mut last_cat_counter = state.cat_counter();
    let mut cached_cfg = state.config();
    let mut cached_gen = state.generation();

    let settings_ref = Rc::clone(&settings);
    let overlays_tick = Rc::clone(&overlays);
    let env_tick = Rc::clone(&env);

    glib::timeout_add_local(Duration::from_millis(32), move || {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                AppCommand::OpenSettings => settings_ref.present(state.clone()),
                AppCommand::TogglePause => {
                    state.toggle_pause();
                }
                AppCommand::SummonCat => state.summon_cat(),
                AppCommand::ClearSnow => state.request_clear_snow(),
                AppCommand::Quit => {
                    gtk::main_quit();
                    return glib::ControlFlow::Break;
                }
            }
        }

        let now = Instant::now();
        let current_gen = state.generation();
        if current_gen != cached_gen {
            cached_cfg = state.config();
            cached_gen = current_gen;
            for overlay in overlays_tick.borrow_mut().iter_mut() {
                overlay.sync_layer(cached_cfg.layer);
            }
        }

        let current_clear = state.clear_counter();
        if current_clear != last_clear_counter {
            last_clear_counter = current_clear;
            for overlay in overlays_tick.borrow().iter() {
                overlay.clear_snow();
            }
        }

        let current_cat = state.cat_counter();
        if current_cat != last_cat_counter {
            last_cat_counter = current_cat;
            for overlay in overlays_tick.borrow().iter() {
                overlay.summon_cat();
            }
        }

        if let Some(ref mut backend) = tracker
            && now.duration_since(last_window_poll) >= Duration::from_millis(80)
        {
            last_window_poll = now;
            cached_snapshot = backend.poll(&[]);
        }

        let paused_or_hidden = state.is_paused()
            || (cached_cfg.pause_on_fullscreen && cached_snapshot.fullscreen_active);

        {
            let mut shared = env_tick.borrow_mut();
            shared.config = cached_cfg.clone();
            shared.paused_or_hidden = paused_or_hidden;
            shared
                .windows_top_to_bottom
                .clone_from(&cached_snapshot.windows_top_to_bottom);
        }

        glib::ControlFlow::Continue
    });

    gtk::main();
}

fn build_overlays(
    display: &gdk::Display,
    env: &Rc<RefCell<SharedOverlayEnv>>,
) -> Vec<MonitorOverlay> {
    let count = display.n_monitors();
    let mut overlays = Vec::with_capacity(count as usize);
    for idx in 0..count {
        if let Some(monitor) = display.monitor(idx) {
            overlays.push(MonitorOverlay::new(&monitor, Rc::clone(env)));
        }
    }
    overlays
}
