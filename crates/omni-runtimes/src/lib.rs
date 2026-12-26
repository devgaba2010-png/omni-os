pub mod android;
pub mod linux;
pub mod windows;

use std::io;
use std::path::Path;

use omni_core::{AppEntry, AppRuntime, OmniPaths, PermissionProfile};

/// Unified install options passed by the CLI or desktop MIME handler.
#[derive(Debug, Clone)]
pub struct InstallOptions {
    pub target: String,
    pub name: Option<String>,
    pub runtime: Option<AppRuntime>,
    pub profile: PermissionProfile,
    pub gamemode: bool,
    pub dry_run: bool,
}

/// Automatically choose the best runtime and install the app.
pub fn install_universal(paths: &OmniPaths, opts: &InstallOptions) -> io::Result<AppEntry> {
    let runtime = opts
        .runtime
        .clone()
        .unwrap_or_else(|| AppRuntime::detect_from_target(&opts.target));

    match runtime {
        AppRuntime::WindowsExe | AppRuntime::WindowsGame => {
            windows::install_windows_app(paths, &opts.target, opts.name.as_deref(), &runtime, &opts.profile, opts.gamemode, opts.dry_run)
        }
        AppRuntime::AndroidApk => {
            android::install_apk(paths, &opts.target, opts.name.as_deref(), &opts.profile, opts.dry_run)
        }
        AppRuntime::LinuxAppImage => {
            linux::install_appimage(paths, &opts.target, opts.name.as_deref(), &opts.profile, opts.dry_run)
        }
        AppRuntime::LinuxFlatpak => {
            linux::install_flatpak(&opts.target, opts.name.as_deref(), &opts.profile, opts.dry_run)
        }
        AppRuntime::LinuxNative => {
            linux::install_native(&opts.target, opts.name.as_deref(), &opts.profile, opts.dry_run)
        }
    }
}

/// Launch any registered app through its matching runtime and permission profile.
pub fn launch_app(entry: &AppEntry, extra_args: &[String], dry_run: bool) -> io::Result<()> {
    match entry.runtime {
        AppRuntime::WindowsExe | AppRuntime::WindowsGame => {
            windows::launch_windows_app(entry, extra_args, dry_run)
        }
        AppRuntime::AndroidApk => android::launch_android_app(entry, dry_run),
        AppRuntime::LinuxAppImage => linux::launch_appimage(entry, extra_args, dry_run),
        AppRuntime::LinuxFlatpak => linux::launch_flatpak(entry, extra_args, dry_run),
        AppRuntime::LinuxNative => linux::launch_native(entry, extra_args, dry_run),
    }
}

/// Helper to derive a human-friendly app name from a file path or package ID.
pub fn derive_display_name(target: &str) -> String {
    let p = Path::new(target);
    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
        if !stem.is_empty() {
            return stem.replace(['_', '-'], " ");
        }
    }
    target.to_string()
}
