use std::env;
use std::fs;
use std::io;
use std::path::Path;
#[cfg(windows)]
use std::process::Command;

use omni_core::{command_exists, run_or_preview};

/// Performance profile applied across the OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerformanceProfile {
    Powersave,
    Balanced,
    Gaming,
}

impl PerformanceProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            PerformanceProfile::Powersave => "powersave",
            PerformanceProfile::Balanced => "balanced",
            PerformanceProfile::Gaming => "gaming",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "powersave" | "eco" | "battery" => Some(PerformanceProfile::Powersave),
            "balanced" | "normal" | "default" => Some(PerformanceProfile::Balanced),
            "gaming" | "performance" | "perf" => Some(PerformanceProfile::Gaming),
            _ => None,
        }
    }

    fn cpu_governor(&self) -> &'static str {
        match self {
            PerformanceProfile::Powersave => "powersave",
            PerformanceProfile::Balanced => "schedutil",
            PerformanceProfile::Gaming => "performance",
        }
    }

    fn swappiness(&self) -> &'static str {
        match self {
            PerformanceProfile::Powersave => "60",
            PerformanceProfile::Balanced => "30",
            PerformanceProfile::Gaming => "10",
        }
    }
}

/// Snapshot of basic system status with zero external dependencies.
#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub os: String,
    pub arch: String,
    pub hostname: String,
    pub memory_summary: String,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
    pub uptime_summary: String,
    pub uptime_seconds: u64,
    pub telemetry_findings: Vec<String>,
}

/// Minimal process entry shown in the CLI and Control Center GUI.
#[derive(Debug, Clone)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub memory: String,
}

pub fn collect_snapshot() -> SystemSnapshot {
    let os = env::consts::OS.to_string();
    let arch = env::consts::ARCH.to_string();
    let hostname = fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .or_else(|_| env::var("COMPUTERNAME"))
        .or_else(|_| env::var("HOSTNAME"))
        .unwrap_or_else(|_| "unknown".to_string());

    let (mem_used, mem_total, memory_summary) = read_memory_info();
    let (uptime_seconds, uptime_summary) = read_uptime_info();
    let telemetry_findings = audit_telemetry_services();

    SystemSnapshot {
        os,
        arch,
        hostname,
        memory_summary,
        memory_used_bytes: mem_used,
        memory_total_bytes: mem_total,
        uptime_summary,
        uptime_seconds,
        telemetry_findings,
    }
}

#[cfg(windows)]
fn read_memory_info() -> (u64, u64, String) {
    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    }

    let mut status = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };

    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok != 0 && status.ull_total_phys > 0 {
        let used = status.ull_total_phys.saturating_sub(status.ull_avail_phys);
        let used_gb = used as f64 / (1024.0 * 1024.0 * 1024.0);
        let total_gb = status.ull_total_phys as f64 / (1024.0 * 1024.0 * 1024.0);
        let pct = status.dw_memory_load;
        return (used, status.ull_total_phys, format!("{used_gb:.2} GiB / {total_gb:.2} GiB used ({pct}%)"));
    }
    (0, 0, "unavailable".to_string())
}

#[cfg(not(windows))]
fn read_memory_info() -> (u64, u64, String) {
    if let Ok(text) = fs::read_to_string("/proc/meminfo") {
        let mut total_kb: u64 = 0;
        let mut avail_kb: u64 = 0;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                if let Some(v) = rest.split_whitespace().next().and_then(|n| n.parse().ok()) {
                    total_kb = v;
                }
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                if let Some(v) = rest.split_whitespace().next().and_then(|n| n.parse().ok()) {
                    avail_kb = v;
                }
            }
        }
        if total_kb > 0 {
            let used_kb = total_kb.saturating_sub(avail_kb);
            let used_gb = used_kb as f64 / (1024.0 * 1024.0);
            let total_gb = total_kb as f64 / (1024.0 * 1024.0);
            let pct = ((used_kb as f64 / total_kb as f64) * 100.0).round() as u32;
            return (
                used_kb * 1024,
                total_kb * 1024,
                format!("{used_gb:.2} GiB / {total_gb:.2} GiB used ({pct}%)"),
            );
        }
    }
    (0, 0, "unavailable".to_string())
}

#[cfg(windows)]
fn read_uptime_info() -> (u64, String) {
    extern "system" {
        fn GetTickCount64() -> u64;
    }
    let total_secs = unsafe { GetTickCount64() } / 1000;
    (total_secs, format_uptime(total_secs))
}

#[cfg(not(windows))]
fn read_uptime_info() -> (u64, String) {
    if let Ok(text) = fs::read_to_string("/proc/uptime") {
        if let Some(secs) = text.split_whitespace().next().and_then(|n| n.parse::<f64>().ok()) {
            let total_secs = secs as u64;
            return (total_secs, format_uptime(total_secs));
        }
    }
    (0, "unavailable".to_string())
}

