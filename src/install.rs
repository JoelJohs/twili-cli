use clap::Args;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::theme::{self, atomic_write_bytes};
use crate::update::{
    batch_blobs, cmd_exists, expand_target_path, has_tracked_changes, parse_mode, SyncState,
};

pub use crate::manifest::DotfileEntry as ComponentDotfile;

#[derive(Args, Debug, Clone)]
pub struct InstallArgs {
    #[arg(long, value_delimiter = ',', help = "Comma-separated optional components to enable")]
    pub enable_components: Vec<String>,
    #[arg(long, value_delimiter = ',', help = "Comma-separated components to disable")]
    pub disable_components: Vec<String>,
    #[arg(long, value_parser = ["paru", "yay"], help = "AUR helper to use")]
    pub aur_helper: Option<String>,
    #[arg(long, help = "Pass --noconfirm to package manager")]
    pub noconfirm: bool,
    #[arg(long, help = "Skip automatic config backup before install")]
    pub no_backup: bool,
    #[arg(short, long, help = "Preview installation plan without modifying system")]
    pub dry_run: bool,
}

#[derive(Debug, Deserialize, Default)]
struct FullManifest {
    #[serde(default)]
    packages: PackagesTable,
    #[serde(default)]
    services: ServicesTable,
    #[serde(default)]
    dotfiles: BTreeMap<String, ComponentDotfile>,
    #[serde(default)]
    directories: DirectoriesTable,
}

#[derive(Debug, Deserialize, Default)]
struct PackagesTable {
    #[serde(default)]
    pacman: BTreeMap<String, toml::Value>,
    #[serde(default)]
    aur: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Deserialize, Default)]
struct ServicesTable {
    #[serde(default)]
    user: BTreeMap<String, ServiceRule>,
}

#[derive(Debug, Deserialize, Default)]
struct ServiceRule {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    active: bool,
}

#[derive(Debug, Deserialize, Default)]
struct DirectoriesTable {
    #[serde(default)]
    paths: Vec<String>,
}

pub fn is_component_enabled(
    component: Option<&str>,
    optional: bool,
    enabled: &[String],
    disabled: &[String],
) -> bool {
    if let Some(c) = component {
        if disabled.iter().any(|d| d.eq_ignore_ascii_case(c)) {
            return false;
        }
        if enabled.iter().any(|e| e.eq_ignore_ascii_case(c)) {
            return true;
        }
    }
    !optional
}

pub fn detect_aur_helper(explicit: Option<&str>) -> Option<String> {
    if let Some(h) = explicit {
        return Some(h.to_string());
    }
    ["paru", "yay"]
        .into_iter()
        .find(|cand| cmd_exists(cand))
        .map(String::from)
}

pub fn find_legacy_symlinks(config_dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for sub in ["hypr", "kitty", "quickshell", "systemd/user"] {
        let dir = config_dir.join(sub);
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Ok(target) = fs::read_link(&p) {
                    if target.to_string_lossy().contains("Twili/src/") {
                        found.push(p);
                    }
                }
            }
        }
    }
    found
}

fn copy_entry_preserving_mode(src: &Path, dst: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(src).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() {
        let link_target = fs::read_link(src).map_err(|e| e.to_string())?;
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let _ = fs::remove_file(dst);
        std::os::unix::fs::symlink(link_target, dst).map_err(|e| e.to_string())?;
    } else if meta.is_dir() {
        copy_dir_recursive(src, dst)?;
    } else {
        let mode = meta.permissions().mode() & 0o777;
        let bytes = fs::read(src).map_err(|e| e.to_string())?;
        atomic_write_bytes(dst, &bytes, mode)?;
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        copy_entry_preserving_mode(&entry.path(), &dst.join(entry.file_name()))?;
    }
    Ok(())
}

