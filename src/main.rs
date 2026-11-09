use clap::{Parser, Subcommand, ValueEnum};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod theme;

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
    Doctor,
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
}

#[derive(Subcommand, Debug)]
enum WallpaperCommands {
    /// Watch Hyprland events and pause animated wallpapers when windows are active
    Watch,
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
    /// Derive and apply theme from wallpaper image/video
    Apply {
        #[arg(short, long)]
        wallpaper: Option<PathBuf>,
        #[arg(short, long, default_value = "smart")]
        mode: String,
    },
}

#[derive(Debug, Deserialize)]
struct Manifest {
    packages: Option<PackagesSection>,
    services: Option<ServicesSection>,
    dotfiles: Option<HashMap<String, DotfileEntry>>,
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

#[derive(Debug, Deserialize)]
struct DotfileEntry {
    source: String,
    target: String,
}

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
    // shortcut: look in current dir then walk up to .git root, upgrade if twili is installed in /usr/share
    let mut dir = std::env::current_dir().ok()?;
    loop {
        let candidate = dir.join("packages.toml");
        if candidate.is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            break;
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

fn check_symlink(target: &Path, expected_src: &Path, lang: Lang) -> (bool, String) {
    if !target.exists() && fs::symlink_metadata(target).is_err() {
        let msg = match lang {
            Lang::Es => format!("Destino no existe: {}", target.display()),
            Lang::En => format!("Target does not exist: {}", target.display()),
        };
        return (false, msg);
    }

    let actual_target = match fs::read_link(target) {
        Ok(t) => t,
        Err(_) => {
            let msg = match lang {
                Lang::Es => format!("El destino no es un enlace simbólico: {}", target.display()),
                Lang::En => format!("Target is not a symlink: {}", target.display()),
            };
            return (false, msg);
        }
    };

    let resolved_actual = fs::canonicalize(target).unwrap_or(actual_target);
    let resolved_expected = match fs::canonicalize(expected_src) {
        Ok(p) => p,
        Err(_) => expected_src.to_path_buf(),
    };

    if resolved_actual != resolved_expected {
        let msg = match lang {
            Lang::Es => format!("Apunta a {}, esperado {}", resolved_actual.display(), resolved_expected.display()),
            Lang::En => format!("Points to {}, expected {}", resolved_actual.display(), resolved_expected.display()),
        };
        (false, msg)
    } else {
        (true, "OK".into())
    }
}

fn run_doctor(lang: Lang) {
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

    let repo_root = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let xdg_config = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".config")
        });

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

    // 4. Dotfiles
    if let Some(dotfiles) = manifest.dotfiles.as_ref() {
        for entry in dotfiles.values() {
            let target_str = entry.target
                .replace("${XDG_CONFIG_HOME}", xdg_config.to_str().unwrap_or(""))
                .replace("$XDG_CONFIG_HOME", xdg_config.to_str().unwrap_or(""));
            let target_path = PathBuf::from(target_str);
            let source_path = repo_root.join(&entry.source);
            let (ok, msg) = check_symlink(&target_path, &source_path, lang);

            checks.push(DiagnosticCheck {
                category: "dotfiles",
                item: entry.target.clone(),
                expected: entry.source.clone(),
                actual: if ok { "symlink valid".into() } else { "invalid".into() },
                is_ok: ok,
                detail: msg,
                remediation: if ok { None } else {
                    match lang {
                        Lang::Es => Some("Ejecuta 'twili install' para regenerar enlaces simbólicos".into()),
                        Lang::En => Some("Run 'twili install' to regenerate symlinks".into()),
                    }
                },
            });
        }
    }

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
        let short_item = if c.item.len() > 36 {
            format!("{}…", &c.item[..35])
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

fn find_animated_wallpaper_pid() -> Option<i32> {
    let entries = fs::read_dir("/proc").ok()?;
    for entry in entries.flatten() {
        if let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() {
            if let Ok(cmdline) = fs::read_to_string(entry.path().join("cmdline")) {
                if cmdline.contains("skwd-paper") && !cmdline.contains("skwd-paper-still") {
                    return Some(pid);
                }
            }
        }
    }
    None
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
    let his = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let path = PathBuf::from(xdg_runtime).join("hypr").join(his).join(".socket2.sock");
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

fn run_guard() {
    let socket_path = match get_hyprland_socket2_path() {
        Some(p) => p,
        None => {
            eprintln!("Error: No se encontró el socket de eventos de Hyprland (.socket2.sock)");
            std::process::exit(1);
        }
    };

    println!("Iniciando guardián de wallpaper en Rust...");
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixStream;

    let stream = match UnixStream::connect(&socket_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error al conectar con {}: {}", socket_path.display(), e);
            std::process::exit(1);
        }
    };

    let mut is_paused = false;
    let mut last_paused_pid: Option<i32> = None;

    let set_state = |paused: bool, is_p: &mut bool, last_pid: &mut Option<i32>| {
        if let Some(pid) = find_animated_wallpaper_pid() {
            if Some(pid) != *last_pid {
                *is_p = false;
            }
            if paused && !*is_p {
                unsafe {
                    libc::kill(pid, libc::SIGSTOP);
                }
                *is_p = true;
                *last_pid = Some(pid);
            } else if !paused && *is_p {
                unsafe {
                    libc::kill(pid, libc::SIGCONT);
                }
                *is_p = false;
                *last_pid = None;
            }
        }
    };

    // Estado inicial
    let initial_windows = get_active_workspace_window_count();
    set_state(initial_windows > 0, &mut is_paused, &mut last_paused_pid);

    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.starts_with("openwindow>>")
            || line.starts_with("closewindow>>")
            || line.starts_with("movewindow>>")
            || line.starts_with("workspace>>")
            || line.starts_with("focusedmon>>")
        {
            let windows = get_active_workspace_window_count();
            set_state(windows > 0, &mut is_paused, &mut last_paused_pid);
        }
    }

    if is_paused {
        if let Some(pid) = last_paused_pid {
            unsafe {
                libc::kill(pid, libc::SIGCONT);
            }
        }
    }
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

fn get_iso8601_now() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&t, &mut tm);
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    }
}

