use std::fs;
use std::io;
use std::path::Path;

use omni_core::{
    command_exists, run_or_preview, slugify, AppEntry, AppRuntime, OmniPaths, PermissionProfile,
};

use crate::derive_display_name;

/// Copy an AppImage into OmniOS's managed folder and mark it executable.
pub fn install_appimage(
    paths: &OmniPaths,
    target: &str,
    custom_name: Option<&str>,
    profile: &PermissionProfile,
    dry_run: bool,
) -> io::Result<AppEntry> {
    let src = Path::new(target);
    let file_name = src
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("app.AppImage");
    let dest = paths.appimages.join(file_name);
    let dest_str = dest.to_string_lossy().to_string();

    let name = custom_name
        .map(|s| s.to_string())
        .unwrap_or_else(|| derive_display_name(target));
    let id = slugify(&name);

    if dry_run {
        println!("[dry-run] copy {target} -> {dest_str} && chmod +x");
    } else {
        fs::create_dir_all(&paths.appimages)?;
        if src != dest {
            fs::copy(src, &dest)?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&dest)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&dest, perms)?;
        }
    }

    Ok(AppEntry {
        id,
        name,
        runtime: AppRuntime::LinuxAppImage,
        target: dest_str,
        prefix_dir: None,
        profile: profile.clone(),
        gamemode: false,
    })
}

pub fn launch_appimage(entry: &AppEntry, extra_args: &[String], dry_run: bool) -> io::Result<()> {
    let (program, args) = wrap_with_profile(&entry.profile, &entry.target, extra_args, dry_run);
    run_or_preview(&program, &args, &[], dry_run)
}

/// Install a Flatpak app from Flathub (or configured remote).
pub fn install_flatpak(
    app_id: &str,
    custom_name: Option<&str>,
    profile: &PermissionProfile,
    dry_run: bool,
) -> io::Result<AppEntry> {
    let name = custom_name
        .map(|s| s.to_string())
        .unwrap_or_else(|| app_id.split('.').next_back().unwrap_or(app_id).to_string());
    let id = slugify(&name);

    if !dry_run && !command_exists("flatpak") {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "'flatpak' is not installed.",
        ));
    }

    let args = vec![
        "install".to_string(),
        "-y".to_string(),
        "flathub".to_string(),
        app_id.to_string(),
    ];
    run_or_preview("flatpak", &args, &[], dry_run)?;

    Ok(AppEntry {
        id,
        name,
        runtime: AppRuntime::LinuxFlatpak,
        target: app_id.to_string(),
        prefix_dir: None,
        profile: profile.clone(),
        gamemode: false,
    })
}

pub fn launch_flatpak(entry: &AppEntry, extra_args: &[String], dry_run: bool) -> io::Result<()> {
    let mut args = vec!["run".to_string()];
    if matches!(entry.profile, PermissionProfile::Offline) {
        args.push("--unshare=network".to_string());
    }
    args.push(entry.target.clone());
    args.extend_from_slice(extra_args);
    run_or_preview("flatpak", &args, &[], dry_run)
}

/// Install a native Linux package using whichever package manager is present.
pub fn install_native(
    pkg: &str,
    custom_name: Option<&str>,
    profile: &PermissionProfile,
    dry_run: bool,
) -> io::Result<AppEntry> {
    let name = custom_name.map(|s| s.to_string()).unwrap_or_else(|| pkg.to_string());
    let id = slugify(&name);

    let (program, args) = if command_exists("pacman") {
        (
            "sudo",
            vec!["pacman".to_string(), "-S".to_string(), "--needed".to_string(), pkg.to_string()],
        )
    } else if command_exists("apt") {
        (
            "sudo",
            vec!["apt".to_string(), "install".to_string(), "-y".to_string(), pkg.to_string()],
        )
    } else if command_exists("dnf") {
        (
            "sudo",
            vec!["dnf".to_string(), "install".to_string(), "-y".to_string(), pkg.to_string()],
        )
    } else if dry_run {
        (
            "sudo",
            vec!["apt".to_string(), "install".to_string(), "-y".to_string(), pkg.to_string()],
        )
    } else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No supported Linux package manager found (pacman, apt, dnf).",
        ));
    };

    run_or_preview(program, &args, &[], dry_run)?;

    Ok(AppEntry {
        id,
        name,
        runtime: AppRuntime::LinuxNative,
        target: pkg.to_string(),
        prefix_dir: None,
        profile: profile.clone(),
        gamemode: false,
    })
}

pub fn launch_native(entry: &AppEntry, extra_args: &[String], dry_run: bool) -> io::Result<()> {
    let (program, args) = wrap_with_profile(&entry.profile, &entry.target, extra_args, dry_run);
    run_or_preview(&program, &args, &[], dry_run)
}

fn wrap_with_profile(
    profile: &PermissionProfile,
    target: &str,
    extra_args: &[String],
    dry_run: bool,
) -> (String, Vec<String>) {
    let use_firejail = dry_run || command_exists("firejail");
    match profile {
        PermissionProfile::Offline if use_firejail => {
            let mut args = vec!["--net=none".to_string(), target.to_string()];
            args.extend_from_slice(extra_args);
            ("firejail".to_string(), args)
        }
        PermissionProfile::Sandboxed if use_firejail => {
            let mut args = vec!["--private".to_string(), target.to_string()];
            args.extend_from_slice(extra_args);
            ("firejail".to_string(), args)
        }
        _ => (target.to_string(), extra_args.to_vec()),
    }
}
