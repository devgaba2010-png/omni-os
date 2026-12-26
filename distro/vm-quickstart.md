# Running OmniOS in a Linux VM (Real Wine + Waydroid)

This guide takes you from Windows to running real **Windows `.exe` games** (via Wine/Proton/DXVK) and **Android `.apk` apps** (via Waydroid) inside OmniOS.

## Option 1: VirtualBox / VMware VM (Recommended for full desktop + Waydroid)
1. Download a lightweight Linux ISO:
   - **Arch Linux / EndeavourOS** (best rolling-release gaming drivers)
   - **Ubuntu 24.04 LTS** or **Linux Mint** (easiest setup)
2. Create a VM with at least:
   - **4+ CPU cores**, **8+ GB RAM**, **40+ GB disk**, **3D Acceleration enabled**.
3. Boot into Linux, install git (if needed), and copy your `omni-os` folder into the VM.
4. Run the bootstrap script:
   ```bash
   cd omni-os
   chmod +x distro/install-omni.sh
   ./distro/install-omni.sh
   ```
5. Install **Waydroid** for Android `.apk` apps:
   - Follow https://docs.waydro.id/
   - Initialize with Google Play (`sudo waydroid init -s GAPPS`) or de-Googled (`sudo waydroid init`).
6. Launch the OmniOS Control Center:
   ```bash
   omni gui
   ```
7. Install real apps:
   ```bash
   omni install setup.exe
   omni install mygame.exe --game
   omni install mygame.apk
   omni install tool.AppImage
   ```

## Option 2: WSL2 (Quick CLI testing on Windows)
In an **Administrator PowerShell** on Windows:
```powershell
wsl --install -d Ubuntu
```
Restart when prompted, then inside Ubuntu:
```bash
cd /mnt/c/Users/<you>/.gemini/antigravity/scratch/omni-os
./distro/install-omni.sh
omni doctor
omni gui
```
*(Note: Waydroid works best on a full Linux desktop or VM with a Wayland session and binder kernel module.)*

## Option 3: Bootable Live ISO
See [build-iso-notes.md](build-iso-notes.md) to package `omni` and all runtimes into a bootable USB ISO using `archiso` or `live-build`.