fn format_uptime(total_secs: u64) -> String {
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3600;
    let mins = (total_secs % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else {
        format!("{hours}h {mins}m")
    }
}

/// List running processes on Windows (`tasklist`) or Linux (`/proc`).
pub fn list_processes(limit: usize) -> Vec<ProcessEntry> {
    #[cfg(windows)]
    {
        if let Ok(out) = Command::new("tasklist")
            .args(["/FO", "CSV", "/NH"])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut procs = Vec::new();
                for line in text.lines() {
                    let cols = parse_csv_line(line);
                    if cols.len() >= 5 {
                        if let Ok(pid) = cols[1].parse::<u32>() {
                            procs.push(ProcessEntry {
                                pid,
                                name: cols[0].clone(),
                                memory: cols[4].clone(),
                            });
                        }
                    }
                    if procs.len() >= limit {
                        break;
                    }
                }
                return procs;
            }
        }
        Vec::new()
    }
    #[cfg(not(windows))]
    {
        let mut procs = Vec::new();
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let fname = entry.file_name();
                let s = fname.to_string_lossy();
                if let Ok(pid) = s.parse::<u32>() {
                    let comm = fs::read_to_string(entry.path().join("comm"))
                        .map(|c| c.trim().to_string())
                        .unwrap_or_else(|_| "unknown".to_string());
                    let mem = fs::read_to_string(entry.path().join("status"))
                        .ok()
                        .and_then(|st| {
                            st.lines()
                                .find(|l| l.starts_with("VmRSS:"))
                                .map(|l| l.trim_start_matches("VmRSS:").trim().to_string())
                        })
                        .unwrap_or_else(|| "-".to_string());
                    procs.push(ProcessEntry { pid, name: comm, memory: mem });
                    if procs.len() >= limit {
                        break;
                    }
                }
            }
        }
        procs
    }
}

#[cfg(windows)]
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        fields.push(current.trim().to_string());
    }
    fields
}

/// Terminate a process by PID.
pub fn kill_process(pid: u32, dry_run: bool) -> io::Result<()> {
    #[cfg(windows)]
    {
        run_or_preview(
            "taskkill",
            &["/PID".to_string(), pid.to_string(), "/F".to_string()],
            &[],
            dry_run,
        )
    }
    #[cfg(not(windows))]
    {
        run_or_preview("kill", &["-9".to_string(), pid.to_string()], &[], dry_run)
    }
}

/// Checks for common telemetry/crash-reporting services found on stock distros.
pub fn audit_telemetry_services() -> Vec<String> {
    let known = [
        ("whoopsie", "Ubuntu crash reporter"),
        ("apport", "Ubuntu error reporting daemon"),
        ("popularity-contest", "Package usage telemetry"),
        ("avahi-daemon", "mDNS local network broadcaster (optional)"),
    ];
    let mut found = Vec::new();
    for (service, desc) in known {
        let systemd_path = format!("/etc/systemd/system/multi-user.target.wants/{service}.service");
        if Path::new(&systemd_path).exists() {
            found.push(format!("{service} — {desc}"));
        }
    }
    found
}

/// Apply a system performance profile (CPU governor + VM swappiness).
pub fn apply_performance_profile(profile: PerformanceProfile, dry_run: bool) -> io::Result<()> {
    let gov = profile.cpu_governor();
    let swap = profile.swappiness();

    if command_exists("cpupower") || dry_run {
        let args = vec![
            "cpupower".to_string(),
            "frequency-set".to_string(),
            "-g".to_string(),
            gov.to_string(),
        ];
        run_or_preview("sudo", &args, &[], dry_run)?;
    } else {
        println!("[omni] tip: install `cpupower` to toggle CPU governor to '{gov}'.");
    }

    let sysctl_args = vec![
        "sysctl".to_string(),
        "-w".to_string(),
        format!("vm.swappiness={swap}"),
    ];
    if command_exists("sysctl") || dry_run {
        run_or_preview("sudo", &sysctl_args, &[], dry_run)?;
    }

    println!("[omni] performance profile set to '{}'", profile.as_str());
    Ok(())
}

/// Manage host firewall through UFW (deny incoming by default, allow outgoing).
pub fn firewall_action(action: &str, dry_run: bool) -> io::Result<()> {
    if !dry_run && !command_exists("ufw") {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "'ufw' is not installed. Run `distro/install-omni.sh` on Linux or pass --dry-run.",
        ));
    }

    match action {
        "status" => run_or_preview("sudo", &["ufw".to_string(), "status".to_string(), "verbose".to_string()], &[], dry_run),
        "enable" | "lockdown" => {
            run_or_preview("sudo", &["ufw".to_string(), "default".to_string(), "deny".to_string(), "incoming".to_string()], &[], dry_run)?;
            run_or_preview("sudo", &["ufw".to_string(), "default".to_string(), "allow".to_string(), "outgoing".to_string()], &[], dry_run)?;
            run_or_preview("sudo", &["ufw".to_string(), "--force".to_string(), "enable".to_string()], &[], dry_run)
        }
        "disable" => run_or_preview("sudo", &["ufw".to_string(), "disable".to_string()], &[], dry_run),
        other => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unknown firewall action '{other}' (expected status|enable|disable)"),
        )),
    }
}

/// Disable known telemetry services on Debian/Ubuntu-based Linux hosts.
pub fn strip_telemetry(dry_run: bool) -> io::Result<()> {
    let services = ["whoopsie", "apport"];
    for svc in services {
        let args = vec![
            "systemctl".to_string(),
            "disable".to_string(),
            "--now".to_string(),
            svc.to_string(),
        ];
        if dry_run || command_exists("systemctl") {
            let _ = run_or_preview("sudo", &args, &[], dry_run);
        }
    }
    println!("[omni] telemetry cleanup complete.");
    Ok(())
}
