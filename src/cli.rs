use clap::{Parser, Subcommand, Args};

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
#[command(disable_version_flag = true)] // Disable default -V
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Print version information
    #[arg(short = 'v', long = "version", action = clap::ArgAction::Version)]
    pub version_flag: Option<bool>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Add a new password entry
    Add(AddArgs),
    /// List all password entries
    List,
    /// Search for password entries
    Search(SearchArgs),
    /// Get a password entry (show password)
    Get(GetArgs),
    /// Edit a password entry
    Edit(EditArgs),
    /// Delete a password entry
    Delete(DeleteArgs),
    /// Generate a random password
    Generate(GenerateArgs),
    /// Generate a secret key
    GenerateKey(GenerateKeyArgs),
    /// Enter TUI mode
    Tui,
    /// Initialize the database (set master password)
    Init,
    /// Change master password (requires old password)
    ChangePassword,
    /// Reset master password (requires root/sudo, data loss warning if no old password known)
    ResetPassword,
}

#[derive(Args)]
pub struct AddArgs {
    /// Title of the entry
    #[arg(short, long)]
    pub title: String,
    /// Username for the entry
    #[arg(short, long)]
    pub username: String,
    /// Password (if not provided, will prompt or generate)
    #[arg(short, long)]
    pub password: Option<String>,
    /// Generate a password automatically
    #[arg(short, long)]
    pub generate: bool,
    /// URL
    #[arg(long)]
    pub url: Option<String>,
    /// Notes
    #[arg(long)]
    pub notes: Option<String>,
}

#[derive(Args)]
pub struct SearchArgs {
    /// Query string
    pub query: String,
}

#[derive(Args)]
pub struct GetArgs {
    /// ID or Title of the entry (if ambiguous, ID is preferred or it lists matches)
    pub query: String,
    /// Copy password to clipboard
    #[arg(short, long)]
    pub copy: bool,
}

#[derive(Args)]
pub struct EditArgs {
    /// ID of the entry to edit
    pub id: String,
    #[arg(short, long)]
    pub title: Option<String>,
    #[arg(short, long)]
    pub username: Option<String>,
    #[arg(short, long)]
    pub password: Option<String>,
    #[arg(long)]
    pub url: Option<String>,
    #[arg(long)]
    pub notes: Option<String>,
}

#[derive(Args)]
pub struct DeleteArgs {
    /// ID of the entry to delete
    pub id: String,
}

#[derive(Args)]
pub struct GenerateArgs {
    /// Length of the password
    #[arg(short, long, default_value_t = 16)]
    pub length: usize,
    /// Include symbols
    #[arg(short, long, default_value_t = true)]
    pub symbols: bool,
    /// Copy generated password to clipboard
    #[arg(short, long)]
    pub copy: bool,
}

#[derive(Args)]
pub struct GenerateKeyArgs {
    /// Length of the key in bytes
    #[arg(short, long, default_value_t = 32)]
    pub length: usize,
    /// Copy generated key to clipboard
    #[arg(short, long)]
    pub copy: bool,
}
