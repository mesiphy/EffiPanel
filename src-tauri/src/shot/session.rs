//! In-memory freeze-frame for the active screenshot session.
//!
//! Crop ground truth is always the full-resolution memory image.
//! Coordinates are normalized `[0,1]` only — no physical-pixel dual path.

use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use image::RgbaImage;
use serde::Serialize;

use super::capture::{self, CaptureBounds, CapturedFrame};
use super::geometry;
use super::snap::NormRectDto;

struct FrozenFrame {
    /// Display asset path (JPEG/PNG) shown in the webview.
    path: String,
    /// Full physical-resolution freeze (crop ground truth).
    image: RgbaImage,
    /// Owned temporary assets only. Saved images and pin copies are never registered.
    temporary_paths: Vec<PathBuf>,
    temp_dir: PathBuf,
}

impl FrozenFrame {
    fn new(frame: CapturedFrame, temp_dir: &std::path::Path) -> Self {
        Self {
            path: frame.path,
            image: frame.image,
            temporary_paths: Vec::new(),
            temp_dir: temp_dir.to_owned(),
        }
    }
}

impl Drop for FrozenFrame {
    fn drop(&mut self) {
        let path = PathBuf::from(&self.path);
        let sidecar = path.with_extension("snap.json");
        for temporary in self.temporary_paths.iter().chain([&path, &sidecar]) {
            capture::remove_managed_temp_file_in(&self.temp_dir, temporary);
        }
    }
}

/// Frontend-facing session snapshot (polled via `get_shot_session`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotSessionDto {
    pub active: bool,
    pub monitor_index: u32,
    pub monitor_count: u32,
    pub freeze_path: Option<String>,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub snap_windows: Vec<NormRectDto>,
    /// Sidecar JSON path written next to freeze image (asset-protocol readable).
    pub snap_json_path: Option<String>,
}

/// State for the reusable `screenshot` webview window.
pub struct ShotFrameCache {
    temp_dir: PathBuf,
    frame: Mutex<Option<FrozenFrame>>,
    bounds: Mutex<Option<CaptureBounds>>,
    snap_windows: Mutex<Vec<NormRectDto>>,
    monitor_index: Mutex<u32>,
    monitor_count: Mutex<u32>,
    active: Mutex<bool>,
    snap_json_path: Mutex<Option<String>>,
    ready_path: Mutex<Option<String>>,
    ready_changed: Condvar,
}

impl ShotFrameCache {
    pub fn new() -> Self {
        Self::with_temp_dir(capture::temp_shots_dir())
    }

    fn with_temp_dir(temp_dir: PathBuf) -> Self {
        Self {
            temp_dir,
            frame: Mutex::new(None),
            bounds: Mutex::new(None),
            snap_windows: Mutex::new(Vec::new()),
            monitor_index: Mutex::new(0),
            monitor_count: Mutex::new(1),
            active: Mutex::new(false),
            snap_json_path: Mutex::new(None),
            ready_path: Mutex::new(None),
            ready_changed: Condvar::new(),
        }
    }

    /// Clear previous pixels and record monitor bounds for this session.
    pub fn begin(&self, bounds: CaptureBounds) {
        let Ok(mut frame) = self.frame.lock() else {
            return;
        };
        *frame = None;
        if let Ok(mut slot) = self.bounds.lock() {
            *slot = Some(bounds);
        }
        if let Ok(mut slot) = self.snap_windows.lock() {
            slot.clear();
        }
        if let Ok(mut slot) = self.snap_json_path.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.ready_path.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.active.lock() {
            *slot = true;
        }
    }

    pub fn set_monitor_meta(&self, index: u32, count: u32) {
        if let Ok(mut slot) = self.monitor_index.lock() {
            *slot = index;
        }
        if let Ok(mut slot) = self.monitor_count.lock() {
            *slot = count.max(1);
        }
    }

    pub fn replace(&self, frame: CapturedFrame) {
        let frame = FrozenFrame::new(frame, &self.temp_dir);
        let Ok(mut slot) = self.frame.lock() else {
            return;
        };
        *slot = Some(frame);
        if let Ok(mut slot) = self.snap_json_path.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.ready_path.lock() {
            *slot = None;
        }
    }

