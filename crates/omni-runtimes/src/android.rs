use std::io;
use std::path::Path;

use omni_core::{
    command_exists, run_or_preview, slugify, AppEntry, AppRuntime, OmniPaths, PermissionProfile,
};

use crate::derive_display_name;

/// Install an Android `.apk` using Waydroid (preferred) or `adb`.
pub fn install_apk(
    _paths: &OmniPaths,
    target: &str,
    custom_name: Option<&str>,
    profile: &PermissionProfile,
    dry_run: bool,
) -> io::Result<AppEntry> {
    let name = custom_name
        .map(|s| s.to_string())
        .unwrap_or_else(|| derive_display_name(target));
    let id = slugify(&name);

    if !dry_run && !Path::new(target).exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("APK file not found: {target}"),
        ));
    }

    let (program, args) = if command_exists("waydroid") || dry_run {
        (
            "waydroid",
            vec!["app".to_string(), "install".to_string(), target.to_string()],
        )
    } else if command_exists("adb") {
        ("adb", vec!["install".to_string(), "-r".to_string(), target.to_string()])
    } else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Neither 'waydroid' nor 'adb' is installed. Run `distro/install-omni.sh` on Linux.",
        ));
    };

    run_or_preview(program, &args, &[], dry_run)?;

    Ok(AppEntry {
        id,
        name,
        runtime: AppRuntime::AndroidApk,
        target: target.to_string(),
        prefix_dir: None,
        profile: profile.clone(),
        gamemode: false,
    })
}

/// Launch an Android app inside the Waydroid container.
pub fn launch_android_app(entry: &AppEntry, dry_run: bool) -> io::Result<()> {
    if !dry_run && !command_exists("waydroid") {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "'waydroid' is not installed. Run `omni doctor` to inspect Android runtime status.",
        ));
    }
    let args = vec![
        "app".to_string(),
        "launch".to_string(),
        entry.target.clone(),
    ];
    run_or_preview("waydroid", &args, &[], dry_run)
}

/// Helper to start or stop the Waydroid Android container.
pub fn waydroid_session(action: &str, dry_run: bool) -> io::Result<()> {
    let args = match action {
        "start" => vec!["session".to_string(), "start".to_string()],
        "stop" => vec!["session".to_string(), "stop".to_string()],
        "ui" => vec!["show-full-ui".to_string()],
        "status" => vec!["status".to_string()],
        other => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unknown waydroid action '{other}' (expected start|stop|ui|status)"),
            ));
        }
    };
    run_or_preview("waydroid", &args, &[], dry_run)
}
