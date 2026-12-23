use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::manifest::DotfileEntry;
use crate::theme::atomic_write_bytes;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SyncState {
    pub cli_rev: Option<String>,
    pub dots_rev: Option<String>,
    pub shell_rev: Option<String>,
    #[serde(default)]
    pub enabled_components: Vec<String>,
    #[serde(default)]
    pub disabled_components: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
struct UpdatePackagesTable {
    #[serde(default)]
    pacman: BTreeMap<String, String>,
    #[serde(default)]
    aur: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, Default)]
struct UpdateServiceRule {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    active: bool,
}

#[derive(Debug, Deserialize, Default)]
struct UpdateServicesTable {
    #[serde(default)]
    user: BTreeMap<String, UpdateServiceRule>,
}

#[derive(Debug, Deserialize)]
struct ManifestFile {
    #[serde(default)]
    packages: UpdatePackagesTable,
    #[serde(default)]
    services: UpdateServicesTable,
    #[serde(default)]
    dotfiles: BTreeMap<String, DotfileEntry>,
}

#[derive(Debug, Default)]
pub struct DeployReport {
    pub updated: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    pub conflicts_twili_new: Vec<PathBuf>,
    pub privileged_pending: Vec<String>,
    pub changed_sources: Vec<String>,
}

pub fn cmd_exists(bin: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        let p = dir.join(bin);
        fs::metadata(&p)
            .map(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
            .unwrap_or(false)
    })
}

pub fn expand_target_path(raw: &str) -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let xdg_config = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    let xdg_data = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
    let xdg_state = std::env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{home}/.local/state"));
    let xdg_cache = std::env::var("XDG_CACHE_HOME").unwrap_or_else(|_| format!("{home}/.cache"));

    let expanded = raw
        .replace("$XDG_CONFIG_HOME", &xdg_config)
        .replace("$XDG_DATA_HOME", &xdg_data)
        .replace("$XDG_STATE_HOME", &xdg_state)
        .replace("$XDG_CACHE_HOME", &xdg_cache)
        .replace("$HOME", &home);
    PathBuf::from(expanded)
}

fn twili_state_root() -> PathBuf {
    expand_target_path("$XDG_STATE_HOME/twili")
}

fn sync_state_path() -> PathBuf {
    twili_state_root().join("sync-state.json")
}

