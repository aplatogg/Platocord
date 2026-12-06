//! Persistent desktop preferences (`desktop-prefs.json` in app_local_data_dir)
//! and Windows Run-key autostart management via Win32 Registry APIs.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

const PREFS_FILE: &str = "desktop-prefs.json";
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const RUN_VALUE_NAME: &str = "Platocord";

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DesktopPrefsDto {
    pub close_to_tray: bool,
    pub discord_rpc: bool,
    pub always_on_top: bool,
    pub autostart: bool,
    pub lite_mode: bool,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DesktopPrefsPatch {
    pub close_to_tray: Option<bool>,
    pub discord_rpc: Option<bool>,
    pub always_on_top: Option<bool>,
    pub autostart: Option<bool>,
    pub lite_mode: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DesktopPrefs {
    pub close_to_tray: bool,
    pub discord_rpc: bool,
    pub always_on_top: bool,
    pub lite_mode: bool,
    pub window_bounds: Option<WindowBounds>,
}

impl Default for DesktopPrefs {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            discord_rpc: true,
            always_on_top: false,
            lite_mode: false,
            window_bounds: None,
        }
    }
}

pub struct PrefsState {
    path: Option<PathBuf>,
    inner: Mutex<DesktopPrefs>,
}

impl PrefsState {
    pub fn load<R: Runtime>(app: &AppHandle<R>) -> Self {
        let path = app
            .path()
            .app_local_data_dir()
            .ok()
            .map(|dir| dir.join(PREFS_FILE));
        let prefs = path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<DesktopPrefs>(&raw).ok())
            .unwrap_or_default();
        Self {
            path,
            inner: Mutex::new(prefs),
        }
    }

    pub fn get(&self) -> DesktopPrefs {
        self.inner.lock().unwrap().clone()
    }

    fn write_snapshot(&self, snapshot: &DesktopPrefs) {
        let Some(path) = &self.path else { return };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(snapshot) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                if fs::rename(&tmp, path).is_err() {
                    let _ = fs::remove_file(&tmp);
                }
            } else {
                let _ = fs::remove_file(&tmp);
            }
        }
    }

    fn update<F>(&self, mutate: F) -> DesktopPrefs
    where
        F: FnOnce(&mut DesktopPrefs),
    {
        let mut guard = self.inner.lock().unwrap();
        mutate(&mut guard);
        let snapshot = guard.clone();
        drop(guard);
        self.write_snapshot(&snapshot);
        snapshot
    }

    pub fn set_close_to_tray(&self, enabled: bool) -> DesktopPrefs {
        self.update(|p| p.close_to_tray = enabled)
    }

    pub fn set_discord_rpc(&self, enabled: bool) -> DesktopPrefs {
        self.update(|p| p.discord_rpc = enabled)
    }

    pub fn set_always_on_top(&self, enabled: bool) -> DesktopPrefs {
        self.update(|p| p.always_on_top = enabled)
    }

    pub fn apply_patch(&self, patch: &DesktopPrefsPatch) -> DesktopPrefs {
        self.update(|p| {
            if let Some(close_to_tray) = patch.close_to_tray {
                p.close_to_tray = close_to_tray;
            }
            if let Some(discord_rpc) = patch.discord_rpc {
                p.discord_rpc = discord_rpc;
            }
            if let Some(always_on_top) = patch.always_on_top {
                p.always_on_top = always_on_top;
            }
            if let Some(lite_mode) = patch.lite_mode {
                p.lite_mode = lite_mode;
            }
        })
    }

    pub fn set_window_bounds(&self, bounds: WindowBounds) {
        let mut guard = self.inner.lock().unwrap();
        guard.window_bounds = Some(bounds);
    }

    pub fn flush(&self) {
        let snapshot = self.get();
        self.write_snapshot(&snapshot);
    }

    pub fn snapshot_dto(&self) -> DesktopPrefsDto {
        let current = self.get();
        DesktopPrefsDto {
            close_to_tray: current.close_to_tray,
            discord_rpc: current.discord_rpc,
            always_on_top: current.always_on_top,
            autostart: is_autostart_enabled(),
            lite_mode: current.lite_mode,
        }
    }
}

pub(crate) fn is_trusted_caller(label: &str, url: &tauri::Url) -> bool {
    label == "main" && matches!(url.host_str(), Some("tauri.localhost" | "localhost"))
}

#[tauri::command]
pub fn desktop_prefs_get(
    window: tauri::WebviewWindow<tauri::Wry>,
    prefs: tauri::State<'_, PrefsState>,
) -> Result<DesktopPrefsDto, String> {
    let url = window.url().map_err(|_| "untrusted caller".to_string())?;
    if !is_trusted_caller(window.label(), &url) {
        return Err("untrusted caller".to_string());
    }
    Ok(prefs.snapshot_dto())
}

