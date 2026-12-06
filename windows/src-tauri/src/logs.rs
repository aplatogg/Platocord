//! A log file a user can attach to a bug report: the player's own diagnostics
//! (its console lines start "BitChord"), every warning and error, and uncaught
//! exceptions, written to `%LOCALAPPDATA%\com.aplatogg.platocord\logs\platocord.log`.
//! It listens through WebView2's DevTools protocol, so the page stays exactly
//! the web player as shipped. Kept small: at 1 MB the file rolls over to
//! `platocord.1.log`, so there are never more than two.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tauri::{Manager, Runtime, Url, WebviewWindow};
use webview2_com::DevToolsProtocolEventReceivedEventHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CallDevToolsProtocolMethodCompletedHandler;
use windows::core::{HSTRING, PWSTR};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};

const ISSUES_NEW_URL: &str = "https://github.com/aplatogg/Platocord/issues/new";
const DEFAULT_LOG_PATH_DISPLAY: &str = r"%LOCALAPPDATA%\com.aplatogg.platocord\logs\platocord.log";

const ROLL_AT: u64 = 1024 * 1024;
static FILE: OnceLock<Mutex<PathBuf>> = OnceLock::new();

/// One line for a console call or exception, or None for chatter that isn't worth keeping.
pub(crate) fn line_for(event: &str, params: &Value) -> Option<String> {
    match event {
        "Runtime.consoleAPICalled" => {
            let level = params["type"].as_str().unwrap_or("log");
            let text = params["args"]
                .as_array()?
                .iter()
                .map(|arg| arg["value"].as_str().map(str::to_owned).or_else(|| arg["description"].as_str().map(str::to_owned)).unwrap_or_else(|| arg["value"].to_string()))
                .collect::<Vec<_>>()
                .join(" ");
            let kept = matches!(level, "error" | "warning" | "assert") || text.starts_with("BitChord");
            kept.then(|| format!("{level:<7} {text}"))
        }
        "Runtime.exceptionThrown" => {
            let details = &params["exceptionDetails"];
            let text = details["exception"]["description"].as_str().or_else(|| details["text"].as_str()).unwrap_or("exception");
            Some(format!("uncaught {text}"))
        }
        _ => None,
    }
}

fn write(line: &str) {
    let Some(path) = FILE.get() else { return };
    let Ok(path) = path.lock() else { return };
    if fs::metadata(&*path).map(|m| m.len() >= ROLL_AT).unwrap_or(false) {
        let _ = fs::rename(&*path, path.with_file_name("platocord.1.log"));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&*path) {
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(file, "{} {line}", utc(secs));
    }
}

/// `2026-11-26 02:31:27Z` from Unix seconds (Howard Hinnant's days-to-civil), so the file needs no date crate.
pub(crate) fn utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}Z", rem / 3_600, rem % 3_600 / 60, rem % 60)
}

fn open(dir: &Path) -> Option<PathBuf> {
    fs::create_dir_all(dir).ok()?;
    Some(dir.join("platocord.log"))
}

/// Starts logging the main webview's console and exceptions.
pub fn start<R: Runtime>(window: &WebviewWindow<R>) {
    let Some(path) = window.app_handle().path().app_log_dir().ok().and_then(|dir| open(&dir)) else { return };
    let _ = FILE.set(Mutex::new(path));
    write(&format!("info    Platocord {} started", window.app_handle().package_info().version));
    let _ = window.with_webview(|platform| unsafe {
        let Ok(core) = platform.controller().CoreWebView2() else { return };
        for event in ["Runtime.consoleAPICalled", "Runtime.exceptionThrown"] {
            let Ok(receiver) = core.GetDevToolsProtocolEventReceiver(&HSTRING::from(event)) else { continue };
            let handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut json = PWSTR::null();
                args.ParameterObjectAsJson(&mut json)?;
                let json = webview2_com::take_pwstr(json);
                if let Some(line) = serde_json::from_str(&json).ok().and_then(|params: Value| line_for(event, &params)) {
                    write(&line);
                }
                Ok(())
            }));
            let mut token = Default::default();
            let _ = receiver.add_DevToolsProtocolEventReceived(&handler, &mut token);
        }
        let _ = core.CallDevToolsProtocolMethod(&HSTRING::from("Runtime.enable"), &HSTRING::from("{}"), None::<&ICoreWebView2CallDevToolsProtocolMethodCompletedHandler>);
    });
}