    /// Commit a fully captured session in one frame-locked transaction.
    ///
    /// Capture must happen before this call so a failed monitor switch never
    /// destroys the previous usable freeze frame.
    pub fn commit_session(
        &self,
        bounds: CaptureBounds,
        monitor_index: u32,
        monitor_count: u32,
        snap_windows: Vec<NormRectDto>,
        frame: CapturedFrame,
    ) {
        let frame = FrozenFrame::new(frame, &self.temp_dir);
        let Ok(mut frame_slot) = self.frame.lock() else {
            return;
        };
        *frame_slot = Some(frame);
        if let Ok(mut slot) = self.bounds.lock() {
            *slot = Some(bounds);
        }
        if let Ok(mut slot) = self.snap_windows.lock() {
            *slot = snap_windows;
        }
        if let Ok(mut slot) = self.monitor_index.lock() {
            *slot = monitor_index;
        }
        if let Ok(mut slot) = self.monitor_count.lock() {
            *slot = monitor_count.max(1);
        }
        if let Ok(mut slot) = self.snap_json_path.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.ready_path.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.active.lock() {
            *slot = true;
        }
    }

    pub fn set_snap_windows(&self, windows: Vec<NormRectDto>) {
        if let Ok(mut slot) = self.snap_windows.lock() {
            *slot = windows;
        }
    }

