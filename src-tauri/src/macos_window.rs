//! macOS-only NSWindow bridge: pin a Tauri window into the desktop-widget
//! layer (below normal windows, above the wallpaper / desktop icons), and
//! make it sticky across all Spaces.
//!
//! Spec ref: section 8 "窗口行为（macOS 桌面部件层）".

#![cfg(target_os = "macos")]

use objc2::msg_send;
use objc2_app_kit::NSWindow;
use objc2_foundation::NSInteger;

/// `NSNormalWindowLevel` is 0; widget layer sits at -1 — under normal
/// windows, above desktop icons.
const WIDGET_WINDOW_LEVEL: NSInteger = -1;

/// Bitmask combining:
/// - `NSWindowCollectionBehaviorCanJoinAllSpaces` = `1 << 0`
/// - `NSWindowCollectionBehaviorStationary`       = `1 << 4`
///
/// `Stationary` keeps the window in place during Mission Control / Spaces
/// transitions instead of animating with the active Space.
const COLLECTION_BEHAVIOR: u64 = (1 << 0) | (1 << 4);

/// Apply desktop-widget styling to a Tauri NSWindow.
///
/// # Safety
/// `ns_window` must be a valid `NSWindow*`. The pointer returned by Tauri's
/// `WebviewWindow::ns_window()` is valid; never call this with anything else.
pub unsafe fn apply_widget_style(ns_window: *mut std::ffi::c_void) -> Result<(), String> {
    if ns_window.is_null() {
        return Err("ns_window pointer is null".into());
    }
    let window = ns_window as *mut NSWindow;
    let _: () = msg_send![&*window, setLevel: WIDGET_WINDOW_LEVEL];
    let _: () = msg_send![&*window, setCollectionBehavior: COLLECTION_BEHAVIOR];
    tracing::info!(
        level = WIDGET_WINDOW_LEVEL as i64,
        behavior = COLLECTION_BEHAVIOR,
        "applied widget window style"
    );
    Ok(())
}

/// Read the main screen's *visible* frame (excluding menu bar and Dock).
/// Returns `(width, height)` in points.
///
/// Must be called on the main thread (the Tauri setup hook is fine).
pub fn main_screen_visible_size() -> Option<(f64, f64)> {
    use objc2_app_kit::NSScreen;
    let mtm = objc2_foundation::MainThreadMarker::new()?;
    let screen = NSScreen::mainScreen(mtm)?;
    let frame = screen.visibleFrame();
    Some((frame.size.width, frame.size.height))
}
