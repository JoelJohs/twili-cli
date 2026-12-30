use std::collections::{BTreeMap, BTreeSet};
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
import QtQuick.Window
import Quickshell
import Quickshell.Io
import "Calc.js" as Calc

ShellRoot {
    id: root

    property var errors: []
    property var skipped: []
    property var lockWindow: null
    property var lockItem: null
    property var lockComp: null
    property int lockIndex: -1
    property var lockStyles: [
        { label: "side-card", preset: "side-card", expected: "side-card" },
        { label: "notch-frame", preset: "notch-frame", expected: "notch-frame" },
        { label: "caelestia-bento", preset: "caelestia-bento", expected: "caelestia-bento" },
        { label: "minimal-center", preset: "minimal-center", expected: "minimal-center" },
        { label: "inventado", preset: "estilo-inventado", expected: "side-card" }
    ]

    function currentLockLabel(): string {
        return root.lockIndex >= 0 && root.lockIndex < root.lockStyles.length
            ? root.lockStyles[root.lockIndex].label : "";
    }

    function finishLockStyle(): void {
        console.log("LOCK_STYLE_END " + root.currentLockLabel());
        if (root.lockItem) {
            root.lockItem.destroy();
            root.lockItem = null;
        }
        if (root.lockComp) {
            root.lockComp.destroy();
            root.lockComp = null;
        }
        Qt.callLater(root.nextLockStyle);
    }

    function nextLockStyle(): void {
        root.lockIndex += 1;
        if (root.lockIndex >= root.lockStyles.length) {
            if (root.lockWindow) {
                root.lockWindow.destroy();
                root.lockWindow = null;
            }
            if (root.skipped.length > 0) {
                console.log("LOAD_SKIPPED: " + root.skipped.join(", "));
            }
            if (root.errors.length === 0) {
                console.log("LOAD_OK");
            } else {
                console.log("LOAD_ERROR: " + root.errors.join(" | "));
            }
            Qt.quit();
            return;
        }
        var spec = root.lockStyles[root.lockIndex];
        console.log("LOCK_STYLE_BEGIN " + spec.label);
        if (!root.lockWindow) {
            try {
                root.lockWindow = Qt.createQmlObject(
                    'import QtQuick.Window; Window { visible: true; width: 1920; height: 1080; }',
                    root, "LockTestWindow");
            } catch (e) {
                root.errors.push("lock " + spec.label + ": no se pudo crear la ventana: " + e);
                root.finishLockStyle();
                return;
            }
        }
        var comp = Qt.createComponent(Qt.resolvedUrl("popups/lock/LockContent.qml"), Component.PreferSynchronous);
        if (comp.status !== Component.Ready) {
            root.errors.push("lock " + spec.label + ": no carga LockContent.qml: " + comp.errorString());
            root.finishLockStyle();
            return;
        }
        root.lockComp = comp;
        var item = null;
        try {
            item = comp.createObject(root.lockWindow.contentItem, {
                width: 1920,
                height: 1080,
                preset: spec.preset
            });
        } catch (e) {
            root.errors.push("lock " + spec.label + ": error al crear LockContent: " + e);
            root.finishLockStyle();
            return;
        }
        if (!item) {
            root.errors.push("lock " + spec.label + ": createObject devolvió null: " + comp.errorString());
            root.finishLockStyle();
            return;
        }
        root.lockItem = item;
        lockCheckTimer.restart();
    }

    function checkLockStyle(): void {
        var spec = root.lockStyles[root.lockIndex];
        var item = root.lockItem;
        var errs = [];
        if (!item) {
            errs.push("no se creó");
        } else {
            if (item.activePreset !== spec.expected) {
                errs.push("activePreset=" + item.activePreset + " (esperado " + spec.expected + ")");
            }
            var pwd = item.passwordInput;
            if (!pwd) {
                errs.push("campo de contraseña inexistente");
            } else {
                if (pwd.objectName !== "lock_password_input") errs.push("objectName=" + pwd.objectName);
                if (!pwd.visible) errs.push("visible=false");
                if (!(pwd.width > 0)) errs.push("width=" + pwd.width);
                if (!(pwd.height > 0)) errs.push("height=" + pwd.height);
                if (!pwd.activeFocus) errs.push("activeFocus=false");
            }
        }
        if (errs.length > 0) {
            root.errors.push("lock " + spec.label + ": " + errs.join(", "));
        }
        root.finishLockStyle();
    }

    Timer {
        id: lockCheckTimer
        interval: 120
        repeat: false
        onTriggered: root.checkLockStyle()
    }

    function checkCalc(): void {
        var cases = {
            "2+2": "4", "0.1+0.2": "0.3", "010+1": "11", "1.05*2": "2.1", "200*15%": "30", "7 % 3": "1",
            "2^10": "1024", "-2^2": "-4", "sqrt(16)+pi*0": "4", "(2+3)*4": "20",
            "2048": null, "7zip": null, "5//3": null, "2+": null, "1/0": null, "Qt.quit()": null, "firefox": null
        };
        for (var k in cases) {
            var got = Calc.evaluate(k);
            if (got !== cases[k]) root.errors.push("Calc " + k + " = " + got + " (esperado " + cases[k] + ")");
        }
    }

    // Every glass level must look different on any wallpaper and never go below the readable minimum
    function checkGlass(): void {
        var lumas = [-1, 0, 0.12, 0.3, 0.6, 1];
        for (var l of lumas) {
            Theme.wallpaperLuma = l;
            var last = 1.01;
            for (var level of [1.0, 0.8, 0.65, 0.45]) {
                Theme.shellLiquidEnabled = level < 1;
                Theme.shellLiquidOpacity = level;
                var got = Theme.effectiveShellOpacity;
                if (!(got < last && got >= Theme.minShellOpacity && got >= 0.45)) root.errors.push("cristal luma " + l + " nivel " + level + " = " + got);
                last = got;
            }
        }
    }

    Component.onCompleted: {
        root.checkCalc();
        root.checkGlass();
        var files = [
            "Bar.qml",
            "Dashboard.qml",
            "DesktopClock.qml",
            "DesktopWaves.qml",
            "DesktopWidgets.qml",
            "popups/OverviewModal.qml",
            "popups/ShelfTab.qml",
            "popups/SwitcherModal.qml",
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
                    root.skipped.push(files[i]);
                } else {
                    root.errors.push(files[i] + ": " + other.join(" "));
                }
            }
        }
        root.nextLockStyle();
    }
}
"#;

