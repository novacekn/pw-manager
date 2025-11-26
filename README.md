# PW Manager

A secure CLI password manager written in Rust.

## Features

- **Secure Storage**: Uses AES-256-GCM encryption for passwords and Argon2id for key derivation.
- **SQLite Backend**: Stores data in a local SQLite database.
- **CLI Interface**: Add, list, edit, delete, and search passwords.
- **TUI Mode**: Interactive terminal user interface for browsing, editing, and managing passwords.
- **Clipboard Support**: Copy passwords and keys directly to clipboard.
- **Password Generation**: Generate strong random passwords.
- **Secret Key Generation**: Generate random secret keys.
- **Password Management**: Change master password securely, or reset it (with data loss) if forgotten.
- **Configuration**: Configurable via `~/.config/pw_manager/pw_manager.conf`.

## Installation

### Automated Installation (Unix-like)

You can install the binary as `pwm` to `/usr/local/bin` using the provided script:

```bash
cd pw_manager
chmod +x install.sh
./install.sh
```

### Manual Installation

1. Ensure you have Rust installed.
2. Clone the repository.
3. Build the project:
   ```bash
   cargo build --release
   ```
4. Move the binary to your path:
   ```bash
   sudo cp target/release/pw_manager /usr/local/bin/pwm
   ```

## Usage

Once installed as `pwm`, you can run commands directly.

### General

- **Help**:
  ```bash
  pwm -h
  # or
  pwm --help
  ```
- **Version**:
  ```bash
  pwm -v
  # or
  pwm --version
  ```

### Initialization

First, initialize the database and set your master password:

```bash
pwm init
```

### Commands

- **Add a password**:
  ```bash
  pwm add --title "Google" --username "me@gmail.com" --generate
  ```

- **List passwords**:
  ```bash
  pwm list
  ```

- **Search passwords**:
  ```bash
  pwm search "Google"
  ```

- **Get a password**:
  Display decrypted password:
  ```bash
  pwm get "Google"
  ```
  Copy directly to clipboard:
  ```bash
  pwm get "Google" --copy
  ```

- **Edit a password**:
  ```bash
  pwm edit <ID> --username "new_user"
  ```

- **Delete a password**:
  ```bash
  pwm delete <ID>
  ```

- **Change Master Password**:
  Safely change your master password (requires old password):
  ```bash
  pwm change-password
  ```

- **Reset Master Password**:
  **WARNING**: Wipes all data. Use this if you forgot your master password. Requires root/sudo privileges.
  ```bash
  sudo pwm reset-password
  ```

- **Generate a password** (no storage):
  Print to screen:
  ```bash
  pwm generate --length 20
  ```
  Copy to clipboard:
  ```bash
  pwm generate --length 20 --copy
  ```

- **Generate a secret key**:
  Generate a random hex key:
  ```bash
  pwm generate-key --length 64
  ```
  Copy to clipboard:
  ```bash
  pwm generate-key --length 64 --copy
  ```

- **TUI Mode**:
  Launch the interactive interface:
  ```bash
  pwm tui
  ```
  **Controls**:
  - `Up`/`Down`: Navigate list
  - `a`: Add a new entry
  - `c`: Copy password of selected entry to clipboard
  - `d`: Delete selected entry
  - `e`: Edit selected entry
    - `Tab`: Navigate fields
    - `Enter`: Save changes
    - `Esc`: Cancel edit
  - `q`: Quit

## Configuration

The configuration file is located at `~/.config/pw_manager/pw_manager.conf` (on Linux/macOS). You can change the database path and key derivation parameters.

See `example.conf` for a fully commented example configuration:

```toml
# Configuration file for PW Manager
# Located at ~/.config/pw_manager/pw_manager.conf (Linux/macOS) or %APPDATA%/pw_manager/pw_manager.conf (Windows)

# Path to the SQLite database file where passwords are stored.
# Default (macOS): /Users/<user>/Library/Application Support/com.pw_manager.pw_manager/passwords.db
# Default (Linux): /home/<user>/.local/share/pw_manager/passwords.db
# Default (Windows): C:\Users\<user>\AppData\Roaming\pw_manager\pw_manager\passwords.db
# You can change this to store the database in a different location (e.g., a synced folder like Dropbox).
db_path = "/path/to/your/custom/passwords.db"

# Argon2 Key Derivation Parameters
# These settings control how "expensive" it is to derive the encryption key from your master password.
# Higher values increase security against brute-force attacks but make opening the database slower.

# Memory cost in kilobytes (KiB).
# Default: 19456 (19 MB)
# Recommended: Increase if you have plenty of RAM (e.g., 65536 for 64 MB).
key_derivation_memory_cost = 19456

# Time cost (number of iterations).
# Default: 2
# Recommended: Increase for higher security (e.g., 3-10), but it will take longer to unlock.
key_derivation_time_cost = 2
```
