//! Windows notification-area tray icon with playback controls and background
//! hide/show. Hiding the window to the tray puts WebView2 into the same low-memory
//! hidden state as minimising (`memory::set_background`), so music keeps playing
//! at idle CPU and low RAM without occupying the taskbar.

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime, Wry};

use crate::media_session::{self, MediaState};
use crate::{discord_rpc, memory, prefs};

const TRAY_ID: &str = "platocord-tray";
const ID_NOW_PLAYING: &str = "tray_now_playing";
const ID_PLAY_PAUSE: &str = "tray_play_pause";
const ID_NEXT: &str = "tray_next";
const ID_PREVIOUS: &str = "tray_previous";
const ID_CLOSE_TO_TRAY: &str = "tray_close_to_tray";
const ID_DISCORD_RPC: &str = "tray_discord_rpc";
const ID_ALWAYS_ON_TOP: &str = "tray_always_on_top";
const ID_AUTOSTART: &str = "tray_autostart";
const ID_REPORT_BUG: &str = "tray_report_bug";
const ID_TOGGLE_WINDOW: &str = "tray_toggle_window";
const ID_QUIT: &str = "tray_quit";

pub struct TrayState {
    now_playing: MenuItem<Wry>,
    play_pause: MenuItem<Wry>,
    close_to_tray: CheckMenuItem<Wry>,
    discord_rpc: CheckMenuItem<Wry>,
    always_on_top: CheckMenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
    toggle_window: MenuItem<Wry>,
    pending_maximize: std::sync::atomic::AtomicBool,
}

pub fn init(app: &AppHandle<Wry>) -> tauri::Result<()> {
    let saved = app.state::<prefs::PrefsState>().get();
    let now_playing = MenuItem::with_id(app, ID_NOW_PLAYING, "Platocord", false, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let play_pause = MenuItem::with_id(app, ID_PLAY_PAUSE, "Play", true, None::<&str>)?;
    let next = MenuItem::with_id(app, ID_NEXT, "Next Track", true, None::<&str>)?;
    let previous = MenuItem::with_id(app, ID_PREVIOUS, "Previous Track", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let close_to_tray = CheckMenuItem::with_id(app, ID_CLOSE_TO_TRAY, "Close to Tray", true, saved.close_to_tray, None::<&str>)?;
    let discord_rpc = CheckMenuItem::with_id(app, ID_DISCORD_RPC, "Discord Rich Presence", true, saved.discord_rpc, None::<&str>)?;
    let always_on_top = CheckMenuItem::with_id(app, ID_ALWAYS_ON_TOP, "Pin on Top", true, saved.always_on_top, None::<&str>)?;
    let autostart = CheckMenuItem::with_id(app, ID_AUTOSTART, "Start with Windows", true, prefs::is_autostart_enabled(), None::<&str>)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let report_bug = MenuItem::with_id(app, ID_REPORT_BUG, "Report a Bug…", true, None::<&str>)?;
    let toggle_window = MenuItem::with_id(app, ID_TOGGLE_WINDOW, "Hide Platocord", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, ID_QUIT, "Quit Platocord", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &now_playing,
            &sep1,
            &play_pause,
            &next,
            &previous,
            &sep2,
            &close_to_tray,
            &discord_rpc,
            &always_on_top,
            &autostart,
            &sep3,
            &report_bug,
            &toggle_window,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Platocord")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| handle_menu(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_visibility(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    app.manage(TrayState {
        now_playing,
        play_pause,
        close_to_tray,
        discord_rpc,
        always_on_top,
        autostart,
        toggle_window,
        pending_maximize: std::sync::atomic::AtomicBool::new(false),
    });
    Ok(())
}

/// Formats the tray header / tooltip for a track.
pub(crate) fn format_track_label(title: &str, artist: &str) -> String {
    let title = title.trim();
    let artist = artist.trim();
    let full = match (title.is_empty(), artist.is_empty()) {
        (true, _) => return "Platocord".into(),
        (false, true) => title.to_string(),
        (false, false) => format!("{title} — {artist}"),
    };
    if full.chars().count() <= 64 {
        full
    } else {
        let mut clipped: String = full.chars().take(63).collect();
        clipped.push('…');
        clipped
    }
}

pub fn update_media(app: &AppHandle<Wry>, state: &MediaState) {
    let label = format_track_label(&state.title, &state.artist);
    let playing = state.playback == "playing";
    if let Some(tray) = app.try_state::<TrayState>() {
        let _ = tray.now_playing.set_text(&label);
        let _ = tray.play_pause.set_text(if playing { "Pause" } else { "Play" });
    }
    if let Some(icon) = app.tray_by_id(TRAY_ID) {
        let tooltip = if label == "Platocord" {
            label
        } else {
            format!("Platocord — {label}")
        };
        let _ = icon.set_tooltip(Some(tooltip));
    }
}

pub fn set_pending_maximize<R: Runtime>(app: &AppHandle<R>, pending: bool) {
    if let Some(tray) = app.try_state::<TrayState>() {
        tray.pending_maximize
            .store(pending, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn show_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        if app
            .try_state::<TrayState>()
            .is_some_and(|t| t.pending_maximize.swap(false, std::sync::atomic::Ordering::Relaxed))
        {
            let _ = window.maximize();
        }
        let _ = window.set_focus();
        memory::set_background(&window, false);
    }
    sync_toggle_label(app, true);
}

pub fn hide_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(prefs) = app.try_state::<prefs::PrefsState>() {
        prefs.flush();
    }
    if let Some(window) = app.get_window("main") {
        let _ = window.hide();
        memory::set_background(&window, true);
    }
    sync_toggle_label(app, false);
}

fn toggle_visibility<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_window("main") else { return };
    let visible = window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
    if visible {
        hide_window(app);
    } else {
        show_window(app);
    }
}