fn lock_style_qml_errors(log: &str) -> Vec<String> {
    const QML_ERROR_MARKERS: &[&str] = &[
        "ReferenceError:",
        "TypeError:",
        "SyntaxError:",
        "RangeError:",
        "URIError:",
        "Unable to assign",
        "Cannot assign",
        "Binding loop detected",
        "Cannot read property",
        "Cannot call method",
        "is not defined",
    ];
    let mut style: Option<String> = None;
    let mut errors = Vec::new();
    for raw in log.lines() {
        if let Some(pos) = raw.find("LOCK_STYLE_BEGIN ") {
            style = Some(raw[pos + "LOCK_STYLE_BEGIN ".len()..].trim().to_string());
            continue;
        }
        if raw.contains("LOCK_STYLE_END ") {
            style = None;
            continue;
        }
        let Some(label) = style.as_deref() else {
            continue;
        };
        let is_qml_error = raw.contains("ERROR scene:")
            || (raw.contains("WARN scene:")
                && QML_ERROR_MARKERS.iter().any(|marker| raw.contains(marker)));
        if is_qml_error {
            let line = format!("lock {}: {}", label, raw.trim());
            if !errors.contains(&line) {
                errors.push(line);
            }
        }
    }
    errors
}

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

    // ConfigService reinicia hypridle al arrancar: sin esto el test mata el de la sesión real
    let bin = tmp.path().join("bin");
    fs::create_dir_all(&bin).expect("create stub bin");
    for cmd in ["pkill", "setsid"] {
        std::os::unix::fs::symlink("/usr/bin/true", bin.join(cmd)).expect("stub command");
    }
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());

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
        .env("PATH", &path)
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
            let log = fs::read_to_string(&log_path).unwrap_or_default();
            let qml_errors = lock_style_qml_errors(&log);
            assert!(
                qml_errors.is_empty(),
                "Errores de QML al cargar los estilos de bloqueo:\n{}",
                qml_errors.join("\n")
            );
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

fn collect_all_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_all_files(&p, out);
            } else if p.is_file() {
                out.push(p);
            }
        }
    }
}

