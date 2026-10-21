use super::TodoApp;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

// Own a fresh directory per test; never read or alter the user's task file.
struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("rust-todo-{}-{id}", std::process::id()));
        fs::create_dir(&path).expect("create test directory");
        Self(path)
    }

    fn task_path(&self) -> PathBuf {
        self.0.join("data").join("tasks.json")
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn missing_task_file_starts_empty_without_writing() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    let app = TodoApp::load_from(path.clone()).unwrap();
    assert!(app.tasks.is_empty());
    assert!(!path.exists());
}

#[test]
fn adding_tasks_trims_titles_and_ignores_blank_input() {
    let directory = TestDirectory::new();
    let mut app = TodoApp::load_from(directory.task_path()).unwrap();
    for blank in ["", "   ", "\t\n", "\u{3000}"] {
        app.draft = blank.into();
        assert!(!app.add_task());
    }
    assert!(app.tasks.is_empty());

    app.draft = "  Buy groceries  ".into();
    assert!(app.add_task());
    assert_eq!(app.tasks[0].title, "Buy groceries");
    assert!(!app.tasks[0].done);
    assert!(app.draft.is_empty());
}

#[test]
fn task_changes_survive_repeated_saves_and_restarts() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    let mut app = TodoApp::load_from(path.clone()).unwrap();
    // Exercise JSON escaping and UTF-8 as well as ordinary titles.
    for title in ["Read \"Rust\"", "学习 Rust 🦀", "line one\nline two\\three"] {
        app.draft = title.into();
        app.add_task();
    }
    app.tasks[1].done = true;
    app.save().unwrap();

    let mut app = TodoApp::load_from(path.clone()).unwrap();
    assert_eq!(app.tasks.len(), 3);
    assert_eq!(app.tasks[0].title, "Read \"Rust\"");
    assert_eq!(app.tasks[1].title, "学习 Rust 🦀");
    assert!(app.tasks[1].done);
    assert_eq!(app.tasks[2].title, "line one\nline two\\three");
    app.tasks[1].done = false;
    app.tasks.remove(0);
    app.save().unwrap();

    let mut app = TodoApp::load_from(path.clone()).unwrap();
    assert_eq!(app.tasks.len(), 2);
    assert!(!app.tasks[0].done);
    app.tasks.clear();
    app.save().unwrap();
    assert!(TodoApp::load_from(path).unwrap().tasks.is_empty());
}

#[test]
fn invalid_saved_data_is_reported_and_preserved() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for invalid in ["not json", "{}", r#"[{"title": "missing done"}]"#] {
        fs::write(&path, invalid).unwrap();
        assert!(TodoApp::load_from(path.clone()).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
    }
}

#[test]
fn filesystem_errors_are_returned_instead_of_silently_losing_tasks() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    let mut app = TodoApp::load_from(path.clone()).unwrap();
    fs::write(path.parent().unwrap(), "a file blocks the data directory").unwrap();
    app.draft = "Keep this task".into();
    app.add_task();
    assert!(app.save().is_err());
    assert_eq!(app.tasks[0].title, "Keep this task");

    fs::remove_file(path.parent().unwrap()).unwrap();
    app.save().unwrap();
    assert_eq!(
        TodoApp::load_from(path).unwrap().tasks[0].title,
        "Keep this task"
    );
    // An existing directory is an I/O error, not a missing task file.
    assert!(TodoApp::load_from(directory.0.clone()).is_err());
}