fn sync_toggle_label<R: Runtime>(app: &AppHandle<R>, visible: bool) {
    if let Some(tray) = app.try_state::<TrayState>() {
        let _ = tray
            .toggle_window
            .set_text(if visible { "Hide Platocord" } else { "Show Platocord" });
    }
}

pub fn sync_checks(app: &AppHandle<Wry>, dto: &prefs::DesktopPrefsDto) {
    if let Some(tray) = app.try_state::<TrayState>() {
        let _ = tray.close_to_tray.set_checked(dto.close_to_tray);
        let _ = tray.discord_rpc.set_checked(dto.discord_rpc);
        let _ = tray.always_on_top.set_checked(dto.always_on_top);
        let _ = tray.autostart.set_checked(dto.autostart);
    }
}

pub(crate) fn notify_prefs_changed<R: Runtime>(app: &AppHandle<R>) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.eval("window.dispatchEvent(new CustomEvent('platocord:desktop-prefs-changed'))");
    }
}

fn handle_menu(app: &AppHandle<Wry>, id: &str) {
    match id {
        ID_PLAY_PAUSE => {
            let playing = app
                .try_state::<media_session::Controls>()
                .is_some_and(|c| c.is_playing());
            media_session::dispatch_action(app, if playing { "pause" } else { "play" });
        }
        ID_NEXT => media_session::dispatch_action(app, "nexttrack"),
        ID_PREVIOUS => media_session::dispatch_action(app, "previoustrack"),
        ID_CLOSE_TO_TRAY => {
            if let (Some(prefs), Some(tray)) = (app.try_state::<prefs::PrefsState>(), app.try_state::<TrayState>()) {
                let next = !prefs.get().close_to_tray;
                prefs.set_close_to_tray(next);
                let _ = tray.close_to_tray.set_checked(next);
                notify_prefs_changed(app);
            }
        }
        ID_DISCORD_RPC => {
            if let (Some(prefs), Some(tray)) = (app.try_state::<prefs::PrefsState>(), app.try_state::<TrayState>()) {
                let next = !prefs.get().discord_rpc;
                prefs.set_discord_rpc(next);
                let _ = tray.discord_rpc.set_checked(next);
                discord_rpc::set_enabled(app, next);
                notify_prefs_changed(app);
            }
        }
        ID_ALWAYS_ON_TOP => {
            if let (Some(prefs), Some(tray)) = (app.try_state::<prefs::PrefsState>(), app.try_state::<TrayState>()) {
                let next = !prefs.get().always_on_top;
                prefs.set_always_on_top(next);
                let _ = tray.always_on_top.set_checked(next);
                if let Some(window) = app.get_window("main") {
                    let _ = window.set_always_on_top(next);
                }
                notify_prefs_changed(app);
            }
        }
        ID_AUTOSTART => {
            if let Some(tray) = app.try_state::<TrayState>() {
                let next = !prefs::is_autostart_enabled();
                let _ = prefs::set_autostart(next);
                let _ = tray.autostart.set_checked(prefs::is_autostart_enabled());
                notify_prefs_changed(app);
            }
        }
        ID_REPORT_BUG => {
            crate::logs::open_bug_report(app);
        }
        ID_TOGGLE_WINDOW => toggle_visibility(app),
        ID_QUIT => app.exit(0),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::format_track_label;

    #[test]
    fn track_label_formats_and_clips_cleanly() {
        assert_eq!(format_track_label("", "Artist"), "Platocord");
        assert_eq!(format_track_label("Solo Track", ""), "Solo Track");
        assert_eq!(format_track_label("Midnight City", "M83"), "Midnight City — M83");
        let long_title = "A".repeat(80);
        let clipped = format_track_label(&long_title, "Artist");
        assert_eq!(clipped.chars().count(), 64);
        assert!(clipped.ends_with('…'));
    }
}
