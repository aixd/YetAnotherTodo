use super::{HotKey, Registration, Shortcuts, parse_shortcut};
use crate::i18n::Text;
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
};

#[derive(Default)]
struct FakeRegistration {
    registered: RefCell<HashSet<u32>>,
    calls: RefCell<Vec<(&'static str, u32)>>,
    fail_register: Cell<Option<u32>>,
    fail_unregister: Cell<Option<u32>>,
}

impl Registration for &FakeRegistration {
    fn register(&self, shortcut: HotKey) -> Result<(), String> {
        self.calls.borrow_mut().push(("register", shortcut.id()));
        if self.fail_register.get() == Some(shortcut.id()) {
            return Err("Already in use".into());
        }
        assert!(self.registered.borrow_mut().insert(shortcut.id()));
        Ok(())
    }

    fn unregister(&self, shortcut: HotKey) -> Result<(), String> {
        self.calls.borrow_mut().push(("unregister", shortcut.id()));
        if self.fail_unregister.get() == Some(shortcut.id()) {
            return Err("Could not unregister".into());
        }
        assert!(self.registered.borrow_mut().remove(&shortcut.id()));
        Ok(())
    }
}

fn manager(fake: &FakeRegistration) -> Shortcuts<&FakeRegistration> {
    Shortcuts {
        registrar: fake,
        active: None,
    }
}

fn id(shortcut: &str) -> u32 {
    parse_shortcut(shortcut).unwrap().unwrap().id()
}

#[test]
fn validates_shortcuts_without_grabbing_plain_typing_keys() {
    assert!(parse_shortcut("Ctrl+Alt+T").unwrap().is_some());
    assert!(parse_shortcut("Ctrl+Shift+N").unwrap().is_some());
    assert!(parse_shortcut("  ").unwrap().is_none());
    for invalid in ["T", "Shift+T", "Ctrl+Alt", "Ctrl+Alt+NotAKey"] {
        assert_eq!(
            parse_shortcut(invalid),
            Err(Text::InvalidShortcut),
            "accepted {invalid}"
        );
    }
}

#[test]
fn replacement_registers_before_releasing_old_and_ignores_stale_events() {
    let fake = FakeRegistration::default();
    let mut shortcuts = manager(&fake);
    shortcuts.apply("Ctrl+Alt+T").unwrap();
    shortcuts.apply("Ctrl+Shift+N").unwrap();
    assert!(!shortcuts.matches(id("Ctrl+Alt+T")));
    assert!(shortcuts.matches(id("Ctrl+Shift+N")));
    assert_eq!(
        *fake.calls.borrow(),
        vec![
            ("register", id("Ctrl+Alt+T")),
            ("register", id("Ctrl+Shift+N")),
            ("unregister", id("Ctrl+Alt+T")),
        ]
    );
}

#[test]
fn failed_replacement_or_invalid_input_keeps_the_previous_shortcut() {
    let fake = FakeRegistration::default();
    let mut shortcuts = manager(&fake);
    shortcuts.apply("Ctrl+Alt+T").unwrap();
    fake.fail_register.set(Some(id("Ctrl+Shift+N")));
    assert_eq!(shortcuts.apply("Ctrl+Shift+N"), Err(Text::ShortcutInUse));
    assert_eq!(
        shortcuts.apply("not a shortcut"),
        Err(Text::InvalidShortcut)
    );
    assert!(shortcuts.matches(id("Ctrl+Alt+T")));
    assert_eq!(fake.registered.borrow().len(), 1);
}

#[test]
fn equivalent_shortcut_does_not_reregister_and_blank_disables_it() {
    let fake = FakeRegistration::default();
    let mut shortcuts = manager(&fake);
    shortcuts.apply("Ctrl+Alt+T").unwrap();
    shortcuts.apply("Alt+Ctrl+T").unwrap();
    assert_eq!(fake.calls.borrow().len(), 1);
    shortcuts.apply(" ").unwrap();
    assert!(!shortcuts.matches(id("Ctrl+Alt+T")));
    assert!(fake.registered.borrow().is_empty());
}

#[test]
fn failed_unregistration_rolls_back_the_candidate() {
    let fake = FakeRegistration::default();
    let mut shortcuts = manager(&fake);
    shortcuts.apply("Ctrl+Alt+T").unwrap();
    fake.fail_unregister.set(Some(id("Ctrl+Alt+T")));
    assert_eq!(
        shortcuts.apply("Ctrl+Shift+N"),
        Err(Text::ShortcutReleaseFailed)
    );
    assert!(shortcuts.matches(id("Ctrl+Alt+T")));
    assert_eq!(*fake.registered.borrow(), HashSet::from([id("Ctrl+Alt+T")]));
    fake.fail_unregister.set(None);
}

#[test]
fn dropping_manager_releases_its_shortcut() {
    let fake = FakeRegistration::default();
    {
        let mut shortcuts = manager(&fake);
        shortcuts.apply("Ctrl+Alt+T").unwrap();
    }
    assert!(fake.registered.borrow().is_empty());
}