#[test]
fn imgui_renders_empty_populated_and_error_states_without_a_desktop() {
    // Only this test creates an ImGui context: imgui requires a single active one.
    let directory = TestDirectory::new();
    let mut app = TodoApp::load_from(directory.task_path()).unwrap();
    let mut context = imgui::Context::create();
    context.set_ini_filename(None);
    context.io_mut().display_size = [480.0, 560.0];
    context.io_mut().delta_time = 1.0 / 60.0;
    let font_id = crate::fonts::configure(&mut context, 1.0);
    let mut input_method = crate::ime::InputMethod::install(context.io_mut());
    context.fonts().build_rgba32_texture();
    // Check actual glyphs rather than ImGui's fallback question mark.
    {
        use imgui::internal::RawCast;
        let atlas = context.fonts();
        let font = atlas.get_font(font_id).unwrap();
        for ch in "中文学习買菜，。".chars() {
            // SAFETY: the font belongs to the built atlas and remains alive.
            let glyph = unsafe {
                imgui::sys::ImFont_FindGlyphNoFallback(
                    std::ptr::from_ref(font.raw()).cast_mut(),
                    ch as _,
                )
            };
            assert!(!glyph.is_null(), "missing Chinese glyph: {ch}");
        }
    }

    for state in 0..3 {
        if state == 1 {
            app.draft = "A long task title that should wrap within a small window. ".repeat(8);
            app.add_task();
            app.tasks[0].done = true;
            context.io_mut().display_size = [340.0, 300.0];
        } else if state == 2 {
            app.save_error = Some("Example filesystem error".into());
        }
        app.draw(context.frame());
        let draw_data = context.render();
        assert!(draw_data.total_vtx_count > 0);
        assert!(draw_data.total_idx_count > 0);
    }

    // A shortcut must focus the real ImGui input, preserve the draft, and leave
    // task creation to Enter/Add. No desktop hotkey registration is needed here.
    app.draft = "Existing draft".into();
    app.request_new_task_focus();
    for _ in 0..3 {
        app.draw(context.frame());
        context.render();
    }
    assert!(!app.focus_new_task, "new-task input never became active");
    assert_eq!(app.draft, "Existing draft");
    context.io_mut().add_input_character('x');
    app.draw(context.frame());
    context.render();
    assert!(
        app.draft.contains('x'),
        "typing did not reach the task input"
    );
    assert_eq!(app.tasks.len(), 1);

    // Feed native IME events into the real focused task input. Pinyin/preedit
    // must not enter the draft, and candidate confirmation must not add a task.
    use glium::winit::{
        event::{ElementState, Ime},
        keyboard::{Key, NamedKey},
    };
    let enter = Key::Named(NamedKey::Enter);
    let before = app.draft.clone();
    input_method.handle_ime(&Ime::Enabled, context.io_mut());
    input_method.handle_ime(
        &Ime::Preedit("zhong wen".into(), Some((9, 9))),
        context.io_mut(),
    );
    assert!(!input_method.forward_key(&enter, ElementState::Pressed));
    let ui = context.frame();
    app.draw(ui);
    input_method.draw_preedit(ui);
    context.render();
    input_method.finish_frame();
    assert_eq!(app.draft, before);
    assert_eq!(app.tasks.len(), 1);

    input_method.handle_ime(&Ime::Preedit(String::new(), None), context.io_mut());
    input_method.handle_ime(&Ime::Commit("中文学习，買菜。".into()), context.io_mut());
    input_method.handle_ime(&Ime::Disabled, context.io_mut());
    assert!(!input_method.forward_key(&enter, ElementState::Pressed));
    for _ in 0..3 {
        app.draw(context.frame());
        context.render();
        input_method.finish_frame();
    }
    assert_eq!(app.draft, format!("{before}中文学习，買菜。"));
    assert_eq!(app.tasks.len(), 1);
    // Repeated Enter from the confirmation key remains consumed until key-up.
    assert!(!input_method.forward_key(&enter, ElementState::Pressed));
    assert!(input_method.forward_key(&enter, ElementState::Released));
    assert!(input_method.forward_key(&enter, ElementState::Pressed));
    context.io_mut().add_key_event(imgui::Key::Enter, true);
    for _ in 0..3 {
        app.draw(context.frame());
        context.render();
    }
    assert_eq!(app.tasks.len(), 2);
    assert_eq!(app.tasks[1].title, format!("{before}中文学习，買菜。"));
    assert!(app.draft.is_empty());
    let reloaded = TodoApp::load_from(directory.task_path()).unwrap();
    assert_eq!(reloaded.tasks[1].title, app.tasks[1].title);
}

#[test]
fn shortcut_setting_survives_restart_without_changing_task_format() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    let mut app = TodoApp::load_from(path.clone()).unwrap();
    app.draft = "Keep existing tasks".into();
    app.add_task();
    app.save().unwrap();
    let task_bytes = fs::read(&path).unwrap();
    app.shortcut_result(" Ctrl+Alt+T ", Ok(()));
    assert!(app.shortcut_error.is_none());
    assert_eq!(fs::read(&path).unwrap(), task_bytes);

    let app = TodoApp::load_from(path.clone()).unwrap();
    assert_eq!(app.shortcut(), "Ctrl+Alt+T");
    assert_eq!(app.shortcut_draft, "Ctrl+Alt+T");
    assert_eq!(app.tasks[0].title, "Keep existing tasks");
    assert!(!app.shortcut_registered); // Main registers it with the OS on startup.
}

#[test]
fn failed_shortcut_change_keeps_saved_setting_and_reports_error() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    let mut app = TodoApp::load_from(path.clone()).unwrap();
    app.shortcut_result("Ctrl+Alt+T", Ok(()));
    app.shortcut_result("Ctrl+Shift+N", Err("Already in use".into()));
    assert_eq!(app.shortcut(), "Ctrl+Alt+T");
    assert_eq!(app.shortcut_error.as_deref(), Some("Already in use"));
    assert!(app.shortcut_registered);
    assert_eq!(
        TodoApp::load_from(path.clone()).unwrap().shortcut(),
        "Ctrl+Alt+T"
    );

    app.shortcut_result("", Ok(()));
    assert!(!app.shortcut_registered);
    assert!(TodoApp::load_from(path).unwrap().shortcut().is_empty());
}

#[test]
fn settings_save_failure_can_be_retried_without_losing_active_shortcut() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    let mut app = TodoApp::load_from(path.clone()).unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let settings_path = path.with_file_name("settings.json");
    fs::create_dir(&settings_path).unwrap();
    app.shortcut_result("Ctrl+Alt+T", Ok(()));
    assert!(
        app.shortcut_error
            .as_ref()
            .unwrap()
            .contains("could not save")
    );
    assert!(app.shortcut_registered);

    fs::remove_dir(&settings_path).unwrap();
    app.shortcut_result("Ctrl+Alt+T", Ok(()));
    assert!(app.shortcut_error.is_none());
    assert_eq!(TodoApp::load_from(path).unwrap().shortcut(), "Ctrl+Alt+T");
}

#[test]
fn malformed_settings_are_reported_and_preserved() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let settings_path = path.with_file_name("settings.json");
    fs::write(&settings_path, "not valid JSON").unwrap();
    assert!(TodoApp::load_from(path).is_err());
    assert_eq!(fs::read_to_string(settings_path).unwrap(), "not valid JSON");
}
