use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::{error::Error, fs, io, path::Path};

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub add_todo_shortcut: String,
    pub completion_delay_secs: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            add_todo_shortcut: String::new(),
            completion_delay_secs: 5,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        match fs::read(path) {
            Ok(bytes) => {
                let settings: Self = serde_json::from_slice(&bytes)
                    .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
                if settings.completion_delay_secs == 0 {
                    return Err("Completion delay must be at least 1 second".into());
                }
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