pub fn log_path<R: Runtime>(app: &tauri::AppHandle<R>) -> PathBuf {
    if let Some(lock) = FILE.get()
        && let Ok(path) = lock.lock()
    {
        return path.clone();
    }
    app.path()
        .app_log_dir()
        .map(|d| d.join("platocord.log"))
        .unwrap_or_else(|_| PathBuf::from("%LOCALAPPDATA%\\com.aplatogg.platocord\\logs\\platocord.log"))
}

fn reg_sz(subkey: &[u16], name: &[u16]) -> Option<String> {
    let mut size: u32 = 0;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != 0 || size < 2 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let val = String::from_utf16_lossy(&buf[..len]).trim().to_string();
    (!val.is_empty()).then_some(val)
}

fn reg_dword(subkey: &[u16], name: &[u16]) -> Option<u32> {
    let mut val: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut val as *mut u32).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(val)
}

pub fn windows_version() -> String {
    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"
        .encode_utf16()
        .chain([0])
        .collect();
    let build_key: Vec<u16> = "CurrentBuildNumber".encode_utf16().chain([0]).collect();
    let display_key: Vec<u16> = "DisplayVersion".encode_utf16().chain([0]).collect();
    let ubr_key: Vec<u16> = "UBR".encode_utf16().chain([0]).collect();

    let Some(build_str) = reg_sz(&subkey, &build_key) else {
        return "Windows".into();
    };
    let build_num = build_str.parse::<u32>().unwrap_or(0);
    let edition = if build_num >= 22000 { "Windows 11" } else { "Windows 10" };
    let display = reg_sz(&subkey, &display_key);
    let full_build = match reg_dword(&subkey, &ubr_key) {
        Some(ubr) => format!("{build_str}.{ubr}"),
        None => build_str,
    };
    match display {
        Some(ver) => format!("{edition} {ver} (build {full_build})"),
        None => format!("{edition} (build {full_build})"),
    }
}

pub(crate) fn redact_log_path(path: &Path, local_app_data: Option<&Path>) -> String {
    let Some(base) = local_app_data else {
        return DEFAULT_LOG_PATH_DISPLAY.to_string();
    };
    let path_norm = path.to_string_lossy().replace('/', "\\");
    let base_norm = base.to_string_lossy().replace('/', "\\");
    let base_trimmed = base_norm.trim_end_matches('\\');
    if base_trimmed.is_empty() {
        return DEFAULT_LOG_PATH_DISPLAY.to_string();
    }
    let base_chars = base_trimmed.chars().count();
    let Some((split_idx, next_ch)) = path_norm.char_indices().nth(base_chars) else {
        return DEFAULT_LOG_PATH_DISPLAY.to_string();
    };
    if next_ch != '\\' {
        return DEFAULT_LOG_PATH_DISPLAY.to_string();
    }
    let (prefix, suffix) = path_norm.split_at(split_idx);
    if prefix.to_lowercase() == base_trimmed.to_lowercase() {
        format!("%LOCALAPPDATA%{suffix}")
    } else {
        DEFAULT_LOG_PATH_DISPLAY.to_string()
    }
}

pub(crate) fn build_bug_report_url(app_version: &str, os_version: &str, log_path: &str) -> Url {
    let body = format!(
        "### What happened?\n<!-- Describe the bug and steps to reproduce -->\n\n### Environment\n- **App:** Platocord Desktop v{app_version}\n- **OS:** {os_version}\n- **Log file:** `{log_path}`\n<!-- Please attach platocord.log from the path above if relevant -->"
    );
    Url::parse_with_params(ISSUES_NEW_URL, &[("labels", "bug"), ("body", &body)])
        .expect("valid static GitHub issue URL")
}

