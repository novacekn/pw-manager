use rusqlite::{params, Connection, Result, OptionalExtension};
use std::path::Path;
use crate::models::PasswordEntry;
use chrono::{DateTime, Utc};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        let conn = Connection::open(path)?;
        Self::init(&conn)?;
        Ok(Self { conn })
    }

    fn init(conn: &Connection) -> Result<()> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS metadata (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS passwords (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                username TEXT NOT NULL,
                encrypted_password TEXT NOT NULL,
                url TEXT,
                notes TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
            [],
        )?;
        Ok(())
    }

    pub fn get_salt(&self) -> Result<Option<Vec<u8>>> {
        let mut stmt = self.conn.prepare("SELECT value FROM metadata WHERE key = 'salt'")?;
        let mut rows = stmt.query([])?;
        
        if let Some(row) = rows.next()? {
            let encoded: String = row.get(0)?;
            let decoded = BASE64.decode(encoded).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
            Ok(Some(decoded))
        } else {
            Ok(None)
        }
    }

    pub fn save_salt(&self, salt: &[u8]) -> Result<()> {
        let encoded = BASE64.encode(salt);
        self.conn.execute(
            "INSERT OR REPLACE INTO metadata (key, value) VALUES ('salt', ?1)",
            params![encoded],
        )?;
        Ok(())
    }

    pub fn get_validation_token(&self) -> Result<Option<String>> {
        self.conn.query_row(
            "SELECT value FROM metadata WHERE key = 'validation'",
            [],
            |row| row.get(0),
        ).optional()
    }

    pub fn save_validation_token(&self, token: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO metadata (key, value) VALUES ('validation', ?1)",
            params![token],
        )?;
        Ok(())
    }

    pub fn add_entry(&self, entry: &PasswordEntry) -> Result<()> {
        self.conn.execute(
            "INSERT INTO passwords (id, title, username, encrypted_password, url, notes, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                entry.id,
                entry.title,
                entry.username,
                entry.encrypted_password,
                entry.url,
                entry.notes,
                entry.created_at.to_rfc3339(),
                entry.updated_at.to_rfc3339()
            ],
        )?;
        Ok(())
    }

    pub fn update_entry(&self, entry: &PasswordEntry) -> Result<()> {
        self.conn.execute(
            "UPDATE passwords SET title = ?1, username = ?2, encrypted_password = ?3, url = ?4, notes = ?5, updated_at = ?6
             WHERE id = ?7",
            params![
                entry.title,
                entry.username,
                entry.encrypted_password,
                entry.url,
                entry.notes,
                entry.updated_at.to_rfc3339(),
                entry.id
            ],
        )?;
        Ok(())
    }

    pub fn delete_all_entries(&self) -> Result<()> {
        self.conn.execute("DELETE FROM passwords", [])?;
        Ok(())
    }

    pub fn delete_entry(&self, id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM passwords WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    pub fn get_entry(&self, id: &str) -> Result<Option<PasswordEntry>> {
        let mut stmt = self.conn.prepare("SELECT id, title, username, encrypted_password, url, notes, created_at, updated_at FROM passwords WHERE id = ?1")?;
        let mut rows = stmt.query(params![id])?;

        if let Some(row) = rows.next()? {
            Ok(Some(Self::row_to_entry(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn list_entries(&self) -> Result<Vec<PasswordEntry>> {
        let mut stmt = self.conn.prepare("SELECT id, title, username, encrypted_password, url, notes, created_at, updated_at FROM passwords")?;
        let rows = stmt.query_map([], |row| Self::row_to_entry(row))?;

        let mut entries = Vec::new();
        for entry in rows {
            entries.push(entry?);
        }
        Ok(entries)
    }
    
    pub fn search_entries(&self, query: &str) -> Result<Vec<PasswordEntry>> {
        let pattern = format!("%{}%", query);
        let mut stmt = self.conn.prepare(
            "SELECT id, title, username, encrypted_password, url, notes, created_at, updated_at 
             FROM passwords 
             WHERE title LIKE ?1 OR username LIKE ?1 OR url LIKE ?1 OR notes LIKE ?1"
        )?;
        let rows = stmt.query_map(params![pattern], |row| Self::row_to_entry(row))?;

        let mut entries = Vec::new();
        for entry in rows {
            entries.push(entry?);
        }
        Ok(entries)
    }

    fn row_to_entry(row: &rusqlite::Row) -> Result<PasswordEntry> {
        let created_at_str: String = row.get(6)?;
        let updated_at_str: String = row.get(7)?;
        
        Ok(PasswordEntry {
            id: row.get(0)?,
            title: row.get(1)?,
            username: row.get(2)?,
            encrypted_password: row.get(3)?,
            url: row.get(4)?,
            notes: row.get(5)?,
            created_at: DateTime::parse_from_rfc3339(&created_at_str).unwrap().with_timezone(&Utc),
            updated_at: DateTime::parse_from_rfc3339(&updated_at_str).unwrap().with_timezone(&Utc),
        })
    }
}

