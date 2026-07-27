use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Persisted migration state used to restore on `--uninstall`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub timestamp: String,
    pub original_path: String,
    pub destination: String,
    pub reg_personal_user: Option<String>,
    pub reg_personal_legacy: Option<String>,
}

impl Config {
    /// Build a config from the current session state.
    pub fn new(
        original_path: &Path,
        destination: &Path,
        reg_personal_user: Option<String>,
        reg_personal_legacy: Option<String>,
    ) -> Self {
        Self {
            timestamp: chrono_now(),
            original_path: original_path.to_string_lossy().to_string(),
            destination: destination.to_string_lossy().to_string(),
            reg_personal_user,
            reg_personal_legacy,
        }
    }

    /// Path to the config JSON file (next to the executable).
    pub fn path(script_dir: &Path) -> PathBuf {
        script_dir.join(".migrate-docs-config.json")
    }

    /// Load config from disk.
    pub fn load(path: &Path) -> Option<Self> {
        if !path.exists() {
            return None;
        }
        let content = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&content).ok()
    }

    /// Save config to disk.
    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, &json);
        }
    }
}

fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default()
}
