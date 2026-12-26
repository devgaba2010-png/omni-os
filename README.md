# OmniOS

A **zero-bloat, full-user-control OS layer written in Rust** designed to run on top of Linux and unify:

- **Windows apps & games** (`.exe`, `.msi`) via **Wine / Proton (`umu-run`) / DXVK** with isolated prefixes and optional GameMode
- **Android apps & games** (`.apk`) via **Waydroid** (or `adb`)
- **Linux apps** via **AppImage**, **Flatpak**, and native package managers (`pacman`, `apt`, `dnf`)
- **Full user control** — per-app permission profiles (`full-access`, `sandboxed`, `offline`, `no-gpu`), performance profiles (`powersave`, `balanced`, `gaming`), UFW firewall control, and telemetry service cleanup

## Workspace Structure

```text
omni-os/
├── Cargo.toml
├── crates/
│   ├── omni-core/       # Core types, app registry (TSV), runtime detection, permission profiles
│   ├── omni-runtimes/   # Windows (Wine/Proton), Android (Waydroid/ADB), Linux (Flatpak/AppImage/native)
│   ├── omni-control/    # Live RAM/uptime, process manager, telemetry audit, perf profiles, UFW firewall
│   ├── omni-gui/        # Local desktop Control Center GUI (`omni gui`)
│   └── omni-cli/        # Unified `omni` CLI and interactive REPL shell
└── distro/
    ├── install-omni.sh              # Installs runtimes + builds `omni` on Arch/Debian/Ubuntu
    ├── mime/omni-installer.desktop  # Double-click handler for .exe, .msi, .apk, .AppImage
    ├── vm-quickstart.md             # Step-by-step VM / WSL2 guide to run real Wine + Waydroid
    ├── build-iso-notes.md           # Notes for building a bootable Live ISO
    └── omnios-iso/                  # Real Arch-based OmniOS bootable ISO profile
        ├── profiledef.sh
        ├── packages.x86_64
        ├── pacman.conf
        └── airootfs/                # OmniOS branding, first-boot setup, desktop shortcuts
.github/workflows/build-iso.yml      # Cloud builder that outputs OmniOS-x86_64-ISO
```

Zero external crate dependencies—every crate uses only Rust's standard library so it builds fast and is easy to audit.

## Getting Started

1. **Install Rust** (if not installed yet):
   - Windows: https://rustup.rs/ (or `winget install Rustlang.Rustup`)
   - Linux: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
2. **Build the workspace:**
   ```bash
   cargo build --release
   ```
3. **Preview everything safely on Windows or Linux with `--dry-run`:**
   ```bash
   cargo run -- doctor
   cargo run -- control status
   cargo run -- install game.exe --game --profile full-access --dry-run
   cargo run -- install app.apk --profile sandboxed --dry-run
   cargo run -- install tool.AppImage --profile offline --dry-run
   cargo run -- control perf gaming --dry-run
   cargo run -- shell --dry-run
   ```
4. **Deploy on Linux as a full OS layer:**
   ```bash
   chmod +x distro/install-omni.sh
   ./distro/install-omni.sh
   ```

## Common Commands

| Command | What it does |
| --- | --- |
| `omni doctor` | Checks whether Wine, Proton/umu, GameMode, Waydroid, Flatpak, Firejail, and UFW are installed |
| `omni install <file.exe>` | Installs a Windows app in an isolated Wine prefix |
| `omni install <game.exe> --game` | Runs via Proton/umu + DXVK + GameMode |
| `omni install <app.apk>` | Installs an Android APK via Waydroid (or `adb`) |
| `omni install <app.AppImage>` | Installs and marks an AppImage executable |
| `omni list` | Shows all registered apps, runtimes, and permission profiles |
| `omni launch <id\|name>` | Launches an app using its runtime and profile |
| `omni android start\|stop\|ui` | Controls the Waydroid Android container |
| `omni control status` | Shows host OS, RAM, uptime, and telemetry audit |
| `omni control perf gaming` | Switches CPU governor and `vm.swappiness` for gaming |
| `omni control firewall enable` | Enables UFW (deny incoming, allow outgoing) |
| `omni control strip-telemetry` | Disables known telemetry/crash-reporting services |
| `omni shell` | Opens the interactive `omni>` REPL |

## Honest Note on Compatibility
Running Windows & Android apps on Linux works remarkably well today via Wine/Proton/DXVK and Waydroid, **except** for Windows games whose kernel-level anti-cheat explicitly blocks Linux/Wine, and Android apps that require Google Play Integrity if you run without GApps.
