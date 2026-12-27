use std::fs;
use std::path::Path;

use crate::bridge::FileEntry;
use crate::presence::is_wanted;

pub fn allow_downloading_into(files: &[FileEntry], save_path: &Path) {
    for file in files.iter().filter(|file| is_wanted(file) && file.completed_bytes < file.size_bytes) {
        remove_write_protection(&save_path.join(&file.path));
    }
}

#[allow(clippy::permissions_set_readonly_false)]
pub fn remove_write_protection(path: &Path) {
    let Ok(mut permissions) = fs::metadata(path).map(|metadata| metadata.permissions()) else { return };
    if permissions.readonly() {
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
}
