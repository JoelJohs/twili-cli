use clap::{Args, Subcommand};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::theme::{self, ThemeState};

#[derive(Debug, Clone, Copy)]
pub struct SchemePreset {
    pub family: &'static str,
    pub flavour: &'static str,
    pub mode: &'static str,
    pub seed: &'static str,
    pub variant: &'static str,
}

pub const SCHEME_CATALOG: &[SchemePreset] = &[
    SchemePreset { family: "catppuccin", flavour: "mocha", mode: "dark", seed: "#89b4fa", variant: "tonal-spot" },
    SchemePreset { family: "catppuccin", flavour: "macchiato", mode: "dark", seed: "#8aadf4", variant: "tonal-spot" },
    SchemePreset { family: "catppuccin", flavour: "frappe", mode: "dark", seed: "#8caaee", variant: "tonal-spot" },
    SchemePreset { family: "catppuccin", flavour: "latte", mode: "light", seed: "#1e66f5", variant: "tonal-spot" },
    SchemePreset { family: "gruvbox", flavour: "dark", mode: "dark", seed: "#fabd2f", variant: "tonal-spot" },
    SchemePreset { family: "gruvbox", flavour: "hard", mode: "dark", seed: "#d79921", variant: "fidelity" },
    SchemePreset { family: "gruvbox", flavour: "soft", mode: "dark", seed: "#d8a657", variant: "neutral" },
    SchemePreset { family: "gruvbox", flavour: "light", mode: "light", seed: "#b57614", variant: "tonal-spot" },
    SchemePreset { family: "rosepine", flavour: "main", mode: "dark", seed: "#c4a7e7", variant: "expressive" },
    SchemePreset { family: "rosepine", flavour: "moon", mode: "dark", seed: "#ea9a97", variant: "expressive" },
    SchemePreset { family: "rosepine", flavour: "dawn", mode: "light", seed: "#907aa9", variant: "expressive" },
    SchemePreset { family: "nord", flavour: "dark", mode: "dark", seed: "#88c0d0", variant: "neutral" },
    SchemePreset { family: "nord", flavour: "light", mode: "light", seed: "#5e81ac", variant: "neutral" },
    SchemePreset { family: "tokyonight", flavour: "night", mode: "dark", seed: "#7aa2f7", variant: "vibrant" },
    SchemePreset { family: "tokyonight", flavour: "storm", mode: "dark", seed: "#7dcfff", variant: "vibrant" },
    SchemePreset { family: "tokyonight", flavour: "day", mode: "light", seed: "#2e7de9", variant: "vibrant" },
    SchemePreset { family: "dracula", flavour: "default", mode: "dark", seed: "#bd93f9", variant: "vibrant" },
    SchemePreset { family: "onedark", flavour: "default", mode: "dark", seed: "#61afef", variant: "tonal-spot" },
    SchemePreset { family: "onedark", flavour: "cool", mode: "dark", seed: "#56b6c2", variant: "content" },
    SchemePreset { family: "everforest", flavour: "medium", mode: "dark", seed: "#a7c080", variant: "neutral" },
    SchemePreset { family: "everforest", flavour: "hard", mode: "dark", seed: "#83c092", variant: "neutral" },
    SchemePreset { family: "everforest", flavour: "light", mode: "light", seed: "#8da101", variant: "neutral" },
    SchemePreset { family: "kanagawa", flavour: "wave", mode: "dark", seed: "#7e9cd8", variant: "content" },
    SchemePreset { family: "kanagawa", flavour: "dragon", mode: "dark", seed: "#8ba4b0", variant: "neutral" },
    SchemePreset { family: "kanagawa", flavour: "lotus", mode: "light", seed: "#4d699b", variant: "content" },
    SchemePreset { family: "monokai", flavour: "pro", mode: "dark", seed: "#ffd866", variant: "vibrant" },
    SchemePreset { family: "monokai", flavour: "classic", mode: "dark", seed: "#a6e22e", variant: "vibrant" },
    SchemePreset { family: "solarized", flavour: "dark", mode: "dark", seed: "#268bd2", variant: "fidelity" },
    SchemePreset { family: "solarized", flavour: "light", mode: "light", seed: "#268bd2", variant: "fidelity" },
    SchemePreset { family: "ayu", flavour: "dark", mode: "dark", seed: "#ffb454", variant: "expressive" },
    SchemePreset { family: "ayu", flavour: "mirage", mode: "dark", seed: "#ffcc66", variant: "expressive" },
    SchemePreset { family: "ayu", flavour: "light", mode: "light", seed: "#ff9940", variant: "expressive" },
    SchemePreset { family: "oxocarbon", flavour: "dark", mode: "dark", seed: "#78a9ff", variant: "fidelity" },
    SchemePreset { family: "oxocarbon", flavour: "light", mode: "light", seed: "#0f62fe", variant: "fidelity" },
];

#[derive(Subcommand, Debug, Clone)]
pub enum SchemeCommands {
    /// List all available schemes and flavours
    List,
    /// Get active scheme JSON or a single property
    Get {
        property: Option<String>,
    },
    /// Apply a scheme preset, flavour, mode, or M3 variant
    Set(SchemeSetArgs),
}

