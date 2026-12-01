//! The native title bar on Windows 11 Mica backdrop (`DWMSBT_MAINWINDOW`),
//! keeping snap layouts, resize, and caption buttons native while syncing
//! light/dark appearance with the system theme.

use std::ffi::c_void;

use tauri::{Runtime, Theme, Window};
use windows_sys::Win32::Graphics::Dwm::{
    DWMSBT_MAINWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};

pub fn apply<R: Runtime>(window: &Window<R>) {
    let Ok(hwnd) = window.hwnd() else { return };
    let backdrop = DWMSBT_MAINWINDOW; // Mica
    // Best effort: before Windows 11 22H2 there is no system backdrop, and the bar keeps its default.
    unsafe {
        DwmSetWindowAttribute(hwnd.0, DWMWA_SYSTEMBACKDROP_TYPE as u32, (&raw const backdrop).cast::<c_void>(), size_of_val(&backdrop) as u32);
    }
    sync_theme(window, window.theme().unwrap_or(Theme::Dark));
}

/// Keeps the native title bar caption/border synced when Windows switches light/dark mode.
pub fn sync_theme<R: Runtime>(window: &Window<R>, theme: Theme) {
    let Ok(hwnd) = window.hwnd() else { return };
    let dark: i32 = i32::from(matches!(theme, Theme::Dark));
    unsafe {
        DwmSetWindowAttribute(
            hwnd.0,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark).cast::<c_void>(),
            size_of_val(&dark) as u32,
        );
    }
}
