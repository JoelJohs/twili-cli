use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::{generate, Shell as CompletionShell};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use twili::manifest::DotfileEntry;
use twili::{desktop, gamer, hypr, install, lyrics, scheme, shell, stats, theme, update, wallpaper};

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Es,
    En,
}

#[derive(Parser, Debug)]
#[command(name = "twili", version, about = "Twili desktop orchestrator and shell manager")]
struct Cli {
    #[arg(short, long, global = true, value_enum)]
    lang: Option<Lang>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Diagnose system dependencies and desktop health
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Monitor Hyprland windows and pause wallpaper to conserve GPU/battery
    Guard,
    /// Wallpaper operations
    Wallpaper {
        #[command(subcommand)]
        action: WallpaperCommands,
    },
    /// Battery status and charge threshold management
    Battery {
        #[command(subcommand)]
        action: Option<BatteryCommands>,
    },
    /// Theme and color palette management
    Theme {
        #[command(subcommand)]
        action: ThemeCommands,
    },
    /// Inspect divergence between repo dotfiles/manifest and active system
    Delta {
        #[arg(long)]
        json: bool,
    },
    /// Modular multi-repo installer (packages, dotfiles, backups, and hooks)
    Install(install::InstallArgs),
    /// Synchronize twili-cli, twili-dots, and twili shell from remote repositories
    Update {
        #[arg(short, long)]
        dry_run: bool,
        #[arg(short, long)]
        force: bool,
        #[arg(long, hide = true)]
        skip_cli_self_update: bool,
    },
    /// Collect instant hardware telemetry in JSON format
    Stats {
        #[arg(long)]
        json: bool,
        /// Continuously stream JSON telemetry updates at specified interval in seconds (default: 2)
        #[arg(short, long, num_args = 0..=1, default_missing_value = "2.0")]
        watch: Option<f64>,
    },
    /// 1-Click Low-Latency Gamer Mode (disables compositor effects, freezes wallpaper, locks APU to performance)
    Gamer {
        #[command(subcommand)]
        action: GamerCommands,
    },
    /// Fetch and cache synchronized LRC lyrics (offline-first)
    Lyrics {
        #[arg(long)]
        artist: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        album: Option<String>,
        #[arg(long)]
        duration: Option<u64>,
    },
    /// Control Quickshell lifecycle, logs, and IPC
    Shell(shell::ShellArgs),
    /// Toggle a Hyprland special workspace and its configured apps
    Toggle {
        workspace: String,
    },
    /// Hyprland floating window resizer (daemon or one-shot)
    Resizer(hypr::ResizerArgs),
    /// Generate shell completions (fish, bash, zsh)
    Completions {
        #[arg(value_enum)]
        shell: CompletionShell,
    },
    /// Manage ~30 color schemes, flavours, and Material 3 variants
    Scheme {
        #[command(subcommand)]
        action: scheme::SchemeCommands,
    },
    /// Take screenshots (region, freeze, clipboard, notification)
    Screenshot(desktop::ScreenshotArgs),
    /// Toggle screen recording with wf-recorder (region, audio, pause, clipboard)
    Record(desktop::RecordArgs),
    /// Manage cliphist clipboard history via dmenu
    Clipboard(desktop::ClipboardArgs),
    /// Pick or fetch Unicode emojis and Nerd Font glyphs
    Emoji(desktop::EmojiArgs),
}

#[derive(Subcommand, Debug)]
pub enum GamerCommands {
    /// Toggle gamer mode
    Toggle,
    /// Activate gamer mode
    On,
    /// Deactivate gamer mode
    Off,
    /// Re-apply compositor settings after a Hyprland reload (no-op when inactive)
    Refresh,
    /// Get gamer mode status in JSON format
    Status {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum WallpaperCommands {
    /// Watch Hyprland events and pause animated wallpapers when windows are active
    Watch,
    /// Scan wallpaper directory, generate thumbnails and compute palettes
    Scan {
        /// Custom wallpaper directory path
        #[arg(short, long)]
        dir: Option<PathBuf>,
    },
    /// Print wallpaper catalog in JSON format
    List,
    /// Ingest and optimize raw wallpapers into library
    #[command(alias = "convert")]
    Ingest {
        /// Source directory containing raw images/videos (default: ~/Pictures/raw)
        #[arg(short, long)]
        source: Option<PathBuf>,
        /// Destination wallpapers directory (default: ~/Pictures/Wallpapers)
        #[arg(short, long)]
        dest: Option<PathBuf>,
        /// Output progress and summary as JSON
        #[arg(long)]
        json: bool,
    },
    /// Set active wallpaper and apply matching theme
    Set {
        /// Path to wallpaper image or video (omit with --random)
        path: Option<PathBuf>,
        /// Color scheme mode (dark, light, auto)
        #[arg(short, long, default_value = "auto")]
        mode: String,
        /// Material You scheme type (e.g. scheme-tonal-spot, scheme-content, scheme-neutral)
        #[arg(short, long)]
        scheme: Option<String>,
        /// Pick a random wallpaper (>=80% active monitor resolution)
        #[arg(short, long)]
        random: bool,
        /// Print generated JSON scheme without applying wallpaper
        #[arg(short, long)]
        print: bool,
        /// Disable smart dark/light detection; keep current mode
        #[arg(short = 'N', long)]
        no_smart: bool,
    },
    /// Pause active mpvpaper wallpaper via IPC
    Pause,
    /// Resume active mpvpaper wallpaper via IPC (only if active workspace has no windows and gamer mode is off)
    Resume,
    /// Restore last active wallpaper in mpvpaper
    Restore,
    /// Search wallpapers on Wallhaven public API
    Search {
        /// Search query
        #[arg(long)]
        query: String,
        /// Wallhaven categories mask (general/anime/people)
        #[arg(long, default_value = "111")]
        category: String,
        /// Wallhaven purity mask (sfw)
        #[arg(long, default_value = "100")]
        purity: String,
    },
    /// Download a Wallhaven wallpaper and index it
    Download {
        /// Direct HTTPS image URL
        #[arg(long)]
        url: String,
        /// Wallhaven wallpaper ID
        #[arg(long)]
        id: String,
    },
}

#[derive(Subcommand, Debug)]
enum BatteryCommands {
    /// Show current battery status, charge level, and threshold
    Status,
    /// Set charge control threshold (80 or 100)
    Threshold {
        /// Target charge threshold percentage (80 or 100)
        value: u32,
    },
}

#[derive(Subcommand, Debug)]
enum ThemeCommands {
    /// Switch theme mode (dark, light, or auto)
    Mode {
        mode: String,
    },
    /// Apply color scheme preset
    Preset {
        name: String,
    },
    /// Apply a wallpaper-derived color style
    Style {
        name: String,
    },
    /// Preview all color styles with the current wallpaper
    Styles {
        #[arg(long)]
        json: bool,
    },
    /// List fixed color palettes
    Palettes {
        #[arg(long)]
        json: bool,
    },
    /// Derive and apply theme from wallpaper image/video
    Apply {
        #[arg(short, long)]
        wallpaper: Option<PathBuf>,
        #[arg(short, long, default_value = "smart")]
        mode: String,
        #[arg(short, long)]
        scheme: Option<String>,
        #[arg(long, default_value_t = false)]
        no_wallpaper: bool,
    },
}

#[derive(Debug, Deserialize)]
struct Manifest {
    packages: Option<PackagesSection>,
    services: Option<ServicesSection>,
    dotfiles: Option<HashMap<String, DotfileEntry>>,
    directories: Option<DirectoriesSection>,
}

#[derive(Debug, Deserialize)]
struct DirectoriesSection {
    paths: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct PackagesSection {
    pacman: Option<HashMap<String, toml::Value>>,
    aur: Option<HashMap<String, toml::Value>>,
}

#[derive(Debug, Deserialize)]
struct ServicesSection {
    user: Option<HashMap<String, ServiceState>>,
}

#[derive(Debug, Deserialize)]
struct ServiceState {
    enabled: Option<bool>,
    active: Option<bool>,
}

#[derive(serde::Serialize)]
struct DiagnosticCheck {
    category: &'static str,
    item: String,
    expected: String,
    actual: String,
    is_ok: bool,
    detail: String,
    remediation: Option<String>,
}

fn detect_language(explicit: Option<Lang>) -> Lang {
    if let Some(l) = explicit {
        return l;
    }
    let env_lang = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    if env_lang.starts_with("es") {
        Lang::Es
    } else {
        Lang::En
    }
}

fn find_manifest() -> Option<PathBuf> {
    let state_dots = update::expand_target_path("$XDG_STATE_HOME/twili/repos/twili-dots/packages.toml");
    if state_dots.is_file() {
        return Some(state_dots);
    }
    // Look in current dir (or sibling ../twili-dots), then canonicalized executable ancestors, then /usr/share/twili.
    for start in [
        std::env::current_dir().ok(),
        std::env::current_exe().ok().and_then(|p| fs::canonicalize(p).ok()),
    ]
    .into_iter()
    .flatten()
    {
        let mut dir = if start.is_file() {
            start.parent().map(Path::to_path_buf).unwrap_or(start)
        } else {
            start
        };
        loop {
            for candidate in [
                dir.join("packages.toml"),
                dir.join("twili-dots").join("packages.toml"),
            ] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            if !dir.pop() {
                break;
            }
        }
    }
    let system_path = PathBuf::from("/usr/share/twili/packages.toml");
    if system_path.is_file() {
        Some(system_path)
    } else {
        None
    }
}

fn get_installed_packages() -> std::collections::HashSet<String> {
    let mut pkgs = std::collections::HashSet::new();
    let pacman_local = Path::new("/var/lib/pacman/local");
    if let Ok(entries) = fs::read_dir(pacman_local) {
        for entry in entries.flatten() {
            if let Ok(file_type) = entry.file_type() {
                if file_type.is_dir() {
                    if let Some(dir_name) = entry.file_name().to_str() {
                        // Package dirs are named `<pkgname>-<version>-<pkgrel>`
                        // Extract package name by stripping the last two hyphen-separated parts
                        let parts: Vec<&str> = dir_name.rsplitn(3, '-').collect();
                        if parts.len() == 3 {
                            pkgs.insert(parts[2].to_string());
                        }
                    }
                }
            }
        }
    }
    pkgs
}

fn is_service_active(svc: &str) -> bool {
    Command::new("systemctl")
        .args(["--user", "is-active", svc])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn is_service_enabled(svc: &str) -> bool {
    Command::new("systemctl")
        .args(["--user", "is-enabled", svc])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn check_materialized(target: &Path, lang: Lang) -> (bool, String) {
    if target.exists() {
        (true, "OK".into())
    } else {
        let msg = match lang {
            Lang::Es => format!("Destino no existe: {}", target.display()),
            Lang::En => format!("Target does not exist: {}", target.display()),
        };
        (false, msg)
    }
}

pub fn check_wifi_powersave_conf(path: &Path) -> bool {
    let Ok(raw) = fs::read_to_string(path) else {
        return false;
    };
    raw.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with(';'))
        .any(|l| {
            l.split_once('=')
                .map(|(k, v)| k.trim() == "wifi.powersave" && v.trim() == "2")
                .unwrap_or(false)
        })
}

fn collect_relative_files(root: &Path, base: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = fs::symlink_metadata(&p) else { continue };
        if meta.is_dir() {
            collect_relative_files(&p, base, out);
        } else if let Ok(rel) = p.strip_prefix(base) {
            out.push(rel.to_path_buf());
        }
    }
}

/// True when the deployed target no longer matches the repo source.
fn dotfile_differs(repo_src: &Path, target: &Path) -> bool {
    if repo_src.is_file() {
        return fs::read(repo_src).ok() != fs::read(target).ok();
    }
    if repo_src.is_dir() {
        let mut rels = Vec::new();
        collect_relative_files(repo_src, repo_src, &mut rels);
        return rels.iter().any(|rel| {
            fs::read(repo_src.join(rel)).ok() != fs::read(target.join(rel)).ok()
        });
    }
    false
}

fn run_doctor(lang: Lang, json: bool) {
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            let err = match lang {
                Lang::Es => "Error: No se encontró el archivo packages.toml en el repositorio ni en /usr/share/twili/",
                Lang::En => "Error: packages.toml not found in repository or /usr/share/twili/",
            };
            eprintln!("\x1b[31m{}\x1b[0m", err);
            std::process::exit(1);
        }
    };

    let content = match fs::read_to_string(&manifest_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("\x1b[31mError reading {}: {}\x1b[0m", manifest_path.display(), e);
            std::process::exit(1);
        }
    };

