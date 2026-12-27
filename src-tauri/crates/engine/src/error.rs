use std::io;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("A torrent már nem szerepel a listában.")]
    NotFound,
    #[error("Ez a torrent már szerepel a listában.")]
    AlreadyAdded,
    #[error("A torrent előnézete már nem érhető el, nyisd meg újra.")]
    PreviewMissing,
    #[error("A torrent nem olvasható: {0}")]
    InvalidTorrent(String),
    #[error("A művelet megszakadt.")]
    Cancelled,
    #[error("A motor leállt.")]
    Stopped,
    #[error("A leállás nem fejeződött be időben, a legutóbbi mentés óta gyűlt adat elveszhetett.")]
    ShutdownTimeout,
    #[error("Az elérési út nem használható karaktert tartalmaz.")]
    InvalidPath,
    #[error("A programadatok nem olvashatók vagy nem írhatók: {0}")]
    Storage(#[from] rusqlite::Error),
    #[error("A programadatok nem olvashatók vagy nem írhatók: {0}")]
    StoredValue(#[from] serde_json::Error),
    #[error("A fájl nem olvasható vagy nem írható: {0}")]
    Io(#[from] io::Error),
    #[error("A torrentmotor hibát jelzett: {0}")]
    Native(#[from] cxx::Exception),
    #[error("Az adatok nem helyezhetők át: {0}")]
    MoveFailed(String),
}

pub type Result<T> = std::result::Result<T, EngineError>;
