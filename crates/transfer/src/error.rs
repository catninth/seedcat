use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferError {
    SourceNotFound,
    InvalidBencode,
    InvalidTorrent,
    InvalidRecord,
    CorruptBackup,
    UnsafeBackupEntry,
    BackupTooLarge,
    UnsupportedBackupVersion,
    ChecksumMismatch,
    Io(io::ErrorKind),
}

impl From<io::Error> for TransferError {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}