    let manifest: Manifest = match toml::from_str(&content) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("\x1b[31mError parsing {}: {}\x1b[0m", manifest_path.display(), e);
            std::process::exit(1);
        }
    };

    let mut checks: Vec<DiagnosticCheck> = Vec::new();
    let installed_pkgs = get_installed_packages();

    // 1. Pacman packages
    if let Some(pkgs) = manifest.packages.as_ref().and_then(|p| p.pacman.as_ref()) {
        for pkg in pkgs.keys() {
            let installed = installed_pkgs.contains(pkg);
            checks.push(DiagnosticCheck {
                category: "packages",
                item: format!("pacman:{}", pkg),
                expected: "installed".into(),
                actual: if installed { "installed".into() } else { "not installed".into() },
                is_ok: installed,
                detail: if installed { "OK".into() } else {
                    match lang {
                        Lang::Es => format!("Paquete pacman faltante: {}", pkg),
                        Lang::En => format!("Missing pacman package: {}", pkg),
                    }
                },
                remediation: if installed { None } else { Some(format!("sudo pacman -S {}", pkg)) },
            });
        }
    }

    // 2. AUR packages
    if let Some(pkgs) = manifest.packages.as_ref().and_then(|p| p.aur.as_ref()) {
        for pkg in pkgs.keys() {
            let installed = installed_pkgs.contains(pkg);
            checks.push(DiagnosticCheck {
                category: "packages",
                item: format!("aur:{}", pkg),
                expected: "installed".into(),
                actual: if installed { "installed".into() } else { "not installed".into() },
                is_ok: installed,
                detail: if installed { "OK".into() } else {
                    match lang {
                        Lang::Es => format!("Paquete AUR faltante: {}", pkg),
                        Lang::En => format!("Missing AUR package: {}", pkg),
                    }
                },
                remediation: if installed { None } else { Some(format!("paru -S {}", pkg)) },
            });
        }
    }

    // 3. User services
    if let Some(services) = manifest.services.as_ref().and_then(|s| s.user.as_ref()) {
        for (svc, state) in services {
            if state.active.unwrap_or(false) {
                let active = is_service_active(svc);
                checks.push(DiagnosticCheck {
                    category: "services",
                    item: format!("service:{}:active", svc),
                    expected: "active".into(),
                    actual: if active { "active".into() } else { "inactive".into() },
                    is_ok: active,
                    detail: if active { "OK".into() } else {
                        match lang {
                            Lang::Es => format!("Servicio inactivo: {}", svc),
                            Lang::En => format!("Inactive service: {}", svc),
                        }
                    },
                    remediation: if active { None } else { Some(format!("systemctl --user start {}", svc)) },
                });
            }
            if state.enabled.unwrap_or(false) {
                let enabled = is_service_enabled(svc);
                checks.push(DiagnosticCheck {
                    category: "services",
                    item: format!("service:{}:enabled", svc),
                    expected: "enabled".into(),
                    actual: if enabled { "enabled".into() } else { "disabled".into() },
                    is_ok: enabled,
                    detail: if enabled { "OK".into() } else {
                        match lang {
                            Lang::Es => format!("Servicio deshabilitado: {}", svc),
                            Lang::En => format!("Disabled service: {}", svc),
                        }
                    },
                    remediation: if enabled { None } else { Some(format!("systemctl --user enable {}", svc)) },
                });
            }
        }
    }

    // Legacy wallpaper daemon conflict check (replaced by mpvpaper + twili-wallpaper-guard)
    if is_service_active("skwd-daemon.service") || is_service_enabled("skwd-daemon.service") {
        checks.push(DiagnosticCheck {
            category: "services",
            item: "service:skwd-daemon.service:conflict".into(),
            expected: "disabled/inactive".into(),
            actual: "active/enabled".into(),
            is_ok: false,
            detail: match lang {
                Lang::Es => "Servicio legado skwd-daemon.service activo (compite con mpvpaper)".into(),
                Lang::En => "Legacy skwd-daemon.service is active/enabled (conflicts with mpvpaper)".into(),
            },
            remediation: Some("systemctl --user disable --now skwd-daemon.service".into()),
        });
    }

    // 4. Dotfiles (twili-dots packages.toml + twili manifest.toml)
    let dots_root = manifest_path.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut dotfile_entries: Vec<(PathBuf, DotfileEntry)> = manifest
        .dotfiles
        .unwrap_or_default()
        .into_values()
        .map(|e| (dots_root.clone(), e))
        .collect();

    let shell_manifest_path = [
        update::expand_target_path("$XDG_STATE_HOME/twili/repos/twili/manifest.toml"),
        manifest_path
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("twili/manifest.toml"))
            .unwrap_or_default(),
    ]
    .into_iter()
    .find(|p| p.is_file());

    if let Some(sp) = shell_manifest_path {
        if let Ok(raw) = fs::read_to_string(&sp) {
            if let Ok(parsed) = toml::from_str::<Manifest>(&raw) {
                let shell_root = sp.parent().map(Path::to_path_buf).unwrap_or_default();
                if let Some(df) = parsed.dotfiles {
                    dotfile_entries.extend(df.into_values().map(|e| (shell_root.clone(), e)));
                }
            }
        }
    }

    let state_root = update::expand_target_path("$XDG_STATE_HOME/twili");
    let sync_state_file = state_root.join("sync-state.json");
    let sync_state_parsed = fs::read_to_string(&sync_state_file)
        .ok()
        .and_then(|s| serde_json::from_str::<update::SyncState>(&s).ok());
    let sync_state = sync_state_parsed.clone().unwrap_or_default();

    for (repo_root, entry) in dotfile_entries {
        if !install::is_component_enabled(
            entry.component.as_deref(),
            entry.optional,
            &sync_state.enabled_components,
            &sync_state.disabled_components,
        ) {
            continue;
        }
        let target_path = update::expand_target_path(&entry.target);
        let (exists_ok, msg) = check_materialized(&target_path, lang);
        let src_path = repo_root.join(&entry.source);
        let divergent = exists_ok && src_path.exists() && dotfile_differs(&src_path, &target_path);
        let ok = exists_ok && !divergent;
        let actual = if !exists_ok {
            "missing"
        } else if divergent {
            "divergent"
        } else {
            "materialized"
        };
        let detail = if divergent {
            match lang {
                Lang::Es => format!("El contenido en {} difiere del repositorio", target_path.display()),
                Lang::En => format!("Content at {} differs from repository", target_path.display()),
            }
        } else {
            msg
        };
        let remediation = if ok {
            None
        } else if entry.privileged {
            Some(match lang {
                Lang::Es => "Requiere sincronización privilegiada: ejecuta 'twili install' (pkexec) o 'install.sh'".into(),
                Lang::En => "Requires privileged sync: run 'twili install' (pkexec) or 'install.sh'".into(),
            })
        } else {
            Some(match lang {
                Lang::Es => "Ejecuta 'twili update' o 'twili delta' para revisar y sincronizar".into(),
                Lang::En => "Run 'twili update' or 'twili delta' to inspect and sync".into(),
            })
        };
        checks.push(DiagnosticCheck {
            category: "dotfiles",
            item: entry.target.clone(),
            expected: entry.source.clone(),
            actual: actual.into(),
            is_ok: ok,
            detail,
            remediation,
        });
    }

    // 4b. Multi-repo state ($XDG_STATE_HOME/twili/repos/* and sync-state.json)
    for repo_name in ["twili-cli", "twili-dots", "twili"] {
        let repo_git = state_root.join("repos").join(repo_name).join(".git");
        let ok = repo_git.is_dir();
        checks.push(DiagnosticCheck {
            category: "repos",
            item: format!("repo:{}", repo_name),
            expected: "cloned".into(),
            actual: if ok { "cloned".into() } else { "missing".into() },
            is_ok: ok,
            detail: if ok {
                "OK".into()
            } else {
                format!("Repositorio no inicializado: {}", repo_git.display())
            },
            remediation: if ok {
                None
            } else {
                Some("Ejecuta '~/Twili/twili/install.sh' para inicializar los repositorios".into())
            },
        });
    }

    let sync_ok = sync_state_parsed.is_some();
    checks.push(DiagnosticCheck {
        category: "repos",
        item: "sync_state".into(),
        expected: "valid json".into(),
        actual: if sync_ok { "valid".into() } else { "missing/invalid".into() },
        is_ok: sync_ok,
        detail: if sync_ok {
            "OK".into()
        } else {
            format!("Estado inválido o ausente: {}", sync_state_file.display())
        },
        remediation: if sync_ok {
            None
        } else {
            Some("Ejecuta 'twili update' o 'install.sh' para regenerar sync-state.json".into())
        },
    });

    // 5. Btrfs snapshots directory
    let snapshots_dir = Path::new("/.snapshots");
    let snap_ok = snapshots_dir.is_dir();
    let snap_detail = if snap_ok {
        match lang {
            Lang::Es => "Directorio de snapshots accesible en /.snapshots".into(),
            Lang::En => "Snapshots directory accessible at /.snapshots".into(),
        }
    } else {
        match lang {
            Lang::Es => "Directorio de snapshots inaccesible o inexistente: /.snapshots".into(),
            Lang::En => "Snapshots directory missing or inaccessible: /.snapshots".into(),
        }
    };
    checks.push(DiagnosticCheck {
        category: "system",
        item: "btrfs_snapshots".into(),
        expected: "directory accessible".into(),
        actual: if snap_ok { "accessible".into() } else { "not accessible".into() },
        is_ok: snap_ok,
        detail: snap_detail,
        remediation: if snap_ok { None } else {
            match lang {
                Lang::Es => Some("Asegúrate de que Btrfs esté montado y /.snapshots exista".into()),
                Lang::En => Some("Ensure Btrfs is mounted and /.snapshots exists".into()),
            }
        },
    });

    // 5b. NetworkManager Wi-Fi powersave (solo si el componente opcional network está activo)
    if install::is_component_enabled(
        Some("network"),
        true,
        &sync_state.enabled_components,
        &sync_state.disabled_components,
    ) {
        let nm_conf = Path::new("/etc/NetworkManager/conf.d/wifi-powersave-off.conf");
        let wifi_ok = check_wifi_powersave_conf(nm_conf);
        checks.push(DiagnosticCheck {
            category: "network",
            item: "wifi_powersave".into(),
            expected: "wifi.powersave = 2".into(),
            actual: if wifi_ok { "wifi.powersave = 2".into() } else { "default / missing".into() },
            is_ok: wifi_ok,
            detail: if wifi_ok {
                "OK".into()
            } else {
                match lang {
                    Lang::Es => "Falta /etc/NetworkManager/conf.d/wifi-powersave-off.conf (puede causar microcortes Wi-Fi)".into(),
                    Lang::En => "Missing /etc/NetworkManager/conf.d/wifi-powersave-off.conf (may cause Wi-Fi micro-drops)".into(),
                }
            },
            remediation: if wifi_ok {
                None
            } else {
                Some("twili install --enable-components network  # o: sudo install -Dm0644 \"${XDG_STATE_HOME:-$HOME/.local/state}/twili/repos/twili-dots/networkmanager/wifi-powersave-off.conf\" /etc/NetworkManager/conf.d/wifi-powersave-off.conf && sudo nmcli general reload".into())
            },
        });
    }

    // 6. User directories
    if let Some(dirs) = manifest.directories.as_ref().and_then(|d| d.paths.as_ref()) {
        for p in dirs {
            let dir_path = update::expand_target_path(p);
            let is_ok = dir_path.is_dir();
            checks.push(DiagnosticCheck {
                category: "directory",
                item: p.clone(),
                expected: "directory exists".into(),
                actual: if is_ok { "directory exists".into() } else { "missing".into() },
                is_ok,
                detail: dir_path.to_string_lossy().into_owned(),
                remediation: if is_ok { None } else {
                    match lang {
                        Lang::Es => Some("Ejecuta 'twili install' para crear los directorios".into()),
                        Lang::En => Some("Run 'twili install' to create missing directories".into()),
                    }
                },
            });
        }
    }

    if json {
        let ok_count = checks.iter().filter(|c| c.is_ok).count();
        let failed_count = checks.len().saturating_sub(ok_count);
        let payload = serde_json::json!({
            "total": checks.len(),
            "ok": ok_count,
            "failed": failed_count,
            "checks": checks,
        });
        println!("{}", serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into()));
        if failed_count > 0 {
            std::process::exit(1);
        }
        return;
    }

    // Output formatting
    let (title, col_cat, col_item, col_exp, col_act) = match lang {
        Lang::Es => ("Diagnóstico del Sistema Twili (Doctor)", "Categoría", "Componente", "Esperado", "Actual"),
        Lang::En => ("Twili System Diagnostics (Doctor)", "Category", "Component", "Expected", "Actual"),
    };

    println!("\n  \x1b[1;36m{}\x1b[0m\n", title);
    println!("  {:<12} {:<38} {:<20} {:<15}", col_cat, col_item, col_exp, col_act);
    println!("  {}", "─".repeat(88));

    let mut failed: Vec<&DiagnosticCheck> = Vec::new();
    for c in &checks {
        let (icon, color) = if c.is_ok {
            ("✔", "\x1b[32m")
        } else {
            failed.push(c);
            ("✖", "\x1b[31m")
        };
        let short_item = if c.item.chars().count() > 36 {
            format!("{}…", c.item.chars().take(35).collect::<String>())
        } else {
            c.item.clone()
        };
        println!("  {:<12} {:<38} {:<20} {}{:<2} {}\x1b[0m", c.category, short_item, c.expected, color, icon, c.actual);
    }
    println!("  {}", "─".repeat(88));

    let total = checks.len();
    if failed.is_empty() {
        let ok_summary = match lang {
            Lang::Es => format!("✔ Todos los componentes ({}/{}) están saludables.", total, total),
            Lang::En => format!("✔ All components ({}/{}) are healthy.", total, total),
        };
        println!("\n  \x1b[1;32m{}\x1b[0m\n", ok_summary);
    } else {
        let fail_count = failed.len();
        let fail_summary = match lang {
            Lang::Es => format!("✖ {} de {} componentes requieren atención:", fail_count, total),
            Lang::En => format!("✖ {} of {} components require attention:", fail_count, total),
        };
        println!("\n  \x1b[1;31m{}\x1b[0m", fail_summary);
        for f in failed {
            println!("    • \x1b[1m{}\x1b[0m: {}", f.item, f.detail);
            if let Some(rem) = &f.remediation {
                let hint_label = match lang {
                    Lang::Es => "Sugerencia",
                    Lang::En => "Remediation",
                };
                println!("      \x1b[33m[{}]\x1b[0m: {}", hint_label, rem);
            }
        }
        println!();
        std::process::exit(1);
    }
}