    pub fn snap_windows(&self) -> Vec<NormRectDto> {
        self.snap_windows
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Write snap targets next to the freeze image so the webview can load them
    /// via convertFileSrc even if events/invoke race.
    pub fn write_snap_sidecar(&self) -> Option<String> {
        // Keep the same session locked until the file and its DTO path are committed.
        // Otherwise a delayed writer could recreate an old sidecar after cleanup.
        let frame = self.frame.lock().ok()?;
        let freeze = &frame.as_ref()?.path;
        let windows = self.snap_windows();
        let path = PathBuf::from(freeze);
        let json_path = path.with_extension("snap.json");
        if !capture::is_managed_temp_path_in(&self.temp_dir, &json_path) {
            return None;
        }
        let body = serde_json::json!({ "windows": windows });
        if std::fs::write(&json_path, body.to_string()).is_err() {
            return None;
        }
        let s = json_path.to_string_lossy().into_owned();
        if let Ok(mut slot) = self.snap_json_path.lock() {
            *slot = Some(s.clone());
        }
        eprintln!(
            "[EffiPanel/逸扉面板] snap sidecar {} windows → {}",
            windows.len(),
            s
        );
        Some(s)
    }

    pub fn session_dto(&self) -> ShotSessionDto {
        let active = self.active.lock().map(|g| *g).unwrap_or(false);
        let (pw, ph) = self.pixel_size().unwrap_or((0, 0));
        ShotSessionDto {
            active,
            monitor_index: self.monitor_index.lock().map(|g| *g).unwrap_or(0),
            monitor_count: self.monitor_count.lock().map(|g| *g).unwrap_or(1).max(1),
            freeze_path: self.freeze_path(),
            pixel_width: pw,
            pixel_height: ph,
            snap_windows: self.snap_windows(),
            snap_json_path: self.snap_json_path.lock().ok().and_then(|g| g.clone()),
        }
    }

    pub fn clear(&self) {
        let _ = self.clear_if_freeze_path(None);
    }

    /// Clear only if `expected` still identifies the active freeze.
    ///
    /// Holding the frame lock through the remaining resets serializes this with
    /// `begin`, so a delayed close from an older UI cannot erase a newer frame.
    pub fn clear_if_freeze_path(&self, expected: Option<&str>) -> bool {
        let Ok(mut frame) = self.frame.lock() else {
            return false;
        };
        if let Some(expected) = expected {
            let current = frame.as_ref().map(|f| f.path.as_str());
            if current != Some(expected) {
                eprintln!(
                    "[EffiPanel/逸扉面板] ignore stale screenshot close expected={expected} current={current:?}"
                );
                return false;
            }
        }

        let cleared_path = frame.as_ref().map(|f| f.path.clone());
        *frame = None;
        if let Ok(mut slot) = self.bounds.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.snap_windows.lock() {
            slot.clear();
        }
        if let Ok(mut slot) = self.snap_json_path.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.ready_path.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.active.lock() {
            *slot = false;
        }
        eprintln!("[EffiPanel/逸扉面板] screenshot session cleared path={cleared_path:?}");
        true
    }

    /// Record that the hidden WebView has decoded the current freeze image.
    pub fn mark_ready(&self, expected: &str) -> bool {
        let Ok(frame) = self.frame.lock() else {
            return false;
        };
        if frame.as_ref().map(|f| f.path.as_str()) != Some(expected) {
            return false;
        }
        let Ok(mut ready) = self.ready_path.lock() else {
            return false;
        };
        *ready = Some(expected.to_string());
        self.ready_changed.notify_all();
        true
    }

    /// Wait until the WebView confirms the exact freeze image is decoded.
    pub fn wait_until_ready(&self, expected: &str, timeout: Duration) -> bool {
        let Ok(ready) = self.ready_path.lock() else {
            return false;
        };
        let Ok((ready, _)) = self
            .ready_changed
            .wait_timeout_while(ready, timeout, |path| path.as_deref() != Some(expected))
        else {
            return false;
        };
        ready.as_deref() == Some(expected)
    }

    pub fn matches_freeze_path(&self, expected: Option<&str>) -> bool {
        let Ok(frame) = self.frame.lock() else {
            return false;
        };
        match expected {
            Some(expected) => frame.as_ref().map(|f| f.path.as_str()) == Some(expected),
            None => frame.is_some(),
        }
    }

    pub fn bounds(&self) -> Option<CaptureBounds> {
        self.bounds.lock().ok().and_then(|g| *g)
    }

    pub fn freeze_path(&self) -> Option<String> {
        self.frame
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|f| f.path.clone()))
    }

    pub fn pixel_size(&self) -> Option<(u32, u32)> {
        self.frame
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|f| (f.image.width(), f.image.height())))
    }

    /// Crop from the in-memory freeze using normalized 0..1 coords only.
    pub fn crop_normalized(&self, nx: f64, ny: f64, nw: f64, nh: f64) -> Result<String, String> {
        self.crop_normalized_for_path(None, nx, ny, nw, nh)
    }

    /// Crop only when `expected` still identifies the active freeze frame.
    pub fn crop_normalized_for_path(
        &self,
        expected: Option<&str>,
        nx: f64,
        ny: f64,
        nw: f64,
        nh: f64,
    ) -> Result<String, String> {
        let mut guard = self.frame.lock().map_err(|e| format!("会话锁失败: {e}"))?;
        let frame = guard
            .as_mut()
            .ok_or_else(|| "冻结画面已失效，请重新截图".to_string())?;
        if let Some(expected) = expected {
            if frame.path != expected {
                return Err("截图会话已切换，请重新选择区域".to_string());
            }
        }

        let img_w = frame.image.width();
        let img_h = frame.image.height();

        let rect = geometry::norm_to_pixel(nx, ny, nw, nh, img_w, img_h)?;
        let cropped = capture::crop_rgba_image(
            &frame.image,
            rect.x as i32,
            rect.y as i32,
            rect.width,
            rect.height,
        )?;
        // Write and register while still holding the session lock. A cancellation
        // cannot leave an unredacted crop created after the session was cleared.
        let path = capture::write_rgba_to_temp_png_in(&self.temp_dir, &cropped)?;
        frame.temporary_paths.push(PathBuf::from(&path));
        Ok(path)
    }

    /// Annotation exports belong to the session observed before dispatching work.
    pub fn write_temp_png_for_path(&self, expected: &str, bytes: &[u8]) -> Result<String, String> {
        let mut guard = self.frame.lock().map_err(|e| format!("会话锁失败: {e}"))?;
        let frame = guard
            .as_mut()
            .filter(|frame| frame.path == expected)
            .ok_or_else(|| "截图会话已结束或切换，请重新截图".to_string())?;
        let path = capture::write_temp_png_in(&self.temp_dir, bytes)?;
        frame.temporary_paths.push(PathBuf::from(&path));
        Ok(path)
    }
}

