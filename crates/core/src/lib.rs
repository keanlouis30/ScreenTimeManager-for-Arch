use std::path::PathBuf;

use anyhow::Result;
use chrono::{DateTime, Local, TimeZone, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Default relative path for the events database under the user's data dir.
pub const DEFAULT_DB_RELATIVE_PATH: &str = "wellnessd/events.db";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    Water,
    Stretch,
    EyeRest,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EventSource {
    Cli,
    Tui,
    Osd,
    Notification,
    Daemon,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub id: Uuid,
    pub event_type: EventType,
    pub timestamp: DateTime<Utc>,
    pub source: EventSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("other error: {0}")]
    Other(#[from] anyhow::Error),
}

pub type StoreResult<T> = std::result::Result<T, StoreError>;

#[derive(Debug, Clone)]
pub struct EventStoreConfig {
    pub db_path: PathBuf,
}

impl EventStoreConfig {
    pub fn default_path() -> Result<PathBuf> {
        // Prefer XDG data dir, fall back to home.
        let base = dirs::data_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
            .ok_or_else(|| anyhow::anyhow!("could not determine data directory"))?;
        Ok(base.join(DEFAULT_DB_RELATIVE_PATH))
    }

    pub fn default() -> Result<Self> {
        Ok(Self {
            db_path: Self::default_path()?,
        })
    }
}

pub struct EventStore {
    conn: Connection,
}

impl EventStore {
    /// Open (and create if needed) the SQLite database at the given path.
    pub fn open(config: &EventStoreConfig) -> StoreResult<Self> {
        if let Some(parent) = config.db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| StoreError::Other(anyhow::Error::new(e)))?;
        }
        let conn = Connection::open(&config.db_path)?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> StoreResult<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS events (
                id TEXT PRIMARY KEY,
                event_type TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                source TEXT NOT NULL,
                metadata TEXT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_events_timestamp
                ON events(timestamp);

            CREATE INDEX IF NOT EXISTS idx_events_type
                ON events(event_type);
            ",
        )?;
        Ok(())
    }

    pub fn insert_event(&self, event: &Event) -> StoreResult<()> {
        let metadata_str = match &event.metadata {
            Some(m) => Some(serde_json::to_string(m)?),
            None => None,
        };
        self.conn.execute(
            "INSERT INTO events (id, event_type, timestamp, source, metadata)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                event.id.to_string(),
                serde_json::to_string(&event.event_type)?,
                event.timestamp.to_rfc3339(),
                serde_json::to_string(&event.source)?,
                metadata_str,
            ],
        )?;
        Ok(())
    }

    /// Convenience helper to create and insert a new event with the current time.
    pub fn log_now(
        &self,
        event_type: EventType,
        source: EventSource,
        metadata: Option<serde_json::Value>,
    ) -> StoreResult<Event> {
        let event = Event {
            id: Uuid::new_v4(),
            event_type,
            timestamp: Utc::now(),
            source,
            metadata,
        };
        self.insert_event(&event)?;
        Ok(event)
    }

    /// Fetch events for a given local calendar day.
    pub fn events_for_day_local(&self, day: chrono::NaiveDate) -> StoreResult<Vec<Event>> {
        let start_local = day.and_hms_opt(0, 0, 0).unwrap();
        let end_local = day.succ_opt().unwrap().and_hms_opt(0, 0, 0).unwrap();

        let start_utc: DateTime<Utc> = Local
            .from_local_datetime(&start_local)
            .earliest()
            .unwrap()
            .with_timezone(&Utc);
        let end_utc: DateTime<Utc> = Local
            .from_local_datetime(&end_local)
            .earliest()
            .unwrap()
            .with_timezone(&Utc);

        let mut stmt = self.conn.prepare(
            "SELECT id, event_type, timestamp, source, metadata
             FROM events
             WHERE timestamp >= ?1 AND timestamp < ?2
             ORDER BY timestamp ASC",
        )?;

        let rows = stmt.query_map(
            params![start_utc.to_rfc3339(), end_utc.to_rfc3339()],
            |row| {
                let id_str: String = row.get(0)?;
                let event_type_str: String = row.get(1)?;
                let timestamp_str: String = row.get(2)?;
                let source_str: String = row.get(3)?;
                let metadata_str: Option<String> = row.get(4)?;

                let id = Uuid::parse_str(&id_str).map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))?;
                let event_type: EventType = serde_json::from_str(&event_type_str).map_err(|e| rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e)))?;
                let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
                    .map_err(|e| rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(e)))?
                    .with_timezone(&Utc);
                let source: EventSource = serde_json::from_str(&source_str).map_err(|e| rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(e)))?;
                let metadata = match metadata_str {
                    Some(s) => Some(serde_json::from_str(&s).map_err(|e| rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e)))?),
                    None => None,
                };

                Ok(Event {
                    id,
                    event_type,
                    timestamp,
                    source,
                    metadata,
                })
            },
        )?;

        let mut events = Vec::new();
        for row in rows {
            events.push(row?);
        }
        Ok(events)
    }

    /// Count events of each type for a given local day.
    pub fn counts_for_day_local(
        &self,
        day: chrono::NaiveDate,
    ) -> StoreResult<EventCounts> {
        let events = self.events_for_day_local(day)?;
        let mut counts = EventCounts::default();
        for e in events {
            match e.event_type {
                EventType::Water => counts.water += 1,
                EventType::Stretch => counts.stretch += 1,
                EventType::EyeRest => counts.eye_rest += 1,
            }
        }
        Ok(counts)
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct EventCounts {
    pub water: u32,
    pub stretch: u32,
    pub eye_rest: u32,
}
