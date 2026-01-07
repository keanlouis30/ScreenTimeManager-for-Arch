# OSDScreenTimeManager / wellnessd

A Wayland-friendly wellness and screen-time helper. It logs explicit wellness actions (water, stretch, eye rest) and will eventually provide proactive reminders, a TUI dashboard, and optional OSD popups.

Right now, the main usable piece is the **CLI logger** (`wellnessctl`) backed by a local SQLite event store.

## Prerequisites

- Rust toolchain installed via `rustup` (stable is recommended).

From the repo root:

```bash
cargo build
```

This will build all workspace crates including the CLI.

## Event storage

Events are stored in a SQLite database under your user data directory, for example:

- `~/.local/share/wellnessd/events.db`

This is managed internally by the `wellness-core` crate; you usually don’t need to touch it directly.

## CLI: `wellnessctl`

The CLI is the primary way to log wellness actions and inspect simple stats.

Run via Cargo from the repo root:

```bash
cargo run -p wellnessctl -- <command> [flags]
```

### Log events

Log a single glass of water:

```bash
cargo run -p wellnessctl -- log water
```

Log a stretch/stand:

```bash
cargo run -p wellnessctl -- log stretch
```

Log an eye-rest break:

```bash
cargo run -p wellnessctl -- log eye-rest
```

Batch-log multiple events in one go (e.g. 3 glasses of water):

```bash
cargo run -p wellnessctl -- log water --count 3
```

Retroactive logging with an explicit timestamp (ISO8601; offset or UTC):

```bash
cargo run -p wellnessctl -- log water --timestamp "2026-01-06T15:20:10+02:00"
```

When you log an event, the CLI prints your progress against a default daily goal for that type, e.g.:

```text
✅ Water logged (5 / 12)
```

Default daily goals (subject to change later):

- Water: **12** per day
- Stretch: **8** per day
- Eye rest: **20** per day

These are hard-coded for now and will become configurable once the daemon + config layer is in place.

### View daily stats

Show stats for **today** (local time):

```bash
cargo run -p wellnessctl -- stats
```

Show stats for a specific day:

```bash
cargo run -p wellnessctl -- stats --day 2026-01-07
```

Output looks like:

```text
Stats for 2026-01-07:
  Water:   5
  Stretch: 2
  Eye rest:3
```

### Hyprland keybindings (planned)

Once you install binaries system-wide (future step), you can bind quick logging to key combinations in Hyprland, e.g.:

```ini
bind = $mod+Shift+W, exec, wellnessctl log water
bind = $mod+Shift+S, exec, wellnessctl log stretch
```

For now, during development, it’s easiest to keep using `cargo run -p wellnessctl -- ...` directly.

If you prefer to run the built binary directly instead of through Cargo:

```bash
# build in debug mode
cargo build -p wellnessctl

# run the binary
./target/debug/wellnessctl -- help
./target/debug/wellnessctl log water
```

For a smaller, optimized binary:

```bash
cargo build -p wellnessctl --release
./target/release/wellnessctl --help
```

You can then add `./target/release` to your `PATH` or copy/symlink `wellnessctl` into `~/.local/bin`.

## Configuration (future)

Planned configuration will live in a file like:

- `~/.config/wellnessd/config.toml`

Examples of options that will be supported:

```toml
[water]
enabled = true
min_minutes = 45
max_minutes = 75

[stretch]
enabled = true
min_minutes = 60
max_minutes = 90

eyerest.enabled = true
[eyerest]
min_minutes = 20
max_minutes = 30

[quiet_hours]
enabled = true
start = "22:00"    # no reminders after 22:00
end   = "07:00"    # reminders resume at 07:00

[goals]
water_per_day   = 12
stretch_per_day = 8
eyerest_per_day = 20
```

> Note: this file format is not wired up yet; it’s documented here as the target design for when `wellnessd` is implemented.

## Daemon and TUI (planned)

Planned components that are not fully wired up yet:

- `wellnessd`: background daemon that:
  - Reads config (or falls back to sensible defaults).
  - Schedules randomized reminders for water/stretch/eye rest.
  - Respects quiet hours.
  - Sends desktop notifications as gentle nudges.
  - Later: spawns or talks to an OSD process for clickable confirmations.

- `wellnesstui`: full-screen TUI dashboard (ratatui) that will:
  - Show today’s stats vs. goals.
  - Show a scrollable event log (timeline).
  - Allow switching days (yesterday, last week, etc.).
  - Later: support retroactive logging and corrections.

As these pieces are implemented, this README will be updated with:

- How to run the daemon (directly or as a user service).
- TUI usage and keybindings.
- Optional OSD behavior and configuration.

## Workspace notes

This repo is a Cargo workspace with multiple crates under `crates/`:

- `crates/core`   → `wellness-core` (event model + SQLite store)
- `crates/cli`    → `wellnessctl` (CLI logger and stats)
- `crates/daemon` → `wellnessd` (daemon, planned)
- `crates/tui`    → `wellnesstui` (TUI dashboard, planned)

Building the workspace:

```bash
cargo build
```

Running just the CLI:

```bash
cargo run -p wellnessctl -- --help
```

This prints the full list of available commands and flags.

## Roadmap (high level)

Rough implementation phases for this project:

1. **Core + CLI (current):**
   - `wellness-core` event model and SQLite store.
   - `wellnessctl log` and `wellnessctl stats` working.

2. **Daemon:**
   - Implement `wellnessd` with randomized reminders and quiet hours.
   - Use desktop notifications as the initial reminder channel.

3. **TUI dashboard:**
   - Implement `wellnesstui` with today’s stats + event history.
   - Add basic navigation and, later, retroactive edit/logging.

4. **OSD client:**
   - Add a dedicated Wayland/layer-shell OSD helper for centered popups.
   - Support clickable confirmations for actions like “water logged”.

5. **Supabase sync (optional):**
   - Mirror local events to a remote Postgres/Supabase database for backup and analytics.

You can treat this README as the living reference for how to build and use the tool as more pieces come online.
