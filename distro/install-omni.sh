#!/usr/bin/env bash
set -euo pipefail

# OmniOS bootstrap script for Arch / Debian / Ubuntu Linux.
# Turns a clean Linux base into a universal-app, full-user-control system.

echo "=== OmniOS Installer ==="

if command -v pacman >/dev/null 2>&1; then
    echo "[omni] Detected Arch-based system (pacman)"
    sudo pacman -Syu --needed \
        wine winetricks gamemode mangohud flatpak firejail bubblewrap ufw \
        base-devel rustup
elif command -v apt >/dev/null 2>&1; then
    echo "[omni] Detected Debian/Ubuntu-based system (apt)"
    sudo dpkg --add-architecture i386 || true
    sudo apt update
    sudo apt install -y \
        wine wine32 wine64 winetricks gamemode mangohud flatpak firejail bubblewrap ufw \
        build-essential curl
else
    echo "[omni] Unsupported package manager. Install Wine, Waydroid, Flatpak, Firejail, GameMode, and UFW manually."
fi

echo "[omni] Enabling Flathub remote..."
flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo || true

echo "[omni] Building omni CLI from source..."
if ! command -v cargo >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
fi

cargo build --release
sudo install -Dm755 target/release/omni /usr/local/bin/omni

echo "[omni] Installing desktop MIME handler for .exe, .msi, .apk, .AppImage..."
sudo install -Dm644 distro/mime/omni-installer.desktop /usr/share/applications/omni-installer.desktop
if command -v update-desktop-database >/dev/null 2>&1; then
    sudo update-desktop-database /usr/share/applications || true
fi

echo ""
echo "=== Done! ==="
echo "Next optional steps:"
echo "  1. Install Waydroid for Android APKs: https://docs.waydro.id/"
echo "     Then run: sudo waydroid init -s GAPPS   (or omit -s GAPPS for de-Googled Android)"
echo "  2. Run: omni doctor"
echo "  3. Double-click any .exe, .msi, .apk, or .AppImage — or run: omni install <file>"