#[tauri::command]
pub fn desktop_prefs_set(
    app: AppHandle<tauri::Wry>,
    window: tauri::WebviewWindow<tauri::Wry>,
    patch: DesktopPrefsPatch,
    prefs: tauri::State<'_, PrefsState>,
) -> DesktopPrefsDto {
    let Ok(url) = window.url() else {
        return prefs.snapshot_dto();
    };
    if !is_trusted_caller(window.label(), &url) {
        return prefs.snapshot_dto();
    }
    prefs.apply_patch(&patch);
    if let Some(discord_rpc) = patch.discord_rpc {
        crate::discord_rpc::set_enabled(&app, discord_rpc);
    }
    if let Some(always_on_top) = patch.always_on_top
        && let Some(window) = app.get_window("main")
    {
        let _ = window.set_always_on_top(always_on_top);
    }
    if let Some(autostart) = patch.autostart {
        let _ = set_autostart(autostart);
    }
    let dto = prefs.snapshot_dto();
    crate::tray::sync_checks(&app, &dto);
    dto
}

pub(crate) fn bounds_fit_monitors(bounds: WindowBounds, monitors: &[(i32, i32, u32, u32)]) -> bool {
    if bounds.width < 400 || bounds.height < 600 || monitors.is_empty() {
        return false;
    }
    let win_right = i64::from(bounds.x) + i64::from(bounds.width);
    let win_bottom = i64::from(bounds.y) + i64::from(bounds.height);
    monitors.iter().any(|&(mx, my, mw, mh)| {
        let mon_right = i64::from(mx) + i64::from(mw);
        let mon_bottom = i64::from(my) + i64::from(mh);
        let overlap_x = win_right.min(mon_right) - i64::from(bounds.x).max(i64::from(mx));
        let overlap_y = win_bottom.min(mon_bottom) - i64::from(bounds.y).max(i64::from(my));
        overlap_x >= 100 && overlap_y >= 60
    })
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub(crate) fn is_startup_approved_bytes(bytes: &[u8]) -> bool {
    // Windows StartupApproved\Run stores a 12-byte REG_BINARY where an even first byte
    // (0x02, 0x00, 0x06) means enabled and an odd first byte (0x03, 0x01) means disabled.
    bytes.first().is_none_or(|b| b & 1 == 0)
}

pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(RUN_VALUE_NAME);
    let mut hkey = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) };
    if status != ERROR_SUCCESS {
        return false;
    }
    let mut data_type: u32 = 0;
    let mut data_len: u32 = 0;
    let query_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut data_type,
            std::ptr::null_mut(),
            &mut data_len,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if query_status != ERROR_SUCCESS || data_type != REG_SZ || data_len <= 2 {
        return false;
    }

    let approved_subkey = to_wide_null(STARTUP_APPROVED_SUBKEY);
    let mut approved_hkey = std::ptr::null_mut();
    let approved_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            approved_subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut approved_hkey,
        )
    };
    if approved_status != ERROR_SUCCESS {
        return true;
    }
    let mut buf = [0u8; 32];
    let mut buf_len = buf.len() as u32;
    let mut approved_type: u32 = 0;
    let res = unsafe {
        RegQueryValueExW(
            approved_hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut approved_type,
            buf.as_mut_ptr(),
            &mut buf_len,
        )
    };
    unsafe { RegCloseKey(approved_hkey) };
    if res == ERROR_SUCCESS && buf_len > 0 {
        is_startup_approved_bytes(&buf[..buf_len as usize])
    } else {
        true
    }
}

pub fn set_autostart(enabled: bool) -> bool {
    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(RUN_VALUE_NAME);
    let mut hkey = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) };
    if status != ERROR_SUCCESS {
        return false;
    }

    let ok = if enabled {
        let Ok(exe) = std::env::current_exe() else {
            unsafe { RegCloseKey(hkey) };
            return false;
        };
        let command = format!("\"{}\" --minimized", exe.display());
        let wide = to_wide_null(&command);
        let byte_len = (wide.len() * size_of::<u16>()) as u32;
        let res = unsafe {
            RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr().cast::<u8>(),
                byte_len,
            )
        };
        res == ERROR_SUCCESS
    } else {
        let res = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
        res == ERROR_SUCCESS
    };

    unsafe { RegCloseKey(hkey) };
    ok
}

pub(crate) fn needs_minimized_migration(cmd: &str) -> bool {
    !cmd.is_empty() && !cmd.contains("--minimized")
}

