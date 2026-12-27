use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf, Prefix};

use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::PCWSTR;

use crate::errors::Answer;

const INVALID: &str = "Teljes elérési út kell, például D:\\Letöltések.";
const UNREACHABLE: &str = "A megadott meghajtó vagy hálózati hely nem érhető el.";
const FORBIDDEN: [char; 7] = ['<', '>', ':', '"', '|', '?', '*'];

pub fn checked_path(path: &Path) -> Answer<PathBuf> {
    let trimmed = path.to_str().ok_or(INVALID)?.trim();
    let path = Path::new(trimmed);
    let allowed = path.is_absolute()
        && path.components().all(|component| match component {
            Component::Prefix(prefix) => matches!(prefix.kind(), Prefix::Disk(_) | Prefix::UNC(..)),
            Component::Normal(name) => name.to_str().is_some_and(is_plain_name),
            Component::RootDir | Component::CurDir => true,
            Component::ParentDir => false,
        });
    if allowed { Ok(path.components().collect()) } else { Err(INVALID.to_owned()) }
}

pub fn checked_folder(path: &Path) -> Answer<PathBuf> {
    let path = checked_path(path)?;
    existing_folder(&path)?;
    Ok(path)
}

pub fn free_space(path: &Path) -> Answer<u64> {
    let path = checked_path(path)?;
    let folder: Vec<u16> = existing_folder(&path)?.as_os_str().encode_wide().chain([0]).collect();
    let mut available = 0;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(folder.as_ptr()), Some(&mut available), None, None) }.map_err(|_| UNREACHABLE)?;
    Ok(available)
}

fn existing_folder(path: &Path) -> Answer<&Path> {
    path.ancestors().find(|folder| folder.is_dir()).ok_or_else(|| UNREACHABLE.to_owned())
}

fn is_plain_name(name: &str) -> bool {
    !name.contains(|character: char| FORBIDDEN.contains(&character) || character.is_control()) && !name.ends_with(['.', ' '])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unusual_paths_are_rejected() {
        for path in ["", "mappa", r"\mappa", "D:mappa", r"D:\a\..\b", r"\\.\C:\a", r"\\?\C:\a", r"D:\a:rejtett", r"D:\a.", "D:\\a\0"] {
            assert!(checked_path(Path::new(path)).is_err(), "{path:?}");
        }
    }

    #[test]
    fn accepted_paths_have_one_form() {
        assert_eq!(checked_path(Path::new(" D:/Letöltések/Új mappa/ ")).unwrap().to_str(), Some(r"D:\Letöltések\Új mappa"));
        assert_eq!(checked_path(Path::new(r"\\kiszolgalo\megosztas\a")).unwrap().to_str(), Some(r"\\kiszolgalo\megosztas\a"));
        assert_eq!(checked_path(Path::new(r"D:\")).unwrap().to_str(), Some(r"D:\"));
    }

    #[test]
    fn missing_folder_uses_its_nearest_existing_parent() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("nincs").join("ez sem");
        assert!(free_space(&missing).unwrap() > 0);
        assert_eq!(checked_folder(&missing).unwrap(), missing);
        assert!(!missing.exists());
    }
}
