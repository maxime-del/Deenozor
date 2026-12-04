use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Locally persisted account state. The ARL is a credential; the file is
/// user-private and only sent to deezer.com.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub arl: Option<String>,
}

impl Settings {
    pub fn load() -> Self {
        let mut settings = settings_path()
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .unwrap_or_default();
        if settings.arl.is_none() {
            if let Ok(arl) = std::env::var("DEEZER_ARL") {
                let arl = arl.trim();
                if !arl.is_empty() {
                    settings.arl = Some(arl.to_string());
                }
            }
        }
        settings
    }

    pub fn save(&self) -> Result<(), String> {
        let path = settings_path().ok_or_else(|| "no config directory".to_string())?;
        let directory = path
            .parent()
            .ok_or_else(|| "invalid config path".to_string())?;
        fs::create_dir_all(directory)
            .map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
        let text = serde_json::to_string_pretty(self)
            .map_err(|error| format!("cannot encode settings: {error}"))?;
        fs::write(&path, text)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}

fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|directory| directory.join("Deenozor").join("settings.json"))
}