fn get_active_workspace_window_count() -> i32 {
    let out = Command::new("hyprctl")
        .args(["activeworkspace", "-j"])
        .output();
    if let Ok(output) = out {
        if output.status.success() {
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                if let Some(w) = val.get("windows").and_then(|v| v.as_i64()) {
                    return w as i32;
                }
            }
        }
    }
    0
}

fn get_hyprland_socket2_path() -> Option<PathBuf> {
    let xdg_runtime = std::env::var("XDG_RUNTIME_DIR")
        .unwrap_or_else(|_| format!("/run/user/{}", unsafe { libc::getuid() }));
    let hypr_dir = PathBuf::from(&xdg_runtime).join("hypr");
    if let Ok(his) = std::env::var("HYPRLAND_INSTANCE_SIGNATURE") {
        let path = hypr_dir.join(his).join(".socket2.sock");
        if path.exists() {
            return Some(path);
        }
    }
    if let Ok(entries) = fs::read_dir(&hypr_dir) {
        for entry in entries.flatten() {
            let candidate = entry.path().join(".socket2.sock");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn is_ac_online() -> bool {
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("AC") || name.starts_with("ADP") {
                if let Ok(s) = fs::read_to_string(entry.path().join("online")) {
                    return s.trim() == "1";
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("BAT") {
                if let Ok(s) = fs::read_to_string(entry.path().join("status")) {
                    let status = s.trim();
                    if status != "Discharging" {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn is_auto_power_profile_enabled() -> bool {
    let state_dir = std::env::var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".local/state")
        });
    let config_path = state_dir.join("twili/config.json");
    if let Ok(content) = fs::read_to_string(config_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
            return val.get("autoPowerProfile").and_then(|v| v.as_bool()).unwrap_or(true);
        }
    }
    true
}

static STOP_GUARD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn handle_guard_signal(_: libc::c_int) {
    STOP_GUARD.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn should_apply_ac_power_profile(auto_enabled: bool, gamer_active: bool) -> bool {
    auto_enabled && !gamer_active
}

fn has_performance_profile() -> bool {
    std::process::Command::new("powerprofilesctl")
        .arg("list")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.contains("performance:"))
        .unwrap_or(false)
}

pub fn target_ac_power_profile(current_ac: bool, has_performance: bool) -> (&'static str, &'static str) {
    match (current_ac, has_performance) {
        (true, true) => ("performance", "Turbo"),
        (false, true) => ("balanced", "Equilibrado"),
        (true, false) => ("balanced", "Equilibrado"),
        (false, false) => ("power-saver", "Ahorro"),
    }
}

pub fn target_blur_passes(current_ac: bool, ac_passes: u32) -> u32 {
    if current_ac { ac_passes.max(1) } else { 1 }
}

fn read_configured_blur_passes() -> u32 {
    let path = update::expand_target_path("$XDG_STATE_HOME/twili/hypr_overrides.conf");
    if let Ok(content) = fs::read_to_string(path) {
        for line in content.lines() {
            if let Some(val) = line.trim().strip_prefix("decoration:blur:passes") {
                if let Some(num) = val.trim().strip_prefix('=').and_then(|s| s.trim().parse::<u32>().ok()) {
                    return num.max(1);
                }
            }
        }
    }
    2
}

fn run_guard() {
    use std::io::{BufRead, BufReader, ErrorKind};
    use std::os::unix::net::UnixStream;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    unsafe {
        libc::signal(libc::SIGTERM, handle_guard_signal as *const () as usize);
        libc::signal(libc::SIGINT, handle_guard_signal as *const () as usize);
        libc::signal(libc::SIGHUP, handle_guard_signal as *const () as usize);
    }

    println!("Iniciando guardián de wallpaper y energía en Rust...");

    // Monitoreo térmico y transición de perfil de energía AC / Batería
    std::thread::spawn(|| {
        let mut last_ac = is_ac_online();
        while !STOP_GUARD.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_secs(2));
            if STOP_GUARD.load(Ordering::Relaxed) {
                break;
            }
            let current_ac = is_ac_online();
            if current_ac != last_ac {
                last_ac = current_ac;
                let mut applied_label: Option<&str> = None;
                if should_apply_ac_power_profile(is_auto_power_profile_enabled(), gamer::is_gamer_mode_active()) {
                    let (target_profile, label) = target_ac_power_profile(current_ac, has_performance_profile());
                    if std::process::Command::new("powerprofilesctl")
                        .args(["set", target_profile])
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false)
                    {
                        applied_label = Some(label);
                    }
                    let blur_passes = target_blur_passes(current_ac, read_configured_blur_passes());
                    let lua_blur = format!("hl.config({{ decoration = {{ blur = {{ passes = {blur_passes} }} }} }})");
                    let _ = std::process::Command::new("hyprctl")
                        .args(["eval", &lua_blur])
                        .status();
                }

                // Ajustar brillo automáticamente en silencio (sin abrir el OSD lateral)
                let target_brightness = if current_ac { "100%" } else { "50%" };
                let _ = std::process::Command::new("brightnessctl")
                    .args(["-q", "set", target_brightness])
                    .status();

                let (title, icon) = if current_ac {
                    ("Cargador conectado", "battery-full-charging")
                } else {
                    ("Modo batería", "battery-good")
                };

                let mut notify = std::process::Command::new("notify-send");
                notify.args(["-a", "Twili", "-i", icon, "-t", "2000", "-r", "9999", title]);
                if let Some(label) = applied_label {
                    notify.arg(format!("Perfil activo: {}", label));
                }
                let _ = notify.status();
            }
        }
    });

    let mut is_paused = false;

    let set_state = |paused: bool, is_p: &mut bool| {
        let should_pause = paused || gamer::is_gamer_mode_active();
        if !wallpaper::is_mpvpaper_alive() {
            let _ = wallpaper::restore_active_wallpaper(should_pause);
            *is_p = should_pause;
            return;
        }
        if wallpaper::set_mpvpaper_paused(should_pause) {
            *is_p = should_pause;
        }
    };

    let mut backoff_ms: u64 = 500;
    while !STOP_GUARD.load(Ordering::Relaxed) {
        let socket_path = match get_hyprland_socket2_path() {
            Some(p) => p,
            None => {
                eprintln!("Esperando socket2 de Hyprland (reintento en {}ms)...", backoff_ms);
                std::thread::sleep(Duration::from_millis(backoff_ms));
                backoff_ms = (backoff_ms * 2).min(2000);
                continue;
            }
        };

        let stream = match UnixStream::connect(&socket_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Error al conectar con {} ({}); reintento en {}ms", socket_path.display(), e, backoff_ms);
                std::thread::sleep(Duration::from_millis(backoff_ms));
                backoff_ms = (backoff_ms * 2).min(2000);
                continue;
            }
        };

        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        backoff_ms = 500;

        let initial_windows = get_active_workspace_window_count();
        set_state(initial_windows > 0, &mut is_paused);

        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        while !STOP_GUARD.load(Ordering::Relaxed) {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    eprintln!("Socket2 de Hyprland cerrado (EOF); reconectando...");
                    break;
                }
                Ok(_) => {
                    if line.starts_with("openwindow>>")
                        || line.starts_with("closewindow>>")
                        || line.starts_with("movewindow>>")
                        || line.starts_with("workspace>>")
                        || line.starts_with("focusedmon>>")
                    {
                        let windows = get_active_workspace_window_count();
                        set_state(windows > 0, &mut is_paused);
                    }
                }
                Err(ref e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut => {
                    // Supervisar mpvpaper: si murió inesperadamente, restaurarlo con el estado actual.
                    if !wallpaper::is_mpvpaper_alive() && wallpaper::load_active_wallpaper().is_some() {
                        let _ = wallpaper::restore_active_wallpaper(is_paused || gamer::is_gamer_mode_active());
                    }
                    continue;
                }
                Err(e) => {
                    eprintln!("Error leyendo socket2 de Hyprland ({}); reconectando...", e);
                    break;
                }
            }
        }
    }

    if is_paused && !gamer::is_gamer_mode_active() {
        wallpaper::set_mpvpaper_paused(false);
    }
}

