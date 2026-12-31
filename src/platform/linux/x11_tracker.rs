use crate::core::collider::WindowCollider;
use crate::platform::{DesktopSnapshot, WindowTracker};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, MapState};
use x11rb::rust_connection::RustConnection;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        _NET_CLIENT_LIST_STACKING,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_WINDOW_TYPE_TOOLTIP,
        _NET_WM_WINDOW_TYPE_NOTIFICATION,
        _NET_WM_WINDOW_TYPE_POPUP_MENU,
        _NET_WM_WINDOW_TYPE_DROPDOWN_MENU,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_FULLSCREEN,
    }
}

pub struct X11WindowTracker {
    conn: RustConnection,
    root: u32,
    screen_w: i32,
    screen_h: i32,
    atoms: Atoms,
}

impl X11WindowTracker {
    pub fn try_new() -> Option<Self> {
        let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        if is_wayland {
            return None;
        }
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let screen = &conn.setup().roots[screen_num];
        let root = screen.root;
        let screen_w = i32::from(screen.width_in_pixels);
        let screen_h = i32::from(screen.height_in_pixels);
        let atoms = Atoms::new(&conn).ok()?.reply().ok()?;

        Some(Self {
            conn,
            root,
            screen_w,
            screen_h,
            atoms,
        })
    }

    fn read_atom_list(&self, window: u32, property: Atom) -> Vec<u32> {
        let Ok(cookie) = self
            .conn
            .get_property(false, window, property, AtomEnum::ANY, 0, 1024)
        else {
            return Vec::new();
        };
        let Ok(reply) = cookie.reply() else {
            return Vec::new();
        };
        reply
            .value32()
            .map(|iter| iter.collect())
            .unwrap_or_default()
    }

    fn is_ignored_window_type(&self, window: u32) -> bool {
        let types = self.read_atom_list(window, self.atoms._NET_WM_WINDOW_TYPE);
        types.iter().any(|&t| {
            t == self.atoms._NET_WM_WINDOW_TYPE_DESKTOP
                || t == self.atoms._NET_WM_WINDOW_TYPE_DOCK
                || t == self.atoms._NET_WM_WINDOW_TYPE_TOOLTIP
                || t == self.atoms._NET_WM_WINDOW_TYPE_NOTIFICATION
                || t == self.atoms._NET_WM_WINDOW_TYPE_POPUP_MENU
                || t == self.atoms._NET_WM_WINDOW_TYPE_DROPDOWN_MENU
        })
    }
}

impl WindowTracker for X11WindowTracker {
    fn poll(&mut self, ignored_ids: &[u64]) -> DesktopSnapshot {
        let stacking = self.read_atom_list(self.root, self.atoms._NET_CLIENT_LIST_STACKING);
        let mut windows_top_to_bottom = Vec::new();
        let mut fullscreen_active = false;

        for &win in stacking.iter().rev() {
            if ignored_ids.contains(&u64::from(win)) {
                continue;
            }
            let Ok(attr_cookie) = self.conn.get_window_attributes(win) else {
                continue;
            };
            let Ok(attrs) = attr_cookie.reply() else {
                continue;
            };
            if attrs.map_state != MapState::VIEWABLE || attrs.override_redirect {
                continue;
            }

            let states = self.read_atom_list(win, self.atoms._NET_WM_STATE);
            if states.contains(&self.atoms._NET_WM_STATE_HIDDEN) {
                continue;
            }
            if self.is_ignored_window_type(win) {
                continue;
            }

            let Ok(geom_cookie) = self.conn.get_geometry(win) else {
                continue;
            };
            let Ok(geom) = geom_cookie.reply() else {
                continue;
            };
            let Ok(trans_cookie) = self.conn.translate_coordinates(win, self.root, 0, 0) else {
                continue;
            };
            let Ok(trans) = trans_cookie.reply() else {
                continue;
            };

            let width = i32::from(geom.width);
            let height = i32::from(geom.height);
            let x = i32::from(trans.dst_x);
            let y = i32::from(trans.dst_y);

            if states.contains(&self.atoms._NET_WM_STATE_FULLSCREEN)
                || (x <= 0 && y <= 0 && width >= self.screen_w && height >= self.screen_h)
            {
                fullscreen_active = true;
            }

            windows_top_to_bottom.push(WindowCollider {
                id: u64::from(win),
                x,
                y,
                width,
                height,
            });
        }

        DesktopSnapshot {
            windows_top_to_bottom,
            fullscreen_active,
        }
    }
}