#[derive(Args, Debug, Clone)]
pub struct SchemeSetArgs {
    pub name: Option<String>,
    #[arg(short, long)]
    pub flavour: Option<String>,
    #[arg(short, long, value_parser = ["dark", "light"])]
    pub mode: Option<String>,
    #[arg(short, long, value_parser = ["fidelity", "content", "tonal-spot", "vibrant", "neutral", "expressive"])]
    pub variant: Option<String>,
    #[arg(short, long)]
    pub random: bool,
    #[arg(short, long)]
    pub notify: bool,
}

pub fn find_scheme<'a>(name: &str, flavour: Option<&str>) -> Option<&'a SchemePreset> {
    let n = name.trim().to_lowercase();
    if let Some(f) = flavour.map(|s| s.trim().to_lowercase()) {
        return SCHEME_CATALOG
            .iter()
            .find(|s| s.family == n && s.flavour == f);
    }
    SCHEME_CATALOG
        .iter()
        .find(|s| s.family == n || s.flavour == n || format!("{}-{}", s.family, s.flavour) == n)
}

pub fn get_state_property(state: &ThemeState, prop: &str) -> Option<String> {
    match prop {
        "name" | "preset" => Some(state.preset.clone()),
        "mode" => Some(state.mode.clone()),
        "mode_override" => Some(state.mode_override.clone()),
        "wallpaper" | "wallpaper_path" => state.wallpaper_path.clone(),
        "timestamp" => Some(state.timestamp.clone()),
        _ => state.colors.get(prop).cloned(),
    }
}

pub fn run_scheme(action: SchemeCommands) -> Result<(), String> {
    match action {
        SchemeCommands::List => {
            println!("wallpaper (dynamic material)");
            for s in SCHEME_CATALOG {
                println!("{:<12} {:<10} [{}]", s.family, s.flavour, s.mode);
            }
            Ok(())
        }
        SchemeCommands::Get { property } => {
            let state = theme::load_theme_state()
                .ok_or("No hay estado de tema activo en ~/.local/state/twili/theme/current.json")?;
            if let Some(prop) = property {
                let val = get_state_property(&state, &prop)
                    .ok_or_else(|| format!("Propiedad desconocida: '{prop}'"))?;
                println!("{val}");
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?
                );
            }
            Ok(())
        }
        SchemeCommands::Set(args) => {
            let preset = if args.random {
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as usize)
                    .unwrap_or(0);
                &SCHEME_CATALOG[nanos % SCHEME_CATALOG.len()]
            } else {
                let name = args
                    .name
                    .as_deref()
                    .ok_or("Indica un nombre de esquema o usa --random")?;
                find_scheme(name, args.flavour.as_deref())
                    .ok_or_else(|| format!("Esquema desconocido: '{name}'"))?
            };

            if let Some(fixed) = crate::palettes::for_scheme(preset.family, preset.flavour) {
                let state = theme::apply_fixed_palette(fixed, args.mode.as_deref())?;
                println!(
                    "\x1b[32m✔\x1b[0m Esquema aplicado: {} (paleta fija, {})",
                    state.preset, state.mode
                );
                if args.notify {
                    let _ = Command::new("notify-send")
                        .args(["-a", "Twili", "Esquema actualizado", &format!("{} ({})", state.preset, state.mode)])
                        .status();
                }
                return Ok(());
            }

            let mode = args.mode.as_deref().unwrap_or(preset.mode);
            let variant = args.variant.as_deref().unwrap_or(preset.variant);
            let scheme_type = format!("scheme-{variant}");
            let label = format!("{}-{}", preset.family, preset.flavour);

            let state = theme::apply_seed_palette(&label, preset.seed, Some(mode), &scheme_type)?;
            println!("\x1b[32m✔\x1b[0m Esquema aplicado: {} ({}, {})", state.preset, state.mode, scheme_type);

            if args.notify {
                let _ = Command::new("notify-send")
                    .args(["-a", "Twili", "Esquema actualizado", &format!("{} ({})", state.preset, state.mode)])
                    .status();
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_scheme_catalog_lookup_and_count() {
        assert!(SCHEME_CATALOG.len() >= 30);
        let mocha = find_scheme("catppuccin", Some("mocha")).unwrap();
        assert_eq!(mocha.mode, "dark");
        let latte = find_scheme("catppuccin", Some("latte")).unwrap();
        assert_eq!(latte.mode, "light");
        assert!(find_scheme("tokyonight", None).is_some());
        assert!(find_scheme("oxocarbon", Some("dark")).is_some());
    }

    #[test]
    fn test_scheme_get_property_extraction() {
        let mut colors = HashMap::new();
        colors.insert("primary".into(), "#89b4fa".into());
        colors.insert("surface".into(), "#1e1e2e".into());
        let state = ThemeState {
            version: 1,
            mode: "dark".into(),
            mode_override: "auto".into(),
            preset: "catppuccin-mocha".into(),
            style: "auto".into(),
            wallpaper_path: None,
            wallpaper_luma: None,
            timestamp: "2026-11-17T00:00:00Z".into(),
            colors,
        };
        assert_eq!(get_state_property(&state, "name").as_deref(), Some("catppuccin-mocha"));
        assert_eq!(get_state_property(&state, "mode").as_deref(), Some("dark"));
        assert_eq!(get_state_property(&state, "primary").as_deref(), Some("#89b4fa"));
        assert!(get_state_property(&state, "nonexistent").is_none());
    }
}