fn get_state_path() -> PathBuf {
    let base = std::env::var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".local").join("state")
        });
    base.join("twili").join("battery_threshold.json")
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
    let parent = state_file.parent().ok_or("Directorio de estado inválido")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;

    let payload = serde_json::json!({
        "threshold": value,
        "updated_at": get_iso8601_now(),
        "source_node": node_path.to_string_lossy(),
    });

    let tmp_file = parent.join("battery_threshold.tmp");
    fs::write(&tmp_file, serde_json::to_string_pretty(&payload).unwrap())
        .map_err(|e| e.to_string())?;
    fs::rename(&tmp_file, &state_file).map_err(|e| e.to_string())?;
    Ok(())
}

fn show_battery_status(lang: Lang) {
    let node = find_threshold_node();
    let bat_dir = node.as_ref().and_then(|n| n.parent().map(|p| p.to_path_buf()));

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

fn main() {
    let cli = Cli::parse();
    let lang = detect_language(cli.lang);
    match cli.command {
        Commands::Doctor => run_doctor(lang),
        Commands::Guard | Commands::Wallpaper { action: WallpaperCommands::Watch } => run_guard(),
        Commands::Battery { action } => match action.unwrap_or(BatteryCommands::Status) {
            BatteryCommands::Status => show_battery_status(lang),
            BatteryCommands::Threshold { value } => set_battery_threshold(value, lang),
        },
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
            ThemeCommands::Apply { wallpaper, mode } => {
                let wall_path = wallpaper.or_else(|| {
                    theme::load_theme_state().and_then(|s| s.wallpaper_path.map(PathBuf::from))
                });
                match wall_path {
                    Some(p) if p.is_file() => match theme::apply_theme_from_wallpaper(&p, &mode) {
                        Ok(state) => println!("\x1b[32m✔\x1b[0m Tema aplicado desde wallpaper: {} (Modo: {})", p.display(), state.mode),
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
    }
}
