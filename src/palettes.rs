use std::collections::HashMap;

pub struct PaletteFile {
    pub mode: &'static str,
    pub content: &'static str,
}

pub struct FixedPalette {
    pub id: &'static str,
    pub family: &'static str,
    pub flavour: &'static str,
    pub name: &'static str,
    pub files: &'static [PaletteFile],
}

impl FixedPalette {
    pub fn modes(&self) -> Vec<&'static str> {
        self.files.iter().map(|f| f.mode).collect()
    }

    pub fn has_mode(&self, mode: &str) -> bool {
        self.files.iter().any(|f| f.mode == mode)
    }
}

/// Paletas fijas copiadas sin modificar de Caelestia (GPL-3.0).
/// Se embeben con `include_str!` para no leer `Reference/` en tiempo de ejecución.
pub const PALETTES: &[FixedPalette] = &[
    FixedPalette {
        id: "caelestia-default",
        family: "caelestia",
        flavour: "default",
        name: "Caelestia Default",
        files: &[
            PaletteFile { mode: "dark", content: include_str!("../palettes/caelestia/default/dark.txt") },
            PaletteFile { mode: "light", content: include_str!("../palettes/caelestia/default/light.txt") },
        ],
    },
    FixedPalette {
        id: "catppuccin-frappe",
        family: "catppuccin",
        flavour: "frappe",
        name: "Catppuccin Frappe",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/catppuccin/frappe/dark.txt") }],
    },
    FixedPalette {
        id: "catppuccin-latte",
        family: "catppuccin",
        flavour: "latte",
        name: "Catppuccin Latte",
        files: &[PaletteFile { mode: "light", content: include_str!("../palettes/catppuccin/latte/light.txt") }],
    },
    FixedPalette {
        id: "catppuccin-macchiato",
        family: "catppuccin",
        flavour: "macchiato",
        name: "Catppuccin Macchiato",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/catppuccin/macchiato/dark.txt") }],
    },
    FixedPalette {
        id: "catppuccin-mocha",
        family: "catppuccin",
        flavour: "mocha",
        name: "Catppuccin Mocha",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/catppuccin/mocha/dark.txt") }],
    },
    FixedPalette {
        id: "darkgreen-hard",
        family: "darkgreen",
        flavour: "hard",
        name: "Dark Green Hard",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/darkgreen/hard/dark.txt") }],
    },
    FixedPalette {
        id: "darkgreen-medium",
        family: "darkgreen",
        flavour: "medium",
        name: "Dark Green Medium",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/darkgreen/medium/dark.txt") }],
    },
    FixedPalette {
        id: "dracula-medium",
        family: "dracula",
        flavour: "medium",
        name: "Dracula",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/dracula/medium/dark.txt") }],
    },
    FixedPalette {
        id: "everblush-medium",
        family: "everblush",
        flavour: "medium",
        name: "Everblush",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/everblush/medium/dark.txt") }],
    },
    FixedPalette {
        id: "everforest-hard",
        family: "everforest",
        flavour: "hard",
        name: "Everforest Hard",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/everforest/hard/dark.txt") }],
    },
    FixedPalette {
        id: "everforest-medium",
        family: "everforest",
        flavour: "medium",
        name: "Everforest Medium",
        files: &[
            PaletteFile { mode: "dark", content: include_str!("../palettes/everforest/medium/dark.txt") },
            PaletteFile { mode: "light", content: include_str!("../palettes/everforest/medium/light.txt") },
        ],
    },
    FixedPalette {
        id: "everforest-soft",
        family: "everforest",
        flavour: "soft",
        name: "Everforest Soft",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/everforest/soft/dark.txt") }],
    },
    FixedPalette {
        id: "gruvbox-hard",
        family: "gruvbox",
        flavour: "hard",
        name: "Gruvbox Hard",
        files: &[
            PaletteFile { mode: "dark", content: include_str!("../palettes/gruvbox/hard/dark.txt") },
            PaletteFile { mode: "light", content: include_str!("../palettes/gruvbox/hard/light.txt") },
        ],
    },
    FixedPalette {
        id: "gruvbox-medium",
        family: "gruvbox",
        flavour: "medium",
        name: "Gruvbox Medium",
        files: &[
            PaletteFile { mode: "dark", content: include_str!("../palettes/gruvbox/medium/dark.txt") },
            PaletteFile { mode: "light", content: include_str!("../palettes/gruvbox/medium/light.txt") },
        ],
    },
    FixedPalette {
        id: "gruvbox-soft",
        family: "gruvbox",
        flavour: "soft",
        name: "Gruvbox Soft",
        files: &[
            PaletteFile { mode: "dark", content: include_str!("../palettes/gruvbox/soft/dark.txt") },
            PaletteFile { mode: "light", content: include_str!("../palettes/gruvbox/soft/light.txt") },
        ],
    },
    FixedPalette {
        id: "nord-medium",
        family: "nord",
        flavour: "medium",
        name: "Nord",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/nord/medium/dark.txt") }],
    },
    FixedPalette {
        id: "oldworld-default",
        family: "oldworld",
        flavour: "default",
        name: "Old World",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/oldworld/default/dark.txt") }],
    },
    FixedPalette {
        id: "onedark-default",
        family: "onedark",
        flavour: "default",
        name: "One Dark",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/onedark/default/dark.txt") }],
    },
    FixedPalette {
        id: "rosepine-dawn",
        family: "rosepine",
        flavour: "dawn",
        name: "Rose Pine Dawn",
        files: &[PaletteFile { mode: "light", content: include_str!("../palettes/rosepine/dawn/light.txt") }],
    },
    FixedPalette {
        id: "rosepine-main",
        family: "rosepine",
        flavour: "main",
        name: "Rose Pine",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/rosepine/main/dark.txt") }],
    },
    FixedPalette {
        id: "rosepine-moon",
        family: "rosepine",
        flavour: "moon",
        name: "Rose Pine Moon",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/rosepine/moon/dark.txt") }],
    },
    FixedPalette {
        id: "shadotheme-default",
        family: "shadotheme",
        flavour: "default",
        name: "Shado Theme",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/shadotheme/default/dark.txt") }],
    },
    FixedPalette {
        id: "solarized-medium",
        family: "solarized",
        flavour: "medium",
        name: "Solarized",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/solarized/medium/dark.txt") }],
    },
    FixedPalette {
        id: "tokyonight-medium",
        family: "tokyonight",
        flavour: "medium",
        name: "Tokyo Night",
        files: &[PaletteFile { mode: "dark", content: include_str!("../palettes/tokyonight/medium/dark.txt") }],
    },
];

