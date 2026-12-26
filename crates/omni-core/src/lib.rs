use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Target platform/runtime of an installed app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppRuntime {
    WindowsExe,
    WindowsGame,
    AndroidApk,
    LinuxAppImage,
    LinuxFlatpak,
    LinuxNative,
}

impl AppRuntime {
    pub fn as_str(&self) -> &'static str {
        match self {
            AppRuntime::WindowsExe => "windows-wine",
            AppRuntime::WindowsGame => "windows-proton",
            AppRuntime::AndroidApk => "android-waydroid",
            AppRuntime::LinuxAppImage => "linux-appimage",
            AppRuntime::LinuxFlatpak => "linux-flatpak",
            AppRuntime::LinuxNative => "linux-native",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim() {
            "windows-wine" => AppRuntime::WindowsExe,
            "windows-proton" => AppRuntime::WindowsGame,
            "android-waydroid" => AppRuntime::AndroidApk,
            "linux-appimage" => AppRuntime::LinuxAppImage,
            "linux-flatpak" => AppRuntime::LinuxFlatpak,
            _ => AppRuntime::LinuxNative,
        }
    }

    /// Infer the right runtime from a file path or package ID.
    pub fn detect_from_target(target: &str) -> Self {
        let lower = target.to_ascii_lowercase();
        if lower.ends_with(".apk") || lower.ends_with(".xapk") {
            AppRuntime::AndroidApk
        } else if lower.ends_with(".exe") || lower.ends_with(".msi") {
            AppRuntime::WindowsExe
        } else if lower.ends_with(".appimage") {
            AppRuntime::LinuxAppImage
        } else if target.contains('.') && !Path::new(target).exists() && target.split('.').count() >= 3 {
            AppRuntime::LinuxFlatpak
        } else {
            AppRuntime::LinuxNative
        }
    }
}

/// User-controlled permission preset attached to an app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionProfile {
    /// Full access to filesystem, network, GPU, and audio.
    FullAccess,
    /// Isolated home prefix / container, no host root access.
    Sandboxed,
    /// Network disabled (offline mode).
    Offline,
    /// No direct GPU acceleration (software rendering).
    NoGpu,
}

impl PermissionProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            PermissionProfile::FullAccess => "full-access",
            PermissionProfile::Sandboxed => "sandboxed",
            PermissionProfile::Offline => "offline",
            PermissionProfile::NoGpu => "no-gpu",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "sandboxed" | "sandbox" => PermissionProfile::Sandboxed,
            "offline" => PermissionProfile::Offline,
            "no-gpu" | "nogpu" => PermissionProfile::NoGpu,
            _ => PermissionProfile::FullAccess,
        }
    }
}

/// Entry stored in the OmniOS universal app registry.
#[derive(Debug, Clone)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub runtime: AppRuntime,
    /// Executable path, APK package name, Flatpak app ID, or binary name.
    pub target: String,
    /// Optional isolated prefix directory (e.g., Wine/Proton prefix).
    pub prefix_dir: Option<String>,
    pub profile: PermissionProfile,
    pub gamemode: bool,
}

impl AppEntry {
    fn sanitize(field: &str) -> String {
        field.replace(['\t', '\r', '\n'], " ")
    }

    fn to_tsv_line(&self) -> String {
        let prefix = self.prefix_dir.as_deref().unwrap_or("-");
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            Self::sanitize(&self.id),
            Self::sanitize(&self.name),
            self.runtime.as_str(),
            Self::sanitize(&self.target),
            Self::sanitize(prefix),
            self.profile.as_str(),
            if self.gamemode { "1" } else { "0" }
        )
    }

    fn from_tsv_line(line: &str) -> Option<Self> {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 7 {
            return None;
        }
        let prefix_dir = if parts[4] == "-" || parts[4].is_empty() {
            None
        } else {
            Some(parts[4].to_string())
        };
        Some(Self {
            id: parts[0].to_string(),
            name: parts[1].to_string(),
            runtime: AppRuntime::from_str_lossy(parts[2]),
            target: parts[3].to_string(),
            prefix_dir,
            profile: PermissionProfile::from_str_lossy(parts[5]),
            gamemode: parts[6] == "1",
        })
    }
}

/// Paths managed by OmniOS inside the user's home directory.
#[derive(Debug, Clone)]
pub struct OmniPaths {
    pub root: PathBuf,
    pub registry_file: PathBuf,
    pub wine_prefixes: PathBuf,
    pub appimages: PathBuf,
    pub android_apks: PathBuf,
    pub config_file: PathBuf,
}

impl OmniPaths {
    pub fn discover() -> Self {
        let base = if let Ok(xdg) = env::var("XDG_DATA_HOME") {
            PathBuf::from(xdg).join("omni-os")
        } else if let Ok(home) = env::var("HOME") {
            PathBuf::from(home).join(".local").join("share").join("omni-os")
        } else if let Ok(appdata) = env::var("LOCALAPPDATA") {
            PathBuf::from(appdata).join("omni-os")
        } else {
            PathBuf::from(".omni-os")
        };

        Self {
            registry_file: base.join("apps.tsv"),
            wine_prefixes: base.join("prefixes"),
            appimages: base.join("appimages"),
            android_apks: base.join("apks"),
            config_file: base.join("omni.conf"),
            root: base,
        }
    }

