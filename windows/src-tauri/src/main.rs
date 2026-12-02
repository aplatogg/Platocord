// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! BitChord for Windows: upstream's web player (web/app) and its companion
//! extension (web/extension), both unmodified, in one WebView2 window.
//!
//! The extension is what lets the page reach YouTube, Spotify and lyric hosts
//! in a browser. WebView2 is Chromium, so it loads the same MV3 build the
//! Chrome zip holds; this file only hosts the two together.

mod discord_rpc;
mod files;
mod jump_list;
mod logs;
mod media_session;
mod memory;
mod prefs;
mod sign_in;
mod taskbar;
mod title_bar;
mod tray;
mod update;
#[cfg(test)]
mod upstream;

use tauri::{Manager, PhysicalPosition, PhysicalSize, RunEvent, Runtime, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};
use tauri_plugin_deep_link::DeepLinkExt;

/// Every webview in the app gets these (WebView2 refuses a second webview whose
/// options differ). Tauri's defaults, which setting any replaces: its disabled
/// features, and autoplay without a click, which media keys rely on (their Play
/// reaches the page with no user gesture). Plus Chromium's own media-key handling
/// off, because media_session.rs registers Windows' media controls as BitChord.
pub const BROWSER_ARGS: &str = concat!(
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,HardwareMediaKeyHandling",
    " --autoplay-policy=no-user-gesture-required",
);

pub(crate) fn cli_media_action(args: &[String]) -> Option<&'static str> {
    args.iter().find_map(|arg| match arg.as_str() {
        "--play-pause" => Some("toggle"),
        "--play" => Some("play"),
        "--pause" => Some("pause"),
        "--next" => Some("nexttrack"),
        "--prev" | "--previous" => Some("previoustrack"),
        "--toggle-lite" => Some("toggle-lite"),
        _ => None,
    })
}

pub(crate) fn parse_deep_link_route(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower.strip_prefix("platocord://party")?;
    if !rest.is_empty() && !rest.starts_with('/') && !rest.starts_with('?') && !rest.starts_with('#') {
        return None;
    }
    let orig_rest = &trimmed["platocord://party".len()..];
    let (path_and_query, _) = orig_rest.split_once('#').unwrap_or((orig_rest, ""));
    let (path_part, query_part) = path_and_query.split_once('?').unwrap_or((path_and_query, ""));

    let path_code = path_part.trim_matches('/');
    let mut query_code: Option<&str> = None;
    let mut server_param: Option<&str> = None;
    for pair in query_part.split('&').filter(|p| !p.is_empty()) {
        if let Some((k, v)) = pair.split_once('=') {
            if k.eq_ignore_ascii_case("code") && !v.is_empty() {
                query_code = Some(v);
            } else if k.eq_ignore_ascii_case("server") && !v.is_empty() {
                server_param = Some(v);
            }
        }
    }

    let raw_code = if !path_code.is_empty() {
        path_code
    } else {
        query_code?
    };
    let cleaned: String = raw_code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if cleaned.len() != 6 {
        return None;
    }
    match server_param {
        Some(server) => Some(format!("/invite/{cleaned}?server={server}")),
        None => Some(format!("/invite/{cleaned}")),
    }
}

fn navigate_to_route<R: Runtime>(app: &tauri::AppHandle<R>, route: &str) {
    if let Some(webview) = app.get_webview_window("main")
        && let Ok(js_route) = serde_json::to_string(route)
    {
        let _ = webview.eval(format!(
            "history.pushState(null, '', {js_route}); window.dispatchEvent(new PopStateEvent('popstate'));"
        ));
    }
    tray::show_window(app);
}

fn capture_window_bounds<R: Runtime>(window: &Window<R>) {
    if !window.is_visible().unwrap_or(false) || window.is_minimized().unwrap_or(false) {
        return;
    }
    let Some(prefs) = window.app_handle().try_state::<prefs::PrefsState>() else {
        return;
    };
    let maximized = window.is_maximized().unwrap_or(false);
    if maximized {
        if let Some(mut prev) = prefs.get().window_bounds {
            prev.maximized = true;
            prefs.set_window_bounds(prev);
        }
        return;
    }
    let (Ok(pos), Ok(size)) = (window.outer_position(), window.inner_size()) else {
        return;
    };
    if size.width < 400 || size.height < 600 {
        return;
    }
    prefs.set_window_bounds(prefs::WindowBounds {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
        maximized: false,
    });
}

