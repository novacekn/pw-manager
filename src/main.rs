mod config;
mod crypto;
mod db;
mod cli;
mod tui;
mod models;

use clap::Parser;
use cli::{Cli, Commands};
use config::load_config;
use db::Database;
use crypto::{CryptoManager, generate_password, generate_secret_key};
use std::io::{self, Write};
use rpassword::read_password;
use models::PasswordEntry;
use chrono::Utc;
use uuid::Uuid;
use arboard::Clipboard;

fn copy_to_clipboard(text: &str) {
    match Clipboard::new() {
        Ok(mut clipboard) => {
             if let Err(e) = clipboard.set_text(text) {
                 eprintln!("Failed to copy to clipboard: {}", e);
             } else {
                 println!("Copied to clipboard!");
             }
        },
        Err(e) => eprintln!("Failed to initialize clipboard: {}", e),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = load_config()?;
    let cli = Cli::parse();

    // Handle commands that don't require authentication
    match &cli.command {
        Some(Commands::Generate(args)) => {
            let password = generate_password(args.length, args.symbols);
            println!("{}", password);
            if args.copy {
                copy_to_clipboard(&password);
            }
            return Ok(());
        }
        Some(Commands::GenerateKey(args)) => {
            let key = generate_secret_key(args.length);
            println!("{}", key);
            if args.copy {
                copy_to_clipboard(&key);
            }
            return Ok(());
        }
        _ => {}
    }

    let db = Database::new(&config.db_path)?;

    // Handle Init separately
    if let Some(Commands::Init) = &cli.command {
        if db.get_salt()?.is_some() {
            println!("Database already initialized.");
            return Ok(());
        }

        print!("Enter new master password: ");
        io::stdout().flush()?;
        let password = read_password()?;
        
        print!("Confirm master password: ");
        io::stdout().flush()?;
        let confirm = read_password()?;
        
        if password != confirm {
            println!("Passwords do not match.");
            return Ok(());
        }

        let salt = CryptoManager::generate_salt();
        let crypto = CryptoManager::new(&password, &salt);
        
        // Encrypt a validation token
        let validation = crypto.encrypt("valid")?;
        
        db.save_salt(&salt)?;
        db.save_validation_token(&validation)?;
        
        println!("Initialization complete. Database created at {:?}", config.db_path);
        return Ok(());
    }

    // Authentication for other commands
    let salt = match db.get_salt()? {
        Some(s) => s,
        None => {
            println!("Database not initialized. Run `init` command first.");
            return Ok(());
        }
    };

    print!("Enter master password: ");
    io::stdout().flush()?;
    let password = read_password()?;
    
    let crypto = CryptoManager::new(&password, &salt);
    
    // Verify password
    let validation_token = db.get_validation_token()?.ok_or("Database corrupted: missing validation token")?;
    if let Err(_) = crypto.decrypt(&validation_token) {
         println!("Invalid master password.");
         return Ok(());
    }

    match &cli.command {
        Some(Commands::Add(args)) => {
            let entry_password = if let Some(p) = &args.password {
                p.clone()
            } else if args.generate {
                generate_password(16, true)
            } else {
                print!("Enter password for entry: ");
                io::stdout().flush()?;
                read_password()?
            };

            let encrypted_password = crypto.encrypt(&entry_password)?;

            let entry = PasswordEntry {
                id: Uuid::new_v4().to_string(),
                title: args.title.clone(),
                username: args.username.clone(),
                encrypted_password,
                url: args.url.clone(),
                notes: args.notes.clone(),
                created_at: Utc::now(),
                updated_at: Utc::now(),
            };
            
            db.add_entry(&entry)?;
            println!("Entry added successfully.");
        },
        Some(Commands::List) => {
            let entries = db.list_entries()?;
            println!("{:<36} | {:<20} | {:<20}", "ID", "Title", "Username");
            println!("{}", "-".repeat(80));
            for entry in entries {
                println!("{:<36} | {:<20} | {:<20}", entry.id, entry.title, entry.username);
            }
        },
        Some(Commands::Search(args)) => {
            let entries = db.search_entries(&args.query)?;
            println!("Found {} matches:", entries.len());
            for entry in entries {
                println!("{:<36} | {:<20} | {:<20}", entry.id, entry.title, entry.username);
            }
        },
        Some(Commands::Get(args)) => {
            // Try to find by ID first, then search by title
            let entry = if let Ok(Some(e)) = db.get_entry(&args.query) {
                 Some(e)
            } else {
                // Search
                let matches = db.search_entries(&args.query)?;
                if matches.len() == 1 {
                    Some(matches[0].clone())
                } else if matches.is_empty() {
                    None
                } else {
                    println!("Ambiguous query. Found multiple matches:");
                    for e in matches {
                        println!("{} ({})", e.title, e.id);
                    }
                    return Ok(());
                }
            };

            if let Some(entry) = entry {
                let decrypted = crypto.decrypt(&entry.encrypted_password)?;
                println!("Title: {}", entry.title);
                println!("Username: {}", entry.username);
                println!("Password: {}", decrypted);
                if let Some(url) = &entry.url { println!("URL: {}", url); }
                if let Some(notes) = &entry.notes { println!("Notes: {}", notes); }
                
                if args.copy {
                    copy_to_clipboard(&decrypted);
                }
            } else {
                println!("Entry not found.");
            }
        },
        Some(Commands::Delete(args)) => {
            db.delete_entry(&args.id)?;
            println!("Entry deleted.");
        },
        Some(Commands::Edit(args)) => {
            if let Some(mut entry) = db.get_entry(&args.id)? {
                if let Some(t) = &args.title { entry.title = t.clone(); }
                if let Some(u) = &args.username { entry.username = u.clone(); }
                if let Some(p) = &args.password { 
                    entry.encrypted_password = crypto.encrypt(p)?; 
                }
                if let Some(url) = &args.url { entry.url = Some(url.clone()); }
                if let Some(notes) = &args.notes { entry.notes = Some(notes.clone()); }
                
                entry.updated_at = Utc::now();
                db.update_entry(&entry)?;
                println!("Entry updated.");
            } else {
                println!("Entry not found.");
            }
        },
        Some(Commands::Tui) => {
            tui::run_tui(&db, &crypto)?;
        },
        _ => {}
    }

    Ok(())
}
