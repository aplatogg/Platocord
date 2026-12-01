//! Windows 11 taskbar Jump List tasks (`Play / Pause`, `Next Track`, `Previous Track`,
//! `Toggle Lite Mode`) registered against Platocord's explicit AppUserModelID.

use windows::Win32::Foundation::{PROPERTYKEY, RPC_E_CHANGED_MODE};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink,
};
use windows::core::{GUID, HSTRING, Interface};

// System.Title ({F29F85E0-4FF9-1068-AB91-08002B27B3D9}, pid 2)
const PKEY_TITLE: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xF29F_85E0_4FF9_1068_AB91_0800_2B27_B3D9),
    pid: 2,
};

const TASKS: &[(&str, &str)] = &[
    ("Play / Pause", "--play-pause"),
    ("Next Track", "--next"),
    ("Previous Track", "--prev"),
    ("Toggle Lite Mode", "--toggle-lite"),
];

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn ensure_com_initialized() -> windows::core::Result<ComGuard> {
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if hr.is_ok() {
        Ok(ComGuard(true))
    } else if hr == RPC_E_CHANGED_MODE {
        Ok(ComGuard(false))
    } else {
        Err(windows::core::Error::from(hr))
    }
}

pub fn init(app_id: &str) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe_str = exe.to_string_lossy().into_owned();
    if let Err(err) = unsafe { register_tasks(app_id, &exe_str) } {
        eprintln!("platocord: jump_list registration failed: {err}");
    }
}

unsafe fn register_tasks(app_id: &str, exe_path: &str) -> windows::core::Result<()> {
    let _com = ensure_com_initialized()?;
    let list: ICustomDestinationList =
        unsafe { CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)? };
    let app_id_wide = HSTRING::from(app_id);
    unsafe { list.SetAppID(&app_id_wide)? };

    let mut min_slots: u32 = 0;
    let _removed: IObjectArray = unsafe { list.BeginList(&mut min_slots)? };

    let collection: IObjectCollection =
        unsafe { CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)? };

    let exe_wide = HSTRING::from(exe_path);
    for &(title, args) in TASKS {
        let link: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)? };
        let title_wide = HSTRING::from(title);
        unsafe {
            link.SetPath(&exe_wide)?;
            link.SetArguments(&HSTRING::from(args))?;
            link.SetDescription(&title_wide)?;
            link.SetIconLocation(&exe_wide, 0)?;
            let store: IPropertyStore = link.cast()?;
            let prop = PROPVARIANT::from(title);
            store.SetValue(&PKEY_TITLE, &prop)?;
            store.Commit()?;
            collection.AddObject(&link)?;
        }
    }

    let array: IObjectArray = collection.cast()?;
    unsafe {
        list.AddUserTasks(&array)?;
        list.CommitList()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_and_cleans_up_jump_list() {
        let exe = std::env::current_exe().expect("current_exe");
        let exe_str = exe.to_string_lossy().into_owned();
        let test_app_id = "com.aplatogg.platocord.test";

        let res = unsafe { register_tasks(test_app_id, &exe_str) };
        assert!(res.is_ok(), "register_tasks failed: {res:?}");

        unsafe {
            let _com = ensure_com_initialized().expect("com init for cleanup");
            let list: ICustomDestinationList =
                CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)
                    .expect("DestinationList");
            let _ = list.DeleteList(&HSTRING::from(test_app_id));
        }
    }
}
