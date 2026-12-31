use crate::core::collider::WindowCollider;

#[derive(Debug, Default)]
pub struct DesktopSnapshot {
    pub windows_top_to_bottom: Vec<WindowCollider>,
    pub fullscreen_active: bool,
}

pub trait WindowTracker {
    fn poll(&mut self, ignored_ids: &[u64]) -> DesktopSnapshot;
}

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "windows")]
pub mod windows;
