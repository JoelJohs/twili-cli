use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn collect_files_by_ext(dir: &Path, extensions: &[&str], out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_files_by_ext(&p, extensions, out);
            } else if p.is_file() {
                if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                    if extensions.contains(&ext) {
                        out.push(p);
                    }
                }
            }
        }
    }
}

#[test]
fn test_no_hardcoded_home_paths_in_quickshell_and_hyprland() {
    let mut files = Vec::new();
    let qs_dir = if Path::new("../twili/quickshell").is_dir() {
        Path::new("../twili/quickshell").to_path_buf()
    } else {
        PathBuf::from(std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{}/.config", std::env::var("HOME").unwrap()))).join("quickshell")
    };
    let hypr_dir = if Path::new("../twili-dots/hyprland").is_dir() {
        Path::new("../twili-dots/hyprland").to_path_buf()
    } else {
        PathBuf::from(std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{}/.config", std::env::var("HOME").unwrap()))).join("hypr")
    };
    collect_files_by_ext(&qs_dir, &["qml", "js", "json"], &mut files);
    collect_files_by_ext(&hypr_dir, &["lua", "conf", "sh"], &mut files);

    let mut violations = Vec::new();
    for path in &files {
        let content = fs::read_to_string(path).expect("failed to read file");
        for (line_idx, line) in content.lines().enumerate() {
            if line.contains("/home/") {
                violations.push(format!("{}:{}: {}", path.display(), line_idx + 1, line.trim()));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Found hardcoded /home/ paths in shell files (must use XDG paths):\n{}",
        violations.join("\n")
    );
}

fn verify_balanced_braces(content: &str, is_lua: bool) -> Result<(), String> {
    let mut stack: Vec<(usize, char)> = Vec::new();
    let chars: Vec<char> = content.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut line = 1;
    let mut last_non_ws = '\0';

    while i < len {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }

        if !is_lua {
            // QML / JS single-line comment
            if c == '/' && i + 1 < len && chars[i + 1] == '/' {
                i += 2;
                while i < len && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            // QML / JS multi-line comment
            if c == '/' && i + 1 < len && chars[i + 1] == '*' {
                i += 2;
                while i + 1 < len && !(chars[i] == '*' && chars[i + 1] == '/') {
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
                i += 2;
                continue;
            }
            // Regex literal: /.../
            let regex_preceders = ['(', '[', '{', '=', ':', ',', ';', '!', '&', '|', '?', '~', '\0'];
            if c == '/' && regex_preceders.contains(&last_non_ws) {
                i += 1;
                while i < len {
                    let rc = chars[i];
                    if rc == '\n' {
                        line += 1;
                        break;
                    }
                    if rc == '\\' && i + 1 < len {
                        i += 2;
                        continue;
                    }
                    if rc == '/' {
                        i += 1;
                        // skip flags
                        while i < len && chars[i].is_ascii_alphabetic() {
                            i += 1;
                        }
                        break;
                    }
                    i += 1;
                }
                last_non_ws = '/';
                continue;
            }
            // Strings: ", ', `
            if c == '"' || c == '\'' || c == '`' {
                let quote = c;
                i += 1;
                while i < len {
                    let sc = chars[i];
                    if sc == '\n' {
                        line += 1;
                    }
                    if sc == '\\' && i + 1 < len {
                        i += 2;
                        continue;
                    }
                    if sc == quote {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                last_non_ws = quote;
                continue;
            }
        } else {
            // Lua comments: --[[ ... ]] or -- ...
            if c == '-' && i + 1 < len && chars[i + 1] == '-' {
                if i + 3 < len && chars[i + 2] == '[' && chars[i + 3] == '[' {
                    i += 4;
                    while i + 1 < len && !(chars[i] == ']' && chars[i + 1] == ']') {
                        if chars[i] == '\n' {
                            line += 1;
                        }
                        i += 1;
                    }
                    i += 2;
                    continue;
                } else {
                    i += 2;
                    while i < len && chars[i] != '\n' {
                        i += 1;
                    }
                    continue;
                }
            }
            // Lua strings: ", ', [[ ... ]]
            if c == '[' && i + 1 < len && chars[i + 1] == '[' {
                i += 2;
                while i + 1 < len && !(chars[i] == ']' && chars[i + 1] == ']') {
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
                i += 2;
                last_non_ws = ']';
                continue;
            }
            if c == '"' || c == '\'' {
                let quote = c;
                i += 1;
                while i < len {
                    let sc = chars[i];
                    if sc == '\n' {
                        line += 1;
                    }
                    if sc == '\\' && i + 1 < len {
                        i += 2;
                        continue;
                    }
                    if sc == quote {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                last_non_ws = quote;
                continue;
            }
        }

        if !c.is_whitespace() {
            last_non_ws = c;
        }

        // Bracket matching
        match c {
            '{' => stack.push((line, '{')),
            '}' => match stack.pop() {
                Some((_, '{')) => {}
                Some((open_line, other)) => {
                    return Err(format!(
                        "Línea {}: '}}' no coincide con '{}' abierta en línea {}",
                        line, other, open_line
                    ));
                }
                None => {
                    return Err(format!("Línea {}: '}}' de cierre sin llave de apertura", line));
                }
            },
            _ => {}
        }

        i += 1;
    }

    if let Some((open_line, open_char)) = stack.pop() {
        return Err(format!(
            "Llave '{}' abierta en línea {} nunca fue cerrada",
            open_char, open_line
        ));
    }

    Ok(())
}

#[test]
fn test_brace_syntax_balance_in_qml_and_hyprland() {
    let mut files = Vec::new();
    let qs_dir = if Path::new("../twili/quickshell").is_dir() {
        Path::new("../twili/quickshell")
    } else {
        return;
    };
    let hypr_dir = Path::new("../twili-dots/hyprland");
    collect_files_by_ext(qs_dir, &["qml", "js"], &mut files);
    if hypr_dir.is_dir() {
        collect_files_by_ext(hypr_dir, &["lua"], &mut files);
    }

    assert!(!files.is_empty(), "Shell files must be found");

    for path in &files {
        let content = fs::read_to_string(path).expect("failed to read file");
        let is_lua = path.extension().and_then(|s| s.to_str()) == Some("lua");
        if let Err(err) = verify_balanced_braces(&content, is_lua) {
            panic!("Error de balance de llaves en {}: {}", path.display(), err);
        }
    }
}

#[test]
fn test_packages_manifest_structure_and_dotfiles_integrity() {
    let manifest_path = Path::new("../twili-dots/packages.toml");
    if !manifest_path.is_file() {
        eprintln!("../twili-dots/packages.toml no presente en workspace aislado, omitiendo");
        return;
    }

    let content = fs::read_to_string(manifest_path).expect("failed to read packages.toml");
    let val: toml::Value = toml::from_str(&content).expect("packages.toml must be valid TOML");

    let root_table = val.as_table().expect("manifest root must be a table");
    assert!(root_table.contains_key("packages"), "packages table required");
    assert!(root_table.contains_key("services"), "services table required");
    assert!(root_table.contains_key("dotfiles"), "dotfiles table required");

    let dotfiles = root_table.get("dotfiles").and_then(|v| v.as_table()).expect("dotfiles table required");
    for (name, item) in dotfiles {
        if let Some(entry) = item.as_table() {
            if let Some(src) = entry.get("source").and_then(|v| v.as_str()) {
                let mapped = src
                    .trim_start_matches("src/")
                    .replace("/files", "")
                    .replace("quickshell", "../twili/quickshell");
                let candidate_dots = Path::new("../twili-dots").join(&mapped);
                let candidate_shell = Path::new(&mapped);
                assert!(
                    candidate_dots.exists() || candidate_shell.exists(),
                    "packages.toml dotfile [{}] source path does not exist: {} (checked {} and {})",
                    name,
                    src,
                    candidate_dots.display(),
                    candidate_shell.display()
                );
            }
        }
    }
}

#[test]
fn test_qmllint_syntax_validation() {
    let qmllint = Path::new("/usr/lib/qt6/bin/qmllint");
    let qs_dir = Path::new("../twili/quickshell");
    if !qmllint.is_file() || !qs_dir.is_dir() {
        eprintln!("qmllint o ../twili/quickshell no disponible, omitiendo");
        return;
    }

    let mut qml_files = Vec::new();
    collect_files_by_ext(qs_dir, &["qml"], &mut qml_files);
    assert!(!qml_files.is_empty(), "QML files must be present");

    let status = Command::new(qmllint)
        .args(&qml_files)
        .status()
        .expect("failed to run qmllint");

    assert!(status.success(), "qmllint reportó errores de sintaxis en los archivos QML");
}

#[test]
fn test_hyprland_rules_consolidation_contract() {
    let rules_dir = Path::new("../twili-dots/hyprland/rules");
    if !rules_dir.is_dir() {
        eprintln!("../twili-dots/hyprland/rules no presente, omitiendo");
        return;
    }
    let window_rules = fs::read_to_string(rules_dir.join("window_rules.lua"))
        .expect("failed to read window_rules.lua");

    assert!(
        !window_rules.contains("windowrulev2"),
        "window_rules.lua must not contain dead windowrulev2 assignments"
    );
    assert!(
        !rules_dir.join("workspaces.lua").exists(),
        "workspaces.lua must not exist (gaps_out already handles one or multiple windows)"
    );
}

#[test]
fn test_no_singleton_duplicated_across_paths_in_quickshell() {
    let qs_dir = Path::new("../twili/quickshell");
    if !qs_dir.is_dir() {
        eprintln!("../twili/quickshell no presente, omitiendo");
        return;
    }

    let mut qml_files = Vec::new();
    collect_files_by_ext(qs_dir, &["qml"], &mut qml_files);

    let mut singletons: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for path in &qml_files {
        let content = fs::read_to_string(path).expect("failed to read file");
        if content.lines().any(|line| line.trim() == "pragma Singleton") {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                singletons
                    .entry(stem.to_string())
                    .or_default()
                    .push(path.clone());
            }
        }
    }

    let duplicates: Vec<String> = singletons
        .iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(name, paths)| {
            let list: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
            format!("{}: {}", name, list.join(", "))
        })
        .collect();

    assert!(
        duplicates.is_empty(),
        "Singleton QML types must not exist at multiple paths:\n{}",
        duplicates.join("\n")
    );
}

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create copy dir");
    for entry in fs::read_dir(src).expect("read source dir") {
        let entry = entry.expect("read dir entry");
        let target = dst.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_dir_all(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy file");
        }
    }
}

const QUICKSHELL_LOADER_QML: &str = r#"import QtQuick
import Quickshell
import Quickshell.Io

ShellRoot {
    Component.onCompleted: {
        var files = [
            "Bar.qml",
            "Dashboard.qml",
            "popups/Dashboard/views/AppsView.qml",
            "popups/Dashboard/views/ConfigView.qml",
            "popups/Dashboard/views/HomeView.qml",
            "popups/Dashboard/views/SystemView.qml",
            "popups/Dashboard/cards/config/AppearancePage.qml",
            "popups/Dashboard/cards/config/DisplayPage.qml",
            "popups/Dashboard/cards/config/EnergyPage.qml",
            "popups/Dashboard/cards/config/KeybindsPage.qml",
            "popups/Dashboard/cards/config/LockBootPage.qml",
            "popups/Dashboard/cards/config/SystemConfigPage.qml",
            "popups/Dashboard/cards/config/WindowsPage.qml"
        ];
        var errors = [];
        var skipped = [];
        for (var i = 0; i < files.length; i++) {
            var comp = Qt.createComponent(Qt.resolvedUrl(files[i]), Component.PreferSynchronous);
            if (comp.status !== Component.Ready) {
                var lines = comp.errorString().split("\n");
                var other = [];
                for (var j = 0; j < lines.length; j++) {
                    var line = lines[j].trim();
                    if (line !== "" && line.indexOf("No PanelWindow backend loaded") === -1) {
                        other.push(line);
                    }
                }
                if (other.length === 0) {
                    skipped.push(files[i]);
                } else {
                    errors.push(files[i] + ": " + other.join(" "));
                }
            }
        }
        if (skipped.length > 0) {
            console.log("LOAD_SKIPPED: " + skipped.join(", "));
        }
        if (errors.length === 0) {
            console.log("LOAD_OK");
        } else {
            console.log("LOAD_ERROR: " + errors.join(" | "));
        }
        Qt.quit();
    }
}
"#;

#[test]
fn test_quickshell_shell_loads_in_isolated_copy() {
    let qs_dir = Path::new("../twili/quickshell");
    if !qs_dir.is_dir() {
        eprintln!("../twili/quickshell no presente, omitiendo test de carga de la shell");
        return;
    }
    if !Command::new("quickshell")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("quickshell no instalado, omitiendo test de carga de la shell");
        return;
    }

    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    let config = tmp.path().join("config");
    let state = tmp.path().join("state");
    let cache = tmp.path().join("cache");
    let runtime = tmp.path().join("runtime");
    for dir in [&home, &config, &state, &cache, &runtime] {
        fs::create_dir_all(dir).expect("create isolated dir");
    }
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))
        .expect("runtime dir must be 0700");

    let shell_dir = tmp.path().join("quickshell");
    copy_dir_all(qs_dir, &shell_dir);
    fs::write(shell_dir.join("shell.qml"), QUICKSHELL_LOADER_QML)
        .expect("write minimal shell.qml in copy only");

    let log_path = tmp.path().join("quickshell-load.log");
    let out = fs::File::create(&log_path).expect("create load log");
    let err = out.try_clone().expect("clone load log");
    let mut child = Command::new("quickshell")
        .arg("-p")
        .arg(&shell_dir)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &config)
        .env("XDG_STATE_HOME", &state)
        .env("XDG_CACHE_HOME", &cache)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nonexistent")
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err))
        .spawn()
        .expect("spawn quickshell");

    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let log = fs::read_to_string(&log_path).unwrap_or_default();
        if log.contains("LOAD_OK") {
            let _ = child.kill();
            let _ = child.wait();
            return;
        }
        if log.contains("LOAD_ERROR") {
            let _ = child.kill();
            let _ = child.wait();
            panic!("La shell no carga sus componentes:\n{}", log);
        }
        if let Some(status) = child.try_wait().expect("wait quickshell") {
            let log = fs::read_to_string(&log_path).unwrap_or_default();
            panic!("quickshell terminó con {} antes de LOAD_OK:\n{}", status, log);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let log = fs::read_to_string(&log_path).unwrap_or_default();
            panic!("Timeout de 20 s cargando la shell en copia aislada:\n{}", log);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}
