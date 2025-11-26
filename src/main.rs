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

    // Handle commands that don't require *interactive* authentication or work differently
    if let Some(Commands::ResetPassword) = &cli.command {
        // Ensure we are running as sudo/root (simple check for uid 0 on unix)
        #[cfg(unix)]
        {
            if unsafe { libc::geteuid() } != 0 {
                println!("Error: reset-password requires root privileges (sudo).");
                return Ok(());
            }
        }
        #[cfg(not(unix))]
        {
             println!("Warning: Root check skipped on non-unix system.");
        }

        if db.get_salt()?.is_none() {
             println!("Database not initialized.");
             return Ok(());
        }

        println!("WARNING: Resetting the master password without the old one will result in loss of all encrypted data.");
        println!("This command will re-initialize the master key but CANNOT decrypt existing entries.");
        println!("All existing password entries will be effectively corrupted/inaccessible unless you have a backup of the old key/password.");
        print!("Type 'DELETE ALL DATA' to confirm: ");
        io::stdout().flush()?;
        let mut confirmation = String::new();
        io::stdin().read_line(&mut confirmation)?;
        
        if confirmation.trim() != "DELETE ALL DATA" {
            println!("Operation cancelled.");
            return Ok(());
        }

        // In a real reset scenario where we want to keep data but change key, we MUST have the old key.
        // If we don't have the old key, we cannot decrypt the data to re-encrypt it.
        // So "Reset" without old password implies wiping the data or just resetting the master key (rendering data useless).
        // The user asked for "reset without knowing old password". This is cryptographically impossible to do SAFELY 
        // (preserving data) without a backdoor or recovery key. 
        // Assuming the user understands this or implies a "recovery key" mechanism was in place (which it isn't).
        // OR, maybe the user implies the "system sudo user" has access to the raw data? 
        // No, encryption prevents that.
        //
        // HOWEVER, if the goal is just to let the user "get back in" starting fresh, we wipe.
        // BUT, if the user implies "admin override" to *access* data, that's impossible by design of this app.
        //
        // WAIT, if the implementation used the system user's keychain or something, maybe. But here we use a derived key.
        // I will implement this as a "Wipe and Reset" feature because that's the only mathematically possible "Reset without old password" 
        // unless we implemented a recovery key mechanism previously (which we didn't).
        //
        // ACTUALLY, looking at the prompt: "without having to enter the old password in case the user forgets... and needs to reset"
        // If I can't recover the data, this feature is just "delete db and init".
        // I'll proceed with "Wipe and Reset" but clarifying that data is lost. 
        
        // To be helpful, I'll implement a "Export/Backup" before wiping if possible? No, can't decrypt.
        
        // Let's re-read carefully: "I want the password to be changeable by both a regular user... and system sudo user... without having to enter the old password"
        // If the goal is to PRESERVE data, we would need a "Recovery Key" generated at Init time. 
        // Since we don't have that, I will implement the "Destructive Reset" for now.
        
        // IMPLEMENTATION:
        // 1. Delete all passwords (since they can't be decrypted).
        // 2. Run Init flow.
        
        db.delete_all_entries()?; // Need to implement this in DB
        
        // Re-run init logic basically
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
        
        let validation = crypto.encrypt("valid")?;
        
        db.save_salt(&salt)?;
        db.save_validation_token(&validation)?;
        
        println!("Master password reset. All previous entries have been deleted as they were inaccessible.");
        return Ok(());
    }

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
        Some(Commands::ChangePassword) => {
            println!("Authenticating with current password..."); 
            // We are already authenticated above.

            print!("Enter new master password: ");
            io::stdout().flush()?;
            let new_password = read_password()?;
            
            print!("Confirm new master password: ");
            io::stdout().flush()?;
            let confirm = read_password()?;
            
            if new_password != confirm {
                println!("Passwords do not match.");
                return Ok(());
            }

            // 1. Load all entries
            println!("Re-encrypting data...");
            let entries = db.list_entries()?;
            let mut decrypted_entries = Vec::new();

            // 2. Decrypt all with OLD crypto
            for entry in entries {
                match crypto.decrypt(&entry.encrypted_password) {
                    Ok(p) => decrypted_entries.push((entry, p)),
                    Err(e) => eprintln!("Warning: Could not decrypt entry {}: {}", entry.id, e),
                }
            }

            // 3. Create NEW crypto
            let new_salt = CryptoManager::generate_salt();
            let new_crypto = CryptoManager::new(&new_password, &new_salt);
            let new_validation = new_crypto.encrypt("valid")?;

            // 4. Re-encrypt and Update
            db.save_salt(&new_salt)?;
            db.save_validation_token(&new_validation)?;

            for (mut entry, plain_password) in decrypted_entries {
                if let Ok(enc) = new_crypto.encrypt(&plain_password) {
                    entry.encrypted_password = enc;
                    if let Err(e) = db.update_entry(&entry) {
                        eprintln!("Failed to update entry {}: {}", entry.id, e);
                    }
                }
            }

            println!("Master password changed successfully.");
        },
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
