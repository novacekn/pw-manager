#!/bin/bash

# PW Manager Installer Script

APP_NAME="pwm"
CARGO_BIN="pw_manager"

echo "Building release binary..."
# Ensure we're building in the pw_manager subdirectory if it exists there,
# but the user seems to be running this from the root or inside the directory.
# Let's assume this script is run from the project root (where Cargo.toml is)

if [ -f "pw_manager/Cargo.toml" ]; then
    cd pw_manager
fi

cargo build --release

if [ $? -eq 0 ]; then
    echo "Build successful."
    
    # Determine installation path (prefer /usr/local/bin for global access)
    INSTALL_PATH="/usr/local/bin/$APP_NAME"
    
    echo "Installing '$APP_NAME' to $INSTALL_PATH..."
    
    # Try to copy; use sudo if permission denied
    if cp "target/release/$CARGO_BIN" "$INSTALL_PATH" 2>/dev/null; then
        echo "Successfully installed to $INSTALL_PATH"
    else
        echo "Permission denied. Trying with sudo..."
        sudo cp "target/release/$CARGO_BIN" "$INSTALL_PATH"
        if [ $? -eq 0 ]; then
            echo "Successfully installed to $INSTALL_PATH"
        else
            echo "Failed to install. Please check permissions."
            exit 1
        fi
    fi
    
    echo "Installation complete! You can now use '$APP_NAME' from anywhere."
else
    echo "Build failed. Please fix errors and try again."
    exit 1
fi
