use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::{error::Error, fs, io, path::Path};

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub add_todo_shortcut: String,
    // Preserve older preferences on round-trip without applying a second
    // delay after the user has held a task to delete it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_delay_secs: Option<std::num::NonZeroU32>,
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        match fs::read(path) {
            Ok(bytes) => {
                let settings: Self = serde_json::from_slice(&bytes)
                    .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
                Ok(settings)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        fs::create_dir_all(path.parent().ok_or("Invalid settings file path")?)?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temporary, path)?;
        Ok(())
    }
}
