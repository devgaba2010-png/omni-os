use std::env;
use std::io::{self, Write};
use std::process;

use omni_control::{
    apply_performance_profile, collect_snapshot, firewall_action, kill_process, list_processes,
    strip_telemetry, PerformanceProfile,
};
use omni_core::{
    AppRegistry, AppRuntime, OmniPaths, PermissionProfile, RuntimeReport,
};
use omni_runtimes::{android, install_universal, launch_app, InstallOptions};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Err(err) = dispatch(&args) {
        eprintln!("[omni error] {err}");
        process::exit(1);
    }
}

fn dispatch(raw_args: &[String]) -> io::Result<()> {
    let dry_run = raw_args.iter().any(|a| a == "--dry-run");
    let args: Vec<String> = raw_args
        .iter()
        .filter(|a| a.as_str() != "--dry-run")
        .cloned()
        .collect();

    if args.is_empty() {
        print_help();
        return Ok(());
    }

    let paths = OmniPaths::discover();
    match args[0].as_str() {
        "help" | "-h" | "--help" => print_help(),
        "doctor" => cmd_doctor(),
        "status" => cmd_status(),
        "list" | "ls" => cmd_list(&paths)?,
        "install" | "add" => cmd_install(&paths, &args[1..], dry_run)?,
        "launch" | "run" => cmd_launch(&paths, &args[1..], dry_run)?,
        "remove" | "rm" => cmd_remove(&paths, &args[1..])?,
        "android" => cmd_android(&args[1..], dry_run)?,
        "control" => cmd_control(&args[1..], dry_run)?,
        "gui" => cmd_gui(&args[1..], dry_run)?,
        "shell" => cmd_shell(&paths, dry_run)?,
        other => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unknown command '{other}'. Run `omni help` for usage."),
            ));
        }
    }
    Ok(())
}

fn print_help() {
    println!(
        r#"OmniOS — Universal App & Full-Control Shell (v0.1.0)

USAGE:
    omni <command> [options] [--dry-run]

COMMANDS:
    install <target> [flags]    Install ANY app (auto-detects .exe, .msi, .apk, .AppImage, Flatpak, native)
        --name <name>           Custom display name
        --game                  Use Windows Proton/DXVK game runtime + GameMode
        --profile <profile>     full-access | sandboxed | offline | no-gpu
    list                        List all registered apps and their runtime/permissions
    launch <id|name> [args...]  Launch an installed app through its runtime
    remove <id|name>            Unregister an app from OmniOS
    android <start|stop|ui|status>
                                Control the Waydroid Android container
    control status              Show OS snapshot, RAM, uptime, telemetry audit
    control processes [limit]   List running processes (PID, name, memory)
    control kill <pid>          Terminate a process by PID
    control perf <profile>      Switch profile: powersave | balanced | gaming
    control firewall <action>   UFW control: status | enable | disable
    control strip-telemetry     Disable known telemetry/crash-reporting services
    gui [--port <p>] [--no-open]
                                Open the OmniOS Control Center desktop window
    doctor                      Check installed runtimes (Wine, Proton, Waydroid, Flatpak, etc.)
    shell                       Open interactive OmniOS control shell

GLOBAL FLAGS:
    --dry-run                   Preview exact commands without executing or modifying files
"#
    );
}

fn cmd_doctor() {
    let r = RuntimeReport::probe();
    println!("=== OmniOS Runtime Doctor ===");
    println!("Host OS        : {}", r.os);
    println!("--- Windows Apps & Games ---");
    println!("  wine         : {}", yes_no(r.wine));
    println!("  proton / umu : {}", yes_no(r.proton));
    println!("  dxvk hint    : {}", yes_no(r.dxvk_hint));
    println!("  gamemode     : {}", yes_no(r.gamemode));
    println!("  mangohud     : {}", yes_no(r.mangohud));
    println!("--- Android Apps & Games ---");
    println!("  waydroid     : {}", yes_no(r.waydroid));
    println!("  adb          : {}", yes_no(r.adb));
    println!("--- Linux & Sandboxing ---");
    println!("  flatpak      : {}", yes_no(r.flatpak));
    println!("  firejail     : {}", yes_no(r.firejail));
    println!("  bubblewrap   : {}", yes_no(r.bwrap));
    println!("  ufw firewall : {}", yes_no(r.ufw));
}

fn cmd_status() {
    let s = collect_snapshot();
    println!("=== OmniOS System Control Snapshot ===");
    println!("Hostname : {}", s.hostname);
    println!("Platform : {} ({})", s.os, s.arch);
    println!("Memory   : {}", s.memory_summary);
    println!("Uptime   : {}", s.uptime_summary);
    if s.telemetry_findings.is_empty() {
        println!("Telemetry: clean (no known telemetry services detected)");
    } else {
        println!("Telemetry services found:");
        for item in s.telemetry_findings {
            println!("  - {item}");
        }
    }
}

fn cmd_list(paths: &OmniPaths) -> io::Result<()> {
    let reg = AppRegistry::load(paths.clone())?;
    if reg.apps.is_empty() {
        println!("No apps registered yet. Try: omni install <file.exe|file.apk|file.AppImage>");
        return Ok(());
    }
    println!("{:<20} {:<18} {:<13} {:<6} {}", "ID", "RUNTIME", "PROFILE", "GAME", "TARGET");
    println!("{}", "-".repeat(86));
    for app in &reg.apps {
        println!(
            "{:<20} {:<18} {:<13} {:<6} {}",
            app.id,
            app.runtime.as_str(),
            app.profile.as_str(),
            if app.gamemode { "yes" } else { "no" },
            app.target
        );
    }
    Ok(())
}