fn find_battery_dir() -> Option<PathBuf> {
    let power_supply = Path::new("/sys/class/power_supply");
    let mut bat_dirs: Vec<PathBuf> = fs::read_dir(power_supply)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|s| s.starts_with("BAT"))
        })
        .collect();
    bat_dirs.sort();
    bat_dirs
        .into_iter()
        .find(|d| d.join("capacity").is_file() || d.join("status").is_file())
}

fn find_threshold_node() -> Option<PathBuf> {
    let power_supply = Path::new("/sys/class/power_supply");
    if let Ok(entries) = fs::read_dir(power_supply) {
        let mut bat_dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.starts_with("BAT"))
                    .unwrap_or(false)
            })
            .collect();
        bat_dirs.sort();
        for dir in bat_dirs {
            let node = dir.join("charge_control_end_threshold");
            if node.is_file() {
                return Some(node);
            }
        }
    }
    None
}

fn get_state_path() -> PathBuf {
    update::expand_target_path("$XDG_STATE_HOME/twili/battery_threshold.json")
}

fn get_persisted_threshold() -> Option<u32> {
    let path = get_state_path();
    if let Ok(content) = fs::read_to_string(path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
            return val.get("threshold").and_then(|t| t.as_u64()).map(|v| v as u32);
        }
    }
    None
}

