use crate::core::collider::WindowCollider;
use crate::platform::{DesktopSnapshot, WindowTracker};
use std::ffi::c_void;
use std::mem::size_of;
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetSystemMetrics, GetWindowLongW, GetWindowRect, IsIconic,
    IsWindowVisible, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

pub struct Win32WindowTracker;

impl Win32WindowTracker {
    pub fn new() -> Self {
        Self
    }
}

struct EnumContext<'a> {
    ignored_ids: &'a [u64],
    windows: Vec<WindowCollider>,
    virtual_rect: RECT,
    fullscreen_window_detected: bool,
}

impl WindowTracker for Win32WindowTracker {
    fn poll(&mut self, ignored_ids: &[u64]) -> DesktopSnapshot {
        let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
        let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };

        let mut ctx = EnumContext {
            ignored_ids,
            windows: Vec::new(),
            virtual_rect: RECT {
                left: vx,
                top: vy,
                right: vx + vw,
                bottom: vy + vh,
            },
            fullscreen_window_detected: false,
        };

        unsafe {
            EnumWindows(
                Some(enum_window_proc),
                &mut ctx as *mut EnumContext as LPARAM,
            );
        }

        let mut state = 0i32;
        let d3d_fullscreen = unsafe {
            SHQueryUserNotificationState(&mut state) == 0
                && (state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_BUSY)
        };

        DesktopSnapshot {
            windows_top_to_bottom: ctx.windows,
            fullscreen_active: d3d_fullscreen || ctx.fullscreen_window_detected,
        }
    }
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam as *mut EnumContext) };
    let id = hwnd as usize as u64;
    if ctx.ignored_ids.contains(&id) {
        return 1;
    }

    if unsafe { IsWindowVisible(hwnd) } == 0 || unsafe { IsIconic(hwnd) } != 0 {
        return 1;
    }

    let mut cloaked: u32 = 0;
    let cloaked_hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut u32 as *mut c_void,
            size_of::<u32>() as u32,
        )
    };
    if cloaked_hr == 0 && cloaked != 0 {
        return 1;
    }

    let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    if (ex_style & WS_EX_TOOLWINDOW) != 0
        || (ex_style & WS_EX_TRANSPARENT) != 0
        || (ex_style & WS_EX_NOACTIVATE) != 0
    {
        return 1;
    }

    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut rect as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
    };
    if hr != 0 && unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return 1;
    }

    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width < 60 || height < 32 {
        return 1;
    }

    let vr = ctx.virtual_rect;
    let vr_w = vr.right - vr.left;
    let vr_h = vr.bottom - vr.top;
    if rect.left <= vr.left && rect.top <= vr.top && width >= vr_w && height >= vr_h {
        ctx.fullscreen_window_detected = true;
    }

    ctx.windows.push(WindowCollider {
        id,
        x: rect.left,
        y: rect.top,
        width,
        height,
    });
    1
}