fn skip_quoted(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn find_matching_brace(content: &str, open: usize) -> Option<usize> {
    let bytes = content.as_bytes();
    let mut i = open + 1;
    let mut depth = 1usize;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        match bytes[i] {
            b'"' | b'\'' | b'`' => {
                i = skip_quoted(bytes, i);
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn extract_ipc_handlers(content: &str) -> Vec<(String, BTreeSet<String>)> {
    let bytes = content.as_bytes();
    let target_re = regex::Regex::new(r##"target\s*:\s*"([^"]+)""##).unwrap();
    let func_re = regex::Regex::new(r##"function\s+([A-Za-z_$][A-Za-z0-9_$]*)\s*\("##).unwrap();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if matches!(bytes[i], b'"' | b'\'' | b'`') {
            i = skip_quoted(bytes, i);
            continue;
        }
        if bytes[i..].starts_with(b"IpcHandler") {
            let before_ok = i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_' || bytes[i - 1] == b'$');
            let after = i + "IpcHandler".len();
            let after_ok = after >= bytes.len()
                || !(bytes[after].is_ascii_alphanumeric() || bytes[after] == b'_' || bytes[after] == b'$');
            if before_ok && after_ok {
                let mut j = after;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'{' {
                    if let Some(end) = find_matching_brace(content, j) {
                        let body = &content[j + 1..end];
                        if let Some(target_cap) = target_re.captures(body) {
                            let target = target_cap[1].to_string();
                            let funcs: BTreeSet<String> = func_re
                                .captures_iter(body)
                                .map(|c| c[1].to_string())
                                .collect();
                            if !funcs.is_empty() {
                                out.push((target, funcs));
                            }
                        }
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out
}

struct IpcInvocation {
    target: String,
    function: String,
    location: String,
}

fn line_of(content: &str, byte_idx: usize) -> usize {
    content[..byte_idx].bytes().filter(|&b| b == b'\n').count() + 1
}

fn collect_ipc_invocations(
    path: &Path,
    content: &str,
    cmd_re: &regex::Regex,
    list_re: &regex::Regex,
    rust_args_re: &regex::Regex,
    out: &mut Vec<IpcInvocation>,
) {
    let mut push = |caps: &regex::Captures, start: usize| {
        out.push(IpcInvocation {
            target: caps[1].to_string(),
            function: caps[2].to_string(),
            location: format!("{}:{}", path.display(), line_of(content, start)),
        });
    };
    for caps in cmd_re.captures_iter(content) {
        let start = caps.get(0).unwrap().start();
        push(&caps, start);
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some("qml") => {
            for caps in list_re.captures_iter(content) {
                let start = caps.get(0).unwrap().start();
                push(&caps, start);
            }
        }
        Some("rs") => {
            for caps in rust_args_re.captures_iter(content) {
                let start = caps.get(0).unwrap().start();
                push(&caps, start);
            }
        }
        _ => {}
    }
}

#[test]
fn test_all_quickshell_ipc_calls_have_handler_target_and_function() {
    let qml_dir = Path::new("../twili/quickshell");
    if !qml_dir.is_dir() {
        eprintln!("../twili/quickshell no presente, omitiendo test de atajos IPC");
        return;
    }

    let mut qml_files = Vec::new();
    collect_files_by_ext(qml_dir, &["qml"], &mut qml_files);
    assert!(!qml_files.is_empty(), "QML files must be present in ../twili/quickshell");

    let mut handlers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in &qml_files {
        let content = fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("no se pudo leer {}: {}", path.display(), e));
        for (target, funcs) in extract_ipc_handlers(&content) {
            handlers.entry(target).or_default().extend(funcs);
        }
    }
    assert!(
        !handlers.is_empty(),
        "No se encontró ningún IpcHandler en ../twili/quickshell"
    );

    let cmd_re = regex::Regex::new(
        r##"quickshell\s+ipc\s+call\s+([A-Za-z0-9_.-]+)\s+([A-Za-z0-9_.-]+)"##,
    )
    .unwrap();
    let list_re = regex::Regex::new(
        r##"\[\s*"quickshell"\s*,\s*"ipc"\s*,\s*"call"\s*,\s*"([^"]+)"\s*,\s*"([^"]+)""##,
    )
    .unwrap();
    let rust_args_re = regex::Regex::new(
        r##"Command::new\("quickshell"\)\s*\.args\(\s*\[\s*"ipc"\s*,\s*"call"\s*,\s*"([^"]+)"\s*,\s*"([^"]+)""##,
    )
    .unwrap();

    let mut files = Vec::new();
    for dir in [
        Path::new("../twili-dots/hyprland"),
        Path::new("src"),
        Path::new("templates"),
    ] {
        if dir.is_dir() {
            collect_all_files(dir, &mut files);
        }
    }
    files.extend(qml_files.iter().cloned());

    let mut invocations = Vec::new();
    for path in &files {
        let Ok(content) = fs::read_to_string(path) else {
            continue;
        };
        collect_ipc_invocations(path, &content, &cmd_re, &list_re, &rust_args_re, &mut invocations);
    }
    assert!(
        !invocations.is_empty(),
        "No se detectó ninguna llamada a quickshell ipc call"
    );

    let mut orphans = Vec::new();
    for inv in &invocations {
        let has_handler = handlers
            .get(&inv.target)
            .is_some_and(|funcs| funcs.contains(&inv.function));
        if !has_handler {
            orphans.push(format!(
                "{}: llamada huérfana 'quickshell ipc call {} {}' (ningún IpcHandler con target \"{}\" declara function {})",
                inv.location, inv.target, inv.function, inv.target, inv.function
            ));
        }
    }
    assert!(
        orphans.is_empty(),
        "Hay llamadas IPC sin destino en IpcHandler:\n{}",
        orphans.join("\n")
    );
}

fn theme_dark_ternary_end(content: &str, question: usize) -> usize {
    let bytes = content.as_bytes();
    let mut i = question + 1;
    let mut depth = 0i32;
    let mut stack = vec![(0i32, false)];
    let mut last = b'?';
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if matches!(b, b'"' | b'\'' | b'`') {
            i = skip_quoted(bytes, i);
            last = b'"';
            continue;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                if depth == 0 {
                    return i;
                }
                depth -= 1;
                stack.retain(|&(d, _)| d <= depth);
            }
            b'?' => stack.push((depth, false)),
            b':' => {
                while stack.len() > 1 && stack.last().is_some_and(|&(d, seen)| seen && d >= depth) {
                    stack.pop();
                }
                if let Some((d, seen)) = stack.last_mut() {
                    if *d == depth && !*seen {
                        *seen = true;
                    }
                }
            }
            b',' | b';' if depth == 0 => return i,
            b'\n' if depth == 0 && stack[0].1 => {
                let next = bytes[i + 1..].iter().find(|c| !c.is_ascii_whitespace()).copied();
                let continues = matches!(
                    last,
                    b'?' | b':' | b',' | b'+' | b'-' | b'*' | b'/' | b'%' | b'&' | b'|' | b'=' | b'<' | b'>' | b'!'
                ) || matches!(
                    next,
                    Some(b'?' | b':' | b'+' | b'-' | b'*' | b'/' | b'%' | b'&' | b'|' | b'=' | b'<' | b'>')
                );
                if !continues {
                    return i;
                }
            }
            _ => {}
        }
        if !b.is_ascii_whitespace() {
            last = b;
        }
        i += 1;
    }
    bytes.len()
}

fn theme_dark_ranges(content: &str) -> Vec<(usize, usize)> {
    let re = regex::Regex::new(r"Theme\s*\.\s*isDark\s*\?").unwrap();
    re.find_iter(content)
        .map(|m| {
            let question = m.end() - 1;
            (question + 1, theme_dark_ternary_end(content, question))
        })
        .collect()
}

#[test]
fn test_no_fixed_white_rgba_in_quickshell_qml() {
    let qs_dir = Path::new("../twili/quickshell");
    if !qs_dir.is_dir() {
        eprintln!("../twili/quickshell no presente, omitiendo test de blancos fijos");
        return;
    }

    let exceptions = [
        ("Theme.qml", "define los tokens de color claro/oscuro"),
        ("popups/LockScreen.qml", "elementos sobre el fondo de pantalla de bloqueo"),
        ("SeamlessBarShape.qml", "gradiente de la forma de la barra"),
        ("popups/wallpaper/SliceItem.qml", "borde sobre la carátula/fondo de pantalla"),
    ];

    let mut qml_files = Vec::new();
    collect_files_by_ext(qs_dir, &["qml"], &mut qml_files);
    assert!(!qml_files.is_empty(), "QML files must be present in ../twili/quickshell");

    let white_re = regex::Regex::new(
        r"Qt\.rgba\(\s*1(?:\.0+)?\s*,\s*1(?:\.0+)?\s*,\s*1(?:\.0+)?\s*,",
    )
    .unwrap();
    let mut violations = Vec::new();
    for path in &qml_files {
        let rel = path
            .strip_prefix(qs_dir)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        if exceptions.iter().any(|&(name, _)| name == rel) {
            continue;
        }
        let content = fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("no se pudo leer {}: {}", path.display(), e));
        let ranges = theme_dark_ranges(&content);
        for m in white_re.find_iter(&content) {
            if ranges
                .iter()
                .any(|&(start, end)| m.start() >= start && m.start() < end)
            {
                continue;
            }
            let line = line_of(&content, m.start());
            let line_text = content.lines().nth(line - 1).unwrap_or("").trim();
            violations.push(format!("{}:{}: {}", rel, line, line_text));
        }
    }

    assert!(
        violations.is_empty(),
        "Hay Qt.rgba(1, 1, 1, …) fijo fuera de Theme.isDark ? … : … (usa tokens de Theme):\n{}",
        violations.join("\n")
    );
}

// ── 36.5 Que no vuelvan: tipografía, radios e I18n ────────────────

fn twili_root() -> PathBuf {
    // TWILI_ROOT permite apuntar a una copia temporal para la prueba de aceptación.
    std::env::var_os("TWILI_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../twili"))
}

fn strip_qml_comments(content: &str) -> String {
    let bytes = content.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'/' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    out[i] = b' ';
                    i += 1;
                }
                continue;
            }
            if bytes[i + 1] == b'*' {
                out[i] = b' ';
                out[i + 1] = b' ';
                i += 2;
                while i < bytes.len() {
                    if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                        out[i] = b' ';
                        out[i + 1] = b' ';
                        i += 2;
                        break;
                    }
                    if bytes[i] != b'\n' {
                        out[i] = b' ';
                    }
                    i += 1;
                }
                continue;
            }
        }
        if matches!(bytes[i], b'"' | b'\'' | b'`') {
            i = skip_quoted(bytes, i);
            continue;
        }
        i += 1;
    }
    String::from_utf8(out).expect("QML debe seguir siendo UTF-8 tras quitar comentarios")
}

