use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use model::{Settings, TorrentId, TorrentPriority};
use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bridge::Counters;
use crate::error::Result;

const SCHEMA_VERSIONS: [&str; 2] = [
    "
CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK (id = 1), value TEXT NOT NULL);
CREATE TABLE torrents (
    id TEXT PRIMARY KEY,
    source BLOB NOT NULL,
    intent TEXT NOT NULL,
    priority TEXT NOT NULL,
    labels TEXT NOT NULL,
    save_path TEXT NOT NULL,
    final_path TEXT,
    queue_position INTEGER,
    downloaded_bytes INTEGER NOT NULL,
    uploaded_bytes INTEGER NOT NULL,
    active_seconds INTEGER NOT NULL,
    seeding_seconds INTEGER NOT NULL,
    added_at INTEGER NOT NULL,
    completed_at INTEGER NOT NULL
);
",
    "ALTER TABLE torrents ADD COLUMN files_went_missing INTEGER NOT NULL DEFAULT 0;",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Intent {
    Paused,
    Queued,
    Forced,
    GoalReached,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preferences {
    pub intent: Intent,
    pub priority: TorrentPriority,
    pub labels: Vec<String>,
    pub save_path: PathBuf,
    pub final_path: Option<PathBuf>,
    pub files_went_missing: bool,
}

pub struct StoredTorrent {
    pub id: TorrentId,
    pub source: Vec<u8>,
    pub preferences: Preferences,
    pub counters: Counters,
}

pub struct Store {
    database: Connection,
    resume_folder: PathBuf,
}

impl Store {
    pub fn open(data_dir: &Path) -> Result<Self> {
        let resume_folder = data_dir.join("resume");
        fs::create_dir_all(&resume_folder)?;
        let mut database = Connection::open(data_dir.join("engine.sqlite"))?;
        database.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
        database.pragma_update(None, "synchronous", "FULL")?;
        let transaction = database.transaction_with_behavior(rusqlite::TransactionBehavior::Exclusive)?;
        let version: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        for (index, change) in SCHEMA_VERSIONS.iter().enumerate().skip(usize::try_from(version).unwrap_or_default()) {
            transaction.execute_batch(change)?;
            transaction.pragma_update(None, "user_version", (index + 1) as i64)?;
        }
        transaction.commit()?;
        Ok(Self { database, resume_folder })
    }

    pub fn settings(&self, defaults: &Settings) -> Result<Settings> {
        let stored: Option<String> = self.database.query_row("SELECT value FROM settings", [], |row| row.get(0)).optional()?;
        let Some(stored) = stored else { return Ok(defaults.clone()) };
        let mut merged = serde_json::to_value(defaults)?;
        if let (Value::Object(merged), Value::Object(stored)) = (&mut merged, serde_json::from_str(&stored)?) {
            merged.extend(stored);
        }
        Ok(serde_json::from_value(merged)?)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.database.execute("INSERT OR REPLACE INTO settings (id, value) VALUES (1, ?1)", [serde_json::to_string(settings)?])?;
        Ok(())
    }

    pub fn torrents(&self) -> Result<Vec<StoredTorrent>> {
        let mut statement = self.database.prepare("SELECT * FROM torrents ORDER BY queue_position IS NULL, queue_position, added_at, id")?;
        let mut rows = statement.query([])?;
        let mut torrents = Vec::new();
        while let Some(row) = rows.next()? {
            torrents.push(read_torrent(row)?);
        }
        Ok(torrents)
    }

    pub fn insert(&self, torrent: &StoredTorrent) -> Result<()> {
        let StoredTorrent { id, source, preferences, counters } = torrent;
        self.database.execute(
            "INSERT OR REPLACE INTO torrents
                (id, source, intent, priority, labels, save_path, final_path, downloaded_bytes, uploaded_bytes, active_seconds, seeding_seconds, added_at, completed_at)
             VALUES (:id, :source, :intent, :priority, :labels, :save_path, :final_path, :downloaded, :uploaded, :active, :seeding, :added, :completed)",
            named_params! {
                ":id": id,
                ":source": source,
                ":intent": serde_json::to_string(&preferences.intent)?,
                ":priority": serde_json::to_string(&preferences.priority)?,
                ":labels": serde_json::to_string(&preferences.labels)?,
                ":save_path": serde_json::to_string(&preferences.save_path)?,
                ":final_path": preferences.final_path.as_ref().map(serde_json::to_string).transpose()?,
                ":downloaded": counters.downloaded_bytes,
                ":uploaded": counters.uploaded_bytes,
                ":active": counters.active_seconds,
                ":seeding": counters.seeding_seconds,
                ":added": counters.added_at,
                ":completed": counters.completed_at,
            },
        )?;
        Ok(())
    }

    pub fn update_preferences(&mut self, changes: &[(&TorrentId, &Preferences)]) -> Result<()> {
        let transaction = self.database.transaction()?;
        for (id, preferences) in changes {
            transaction.execute(
                "UPDATE torrents SET intent = :intent, priority = :priority, labels = :labels, save_path = :save_path, final_path = :final_path, files_went_missing = :files_went_missing WHERE id = :id",
                named_params! {
                    ":id": id,
                    ":intent": serde_json::to_string(&preferences.intent)?,
                    ":priority": serde_json::to_string(&preferences.priority)?,
                    ":labels": serde_json::to_string(&preferences.labels)?,
                    ":save_path": serde_json::to_string(&preferences.save_path)?,
                    ":final_path": preferences.final_path.as_ref().map(serde_json::to_string).transpose()?,
                    ":files_went_missing": preferences.files_went_missing,
                },
            )?;
        }
        Ok(transaction.commit()?)
    }

    pub fn update_counters(&mut self, changes: &[(&TorrentId, Counters)]) -> Result<()> {
        let transaction = self.database.transaction()?;
        for (id, counters) in changes {
            transaction.execute(
                "UPDATE torrents SET downloaded_bytes = ?2, uploaded_bytes = ?3, active_seconds = ?4, seeding_seconds = ?5, added_at = ?6, completed_at = ?7 WHERE id = ?1",
                (id, counters.downloaded_bytes, counters.uploaded_bytes, counters.active_seconds, counters.seeding_seconds, counters.added_at, counters.completed_at),
            )?;
        }
        Ok(transaction.commit()?)
    }

    pub fn update_queue(&mut self, changes: &[(TorrentId, Option<i64>)]) -> Result<()> {
        let transaction = self.database.transaction()?;
        for (id, position) in changes {
            transaction.execute("UPDATE torrents SET queue_position = ?2 WHERE id = ?1", (id, position))?;
        }
        Ok(transaction.commit()?)
    }

    pub fn remove(&self, id: &TorrentId) -> Result<()> {
        self.database.execute("DELETE FROM torrents WHERE id = ?1", [id])?;
        match fs::remove_file(self.resume_file(id)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    pub fn resume_data(&self, id: &TorrentId) -> Option<Vec<u8>> {
        fs::read(self.resume_file(id)).ok()
    }

    pub fn save_resume_data(&self, id: &TorrentId, data: &[u8]) -> Result<()> {
        let target = self.resume_file(id);
        let temporary = target.with_extension("tmp");
        let mut file = File::create(&temporary)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        Ok(fs::rename(temporary, target)?)
    }

    fn resume_file(&self, id: &TorrentId) -> PathBuf {
        self.resume_folder.join(format!("{id}.resume"))
    }
}

fn read_torrent(row: &Row) -> Result<StoredTorrent> {
    let json = |column: &str| row.get::<_, String>(column);
    Ok(StoredTorrent {
        id: row.get("id")?,
        source: row.get("source")?,
        preferences: Preferences {
            intent: serde_json::from_str(&json("intent")?)?,
            priority: serde_json::from_str(&json("priority")?)?,
            labels: serde_json::from_str(&json("labels")?)?,
            save_path: serde_json::from_str(&json("save_path")?)?,
            final_path: row.get::<_, Option<String>>("final_path")?.map(|path| serde_json::from_str(&path)).transpose()?,
            files_went_missing: row.get("files_went_missing")?,
        },
        counters: Counters {
            downloaded_bytes: row.get("downloaded_bytes")?,
            uploaded_bytes: row.get("uploaded_bytes")?,
            active_seconds: row.get("active_seconds")?,
            seeding_seconds: row.get("seeding_seconds")?,
            added_at: row.get("added_at")?,
            completed_at: row.get("completed_at")?,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_of_the_first_version_keeps_its_torrents() {
        let folder = tempfile::tempdir().unwrap();
        let first = Connection::open(folder.path().join("engine.sqlite")).unwrap();
        first.execute_batch(SCHEMA_VERSIONS[0]).unwrap();
        first.pragma_update(None, "user_version", 1).unwrap();
        first
            .execute_batch(
                r#"INSERT INTO torrents (id, source, intent, priority, labels, save_path, downloaded_bytes, uploaded_bytes, active_seconds, seeding_seconds, added_at, completed_at)
                   VALUES ('minta', x'00', '"queued"', '"normal"', '[]', '"minta"', 1, 2, 3, 4, 5, 6)"#,
            )
            .unwrap();
        drop(first);
        for _ in 0..2 {
            let torrents = Store::open(folder.path()).unwrap().torrents().unwrap();
            assert_eq!(torrents.len(), 1);
            assert_eq!(torrents[0].preferences.intent, Intent::Queued);
            assert!(!torrents[0].preferences.files_went_missing);
        }
    }
}