fn restore_window_bounds<R: Runtime>(window: &Window<R>, bounds: prefs::WindowBounds) {
    let Ok(monitors) = window.available_monitors() else {
        return;
    };
    let rects: Vec<(i32, i32, u32, u32)> = monitors
        .into_iter()
        .map(|m| {
            let p = m.position();
            let s = m.size();
            (p.x, p.y, s.width, s.height)
        })
        .collect();
    if !prefs::bounds_fit_monitors(bounds, &rects) {
        return;
    }
    // Position first so Windows doesn't rescale the size against the wrong monitor's DPI.
    let _ = window.set_position(PhysicalPosition::new(bounds.x, bounds.y));
    let _ = window.set_size(PhysicalSize::new(bounds.width, bounds.height));
}

fn main() {
    tauri::Builder::default()
        // A second launch (a taskbar pin, a shortcut, or CLI media control) either controls
        // playback silently or focuses the running player (even if hidden in tray).
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(route) = args.iter().find_map(|a| parse_deep_link_route(a)) {
                navigate_to_route(app, &route);
            } else if let Some(action) = cli_media_action(&args) {
                if action == "toggle-lite" {
                    if let Some(prefs) = app.try_state::<prefs::PrefsState>() {
                        let next = !prefs.get().lite_mode;
                        prefs.apply_patch(&prefs::DesktopPrefsPatch {
                            lite_mode: Some(next),
                            ..Default::default()
                        });
                        tray::notify_prefs_changed(app);
                    }
                } else if action == "toggle" {
                    let playing = app
                        .try_state::<media_session::Controls>()
                        .is_some_and(|c| c.is_playing());
                    media_session::dispatch_action(app, if playing { "pause" } else { "play" });
                } else {
                    media_session::dispatch_action(app, action);
                }
            } else {
                tray::show_window(app);
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .register_uri_scheme_protocol(sign_in::SCHEME, |_ctx, _request| sign_in::serve())
        .invoke_handler(tauri::generate_handler![
            logs::open_bug_report_cmd,
            media_session::media_session,
            prefs::desktop_prefs_get,
            prefs::desktop_prefs_set,
        ])
        .on_window_event(|window, event| {
            match event {
                WindowEvent::Moved(_) => {
                    capture_window_bounds(window);
                }
                WindowEvent::Resized(_) => {
                    sign_in::relayout(window.app_handle());
                    memory::follow_window(window);
                    capture_window_bounds(window);
                }
                WindowEvent::CloseRequested { api, .. } => {
                    if let Some(prefs) = window.app_handle().try_state::<prefs::PrefsState>() {
                        prefs.flush();
                    }
                    if window
                        .app_handle()
                        .try_state::<prefs::PrefsState>()
                        .is_some_and(|p| p.get().close_to_tray)
                        && window.app_handle().try_state::<tray::TrayState>().is_some()
                    {
                        api.prevent_close();
                        tray::hide_window(window.app_handle());
                    }
                }
                WindowEvent::ThemeChanged(theme) => {
                    title_bar::sync_theme(window, *theme);
                }
                _ => {}
            }
        })
        .setup(|app| {
            // The identity the installer gives the Start menu and desktop shortcuts, so Windows
            // names the media controls and update notifications "Platocord", with its icon.
            let app_id_str = app.config().identifier.clone();
            let app_id: Vec<u16> = app_id_str.encode_utf16().chain([0]).collect();
            unsafe { windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(app_id.as_ptr()) };
            jump_list::init(&app_id_str);
            let _ = app.deep_link().register_all();

            let desktop_prefs = prefs::PrefsState::load(app.handle());
            let initial_prefs = desktop_prefs.get();
            app.manage(desktop_prefs);
            prefs::migrate_autostart_flag();
            app.manage(discord_rpc::init(initial_prefs.discord_rpc));

            let startup_route = std::env::args().find_map(|a| parse_deep_link_route(&a));
            let start_minimized = startup_route.is_none() && std::env::args().any(|a| a == "--minimized");

            // scripts/build.mjs bundles the built extension at resources/extensions/bitchord.
            let extensions = app.path().resource_dir()?.join("extensions");
            let handle = app.handle().clone();
            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Platocord")
                .visible(false)
                .inner_size(1280.0, 800.0)
                .min_inner_size(400.0, 600.0)
                .additional_browser_args(BROWSER_ARGS)
                .browser_extensions_enabled(true)
                .extensions_path(extensions)
                // Google's and Spotify's sign-in become a sheet over the player; other links open in the browser.
                .on_new_window(move |url, _features| sign_in::on_new_window(&handle, url))
                // shell/player.css (glass scrollbars, no extension entry), as a constructed sheet so upstream's page is untouched.
                .initialization_script(format!(
                    "{{ const s = new CSSStyleSheet(); s.replaceSync({:?}); document.adoptedStyleSheets = [...document.adoptedStyleSheets, s]; }}",
                    include_str!("../shell/player.css")
                ))
                .initialization_script(include_str!("../shell/media-session.js"));
            if let Some(ref route) = startup_route
                && let Ok(js_route) = serde_json::to_string(route)
            {
                builder = builder.initialization_script(format!(
                    "if (location.pathname === '/' || location.pathname === '/index.html') {{ history.replaceState(null, '', {js_route}); }}"
                ));
            }
            builder.build()?;
            if let Some(webview) = app.get_webview_window("main") {
                logs::start(&webview);
                files::allow_player_file_access(&webview);
            }
            let saved_maximized = initial_prefs.window_bounds.is_some_and(|b| b.maximized);
            if let Some(window) = app.get_window("main") {
                if let Some(bounds) = initial_prefs.window_bounds {
                    restore_window_bounds(&window, bounds);
                }
                title_bar::apply(&window);
                if initial_prefs.always_on_top {
                    let _ = window.set_always_on_top(true);
                }
                media_session::init(app.handle(), &window);
                taskbar::init(app.handle(), &window);
            }
            let tray_ok = tray::init(app.handle()).is_ok();
            if start_minimized && tray_ok {
                tray::set_pending_maximize(app.handle(), saved_maximized);
                tray::hide_window(app.handle());
            } else {
                tray::set_pending_maximize(app.handle(), saved_maximized);
                tray::show_window(app.handle());
                if !tray_ok && saved_maximized && let Some(window) = app.get_window("main") {
                    let _ = window.maximize();
                }
            }
            update::spawn(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Platocord failed to start")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit) {
                if let Some(prefs) = app.try_state::<prefs::PrefsState>() {
                    prefs.flush();
                }
                discord_rpc::shutdown(app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::{cli_media_action, parse_deep_link_route};

    #[test]
    fn cli_media_flags_map_to_expected_actions() {
        assert_eq!(cli_media_action(&["platocord.exe".into(), "--play-pause".into()]), Some("toggle"));
        assert_eq!(cli_media_action(&["platocord.exe".into(), "--play".into()]), Some("play"));
        assert_eq!(cli_media_action(&["platocord.exe".into(), "--pause".into()]), Some("pause"));
        assert_eq!(cli_media_action(&["platocord.exe".into(), "--next".into()]), Some("nexttrack"));
        assert_eq!(cli_media_action(&["platocord.exe".into(), "--prev".into()]), Some("previoustrack"));
        assert_eq!(cli_media_action(&["platocord.exe".into(), "--previous".into()]), Some("previoustrack"));
        assert_eq!(cli_media_action(&["platocord.exe".into(), "--toggle-lite".into()]), Some("toggle-lite"));
        assert_eq!(cli_media_action(&["platocord.exe".into(), "--minimized".into()]), None);
    }

    #[test]
    fn deep_link_routes_platocord_party_invites() {
        assert_eq!(
            parse_deep_link_route("platocord://party/ab12cd"),
            Some("/invite/AB12CD".into())
        );
        assert_eq!(
            parse_deep_link_route("PLATOCORD://PARTY/Ab12Cd?server=https%3A%2F%2Fjam.example.com"),
            Some("/invite/AB12CD?server=https%3A%2F%2Fjam.example.com".into())
        );
        let contoh = parse_deep_link_route("platocord://party/ABC123?server=https%3A%2F%2Fcontoh.com")
            .expect("contoh route");
        assert_eq!(contoh, "/invite/ABC123?server=https%3A%2F%2Fcontoh.com");
        assert!(contoh.contains('?') && !contoh.contains("%3F"));
        assert_eq!(
            parse_deep_link_route("platocord://party?code=xyz789"),
            Some("/invite/XYZ789".into())
        );
        assert_eq!(parse_deep_link_route("bitchord://party/AB12CD"), None);
        assert_eq!(parse_deep_link_route("platocord://party/SHORT"), None);
        assert_eq!(parse_deep_link_route("platocord://other/AB12CD"), None);
    }
}