fn enclosing_qml_block<'a>(code: &'a str, offset: usize) -> &'a str {
    let bytes = code.as_bytes();
    let limit = offset.min(bytes.len());
    let mut stack = Vec::new();
    let mut i = 0;
    while i < limit {
        match bytes[i] {
            b'"' | b'\'' | b'`' => {
                i = skip_quoted(bytes, i);
                continue;
            }
            b'{' => stack.push(i),
            b'}' => {
                stack.pop();
            }
            _ => {}
        }
        i += 1;
    }
    match stack.last() {
        Some(&open) => match find_matching_brace(code, open) {
            Some(end) => &code[open..=end],
            None => "",
        },
        None => "",
    }
}

#[test]
fn test_sin_texto_menor_de_11_ni_radios_fijos_fuera_de_tokens() {
    let root = twili_root();
    if !root.is_dir() {
        eprintln!(
            "{} no presente, omitiendo test de tipografía y radios",
            root.display()
        );
        return;
    }

    // 36.3/36.4: el bloqueo y el inicio de sesión están aprobados y no se tocan.
    let typography_exceptions: &[(&str, &str)] = &[
        (
            "quickshell/popups/lock/LockContent.qml",
            "bloqueo aprobado: 36.3 no lo toca",
        ),
        (
            "sddm/twili/Main.qml",
            "inicio de sesión aprobado: 36.3 no lo toca",
        ),
    ];
    // Theme.qml define los tokens; bloqueo e inicio de sesión quedan fuera del sistema de tokens.
    let radius_exceptions: &[(&str, &str)] = &[
        ("quickshell/Theme.qml", "define los tokens de radio"),
        (
            "quickshell/popups/lock/LockContent.qml",
            "bloqueo aprobado: 36.4 no lo toca",
        ),
        (
            "sddm/twili/Main.qml",
            "inicio de sesión aprobado: 36.4 no lo toca",
        ),
    ];

    let mut files = Vec::new();
    collect_files_by_ext(&root, &["qml"], &mut files);
    files.sort();
    assert!(!files.is_empty(), "No hay QML bajo {}", root.display());

    let pixel_re = regex::Regex::new(r"font\.pixelSize\s*:").unwrap();
    let pixel_number_re = regex::Regex::new(r"(?:^|[?:])\s*([0-9]+(?:\.[0-9]+)?)\b").unwrap();
    let family_re = regex::Regex::new(r"font\.family\s*:\s*([^\n;]+)").unwrap();
    let radius_re =
        regex::Regex::new(r"\b(?:cornerRadius|radius)\s*:\s*(-?[0-9]+(?:\.[0-9]+)?)").unwrap();

    let mut violations = Vec::new();
    for path in &files {
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let content = fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("no se pudo leer {}: {}", path.display(), e));
        let stripped = strip_qml_comments(&content);

        if !typography_exceptions.iter().any(|&(name, _)| name == rel) {
            for m in pixel_re.find_iter(&stripped) {
                let rest = &stripped[m.end()..];
                let expr_end = rest
                    .find(|c| c == '\n' || c == ';' || c == '}')
                    .unwrap_or(rest.len());
                let expr = &rest[..expr_end];
                let block = enclosing_qml_block(&stripped, m.start());
                let icon_font = family_re.captures_iter(block).any(|c| {
                    let value = &c[1];
                    value.contains("iconFont")
                        || value.contains("fontIcons")
                        || value.contains("Nerd Font")
                });
                for caps in pixel_number_re.captures_iter(expr) {
                    let value: f64 = caps[1].parse().expect("tamaño numérico válido");
                    if value >= 11.0 || icon_font {
                        continue;
                    }
                    let line = line_of(&stripped, m.start());
                    let line_text = content.lines().nth(line - 1).unwrap_or("").trim();
                    violations.push(format!(
                        "{}:{}: texto con font.pixelSize {} < 11 (usa Theme.fs*): {}",
                        rel, line, &caps[1], line_text
                    ));
                }
            }
        }

        if !radius_exceptions.iter().any(|&(name, _)| name == rel) {
            for caps in radius_re.captures_iter(&stripped) {
                let value: f64 = caps[1].parse().expect("radio numérico válido");
                // Radio 0 (sin esquinas) y barras finas de 2,5 px o menos (36.4).
                if value <= 2.5 {
                    continue;
                }
                let line = line_of(&stripped, caps.get(0).unwrap().start());
                let line_text = content.lines().nth(line - 1).unwrap_or("").trim();
                violations.push(format!(
                    "{}:{}: radio fijo {} fuera de tokens (usa Theme.radiusS/M/L/cornerRadius): {}",
                    rel, line, &caps[1], line_text
                ));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Hay tamaños de texto < 11 px o radios fijos fuera de tokens:\n{}",
        violations.join("\n")
    );
}

fn collect_i18n_section(
    lines: &[&str],
    range: std::ops::Range<usize>,
    key_re: &regex::Regex,
) -> BTreeMap<String, usize> {
    let mut keys = BTreeMap::new();
    for idx in range {
        if let Some(caps) = key_re.captures(lines[idx]) {
            keys.entry(caps[1].to_string()).or_insert(idx + 1);
        }
    }
    keys
}

fn parse_i18n_keys(code: &str) -> (BTreeMap<String, usize>, BTreeMap<String, usize>) {
    let lines: Vec<&str> = code.lines().collect();
    let es_start = lines
        .iter()
        .position(|l| l.trim() == "\"es\": {")
        .expect("I18n.qml: no se encontró la sección \"es\"");
    let en_start = lines
        .iter()
        .position(|l| l.trim() == "\"en\": {")
        .expect("I18n.qml: no se encontró la sección \"en\"");
    let en_end = lines
        .iter()
        .enumerate()
        .skip(en_start + 1)
        .find(|(_, l)| l.trim_start().starts_with("})"))
        .map(|(i, _)| i)
        .expect("I18n.qml: no se encontró el cierre del diccionario");
    let key_re = regex::Regex::new(r#"^\s*"([^"]+)"\s*:"#).unwrap();
    (
        collect_i18n_section(&lines, es_start + 1..en_start, &key_re),
        collect_i18n_section(&lines, en_start + 1..en_end, &key_re),
    )
}

fn collect_i18n_violations(root: &Path) -> Vec<String> {
    let i18n_rel = "quickshell/I18n.qml";
    let i18n_path = root.join(i18n_rel);
    let content = fs::read_to_string(&i18n_path)
        .unwrap_or_else(|e| panic!("no se pudo leer {}: {}", i18n_path.display(), e));
    let stripped = strip_qml_comments(&content);
    let (es, en) = parse_i18n_keys(&stripped);
    let mut violations = Vec::new();

    for (key, line) in &es {
        if !en.contains_key(key) {
            violations.push(format!(
                "{}:{}: la clave \"{}\" existe en español pero falta en inglés",
                i18n_rel, line, key
            ));
        }
    }
    for (key, line) in &en {
        if !es.contains_key(key) {
            violations.push(format!(
                "{}:{}: la clave \"{}\" existe en inglés pero falta en español",
                i18n_rel, line, key
            ));
        }
    }

    let mut files = Vec::new();
    collect_files_by_ext(root, &["qml", "js"], &mut files);
    files.sort();
    let usage_re = regex::Regex::new(r#"I18n\s*\.\s*t\(\s*(?:"([^"]+)"|'([^']+)')\s*\)"#).unwrap();
    for path in &files {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let content = fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("no se pudo leer {}: {}", path.display(), e));
        let stripped = strip_qml_comments(&content);
        for caps in usage_re.captures_iter(&stripped) {
            let key = caps
                .get(1)
                .or_else(|| caps.get(2))
                .expect("clave capturada")
                .as_str();
            let missing_es = !es.contains_key(key);
            let missing_en = !en.contains_key(key);
            if !missing_es && !missing_en {
                continue;
            }
            let line = line_of(&stripped, caps.get(0).unwrap().start());
            let line_text = content.lines().nth(line - 1).unwrap_or("").trim();
            let mut faltan = Vec::new();
            if missing_es {
                faltan.push("español");
            }
            if missing_en {
                faltan.push("inglés");
            }
            violations.push(format!(
                "{}:{}: I18n.t(\"{}\") no existe en {}: {}",
                rel,
                line,
                key,
                faltan.join(" y "),
                line_text
            ));
        }
    }
    violations
}

#[test]
fn test_i18n_claves_iguales_en_es_y_en_y_toda_clave_usada_existe() {
    let root = twili_root();
    if !root.is_dir() {
        eprintln!("{} no presente, omitiendo test de I18n", root.display());
        return;
    }
    let violations = collect_i18n_violations(&root);
    assert!(
        violations.is_empty(),
        "Hay claves de I18n desparejadas o usadas que no existen:\n{}",
        violations.join("\n")
    );
}

// ── 39.8 Que nada vuelva a flotar ────────────────────────────────

#[derive(Clone, Copy)]
struct QmlObjectChild {
    open: usize,
    close: usize,
}

fn qml_object_name_before(code: &str, brace: usize) -> Option<&str> {
    let bytes = code.as_bytes();
    let mut start = brace;
    while start > 0 && bytes[start - 1].is_ascii_whitespace() {
        start -= 1;
    }
    let end = start;
    while start > 0 {
        let c = bytes[start - 1];
        if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' {
            start -= 1;
        } else {
            break;
        }
    }
    if start == end {
        return None;
    }
    let token = &code[start..end];
    if token.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
        Some(token)
    } else {
        None
    }
}

