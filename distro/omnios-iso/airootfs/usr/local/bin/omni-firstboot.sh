#!/usr/bin/env bash
set -euo pipefail

# OmniOS first-boot setup script: enables core services and Flathub with zero telemetry.
echo "[OmniOS] Running first-boot configuration..."

systemctl enable NetworkManager.service || true
systemctl enable bluetooth.service || true
systemctl enable sddm.service || true
systemctl enable ufw.service || true

if command -v ufw >/dev/null 2>&1; then
    ufw default deny incoming || true
    ufw default allow outgoing || true
    ufw --force enable || true
fi

if command -v flatpak >/dev/null 2>&1; then
    flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo || true
fi

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database /usr/share/applications || true
fi

echo "[OmniOS] Done! Run 'omni gui' to launch the OmniOS Control Center."
echo "[OmniOS] For Android APKs, install Waydroid: https://docs.waydro.id/"