fn persist_threshold(value: u32, node_path: &Path) -> Result<(), String> {
    let state_file = get_state_path();
    let payload = serde_json::json!({
        "threshold": value,
        "updated_at": theme::iso8601_now(),
        "source_node": node_path.to_string_lossy(),
    });
    let json = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    theme::atomic_write_bytes(&state_file, json.as_bytes(), 0o644)
}

fn show_battery_status(lang: Lang) {
    let node = find_threshold_node();
    let bat_dir = node
        .as_ref()
        .and_then(|n| n.parent().map(|p| p.to_path_buf()))
        .or_else(find_battery_dir);

    let capacity = bat_dir
        .as_ref()
        .and_then(|d| fs::read_to_string(d.join("capacity")).ok())
        .map(|s| s.trim().to_string());
    let status = bat_dir
        .as_ref()
        .and_then(|d| fs::read_to_string(d.join("status")).ok())
        .map(|s| s.trim().to_string());
    let hw_val = node
        .as_ref()
        .and_then(|n| fs::read_to_string(n).ok())
        .and_then(|s| s.trim().parse::<u32>().ok());
    let pref_val = get_persisted_threshold();

    match lang {
        Lang::Es => {
            if let Some(n) = &node {
                println!("\x1b[1;36mNodo de hardware:\x1b[0m {}", n.display());
            } else {
                println!("\x1b[33mAdvertencia:\x1b[0m No se detectó soporte para umbral de carga en esta máquina.");
            }
            if let Some(c) = capacity {
                let st = status.unwrap_or_else(|| "Desconocido".into());
                println!("\x1b[1;36mNivel de batería:\x1b[0m {}% ({})", c, st);
            }
            println!(
                "\x1b[1;36mUmbral activo en hardware:\x1b[0m {}",
                hw_val.map(|v| format!("{}%", v)).unwrap_or_else(|| "Desconocido".into())
            );
            println!(
                "\x1b[1;36mPreferencia persistida:\x1b[0m {}",
                pref_val.map(|v| format!("{}%", v)).unwrap_or_else(|| "Ninguna guardada".into())
            );
        }
        Lang::En => {
            if let Some(n) = &node {
                println!("\x1b[1;36mHardware node:\x1b[0m {}", n.display());
            } else {
                println!("\x1b[33mWarning:\x1b[0m No charge threshold support detected on this machine.");
            }
            if let Some(c) = capacity {
                let st = status.unwrap_or_else(|| "Unknown".into());
                println!("\x1b[1;36mBattery level:\x1b[0m {}% ({})", c, st);
            }
            println!(
                "\x1b[1;36mActive hardware threshold:\x1b[0m {}",
                hw_val.map(|v| format!("{}%", v)).unwrap_or_else(|| "Unknown".into())
            );
            println!(
                "\x1b[1;36mPersisted preference:\x1b[0m {}",
                pref_val.map(|v| format!("{}%", v)).unwrap_or_else(|| "None saved".into())
            );
        }
    }
}

