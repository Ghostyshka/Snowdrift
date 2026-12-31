use crate::config::{AppCommand, SharedState};
use std::sync::mpsc::Sender;

const ICON_SIZE: usize = 32;

pub fn generate_snowflake_argb() -> Vec<u8> {
    let mut buf = vec![0u8; ICON_SIZE * ICON_SIZE * 4];
    let center = (ICON_SIZE as f32 - 1.0) * 0.5;

    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = dx.hypot(dy);
            if dist > 14.5 {
                continue;
            }

            let angle = dy.atan2(dx);
            let arm = (angle * 3.0).cos().abs();
            let branch =
                ((dist - 7.5).abs() < 1.8 && (angle * 6.0).cos().abs() > 0.55) as u8 as f32;

            let on_spine = (dx.abs() < 1.35 && dist < 13.5)
                || (dy.abs() < 1.35 && dist < 13.5)
                || ((dx.abs() - dy.abs()).abs() < 1.4 && dist < 12.0);

            let intensity = if dist < 3.0 || on_spine {
                1.0
            } else if arm > 0.92 && dist < 13.5 {
                0.95
            } else {
                branch * 0.85
            };

            if intensity > 0.05 {
                let alpha = (intensity * 255.0).clamp(0.0, 255.0) as u8;
                let idx = (y * ICON_SIZE + x) * 4;
                buf[idx] = alpha;
                buf[idx + 1] = 235;
                buf[idx + 2] = 246;
                buf[idx + 3] = 255;
            }
        }
    }
    buf
}

#[cfg(target_os = "linux")]
pub fn init_tray(
    state: SharedState,
    cmd_tx: Sender<AppCommand>,
) -> Option<ksni::blocking::Handle<LinuxTray>> {
    use ksni::blocking::TrayMethods;

    let tray = LinuxTray {
        state,
        cmd_tx,
        icon_argb: generate_snowflake_argb(),
    };
    tray.spawn().ok()
}

#[cfg(target_os = "linux")]
pub struct LinuxTray {
    state: SharedState,
    cmd_tx: Sender<AppCommand>,
    icon_argb: Vec<u8>,
}

#[cfg(target_os = "linux")]
impl ksni::Tray for LinuxTray {
    fn id(&self) -> String {
        "io.github.Ghostyshka.Snowdrift".into()
    }

    fn title(&self) -> String {
        "Snowdrift".into()
    }

    fn category(&self) -> ksni::Category {
        ksni::Category::ApplicationStatus
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![ksni::Icon {
            width: ICON_SIZE as i32,
            height: ICON_SIZE as i32,
            data: self.icon_argb.clone(),
        }]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.cmd_tx.send(AppCommand::OpenSettings);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{MenuItem, StandardItem};

        let tr = self.state.config().language.strings();
        let pause_label = if self.state.is_paused() {
            tr.tray_resume
        } else {
            tr.tray_pause
        };

        vec![
            MenuItem::Standard(StandardItem {
                label: tr.tray_settings.into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.cmd_tx.send(AppCommand::OpenSettings);
                }),
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: pause_label.into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.cmd_tx.send(AppCommand::TogglePause);
                }),
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: tr.tray_summon_cat.into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.cmd_tx.send(AppCommand::SummonCat);
                }),
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: tr.tray_clear_snow.into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.cmd_tx.send(AppCommand::ClearSnow);
                }),
                ..Default::default()
            }),
            MenuItem::Separator,
            MenuItem::Standard(StandardItem {
                label: tr.tray_quit.into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.cmd_tx.send(AppCommand::Quit);
                }),
                ..Default::default()
            }),
        ]
    }
}

#[cfg(target_os = "windows")]
mod win_tray {
    use super::*;
    use std::cell::RefCell;
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    pub struct WindowsTrayHolder {
        _tray: TrayIcon,
        settings_id: MenuId,
        pause_id: MenuId,
        cat_id: MenuId,
        clear_id: MenuId,
        quit_id: MenuId,
        cmd_tx: Sender<AppCommand>,
    }

    thread_local! {
        static WIN_TRAY: RefCell<Option<WindowsTrayHolder>> = const { RefCell::new(None) };
    }

    pub fn init(cmd_tx: Sender<AppCommand>) {
        let argb = generate_snowflake_argb();
        let mut rgba = Vec::with_capacity(argb.len());
        for px in argb.chunks_exact(4) {
            rgba.push(px[1]);
            rgba.push(px[2]);
            rgba.push(px[3]);
            rgba.push(px[0]);
        }

        let Ok(icon) = Icon::from_rgba(rgba, ICON_SIZE as u32, ICON_SIZE as u32) else {
            return;
        };

        let menu = Menu::new();
        let item_settings = MenuItem::new("Settings...", true, None);
        let item_pause = MenuItem::new("Pause / Resume Snowfall", true, None);
        let item_cat = MenuItem::new("Summon Snow Cat", true, None);
        let item_clear = MenuItem::new("Clear Accumulated Snow", true, None);
        let item_quit = MenuItem::new("Quit Snowdrift", true, None);

        let settings_id = item_settings.id().clone();
        let pause_id = item_pause.id().clone();
        let cat_id = item_cat.id().clone();
        let clear_id = item_clear.id().clone();
        let quit_id = item_quit.id().clone();

        let _ = menu.append(&item_settings);
        let _ = menu.append(&item_pause);
        let _ = menu.append(&item_cat);
        let _ = menu.append(&item_clear);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_quit);

        let Ok(tray) = TrayIconBuilder::new()
            .with_tooltip("Snowdrift")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .build()
        else {
            return;
        };

        WIN_TRAY.with(|slot| {
            *slot.borrow_mut() = Some(WindowsTrayHolder {
                _tray: tray,
                settings_id,
                pause_id,
                cat_id,
                clear_id,
                quit_id,
                cmd_tx,
            });
        });
    }

    pub fn poll() {
        WIN_TRAY.with(|slot| {
            let borrow = slot.borrow();
            let Some(holder) = borrow.as_ref() else {
                return;
            };
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                if event.id == holder.settings_id {
                    let _ = holder.cmd_tx.send(AppCommand::OpenSettings);
                } else if event.id == holder.pause_id {
                    let _ = holder.cmd_tx.send(AppCommand::TogglePause);
                } else if event.id == holder.cat_id {
                    let _ = holder.cmd_tx.send(AppCommand::SummonCat);
                } else if event.id == holder.clear_id {
                    let _ = holder.cmd_tx.send(AppCommand::ClearSnow);
                } else if event.id == holder.quit_id {
                    let _ = holder.cmd_tx.send(AppCommand::Quit);
                }
            }
        });
    }
}

#[cfg(target_os = "windows")]
pub fn init_tray(_state: SharedState, cmd_tx: Sender<AppCommand>) -> Option<()> {
    win_tray::init(cmd_tx);
    Some(())
}

#[cfg(target_os = "windows")]
pub fn poll_windows_tray_events(_state: &SharedState) {
    win_tray::poll();
}
