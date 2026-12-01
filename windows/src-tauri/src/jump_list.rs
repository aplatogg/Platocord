//! Windows 11 taskbar Jump List tasks (`Play / Pause`, `Next Track`, `Previous Track`,
//! `Toggle Lite Mode`) registered against Platocord's explicit AppUserModelID.

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink,
};
use windows::core::{GUID, HSTRING, Interface, PCWSTR};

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

pub fn init(app_id: &str) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe_str = exe.to_string_lossy().into_owned();
    let _ = unsafe { register_tasks(app_id, &exe_str) };
}

unsafe fn register_tasks(app_id: &str, exe_path: &str) -> windows::core::Result<()> {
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
        unsafe {
            link.SetPath(&exe_wide)?;
            link.SetArguments(&HSTRING::from(args))?;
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
    let _ = PCWSTR::null();
    Ok(())
}
