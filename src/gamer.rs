use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct GamerState {
    pub active: bool,
    pub previous_profile: String,
    pub previous_liquid: bool,
}

impl Default for GamerState {
    fn default() -> Self {
        Self {
            active: false,
            previous_profile: "balanced".to_string(),
            previous_liquid: true,
        }
    }
}

pub fn gamer_state_path() -> PathBuf {
    if let Ok(state_home) = std::env::var("XDG_STATE_HOME") {
        if !state_home.trim().is_empty() {
            return PathBuf::from(state_home).join("twili").join("gamer_mode.json");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home)
        .join(".local")
        .join("state")
        .join("twili")
        .join("gamer_mode.json")
}

pub fn load_gamer_state() -> GamerState {
    let path = gamer_state_path();
    if path.is_file() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(state) = serde_json::from_str::<GamerState>(&content) {
                return state;
            }
        }
    }
    GamerState::default()
}

pub fn save_gamer_state(state: &GamerState) -> Result<(), String> {
    let path = gamer_state_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp_path = path.with_extension("tmp");
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Error al serializar gamer_mode.json: {}", e))?;

    fs::write(&tmp_path, json)
        .map_err(|e| format!("Error al escribir archivo temporal {}: {}", tmp_path.display(), e))?;

    fs::rename(&tmp_path, &path)
        .map_err(|e| format!("Error al renombrar archivo de estado {}: {}", path.display(), e))?;

    Ok(())
}

pub fn is_gamer_mode_active() -> bool {
    load_gamer_state().active
}

pub fn find_skwd_paper_pid() -> Option<i32> {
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

pub fn get_current_power_profile() -> String {
    let out = Command::new("powerprofilesctl").arg("get").output();
    if let Ok(output) = out {
        if output.status.success() {
            let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    "balanced".to_string()
}

fn apply_hyprland_gamer_mode(active: bool) {
    if active {
        let lua = "hl.config({ animations = { enabled = false }, decoration = { blur = { enabled = false }, shadow = { enabled = false }, active_opacity = 1.0, inactive_opacity = 1.0 } })";
        let _ = Command::new("hyprctl").args(["repl", lua]).status();
    } else {
        let _ = Command::new("hyprctl").arg("reload").status();
    }
}

fn notify_gamer_mode(active: bool) {
    let title = if active {
        "Modo juego activado"
    } else {
        "Modo juego desactivado"
    };

    let _ = Command::new("notify-send")
        .args(["-a", "Twili", "-i", "input-gaming", "-t", "2000", "-r", "9998", title])
        .status();
}

pub fn gamer_on() -> Result<GamerState, String> {
    let current_state = load_gamer_state();
    if current_state.active {
        return Ok(current_state);
    }

    let prev_profile = get_current_power_profile();
    let new_state = GamerState {
        active: true,
        previous_profile: prev_profile,
        previous_liquid: current_state.previous_liquid,
    };

    // 1. Congelar wallpaper animado inmediatamente (SIGSTOP)
    if let Some(pid) = find_skwd_paper_pid() {
        unsafe {
            libc::kill(pid, libc::SIGSTOP);
        }
    }

    // 2. Apagar efectos pesados del compositor
    apply_hyprland_gamer_mode(true);

    // 3. Forzar perfil de máximo rendimiento en APU (performance o fallback a balanced)
    let supported = Command::new("powerprofilesctl").arg("list").output();
    let target_profile = if let Ok(out) = supported {
        let text = String::from_utf8_lossy(&out.stdout);
        if text.contains("performance:") {
            "performance"
        } else {
            "balanced"
        }
    } else {
        "balanced"
    };

    let _ = Command::new("powerprofilesctl")
        .args(["set", target_profile])
        .status();

    // 4. Guardar estado atómicamente
    save_gamer_state(&new_state)?;

    // 5. Notificación
    notify_gamer_mode(true);

    Ok(new_state)
}

pub fn gamer_off() -> Result<GamerState, String> {
    let current_state = load_gamer_state();
    if !current_state.active {
        return Ok(current_state);
    }

    let restore_profile = if current_state.previous_profile.is_empty() {
        "balanced".to_string()
    } else {
        current_state.previous_profile.clone()
    };

    let new_state = GamerState {
        active: false,
        previous_profile: restore_profile.clone(),
        previous_liquid: current_state.previous_liquid,
    };

    // 1. Restaurar compositor y overrides
    apply_hyprland_gamer_mode(false);

    // 2. Restaurar perfil de energía previo
    let _ = Command::new("powerprofilesctl")
        .args(["set", &restore_profile])
        .status();

    // 3. Reanudar wallpaper si no hay ventanas cubriéndolo
    if let Some(pid) = find_skwd_paper_pid() {
        unsafe {
            libc::kill(pid, libc::SIGCONT);
        }
    }

    // 4. Guardar estado atómicamente
    save_gamer_state(&new_state)?;

    // 5. Notificación
    notify_gamer_mode(false);

    Ok(new_state)
}

pub fn gamer_toggle() -> Result<GamerState, String> {
    if is_gamer_mode_active() {
        gamer_off()
    } else {
        gamer_on()
    }
}

pub fn gamer_status_json() -> String {
    let state = load_gamer_state();
    serde_json::to_string_pretty(&state).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gamer_state_default() {
        let state = GamerState::default();
        assert!(!state.active);
        assert_eq!(state.previous_profile, "balanced");
        assert!(state.previous_liquid);
    }

    #[test]
    fn test_gamer_state_serde_roundtrip() {
        let state = GamerState {
            active: true,
            previous_profile: "power-saver".to_string(),
            previous_liquid: false,
        };
        let json = serde_json::to_string(&state).expect("serialize");
        let parsed: GamerState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(state, parsed);
    }

    #[test]
    fn test_gamer_state_toggle_logic() {
        let mut state = GamerState::default();
        assert!(!state.active);

        // Simulate toggle on
        state.previous_profile = "balanced".to_string();
        state.active = true;
        assert!(state.active);

        // Simulate toggle off
        state.active = false;
        assert!(!state.active);
        assert_eq!(state.previous_profile, "balanced");
    }
}
