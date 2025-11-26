use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use directories::ProjectDirs;
use std::fs;
use std::io::Write;

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub db_path: PathBuf,
    pub key_derivation_memory_cost: u32,
    pub key_derivation_time_cost: u32,
}

impl Default for Config {
    fn default() -> Self {
        let proj_dirs = ProjectDirs::from("com", "pw_manager", "pw_manager").expect("Could not determine config directory");
        let data_dir = proj_dirs.data_dir();
        let db_path = data_dir.join("passwords.db");
        
        Self {
            db_path,
            key_derivation_memory_cost: 19456, // Argon2 default-ish
            key_derivation_time_cost: 2,
        }
    }
}

pub fn load_config() -> Result<Config, Box<dyn std::error::Error>> {
    let proj_dirs = ProjectDirs::from("com", "pw_manager", "pw_manager").ok_or("Could not determine config directory")?;
    let config_dir = proj_dirs.config_dir();
    let config_path = config_dir.join("pw_manager.conf");

    if !config_path.exists() {
        let config = Config::default();
        save_config(&config)?;
        return Ok(config);
    }

    let contents = fs::read_to_string(config_path)?;
    let config: Config = toml::from_str(&contents)?;
    
    // Ensure data directory exists for default db path
    if let Some(parent) = config.db_path.parent() {
        fs::create_dir_all(parent)?;
    }

    Ok(config)
}

pub fn save_config(config: &Config) -> Result<(), Box<dyn std::error::Error>> {
    let proj_dirs = ProjectDirs::from("com", "pw_manager", "pw_manager").ok_or("Could not determine config directory")?;
    let config_dir = proj_dirs.config_dir();
    fs::create_dir_all(config_dir)?;
    
    let config_path = config_dir.join("pw_manager.conf");
    let contents = toml::to_string_pretty(config)?;
    let mut file = fs::File::create(config_path)?;
    file.write_all(contents.as_bytes())?;
    
    Ok(())
}