    pub fn ensure_dirs(&self) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        fs::create_dir_all(&self.wine_prefixes)?;
        fs::create_dir_all(&self.appimages)?;
        fs::create_dir_all(&self.android_apks)?;
        Ok(())
    }
}

/// Simple TSV-backed universal app registry (zero external dependencies, human-editable).
pub struct AppRegistry {
    paths: OmniPaths,
    pub apps: Vec<AppEntry>,
}

impl AppRegistry {
    pub fn load(paths: OmniPaths) -> io::Result<Self> {
        let mut apps = Vec::new();
        if paths.registry_file.exists() {
            let content = fs::read_to_string(&paths.registry_file)?;
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                if let Some(entry) = AppEntry::from_tsv_line(trimmed) {
                    apps.push(entry);
                }
            }
        }
        Ok(Self { paths, apps })
    }

    pub fn save(&self) -> io::Result<()> {
        self.paths.ensure_dirs()?;
        let mut out = String::from("# id\tname\truntime\ttarget\tprefix\tprofile\tgamemode\n");
        for app in &self.apps {
            out.push_str(&app.to_tsv_line());
            out.push('\n');
        }
        fs::write(&self.paths.registry_file, out)
    }

    pub fn upsert(&mut self, entry: AppEntry) {
        if let Some(existing) = self.apps.iter_mut().find(|a| a.id == entry.id) {
            *existing = entry;
        } else {
            self.apps.push(entry);
        }
    }

    pub fn find(&self, query: &str) -> Option<&AppEntry> {
        let q = query.to_ascii_lowercase();
        self.apps
            .iter()
            .find(|a| a.id.to_ascii_lowercase() == q || a.name.to_ascii_lowercase() == q)
            .or_else(|| {
                self.apps
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().contains(&q) || a.id.to_ascii_lowercase().contains(&q))
            })
    }

    pub fn remove(&mut self, id_or_name: &str) -> Option<AppEntry> {
        let q = id_or_name.to_ascii_lowercase();
        let idx = self
            .apps
            .iter()
            .position(|a| a.id.to_ascii_lowercase() == q || a.name.to_ascii_lowercase() == q)?;
        Some(self.apps.remove(idx))
    }

    pub fn paths(&self) -> &OmniPaths {
        &self.paths
    }
}

/// Convert a file name or app name into a clean lowercase ID slug.
pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        "app".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Check if an executable exists on PATH without spawning a shell.
pub fn command_exists(name: &str) -> bool {
    let path_var = match env::var_os("PATH") {
        Some(p) => p,
        None => return false,
    };
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return true;
        }
        #[cfg(windows)]
        {
            for ext in ["exe", "cmd", "bat"] {
                let with_ext = dir.join(format!("{name}.{ext}"));
                if with_ext.is_file() {
                    return true;
                }
            }
        }
    }
    false
}

/// Build a readable preview string of a `Command`.
pub fn format_command(program: &str, args: &[String]) -> String {
    if args.is_empty() {
        program.to_string()
    } else {
        format!("{} {}", program, args.join(" "))
    }
}

/// Execute a command or just print it when `dry_run` is enabled.
pub fn run_or_preview(program: &str, args: &[String], envs: &[(String, String)], dry_run: bool) -> io::Result<()> {
    let cmd_str = format_command(program, args);
    if !envs.is_empty() {
        let env_str: Vec<String> = envs.iter().map(|(k, v)| format!("{k}={v}")).collect();
        println!("[omni] env: {}", env_str.join(" "));
    }
    if dry_run {
        println!("[dry-run] {cmd_str}");
        return Ok(());
    }
    println!("[omni] exec: {cmd_str}");
    let mut cmd = Command::new(program);
    cmd.args(args);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let status = cmd.status()?;
    if !status.success() {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("command exited with status {status}: {cmd_str}"),
        ));
    }
    Ok(())
}

/// Probe host capabilities for Windows, Android, and Linux app compatibility.
#[derive(Debug, Clone)]
pub struct RuntimeReport {
    pub os: String,
    pub wine: bool,
    pub proton: bool,
    pub dxvk_hint: bool,
    pub gamemode: bool,
    pub mangohud: bool,
    pub waydroid: bool,
    pub adb: bool,
    pub flatpak: bool,
    pub firejail: bool,
    pub bwrap: bool,
    pub ufw: bool,
}

impl RuntimeReport {
    pub fn probe() -> Self {
        let os = format!("{} ({})", env::consts::OS, env::consts::ARCH);
        let wine = command_exists("wine") || command_exists("wine64");
        let proton = command_exists("umu-run") || command_exists("proton") || Path::new("/usr/share/steam/compatibilitytools.d").exists();
        let dxvk_hint = command_exists("dxvk-setup") || command_exists("winetricks") || proton;
        let gamemode = command_exists("gamemoderun");
        let mangohud = command_exists("mangohud");
        let waydroid = command_exists("waydroid");
        let adb = command_exists("adb");
        let flatpak = command_exists("flatpak");
        let firejail = command_exists("firejail");
        let bwrap = command_exists("bwrap");
        let ufw = command_exists("ufw");

        Self {
            os,
            wine,
            proton,
            dxvk_hint,
            gamemode,
            mangohud,
            waydroid,
            adb,
            flatpak,
            firejail,
            bwrap,
            ufw,
        }
    }
}