fn cmd_install(paths: &OmniPaths, args: &[String], dry_run: bool) -> io::Result<()> {
    if args.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "missing target. Usage: omni install <file.exe|file.msi|file.apk|file.AppImage|flatpak-id|pkg>",
        ));
    }

    let target = args[0].clone();
    let mut name: Option<String> = None;
    let mut is_game = false;
    let mut profile = PermissionProfile::FullAccess;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--name" => {
                if let Some(v) = args.get(i + 1) {
                    name = Some(v.clone());
                    i += 1;
                }
            }
            "--game" => {
                is_game = true;
            }
            "--profile" => {
                if let Some(v) = args.get(i + 1) {
                    profile = PermissionProfile::from_str_lossy(v);
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }

    let runtime = if is_game {
        Some(AppRuntime::WindowsGame)
    } else {
        None
    };

    let opts = InstallOptions {
        target,
        name,
        runtime,
        profile,
        gamemode: is_game,
        dry_run,
    };

    let entry = install_universal(paths, &opts)?;
    println!(
        "[omni] ready: '{}' (id={}, runtime={}, profile={})",
        entry.name,
        entry.id,
        entry.runtime.as_str(),
        entry.profile.as_str()
    );

    if !dry_run {
        let mut reg = AppRegistry::load(paths.clone())?;
        reg.upsert(entry);
        reg.save()?;
        println!("[omni] saved to {}", paths.registry_file.display());
    }
    Ok(())
}

fn cmd_launch(paths: &OmniPaths, args: &[String], dry_run: bool) -> io::Result<()> {
    if args.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "missing app name or id. Usage: omni launch <id|name>",
        ));
    }
    let reg = AppRegistry::load(paths.clone())?;
    let entry = reg.find(&args[0]).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("no registered app matches '{}'. Run `omni list` to see installed apps.", args[0]),
        )
    })?;
    launch_app(entry, &args[1..], dry_run)
}

fn cmd_remove(paths: &OmniPaths, args: &[String]) -> io::Result<()> {
    if args.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "missing app name or id. Usage: omni remove <id|name>",
        ));
    }
    let mut reg = AppRegistry::load(paths.clone())?;
    let removed = reg.remove(&args[0]).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("no registered app matches '{}'.", args[0]),
        )
    })?;
    reg.save()?;
    println!("[omni] removed '{}' (id={})", removed.name, removed.id);
    if let Some(prefix) = removed.prefix_dir {
        println!("[omni] note: Wine prefix kept at {prefix} (delete manually to free space).");
    }
    Ok(())
}

fn cmd_android(args: &[String], dry_run: bool) -> io::Result<()> {
    let action = args.first().map(|s| s.as_str()).unwrap_or("status");
    android::waydroid_session(action, dry_run)
}

fn cmd_control(args: &[String], dry_run: bool) -> io::Result<()> {
    if args.is_empty() {
        cmd_status();
        return Ok(());
    }
    match args[0].as_str() {
        "status" => cmd_status(),
        "processes" | "ps" => {
            let limit = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(25);
            let procs = list_processes(limit);
            println!("{:<8} {:<32} {}", "PID", "NAME", "MEMORY");
            println!("{}", "-".repeat(56));
            for p in procs {
                println!("{:<8} {:<32} {}", p.pid, p.name, p.memory);
            }
        }
        "kill" => {
            let pid: u32 = args
                .get(1)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "usage: omni control kill <pid>"))?;
            kill_process(pid, dry_run)?;
        }
        "perf" => {
            let raw = args.get(1).map(|s| s.as_str()).unwrap_or("balanced");
            let profile = PerformanceProfile::from_str(raw).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("unknown perf profile '{raw}' (expected powersave|balanced|gaming)"),
                )
            })?;
            apply_performance_profile(profile, dry_run)?;
        }
        "firewall" => {
            let action = args.get(1).map(|s| s.as_str()).unwrap_or("status");
            firewall_action(action, dry_run)?;
        }
        "strip-telemetry" => {
            strip_telemetry(dry_run)?;
        }
        other => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unknown control subcommand '{other}'"),
            ));
        }
    }
    Ok(())
}

fn cmd_gui(args: &[String], dry_run: bool) -> io::Result<()> {
    let mut port: u16 = 7878;
    let mut open_browser = true;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                if let Some(p) = args.get(i + 1).and_then(|v| v.parse::<u16>().ok()) {
                    port = p;
                    i += 1;
                }
            }
            "--no-open" => open_browser = false,
            _ => {}
        }
        i += 1;
    }
    omni_gui::start_gui(port, dry_run, open_browser)
}

fn cmd_shell(paths: &OmniPaths, dry_run: bool) -> io::Result<()> {
    println!("OmniOS interactive shell — type `help` for commands, `exit` to quit.");
    if dry_run {
        println!("(running in --dry-run mode)");
    }
    let stdin = io::stdin();
    loop {
        print!("omni> ");
        io::stdout().flush()?;
        let mut line = String::new();
        if stdin.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if matches!(trimmed, "exit" | "quit") {
            break;
        }
        let mut parts: Vec<String> = trimmed.split_whitespace().map(|s| s.to_string()).collect();
        if dry_run {
            parts.push("--dry-run".to_string());
        }
        if let Err(err) = dispatch(&parts) {
            eprintln!("[omni error] {err}");
        }
    }
    let _ = paths;
    Ok(())
}

fn yes_no(val: bool) -> &'static str {
    if val {
        "OK"
    } else {
        "missing"
    }
}
