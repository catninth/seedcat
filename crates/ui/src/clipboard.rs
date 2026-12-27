use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::core::Result;

struct Open;

impl Open {
    fn new() -> Result<Self> {
        unsafe { OpenClipboard(None) }.map(|()| Self)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

pub fn read() -> Option<String> {
    let _open = Open::new().ok()?;
    unsafe {
        let memory = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0.into()).ok()?.0);
        let data = GlobalLock(memory).cast::<u16>();
        if data.is_null() {
            return None;
        }
        let wide = std::slice::from_raw_parts(data, GlobalSize(memory) / 2);
        let text = String::from_utf16_lossy(wide.split(|unit| *unit == 0).next().unwrap_or_default());
        let _ = GlobalUnlock(memory);
        Some(text)
    }
}

pub fn write(text: &str) -> Result<()> {
    let _open = Open::new()?;
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        EmptyClipboard()?;
        let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
        let data = GlobalLock(memory).cast::<u16>();
        if data.is_null() {
            let _ = GlobalFree(Some(memory));
            return Err(windows::core::Error::from_thread());
        }
        data.copy_from_nonoverlapping(wide.as_ptr(), wide.len());
        let _ = GlobalUnlock(memory);
        SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(memory.0))).inspect_err(|_| {
            let _ = GlobalFree(Some(memory));
        })?;
    }
    Ok(())
}