fn qml_direct_object_children(code: &str, open: usize, close: usize) -> Vec<QmlObjectChild> {
    let bytes = code.as_bytes();
    let mut children = Vec::new();
    let mut i = open + 1;
    while i < close {
        match bytes[i] {
            b'"' | b'\'' | b'`' => i = skip_quoted(bytes, i),
            b'{' => {
                let end = find_matching_brace(code, i).unwrap_or(close).min(close);
                if qml_object_name_before(code, i).is_some() {
                    children.push(QmlObjectChild { open: i, close: end });
                }
                i = end + 1;
            }
            _ => i += 1,
        }
    }
    children
}

fn qml_own_ranges(code: &str, open: usize, close: usize) -> Vec<(usize, usize)> {
    let children = qml_direct_object_children(code, open, close);
    let mut ranges = Vec::new();
    let mut cursor = open + 1;
    for child in children {
        if cursor < child.open {
            ranges.push((cursor, child.open));
        }
        cursor = child.close + 1;
    }
    if cursor < close {
        ranges.push((cursor, close));
    }
    ranges
}

fn qml_range_has_match(code: &str, open: usize, close: usize, re: &regex::Regex) -> Option<usize> {
    for (start, end) in qml_own_ranges(code, open, close) {
        if let Some(m) = re.find(&code[start..end]) {
            return Some(start + m.start());
        }
    }
    None
}

