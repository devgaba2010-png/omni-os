use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;

use omni_control::{collect_snapshot, kill_process, list_processes};
use omni_core::{AppRegistry, AppRuntime, OmniPaths, PermissionProfile, RuntimeReport};
use omni_runtimes::{install_universal, launch_app, InstallOptions};

const UI_HTML: &str = include_str!("ui.html");

/// Start the OmniOS Control Center GUI server and open it in an app window.
pub fn start_gui(port: u16, dry_run: bool, open_browser: bool) -> io::Result<()> {
    let bind_addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&bind_addr)?;
    let actual_port = listener.local_addr()?.port();
    let url = format!("http://127.0.0.1:{actual_port}");

    println!("=== OmniOS Control Center ===");
    println!("Listening at {url}  (Press Ctrl+C to stop)");
    if dry_run {
        println!("Mode: --dry-run (safe preview)");
    }

    if open_browser {
        open_app_window(&url);
    }

    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                if let Err(err) = handle_connection(s, dry_run) {
                    eprintln!("[omni-gui] {err}");
                }
            }
            Err(err) => eprintln!("[omni-gui accept error] {err}"),
        }
    }
    Ok(())
}

fn open_app_window(url: &str) {
    #[cfg(windows)]
    {
        // Prefer Edge app mode for a clean frameless window; fall back to default browser.
        let edge_ok = Command::new("cmd")
            .args(["/C", "start", "", "msedge", &format!("--app={url}")])
            .spawn()
            .is_ok();
        if !edge_ok {
            let _ = Command::new("cmd")
                .args(["/C", "start", "", url])
                .spawn();
        }
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
}

fn handle_connection(mut stream: TcpStream, dry_run: bool) -> io::Result<()> {
    let mut buf = [0u8; 8192];
    let n = stream.read(&mut buf)?;
    if n == 0 {
        return Ok(());
    }
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let raw_path = parts.next().unwrap_or("/");
    let (path, query) = match raw_path.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_path, ""),
    };

    let (status, content_type, body) = match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => ("200 OK", "text/html; charset=utf-8", UI_HTML.to_string()),
        ("GET", "/api/status") => ("200 OK", "application/json", api_status_json()),
        ("GET", "/api/doctor") => ("200 OK", "application/json", api_doctor_json()),
        ("GET", "/api/apps") => ("200 OK", "application/json", api_apps_json()),
        ("GET", "/api/processes") => ("200 OK", "application/json", api_processes_json()),
        ("POST", "/api/install") => api_install(query, dry_run),
        ("POST", "/api/launch") => api_launch(query, dry_run),
        ("POST", "/api/remove") => api_remove(query),
        ("POST", "/api/kill") => api_kill(query, dry_run),
        _ => ("404 Not Found", "application/json", r#"{"error":"not found"}"#.to_string()),
    };

    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn api_status_json() -> String {
    let s = collect_snapshot();
    let findings: Vec<String> = s.telemetry_findings.iter().map(|f| json_str(f)).collect();
    format!(
        r#"{{"os":{},"arch":{},"hostname":{},"memory_summary":{},"memory_used_bytes":{},"memory_total_bytes":{},"uptime_summary":{},"uptime_seconds":{},"telemetry":[{}]}}"#,
        json_str(&s.os),
        json_str(&s.arch),
        json_str(&s.hostname),
        json_str(&s.memory_summary),
        s.memory_used_bytes,
        s.memory_total_bytes,
        json_str(&s.uptime_summary),
        s.uptime_seconds,
        findings.join(",")
    )
}

fn api_doctor_json() -> String {
    let r = RuntimeReport::probe();
    format!(
        r#"{{"os":{},"wine":{},"proton":{},"dxvk_hint":{},"gamemode":{},"mangohud":{},"waydroid":{},"adb":{},"flatpak":{},"firejail":{},"bwrap":{},"ufw":{}}}"#,
        json_str(&r.os),
        r.wine,
        r.proton,
        r.dxvk_hint,
        r.gamemode,
        r.mangohud,
        r.waydroid,
        r.adb,
        r.flatpak,
        r.firejail,
        r.bwrap,
        r.ufw
    )
}