fn set_battery_threshold(value: u32, lang: Lang) {
    if value != 80 && value != 100 {
        let err = match lang {
            Lang::Es => format!("Valor de umbral inválido ({}). Valores permitidos: 80 o 100.", value),
            Lang::En => format!("Invalid threshold value ({}). Allowed values: 80 or 100.", value),
        };
        eprintln!("\x1b[31mError:\x1b[0m {}", err);
        std::process::exit(1);
    }

    let node = match find_threshold_node() {
        Some(n) => n,
        None => {
            let err = match lang {
                Lang::Es => "No se encontró ningún nodo charge_control_end_threshold compatible en el sistema.",
                Lang::En => "No compatible charge_control_end_threshold node found on this system.",
            };
            eprintln!("\x1b[31mError:\x1b[0m {}", err);
            std::process::exit(1);
        }
    };

    // Intentar escritura directa primero
    let direct_write_ok = fs::write(&node, format!("{}\n", value)).is_ok();

    if !direct_write_ok {
        let helper_path = Path::new("/usr/libexec/twili/twili-battery-helper");
        if !helper_path.exists() {
            let err = match lang {
                Lang::Es => format!("El helper privilegiado no existe en {}", helper_path.display()),
                Lang::En => format!("Privileged helper does not exist at {}", helper_path.display()),
            };
            eprintln!("\x1b[31mError:\x1b[0m {}", err);
            std::process::exit(1);
        }

        let out = Command::new("pkexec")
            .args([helper_path.to_str().unwrap(), "threshold", &value.to_string()])
            .output();

        match out {
            Ok(res) if res.status.success() => {}
            Ok(res) => {
                let stdout = String::from_utf8_lossy(&res.stdout);
                let stderr = String::from_utf8_lossy(&res.stderr);
                let detail = if !stdout.trim().is_empty() {
                    stdout.trim().to_string()
                } else {
                    stderr.trim().to_string()
                };
                eprintln!("\x1b[31mError:\x1b[0m {}", detail);
                std::process::exit(res.status.code().unwrap_or(1));
            }
            Err(e) => {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
    }

    // Re-lectura para confirmación de hardware
    if let Ok(confirmed) = fs::read_to_string(&node) {
        if let Ok(c_val) = confirmed.trim().parse::<u32>() {
            if c_val != value {
                let err = match lang {
                    Lang::Es => format!("El hardware reporta {}% en vez de {}%", c_val, value),
                    Lang::En => format!("Hardware reports {}% instead of {}%", c_val, value),
                };
                eprintln!("\x1b[31mError:\x1b[0m {}", err);
                std::process::exit(1);
            }
        }
    }

    if let Err(e) = persist_threshold(value, &node) {
        let warn = match lang {
            Lang::Es => format!("Umbral aplicado en hardware pero no se pudo persistir: {}", e),
            Lang::En => format!("Threshold applied to hardware but failed to persist: {}", e),
        };
        eprintln!("\x1b[33mAdvertencia:\x1b[0m {}", warn);
    }

    let ok_msg = match lang {
        Lang::Es => format!("Umbral de carga de batería establecido exitosamente a {}%.", value),
        Lang::En => format!("Battery charge threshold successfully set to {}%.", value),
    };
    println!("\x1b[32m✔\x1b[0m {}", ok_msg);
}

fn run_delta(lang: Lang, json: bool) {
    let t = |es: &'static str, en: &'static str| -> &'static str {
        if lang == Lang::En { en } else { es }
    };
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            eprintln!("\x1b[31mError: {}\x1b[0m", t("packages.toml no encontrado", "packages.toml not found"));
            std::process::exit(1);
        }
    };

    let content = match fs::read_to_string(&manifest_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("\x1b[31mError {} {}: {}\x1b[0m", t("leyendo", "reading"), manifest_path.display(), e);
            std::process::exit(1);
        }
    };
    let manifest: Manifest = match toml::from_str(&content) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("\x1b[31mError {} {}: {}\x1b[0m", t("parseando", "parsing"), manifest_path.display(), e);
            std::process::exit(1);
        }
    };

    let installed_pkgs = get_installed_packages();

    let mut missing_pacman = Vec::new();
    if let Some(pkgs) = manifest.packages.as_ref().and_then(|p| p.pacman.as_ref()) {
        for pkg in pkgs.keys() {
            if !installed_pkgs.contains(pkg) {
                missing_pacman.push(pkg.clone());
            }
        }
    }

    let mut missing_aur = Vec::new();
    if let Some(pkgs) = manifest.packages.as_ref().and_then(|p| p.aur.as_ref()) {
        for pkg in pkgs.keys() {
            if !installed_pkgs.contains(pkg) {
                missing_aur.push(pkg.clone());
            }
        }
    }

    let mut inactive_services = Vec::new();
    let mut disabled_services = Vec::new();
    if let Some(services) = manifest.services.as_ref().and_then(|s| s.user.as_ref()) {
        for (svc, state) in services {
            if state.active.unwrap_or(false) && !is_service_active(svc) {
                inactive_services.push(svc.clone());
            }
            if state.enabled.unwrap_or(false) && !is_service_enabled(svc) {
                disabled_services.push(svc.clone());
            }
        }
    }

    let mut missing_dotfiles = Vec::new();
    let mut divergent_dotfiles: Vec<(String, String)> = Vec::new();
    let mut synced_dotfiles = 0;

    let dots_root = manifest_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let mut dotfile_entries: Vec<(PathBuf, DotfileEntry)> = manifest
        .dotfiles
        .unwrap_or_default()
        .into_values()
        .map(|e| (dots_root.clone(), e))
        .collect();

    let shell_manifest_path = [
        update::expand_target_path("$XDG_STATE_HOME/twili/repos/twili/manifest.toml"),
        manifest_path
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("twili/manifest.toml"))
            .unwrap_or_default(),
    ]
    .into_iter()
    .find(|p| p.is_file());

    if let Some(sp) = &shell_manifest_path {
        if let Ok(raw) = fs::read_to_string(sp) {
            if let Ok(parsed) = toml::from_str::<Manifest>(&raw) {
                let shell_root = sp.parent().map(Path::to_path_buf).unwrap_or_default();
                if let Some(df) = parsed.dotfiles {
                    dotfile_entries.extend(df.into_values().map(|e| (shell_root.clone(), e)));
                }
            }
        }
    }

    let sync_state: update::SyncState = fs::read_to_string(
        update::expand_target_path("$XDG_STATE_HOME/twili/sync-state.json"),
    )
    .ok()
    .and_then(|s| serde_json::from_str(&s).ok())
    .unwrap_or_default();

    for (repo_root, entry) in dotfile_entries {
        if !install::is_component_enabled(
            entry.component.as_deref(),
            entry.optional,
            &sync_state.enabled_components,
            &sync_state.disabled_components,
        ) {
            continue;
        }
        let target_path = update::expand_target_path(&entry.target);
        let (ok, _) = check_materialized(&target_path, lang);
        if ok {
            synced_dotfiles += 1;
            if dotfile_differs(&repo_root.join(&entry.source), &target_path) {
                divergent_dotfiles.push((entry.target.clone(), entry.source.clone()));
            }
        } else {
            missing_dotfiles.push((entry.target.clone(), entry.source.clone()));
        }
    }

    let mut missing_directories = Vec::new();
    if let Some(dirs) = manifest.directories.as_ref().and_then(|d| d.paths.as_ref()) {
        for p in dirs {
            if !update::expand_target_path(p).is_dir() {
                missing_directories.push(p.clone());
            }
        }
    }

    if json {
        let has_changes = !missing_pacman.is_empty()
            || !missing_aur.is_empty()
            || !inactive_services.is_empty()
            || !disabled_services.is_empty()
            || !missing_dotfiles.is_empty()
            || !divergent_dotfiles.is_empty()
            || !missing_directories.is_empty();
        let payload = serde_json::json!({
            "missing_pacman": missing_pacman,
            "missing_aur": missing_aur,
            "inactive_services": inactive_services,
            "disabled_services": disabled_services,
            "synced_dotfiles": synced_dotfiles,
            "missing_dotfiles": missing_dotfiles.len(),
            "divergent_dotfiles": divergent_dotfiles.len(),
            "missing_directories": missing_directories,
            "has_changes": has_changes,
        });
        println!("{}", serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into()));
        return;
    }

    let (title, col_cat, col_det) = match lang {
        Lang::Es => ("Deltas de Configuración del Sistema (Delta)", "Categoría", "Detalle"),
        Lang::En => ("System Configuration Deltas (Delta)", "Category", "Detail"),
    };

    println!("\n  \x1b[1;36m{}\x1b[0m\n", title);
    println!("  {:<26} {:<60}", col_cat, col_det);
    println!("  {}", "─".repeat(88));

    let fmt_list = |list: &[String]| -> String {
        if list.is_empty() {
            format!("\x1b[2m{}\x1b[0m", t("Ninguno", "None"))
        } else {
            list.join(", ")
        }
    };

    println!("  {:<26} {}", t("Nuevos Pacman", "New Pacman"), fmt_list(&missing_pacman));
    println!("  {:<26} {}", t("Nuevos AUR", "New AUR"), fmt_list(&missing_aur));
    println!("  {:<26} {}", t("Servicios inactivos", "Inactive services"), fmt_list(&inactive_services));
    println!("  {:<26} {}", t("Servicios deshabilitados", "Disabled services"), fmt_list(&disabled_services));
    println!(
        "  {:<26} {} {}",
        t("Dotfiles enlazados", "Linked dotfiles"),
        synced_dotfiles,
        t("sincronizados", "synced")
    );
    println!(
        "  {:<26} {} {}",
        t("Dotfiles faltantes", "Missing dotfiles"),
        missing_dotfiles.len(),
        t("pendientes", "pending")
    );
    println!(
        "  {:<26} {} {}",
        t("Dotfiles modificados", "Modified dotfiles"),
        divergent_dotfiles.len(),
        t("discrepantes", "divergent")
    );
    println!("  {:<26} {}", t("Directorios pendientes", "Pending directories"), fmt_list(&missing_directories));
    println!("  {}", "─".repeat(88));

    if !divergent_dotfiles.is_empty() {
        println!();
        for (target, _) in &divergent_dotfiles {
            println!("  \x1b[33m•\x1b[0m {}", target);
        }
    }

    let has_changes = !missing_pacman.is_empty()
        || !missing_aur.is_empty()
        || !inactive_services.is_empty()
        || !disabled_services.is_empty()
        || !missing_dotfiles.is_empty()
        || !divergent_dotfiles.is_empty()
        || !missing_directories.is_empty();

    if !has_changes {
        let ok_msg = match lang {
            Lang::Es => "✔ Todo el sistema está perfectamente sincronizado con el repositorio.",
            Lang::En => "✔ The entire system is perfectly in sync with the repository.",
        };
        println!("\n  \x1b[1;32m{}\x1b[0m\n", ok_msg);
    } else {
        let pend_msg = match lang {
            Lang::Es => "ℹ Hay cambios pendientes de sincronización. Ejecuta 'twili install' para aplicarlos.",
            Lang::En => "ℹ There are pending synchronization changes. Run 'twili install' to apply them.",
        };
        println!("\n  \x1b[1;33m{}\x1b[0m\n", pend_msg);
    }
}

