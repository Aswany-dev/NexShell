use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{PhysicalPosition, PhysicalSize, State, WebviewWindow};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowFullscreenReport {
    pub is_fullscreen: bool,
    pub immersive_active: bool,
    pub fallback_borderless: bool,
    pub supported: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedWindowGeometry {
    pub was_maximized: bool,
    pub was_decorated: bool,
    pub outer_pos: Option<PhysicalPosition<i32>>,
    pub inner_size: Option<PhysicalSize<u32>>,
}

#[derive(Debug, Default)]
pub struct WindowFullscreenTracker {
    pub in_transition: bool,
    pub last_known_fullscreen: bool,
    pub immersive_active: bool,
    pub fallback_borderless: bool,
    pub saved: Option<SavedWindowGeometry>,
}

impl WindowFullscreenTracker {
    pub fn record_before_enter(&mut self, geometry: SavedWindowGeometry) {
        if self.saved.is_none() {
            self.saved = Some(geometry);
        }
        self.in_transition = true;
    }

    pub fn complete_enter(&mut self, is_fullscreen: bool, fallback_borderless: bool) {
        self.in_transition = false;
        self.last_known_fullscreen = is_fullscreen;
        self.immersive_active = true;
        self.fallback_borderless = fallback_borderless;
    }

    pub fn begin_exit(&mut self) -> Option<SavedWindowGeometry> {
        self.in_transition = true;
        self.saved.take()
    }

    pub fn complete_exit(&mut self, is_fullscreen: bool) {
        self.in_transition = false;
        self.last_known_fullscreen = is_fullscreen;
        self.immersive_active = false;
        self.fallback_borderless = false;
    }

    pub fn handle_os_fullscreen_change(&mut self, current_fs: bool) -> Option<bool> {
        if self.in_transition || current_fs == self.last_known_fullscreen {
            return None;
        }
        self.last_known_fullscreen = current_fs;
        if !current_fs && self.immersive_active && !self.fallback_borderless {
            self.immersive_active = false;
            self.saved = None;
            return Some(false);
        }
        if current_fs && !self.immersive_active {
            self.immersive_active = true;
            return Some(true);
        }
        Some(current_fs)
    }

    pub fn build_report(
        &self,
        is_fullscreen: bool,
        supported: bool,
        message: Option<String>,
    ) -> WindowFullscreenReport {
        WindowFullscreenReport {
            is_fullscreen,
            immersive_active: self.immersive_active,
            fallback_borderless: self.fallback_borderless,
            supported,
            message,
        }
    }
}

pub type SharedWindowTracker = Arc<Mutex<WindowFullscreenTracker>>;

#[tauri::command]
pub async fn set_immersive_fullscreen(
    window: WebviewWindow,
    tracker: State<'_, SharedWindowTracker>,
    enabled: bool,
) -> Result<WindowFullscreenReport, String> {
    if enabled {
        let was_maximized = window.is_maximized().unwrap_or(false);
        let was_decorated = window.is_decorated().unwrap_or(true);
        let outer_pos = window.outer_position().ok();
        let inner_size = window.inner_size().ok();

        {
            let mut t = tracker
                .lock()
                .map_err(|_| "Window fullscreen tracker lock poisoned".to_string())?;
            t.record_before_enter(SavedWindowGeometry {
                was_maximized,
                was_decorated,
                outer_pos,
                inner_size,
            });
        }

        let native_res = window.set_fullscreen(true);
        let is_fs = native_res.is_ok() && window.is_fullscreen().unwrap_or(false);

        if is_fs {
            let mut t = tracker
                .lock()
                .map_err(|_| "Window fullscreen tracker lock poisoned".to_string())?;
            t.complete_enter(true, false);
            return Ok(t.build_report(true, true, None));
        }

        // Graceful fallback: borderless maximized window when OS/compositor declines fullscreen
        let _ = window.set_decorations(false);
        let _ = window.maximize();
        let mut t = tracker
            .lock()
            .map_err(|_| "Window fullscreen tracker lock poisoned".to_string())?;
        t.complete_enter(false, true);
        let reason = native_res.err().map(|e| e.to_string()).unwrap_or_else(|| {
            "Native fullscreen unavailable; using borderless maximized mode.".into()
        });
        return Ok(t.build_report(false, false, Some(reason)));
    }

    let saved = {
        let mut t = tracker
            .lock()
            .map_err(|_| "Window fullscreen tracker lock poisoned".to_string())?;
        t.begin_exit()
    };

    let _ = window.set_fullscreen(false);
    let was_decorated = saved.map(|g| g.was_decorated).unwrap_or(true);
    let _ = window.set_decorations(was_decorated);

    if let Some(geom) = saved {
        if geom.was_maximized {
            let _ = window.maximize();
        } else {
            let _ = window.unmaximize();
            if let Some(size) = geom.inner_size {
                let _ = window.set_size(size);
            }
            if let Some(pos) = geom.outer_pos {
                let _ = window.set_position(pos);
            }
        }
    }

    let is_fs = window.is_fullscreen().unwrap_or(false);
    let mut t = tracker
        .lock()
        .map_err(|_| "Window fullscreen tracker lock poisoned".to_string())?;
    t.complete_exit(is_fs);
    Ok(t.build_report(is_fs, true, None))
}

#[tauri::command]
pub async fn get_window_fullscreen_state(
    window: WebviewWindow,
    tracker: State<'_, SharedWindowTracker>,
) -> Result<WindowFullscreenReport, String> {
    let is_fs = window.is_fullscreen().unwrap_or(false);
    let t = tracker
        .lock()
        .map_err(|_| "Window fullscreen tracker lock poisoned".to_string())?;
    Ok(t.build_report(is_fs, true, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_geometry(was_maximized: bool) -> SavedWindowGeometry {
        SavedWindowGeometry {
            was_maximized,
            was_decorated: true,
            outer_pos: Some(PhysicalPosition::new(120, 80)),
            inner_size: Some(PhysicalSize::new(1360, 860)),
        }
    }

    #[test]
    fn tracker_preserves_first_saved_geometry_and_restores_on_exit() {
        let mut tracker = WindowFullscreenTracker::default();
        tracker.record_before_enter(sample_geometry(false));
        tracker.complete_enter(true, false);
        assert!(tracker.immersive_active);
        assert!(tracker.last_known_fullscreen);
        assert!(!tracker.fallback_borderless);

        // Re-entering while already saved must not overwrite the original windowed geometry
        tracker.record_before_enter(SavedWindowGeometry {
            was_maximized: true,
            was_decorated: false,
            outer_pos: Some(PhysicalPosition::new(0, 0)),
            inner_size: Some(PhysicalSize::new(1920, 1080)),
        });
        tracker.complete_enter(true, false);

        let restored = tracker.begin_exit().expect("saved geometry should exist");
        assert!(!restored.was_maximized);
        assert!(restored.was_decorated);
        assert_eq!(restored.inner_size, Some(PhysicalSize::new(1360, 860)));
        assert_eq!(restored.outer_pos, Some(PhysicalPosition::new(120, 80)));

        tracker.complete_exit(false);
        assert!(!tracker.immersive_active);
        assert!(!tracker.last_known_fullscreen);
        assert!(tracker.saved.is_none());
    }

    #[test]
    fn tracker_handles_os_initiated_fullscreen_exit_and_ignores_transitions() {
        let mut tracker = WindowFullscreenTracker::default();
        tracker.record_before_enter(sample_geometry(false));
        // Transition in progress suppresses spurious resize events
        assert_eq!(tracker.handle_os_fullscreen_change(true), None);

        tracker.complete_enter(true, false);
        assert_eq!(tracker.handle_os_fullscreen_change(true), None);
        assert_eq!(tracker.handle_os_fullscreen_change(false), Some(false));
        assert!(!tracker.immersive_active);
        assert!(!tracker.last_known_fullscreen);
        assert!(tracker.saved.is_none());
    }

    #[test]
    fn tracker_keeps_fallback_borderless_active_when_native_fs_false() {
        let mut tracker = WindowFullscreenTracker::default();
        tracker.record_before_enter(sample_geometry(true));
        tracker.complete_enter(false, true);
        assert!(tracker.immersive_active);
        assert!(tracker.fallback_borderless);
        assert_eq!(tracker.handle_os_fullscreen_change(false), None);
        assert!(tracker.immersive_active);
    }
}