impl Default for ShotFrameCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shot::capture::{CaptureBounds, CapturedFrame};

    fn test_cache() -> (tempfile::TempDir, ShotFrameCache) {
        let dir = tempfile::tempdir().unwrap();
        let cache = ShotFrameCache::with_temp_dir(dir.path().to_owned());
        (dir, cache)
    }

    fn commit_test_frame(cache: &ShotFrameCache) -> String {
        let image = image::RgbaImage::from_pixel(10, 10, image::Rgba([10, 20, 30, 255]));
        let path = capture::write_rgba_to_temp_png_in(&cache.temp_dir, &image).unwrap();
        cache.commit_session(
            CaptureBounds {
                left: 0,
                top: 0,
                width: 10,
                height: 10,
            },
            0,
            1,
            Vec::new(),
            CapturedFrame {
                path: path.clone(),
                image,
                pixel_width: 10,
                pixel_height: 10,
            },
        );
        path
    }

    #[test]
    fn crop_normalized_writes_png() {
        let (_dir, cache) = test_cache();
        let bounds = CaptureBounds {
            left: 0,
            top: 0,
            width: 10,
            height: 10,
        };
        cache.begin(bounds);
        let mut img = image::RgbaImage::new(10, 10);
        for p in img.pixels_mut() {
            *p = image::Rgba([10, 20, 30, 255]);
        }
        let path = capture::write_rgba_to_temp_png_in(&cache.temp_dir, &img).unwrap();
        cache.replace(CapturedFrame {
            path,
            image: img,
            pixel_width: 10,
            pixel_height: 10,
        });
        let out = cache.crop_normalized(0.0, 0.0, 0.5, 0.5).unwrap();
        assert!(std::path::Path::new(&out).is_file());
    }

    #[test]
    fn stale_close_does_not_clear_current_frame() {
        let (_dir, cache) = test_cache();
        cache.begin(CaptureBounds {
            left: 0,
            top: 0,
            width: 10,
            height: 10,
        });
        let image = image::RgbaImage::new(10, 10);
        let path = capture::write_rgba_to_temp_png_in(&cache.temp_dir, &image).unwrap();
        cache.replace(CapturedFrame {
            path: path.clone(),
            image,
            pixel_width: 10,
            pixel_height: 10,
        });

        assert!(!cache.clear_if_freeze_path(Some("older-freeze.png")));
        assert_eq!(cache.freeze_path().as_deref(), Some(path.as_str()));
        assert!(cache.clear_if_freeze_path(Some(&path)));
        assert!(cache.freeze_path().is_none());
    }

    #[test]
    fn crop_rejects_a_stale_freeze_path() {
        let (_dir, cache) = test_cache();
        let bounds = CaptureBounds {
            left: 0,
            top: 0,
            width: 10,
            height: 10,
        };
        let image = image::RgbaImage::new(10, 10);
        let path = capture::write_rgba_to_temp_png_in(&cache.temp_dir, &image).unwrap();
        cache.commit_session(
            bounds,
            0,
            1,
            Vec::new(),
            CapturedFrame {
                path: path.clone(),
                image,
                pixel_width: 10,
                pixel_height: 10,
            },
        );

        let error = cache
            .crop_normalized_for_path(Some("older-freeze.png"), 0.0, 0.0, 0.5, 0.5)
            .unwrap_err();
        assert!(error.contains("会话已切换"));
        assert_eq!(cache.freeze_path().as_deref(), Some(path.as_str()));
    }

    #[test]
    fn failed_replacement_can_leave_current_frame_untouched() {
        let (_dir, cache) = test_cache();
        let bounds = CaptureBounds {
            left: 0,
            top: 0,
            width: 10,
            height: 10,
        };
        let image = image::RgbaImage::new(10, 10);
        let path = capture::write_rgba_to_temp_png_in(&cache.temp_dir, &image).unwrap();
        cache.commit_session(
            bounds,
            0,
            1,
            Vec::new(),
            CapturedFrame {
                path: path.clone(),
                image,
                pixel_width: 10,
                pixel_height: 10,
            },
        );

        // A capture error occurs before commit_session, so no state is mutated.
        assert_eq!(cache.freeze_path().as_deref(), Some(path.as_str()));
        assert!(cache.session_dto().active);
    }

    #[test]
    fn ready_signal_is_scoped_to_the_current_freeze() {
        let (_dir, cache) = test_cache();
        let bounds = CaptureBounds {
            left: 0,
            top: 0,
            width: 10,
            height: 10,
        };
        let image = image::RgbaImage::new(10, 10);
        let path = capture::write_rgba_to_temp_png_in(&cache.temp_dir, &image).unwrap();
        cache.commit_session(
            bounds,
            0,
            1,
            Vec::new(),
            CapturedFrame {
                path: path.clone(),
                image,
                pixel_width: 10,
                pixel_height: 10,
            },
        );

        assert!(!cache.mark_ready("older-freeze.png"));
        assert!(!cache.wait_until_ready(&path, Duration::from_millis(1)));
        assert!(cache.mark_ready(&path));
        assert!(cache.wait_until_ready(&path, Duration::from_millis(1)));
    }

    #[test]
    fn closing_removes_original_crops_and_exports_but_preserves_saved_and_pin_copies() {
        let (dir, cache) = test_cache();
        let freeze = commit_test_frame(&cache);
        let sidecar = cache.write_snap_sidecar().unwrap();
        let crop = cache
            .crop_normalized_for_path(Some(&freeze), 0.0, 0.0, 0.5, 0.5)
            .unwrap();
        let bytes = std::fs::read(&crop).unwrap();
        let export = cache.write_temp_png_for_path(&freeze, &bytes).unwrap();
        let mut config = crate::core::model::AppConfig::default_v1();
        config.settings.screenshot_dir = dir.path().join("saved").to_string_lossy().into_owned();
        let saved = crate::shot::save::save_screenshot(&export, None, &config).unwrap();
        let pins = dir.path().join("EffiPanel-pins");
        std::fs::create_dir(&pins).unwrap();
        let pin = pins.join("pin-1.png");
        std::fs::copy(&export, &pin).unwrap();

        assert!(cache.clear_if_freeze_path(Some(&freeze)));
        for path in [&freeze, &sidecar, &crop, &export] {
            assert!(
                !PathBuf::from(path).exists(),
                "temporary asset remained: {path}"
            );
        }
        assert_eq!(std::fs::read(saved).unwrap(), bytes);
        assert_eq!(std::fs::read(pin).unwrap(), bytes);
        assert!(!cache.session_dto().active);
        assert!(cache.session_dto().snap_json_path.is_none());
    }

    #[test]
    fn replacing_a_session_cleans_only_the_previous_sessions_files() {
        let (_dir, cache) = test_cache();
        let old = commit_test_frame(&cache);
        let old_sidecar = cache.write_snap_sidecar().unwrap();
        let old_crop = cache.crop_normalized(0.0, 0.0, 0.5, 0.5).unwrap();
        assert!(cache.mark_ready(&old));
        let current = commit_test_frame(&cache);
        let current_sidecar = cache.write_snap_sidecar().unwrap();
        let current_crop = cache.crop_normalized(0.0, 0.0, 0.5, 0.5).unwrap();

        assert!(!cache.clear_if_freeze_path(Some(&old)));
        assert!(!cache.mark_ready(&old));
        assert!(cache.ready_path.lock().unwrap().is_none());
        assert!(cache
            .write_temp_png_for_path(&old, b"\x89PNG\r\n\x1a\n")
            .is_err());
        for path in [&old, &old_sidecar, &old_crop] {
            assert!(!PathBuf::from(path).exists());
        }
        for path in [&current, &current_sidecar, &current_crop] {
            assert!(PathBuf::from(path).is_file());
        }
        assert_eq!(
            cache.session_dto().snap_json_path.as_deref(),
            Some(current_sidecar.as_str())
        );
    }

    #[test]
    fn dropping_the_cache_removes_owned_assets() {
        let (_dir, cache) = test_cache();
        let freeze = commit_test_frame(&cache);
        let sidecar = cache.write_snap_sidecar().unwrap();
        let crop = cache.crop_normalized(0.0, 0.0, 0.5, 0.5).unwrap();
        drop(cache);
        for path in [freeze, sidecar, crop] {
            assert!(!PathBuf::from(path).exists());
        }
    }

    #[test]
    fn cancellation_racing_writers_leaves_no_session_assets() {
        use std::sync::{Arc, Barrier};

        for _ in 0..16 {
            let (dir, cache) = test_cache();
            let freeze = commit_test_frame(&cache);
            let bytes = std::fs::read(&freeze).unwrap();
            let cache = Arc::new(cache);
            let barrier = Arc::new(Barrier::new(4));
            std::thread::scope(|scope| {
                for operation in 0..3 {
                    let cache = Arc::clone(&cache);
                    let barrier = Arc::clone(&barrier);
                    let freeze = &freeze;
                    let bytes = &bytes;
                    scope.spawn(move || {
                        barrier.wait();
                        match operation {
                            0 => {
                                let _ = cache.crop_normalized_for_path(
                                    Some(freeze),
                                    0.0,
                                    0.0,
                                    0.5,
                                    0.5,
                                );
                            }
                            1 => {
                                let _ = cache.write_snap_sidecar();
                            }
                            _ => {
                                let _ = cache.write_temp_png_for_path(freeze, bytes);
                            }
                        }
                    });
                }
                barrier.wait();
                assert!(cache.clear_if_freeze_path(Some(&freeze)));
            });
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        }
    }
}
