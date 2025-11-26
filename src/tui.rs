use std::{error::Error, io, time::Instant};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Terminal,
};
use crate::db::Database;
use crate::crypto::CryptoManager;
use arboard::Clipboard;

pub struct App<'a> {
    crypto: &'a CryptoManager,
    items: Vec<crate::models::PasswordEntry>,
    state: ListState,
    status: Option<(String, Instant)>,
}

impl<'a> App<'a> {
    pub fn new(db: &'a Database, crypto: &'a CryptoManager) -> App<'a> {
        let items = db.list_entries().unwrap_or_default();
        let mut state = ListState::default();
        if !items.is_empty() {
            state.select(Some(0));
        }
        App {
            crypto,
            items,
            state,
            status: None,
        }
    }

    pub fn next(&mut self) {
        if self.items.is_empty() {
            return;
        }
        let i = match self.state.selected() {
            Some(i) => {
                if i >= self.items.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn previous(&mut self) {
        if self.items.is_empty() {
            return;
        }
        let i = match self.state.selected() {
            Some(i) => {
                if i == 0 {
                    self.items.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn set_status(&mut self, msg: String) {
        self.status = Some((msg, Instant::now()));
    }
}

pub fn run_tui(db: &Database, crypto: &CryptoManager) -> Result<(), Box<dyn Error>> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app
    let app = App::new(db, crypto);

    // Run loop
    let res = run_app(&mut terminal, app);

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{:?}", err)
    }

    Ok(())
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>, mut app: App) -> io::Result<()> {
    loop {
        terminal.draw(|f| ui(f, &mut app))?;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('q') => return Ok(()),
                KeyCode::Down => app.next(),
                KeyCode::Up => app.previous(),
                KeyCode::Char('c') => {
                     if let Some(selected) = app.state.selected() {
                        if let Some(item) = app.items.get(selected) {
                            if let Ok(decrypted) = app.crypto.decrypt(&item.encrypted_password) {
                                 match Clipboard::new() {
                                     Ok(mut clipboard) => {
                                         if let Err(_) = clipboard.set_text(decrypted) {
                                             app.set_status("Failed to copy".to_string());
                                         } else {
                                             app.set_status("Password copied!".to_string());
                                         }
                                     },
                                     Err(_) => app.set_status("Clipboard init failed".to_string()),
                                 }
                            } else {
                                app.set_status("Decryption failed".to_string());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn ui(f: &mut ratatui::Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)].as_ref())
        .split(f.size());

    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)].as_ref())
        .split(chunks[0]);

    // List
    let items: Vec<ListItem> = app
        .items
        .iter()
        .map(|i| {
            let lines = vec![Line::from(Span::raw(&i.title))];
            ListItem::new(lines).style(Style::default().fg(Color::White))
        })
        .collect();

    let items = List::new(items)
        .block(Block::default().borders(Borders::ALL).title("Passwords (q: quit, c: copy password)"))
        .highlight_style(Style::default().add_modifier(Modifier::BOLD).bg(Color::DarkGray))
        .highlight_symbol(">> ");

    f.render_stateful_widget(items, main_chunks[0], &mut app.state);

    // Details
    if let Some(selected) = app.state.selected() {
        if let Some(item) = app.items.get(selected) {
             
             let decrypted_password = app.crypto.decrypt(&item.encrypted_password).unwrap_or_else(|_| "Error decrypting".to_string());
             
             let text = vec![
                 Line::from(vec![Span::styled("Title: ", Style::default().add_modifier(Modifier::BOLD)), Span::raw(&item.title)]),
                 Line::from(vec![Span::styled("Username: ", Style::default().add_modifier(Modifier::BOLD)), Span::raw(&item.username)]),
                 Line::from(vec![Span::styled("Password: ", Style::default().add_modifier(Modifier::BOLD)), Span::raw(decrypted_password)]),
                 Line::from(vec![Span::styled("URL: ", Style::default().add_modifier(Modifier::BOLD)), Span::raw(item.url.clone().unwrap_or_default())]),
                 Line::from(vec![Span::styled("Notes: ", Style::default().add_modifier(Modifier::BOLD)), Span::raw(item.notes.clone().unwrap_or_default())]),
                 Line::from(vec![Span::styled("ID: ", Style::default().add_modifier(Modifier::BOLD)), Span::raw(&item.id)]),
             ];
             
             let paragraph = Paragraph::new(text)
                .block(Block::default().borders(Borders::ALL).title("Details"))
                .wrap(ratatui::widgets::Wrap { trim: true });
             f.render_widget(paragraph, main_chunks[1]);
        }
    }

    // Status Bar
    if let Some((msg, time)) = &app.status {
        if time.elapsed().as_secs() < 3 {
             let status_bar = Paragraph::new(Span::styled(msg, Style::default().bg(Color::Blue).fg(Color::White)))
                .block(Block::default().borders(Borders::NONE));
             f.render_widget(status_bar, chunks[1]);
        }
    }
}
