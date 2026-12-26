# Building a Bootable OmniOS ISO

OmniOS is designed to layer cleanly on top of a rock-solid Linux kernel so you immediately get real GPU drivers, Wi-Fi/Bluetooth, audio, Vulkan, **Wine/Proton** (Windows apps & games), and **Waydroid** (Android APKs) with a zero-bloat Rust control shell.

## Option A: Arch-based Live ISO (`archiso`)
1. Install `archiso` on an Arch Linux build machine:
   ```bash
   sudo pacman -S archiso
   ```
2. Copy the `releng` profile:
   ```bash
   cp -r /usr/share/archiso/configs/releng ~/omnios-iso
   ```
3. Add packages to `~/omnios-iso/packages.x86_64`:
   ```
   wine
   winetricks
   gamemode
   mangohud
   flatpak
   firejail
   bubblewrap
   ufw
   ```
4. Place the compiled `omni` binary in `~/omnios-iso/airootfs/usr/local/bin/omni` and `omni-installer.desktop` in `~/omnios-iso/airootfs/usr/share/applications/`.
5. Build the bootable ISO:
   ```bash
   sudo mkarchiso -v -w /tmp/archiso-work -o ~/omnios-out ~/omnios-iso
   ```

## Option B: Debian/Ubuntu-based Live ISO (`live-build`)
1. Install `live-build` on Debian/Ubuntu.
2. Include `wine`, `winetricks`, `gamemode`, `mangohud`, `flatpak`, `firejail`, `bubblewrap`, and `ufw` in your package list.
3. Put `target/release/omni` inside `config/includes.chroot/usr/local/bin/omni`.
4. Run `sudo lb build`.

## Running Windows & Android Apps
- **Windows apps & games:** `omni install setup.exe`, or `omni install game.exe --game` (enables DXVK + GameMode + isolated Wine prefix).
- **Android apps & games:** Install Waydroid (`https://docs.waydro.id/`), initialize it (with or without GApps), then run `omni install app.apk`.
- **Full user control:** `omni control status`, `omni control perf gaming`, `omni control firewall enable`, `omni control strip-telemetry`.
