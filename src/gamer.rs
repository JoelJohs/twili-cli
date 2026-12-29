use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct GamerState {
    pub active: bool,
    pub previous_profile: String,
}

impl Default for GamerState {
    fn default() -> Self {
        Self {
            active: false,
            previous_profile: "balanced".to_string(),
        }
    }
}

pub fn gamer_state_path() -> PathBuf {
    if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
        if !runtime.trim().is_empty() {
            return PathBuf::from(runtime).join("twili-gamer.state");
        }
    }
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
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Error al serializar gamer_mode.json: {}", e))?;
    crate::theme::atomic_write_bytes(&path, json.as_bytes(), 0o644)
        .map_err(|e| format!("Error al guardar {}: {}", path.display(), e))
}

pub fn is_gamer_mode_active() -> bool {
    load_gamer_state().active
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
        // Ejecución atómica por socket: Modo Lua nativo (Hyprland 0.57+)
        let lua = "hl.config({ animations = { enabled = false }, decoration = { blur = { enabled = false }, shadow = { enabled = false }, active_opacity = 1.0, inactive_opacity = 1.0, rounding = 0 }, general = { gaps_in = 0, gaps_out = 0, border_size = 1 } })";
        let out = Command::new("hyprctl").args(["eval", lua]).output();
        let lua_ok = out
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("ok"))
            .unwrap_or(false);

        if !lua_ok {
            // Fallback atómico en batch para Hyprland clásico (hyprlang)
            let _ = Command::new("hyprctl")
                .args([
                    "--batch",
                    "keyword animations:enabled 0 ; keyword decoration:blur:enabled false ; keyword decoration:shadow:enabled false ; keyword general:gaps_in 0 ; keyword general:gaps_out 0 ; keyword decoration:active_opacity 1.0 ; keyword decoration:inactive_opacity 1.0 ; keyword decoration:rounding 0 ; keyword general:border_size 1",
                ])
                .status();
        }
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

    // 1. Pausar wallpaper animado nativamente por IPC de mpvpaper para liberar GPU
    crate::wallpaper::set_mpvpaper_paused(true);

    // 2. Apagar efectos pesados del compositor atómicamente por socket IPC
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

    let new_state = GamerState {
        active: true,
        previous_profile: prev_profile,
    };

    // 4. Guardar snapshot del estado atómicamente en $XDG_RUNTIME_DIR/twili-gamer.state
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
    };

    // 1. Guardar antes de recargar: `gamer refresh` responde a la recarga y mira este estado
    save_gamer_state(&new_state)?;

    // 2. Restaurar compositor y overrides
    apply_hyprland_gamer_mode(false);

    // 3. Restaurar perfil de energía previo
    let _ = Command::new("powerprofilesctl")
        .args(["set", &restore_profile])
        .status();

    // 4. Reanudar wallpaper solo si no hay ventanas abiertas ni modo gamer activo
    crate::wallpaper::set_mpvpaper_paused(crate::wallpaper::should_pause_mpvpaper());

    // 5. Notificación
    notify_gamer_mode(false);

    Ok(new_state)
}

/// Reaplica los ajustes de Hyprland tras una recarga; no hace nada si el modo está apagado.
pub fn gamer_refresh() {
    if is_gamer_mode_active() {
        apply_hyprland_gamer_mode(true);
    }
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
    }

    #[test]
    fn test_gamer_state_serde_roundtrip() {
        let state = GamerState {
            active: true,
            previous_profile: "power-saver".to_string(),
        };
        let json = serde_json::to_string(&state).expect("serialize");
        let parsed: GamerState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(state, parsed);
    }

    #[test]
    fn test_gamer_state_deserializes_without_pid() {
        let legacy_json = r#"{"active":true,"previous_profile":"performance","previous_liquid":true,"paused_wallpaper_pid":12345}"#;
        let parsed: GamerState = serde_json::from_str(legacy_json).expect("legacy deserialize");
        assert!(parsed.active);
        assert_eq!(parsed.previous_profile, "performance");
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

    #[test]
    fn test_gamer_state_path_respects_runtime_dir() {
        std::env::set_var("XDG_RUNTIME_DIR", "/tmp/fake_run_user");
        let p = gamer_state_path();
        assert_eq!(p, PathBuf::from("/tmp/fake_run_user/twili-gamer.state"));
    }
}
