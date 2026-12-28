use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory, WICConvertBitmapSource};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SMALLICON, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;
use windows::core::{Error, HSTRING, Result};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SystemIcon {
    Folder,
    File { extension: String },
}

impl SystemIcon {
    pub fn of_file(name: &str) -> Self {
        Self::File { extension: name.rsplit_once('.').map(|(_, extension)| extension.to_lowercase()).unwrap_or_default() }
    }

    pub(crate) fn load(&self, large: bool) -> Result<IWICBitmapSource> {
        let (name, attributes) = match self {
            Self::Folder => ("folder".to_owned(), FILE_ATTRIBUTE_DIRECTORY),
            Self::File { extension } => (format!("file.{extension}"), FILE_ATTRIBUTE_NORMAL),
        };
        let size = if large { SHGFI_LARGEICON } else { SHGFI_SMALLICON };
        let mut found = SHFILEINFOW::default();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            SHGetFileInfoW(&HSTRING::from(name), attributes, Some(&mut found), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_USEFILEATTRIBUTES | size);
            if found.hIcon.is_invalid() {
                return Err(Error::empty());
            }
            let bitmap = factory.CreateBitmapFromHICON(found.hIcon);
            let _ = DestroyIcon(found.hIcon);
            WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &bitmap?)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_extension_chooses_the_icon() {
        let extension = |name: &str| match SystemIcon::of_file(name) {
            SystemIcon::File { extension } => extension,
            SystemIcon::Folder => unreachable!(),
        };
        assert_eq!([extension("minta.resz.MKV"), extension("minta")], ["mkv", ""]);
    }

    #[test]
    fn windows_gives_an_icon_for_folders_and_for_known_and_unknown_files() {
        for icon in [SystemIcon::Folder, SystemIcon::of_file("minta.txt"), SystemIcon::of_file("minta.ismeretlen"), SystemIcon::of_file("minta")] {
            for large in [false, true] {
                let (mut width, mut height) = (0, 0);
                unsafe { icon.load(large).unwrap().GetSize(&mut width, &mut height) }.unwrap();
                assert!(width >= 16 && width == height);
            }
        }
    }
}
