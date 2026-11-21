use serde::Deserialize;

/// A dotfile declared in `packages.toml` / `manifest.toml`.
///
/// One definition for every reader (`delta`, `doctor`, `install`, `update`).
/// Fields not present in older manifests keep their defaults.
#[derive(Debug, Clone, Deserialize)]
pub struct DotfileEntry {
    pub source: String,
    pub target: String,
    pub mode: Option<String>,
    #[serde(default)]
    pub privileged: bool,
    pub component: Option<String>,
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub packages: Vec<String>,
}