fn qml_is_fullscreen(code: &str, open: usize, close: usize) -> bool {
    let fill_re = regex::Regex::new(r"(?:\banchors\s*\.\s*fill|\bfill)\s*:\s*parent\b").unwrap();
    if qml_range_has_match(code, open, close, &fill_re).is_some() {
        return true;
    }
    let edge_re = regex::Regex::new(r"\b(top|bottom|left|right)\s*:\s*true\b").unwrap();
    let mut edges = [false; 4];
    for (start, end) in qml_own_ranges(code, open, close) {
        for caps in edge_re.captures_iter(&code[start..end]) {
            let idx = match &caps[1] {
                "top" => 0,
                "bottom" => 1,
                "left" => 2,
                "right" => 3,
                _ => continue,
            };
            edges[idx] = true;
        }
    }
    edges.iter().all(|&seen| seen)
}

fn collect_centered_panel_violations(
    code: &str,
    rel: &str,
    open: usize,
    close: usize,
    center_re: &regex::Regex,
    violations: &mut Vec<String>,
) {
    for child in qml_direct_object_children(code, open, close) {
        if let Some(pos) = qml_range_has_match(code, child.open, child.close, center_re) {
            let line = line_of(code, pos);
            let line_text = code.lines().nth(line - 1).unwrap_or("").trim();
            violations.push(format!(
                "{rel}:{line}: PanelWindow centra su tarjeta en la pantalla: {line_text}"
            ));
        }
        if qml_is_fullscreen(code, child.open, child.close) {
            collect_centered_panel_violations(code, rel, child.open, child.close, center_re, violations);
        }
    }
}

