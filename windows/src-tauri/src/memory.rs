//! Puts the player in the background while Platocord is minimised or hidden in tray,
//! and brings it back with the window.
//! - Calls `ICoreWebView2Controller::SetIsVisible(false)` so Chromium truly pauses
//!   rendering and throttles non-audio background timers while audio continues uninterrupted.
//! - Also mirrors Page Visibility (`document.hidden` / `visibilitychange`) and lowers
//!   WebView2's memory target + trims the working set.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, Runtime, Window};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2ExecuteScriptCompletedHandler, ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use windows::core::{Interface, HSTRING};

static BACKGROUND: AtomicBool = AtomicBool::new(false);
static PLAYING: AtomicBool = AtomicBool::new(false);
static CONTROLLER_VISIBLE: AtomicBool = AtomicBool::new(true);

pub(crate) fn should_controller_be_visible(background: bool, playing: bool) -> bool {
    !(background && !playing)
}

fn sync_controller_visibility<R: Runtime>(app: &AppHandle<R>) {
    let want_visible = should_controller_be_visible(
        BACKGROUND.load(Ordering::Relaxed),
        PLAYING.load(Ordering::Relaxed),
    );
    if CONTROLLER_VISIBLE.swap(want_visible, Ordering::Relaxed) == want_visible {
        return;
    }
    let Some(webview) = app.get_webview_window("main") else { return };
    let _ = webview.with_webview(move |platform| unsafe {
        let _ = platform.controller().SetIsVisible(want_visible);
    });
}

/// Called from media_session updates so `SetIsVisible(false)` only suspends Chromium
/// when the window is in the background AND playback is paused/idle.
pub fn set_playing<R: Runtime>(app: &AppHandle<R>, playing: bool) {
    if PLAYING.swap(playing, Ordering::Relaxed) == playing {
        return;
    }
    sync_controller_visibility(app);
}

/// Hides the page (own properties shadowing Document's getters), or removes them to show it again.
fn visibility_script(hidden: bool) -> &'static str {
    if hidden {
        "Object.defineProperty(document, 'hidden', { configurable: true, get: () => true });\
         Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' });\
         document.dispatchEvent(new Event('visibilitychange'));"
    } else {
        "delete document.hidden; delete document.visibilityState;\
         document.dispatchEvent(new Event('visibilitychange'));"
    }
}

/// Called on every resize (minimising is one): acts only when the background state changes.
pub fn follow_window<R: Runtime>(window: &Window<R>) {
    let background = window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(true);
    set_background(window, background);
}

/// Explicitly toggles WebView2's hidden/low-memory state (used both on minimise and tray hide).
pub fn set_background<R: Runtime>(window: &Window<R>, background: bool) {
    if BACKGROUND.swap(background, Ordering::Relaxed) == background {
        return;
    }
    let want_visible = should_controller_be_visible(background, PLAYING.load(Ordering::Relaxed));
    CONTROLLER_VISIBLE.store(want_visible, Ordering::Relaxed);
    let Some(webview) = window.app_handle().get_webview_window("main") else { return };
    // Straight to WebView2, on its own thread: Tauri's eval doesn't run from inside this event.
    let _ = webview.with_webview(move |platform| unsafe {
        let controller = platform.controller();
        let _ = controller.SetIsVisible(want_visible);
        let Ok(core) = controller.CoreWebView2() else { return };
        let _ = core.ExecuteScript(&HSTRING::from(visibility_script(background)), None::<&ICoreWebView2ExecuteScriptCompletedHandler>);
        // Older runtimes lack ICoreWebView2_19; they simply keep the normal target.
        if let Ok(core) = core.cast::<ICoreWebView2_19>() {
            let level = if background { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
            let _ = core.SetMemoryUsageTargetLevel(level);
        }
    });
    if background {
        unsafe {
            windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx(
                windows_sys::Win32::System::Threading::GetCurrentProcess(),
                usize::MAX,
                usize::MAX,
                0,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::should_controller_be_visible;

    #[test]
    fn controller_hides_only_when_background_and_not_playing() {
        assert!(should_controller_be_visible(false, false));
        assert!(should_controller_be_visible(false, true));
        assert!(should_controller_be_visible(true, true));
        assert!(!should_controller_be_visible(true, false));
    }
}