fn main() {
    let cli = Cli::parse();
    let lang = detect_language(cli.lang);
    match cli.command {
        Commands::Doctor { json } => run_doctor(lang, json),
        Commands::Guard => run_guard(),
        Commands::Wallpaper { action } => match action {
            WallpaperCommands::Watch => run_guard(),
            WallpaperCommands::Scan { dir } => {
                if let Err(e) = wallpaper::scan_wallpapers(dir.as_deref()) {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            }
            WallpaperCommands::List => {
                if let Err(e) = wallpaper::list_wallpapers() {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            }
            WallpaperCommands::Ingest { source, dest, json } => {
                if let Err(e) = wallpaper::ingest_wallpapers(source.as_deref(), dest.as_deref(), json) {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            }
            WallpaperCommands::Set {
                path,
                mode,
                scheme,
                random,
                print,
                no_smart,
            } => {
                let target = if random {
                    let dir = wallpaper::get_default_wallpapers_dir();
                    match wallpaper::pick_random_wallpaper(&dir, wallpaper::active_monitor_resolution()) {
                        Ok(p) => p,
                        Err(e) => {
                            eprintln!("\x1b[31mError:\x1b[0m {}", e);
                            std::process::exit(1);
                        }
                    }
                } else if let Some(p) = path {
                    p
                } else {
                    eprintln!("\x1b[31mError:\x1b[0m Indica una ruta o usa --random");
                    std::process::exit(1);
                };

                if print {
                    if let Err(e) = wallpaper::print_wallpaper_scheme(&target, no_smart) {
                        eprintln!("\x1b[31mError:\x1b[0m {}", e);
                        std::process::exit(1);
                    }
                } else {
                    let eff_mode = if no_smart && mode == "auto" {
                        theme::load_theme_state()
                            .map(|s| s.mode)
                            .unwrap_or_else(|| "dark".into())
                    } else {
                        mode
                    };
                    if let Err(e) = wallpaper::set_wallpaper(&target, &eff_mode, scheme.as_deref()) {
                        eprintln!("\x1b[31mError:\x1b[0m {}", e);
                        std::process::exit(1);
                    }
                }
            }
            WallpaperCommands::Pause => {
                wallpaper::set_mpvpaper_paused(true);
            }
            WallpaperCommands::Resume => {
                if get_active_workspace_window_count() == 0 && !gamer::is_gamer_mode_active() {
                    wallpaper::set_mpvpaper_paused(false);
                }
            }
            WallpaperCommands::Restore => {
                let should_pause = get_active_workspace_window_count() > 0 || gamer::is_gamer_mode_active();
                if let Err(e) = wallpaper::restore_active_wallpaper(should_pause) {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            }
            WallpaperCommands::Search { query, category, purity } => {
                if let Err(e) = wallpaper::search_wallhaven(&query, &category, &purity) {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            }
            WallpaperCommands::Download { url, id } => {
                if let Err(e) = wallpaper::download_wallhaven(&url, &id) {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            }
        },
        Commands::Battery { action } => match action.unwrap_or(BatteryCommands::Status) {
            BatteryCommands::Status => show_battery_status(lang),
            BatteryCommands::Threshold { value } => set_battery_threshold(value, lang),
        },
        Commands::Delta { json } => run_delta(lang, json),
        Commands::Install(args) => {
            if let Err(e) = install::run_install_modular(args) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Update {
            dry_run,
            force,
            skip_cli_self_update,
        } => {
            if let Err(e) = update::run_update(dry_run, force, skip_cli_self_update) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Stats { json: _, watch } => {
            use std::io::Write;
            if let Some(sec) = watch {
                use std::time::{Duration, Instant};
                let interval = Duration::from_secs_f64(sec.max(0.1));
                let sample_step = Duration::from_millis(100);
                let mut wait = Duration::from_millis(250).min(interval);
                let mut gpu_samples: Vec<u32> = Vec::new();
                loop {
                    let igpu_pct = stats::average_gpu_pct(&gpu_samples, || {
                        stats::read_gpu_busy_percent().unwrap_or(0)
                    });
                    let hw = stats::collect_stats_with_igpu_pct(Some(igpu_pct));
                    let serialized = serde_json::to_string(&hw).unwrap();
                    if writeln!(std::io::stdout(), "{}", serialized).is_err() || std::io::stdout().flush().is_err() {
                        break;
                    }

                    gpu_samples.clear();
                    let wait_until = Instant::now() + wait;
                    let mut next_sample = Instant::now() + sample_step;
                    while next_sample <= wait_until {
                        let now = Instant::now();
                        if next_sample > now {
                            std::thread::sleep(next_sample - now);
                        }
                        if let Some(v) = stats::read_gpu_busy_percent() {
                            gpu_samples.push(v);
                        }
                        next_sample += sample_step;
                    }
                    let now = Instant::now();
                    if now < wait_until {
                        std::thread::sleep(wait_until - now);
                    }
                    wait = interval;
                }
            } else {
                let hw = stats::collect_stats();
                println!("{}", serde_json::to_string(&hw).unwrap());
            }
        }
        Commands::Theme { action } => match action {
            ThemeCommands::Mode { mode } => match theme::set_theme_mode(&mode) {
                Ok(state) => println!("\x1b[32m✔\x1b[0m Modo aplicado: {} (Efectivo: {})", state.mode_override, state.mode),
                Err(e) => {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            },
            ThemeCommands::Preset { name } => match theme::apply_preset(&name) {
                Ok(state) => println!("\x1b[32m✔\x1b[0m Preset aplicado: {} (Modo: {})", state.preset, state.mode),
                Err(e) => {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            },
            ThemeCommands::Style { name } => match theme::set_theme_style(&name) {
                Ok(state) => println!(
                    "\x1b[32m✔\x1b[0m Estilo aplicado: {} (Modo: {}, Preset: {})",
                    state.style, state.mode, state.preset
                ),
                Err(e) => {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            },
            ThemeCommands::Styles { json } => match theme::style_samples() {
                Ok(samples) => {
                    if json {
                        match serde_json::to_string_pretty(&samples) {
                            Ok(out) => println!("{}", out),
                            Err(e) => {
                                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                                std::process::exit(1);
                            }
                        }
                    } else {
                        for sample in samples {
                            println!(
                                "{:<10} primary {} secondary {} tertiary {} surface_container {}",
                                sample.name,
                                sample.primary,
                                sample.secondary,
                                sample.tertiary,
                                sample.surface_container
                            );
                        }
                    }
                }
                Err(e) => {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            },
            ThemeCommands::Palettes { json } => match theme::palette_samples() {
                Ok(samples) => {
                    if json {
                        match serde_json::to_string_pretty(&samples) {
                            Ok(out) => println!("{}", out),
                            Err(e) => {
                                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                                std::process::exit(1);
                            }
                        }
                    } else {
                        for sample in samples {
                            println!(
                                "{:<22} {:<20} [{}] primary {} secondary {} tertiary {} surface_container {}",
                                sample.id,
                                sample.name,
                                sample.modes.join(","),
                                sample.primary,
                                sample.secondary,
                                sample.tertiary,
                                sample.surface_container
                            );
                        }
                    }
                }
                Err(e) => {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            },
            ThemeCommands::Apply { wallpaper, mode, scheme, no_wallpaper } => {
                let scheme_is_color_mode = matches!(
                    scheme.as_deref().map(|s| s.trim().to_lowercase()).as_deref(),
                    Some("dark" | "light" | "auto")
                );
                if no_wallpaper || (wallpaper.is_none() && scheme_is_color_mode) {
                    let saved_mode = theme::load_theme_state()
                        .map(|s| s.mode_override)
                        .unwrap_or_else(|| "auto".to_string());
                    let target_mode = if scheme_is_color_mode {
                        scheme.as_deref().unwrap()
                    } else if mode == "smart" {
                        saved_mode.as_str()
                    } else {
                        &mode
                    };
                    match theme::set_theme_mode(target_mode) {
                        Ok(state) => println!("\x1b[32m✔\x1b[0m Tema actualizado (Modo: {}, Override: {})", state.mode, state.mode_override),
                        Err(e) => {
                            eprintln!("\x1b[31mError:\x1b[0m {}", e);
                            std::process::exit(1);
                        }
                    }
                    return;
                }
                if wallpaper.is_none() && scheme.is_none() && mode == "smart" {
                    if let Some(state) = theme::load_theme_state() {
                        let _lock = theme::acquire_theme_lock();
                        match theme::render_all_templates(&state) {
                            Ok(()) => {
                                theme::reload_all_components(&state.mode);
                                println!("\x1b[32m✔\x1b[0m Plantillas de tema y lockscreen/SDDM actualizadas.");
                            }
                            Err(e) => {
                                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                                std::process::exit(1);
                            }
                        }
                        return;
                    }
                }
                let (effective_mode, matugen_scheme) = if scheme_is_color_mode {
                    (scheme.clone().unwrap(), None)
                } else {
                    (mode.clone(), scheme.clone())
                };
                let wall_path = wallpaper.or_else(|| {
                    theme::load_theme_state().and_then(|s| s.wallpaper_path.map(PathBuf::from))
                });
                match wall_path {
                    Some(p) if p.is_file() => match theme::apply_theme_from_wallpaper(&p, &effective_mode, matugen_scheme.as_deref()) {
                        Ok(state) => println!("\x1b[32m✔\x1b[0m Tema aplicado desde wallpaper: {} (Modo: {}, Esquema: {})", p.display(), state.mode, matugen_scheme.unwrap_or("scheme-tonal-spot".into())),
                        Err(e) => {
                            eprintln!("\x1b[31mError:\x1b[0m {}", e);
                            std::process::exit(1);
                        }
                    },
                    _ => {
                        eprintln!("\x1b[31mError:\x1b[0m No se proporcionó un wallpaper válido ni existe wallpaper previo.");
                        std::process::exit(1);
                    }
                }
            }
        },
        Commands::Gamer { action } => match action {
            GamerCommands::Toggle => match gamer::gamer_toggle() {
                Ok(state) => println!("{}", if state.active { "\x1b[32m✔\x1b[0m Modo Gamer ACTIVADO" } else { "\x1b[32m✔\x1b[0m Modo Gamer DESACTIVADO" }),
                Err(e) => {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            },
            GamerCommands::On => match gamer::gamer_on() {
                Ok(_) => println!("\x1b[32m✔\x1b[0m Modo Gamer ACTIVADO"),
                Err(e) => {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            },
            GamerCommands::Off => match gamer::gamer_off() {
                Ok(_) => println!("\x1b[32m✔\x1b[0m Modo Gamer DESACTIVADO"),
                Err(e) => {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            },
            GamerCommands::Refresh => gamer::gamer_refresh(),
            GamerCommands::Status { json: _ } => {
                println!("{}", gamer::gamer_status_json());
            }
        },
        Commands::Lyrics {
            artist,
            title,
            album,
            duration,
        } => {
            let cache_dir = lyrics::default_cache_dir();
            let res = lyrics::fetch_lyrics_with_cache_dir(
                &cache_dir,
                &artist,
                &title,
                album.as_deref(),
                duration,
            );
            println!("{}", serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string()));
        }
        Commands::Shell(args) => {
            if let Err(e) = shell::run_shell(args) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Toggle { workspace } => {
            if let Err(e) = hypr::run_toggle(&workspace) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Resizer(args) => {
            if let Err(e) = hypr::run_resizer(args) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Completions { shell } => {
            use std::io::Write;
            let mut cmd = Cli::command();
            let mut buf = Vec::new();
            generate(shell, &mut cmd, "twili", &mut buf);
            if let Err(e) = std::io::stdout().write_all(&buf) {
                if e.kind() != std::io::ErrorKind::BrokenPipe {
                    eprintln!("\x1b[31mError:\x1b[0m {}", e);
                    std::process::exit(1);
                }
            }
        }
        Commands::Scheme { action } => {
            if let Err(e) = scheme::run_scheme(action) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Screenshot(args) => {
            if let Err(e) = desktop::run_screenshot(args) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Record(args) => {
            if let Err(e) = desktop::run_record(args) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Clipboard(args) => {
            if let Err(e) = desktop::run_clipboard(args) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Emoji(args) => {
            if let Err(e) = desktop::run_emoji(args) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
    }
}

#[cfg(test)]
mod guard_tests {
    use super::should_apply_ac_power_profile;

    #[test]
    fn test_ac_transition_inhibited_when_gamer_mode_active() {
        assert!(!should_apply_ac_power_profile(true, true));
        assert!(!should_apply_ac_power_profile(false, true));
        assert!(!should_apply_ac_power_profile(false, false));
        assert!(should_apply_ac_power_profile(true, false));
    }

    #[test]
    fn test_target_ac_power_profile() {
        assert_eq!(super::target_ac_power_profile(true, true), ("performance", "Turbo"));
        assert_eq!(super::target_ac_power_profile(false, true), ("balanced", "Equilibrado"));
        assert_eq!(super::target_ac_power_profile(true, false), ("balanced", "Equilibrado"));
        assert_eq!(super::target_ac_power_profile(false, false), ("power-saver", "Ahorro"));
    }

    #[test]
    fn test_target_blur_passes_ac_and_battery() {
        assert_eq!(super::target_blur_passes(false, 3), 1);
        assert_eq!(super::target_blur_passes(true, 3), 3);
        assert_eq!(super::target_blur_passes(true, 0), 1);
        assert!(!should_apply_ac_power_profile(true, true));
    }

    #[test]
    fn test_expand_xdg_path_resolves_vars() {
        let p = twili::update::expand_target_path("$XDG_CACHE_HOME/twili");
        assert!(p.to_string_lossy().ends_with("/twili"));
        assert!(!p.to_string_lossy().contains("$XDG_CACHE_HOME"));
    }

    #[test]
    fn test_check_wifi_powersave_conf_and_glyphs_json() {
        let tmp = std::env::temp_dir().join(format!("twili_wifi_ps_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let ok_file = tmp.join("ok.conf");
        let bad_file = tmp.join("bad.conf");
        std::fs::write(&ok_file, "[connection]\nwifi.powersave = 2\n").unwrap();
        std::fs::write(&bad_file, "[connection]\nwifi.powersave = 3\n").unwrap();
        assert!(super::check_wifi_powersave_conf(&ok_file));
        assert!(!super::check_wifi_powersave_conf(&bad_file));
        assert!(!super::check_wifi_powersave_conf(&tmp.join("missing.conf")));
        let _ = std::fs::remove_dir_all(&tmp);

        let glyphs_path = [
            std::path::PathBuf::from("../twili/quickshell/data/glyphs.json"),
            twili::update::expand_target_path("$XDG_CONFIG_HOME/quickshell/data/glyphs.json"),
        ]
        .into_iter()
        .find(|p| p.is_file())
        .expect("glyphs.json must exist in ../twili/quickshell/data/ or $XDG_CONFIG_HOME/quickshell/data/");
        let glyphs_raw = std::fs::read_to_string(&glyphs_path).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&glyphs_raw).unwrap();
        let cats = parsed["categories"].as_array().unwrap();
        assert!(cats.len() >= 5);
        assert!(cats.iter().all(|c| !c["items"].as_array().unwrap().is_empty()));
    }

    #[test]
    fn test_check_materialized_accepts_regular_file_dir_and_rejects_missing() {
        let tmp = std::env::temp_dir().join(format!("twili_mat_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let file = tmp.join("kitty.conf");
        std::fs::write(&file, "font_size 11\n").unwrap();

        assert!(super::check_materialized(&tmp, super::Lang::En).0);
        assert!(super::check_materialized(&file, super::Lang::En).0);
        assert!(!super::check_materialized(&tmp.join("missing.conf"), super::Lang::En).0);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_dotfile_differs_detects_file_and_dir_changes() {
        let tmp = std::env::temp_dir().join(format!("twili_delta_{}", std::process::id()));
        let src = tmp.join("src");
        let dst = tmp.join("dst");
        std::fs::create_dir_all(src.join("kitty")).unwrap();
        std::fs::create_dir_all(dst.join("kitty")).unwrap();
        std::fs::write(src.join("kitty/kitty.conf"), "font_size 11\n").unwrap();
        std::fs::write(dst.join("kitty/kitty.conf"), "font_size 11\n").unwrap();
        assert!(!super::dotfile_differs(&src.join("kitty"), &dst.join("kitty")));

        std::fs::write(dst.join("kitty/kitty.conf"), "font_size 14\n").unwrap();
        assert!(super::dotfile_differs(&src.join("kitty"), &dst.join("kitty")));

        std::fs::write(dst.join("kitty/kitty.conf"), "font_size 11\n").unwrap();
        assert!(!super::dotfile_differs(
            &src.join("kitty/kitty.conf"),
            &dst.join("kitty/kitty.conf")
        ));
        std::fs::remove_file(dst.join("kitty/kitty.conf")).unwrap();
        assert!(super::dotfile_differs(
            &src.join("kitty/kitty.conf"),
            &dst.join("kitty/kitty.conf")
        ));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