pub fn backup_configs(
    config_dir: &Path,
    backup_root: &Path,
    dry_run: bool,
) -> Result<Option<PathBuf>, String> {
    let dirs_to_save: Vec<(&str, PathBuf)> = ["hypr", "kitty", "quickshell"]
        .into_iter()
        .map(|name| (name, config_dir.join(name)))
        .filter(|(_, p)| p.is_dir())
        .collect();
    if dirs_to_save.is_empty() {
        return Ok(None);
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest = backup_root.join(format!("install-{ts}"));
    if dry_run {
        return Ok(Some(dest));
    }
    for (name, src) in dirs_to_save {
        copy_dir_recursive(&src, &dest.join(name))?;
    }
    Ok(Some(dest))
}

fn backup_managed_targets(
    targets: &[PathBuf],
    config_dir: &Path,
    backup_root: &Path,
    existing_dest: Option<PathBuf>,
    dry_run: bool,
) -> Result<Option<PathBuf>, String> {
    let present: Vec<&PathBuf> = targets
        .iter()
        .filter(|p| fs::symlink_metadata(p).is_ok())
        .collect();
    if present.is_empty() {
        return Ok(existing_dest);
    }
    let dest = existing_dest.unwrap_or_else(|| {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        backup_root.join(format!("install-{ts}"))
    });
    if dry_run {
        return Ok(Some(dest));
    }
    for src in present {
        let rel = match src.strip_prefix(config_dir) {
            Ok(r) => r.to_path_buf(),
            Err(_) => PathBuf::from("external").join(src.file_name().unwrap_or_default()),
        };
        let dst = dest.join(rel);
        if fs::symlink_metadata(&dst).is_ok() {
            continue;
        }
        copy_entry_preserving_mode(src, &dst)?;
    }
    Ok(Some(dest))
}

fn load_manifest_for_install(
    repo: &Path,
    filename: &str,
    sibling_name: &str,
) -> Result<(PathBuf, FullManifest), String> {
    let candidates = [
        repo.join(filename),
        PathBuf::from("..").join(sibling_name).join(filename),
        PathBuf::from("/usr/share/twili").join(filename),
    ];
    for path in candidates {
        if path.is_file() {
            let content = fs::read_to_string(&path)
                .map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
            let parsed: FullManifest = toml::from_str(&content)
                .map_err(|e| format!("Manifiesto inválido en {}: {e}", path.display()))?;
            return Ok((path.parent().unwrap_or(repo).to_path_buf(), parsed));
        }
    }
    Err(format!(
        "No se encontró {} en {} ni en rutas locales/empaquetadas (clona los repos o ejecuta sin --dry-run)",
        filename,
        repo.display()
    ))
}

fn ensure_repo_clone(repos_dir: &Path, name: &str, url: &str, dry_run: bool) -> Result<PathBuf, String> {
    let dest = repos_dir.join(name);
    if dest.join(".git").is_dir() {
        if !dry_run {
            let repo_str = dest.to_str().unwrap_or("");
            if has_tracked_changes(&dest) {
                return Err(format!(
                    "{} tiene cambios locales sin commitear; guárdalos o descártalos antes de instalar",
                    dest.display()
                ));
            }
            let fetch = Command::new("git")
                .args(["-C", repo_str, "fetch", "--prune", "origin", "main"])
                .status()
                .map_err(|e| format!("git fetch {name}: {e}"))?;
            if !fetch.success() {
                return Err(format!("git fetch falló en {name}"));
            }
            let reset = Command::new("git")
                .args(["-C", repo_str, "reset", "--hard", "origin/main"])
                .status()
                .map_err(|e| format!("git reset {name}: {e}"))?;
            if !reset.success() {
                return Err(format!("git reset falló en {name}"));
            }
        }
        return Ok(dest);
    }
    if dry_run {
        return Ok(dest);
    }
    fs::create_dir_all(repos_dir).map_err(|e| e.to_string())?;
    let status = Command::new("git")
        .args(["clone", url, dest.to_str().unwrap_or("")])
        .status()
        .map_err(|e| format!("git clone {name}: {e}"))?;
    if !status.success() {
        return Err(format!("No se pudo clonar {url}"));
    }
    Ok(dest)
}

fn deploy_repo_entry(repo: &Path, entry: &ComponentDotfile, dry_run: bool) -> Result<usize, String> {
    let src = entry.source.trim_end_matches('/');
    let target_base = expand_target_path(&entry.target);

    if entry.privileged {
        if dry_run {
            println!("  [dry-run] pkexec install {} -> {}", src, target_base.display());
            return Ok(1);
        }
        let src_path = repo.join(src);
        if src_path.is_dir() {
            let _ = Command::new("pkexec").args(["mkdir", "-p", target_base.to_str().unwrap_or("")]).status();
            let status = Command::new("pkexec")
                .args(["cp", "-r", "--no-preserve=ownership", &format!("{}/.", src_path.display()), target_base.to_str().unwrap_or("")])
                .status()
                .map_err(|e| format!("pkexec cp: {e}"))?;
            if !status.success() {
                return Err(format!("Falló despliegue privilegiado hacia {}", target_base.display()));
            }
        } else {
            let mode = parse_mode(entry.mode.as_deref(), src);
            let status = Command::new("pkexec")
                .args([
                    "install",
                    &format!("-Dm{mode:o}"),
                    src_path.to_str().unwrap_or(""),
                    target_base.to_str().unwrap_or(""),
                ])
                .status()
                .map_err(|e| format!("pkexec install: {e}"))?;
            if !status.success() {
                return Err(format!("Falló despliegue privilegiado hacia {}", target_base.display()));
            }
        }
        return Ok(1);
    }

    if !repo.join(".git").is_dir() {
        let src_path = repo.join(src);
        if !src_path.exists() {
            return Err(format!("Origen no encontrado: {}", src_path.display()));
        }
        if dry_run {
            return Ok(1);
        }
        copy_entry_preserving_mode(&src_path, &target_base)?;
        return Ok(1);
    }

    let out = Command::new("git")
        .args(["-C", repo.to_str().unwrap_or(""), "ls-tree", "-r", "HEAD", "--", src])
        .output()
        .map_err(|e| format!("git ls-tree: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }

    let listing = String::from_utf8_lossy(&out.stdout);
    let mut entries: Vec<(&str, String)> = Vec::new();
    for line in listing.lines() {
        let Some((meta, rel)) = line.split_once('\t') else { continue };
        let git_mode = meta.split_whitespace().next().unwrap_or("100644");
        let rel = rel.trim();
        if rel == src || rel.starts_with(&format!("{src}/")) {
            entries.push((git_mode, rel.to_string()));
        }
    }

    if dry_run {
        return Ok(entries.len());
    }

    let specs: Vec<String> = entries.iter().map(|(_, rel)| format!("HEAD:{rel}")).collect();
    let blobs = batch_blobs(repo, &specs)?;

    let mut count = 0;
    for ((git_mode, rel), blob) in entries.into_iter().zip(blobs) {
        let dest = if rel == src {
            target_base.clone()
        } else if let Some(sub) = rel.strip_prefix(&format!("{src}/")) {
            target_base.join(sub)
        } else {
            continue;
        };
        if git_mode == "120000" {
            let target_str = String::from_utf8(blob).map_err(|e| e.to_string())?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let _ = fs::remove_file(&dest);
            std::os::unix::fs::symlink(target_str, &dest).map_err(|e| e.to_string())?;
        } else {
            let mode = if git_mode == "100755" && entry.mode.is_none() {
                0o755
            } else {
                parse_mode(entry.mode.as_deref(), &rel)
            };
            atomic_write_bytes(&dest, &blob, mode)?;
        }
        count += 1;
    }
    Ok(count)
}

pub fn run_install_modular(args: InstallArgs) -> Result<(), String> {
    let config_home = expand_target_path("$XDG_CONFIG_HOME");
    let state_root = expand_target_path("$XDG_STATE_HOME/twili");
    let repos_dir = state_root.join("repos");

    if args.dry_run {
        println!("\x1b[33m[dry-run] Previsualizando plan de instalación Twili\x1b[0m");
    }

    // 1. Legacy symlinks
    let legacy = find_legacy_symlinks(&config_home);
    if !legacy.is_empty() {
        println!("⚠ Detectados {} enlaces simbólicos legacy del monorepo:", legacy.len());
        for p in &legacy {
            println!("  • {}", p.display());
            if !args.dry_run {
                let _ = fs::remove_file(p);
            }
        }
    }

    // 2. Repositorios multi-repo (con fallback a assets empaquetados si falta SSH)
    let cli_repo = ensure_repo_clone(&repos_dir, "twili-cli", "git@github.com:JoelJohs/twili-cli.git", args.dry_run)?;
    let dots_repo = ensure_repo_clone(&repos_dir, "twili-dots", "git@github.com:JoelJohs/twili-dots.git", args.dry_run)?;
    let shell_repo = match ensure_repo_clone(&repos_dir, "twili", "git@github.com:JoelJohs/twili.git", args.dry_run) {
        Ok(p) => p,
        Err(e) if Path::new("/usr/share/twili/shell/manifest.toml").is_file() => {
            eprintln!("⚠ {e}; usando assets empaquetados en /usr/share/twili/shell");
            PathBuf::from("/usr/share/twili/shell")
        }
        Err(e) => return Err(e),
    };

    let (dots_root, dots_manifest) = load_manifest_for_install(&dots_repo, "packages.toml", "twili-dots")?;
    let (shell_root, shell_manifest) = load_manifest_for_install(&shell_repo, "manifest.toml", "twili")?;

    let prev_sync: SyncState = fs::read_to_string(state_root.join("sync-state.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let mut enabled_components = prev_sync.enabled_components;
    for c in &args.enable_components {
        if !enabled_components.contains(c) {
            enabled_components.push(c.clone());
        }
    }
    enabled_components.retain(|c| !args.disable_components.contains(c));

    let mut disabled_components = prev_sync.disabled_components;
    for c in &args.disable_components {
        if !disabled_components.contains(c) {
            disabled_components.push(c.clone());
        }
    }
    disabled_components.retain(|c| !args.enable_components.contains(c));

    // 3. Respaldo automático de directorios base y todos los destinos administrados activos
    if !args.no_backup {
        let backup_root = state_root.join("backups");
        let base_bak = backup_configs(&config_home, &backup_root, args.dry_run)?;
        let managed_targets: Vec<PathBuf> = dots_manifest
            .dotfiles
            .values()
            .chain(shell_manifest.dotfiles.values())
            .filter(|e| {
                !e.privileged
                    && is_component_enabled(
                        e.component.as_deref(),
                        e.optional,
                        &enabled_components,
                        &disabled_components,
                    )
            })
            .map(|e| expand_target_path(&e.target))
            .collect();
        if let Some(bak) =
            backup_managed_targets(&managed_targets, &config_home, &backup_root, base_bak, args.dry_run)?
        {
            println!("→ Respaldo de configuración: {}", bak.display());
        }
    }

    // 4. Paquetes de componentes activos
    let mut pkgs: Vec<String> = dots_manifest.packages.pacman.keys().cloned().collect();
    pkgs.extend(dots_manifest.packages.aur.keys().cloned());
    for entry in dots_manifest
        .dotfiles
        .values()
        .chain(shell_manifest.dotfiles.values())
    {
        if is_component_enabled(
            entry.component.as_deref(),
            entry.optional,
            &enabled_components,
            &disabled_components,
        ) {
            pkgs.extend(entry.packages.iter().cloned());
        }
    }
    pkgs.sort();
    pkgs.dedup();

    let helper = detect_aur_helper(args.aur_helper.as_deref());
    if args.dry_run {
        match &helper {
            Some(h) => println!("  [dry-run] {h} -S --needed ({} paquetes)", pkgs.len()),
            None if !pkgs.is_empty() => {
                println!("  [dry-run] ⚠ sin paru/yay: no se instalarían {} paquetes", pkgs.len());
            }
            None => {}
        }
    } else if !pkgs.is_empty() {
        let helper = helper.ok_or(
            "No se encontró paru ni yay. Instala uno de ellos o pasa --aur-helper para instalar los paquetes del manifiesto",
        )?;
        let mut cmd = Command::new(&helper);
        cmd.args(["-S", "--needed"]);
        if args.noconfirm {
            cmd.arg("--noconfirm");
        }
        cmd.args(&pkgs);
        let status = cmd.status().map_err(|e| format!("{helper}: {e}"))?;
        if !status.success() {
            return Err(format!("{helper} falló con código {:?}", status.code()));
        }
    }

    // 5. Despliegue atómico de archivos
    for (repo, manifest) in [(&dots_root, &dots_manifest), (&shell_root, &shell_manifest)] {
        for (name, entry) in &manifest.dotfiles {
            if !is_component_enabled(
                entry.component.as_deref(),
                entry.optional,
                &enabled_components,
                &disabled_components,
            ) {
                continue;
            }
            let n = deploy_repo_entry(repo, entry, args.dry_run)?;
            println!("  ✔ {} ({n} archivo(s))", name);
        }
    }

    if !args.dry_run {
        for dir in &dots_manifest.directories.paths {
            fs::create_dir_all(expand_target_path(dir))
                .map_err(|e| format!("No se pudo crear directorio {dir}: {e}"))?;
        }

        // 6. Post-install hooks
        let reload = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .status()
            .map_err(|e| format!("systemctl --user daemon-reload: {e}"))?;
        if !reload.success() {
            return Err("Falló systemctl --user daemon-reload".to_string());
        }
        for (svc, rule) in &dots_manifest.services.user {
            if rule.enabled {
                let st = Command::new("systemctl")
                    .args(["--user", "enable", svc])
                    .status()
                    .map_err(|e| format!("systemctl --user enable {svc}: {e}"))?;
                if !st.success() {
                    return Err(format!("Falló systemctl --user enable {svc}"));
                }
            }
            if rule.active {
                let st = Command::new("systemctl")
                    .args(["--user", "restart", svc])
                    .status()
                    .map_err(|e| format!("systemctl --user restart {svc}: {e}"))?;
                if !st.success() {
                    return Err(format!("Falló systemctl --user restart {svc}"));
                }
            }
        }

        if let Some(state) = theme::load_theme_state() {
            theme::render_all_templates(&state)
                .map_err(|e| format!("Falló el renderizado de plantillas de tema: {e}"))?;
        } else {
            theme::apply_preset("dark")
                .map_err(|e| format!("Falló al aplicar preset de tema inicial: {e}"))?;
        }

        let rev_of = |r: &Path| -> Option<String> {
            Command::new("git")
                .args(["-C", r.to_str().unwrap_or(""), "rev-parse", "HEAD"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        };
        let sync = SyncState {
            cli_rev: rev_of(&cli_repo),
            dots_rev: rev_of(&dots_repo),
            shell_rev: rev_of(&shell_repo),
            enabled_components,
            disabled_components,
        };
        if let Ok(json) = serde_json::to_string_pretty(&sync) {
            let _ = atomic_write_bytes(&state_root.join("sync-state.json"), json.as_bytes(), 0o644);
        }
    }

    println!("\n  \x1b[1;32m✔ Instalación Twili completada.\x1b[0m");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_component_filtering_enable_and_disable() {
        let enabled = vec!["sddm".to_string(), "user-templates".to_string()];
        let disabled = vec!["kitty".to_string()];

        assert!(is_component_enabled(Some("hyprland"), false, &enabled, &disabled));
        assert!(!is_component_enabled(Some("kitty"), false, &enabled, &disabled));
        assert!(is_component_enabled(Some("sddm"), true, &enabled, &disabled));
        assert!(!is_component_enabled(Some("gaming"), true, &enabled, &disabled));
    }

    #[test]
    fn test_backup_configs_creates_snapshot_before_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("config");
        let bak_root = tmp.path().join("backups");
        fs::create_dir_all(cfg.join("kitty")).unwrap();
        fs::write(cfg.join("kitty/kitty.conf"), "font_size 12\n").unwrap();

        let bak_dir = backup_configs(&cfg, &bak_root, false).unwrap().unwrap();
        assert!(bak_dir.join("kitty/kitty.conf").is_file());
        assert_eq!(fs::read_to_string(bak_dir.join("kitty/kitty.conf")).unwrap(), "font_size 12\n");
    }

    #[test]
    fn test_install_dry_run_makes_no_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("config");
        let bak_root = tmp.path().join("backups");
        fs::create_dir_all(cfg.join("hypr")).unwrap();

        let planned = backup_configs(&cfg, &bak_root, true).unwrap().unwrap();
        assert!(!planned.exists(), "dry-run must not write backup directory");
    }

    #[test]
    fn test_detect_legacy_symlinks_finds_monorepo_links() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("config");
        fs::create_dir_all(cfg.join("kitty")).unwrap();
        std::os::unix::fs::symlink("/home/user/Twili/src/kitty/files/kitty.conf", cfg.join("kitty/kitty.conf")).unwrap();

        let found = find_legacy_symlinks(&cfg);
        assert_eq!(found, vec![cfg.join("kitty/kitty.conf")]);
    }

    #[test]
    fn test_backup_configs_preserves_symlinks() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("config");
        let bak_root = tmp.path().join("backups");
        fs::create_dir_all(cfg.join("quickshell/services")).unwrap();
        fs::write(cfg.join("quickshell/Theme.qml"), "pragma Singleton\n").unwrap();
        std::os::unix::fs::symlink("../Theme.qml", cfg.join("quickshell/services/Theme.qml")).unwrap();

        let bak_dir = backup_configs(&cfg, &bak_root, false).unwrap().unwrap();
        let backed_link = bak_dir.join("quickshell/services/Theme.qml");
        assert_eq!(fs::read_link(&backed_link).unwrap(), PathBuf::from("../Theme.qml"));
    }
}