fn collect_centered_panel_violations_in_dir(root: &Path) -> Vec<String> {
    let qs_dir = root.join("quickshell");
    if !qs_dir.is_dir() {
        return Vec::new();
    }
    let mut files = Vec::new();
    collect_files_by_ext(&qs_dir, &["qml"], &mut files);
    files.sort();
    let panel_re = regex::Regex::new(r"\bPanelWindow\s*\{").unwrap();
    let center_re = regex::Regex::new(r"(?:anchors\s*\.\s*)?\bcenterIn\s*:\s*parent\b").unwrap();
    let mut violations = Vec::new();
    for path in &files {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        if rel == "quickshell/popups/LockScreen.qml" || rel.starts_with("quickshell/popups/lock/") {
            continue;
        }
        let content = fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("no se pudo leer {}: {}", path.display(), e));
        let stripped = strip_qml_comments(&content);
        for m in panel_re.find_iter(&stripped) {
            let open = m.end() - 1;
            let Some(close) = find_matching_brace(&stripped, open) else {
                continue;
            };
            if qml_is_fullscreen(&stripped, open, close) {
                collect_centered_panel_violations(
                    &stripped,
                    &rel,
                    open,
                    close,
                    &center_re,
                    &mut violations,
                );
            }
        }
    }
    violations
}

