use std::{error::Error, io, time::Instant};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
    Terminal,
};
use crate::db::Database;
use crate::crypto::CryptoManager;
use arboard::Clipboard;
use chrono::Utc;

use uuid::Uuid;

#[derive(PartialEq)]
pub enum InputMode {
    Normal,
    Editing,
    Adding,
    Deleting,
}

pub struct EditState {
    pub id: String,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
    pub active_field: usize, // 0: Title, 1: Username, 2: Password, 3: Url, 4: Notes
}

pub struct App<'a> {
    db: &'a Database,
    crypto: &'a CryptoManager,
    items: Vec<crate::models::PasswordEntry>,
    state: ListState,
    status: Option<(String, Instant)>,
    input_mode: InputMode,
    edit_state: Option<EditState>,
}

impl<'a> App<'a> {
    pub fn new(db: &'a Database, crypto: &'a CryptoManager) -> App<'a> {
        let items = db.list_entries().unwrap_or_default();
        let mut state = ListState::default();
        if !items.is_empty() {
            state.select(Some(0));
        }
        App {
            db,
            crypto,
            items,
            state,
            status: None,
            input_mode: InputMode::Normal,
            edit_state: None,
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

    pub fn refresh_list(&mut self) {
        self.items = self.db.list_entries().unwrap_or_default();
        if self.items.is_empty() {
            self.state.select(None);
        } else if let Some(selected) = self.state.selected() {
            if selected >= self.items.len() {
                self.state.select(Some(self.items.len() - 1));
            }
        } else {
            self.state.select(Some(0));
        }
    }

    pub fn enter_edit_mode(&mut self) {
        if let Some(selected) = self.state.selected() {
            if let Some(item) = self.items.get(selected) {
                 let password = self.crypto.decrypt(&item.encrypted_password).unwrap_or_default();
                 self.edit_state = Some(EditState {
                     id: item.id.clone(),
                     title: item.title.clone(),
                     username: item.username.clone(),
                     password,
                     url: item.url.clone().unwrap_or_default(),
                     notes: item.notes.clone().unwrap_or_default(),
                     active_field: 0,
                 });
                 self.input_mode = InputMode::Editing;
            }
        }
    }

    pub fn enter_add_mode(&mut self) {
        self.edit_state = Some(EditState {
            id: Uuid::new_v4().to_string(),
            title: String::new(),
            username: String::new(),
            password: String::new(),
            url: String::new(),
            notes: String::new(),
            active_field: 0,
        });
        self.input_mode = InputMode::Adding;
    }

    pub fn save_edit(&mut self) {
        if let Some(edit) = &self.edit_state {
            let encrypted_password = self.crypto.encrypt(&edit.password).unwrap_or_default();
            let entry = crate::models::PasswordEntry {
                id: edit.id.clone(),
                title: edit.title.clone(),
                username: edit.username.clone(),
                encrypted_password,
                url: Some(edit.url.clone()),
                notes: Some(edit.notes.clone()),
                created_at: Utc::now(), // Not used in update, but required
                updated_at: Utc::now(),
            };
            
            let result = match self.input_mode {
                InputMode::Adding => self.db.add_entry(&entry),
                _ => self.db.update_entry(&entry),
            };

            if let Err(e) = result {
                self.set_status(format!("Save failed: {}", e));
            } else {
                self.set_status(if self.input_mode == InputMode::Adding { "Entry added".to_string() } else { "Entry updated".to_string() });
                self.input_mode = InputMode::Normal;
                self.edit_state = None;
                self.refresh_list();
            }
        }
    }

    pub fn delete_current_entry(&mut self) {
        if let Some(selected) = self.state.selected() {
            if let Some(item) = self.items.get(selected) {
                if let Err(e) = self.db.delete_entry(&item.id) {
                    self.set_status(format!("Delete failed: {}", e));
                } else {
                    self.set_status("Entry deleted".to_string());
                    self.refresh_list();
                }
            }
        }
        self.input_mode = InputMode::Normal;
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
            match app.input_mode {
                InputMode::Normal => match key.code {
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
                    KeyCode::Char('d') => {
                        if app.state.selected().is_some() {
                             app.input_mode = InputMode::Deleting;
                        }
                    }
                    KeyCode::Char('e') => {
                        app.enter_edit_mode();
                    }
                    KeyCode::Char('a') => {
                        app.enter_add_mode();
                    }
                    _ => {}
                },
                InputMode::Deleting => match key.code {
                    KeyCode::Char('y') | KeyCode::Enter => {
                        app.delete_current_entry();
                    }
                    KeyCode::Char('n') | KeyCode::Esc => {
                        app.input_mode = InputMode::Normal;
                    }
                    _ => {}
                },
                InputMode::Editing | InputMode::Adding => {
                    // We need to clone the edit state or find a way to mutate it while calling methods on app
                    // Since save_edit borrows app mutably, we can't hold a reference to edit_state while calling it.
                    // So we handle keys that don't need app methods first.
                    
                    let mut save = false;
                    let mut cancel = false;
                    
                    if let Some(edit) = &mut app.edit_state {
                         match key.code {
                            KeyCode::Esc => cancel = true,
                            KeyCode::Enter => save = true,
                            KeyCode::Tab => {
                                edit.active_field = (edit.active_field + 1) % 5;
                            }
                            KeyCode::BackTab => {
                                if edit.active_field == 0 {
                                    edit.active_field = 4;
                                } else {
                                    edit.active_field -= 1;
                                }
                            }
                            KeyCode::Backspace | KeyCode::Delete => {
                                let target = match edit.active_field {
                                    0 => &mut edit.title,
                                    1 => &mut edit.username,
                                    2 => &mut edit.password, // Explicitly ensuring this path exists and is correct
                                    3 => &mut edit.url,
                                    4 => &mut edit.notes,
                                    _ => &mut edit.title,
                                };
                                target.pop();
                            }
                            KeyCode::Char(c) => {
                                // Handle backspace characters that might be sent as Chars
                                if c == '\x08' || c == '\x7f' {
                                    let target = match edit.active_field {
                                        0 => &mut edit.title,
                                        1 => &mut edit.username,
                                        2 => &mut edit.password,
                                        3 => &mut edit.url,
                                        4 => &mut edit.notes,
                                        _ => &mut edit.title,
                                    };
                                    target.pop();
                                } else {
                                let target = match edit.active_field {
                                    0 => &mut edit.title,
                                    1 => &mut edit.username,
                                    2 => &mut edit.password, // Explicitly ensuring this path exists and is correct
                                    3 => &mut edit.url,
                                    4 => &mut edit.notes,
                                    _ => &mut edit.title,
                                };
                                target.push(c);
                                }
                            }
                            _ => {}
                         }
                    }
                    
                    if save {
                        app.save_edit();
                    } else if cancel {
                        app.input_mode = InputMode::Normal;
                        app.edit_state = None;
                    }
                }
            }
        }
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints(
            [
                Constraint::Percentage((100 - percent_y) / 2),
                Constraint::Percentage(percent_y),
                Constraint::Percentage((100 - percent_y) / 2),
            ]
            .as_ref(),
        )
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints(
            [
                Constraint::Percentage((100 - percent_x) / 2),
                Constraint::Percentage(percent_x),
                Constraint::Percentage((100 - percent_x) / 2),
            ]
            .as_ref(),
        )
        .split(popup_layout[1])[1]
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
        .block(Block::default().borders(Borders::ALL).title("Passwords (q: quit, c: copy, d: delete, e: edit, a: add)"))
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
    
    // Popups
    if app.input_mode == InputMode::Deleting {
        let block = Block::default().title("Delete Entry?").borders(Borders::ALL);
        let area = centered_rect(60, 20, f.size());
        f.render_widget(Clear, area);
        let text = Paragraph::new("Are you sure you want to delete this entry?\n(y/Enter) Yes, (n/Esc) No")
            .block(block)
            .alignment(ratatui::layout::Alignment::Center);
        f.render_widget(text, area);
    }
    
    if let InputMode::Editing | InputMode::Adding = app.input_mode {
        if let Some(edit) = &app.edit_state {
            let area = centered_rect(80, 80, f.size());
            f.render_widget(Clear, area);
            let title = if app.input_mode == InputMode::Adding { "Add Entry" } else { "Edit Entry" };
            let block = Block::default().title(title).borders(Borders::ALL);
            f.render_widget(block, area);
            
            let inner_area = Layout::default()
                .direction(Direction::Vertical)
                .margin(1)
                .constraints([Constraint::Min(0)].as_ref())
                .split(area)[0];

            let layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3), // Title
                    Constraint::Length(3), // Username
                    Constraint::Length(3), // Password
                    Constraint::Length(3), // URL
                    Constraint::Length(3), // Notes
                    Constraint::Min(1), // Help
                ].as_ref())
                .split(inner_area);

            let create_block = |title, active| {
                Block::default()
                    .borders(Borders::ALL)
                    .title(title)
                    .style(if active { Style::default().fg(Color::Yellow) } else { Style::default() })
            };

            f.render_widget(Paragraph::new(edit.title.as_str()).block(create_block("Title", edit.active_field == 0)), layout[0]);
            f.render_widget(Paragraph::new(edit.username.as_str()).block(create_block("Username", edit.active_field == 1)), layout[1]);
            
            // For the password field, we must use the raw string to ensure it's editable and visible as is
            // The user specifically wants to be able to delete and retype it.
            let password_content = edit.password.as_str();
            f.render_widget(Paragraph::new(password_content).block(create_block("Password", edit.active_field == 2)), layout[2]);
            
            f.render_widget(Paragraph::new(edit.url.as_str()).block(create_block("URL", edit.active_field == 3)), layout[3]);
            f.render_widget(Paragraph::new(edit.notes.as_str()).block(create_block("Notes", edit.active_field == 4)), layout[4]);
            
            let debug_info = format!("Tab: Next field, Enter: Save, Esc: Cancel | Active: {} | PassLen: {}", edit.active_field, edit.password.len());
            f.render_widget(Paragraph::new(debug_info), layout[5]);
        }
    }
}
