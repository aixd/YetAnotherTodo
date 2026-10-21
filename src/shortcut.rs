use global_hotkey::{
    GlobalHotKeyManager,
    hotkey::{HotKey, Modifiers},
};

pub(crate) trait Registration {
    fn register(&self, shortcut: HotKey) -> Result<(), String>;
    fn unregister(&self, shortcut: HotKey) -> Result<(), String>;
}

impl Registration for GlobalHotKeyManager {
    fn register(&self, shortcut: HotKey) -> Result<(), String> {
        self.register(shortcut).map_err(|error| error.to_string())
    }

    fn unregister(&self, shortcut: HotKey) -> Result<(), String> {
        self.unregister(shortcut).map_err(|error| error.to_string())
    }
}

pub(crate) struct Shortcuts<R: Registration = GlobalHotKeyManager> {
    registrar: R,
    active: Option<HotKey>,
}

impl Shortcuts {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            registrar: GlobalHotKeyManager::new().map_err(|error| error.to_string())?,
            active: None,
        })
    }
}

impl<R: Registration> Shortcuts<R> {
    pub fn apply(&mut self, text: &str) -> Result<(), String> {
        let replacement = parse_shortcut(text)?;
        if self.active == replacement {
            return Ok(());
        }

        // Keep the old shortcut working when a new combination is unavailable.
        if let Some(shortcut) = replacement {
            self.registrar.register(shortcut).map_err(|error| {
                format!("Could not register shortcut: {error}. Try another combination.")
            })?;
        }
        if let Some(old) = self.active
            && let Err(error) = self.registrar.unregister(old)
        {
            if let Some(shortcut) = replacement {
                let _ = self.registrar.unregister(shortcut);
            }
            return Err(format!("Could not release the previous shortcut: {error}"));
        }
        self.active = replacement;
        Ok(())
    }

    pub fn matches(&self, id: u32) -> bool {
        self.active.is_some_and(|shortcut| shortcut.id() == id)
    }
}

impl<R: Registration> Drop for Shortcuts<R> {
    fn drop(&mut self) {
        if let Some(shortcut) = self.active {
            let _ = self.registrar.unregister(shortcut);
        }
    }
}

fn parse_shortcut(text: &str) -> Result<Option<HotKey>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let shortcut = text
        .trim()
        .parse::<HotKey>()
        .map_err(|error| format!("Invalid shortcut: {error}. Example: Ctrl+Alt+T"))?;
    if !shortcut
        .mods
        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER)
    {
        return Err("Include Ctrl, Alt, or Super/Command with a key, e.g. Ctrl+Alt+T.".into());
    }
    Ok(Some(shortcut))
}

#[cfg(test)]
#[path = "shortcut_tests.rs"]
mod tests;
