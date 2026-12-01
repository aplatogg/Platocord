//! Windows 11 taskbar thumbnail toolbar (Prev / Play-Pause / Next) via `ITaskbarList3`.
//!
//! Draws crisp 16x16 white ARGB icons in memory, attaches them when Explorer broadcasts
//! `TaskbarButtonCreated` (and once on startup in case the button already exists), and
//! updates the Play/Pause button state live from `media_session::media_session`.

use std::ffi::c_void;

use tauri::{AppHandle, Manager, Window, Wry};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_BITFIELDS, BITMAPV5HEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    DefSubclassProc, ITaskbarList3, RemoveWindowSubclass, SetWindowSubclass, THB_FLAGS, THB_ICON,
    THB_TOOLTIP, THBF_ENABLED, THBN_CLICKED, THUMBBUTTON, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO, RegisterWindowMessageW, WM_COMMAND,
    WM_NCDESTROY,
};
use windows::core::w;

use crate::media_session;

const SUBCLASS_ID: usize = 0x504C_4154; // "PLAT"
const ID_PREV: u32 = 1001;
const ID_PLAY_PAUSE: u32 = 1002;
const ID_NEXT: u32 = 1003;

#[derive(Clone, Copy)]
enum Glyph {
    Prev,
    Play,
    Pause,
    Next,
}

struct SubclassCtx {
    app: AppHandle<Wry>,
    taskbar_created_msg: u32,
    taskbar: ITaskbarList3,
    icon_prev: HICON,
    icon_play: HICON,
    icon_pause: HICON,
    icon_next: HICON,
    buttons_added: bool,
    playing: bool,
}

pub struct TaskbarState {
    hwnd: isize,
    playing: std::sync::atomic::AtomicBool,
}

pub fn init(app: &AppHandle<Wry>, window: &Window<Wry>) {
    let Ok(raw_hwnd) = window.hwnd() else { return };
    let hwnd = HWND(raw_hwnd.0);

    let Ok(taskbar) = (unsafe { CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER) }) else {
        return;
    };
    if unsafe { taskbar.HrInit() }.is_err() {
        return;
    }

    let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
    let icon_prev = create_glyph_icon(Glyph::Prev).unwrap_or_default();
    let icon_play = create_glyph_icon(Glyph::Play).unwrap_or_default();
    let icon_pause = create_glyph_icon(Glyph::Pause).unwrap_or_default();
    let icon_next = create_glyph_icon(Glyph::Next).unwrap_or_default();

    let mut ctx = Box::new(SubclassCtx {
        app: app.clone(),
        taskbar_created_msg,
        taskbar,
        icon_prev,
        icon_play,
        icon_pause,
        icon_next,
        buttons_added: false,
        playing: false,
    });

    // Best-effort initial attachment; TaskbarButtonCreated re-applies if Explorer wasn't ready yet.
    let buttons = build_buttons(&ctx);
    if unsafe { ctx.taskbar.ThumbBarAddButtons(hwnd, &buttons) }.is_ok() {
        ctx.buttons_added = true;
    }

    let ctx_ptr = Box::into_raw(ctx);
    let installed = unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, ctx_ptr as usize) };
    if !installed.as_bool() {
        unsafe {
            let boxed = Box::from_raw(ctx_ptr);
            destroy_icons(&boxed);
        }
        return;
    }

    app.manage(TaskbarState {
        hwnd: raw_hwnd.0 as isize,
        playing: std::sync::atomic::AtomicBool::new(false),
    });
}

pub fn set_playing(app: &AppHandle<Wry>, playing: bool) {
    let Some(state) = app.try_state::<TaskbarState>() else {
        return;
    };
    let prev = state
        .playing
        .swap(playing, std::sync::atomic::Ordering::Relaxed);
    if prev == playing {
        return;
    }
    let hwnd_raw = state.hwnd;
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let hwnd = HWND(hwnd_raw as *mut c_void);
        if let Some(state) = app_handle.try_state::<TaskbarState>() {
            let is_playing = state.playing.load(std::sync::atomic::Ordering::Relaxed);
            update_playing_on_main_thread(hwnd, is_playing);
        }
    });
}

fn update_playing_on_main_thread(hwnd: HWND, playing: bool) {
    let mut data: usize = 0;
    let ok = unsafe {
        windows::Win32::UI::Shell::GetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, Some(&mut data))
    };
    if !ok.as_bool() || data == 0 {
        return;
    }
    let ctx = unsafe { &mut *(data as *mut SubclassCtx) };
    ctx.playing = playing;
    if ctx.buttons_added {
        let buttons = build_buttons(ctx);
        let _ = unsafe { ctx.taskbar.ThumbBarUpdateButtons(hwnd, &buttons) };
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid_subclass: usize,
    dw_ref_data: usize,
) -> LRESULT {
    if dw_ref_data == 0 {
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }
    let ctx = unsafe { &mut *(dw_ref_data as *mut SubclassCtx) };

    if msg == ctx.taskbar_created_msg && ctx.taskbar_created_msg != 0 {
        if let Ok(fresh) = unsafe {
            CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
        } && unsafe { fresh.HrInit() }.is_ok()
        {
            ctx.taskbar = fresh;
        }
        let buttons = build_buttons(ctx);
        ctx.buttons_added = unsafe { ctx.taskbar.ThumbBarAddButtons(hwnd, &buttons) }.is_ok();
    } else if msg == WM_COMMAND && ((wparam.0 >> 16) & 0xFFFF) == THBN_CLICKED as usize {
        let id = (wparam.0 & 0xFFFF) as u32;
        match id {
            ID_PREV => media_session::dispatch_action(&ctx.app, "previoustrack"),
            ID_PLAY_PAUSE => {
                let playing = ctx
                    .app
                    .try_state::<media_session::Controls>()
                    .is_some_and(|c| c.is_playing());
                media_session::dispatch_action(&ctx.app, if playing { "pause" } else { "play" });
            }
            ID_NEXT => media_session::dispatch_action(&ctx.app, "nexttrack"),
            _ => {}
        }
        return LRESULT(0);
    } else if msg == WM_NCDESTROY {
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), uid_subclass);
            let boxed = Box::from_raw(dw_ref_data as *mut SubclassCtx);
            destroy_icons(&boxed);
        }
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }

    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

