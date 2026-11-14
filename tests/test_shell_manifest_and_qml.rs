use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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
    collect_files_by_ext(Path::new("src/quickshell"), &["qml", "js", "json"], &mut files);
    collect_files_by_ext(Path::new("src/hyprland"), &["lua", "conf", "sh"], &mut files);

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
    collect_files_by_ext(Path::new("src/quickshell"), &["qml", "js"], &mut files);
    collect_files_by_ext(Path::new("src/hyprland"), &["lua"], &mut files);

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
    let manifest_path = Path::new("packages.toml");
    assert!(manifest_path.is_file(), "packages.toml must exist");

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
                assert!(
                    Path::new(src).exists(),
                    "packages.toml dotfile [{}] source path does not exist in repo: {}",
                    name,
                    src
                );
            }
        }
    }
}

#[test]
fn test_qmllint_syntax_validation() {
    let qmllint = Path::new("/usr/lib/qt6/bin/qmllint");
    if !qmllint.is_file() {
        eprintln!("qmllint no instalado en /usr/lib/qt6/bin/qmllint, omitiendo");
        return;
    }

    let mut qml_files = Vec::new();
    collect_files_by_ext(Path::new("src/quickshell/files"), &["qml"], &mut qml_files);
    assert!(!qml_files.is_empty(), "QML files must be present");

    let status = Command::new(qmllint)
        .args(&qml_files)
        .status()
        .expect("failed to run qmllint");

    assert!(status.success(), "qmllint reportó errores de sintaxis en los archivos QML");
}

#[test]
fn test_hyprland_rules_consolidation_contract() {
    let window_rules = fs::read_to_string("src/hyprland/files/rules/window_rules.lua")
        .expect("failed to read window_rules.lua");
    let workspaces = fs::read_to_string("src/hyprland/files/rules/workspaces.lua")
        .expect("failed to read workspaces.lua");

    assert!(
        !window_rules.contains("windowrulev2"),
        "window_rules.lua must not contain dead windowrulev2 assignments"
    );
    assert!(
        !workspaces.contains("hl.window_rule"),
        "workspaces.lua must not contain hl.window_rule (move to window_rules.lua)"
    );
    assert!(
        workspaces.contains("hl.workspace_rule"),
        "workspaces.lua must define hl.workspace_rule entries"
    );
}
