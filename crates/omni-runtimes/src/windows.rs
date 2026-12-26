use std::fs;
use std::io;
use std::path::Path;

use omni_core::{
    command_exists, run_or_preview, slugify, AppEntry, AppRuntime, OmniPaths, PermissionProfile,
};

use crate::derive_display_name;

/// Install or register a Windows `.exe` / `.msi` installer.
/// - On Windows: registers the app directly (and optionally runs `.msi`/installer natively).
/// - On Linux: sets up an isolated Wine/Proton prefix with DXVK flags.
pub fn install_windows_app(
    paths: &OmniPaths,
    target: &str,
    custom_name: Option<&str>,
    runtime: &AppRuntime,
    profile: &PermissionProfile,
    gamemode: bool,
    dry_run: bool,
) -> io::Result<AppEntry> {
    let name = custom_name
        .map(|s| s.to_string())
        .unwrap_or_else(|| derive_display_name(target));
    let id = slugify(&name);
    let prefix = paths.wine_prefixes.join(&id);
    let prefix_str = prefix.to_string_lossy().to_string();

    if cfg!(windows) && !dry_run {
        if !Path::new(target).exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Windows app/installer not found: {target}"),
            ));
        }
        let lower = target.to_ascii_lowercase();
        if lower.ends_with(".msi") {
            run_or_preview(
                "msiexec",
                &["/i".to_string(), target.to_string()],
                &[],
                dry_run,
            )?;
        }
        return Ok(AppEntry {
            id,
            name,
            runtime: runtime.clone(),
            target: target.to_string(),
            prefix_dir: None,
            profile: profile.clone(),
            gamemode,
        });
    }

    if !dry_run {
        fs::create_dir_all(&prefix)?;
    }

    let mut envs = vec![
        ("WINEPREFIX".to_string(), prefix_str.clone()),
        ("WINEARCH".to_string(), "win64".to_string()),
    ];

    if matches!(runtime, AppRuntime::WindowsGame) {
        envs.push(("DXVK_ASYNC".to_string(), "1".to_string()));
        envs.push(("PROTON_ENABLE_NVAPI".to_string(), "1".to_string()));
    }
    if matches!(profile, PermissionProfile::NoGpu) {
        envs.push(("LIBGL_ALWAYS_SOFTWARE".to_string(), "1".to_string()));
        envs.push(("DXVK_FILTER_DEVICE_NAME".to_string(), "llvmpipe".to_string()));
    }

    let lower = target.to_ascii_lowercase();
    let is_msi = lower.ends_with(".msi");

    let (program, args) = if matches!(runtime, AppRuntime::WindowsGame) && command_exists("umu-run") {
        ("umu-run", vec![target.to_string()])
    } else if is_msi {
        (
            "wine",
            vec!["msiexec".to_string(), "/i".to_string(), target.to_string()],
        )
    } else {
        ("wine", vec![target.to_string()])
    };

    if !dry_run && !command_exists(program) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "'{program}' is not installed. Run `distro/install-omni.sh` on Linux or pass --dry-run to preview."
            ),
        ));
    }

    if !dry_run && !Path::new(target).exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Windows installer not found: {target}"),
        ));
    }

    run_or_preview(program, &args, &envs, dry_run)?;

    Ok(AppEntry {
        id,
        name,
        runtime: runtime.clone(),
        target: target.to_string(),
        prefix_dir: Some(prefix_str),
        profile: profile.clone(),
        gamemode,
    })
}

/// Launch a registered Windows app or game.
/// - On Windows: launches natively.
/// - On Linux: uses Wine/Proton + optional GameMode/Firejail.
pub fn launch_windows_app(entry: &AppEntry, extra_args: &[String], dry_run: bool) -> io::Result<()> {
    if cfg!(windows) {
        if !dry_run && !Path::new(&entry.target).exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Executable not found: {}", entry.target),
            ));
        }
        return run_or_preview(&entry.target, extra_args, &[], dry_run);
    }

    let mut envs = Vec::new();
    if let Some(prefix) = &entry.prefix_dir {
        envs.push(("WINEPREFIX".to_string(), prefix.clone()));
    }
    if matches!(entry.runtime, AppRuntime::WindowsGame) {
        envs.push(("DXVK_ASYNC".to_string(), "1".to_string()));
    }
    if matches!(entry.profile, PermissionProfile::NoGpu) {
        envs.push(("LIBGL_ALWAYS_SOFTWARE".to_string(), "1".to_string()));
    }

    let mut program = if matches!(entry.runtime, AppRuntime::WindowsGame) && command_exists("umu-run") {
        "umu-run".to_string()
    } else {
        "wine".to_string()
    };

    let mut args = vec![entry.target.clone()];
    args.extend_from_slice(extra_args);

    if matches!(entry.profile, PermissionProfile::Offline) && (dry_run || command_exists("firejail")) {
        let mut wrapped = vec!["--net=none".to_string(), program];
        wrapped.extend(args);
        program = "firejail".to_string();
        args = wrapped;
    } else if matches!(entry.profile, PermissionProfile::Sandboxed) && (dry_run || command_exists("firejail")) {
        let mut wrapped = vec!["--private".to_string(), program];
        wrapped.extend(args);
        program = "firejail".to_string();
        args = wrapped;
    }

    if entry.gamemode && (dry_run || command_exists("gamemoderun")) {
        let mut wrapped = vec![program];
        wrapped.extend(args);
        program = "gamemoderun".to_string();
        args = wrapped;
    }

    if !dry_run && !command_exists(&program) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("'{program}' is not installed. Run `omni doctor` to check available runtimes."),
        ));
    }

    run_or_preview(&program, &args, &envs, dry_run)
}
