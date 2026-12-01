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
const RUN_VALUE_NAME: &str = "Platocord";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DesktopPrefs {
    pub close_to_tray: bool,
    pub discord_rpc: bool,
    pub always_on_top: bool,
}

impl Default for DesktopPrefs {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            discord_rpc: true,
            always_on_top: false,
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

    fn update<F>(&self, mutate: F) -> DesktopPrefs
    where
        F: FnOnce(&mut DesktopPrefs),
    {
        let mut guard = self.inner.lock().unwrap();
        mutate(&mut guard);
        let snapshot = guard.clone();
        drop(guard);
        if let Some(path) = &self.path {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&snapshot) {
                let _ = fs::write(path, json);
            }
        }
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
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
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
    query_status == ERROR_SUCCESS && data_type == REG_SZ && data_len > 2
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
        let command = format!("\"{}\"", exe.display());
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

#[cfg(test)]
mod tests {
    use super::DesktopPrefs;

    #[test]
    fn default_prefs_match_expected_behavior() {
        let prefs = DesktopPrefs::default();
        assert!(prefs.close_to_tray);
        assert!(prefs.discord_rpc);
        assert!(!prefs.always_on_top);
    }

    #[test]
    fn prefs_round_trip_through_json_and_fill_missing_defaults() {
        let original = DesktopPrefs {
            close_to_tray: false,
            discord_rpc: true,
            always_on_top: true,
        };
        let json = serde_json::to_string(&original).unwrap();
        let decoded: DesktopPrefs = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, original);

        let partial: DesktopPrefs = serde_json::from_str(r#"{"always_on_top":true}"#).unwrap();
        assert!(partial.close_to_tray);
        assert!(partial.discord_rpc);
        assert!(partial.always_on_top);
    }
}
