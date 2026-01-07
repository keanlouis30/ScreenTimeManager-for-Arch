use std::str::FromStr;

use anyhow::Result;
use chrono::{Local, NaiveDate};
use clap::{Parser, Subcommand, ValueEnum};
use notify_rust::Notification;
use wellness_core::{EventStore, EventStoreConfig, EventType, EventSource};

#[derive(Debug, Parser)]
#[command(name = "wellnessctl", version, about = "CLI for wellnessd event logging and stats")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Log a wellness event (water, stretch, eye-rest)
    Log {
        /// Event type to log
        #[arg(value_enum)]
        kind: LogEventKind,
        /// Optional timestamp in ISO8601 (UTC or with offset). Defaults to now.
        #[arg(long)]
        timestamp: Option<String>,
        /// Number of events to log (e.g. 3 glasses of water)
        #[arg(long, default_value_t = 1)]
        count: u32,
    },
    /// Show counts for a given day (local time)
    Stats {
        /// Day in format YYYY-MM-DD (defaults to today)
        #[arg(long)]
        day: Option<String>,
    },
    /// Show a sample wellness reminder notification (uses system OSD)
    DemoOsd {
        /// Type of reminder to preview (water, stretch, eye-rest)
        #[arg(value_enum, default_value_t = LogEventKind::Water)]
        kind: LogEventKind,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum LogEventKind {
    Water,
    Stretch,
    #[value(name = "eye-rest")]
    EyeRest,
}

impl From<LogEventKind> for EventType {
    fn from(k: LogEventKind) -> Self {
        match k {
            LogEventKind::Water => EventType::Water,
            LogEventKind::Stretch => EventType::Stretch,
            LogEventKind::EyeRest => EventType::EyeRest,
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let config = EventStoreConfig::default()?;
    let store = EventStore::open(&config)?;

    match cli.command {
        Commands::Log { kind, timestamp, count } => {
            handle_log(&store, kind, timestamp.as_deref(), count)?;
        }
        Commands::Stats { day } => {
            handle_stats(&store, day.as_deref())?;
        }
        Commands::DemoOsd { kind } => {
            show_demo_osd(kind)?;
        }
    }

    Ok(())
}

fn show_demo_osd(kind: LogEventKind) -> Result<()> {
    let (title, body) = match kind {
        LogEventKind::Water => ("Water reminder", "Time for a sip of water."),
        LogEventKind::Stretch => ("Stretch reminder", "Stand up and stretch for a minute."),
        LogEventKind::EyeRest => ("Eye rest reminder", "Look away from the screen for 20 seconds."),
    };

    Notification::new()
        .summary(title)
        .body(body)
        .show()?;

    Ok(())
}

fn handle_log(
    store: &EventStore,
    kind: LogEventKind,
    timestamp: Option<&str>,
    count: u32,
) -> Result<()> {
    let event_type: EventType = kind.into();

    let base_timestamp = if let Some(ts_str) = timestamp {
        let parsed: chrono::DateTime<chrono::FixedOffset> = chrono::DateTime::from_str(ts_str)?;
        parsed.with_timezone(&chrono::Utc)
    } else {
        chrono::Utc::now()
    };

    for i in 0..count {
        let ts = base_timestamp + chrono::Duration::seconds(i as i64);
        let metadata = None;
        let event = wellness_core::Event {
            id: uuid::Uuid::new_v4(),
            event_type,
            timestamp: ts,
            source: EventSource::Cli,
            metadata,
        };
        store.insert_event(&event)?;
    }

    let today = Local::now().date_naive();
    let counts = store.counts_for_day_local(today)?;

    let (current, goal) = match event_type {
        EventType::Water => (counts.water, 12u32),
        EventType::Stretch => (counts.stretch, 8u32),
        EventType::EyeRest => (counts.eye_rest, 20u32),
    };

    let label = match event_type {
        EventType::Water => "Water",
        EventType::Stretch => "Stretch",
        EventType::EyeRest => "Eye rest",
    };

    println!("✅ {} logged ({} / {})", label, current, goal);

    Ok(())
}

fn handle_stats(store: &EventStore, day_str: Option<&str>) -> Result<()> {
    let day: NaiveDate = if let Some(s) = day_str {
        NaiveDate::parse_from_str(s, "%Y-%m-%d")?
    } else {
        Local::now().date_naive()
    };

    let counts = store.counts_for_day_local(day)?;

    println!("Stats for {}:", day);
    println!("  Water:   {}", counts.water);
    println!("  Stretch: {}", counts.stretch);
    println!("  Eye rest:{}", counts.eye_rest);

    Ok(())
}
