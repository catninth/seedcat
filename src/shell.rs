use std::env;
use std::mem::size_of;
use std::path::Path;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use windows::Win32::UI::Shell::{
    ASSOCF_NONE, ASSOCSTR_COMMAND, AssocQueryStringW, ILCreateFromPathW, ILFree, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, SHOpenFolderAndSelectItems,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};
use windows_registry::{CURRENT_USER, Result};

use crate::registration::{Registration, register};

const DEFAULT_APPS_PAGE: PCWSTR = w!("ms-settings:defaultapps?registeredAppUser=SeedCat");
const UTORRENT_PROCESS: &str = "utorrent.exe";
const COMMAND_CAPACITY: usize = 2048;

pub fn apply_registration(wanted: Registration) -> Result<()> {
    let program = env::current_exe()?;
    register(CURRENT_USER, wanted, &program.to_string_lossy())?;
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

pub fn offer_as_default(previous: Registration, wanted: Registration) {
    let torrent_files_missing = wanted.torrent_files && !previous.torrent_files && !opens_with_us(w!(".torrent"));
    let magnet_links_missing = wanted.magnet_links && !previous.magnet_links && !opens_with_us(w!("magnet"));
    if torrent_files_missing || magnet_links_missing {
        in_apartment(|| unsafe { ShellExecuteW(None, w!("open"), DEFAULT_APPS_PAGE, None, None, SW_SHOWNORMAL) });
    }
}

fn opens_with_us(association: PCWSTR) -> bool {
    let mut command = [0; COMMAND_CAPACITY];
    let mut length = command.len() as u32;
    let found = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_COMMAND, association, None, Some(PWSTR(command.as_mut_ptr())), &mut length) };
    found.is_ok() && text(&command).to_lowercase().contains("seedcat")
}

pub fn select_in_explorer(path: &Path) -> bool {
    let path = HSTRING::from(path);
    in_apartment(|| unsafe {
        let item = ILCreateFromPathW(&path);
        if item.is_null() {
            return false;
        }
        let opened = SHOpenFolderAndSelectItems(item, None, 0).is_ok();
        ILFree(Some(item));
        opened
    })
}

pub fn open_folder(path: &Path) -> bool {
    let path = HSTRING::from(path);
    in_apartment(|| unsafe { ShellExecuteW(None, w!("explore"), &path, None, None, SW_SHOWNORMAL) }.0 as usize > 32)
}

pub fn utorrent_running() -> bool {
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return false };
    let mut process = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut listed = unsafe { Process32FirstW(snapshot, &mut process) }.is_ok();
    let mut running = false;
    while listed && !running {
        running = text(&process.szExeFile).eq_ignore_ascii_case(UTORRENT_PROCESS);
        listed = unsafe { Process32NextW(snapshot, &mut process) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snapshot) };
    running
}

fn text(buffer: &[u16]) -> String {
    let length = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

pub fn in_apartment<T>(action: impl FnOnce() -> T) -> T {
    let entered = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let result = action();
    if entered {
        unsafe { CoUninitialize() };
    }
    result
}