fn build_buttons(ctx: &SubclassCtx) -> [THUMBBUTTON; 3] {
    let (mid_icon, mid_tip) = if ctx.playing {
        (ctx.icon_pause, "Pause")
    } else {
        (ctx.icon_play, "Play")
    };
    [
        make_button(ID_PREV, ctx.icon_prev, "Previous"),
        make_button(ID_PLAY_PAUSE, mid_icon, mid_tip),
        make_button(ID_NEXT, ctx.icon_next, "Next"),
    ]
}

fn make_button(id: u32, icon: HICON, tip: &str) -> THUMBBUTTON {
    let mut btn = THUMBBUTTON {
        dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
        iId: id,
        hIcon: icon,
        dwFlags: THBF_ENABLED,
        ..Default::default()
    };
    for (dst, src) in btn.szTip.iter_mut().zip(tip.encode_utf16()) {
        *dst = src;
    }
    btn
}

unsafe fn destroy_icons(ctx: &SubclassCtx) {
    for icon in [ctx.icon_prev, ctx.icon_play, ctx.icon_pause, ctx.icon_next] {
        if !icon.is_invalid() {
            let _ = unsafe { DestroyIcon(icon) };
        }
    }
}

fn create_glyph_icon(glyph: Glyph) -> Option<HICON> {
    const SIZE: i32 = 32;
    let header = BITMAPV5HEADER {
        bV5Size: size_of::<BITMAPV5HEADER>() as u32,
        bV5Width: SIZE,
        bV5Height: -SIZE, // top-down
        bV5Planes: 1,
        bV5BitCount: 32,
        bV5Compression: BI_BITFIELDS,
        bV5RedMask: 0x00FF_0000,
        bV5GreenMask: 0x0000_FF00,
        bV5BlueMask: 0x0000_00FF,
        bV5AlphaMask: 0xFF00_0000,
        ..Default::default()
    };

    let mut bits_ptr: *mut c_void = std::ptr::null_mut();
    let color_bmp = unsafe {
        CreateDIBSection(
            None,
            (&raw const header).cast(),
            DIB_RGB_COLORS,
            &raw mut bits_ptr,
            None,
            0,
        )
    }
    .ok()?;
    if bits_ptr.is_null() {
        unsafe {
            let _ = DeleteObject(color_bmp.into());
        }
        return None;
    }

    let pixels = unsafe { std::slice::from_raw_parts_mut(bits_ptr.cast::<u32>(), (SIZE * SIZE) as usize) };
    pixels.fill(0);
    draw_glyph(pixels, SIZE as usize, glyph);

    let mask_bmp = unsafe { CreateBitmap(SIZE, SIZE, 1, 1, None) };
    let info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    let icon = unsafe { CreateIconIndirect(&raw const info) }.ok();
    unsafe {
        let _ = DeleteObject(color_bmp.into());
        let _ = DeleteObject(mask_bmp.into());
    }
    icon
}

fn draw_glyph(pixels: &mut [u32], size: usize, glyph: Glyph) {
    const WHITE: u32 = 0xFFFF_FFFF;
    let mut set = |x: usize, y: usize| {
        if x < size && y < size {
            pixels[y * size + x] = WHITE;
        }
    };

    match glyph {
        Glyph::Prev => {
            for y in 6..=25 {
                for x in 6..=9 {
                    set(x, y);
                }
                let dist = y.abs_diff(15).min(10);
                for x in (12 + dist)..=25 {
                    set(x, y);
                }
            }
        }
        Glyph::Next => {
            for y in 6..=25 {
                for x in 22..=25 {
                    set(x, y);
                }
                let dist = y.abs_diff(15).min(10);
                for x in 6..=(19 - dist) {
                    set(x, y);
                }
            }
        }
        Glyph::Play => {
            for y in 5..=26 {
                let half = if y <= 15 { y - 5 } else { 26 - y };
                let end = (8 + half * 2).min(26);
                for x in 8..=end {
                    set(x, y);
                }
            }
        }
        Glyph::Pause => {
            for y in 6..=25 {
                for x in 8..=13 {
                    set(x, y);
                }
                for x in 18..=23 {
                    set(x, y);
                }
            }
        }
    }
}