fn api_apps_json() -> String {
    let paths = OmniPaths::discover();
    let reg = match AppRegistry::load(paths) {
        Ok(r) => r,
        Err(e) => return format!(r#"{{"error":{}}}"#, json_str(&e.to_string())),
    };
    let items: Vec<String> = reg
        .apps
        .iter()
        .map(|a| {
            format!(
                r#"{{"id":{},"name":{},"runtime":{},"target":{},"profile":{},"gamemode":{}}}"#,
                json_str(&a.id),
                json_str(&a.name),
                json_str(a.runtime.as_str()),
                json_str(&a.target),
                json_str(a.profile.as_str()),
                a.gamemode
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn api_processes_json() -> String {
    let procs = list_processes(60);
    let items: Vec<String> = procs
        .iter()
        .map(|p| {
            format!(
                r#"{{"pid":{},"name":{},"memory":{}}}"#,
                p.pid,
                json_str(&p.name),
                json_str(&p.memory)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn api_install(query: &str, dry_run: bool) -> (&'static str, &'static str, String) {
    let target = match get_query_param(query, "target") {
        Some(t) if !t.trim().is_empty() => t,
        _ => return ("400 Bad Request", "application/json", r#"{"error":"missing target"}"#.to_string()),
    };
    let name = get_query_param(query, "name").filter(|s| !s.trim().is_empty());
    let profile = get_query_param(query, "profile")
        .map(|p| PermissionProfile::from_str_lossy(&p))
        .unwrap_or(PermissionProfile::FullAccess);
    let is_game = get_query_param(query, "game")
        .map(|g| g == "1" || g == "true")
        .unwrap_or(false);
    let effective_dry = get_query_param(query, "dry_run")
        .map(|d| d == "1" || d == "true")
        .unwrap_or(dry_run);

    let paths = OmniPaths::discover();
    let opts = InstallOptions {
        target,
        name,
        runtime: if is_game { Some(AppRuntime::WindowsGame) } else { None },
        profile,
        gamemode: is_game,
        dry_run: effective_dry,
    };

    match install_universal(&paths, &opts) {
        Ok(entry) => {
            if !effective_dry {
                if let Ok(mut reg) = AppRegistry::load(paths) {
                    reg.upsert(entry.clone());
                    let _ = reg.save();
                }
            }
            (
                "200 OK",
                "application/json",
                format!(
                    r#"{{"ok":true,"dry_run":{},"id":{},"name":{},"runtime":{}}}"#,
                    effective_dry,
                    json_str(&entry.id),
                    json_str(&entry.name),
                    json_str(entry.runtime.as_str())
                ),
            )
        }
        Err(err) => (
            "500 Internal Server Error",
            "application/json",
            format!(r#"{{"ok":false,"error":{}}}"#, json_str(&err.to_string())),
        ),
    }
}

fn api_launch(query: &str, dry_run: bool) -> (&'static str, &'static str, String) {
    let id = match get_query_param(query, "id") {
        Some(v) => v,
        None => return ("400 Bad Request", "application/json", r#"{"error":"missing id"}"#.to_string()),
    };
    let paths = OmniPaths::discover();
    let reg = match AppRegistry::load(paths) {
        Ok(r) => r,
        Err(e) => return ("500 Internal Server Error", "application/json", format!(r#"{{"error":{}}}"#, json_str(&e.to_string()))),
    };
    let entry = match reg.find(&id) {
        Some(e) => e,
        None => return ("404 Not Found", "application/json", r#"{"error":"app not found"}"#.to_string()),
    };
    match launch_app(entry, &[], dry_run) {
        Ok(()) => ("200 OK", "application/json", format!(r#"{{"ok":true,"dry_run":{}}}"#, dry_run)),
        Err(e) => ("500 Internal Server Error", "application/json", format!(r#"{{"ok":false,"error":{}}}"#, json_str(&e.to_string()))),
    }
}

fn api_remove(query: &str) -> (&'static str, &'static str, String) {
    let id = match get_query_param(query, "id") {
        Some(v) => v,
        None => return ("400 Bad Request", "application/json", r#"{"error":"missing id"}"#.to_string()),
    };
    let paths = OmniPaths::discover();
    let mut reg = match AppRegistry::load(paths) {
        Ok(r) => r,
        Err(e) => return ("500 Internal Server Error", "application/json", format!(r#"{{"error":{}}}"#, json_str(&e.to_string()))),
    };
    match reg.remove(&id) {
        Some(_) => {
            let _ = reg.save();
            ("200 OK", "application/json", r#"{"ok":true}"#.to_string())
        }
        None => ("404 Not Found", "application/json", r#"{"error":"app not found"}"#.to_string()),
    }
}

fn api_kill(query: &str, dry_run: bool) -> (&'static str, &'static str, String) {
    let pid: u32 = match get_query_param(query, "pid").and_then(|v| v.parse().ok()) {
        Some(p) => p,
        None => return ("400 Bad Request", "application/json", r#"{"error":"invalid pid"}"#.to_string()),
    };
    match kill_process(pid, dry_run) {
        Ok(()) => ("200 OK", "application/json", format!(r#"{{"ok":true,"dry_run":{}}}"#, dry_run)),
        Err(e) => ("500 Internal Server Error", "application/json", format!(r#"{{"ok":false,"error":{}}}"#, json_str(&e.to_string()))),
    }
}

fn get_query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(url_decode(v));
            }
        }
    }
    None
}

fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
