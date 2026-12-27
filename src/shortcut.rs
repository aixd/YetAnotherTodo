use crate::i18n::Text;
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
    pub fn apply(&mut self, text: &str) -> Result<(), Text> {
        let replacement = parse_shortcut(text)?;
        if self.active == replacement {
            return Ok(());
        }

        // Keep the old shortcut working when a new combination is unavailable.
        if let Some(shortcut) = replacement {
            self.registrar
                .register(shortcut)
                .map_err(|_| Text::ShortcutInUse)?;
        }
        if let Some(old) = self.active
            && self.registrar.unregister(old).is_err()
        {
            if let Some(shortcut) = replacement {
                let _ = self.registrar.unregister(shortcut);
            }
            return Err(Text::ShortcutReleaseFailed);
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

fn parse_shortcut(text: &str) -> Result<Option<HotKey>, Text> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let shortcut = text
        .trim()
        .parse::<HotKey>()
        .map_err(|_| Text::InvalidShortcut)?;
    if !shortcut
        .mods
        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER)
    {
        return Err(Text::InvalidShortcut);
    }
    Ok(Some(shortcut))
}

#[cfg(test)]
#[path = "shortcut_tests.rs"]
mod tests;
