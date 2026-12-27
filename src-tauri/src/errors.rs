use std::io::ErrorKind;

use engine::EngineError;
use transfer::TransferError;
use windows::Win32::UI::Shell::{
    COPYENGINE_E_ACCESS_DENIED_SRC, COPYENGINE_E_RECYCLE_BIN_NOT_FOUND, COPYENGINE_E_RECYCLE_FORCE_NUKE, COPYENGINE_E_RECYCLE_PATH_TOO_LONG,
    COPYENGINE_E_RECYCLE_SIZE_TOO_BIG, COPYENGINE_E_SHARING_VIOLATION_SRC,
};
use windows::core::HRESULT;

pub type Answer<T> = Result<T, String>;

pub const UNEXPECTED: &str = "Váratlan hiba történt, a művelet nem fejeződött be.";
pub const UNREADABLE_TORRENT: &str = "A torrent vagy a magnet-hivatkozás hibás, nem olvasható.";

pub fn engine_error(error: EngineError) -> String {
    match error {
        EngineError::InvalidTorrent(_) => UNREADABLE_TORRENT.to_owned(),
        EngineError::Storage(error) => match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked) => "A programadatokat egy másik futó példány használja.".to_owned(),
            Some(rusqlite::ErrorCode::DiskFull) => io_error(ErrorKind::StorageFull).to_owned(),
            _ => "A programadatok nem olvashatók vagy nem írhatók.".to_owned(),
        },
        EngineError::StoredValue(_) => "A programadatok sérültek.".to_owned(),
        EngineError::Io(error) => io_error(error.kind()).to_owned(),
        EngineError::Native(_) => "A torrentmotor nem tudta elvégezni a műveletet.".to_owned(),
        error => error.to_string(),
    }
}

pub fn transfer_error(error: TransferError) -> String {
    match error {
        TransferError::SourceNotFound => "A megadott helyen nincs importálható adat.",
        TransferError::InvalidBencode => "A uTorrent mentett listája sérült vagy nem olvasható.",
        TransferError::InvalidTorrent => "Az egyik .torrent fájl hibás.",
        TransferError::InvalidRecord => "Az egyik torrent adatai hibásak, a fájl nem készült el.",
        TransferError::CorruptBackup => "A mentés sérült, vagy nem SeedCat-mentés.",
        TransferError::UnsafeBackupEntry => "A mentés nem megengedett fájlt vagy elérési utat tartalmaz.",
        TransferError::BackupTooLarge => "A mentés túl nagy.",
        TransferError::UnsupportedBackupVersion => "A mentést a program másik verziója készítette, ez a verzió nem tudja beolvasni.",
        TransferError::ChecksumMismatch => "A mentés sérült: az ellenőrző összeg nem egyezik.",
        TransferError::Io(kind) => io_error(kind),
    }
    .to_owned()
}

pub fn trash_error(error: &trash::Error) -> &'static str {
    let trash::Error::Os { code, .. } = error else { return "a Windows nem tudta áthelyezni őket" };
    match HRESULT(*code) {
        COPYENGINE_E_RECYCLE_SIZE_TOO_BIG => "nem férnek el benne",
        COPYENGINE_E_RECYCLE_FORCE_NUKE | COPYENGINE_E_RECYCLE_BIN_NOT_FOUND => "ezen a meghajtón nincs Lomtár",
        COPYENGINE_E_RECYCLE_PATH_TOO_LONG => "túl hosszú az elérési útjuk",
        COPYENGINE_E_SHARING_VIOLATION_SRC => "egy másik program használja őket",
        COPYENGINE_E_ACCESS_DENIED_SRC => "nincs hozzájuk jogosultság",
        _ => "a Windows nem tudta áthelyezni őket",
    }
}

fn io_error(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::NotFound => "A fájl vagy mappa nem található.",
        ErrorKind::PermissionDenied => "Nincs jogosultság a fájlhoz vagy mappához.",
        ErrorKind::StorageFull => "Nincs elég szabad hely a lemezen.",
        ErrorKind::FileTooLarge => "A fájl túl nagy.",
        _ => "A fájl nem olvasható vagy nem írható.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_error_details_stay_hidden() {
        let secret = "https://tracker.example/titkoskulcs/announce";
        assert!(!engine_error(EngineError::InvalidTorrent(secret.to_owned())).contains("titkoskulcs"));
        assert!(!engine_error(EngineError::Io(std::io::Error::other(secret))).contains("titkoskulcs"));
    }
}