pub const REQUIRED_KEYS: &[&str] = &[
    "primary",
    "secondary",
    "tertiary",
    "on_primary",
    "primary_container",
    "on_primary_container",
    "inverse_primary",
    "on_secondary",
    "secondary_container",
    "on_secondary_container",
    "on_tertiary",
    "tertiary_container",
    "on_tertiary_container",
    "surface",
    "surface_dim",
    "surface_bright",
    "surface_container_lowest",
    "surface_container_low",
    "surface_container",
    "surface_container_high",
    "surface_container_highest",
    "surface_variant",
    "on_surface",
    "on_surface_variant",
    "background",
    "outline",
    "outline_variant",
    "error",
    "on_error",
    "success",
    "warning",
    "scrim",
    "term_command",
    "term_bg",
    "term_fg",
    "term_sel_bg",
    "term_sel_fg",
    "term_cursor",
    "term_cursor_text",
    "term_url",
    "term0",
    "term1",
    "term2",
    "term3",
    "term4",
    "term5",
    "term6",
    "term7",
    "term8",
    "term9",
    "term10",
    "term11",
    "term12",
    "term13",
    "term14",
    "term15",
];

pub fn find(id: &str) -> Option<&'static FixedPalette> {
    let clean = id.trim().to_lowercase();
    PALETTES.iter().find(|p| p.id == clean)
}

fn find_family(family: &str) -> Vec<&'static FixedPalette> {
    PALETTES.iter().filter(|p| p.family == family).collect()
}

/// Resuelve ids canónicos (`catppuccin-mocha`), nombres cortos actuales
/// (`mocha`, `nord`, `dracula`, `gruvbox`) y familias con variante por defecto.
pub fn resolve_preset(name: &str) -> Option<&'static FixedPalette> {
    let clean = name.trim().to_lowercase();
    if let Some(p) = find(&clean) {
        return Some(p);
    }
    let default_id = match clean.as_str() {
        "mocha" | "catppuccin" => "catppuccin-mocha",
        "nord" => "nord-medium",
        "dracula" => "dracula-medium",
        "gruvbox" => "gruvbox-medium",
        "rosepine" => "rosepine-main",
        "everforest" => "everforest-medium",
        "darkgreen" => "darkgreen-medium",
        "tokyonight" => "tokyonight-medium",
        "solarized" => "solarized-medium",
        "everblush" => "everblush-medium",
        "caelestia" => "caelestia-default",
        "oldworld" => "oldworld-default",
        "onedark" => "onedark-default",
        "shadotheme" => "shadotheme-default",
        _ => return None,
    };
    find(default_id)
}

/// Busca la paleta fija correspondiente a una entrada de `SCHEME_CATALOG`.
pub fn for_scheme(family: &str, flavour: &str) -> Option<&'static FixedPalette> {
    let family = family.trim().to_lowercase();
    let flavour = flavour.trim().to_lowercase();
    if let Some(p) = find(&format!("{}-{}", family, flavour)) {
        return Some(p);
    }
    let alias = match (family.as_str(), flavour.as_str()) {
        ("gruvbox", "dark" | "light" | "medium") => Some("gruvbox-medium"),
        ("everforest", "light" | "medium") => Some("everforest-medium"),
        _ => None,
    };
    if let Some(id) = alias {
        return find(id);
    }
    let family_palettes = find_family(&family);
    if family_palettes.len() == 1 {
        Some(family_palettes[0])
    } else {
        None
    }
}