/// Upgrades legacy v1.10.2 Run entries (which lacked `--minimized`) in place.
pub fn migrate_autostart_flag() {
    if !is_autostart_enabled() {
        return;
    }
    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(RUN_VALUE_NAME);
    let mut hkey = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) };
    if status != ERROR_SUCCESS {
        return;
    }
    let mut buf = [0u16; 512];
    let mut byte_len = (buf.len() * size_of::<u16>()) as u32;
    let mut data_type: u32 = 0;
    let res = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut data_type,
            buf.as_mut_ptr().cast::<u8>(),
            &mut byte_len,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if res == ERROR_SUCCESS && data_type == REG_SZ && byte_len >= 2 {
        let len = (byte_len as usize / size_of::<u16>()).min(buf.len());
        let cmd = String::from_utf16_lossy(&buf[..len])
            .trim_end_matches('\0')
            .to_string();
        if needs_minimized_migration(&cmd) {
            let _ = set_autostart(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DesktopPrefs, WindowBounds, bounds_fit_monitors, is_startup_approved_bytes,
        needs_minimized_migration,
    };

    #[test]
    fn default_prefs_match_expected_behavior() {
        let prefs = DesktopPrefs::default();
        assert!(prefs.close_to_tray);
        assert!(prefs.discord_rpc);
        assert!(!prefs.always_on_top);
        assert!(!prefs.lite_mode);
        assert!(prefs.window_bounds.is_none());
    }

    #[test]
    fn prefs_round_trip_through_json_and_fill_missing_defaults() {
        let original = DesktopPrefs {
            close_to_tray: false,
            discord_rpc: true,
            always_on_top: true,
            lite_mode: true,
            window_bounds: Some(WindowBounds {
                x: 120,
                y: 80,
                width: 1400,
                height: 900,
                maximized: false,
            }),
        };
        let json = serde_json::to_string(&original).unwrap();
        let decoded: DesktopPrefs = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, original);

        let partial: DesktopPrefs = serde_json::from_str(r#"{"always_on_top":true}"#).unwrap();
        assert!(partial.close_to_tray);
        assert!(partial.discord_rpc);
        assert!(partial.always_on_top);
        assert!(!partial.lite_mode);
        assert!(partial.window_bounds.is_none());
    }

    #[test]
    fn window_bounds_require_minimum_size_and_monitor_overlap() {
        let monitors = [(0, 0, 1920, 1080)];
        assert!(bounds_fit_monitors(
            WindowBounds { x: 100, y: 100, width: 1280, height: 800, maximized: false },
            &monitors
        ));
        assert!(!bounds_fit_monitors(
            WindowBounds { x: 3000, y: 100, width: 1280, height: 800, maximized: false },
            &monitors
        ));
        assert!(!bounds_fit_monitors(
            WindowBounds { x: 100, y: 100, width: 200, height: 800, maximized: false },
            &monitors
        ));
    }

    #[test]
    fn startup_approved_detects_windows_disable_flag() {
        assert!(is_startup_approved_bytes(&[0x02, 0, 0, 0]));
        assert!(!is_startup_approved_bytes(&[0x03, 0, 0, 0]));
        assert!(is_startup_approved_bytes(&[]));
    }

    #[test]
    fn autostart_value_needs_minimized_migration() {
        assert!(needs_minimized_migration(r#""C:\App\platocord.exe""#));
        assert!(!needs_minimized_migration(r#""C:\App\platocord.exe" --minimized"#));
        assert!(!needs_minimized_migration(""));
    }

    #[test]
    fn desktop_prefs_dto_serializes_camel_case() {
        let dto = super::DesktopPrefsDto {
            close_to_tray: true,
            discord_rpc: false,
            always_on_top: true,
            autostart: false,
            lite_mode: true,
        };
        let value = serde_json::to_value(&dto).unwrap();
        assert_eq!(value["closeToTray"], true);
        assert_eq!(value["discordRpc"], false);
        assert_eq!(value["alwaysOnTop"], true);
        assert_eq!(value["autostart"], false);
        assert_eq!(value["liteMode"], true);
    }

    #[test]
    fn apply_patch_preserves_window_bounds_and_untouched_fields() {
        let bounds = WindowBounds {
            x: 200,
            y: 120,
            width: 1440,
            height: 900,
            maximized: true,
        };
        let state = super::PrefsState {
            path: None,
            inner: std::sync::Mutex::new(DesktopPrefs {
                close_to_tray: true,
                discord_rpc: true,
                always_on_top: false,
                lite_mode: false,
                window_bounds: Some(bounds),
            }),
        };
        let updated = state.apply_patch(&super::DesktopPrefsPatch {
            discord_rpc: Some(false),
            lite_mode: Some(true),
            ..Default::default()
        });
        assert!(updated.close_to_tray);
        assert!(!updated.discord_rpc);
        assert!(!updated.always_on_top);
        assert!(updated.lite_mode);
        assert_eq!(updated.window_bounds, Some(bounds));
    }

    #[test]
    fn trusted_caller_requires_main_window_and_local_origin() {
        let local = tauri::Url::parse("http://tauri.localhost/settings").unwrap();
        let dev = tauri::Url::parse("http://localhost:5173/").unwrap();
        let external = tauri::Url::parse("https://accounts.google.com/ServiceLogin").unwrap();
        assert!(super::is_trusted_caller("main", &local));
        assert!(super::is_trusted_caller("main", &dev));
        assert!(!super::is_trusted_caller("sign-in-frame", &local));
        assert!(!super::is_trusted_caller("main", &external));
    }
}
