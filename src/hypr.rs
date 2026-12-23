use clap::Args;
use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use crate::update::expand_target_path;

#[derive(Args, Debug, Clone)]
pub struct ResizerArgs {
    #[arg(short, long, help = "Run resizer daemon listening to Hyprland socket2")]
    pub daemon: bool,
    #[arg(help = "Pattern to match window title ('active' for current window)")]
    pub pattern: Option<String>,
    #[arg(help = "Width (pixels or percentage like 50%)")]
    pub width: Option<String>,
    #[arg(help = "Height (pixels or percentage like 50%)")]
    pub height: Option<String>,
    #[arg(trailing_var_arg = true, help = "Optional actions: float, center, pip")]
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CliConfig {
    #[serde(default)]
    pub toggles: HashMap<String, HashMap<String, ToggleClientConfig>>,
    #[serde(default)]
    pub resizer: ResizerConfig,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ResizerConfig {
    #[serde(default)]
    pub rules: Vec<ResizerRule>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ToggleClientConfig {
    #[serde(default = "default_true")]
    pub enable: bool,
    #[serde(default)]
    pub r#match: Vec<Value>,
    #[serde(default)]
    pub command: Vec<String>,
    #[serde(default)]
    pub r#move: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ResizerRule {
    pub name: String,
    #[serde(rename = "matchType")]
    pub match_type: String,
    #[serde(default)]
    pub width: String,
    #[serde(default)]
    pub height: String,
    #[serde(default)]
    pub actions: Vec<String>,
}

fn default_toggles() -> HashMap<String, HashMap<String, ToggleClientConfig>> {
    let mut root = HashMap::new();

    let mut comm = HashMap::new();
    comm.insert(
        "discord".into(),
        ToggleClientConfig {
            enable: true,
            r#match: vec![serde_json::json!({"class": "discord"})],
            command: vec!["discord".into()],
            r#move: true,
        },
    );
    root.insert("communication".into(), comm);

    let mut music = HashMap::new();
    music.insert(
        "spotify".into(),
        ToggleClientConfig {
            enable: true,
            r#match: vec![
                serde_json::json!({"class": "Spotify"}),
                serde_json::json!({"initialTitle": "Spotify"}),
            ],
            command: vec!["spotify".into()],
            r#move: true,
        },
    );
    root.insert("music".into(), music);

    let mut sysmon = HashMap::new();
    sysmon.insert(
        "btop".into(),
        ToggleClientConfig {
            enable: true,
            r#match: vec![serde_json::json!({"class": "btop", "title": "btop"})],
            command: vec![
                "kitty".into(),
                "--class".into(),
                "btop".into(),
                "-T".into(),
                "btop".into(),
                "btop".into(),
            ],
            r#move: true,
        },
    );
    root.insert("sysmon".into(), sysmon);

    root
}

pub fn default_resizer_rules() -> Vec<ResizerRule> {
    vec![
        ResizerRule {
            name: "(Bitwarden".into(),
            match_type: "titleContains".into(),
            width: "20%".into(),
            height: "54%".into(),
            actions: vec!["float".into(), "center".into()],
        },
        ResizerRule {
            name: "^[Pp]icture(-| )in(-| )[Pp]icture$".into(),
            match_type: "titleRegex".into(),
            width: String::new(),
            height: String::new(),
            actions: vec!["pip".into()],
        },
    ]
}

pub fn load_cli_config_from_str(raw: &str) -> Result<CliConfig, String> {
    serde_json::from_str::<CliConfig>(raw).map_err(|e| format!("cli.json inválido: {e}"))
}

fn load_cli_config() -> CliConfig {
    let path = expand_target_path("$XDG_CONFIG_HOME/twili/cli.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return CliConfig::default();
    };
    load_cli_config_from_str(&raw).unwrap_or_default()
}

pub fn json_is_subset(superset: &Value, subset: &Value) -> bool {
    match (superset, subset) {
        (Value::Object(sup), Value::Object(sub)) => sub
            .iter()
            .all(|(k, v)| sup.get(k).is_some_and(|sv| json_is_subset(sv, v))),
        (Value::String(sup), Value::String(sub)) => sup.contains(sub.as_str()),
        _ => superset == subset,
    }
}

fn hyprctl_json(subcmd: &str) -> Result<Value, String> {
    let out = Command::new("hyprctl")
        .args([subcmd, "-j"])
        .output()
        .map_err(|e| format!("hyprctl {subcmd} -j: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("JSON hyprctl {subcmd}: {e}"))
}

fn lua_quote(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn hypr_dispatch(lua_expr: &str) -> Result<(), String> {
    let out = Command::new("hyprctl")
        .args(["dispatch", lua_expr])
        .output()
        .map_err(|e| format!("hyprctl dispatch: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || !stdout.starts_with("ok") {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(format!("hyprctl dispatch falló ({lua_expr}): {detail}"));
    }
    Ok(())
}

pub fn run_toggle(workspace: &str) -> Result<(), String> {
    if workspace == "specialws" {
        return hypr_dispatch("hl.dsp.workspace.toggle_special(\"special\")");
    }

    let mut toggles = default_toggles();
    let cfg = load_cli_config();
    for (ws, apps) in cfg.toggles {
        toggles.entry(ws).or_default().extend(apps);
    }

    if let Some(apps) = toggles.get(workspace) {
        let clients = hyprctl_json("clients")
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let target_ws = format!("special:{workspace}");

        for app in apps.values().filter(|a| a.enable) {
            let matching: Vec<&Value> = clients
                .iter()
                .filter(|c| app.r#match.iter().any(|m| json_is_subset(c, m)))
                .collect();

            if matching.is_empty() && !app.command.is_empty() {
                let joined = app
                    .command
                    .iter()
                    .map(|a| format!("'{}'", a.replace('\'', "'\\''")))
                    .collect::<Vec<_>>()
                    .join(" ");
                let _ = hypr_dispatch(&format!("hl.dsp.exec_cmd({})", lua_quote(&joined)));
            } else if app.r#move {
                for c in matching {
                    let ws_name = c["workspace"]["name"].as_str().unwrap_or("");
                    if ws_name != target_ws {
                        if let Some(addr) = c["address"].as_str() {
                            let cmd = format!(
                                "hl.dsp.window.move({{ workspace = {}, follow = false, window = {} }})",
                                lua_quote(&target_ws),
                                lua_quote(&format!("address:{addr}"))
                            );
                            let _ = hypr_dispatch(&cmd);
                        }
                    }
                }
            }
        }
    }

    hypr_dispatch(&format!(
        "hl.dsp.workspace.toggle_special({})",
        lua_quote(workspace)
    ))
}

pub fn rule_matches(rule: &ResizerRule, title: &str, initial_title: &str) -> bool {
    match rule.match_type.as_str() {
        "titleContains" => title.contains(&rule.name),
        "titleExact" => title == rule.name,
        "initialTitle" => initial_title == rule.name || title == rule.name,
        "titleRegex" => Regex::new(&rule.name).is_ok_and(|re| re.is_match(title)),
        _ => false,
    }
}

fn parse_dim_px(spec: &str, total: f64) -> Option<i64> {
    let s = spec.trim();
    if let Some(pct_str) = s.strip_suffix('%') {
        let pct = pct_str.trim().parse::<f64>().ok()?;
        Some(((pct / 100.0) * total).round() as i64)
    } else {
        s.parse::<f64>().ok().map(|v| v.round() as i64)
    }
}

fn focused_monitor_rect() -> (f64, f64, f64, f64) {
    let Ok(val) = hyprctl_json("monitors") else {
        return (0.0, 0.0, 1920.0, 1080.0);
    };
    let Some(arr) = val.as_array() else {
        return (0.0, 0.0, 1920.0, 1080.0);
    };
    let mon = arr
        .iter()
        .find(|m| m["focused"].as_bool() == Some(true))
        .or_else(|| arr.first());
    let Some(m) = mon else {
        return (0.0, 0.0, 1920.0, 1080.0);
    };
    let mx = m["x"].as_f64().unwrap_or(0.0);
    let my = m["y"].as_f64().unwrap_or(0.0);
    let w = m["width"].as_f64().unwrap_or(1920.0);
    let h = m["height"].as_f64().unwrap_or(1080.0);
    let scale = m["scale"].as_f64().filter(|&s| s > 0.0).unwrap_or(1.0);
    (mx, my, w / scale, h / scale)
}

pub fn build_resize_batch(
    address: &str,
    width: &str,
    height: &str,
    actions: &[String],
    is_floating: bool,
    mon_rect: (f64, f64, f64, f64),
) -> Vec<String> {
    let (mon_x, mon_y, mon_w, mon_h) = mon_rect;
    let mut cmds = Vec::new();
    let win = lua_quote(&format!("address:{address}"));
    let wants_float = actions.iter().any(|a| a == "float");
    let wants_center = actions.iter().any(|a| a == "center");
    let wants_pip = actions.iter().any(|a| a == "pip");

    if wants_pip {
        if !is_floating {
            cmds.push(format!("hl.dsp.window.float({{ action = \"on\", window = {win} }})"));
        }
        cmds.push(format!("hl.dsp.window.pin({{ action = \"on\", window = {win} }})"));
        let w = parse_dim_px("25%", mon_w).unwrap_or(480);
        let h = parse_dim_px("25%", mon_h).unwrap_or(270);
        let x = mon_x.round() as i64 + parse_dim_px("73%", mon_w).unwrap_or(1402);
        let y = mon_y.round() as i64 + parse_dim_px("71%", mon_h).unwrap_or(767);
        cmds.push(format!("hl.dsp.window.resize({{ x = {w}, y = {h}, relative = false, window = {win} }})"));
        cmds.push(format!("hl.dsp.window.move({{ x = {x}, y = {y}, relative = false, window = {win} }})"));
        return cmds;
    }

    if wants_float && !is_floating {
        cmds.push(format!("hl.dsp.window.float({{ action = \"on\", window = {win} }})"));
    }
    if let (Some(w), Some(h)) = (parse_dim_px(width, mon_w), parse_dim_px(height, mon_h)) {
        cmds.push(format!("hl.dsp.window.resize({{ x = {w}, y = {h}, relative = false, window = {win} }})"));
    }
    if wants_center {
        cmds.push(format!("hl.dsp.window.center({{ window = {win} }})"));
    }
    cmds
}

fn apply_batch(cmds: &[String]) {
    for cmd in cmds {
        let _ = hypr_dispatch(cmd);
    }
}

fn socket2_path() -> Result<PathBuf, String> {
    let runtime = std::env::var("XDG_RUNTIME_DIR").map_err(|_| "XDG_RUNTIME_DIR no definido")?;
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .map_err(|_| "HYPRLAND_INSTANCE_SIGNATURE no definido")?;
    Ok(PathBuf::from(runtime).join("hypr").join(sig).join(".socket2.sock"))
}

pub fn run_resizer(args: ResizerArgs) -> Result<(), String> {
    if !args.daemon {
        let pattern = args
            .pattern
            .as_deref()
            .ok_or("Especifica --daemon o <pattern> <width> <height>")?;
        let clients = hyprctl_json("clients")?;
        let arr = clients.as_array().ok_or("Respuesta inválida de hyprctl clients")?;
        let target = if pattern == "active" {
            let active = hyprctl_json("activewindow")?;
            active["address"].as_str().map(|s| s.to_string())
        } else {
            arr.iter()
                .find(|c| c["title"].as_str().is_some_and(|t| t.contains(pattern)))
                .and_then(|c| c["address"].as_str().map(|s| s.to_string()))
        }
        .ok_or("No se encontró ninguna ventana coincidente")?;

        let is_floating = arr
            .iter()
            .find(|c| c["address"].as_str() == Some(target.as_str()))
            .and_then(|c| c["floating"].as_bool())
            .unwrap_or(false);
        let cmds = build_resize_batch(
            &target,
            args.width.as_deref().unwrap_or(""),
            args.height.as_deref().unwrap_or(""),
            &args.actions,
            is_floating,
            focused_monitor_rect(),
        );
        apply_batch(&cmds);
        return Ok(());
    }

    let cfg = load_cli_config();
    let rules = if cfg.resizer.rules.is_empty() {
        default_resizer_rules()
    } else {
        cfg.resizer.rules
    };

    let compiled: Vec<(ResizerRule, Option<Regex>)> = rules
        .into_iter()
        .map(|r| {
            let re = if r.match_type == "titleRegex" {
                Regex::new(&r.name).ok()
            } else {
                None
            };
            (r, re)
        })
        .collect();

    let sock = socket2_path()?;
    let stream = UnixStream::connect(&sock).map_err(|e| format!("socket2 {}: {e}", sock.display()))?;
    let reader = BufReader::new(stream);
    let mut last_seen: HashMap<String, Instant> = HashMap::new();

    for line in reader.lines().map_while(Result::ok) {
        let (addr_hex, title) = if let Some(rest) = line.strip_prefix("windowtitlev2>>") {
            let Some((a, t)) = rest.split_once(',') else { continue };
            (a, t)
        } else if let Some(rest) = line.strip_prefix("openwindow>>") {
            let parts: Vec<&str> = rest.splitn(4, ',').collect();
            if parts.len() < 4 {
                continue;
            }
            (parts[0], parts[3])
        } else {
            continue;
        };

        let addr = format!("0x{addr_hex}");
        if last_seen
            .get(&addr)
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            continue;
        }

        if let Some((rule, _)) = compiled.iter().find(|(r, re)| match r.match_type.as_str() {
            "titleRegex" => re.as_ref().is_some_and(|rx| rx.is_match(title)),
            _ => rule_matches(r, title, title),
        }) {
            if last_seen.len() > 128 {
                last_seen.retain(|_, t| t.elapsed() < Duration::from_secs(60));
            }
            last_seen.insert(addr.clone(), Instant::now());
            let is_floating = hyprctl_json("clients")
                .ok()
                .and_then(|v| {
                    v.as_array()?
                        .iter()
                        .find(|c| c["address"].as_str() == Some(addr.as_str()))
                        .and_then(|c| c["floating"].as_bool())
                })
                .unwrap_or(false);
            let cmds = build_resize_batch(
                &addr,
                &rule.width,
                &rule.height,
                &rule.actions,
                is_floating,
                focused_monitor_rect(),
            );
            apply_batch(&cmds);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_cli_json_toggles_and_resizer() {
        let raw = r#"{
            "toggles": {
                "notes": {
                    "obsidian": {
                        "enable": true,
                        "match": [{"class": "obsidian"}],
                        "command": ["obsidian"],
                        "move": true
                    }
                }
            },
            "resizer": {
                "rules": [
                    {
                        "name": "^Bitwarden",
                        "matchType": "titleRegex",
                        "width": "25%",
                        "height": "60%",
                        "actions": ["float", "center"]
                    }
                ]
            }
        }"#;
        let cfg = load_cli_config_from_str(raw).unwrap();
        assert!(cfg.toggles.contains_key("notes"));
        assert_eq!(cfg.resizer.rules.len(), 1);
        assert_eq!(cfg.resizer.rules[0].match_type, "titleRegex");
    }

    #[test]
    fn test_resizer_rule_matching_all_types() {
        let rules = default_resizer_rules();
        assert!(rule_matches(&rules[0], "(Bitwarden Password Manager)", ""));
        assert!(!rule_matches(&rules[0], "Firefox", ""));
        assert!(rule_matches(&rules[1], "Picture-in-Picture", ""));
        assert!(rule_matches(&rules[1], "picture in picture", ""));
        assert!(!rule_matches(&rules[1], "YouTube - Picture-in-Picture", ""));
    }

    #[test]
    fn test_json_is_subset_matching() {
        let client = serde_json::json!({
            "address": "0xabc",
            "class": "Spotify",
            "workspace": {"id": 2, "name": "special:music"}
        });
        assert!(json_is_subset(&client, &serde_json::json!({"class": "Spot"})));
        assert!(json_is_subset(
            &client,
            &serde_json::json!({"workspace": {"name": "special:music"}})
        ));
        assert!(!json_is_subset(&client, &serde_json::json!({"class": "discord"})));
    }

    #[test]
    fn test_build_batch_resize_commands() {
        let cmds = build_resize_batch(
            "0x123",
            "20%",
            "54%",
            &["float".into(), "center".into()],
            false,
            (0.0, 0.0, 1920.0, 1080.0),
        );
        assert_eq!(
            cmds,
            vec![
                "hl.dsp.window.float({ action = \"on\", window = \"address:0x123\" })",
                "hl.dsp.window.resize({ x = 384, y = 583, relative = false, window = \"address:0x123\" })",
                "hl.dsp.window.center({ window = \"address:0x123\" })",
            ]
        );

        let pip = build_resize_batch(
            "0x456",
            "",
            "",
            &["pip".into()],
            false,
            (1920.0, 100.0, 1920.0, 1080.0),
        );
        assert_eq!(
            pip[3],
            "hl.dsp.window.move({ x = 3322, y = 867, relative = false, window = \"address:0x456\" })"
        );
    }
}