pub fn open_bug_report<R: Runtime>(app: &tauri::AppHandle<R>) -> bool {
    let version = app.package_info().version.to_string();
    let os = windows_version();
    let path = log_path(app);
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let display_path = redact_log_path(&path, local_app_data.as_deref());
    let url = build_bug_report_url(&version, &os, &display_path);
    crate::sign_in::open_in_browser(&url)
}

#[tauri::command]
pub fn open_bug_report_cmd<R: Runtime>(
    app: tauri::AppHandle<R>,
    window: tauri::WebviewWindow<R>,
) -> bool {
    let Ok(url) = window.url() else {
        return false;
    };
    if !crate::prefs::is_trusted_caller(window.label(), &url) {
        return false;
    }
    open_bug_report(&app)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{DEFAULT_LOG_PATH_DISPLAY, build_bug_report_url, line_for, redact_log_path, utc};

    #[test]
    fn bug_report_url_includes_version_os_and_log_path() {
        let display_path = redact_log_path(
            Path::new(r"C:\Users\Test\AppData\Local\com.aplatogg.platocord\logs\platocord.log"),
            Some(Path::new(r"C:\Users\Test\AppData\Local")),
        );
        assert_eq!(display_path, DEFAULT_LOG_PATH_DISPLAY);
        let url = build_bug_report_url(
            "1.10.10",
            "Windows 11 24H2 (build 26100.2605)",
            &display_path,
        );
        assert_eq!(url.host_str(), Some("github.com"));
        assert_eq!(url.path(), "/aplatogg/Platocord/issues/new");
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert!(pairs.iter().any(|(k, v)| k == "labels" && v == "bug"));
        let body = pairs.iter().find(|(k, _)| k == "body").map(|(_, v)| v.as_str()).unwrap_or("");
        assert!(body.contains("Platocord Desktop v1.10.10"));
        assert!(body.contains("Windows 11 24H2 (build 26100.2605)"));
        assert!(body.contains(DEFAULT_LOG_PATH_DISPLAY));
        assert!(!body.contains(r"C:\Users\"));
    }

    #[test]
    fn redact_log_path_handles_case_and_outside_paths() {
        let case_match = redact_log_path(
            Path::new(r"c:\users\alice\appdata\local\com.aplatogg.platocord\logs\platocord.log"),
            Some(Path::new(r"C:\Users\Alice\AppData\Local\")),
        );
        assert_eq!(case_match, DEFAULT_LOG_PATH_DISPLAY);

        let outside = redact_log_path(
            Path::new(r"C:\Users\Other\Custom\platocord.log"),
            Some(Path::new(r"C:\Users\Alice\AppData\Local")),
        );
        assert_eq!(outside, DEFAULT_LOG_PATH_DISPLAY);
        assert!(!outside.contains(r"C:\Users\"));
    }

    #[test]
    fn stamps_lines_in_readable_utc() {
        assert_eq!(utc(0), "1970-01-01 00:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29 00:00:00Z");
        assert_eq!(utc(1_795_727_487), "2026-11-26 21:11:27Z");
    }
    use serde_json::json;

    #[test]
    fn keeps_the_players_own_lines_and_every_warning_and_error() {
        let player = json!({ "type": "info", "args": [{ "type": "string", "value": "BitChord [abc] playing via YTMUSIC" }] });
        assert_eq!(line_for("Runtime.consoleAPICalled", &player).as_deref(), Some("info    BitChord [abc] playing via YTMUSIC"));
        let error = json!({ "type": "error", "args": [{ "type": "string", "value": "boom" }, { "type": "object", "description": "TypeError: x" }] });
        assert_eq!(line_for("Runtime.consoleAPICalled", &error).as_deref(), Some("error   boom TypeError: x"));
    }

    #[test]
    fn drops_other_chatter() {
        let chatter = json!({ "type": "log", "args": [{ "type": "string", "value": "[vite] connected" }] });
        assert_eq!(line_for("Runtime.consoleAPICalled", &chatter), None);
    }

    #[test]
    fn records_uncaught_exceptions() {
        let thrown = json!({ "exceptionDetails": { "text": "Uncaught", "exception": { "description": "Error: no stream" } } });
        assert_eq!(line_for("Runtime.exceptionThrown", &thrown).as_deref(), Some("uncaught Error: no stream"));
    }
}
