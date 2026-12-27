use std::path::PathBuf;

use ui::Context;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, IFileDialog, SIGDN_FILESYSPATH};
use windows::core::{HSTRING, PCWSTR, Result};

use crate::app::App;
use crate::importing::BACKUP_EXTENSION;
use crate::shell::in_apartment;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathKind {
    Folder,
    Torrent,
    OpenBackup,
    SaveBackup,
}

impl App {
    pub fn pick(&self, kind: PathKind, chosen: impl FnOnce(&mut Self, &mut Context, PathBuf) + Send + 'static) {
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let owner = sender.window();
            if let Ok(path) = in_apartment(|| unsafe { ask(kind, owner) }) {
                sender.send(move |app, context| chosen(app, context, path));
            }
        });
    }
}

unsafe fn ask(kind: PathKind, owner: Option<HWND>) -> Result<PathBuf> {
    unsafe {
        let class = if kind == PathKind::SaveBackup { &FileSaveDialog } else { &FileOpenDialog };
        let dialog: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
        let options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM;
        dialog.SetOptions(if kind == PathKind::Folder { options | FOS_PICKFOLDERS } else { options })?;
        if kind != PathKind::Folder {
            let (name, extension) = if kind == PathKind::Torrent { ("Torrentfájl", "torrent") } else { ("Biztonsági mentés", BACKUP_EXTENSION) };
            let (name, pattern, extension) = (HSTRING::from(name), HSTRING::from(format!("*.{extension}")), HSTRING::from(extension));
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) }])?;
            dialog.SetDefaultExtension(&extension)?;
        }
        if kind == PathKind::SaveBackup {
            dialog.SetFileName(&HSTRING::from(format!("torrentek.{BACKUP_EXTENSION}")))?;
        }
        dialog.Show(owner)?;
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(PathBuf::from(text?))
    }
}
