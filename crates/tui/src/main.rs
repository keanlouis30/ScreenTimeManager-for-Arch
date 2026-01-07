use std::io;

use anyhow::Result;
use chrono::{Local, NaiveDate};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event as CEvent, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Terminal,
};
use wellness_core::{EventStore, EventStoreConfig, EventType};

struct AppState {
    day: NaiveDate,
}

fn format_counts(store: &EventStore, day: NaiveDate) -> String {
    match store.counts_for_day_local(day) {
        Ok(counts) => format!(
            "Water:   {}\nStretch: {}\nEye rest:{}",
            counts.water, counts.stretch, counts.eye_rest
        ),
        Err(e) => format!("Error loading counts: {e}"),
    }
}

fn format_events(store: &EventStore, day: NaiveDate) -> Vec<ListItem<'static>> {
    match store.events_for_day_local(day) {
        Ok(events) => events
            .into_iter()
            .map(|e| {
                let time_str = e.timestamp.with_timezone(&chrono::Local).format("%H:%M");
                let kind = match e.event_type {
                    EventType::Water => "water",
                    EventType::Stretch => "stretch",
                    EventType::EyeRest => "eye-rest",
                };
                let src = format!("{:?}", e.source);
                let line = format!("{}  {:8}  {}", time_str, kind, src);
                ListItem::new(Line::from(Span::raw(line)))
            })
            .collect(),
        Err(e) => vec![ListItem::new(Line::from(Span::raw(format!(
            "Error loading events: {e}"
        ))))],
    }
}

fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    mut app: AppState,
    store: &EventStore,
) -> Result<()> {
    loop {
        let counts_text = format_counts(store, app.day);
        let events_items = format_events(store, app.day);

        terminal.draw(|f| {
            let size = f.area();

            // Outer layout: header, main content, help line.
            let outer = Layout::default()
                .direction(Direction::Vertical)
                .margin(1)
                .constraints([
                    Constraint::Length(1),   // header
                    Constraint::Min(1),      // main
                    Constraint::Length(1),   // help
                ])
                .split(size);

            // Header
            let header = Paragraph::new(Line::from(Span::styled(
                format!("Wellness – {}", app.day),
                Style::default().add_modifier(Modifier::BOLD),
            )));
            f.render_widget(header, outer[0]);

            // Main area: Today summary on the left, Events list on the right.
            let main_chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(30), // Today
                    Constraint::Percentage(70), // Events
                ])
                .split(outer[1]);

            let counts_widget = Paragraph::new(counts_text.clone())
                .block(Block::default().borders(Borders::ALL).title("Today"));
            f.render_widget(counts_widget, main_chunks[0]);

            let events_block = Block::default().borders(Borders::ALL).title("Events");
            let events_list = List::new(events_items.clone()).block(events_block);
            f.render_widget(events_list, main_chunks[1]);

            // Help / keybindings line at the bottom.
            let help = Paragraph::new(Line::from(Span::raw(
                "←/→ change day   r reset to today   q or Esc to quit",
            )));
            f.render_widget(help, outer[2]);
        })?;

        if event::poll(std::time::Duration::from_millis(200))? {
            if let CEvent::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Left => {
                        app.day = app.day.pred_opt().unwrap_or(app.day);
                    }
                    KeyCode::Right => {
                        app.day = app.day.succ_opt().unwrap_or(app.day);
                    }
                    KeyCode::Char('r') => {
                        app.day = Local::now().date_naive();
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(())
}

fn main() -> Result<()> {
    let cfg = EventStoreConfig::default()?;
    let store = EventStore::open(&cfg)?;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let app = AppState {
        day: Local::now().date_naive(),
    };

    let res = run_app(&mut terminal, app, &store);

    disable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        eprintln!("error: {err}");
    }

    Ok(())
}
