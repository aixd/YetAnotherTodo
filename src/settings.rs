use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::{error::Error, fs, io, ops::RangeInclusive, path::Path};

pub const HOLD_MS: RangeInclusive<u32> = 500..=2500;

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub add_todo_shortcut: String,
    pub hold_to_delete_ms: u32,
    // Preserve older preferences on round-trip without applying a second
    // delay after the user has held a task to delete it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_delay_secs: Option<std::num::NonZeroU32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            add_todo_shortcut: String::new(),
            hold_to_delete_ms: 1000,
            completion_delay_secs: None,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        match fs::read(path) {
            Ok(bytes) => {
                let settings: Self = serde_json::from_slice(&bytes)
                    .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
                if !HOLD_MS.contains(&settings.hold_to_delete_ms) {
                    return Err(format!(
                        "Invalid hold_to_delete_ms in {} (expected {HOLD_MS:?})",
                        path.display()
                    )
                    .into());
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