#[test]
fn test_panel_window_no_centra_tarjeta_en_pantalla_salvo_bloqueo() {
    let root = twili_root();
    if !root.join("quickshell").is_dir() {
        eprintln!(
            "{} no presente, omitiendo test de PanelWindow centradas",
            root.display()
        );
        return;
    }
    let violations = collect_centered_panel_violations_in_dir(&root);
    assert!(
        violations.is_empty(),
        "Hay PanelWindow que centran su tarjeta en la pantalla (excepción: bloqueo):\n{}",
        violations.join("\n")
    );
}

// ── 42.6 Hyprland --verify-config sobre copia aislada ─────────────

#[test]
fn test_hyprland_verify_config_en_copia_aislada() {
    let hypr_dots = std::env::var_os("TWILI_DOTS_ROOT")
        .map(|r| PathBuf::from(r).join("hyprland"))
        .unwrap_or_else(|| PathBuf::from("../twili-dots/hyprland"));
    if !hypr_dots.is_dir() {
        eprintln!("{} no presente, omitiendo test de Hyprland", hypr_dots.display());
        return;
    }

    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    let config_home = home.join(".config");
    let state_home = tmp.path().join("state");
    let cache_home = tmp.path().join("cache");
    let runtime = tmp.path().join("runtime");
    for dir in [&home, &config_home, &state_home, &cache_home, &runtime] {
        fs::create_dir_all(dir).expect("create isolated dir");
    }
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))
        .expect("runtime dir must be 0700");

    let hypr_copy = config_home.join("hypr");
    copy_dir_all(&hypr_dots, &hypr_copy);

    let palette = twili::palettes::find("caelestia-default").expect("palette exists");
    let colors = twili::palettes::load_colors(palette, "dark").expect("palette colors");
    let template = fs::read_to_string("templates/hyprland/generated.lua.j2")
        .expect("read generated.lua.j2");
    let generated = minijinja::Environment::new()
        .render_str(
            &template,
            minijinja::context! {
                mode => "dark",
                colors => colors,
            },
        )
        .expect("render generated.lua");
    fs::create_dir_all(hypr_copy.join("scheme")).expect("create scheme dir");
    fs::write(hypr_copy.join("scheme/generated.lua"), generated)
        .expect("write generated.lua");

    let out = match Command::new("Hyprland")
        .arg("--verify-config")
        .arg("-c")
        .arg(hypr_copy.join("hyprland.lua"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &config_home)
        .env("XDG_STATE_HOME", &state_home)
        .env("XDG_CACHE_HOME", &cache_home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .output()
    {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("Hyprland no está instalado, omitiendo test de --verify-config");
            return;
        }
        Err(e) => panic!("no se pudo ejecutar Hyprland --verify-config: {}", e),
    };

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let combined = format!("{}{}", stdout, stderr);
    let trimmed = combined.trim_end();
    let last_line = trimmed.lines().last().unwrap_or("").trim_end();
    assert!(
        out.status.success() && last_line.ends_with("config ok"),
        "Hyprland --verify-config falló ({}):\n{}",
        out.status,
        trimmed
    );
}