fn load_sync_state() -> SyncState {
    fs::read_to_string(sync_state_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_sync_state(state: &SyncState) -> Result<(), String> {
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    atomic_write_bytes(&sync_state_path(), json.as_bytes(), 0o644)
}

fn git_output(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}

/// Reads many git blobs with a single `git cat-file --batch` process.
/// `specs` are revision-qualified paths, e.g. `HEAD:kitty/kitty.conf`.
pub fn batch_blobs(repo: &Path, specs: &[String]) -> Result<Vec<Vec<u8>>, String> {
    use std::io::Write;
    use std::process::Stdio;

    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let mut child = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git cat-file: {e}"))?;
    {
        let mut stdin = child.stdin.take().ok_or("git cat-file: stdin cerrado")?;
        let input: String = specs.iter().map(|s| format!("{s}\n")).collect();
        // Write on a thread so a large tree cannot fill git's stdout pipe and deadlock.
        std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("git cat-file: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }

    let mut buf = out.stdout.as_slice();
    let mut blobs = Vec::with_capacity(specs.len());
    for spec in specs {
        let nl = buf
            .iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| format!("git cat-file: respuesta truncada para {spec}"))?;
        let header = String::from_utf8_lossy(&buf[..nl]);
        buf = &buf[nl + 1..];
        let size = header
            .split_whitespace()
            .nth(2)
            .ok_or_else(|| format!("git cat-file: objeto ausente {spec}"))?
            .parse::<usize>()
            .map_err(|e| e.to_string())?;
        if buf.len() < size {
            return Err(format!("git cat-file: blob incompleto {spec}"));
        }
        blobs.push(buf[..size].to_vec());
        buf = &buf[size..];
        if buf.first() == Some(&b'\n') {
            buf = &buf[1..];
        }
    }
    Ok(blobs)
}

/// True when a managed repo has uncommitted changes to tracked files.
/// Untracked files (e.g. `target/`) are ignored on purpose.
pub fn has_tracked_changes(repo: &Path) -> bool {
    git_output(repo, &["status", "--porcelain", "--untracked-files=no"])
        .map(|out| !out.is_empty())
        .unwrap_or(false)
}

fn repo_head_rev(repo: &Path) -> Option<String> {
    git_output(repo, &["rev-parse", "HEAD"])
        .ok()
        .map(|b| String::from_utf8_lossy(&b).trim().to_string())
        .filter(|s| !s.is_empty())
}

fn privileged_entry_differs(repo: &Path, rev: &str, entry: &DotfileEntry) -> Result<bool, String> {
    let src = entry.source.trim_end_matches('/');
    let target_base = expand_target_path(&entry.target);
    let listed = git_output(repo, &["ls-tree", "-r", rev, "--", src])?;
    let entries: Vec<(String, String)> = String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|l| {
            let (meta, path) = l.split_once('\t')?;
            let git_mode = meta.split_whitespace().next()?.to_string();
            Some((git_mode, path.trim().to_string()))
        })
        .collect();
    if entries.is_empty() {
        return Ok(false);
    }
    let specs: Vec<String> = entries.iter().map(|(_, rel)| format!("{rev}:{rel}")).collect();
    let blobs = batch_blobs(repo, &specs)?;
    for ((git_mode, rel), new_bytes) in entries.into_iter().zip(blobs) {
        let dest = if rel == src {
            target_base.clone()
        } else if let Some(sub) = rel.strip_prefix(&format!("{src}/")) {
            target_base.join(sub)
        } else {
            continue;
        };
        if git_mode == "120000" {
            let link_target = String::from_utf8(new_bytes).map_err(|e| e.to_string())?;
            if fs::read_link(&dest).ok().as_deref() != Some(Path::new(&link_target)) {
                return Ok(true);
            }
        } else if fs::read(&dest).ok().as_deref() != Some(new_bytes.as_slice()) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn list_privileged_pending(
    repo: &Path,
    manifest_rel: &str,
    rev: &str,
    enabled_components: &[String],
    disabled_components: &[String],
) -> Result<Vec<String>, String> {
    let manifest_bytes = git_output(repo, &["show", &format!("{rev}:{manifest_rel}")])?;
    let manifest_str = String::from_utf8(manifest_bytes).map_err(|e| e.to_string())?;
    let manifest: ManifestFile = toml::from_str(&manifest_str).map_err(|e| e.to_string())?;
    let mut pending = Vec::new();
    for entry in manifest.dotfiles.values() {
        if !entry.privileged
            || !crate::install::is_component_enabled(
                entry.component.as_deref(),
                entry.optional,
                enabled_components,
                disabled_components,
            )
        {
            continue;
        }
        if privileged_entry_differs(repo, rev, entry)? {
            let src = entry.source.trim_end_matches('/');
            pending.push(format!("{src} -> {}", entry.target));
        }
    }
    Ok(pending)
}

fn fetch_origin_main(repo: &Path) -> Result<String, String> {
    if !repo.join(".git").is_dir() {
        return Err(format!(
            "Repositorio no inicializado en {}. Ejecuta install.sh primero.",
            repo.display()
        ));
    }
    git_output(repo, &["fetch", "--prune", "origin", "main"])?;
    let rev = git_output(repo, &["rev-parse", "origin/main"])?;
    Ok(String::from_utf8_lossy(&rev).trim().to_string())
}

pub fn parse_mode(raw: Option<&str>, rel_path: &str) -> u32 {
    if let Some(m) = raw {
        if let Ok(parsed) = u32::from_str_radix(m.trim_start_matches("0o"), 8) {
            return parsed;
        }
    }
    if rel_path.ends_with(".sh") || rel_path.starts_with("bin/") {
        0o755
    } else {
        0o644
    }
}

fn atomic_symlink(dest: &Path, target: &str) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let fname = dest.file_name().and_then(|n| n.to_str()).unwrap_or("link");
    let tmp = dest.with_file_name(format!(".{fname}.twili-tmp-{}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    std::os::unix::fs::symlink(target, &tmp).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&tmp, dest) {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

fn twili_new_path(dest: &Path) -> PathBuf {
    let fname = dest.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    dest.with_file_name(format!("{fname}.twili-new"))
}

/// Despliega los archivos declarados en `manifest_rel` dentro de `repo`, detectando
/// ediciones locales contra `old_rev` para no sobrescribir cambios manuales sin `--force`.
pub fn deploy_manifest_repo(
    repo: &Path,
    manifest_rel: &str,
    old_rev: Option<&str>,
    new_rev: &str,
    dry_run: bool,
    force: bool,
) -> Result<DeployReport, String> {
    deploy_manifest_repo_with_components(repo, manifest_rel, old_rev, new_rev, dry_run, force, &[], &[])
}

#[allow(clippy::too_many_arguments)]
pub fn deploy_manifest_repo_with_components(
    repo: &Path,
    manifest_rel: &str,
    old_rev: Option<&str>,
    new_rev: &str,
    dry_run: bool,
    force: bool,
    enabled_components: &[String],
    disabled_components: &[String],
) -> Result<DeployReport, String> {
    let manifest_bytes = git_output(repo, &["show", &format!("{new_rev}:{manifest_rel}")])?;
    let manifest_str = String::from_utf8(manifest_bytes).map_err(|e| e.to_string())?;
    let manifest: ManifestFile = toml::from_str(&manifest_str).map_err(|e| e.to_string())?;

    if has_tracked_changes(repo) && !force {
        return Err(format!(
            "{} tiene cambios locales sin commitear; guarda o descarta esos cambios antes de actualizar",
            repo.display()
        ));
    }

    let head_rev = repo_head_rev(repo);
    let effective_old_rev = old_rev.or(head_rev.as_deref());

    let mut report = DeployReport::default();

    for entry in manifest.dotfiles.values() {
        if !crate::install::is_component_enabled(
            entry.component.as_deref(),
            entry.optional,
            enabled_components,
            disabled_components,
        ) {
            continue;
        }
        let src = entry.source.trim_end_matches('/');
        if entry.privileged {
            if privileged_entry_differs(repo, new_rev, entry)? {
                report.privileged_pending.push(format!("{src} -> {}", entry.target));
                report.changed_sources.push(src.to_string());
            }
            continue;
        }

        let target_base = expand_target_path(&entry.target);
        let listed = git_output(repo, &["ls-tree", "-r", new_rev, "--", src])?;
        let entries: Vec<(String, String)> = String::from_utf8_lossy(&listed)
            .lines()
            .filter_map(|l| {
                let (meta, path) = l.split_once('\t')?;
                let git_mode = meta.split_whitespace().next()?.to_string();
                Some((git_mode, path.trim().to_string()))
            })
            .collect();

        let new_paths: HashSet<String> = entries.iter().map(|(_, rel)| rel.clone()).collect();
        let specs: Vec<String> = entries
            .iter()
            .map(|(_, rel)| format!("{new_rev}:{rel}"))
            .collect();
        let blobs = batch_blobs(repo, &specs)?;

        for ((git_mode, rel), new_bytes) in entries.into_iter().zip(blobs) {
            let dest = if rel == src {
                target_base.clone()
            } else if let Some(sub) = rel.strip_prefix(&format!("{src}/")) {
                target_base.join(sub)
            } else {
                continue;
            };

            if git_mode == "120000" {
                let link_target = String::from_utf8(new_bytes).map_err(|e| e.to_string())?;
                if fs::read_link(&dest).ok().as_deref() == Some(Path::new(&link_target)) {
                    continue;
                }
                if !dry_run {
                    atomic_symlink(&dest, &link_target)?;
                }
                report.updated.push(dest);
                report.changed_sources.push(rel);
                continue;
            }

            let mode = if git_mode == "100755" && entry.mode.is_none() {
                0o755
            } else {
                parse_mode(entry.mode.as_deref(), &rel)
            };

            let is_cur_symlink = fs::symlink_metadata(&dest)
                .is_ok_and(|m| m.file_type().is_symlink());
            if !is_cur_symlink {
                if let Ok(cur_bytes) = fs::read(&dest) {
                    if cur_bytes == new_bytes {
                        continue;
                    }
                    let locally_edited = match effective_old_rev
                        .and_then(|old| git_output(repo, &["show", &format!("{old}:{rel}")]).ok())
                    {
                        Some(old_bytes) => cur_bytes != old_bytes,
                        None => true,
                    };

                    if locally_edited && !force {
                        let conflict_dest = twili_new_path(&dest);
                        if !dry_run {
                            atomic_write_bytes(&conflict_dest, &new_bytes, mode)?;
                        }
                        report.conflicts_twili_new.push(conflict_dest);
                        continue;
                    }
                }
            }

            if !dry_run {
                atomic_write_bytes(&dest, &new_bytes, mode)?;
            }
            report.updated.push(dest);
            report.changed_sources.push(rel);
        }

        // Prune obsolete files removed/renamed since effective_old_rev only if unmodified by the user
        if let Some(old) = effective_old_rev.filter(|o| *o != new_rev) {
            if let Ok(old_listed) = git_output(repo, &["ls-tree", "-r", old, "--", src]) {
                for line in String::from_utf8_lossy(&old_listed).lines() {
                    let Some((meta, rel)) = line.split_once('\t') else { continue };
                    let rel = rel.trim();
                    if new_paths.contains(rel) {
                        continue;
                    }
                    let dest = if rel == src {
                        target_base.clone()
                    } else if let Some(sub) = rel.strip_prefix(&format!("{src}/")) {
                        target_base.join(sub)
                    } else {
                        continue;
                    };
                    if fs::symlink_metadata(&dest).is_err() {
                        continue;
                    }
                    let old_mode = meta.split_whitespace().next().unwrap_or("100644");
                    let Ok(old_bytes) = git_output(repo, &["show", &format!("{old}:{rel}")]) else {
                        continue;
                    };
                    let unmodified = if old_mode == "120000" {
                        String::from_utf8(old_bytes)
                            .ok()
                            .is_some_and(|t| fs::read_link(&dest).ok().as_deref() == Some(Path::new(&t)))
                    } else {
                        fs::read(&dest).ok().as_deref() == Some(old_bytes.as_slice())
                    };
                    if unmodified {
                        if !dry_run {
                            let _ = fs::remove_file(&dest);
                        }
                        report.removed.push(dest);
                        report.changed_sources.push(rel.to_string());
                    }
                }
            }
        }
    }

    if !dry_run {
        git_output(repo, &["reset", "--hard", new_rev])?;
    }

    Ok(report)
}

fn self_update_cli(
    cli_repo: &Path,
    new_rev: &str,
    state: &mut SyncState,
    dry_run: bool,
    force: bool,
) -> Result<(), String> {
    println!("→ Actualizando twili-cli ({new_rev})...");
    if dry_run {
        println!("  [dry-run] Compilaría twili-cli y re-ejecutaría en ~/.local/bin/twili");
        return Ok(());
    }

    if has_tracked_changes(cli_repo) && !force {
        return Err(format!(
            "{} tiene cambios locales sin commitear; guarda o descarta esos cambios antes de actualizar",
            cli_repo.display()
        ));
    }

    git_output(cli_repo, &["reset", "--hard", new_rev])?;
    let status = Command::new("cargo")
        .args(["build", "--release", "--locked", "--manifest-path"])
        .arg(cli_repo.join("Cargo.toml"))
        .status()
        .map_err(|e| format!("cargo build --release: {e}"))?;
    if !status.success() {
        return Err("Falló la compilación de twili-cli".to_string());
    }

    let built_bin = cli_repo.join("target/release/twili");
    let bin_bytes = fs::read(&built_bin).map_err(|e| e.to_string())?;
    let dest_bin = expand_target_path("$HOME/.local/bin/twili");
    atomic_write_bytes(&dest_bin, &bin_bytes, 0o755)?;
    let _ = Command::new("systemctl")
        .args(["--user", "try-restart", "twili-wallpaper-guard.service"])
        .status();

    state.cli_rev = Some(new_rev.to_string());
    save_sync_state(state)?;

    let mut cmd = Command::new(&dest_bin);
    cmd.arg("update").arg("--skip-cli-self-update");
    if force {
        cmd.arg("--force");
    }
    let err = cmd.exec();
    Err(format!("Error al re-ejecutar {}: {err}", dest_bin.display()))
}

fn disable_legacy_skwd_daemon(dry_run: bool) {
    let active = Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", "skwd-daemon.service"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let enabled = Command::new("systemctl")
        .args(["--user", "is-enabled", "--quiet", "skwd-daemon.service"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !active && !enabled {
        return;
    }
    if dry_run {
        println!("  [dry-run] systemctl --user disable --now skwd-daemon.service");
    } else {
        println!("  → Desactivando servicio legado skwd-daemon.service...");
        let _ = Command::new("systemctl")
            .args(["--user", "disable", "--now", "skwd-daemon.service"])
            .status();
    }
}

fn install_missing_manifest_packages(
    dots_repo: &Path,
    shell_repo: &Path,
    enabled_components: &[String],
    disabled_components: &[String],
    dry_run: bool,
) -> Result<(), String> {
    let mut required = Vec::new();
    for (repo, manifest_rel) in [(dots_repo, "packages.toml"), (shell_repo, "manifest.toml")] {
        let content = git_output(repo, &["show", &format!("origin/main:{manifest_rel}")])
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .or_else(|| fs::read_to_string(repo.join(manifest_rel)).ok());
        let Some(content) = content else { continue };
        let Ok(manifest) = toml::from_str::<ManifestFile>(&content) else { continue };
        required.extend(manifest.packages.pacman.keys().cloned());
        required.extend(manifest.packages.aur.keys().cloned());
        for entry in manifest.dotfiles.values() {
            if crate::install::is_component_enabled(
                entry.component.as_deref(),
                entry.optional,
                enabled_components,
                disabled_components,
            ) {
                required.extend(entry.packages.iter().cloned());
            }
        }
    }
    required.sort();
    required.dedup();
    if required.is_empty() {
        return Ok(());
    }

    let installed: HashSet<String> = Command::new("pacman")
        .arg("-Qq")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|l| l.trim().to_string())
                .collect()
        })
        .unwrap_or_default();

    let missing: Vec<String> = required
        .into_iter()
        .filter(|p| !installed.contains(p))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }

    if dry_run {
        println!("  [dry-run] Instalaría {} paquete(s) nuevo(s): {}", missing.len(), missing.join(", "));
        return Ok(());
    }

    let helper = crate::install::detect_aur_helper(None).ok_or_else(|| {
        format!(
            "Faltan paquetes nuevos ({}) y no se encontró paru ni yay para instalarlos",
            missing.join(", ")
        )
    })?;
    println!("→ Instalando {} paquete(s) nuevo(s) del manifiesto...", missing.len());
    let status = Command::new(&helper)
        .args(["-S", "--needed"])
        .args(&missing)
        .status()
        .map_err(|e| format!("{helper}: {e}"))?;
    if !status.success() {
        return Err(format!("{helper} falló instalando paquetes nuevos ({:?})", status.code()));
    }
    Ok(())
}

fn run_post_hooks(changed_sources: &[String], dots_repo: &Path, dry_run: bool) {
    let hypr_changed = changed_sources.iter().any(|s| s.starts_with("hyprland/"));
    let qs_changed = changed_sources.iter().any(|s| s.starts_with("quickshell/"));
    let systemd_changed = changed_sources.iter().any(|s| s.starts_with("systemd/user/"));

    if systemd_changed {
        if dry_run {
            println!("  [dry-run] systemctl --user daemon-reload");
        } else {
            let _ = Command::new("systemctl").args(["--user", "daemon-reload"]).status();
        }
        if let Ok(content) = fs::read_to_string(dots_repo.join("packages.toml")) {
            if let Ok(manifest) = toml::from_str::<ManifestFile>(&content) {
                for (svc, rule) in &manifest.services.user {
                    if rule.enabled {
                        if dry_run {
                            println!("  [dry-run] systemctl --user enable {svc}");
                        } else {
                            let _ = Command::new("systemctl").args(["--user", "enable", svc]).status();
                        }
                    }
                    if rule.active {
                        if dry_run {
                            println!("  [dry-run] systemctl --user restart {svc}");
                        } else {
                            let _ = Command::new("systemctl").args(["--user", "restart", svc]).status();
                        }
                    }
                }
            }
        }
    }

    if hypr_changed {
        if dry_run {
            println!("  [dry-run] hyprctl reload");
        } else {
            let _ = Command::new("hyprctl").arg("reload").status();
        }
    }
    if qs_changed {
        if dry_run {
            println!("  [dry-run] systemctl --user restart twili-shell.service");
        } else {
            let _ = Command::new("systemctl")
                .args(["--user", "restart", "twili-shell.service"])
                .status();
        }
    }
}

pub fn run_update(dry_run: bool, force: bool, skip_cli_self_update: bool) -> Result<(), String> {
    let repos_dir = twili_state_root().join("repos");
    let cli_repo = repos_dir.join("twili-cli");
    let dots_repo = repos_dir.join("twili-dots");
    let shell_repo = repos_dir.join("twili");

    let mut state = load_sync_state();

    // Fase 1: Fetch
    let remote_cli = fetch_origin_main(&cli_repo)?;
    let remote_dots = fetch_origin_main(&dots_repo)?;
    let remote_shell = fetch_origin_main(&shell_repo)?;

    let cli_changed = state.cli_rev.as_deref() != Some(remote_cli.as_str());
    let dots_changed = state.dots_rev.as_deref() != Some(remote_dots.as_str());
    let shell_changed = state.shell_rev.as_deref() != Some(remote_shell.as_str());

    disable_legacy_skwd_daemon(dry_run);

    let dots_head = repo_head_rev(&dots_repo);
    let shell_head = repo_head_rev(&shell_repo);

    if !cli_changed && !dots_changed && !shell_changed && !force {
        println!("Twili ya está actualizado en la última revisión.");
        for (repo, manifest, rev) in [
            (&dots_repo, "packages.toml", remote_dots.as_str()),
            (&shell_repo, "manifest.toml", remote_shell.as_str()),
        ] {
            if let Ok(pending) = list_privileged_pending(
                repo,
                manifest,
                rev,
                &state.enabled_components,
                &state.disabled_components,
            ) {
                for p in pending {
                    println!("  ! Requiere sincronización manual con privilegios: {p}");
                }
            }
        }
        return Ok(());
    }

    // Fase 2: Self-update del CLI
    if (cli_changed || force) && !skip_cli_self_update {
        self_update_cli(&cli_repo, &remote_cli, &mut state, dry_run, force)?;
    }

    // Fase 2.5: Instalar paquetes nuevos antes de copiar archivos (leyendo origin/main)
    install_missing_manifest_packages(
        &dots_repo,
        &shell_repo,
        &state.enabled_components,
        &state.disabled_components,
        dry_run,
    )?;

    // Fase 3: Diff y despliegue atómico
    let mut all_changed_sources = Vec::new();
    for (repo, manifest, rev_opt, remote_rev, changed) in [
        (&dots_repo, "packages.toml", dots_head.as_deref(), remote_dots.as_str(), dots_changed),
        (&shell_repo, "manifest.toml", shell_head.as_deref(), remote_shell.as_str(), shell_changed),
    ] {
        if !changed && !force {
            continue;
        }
        let rep = deploy_manifest_repo_with_components(
            repo,
            manifest,
            rev_opt,
            remote_rev,
            dry_run,
            force,
            &state.enabled_components,
            &state.disabled_components,
        )?;
        for p in &rep.updated {
            println!("  ✔ {}", p.display());
        }
        for p in &rep.removed {
            println!("  ✖ {} (obsoleto eliminado)", p.display());
        }
        for p in &rep.conflicts_twili_new {
            println!("  ⚠ Edición local preservada; nueva versión en {}", p.display());
        }
        for p in &rep.privileged_pending {
            println!("  ! Requiere sincronización manual con privilegios: {p}");
        }
        all_changed_sources.extend(rep.changed_sources);
    }

    // Fase 4: Hooks y persistencia de estado
    run_post_hooks(&all_changed_sources, &dots_repo, dry_run);
    if !dry_run {
        state.dots_rev = Some(remote_dots);
        state.shell_rev = Some(remote_shell);
        save_sync_state(&state)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn git_cmd(repo: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .expect("git command failed");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn init_test_repo(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        git_cmd(dir, &["init"]);
        git_cmd(dir, &["config", "user.email", "test@twili.local"]);
        git_cmd(dir, &["config", "user.name", "Twili Test"]);
    }

    #[test]
    fn test_atomic_write_bytes_mode_and_cleanup() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("bin/script.sh");
        atomic_write_bytes(&target, b"#!/bin/sh\necho ok\n", 0o755).unwrap();

        let mode = fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);

        let leftovers: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains("twili-tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "No deben quedar archivos temporales");
    }

    #[test]
    fn test_conflict_detection_writes_twili_new() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let dest = tmp.path().join("dest/kitty.conf");
        init_test_repo(&repo);

        fs::create_dir_all(repo.join("kitty")).unwrap();
        fs::write(repo.join("kitty/kitty.conf"), "font_size 11\n").unwrap();
        fs::write(
            repo.join("packages.toml"),
            format!("[dotfiles.kitty]\nsource = \"kitty/kitty.conf\"\ntarget = \"{}\"\n", dest.display()),
        )
        .unwrap();
        git_cmd(&repo, &["add", "."]);
        git_cmd(&repo, &["commit", "-m", "v1"]);
        let rev1 = git_cmd(&repo, &["rev-parse", "HEAD"]);

        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::write(&dest, "font_size 14 # user edit\n").unwrap();

        fs::write(repo.join("kitty/kitty.conf"), "font_size 12\n").unwrap();
        git_cmd(&repo, &["add", "."]);
        git_cmd(&repo, &["commit", "-m", "v2"]);
        let rev2 = git_cmd(&repo, &["rev-parse", "HEAD"]);

        let rep = deploy_manifest_repo(&repo, "packages.toml", Some(&rev1), &rev2, false, false).unwrap();
        assert_eq!(rep.conflicts_twili_new, vec![tmp.path().join("dest/kitty.conf.twili-new")]);
        assert_eq!(fs::read_to_string(&dest).unwrap(), "font_size 14 # user edit\n");
        assert_eq!(fs::read_to_string(tmp.path().join("dest/kitty.conf.twili-new")).unwrap(), "font_size 12\n");
    }

    #[test]
    fn test_clean_deploy_updates_unmodified_file() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let dest = tmp.path().join("dest/kitty.conf");
        init_test_repo(&repo);

        fs::create_dir_all(repo.join("kitty")).unwrap();
        fs::write(repo.join("kitty/kitty.conf"), "font_size 11\n").unwrap();
        fs::write(
            repo.join("packages.toml"),
            format!("[dotfiles.kitty]\nsource = \"kitty/kitty.conf\"\ntarget = \"{}\"\n", dest.display()),
        )
        .unwrap();
        git_cmd(&repo, &["add", "."]);
        git_cmd(&repo, &["commit", "-m", "v1"]);
        let rev1 = git_cmd(&repo, &["rev-parse", "HEAD"]);

        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::write(&dest, "font_size 11\n").unwrap();

        fs::write(repo.join("kitty/kitty.conf"), "font_size 12\n").unwrap();
        git_cmd(&repo, &["add", "."]);
        git_cmd(&repo, &["commit", "-m", "v2"]);
        let rev2 = git_cmd(&repo, &["rev-parse", "HEAD"]);

        let rep = deploy_manifest_repo(&repo, "packages.toml", Some(&rev1), &rev2, false, false).unwrap();
        assert_eq!(rep.updated, vec![dest.clone()]);
        assert!(rep.conflicts_twili_new.is_empty());
        assert_eq!(fs::read_to_string(&dest).unwrap(), "font_size 12\n");
        assert_eq!(git_cmd(&repo, &["rev-parse", "HEAD"]), rev2);
    }

    #[test]
    fn test_git_symlink_120000_is_deployed_as_symlink() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let dest_dir = tmp.path().join("dest");
        init_test_repo(&repo);

        fs::create_dir_all(repo.join("quickshell/services")).unwrap();
        fs::write(repo.join("quickshell/Theme.qml"), "pragma Singleton\n").unwrap();
        std::os::unix::fs::symlink("../Theme.qml", repo.join("quickshell/services/Theme.qml")).unwrap();
        fs::write(
            repo.join("manifest.toml"),
            format!("[dotfiles.qs]\nsource = \"quickshell\"\ntarget = \"{}\"\n", dest_dir.display()),
        )
        .unwrap();
        git_cmd(&repo, &["add", "."]);
        git_cmd(&repo, &["commit", "-m", "v1"]);
        let rev = git_cmd(&repo, &["rev-parse", "HEAD"]);

        let rep = deploy_manifest_repo(&repo, "manifest.toml", None, &rev, false, false).unwrap();
        let link_dest = dest_dir.join("services/Theme.qml");
        assert!(rep.updated.contains(&link_dest));
        assert_eq!(fs::read_link(&link_dest).unwrap(), PathBuf::from("../Theme.qml"));
    }

    #[test]
    fn test_update_skips_disabled_optional_component() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let dest = tmp.path().join("dest/gamemode.ini");
        init_test_repo(&repo);

        fs::write(repo.join("gamemode.ini"), "[general]\n").unwrap();
        fs::write(
            repo.join("packages.toml"),
            format!("[dotfiles.gamemode]\nsource = \"gamemode.ini\"\ntarget = \"{}\"\ncomponent = \"gaming\"\noptional = true\n", dest.display()),
        )
        .unwrap();
        git_cmd(&repo, &["add", "."]);
        git_cmd(&repo, &["commit", "-m", "v1"]);
        let rev = git_cmd(&repo, &["rev-parse", "HEAD"]);

        let rep = deploy_manifest_repo_with_components(&repo, "packages.toml", None, &rev, false, false, &[], &[]).unwrap();
        assert!(rep.updated.is_empty());
        assert!(!dest.exists());
    }

    #[test]
    fn test_update_replaces_symlink_with_regular_file_without_false_conflict() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let dest_dir = tmp.path().join("dest");
        init_test_repo(&repo);

        fs::create_dir_all(repo.join("quickshell/services")).unwrap();
        fs::write(repo.join("quickshell/Theme.qml"), "pragma Singleton // long content\n").unwrap();
        std::os::unix::fs::symlink("../Theme.qml", repo.join("quickshell/services/Theme.qml")).unwrap();
        fs::write(
            repo.join("manifest.toml"),
            format!("[dotfiles.qs]\nsource = \"quickshell\"\ntarget = \"{}\"\n", dest_dir.display()),
        )
        .unwrap();
        git_cmd(&repo, &["add", "."]);
        git_cmd(&repo, &["commit", "-m", "v1"]);
        let rev1 = git_cmd(&repo, &["rev-parse", "HEAD"]);

        deploy_manifest_repo(&repo, "manifest.toml", None, &rev1, false, false).unwrap();

        fs::remove_file(repo.join("quickshell/services/Theme.qml")).unwrap();
        fs::write(repo.join("quickshell/services/Theme.qml"), "// standalone\n").unwrap();
        git_cmd(&repo, &["add", "."]);
        git_cmd(&repo, &["commit", "-m", "v2"]);
        let rev2 = git_cmd(&repo, &["rev-parse", "HEAD"]);

        let rep = deploy_manifest_repo(&repo, "manifest.toml", Some(&rev1), &rev2, false, false).unwrap();
        assert!(rep.conflicts_twili_new.is_empty());
        assert_eq!(fs::read_to_string(dest_dir.join("services/Theme.qml")).unwrap(), "// standalone\n");
    }

    #[test]
    fn test_batch_blobs_reads_multiple_objects() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        init_test_repo(&repo);
        fs::write(repo.join("a.txt"), "alpha\n").unwrap();
        fs::write(repo.join("b.txt"), "beta\n").unwrap();
        git_cmd(&repo, &["add", "."]);
        git_cmd(&repo, &["commit", "-m", "v1"]);
        let rev = git_cmd(&repo, &["rev-parse", "HEAD"]);

        let blobs =
            batch_blobs(&repo, &[format!("{rev}:a.txt"), format!("{rev}:b.txt")]).unwrap();
        assert_eq!(blobs, vec![b"alpha\n".to_vec(), b"beta\n".to_vec()]);
    }
}