fn to_snake_case(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    for ch in key.chars() {
        if ch == '-' {
            if !out.ends_with('_') {
                out.push('_');
            }
        } else if ch.is_ascii_uppercase() {
            if !out.is_empty() && !out.ends_with('_') {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

fn normalize_hex(raw: &str) -> Result<String, String> {
    let clean = raw.trim().trim_start_matches('#').to_lowercase();
    if clean.len() == 6 && clean.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(format!("#{}", clean))
    } else {
        Err(format!("Color hex inválido: '{}'", raw))
    }
}

/// Carga, normaliza y corrige una paleta fija embebida para el modo pedido.
/// No aplica recortes de saturación ni estilos del fondo.
pub fn load_colors(
    palette: &FixedPalette,
    mode: &str,
) -> Result<HashMap<String, String>, String> {
    let file = palette
        .files
        .iter()
        .find(|f| f.mode == mode)
        .ok_or_else(|| {
            format!(
                "La paleta '{}' no tiene modo '{}' (disponible: {})",
                palette.id,
                mode,
                palette.modes().join(", ")
            )
        })?;

    let mut colors = HashMap::new();
    for (lineno, line) in file.content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let key = parts.next().ok_or_else(|| format!("{}:{}: línea vacía", palette.id, lineno + 1))?;
        let value = parts.next().ok_or_else(|| {
            format!("{}:{}: falta el color de '{}'", palette.id, lineno + 1, key)
        })?;
        if parts.next().is_some() {
            return Err(format!(
                "{}:{}: sobran columnas en '{}'",
                palette.id,
                lineno + 1,
                trimmed
            ));
        }
        let norm_key = to_snake_case(key);
        let norm_val = normalize_hex(value)
            .map_err(|e| format!("{}:{}: {}", palette.id, lineno + 1, e))?;
        colors.insert(norm_key, norm_val);
    }

    let is_dark = mode == "dark";
    let surface = colors
        .get("surface")
        .cloned()
        .ok_or_else(|| format!("{}: falta 'surface'", palette.id))?;
    let primary = colors
        .get("primary")
        .cloned()
        .ok_or_else(|| format!("{}: falta 'primary'", palette.id))?;
    let primary = crate::theme::ensure_wcag_contrast(&primary, &surface, 3.0, is_dark);
    colors.insert("primary".into(), primary.clone());

    let on_primary = colors
        .get("on_primary")
        .cloned()
        .ok_or_else(|| format!("{}: falta 'on_primary'", palette.id))?;
    let on_primary = crate::theme::ensure_wcag_contrast(&on_primary, &primary, 4.5, is_dark);
    colors.insert("on_primary".into(), on_primary);

    if let Some(yellow) = colors.get("yellow").cloned() {
        colors.insert("warning".into(), yellow);
    }

    let term_bg = surface.clone();
    let term_fg = colors
        .get("on_surface")
        .cloned()
        .ok_or_else(|| format!("{}: falta 'on_surface'", palette.id))?;
    let term_sel_bg = colors
        .get("surface_container_high")
        .cloned()
        .ok_or_else(|| format!("{}: falta 'surface_container_high'", palette.id))?;
    let term_sel_fg = term_fg.clone();
    let term_cursor = primary.clone();
    let term_cursor_text = colors["on_primary"].clone();
    let term_url = primary.clone();
    let term_command = primary.clone();

    colors.insert("term_bg".into(), term_bg);
    colors.insert("term_fg".into(), term_fg);
    colors.insert("term_sel_bg".into(), term_sel_bg);
    colors.insert("term_sel_fg".into(), term_sel_fg);
    colors.insert("term_cursor".into(), term_cursor);
    colors.insert("term_cursor_text".into(), term_cursor_text);
    colors.insert("term_url".into(), term_url);
    colors.insert("term_command".into(), term_command);

    for key in REQUIRED_KEYS {
        if !colors.contains_key(*key) {
            return Err(format!(
                "La paleta '{}' [{}] no produce la clave requerida '{}'",
                palette.id, mode, key
            ));
        }
    }

    Ok(colors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_snake_case_matches_twili_names() {
        assert_eq!(to_snake_case("surfaceContainer"), "surface_container");
        assert_eq!(to_snake_case("surfaceContainerHigh"), "surface_container_high");
        assert_eq!(to_snake_case("term15"), "term15");
        assert_eq!(to_snake_case("onPrimaryContainer"), "on_primary_container");
    }

    #[test]
    fn test_short_names_and_non_caelestia_families() {
        assert_eq!(resolve_preset("mocha").unwrap().id, "catppuccin-mocha");
        assert_eq!(resolve_preset("nord").unwrap().id, "nord-medium");
        assert_eq!(resolve_preset("dracula").unwrap().id, "dracula-medium");
        assert_eq!(resolve_preset("gruvbox").unwrap().id, "gruvbox-medium");
        assert!(for_scheme("kanagawa", "wave").is_none());
        assert!(for_scheme("monokai", "pro").is_none());
        assert!(for_scheme("ayu", "dark").is_none());
        assert!(for_scheme("oxocarbon", "dark").is_none());
        assert_eq!(for_scheme("catppuccin", "latte").unwrap().id, "catppuccin-latte");
        assert_eq!(for_scheme("gruvbox", "light").unwrap().id, "gruvbox-medium");
    }
}
