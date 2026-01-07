use std::time::Duration;

use anyhow::Result;
use chrono::{Local, NaiveTime};
use notify_rust::Notification;
use rand::Rng;
use serde::Deserialize;
use tokio::time::sleep;
use tracing::{error, info};
use wellness_core::{EventStore, EventStoreConfig};

#[derive(Debug, Deserialize, Clone)]
struct ReminderConfig {
    enabled: bool,
    min_minutes: u64,
    max_minutes: u64,
}

#[derive(Debug, Deserialize, Clone)]
struct QuietHoursConfig {
    enabled: bool,
    /// Local time, e.g. "22:00"
    start: String,
    /// Local time, e.g. "07:00"
    end: String,
}

#[derive(Debug, Deserialize, Clone)]
struct GoalsConfig {
    water_per_day: u32,
    stretch_per_day: u32,
    eyerest_per_day: u32,
}

#[derive(Debug, Deserialize, Clone)]
struct DaemonConfig {
    #[serde(default = "default_water")] 
    water: ReminderConfig,
    #[serde(default = "default_stretch")] 
    stretch: ReminderConfig,
    #[serde(default = "default_eyerest")] 
    eyerest: ReminderConfig,
    #[serde(default = "default_quiet_hours")] 
    quiet_hours: QuietHoursConfig,
    #[serde(default = "default_goals")] 
    goals: GoalsConfig,
}

fn default_water() -> ReminderConfig {
    ReminderConfig { enabled: true, min_minutes: 45, max_minutes: 75 }
}

fn default_stretch() -> ReminderConfig {
    ReminderConfig { enabled: true, min_minutes: 60, max_minutes: 90 }
}

fn default_eyerest() -> ReminderConfig {
    ReminderConfig { enabled: true, min_minutes: 20, max_minutes: 30 }
}

fn default_quiet_hours() -> QuietHoursConfig {
    QuietHoursConfig { enabled: true, start: "22:00".into(), end: "07:00".into() }
}

fn default_goals() -> GoalsConfig {
    GoalsConfig { water_per_day: 12, stretch_per_day: 8, eyerest_per_day: 20 }
}

fn load_config() -> DaemonConfig {
    let config_path = dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("wellnessd/config.toml");

    if let Ok(contents) = std::fs::read_to_string(&config_path) {
        match toml::from_str::<DaemonConfig>(&contents) {
            Ok(cfg) => cfg,
            Err(err) => {
                eprintln!("Failed to parse config ({}), using defaults", err);
                DaemonConfig {
                    water: default_water(),
                    stretch: default_stretch(),
                    eyerest: default_eyerest(),
                    quiet_hours: default_quiet_hours(),
                    goals: default_goals(),
                }
            }
        }
    } else {
        DaemonConfig {
            water: default_water(),
            stretch: default_stretch(),
            eyerest: default_eyerest(),
            quiet_hours: default_quiet_hours(),
            goals: default_goals(),
        }
    }
}

fn parse_time(hm: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(hm, "%H:%M").ok()
}

fn is_quiet_now(cfg: &QuietHoursConfig) -> bool {
    if !cfg.enabled {
        return false;
    }
    let now = Local::now().time();
    let start = match parse_time(&cfg.start) { Some(t) => t, None => return false };
    let end = match parse_time(&cfg.end) { Some(t) => t, None => return false };

    if start < end {
        // e.g. 22:00–23:00
        now >= start && now < end
    } else {
        // wraps over midnight, e.g. 22:00–07:00
        now >= start || now < end
    }
}

async fn reminder_loop(
    label: &'static str,
    body: &'static str,
    cfg: ReminderConfig,
    quiet: QuietHoursConfig,
) {
    loop {
        if !cfg.enabled {
            sleep(Duration::from_secs(60)).await;
            continue;
        }

        let mins = {
            let mut rng = rand::thread_rng();
            rng.gen_range(cfg.min_minutes..=cfg.max_minutes)
        };

        sleep(Duration::from_secs(mins * 60)).await;

        if is_quiet_now(&quiet) {
            continue;
        }

        info!(kind = label, mins = mins, "showing reminder");

        let _ = Notification::new()
            .summary(label)
            .body(body)
            .icon("dialog-information")
            .show();
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let cfg = load_config();
    info!("starting wellnessd");

    // Open DB so it exists for CLI/TUI/OSD; daemon itself does not log actions yet.
    if let Ok(store_cfg) = EventStoreConfig::default() {
        match EventStore::open(&store_cfg) {
            Ok(_) => info!("event store initialized"),
            Err(e) => error!("failed to initialize event store: {e}"),
        }
    }

    let quiet = cfg.quiet_hours.clone();

    let mut tasks = Vec::new();

    if cfg.water.enabled {
        let q = quiet.clone();
        let c = cfg.water.clone();
        tasks.push(tokio::spawn(async move {
            reminder_loop("Water reminder", "Take a sip of water.", c, q).await;
        }));
    }

    if cfg.stretch.enabled {
        let q = quiet.clone();
        let c = cfg.stretch.clone();
        tasks.push(tokio::spawn(async move {
            reminder_loop("Stretch reminder", "Stand up and stretch for a minute.", c, q).await;
        }));
    }

    if cfg.eyerest.enabled {
        let q = quiet.clone();
        let c = cfg.eyerest.clone();
        tasks.push(tokio::spawn(async move {
            reminder_loop("Eye rest reminder", "Look away from the screen for 20 seconds.", c, q).await;
        }));
    }

    for t in tasks {
        let _ = t.await;
    }

    Ok(())
}
