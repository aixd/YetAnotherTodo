use super::TodoApp;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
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
    app.save().unwrap();

    let mut app = TodoApp::load_from(path.clone()).unwrap();
    assert_eq!(app.tasks.len(), 3);
    assert_eq!(app.tasks[0].title, "Read \"Rust\"");
    assert_eq!(app.tasks[1].title, "学习 Rust 🦀");
    assert!(!app.tasks[1].done);
    assert_eq!(app.tasks[2].title, "line one\nline two\\three");
    app.set_task_done(0, true, Instant::now());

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
            app.tasks[0].set_done(true, Instant::now(), Duration::from_secs(5));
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
    // task creation to double Enter/Add. No desktop hotkey registration is needed here.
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

    // Multiline focus preserves the caret; move to the end for this IME edit.
    press_key(&mut app, &mut context, imgui::Key::End);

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
    press_key(&mut app, &mut context, imgui::Key::Enter);
    assert_eq!(app.tasks.len(), 1, "one Enter submitted a task");
    assert_eq!(app.draft, format!("{before}中文学习，買菜。\n"));
    press_key(&mut app, &mut context, imgui::Key::Enter);
    assert_eq!(app.tasks.len(), 2);
    assert_eq!(app.tasks[1].title, format!("{before}中文学习，買菜。"));
    assert!(app.draft.is_empty());
    let reloaded = TodoApp::load_from(directory.task_path()).unwrap();
    assert_eq!(reloaded.tasks.len(), 1);
    assert_eq!(reloaded.tasks[0].title, app.tasks[1].title);

    // A fresh task can be composed over multiple lines without stale editor
    // contents returning after submission. Typing breaks the Enter sequence.
    type_text(&mut app, &mut context, "第一行");
    press_key(&mut app, &mut context, imgui::Key::Enter);
    type_text(&mut app, &mut context, "Second line");
    press_key(&mut app, &mut context, imgui::Key::Enter);
    assert_eq!(app.tasks.len(), 2);
    assert_eq!(app.draft, "第一行\nSecond line\n");
    press_key(&mut app, &mut context, imgui::Key::Enter);
    assert_eq!(app.tasks.len(), 3);
    assert_eq!(app.tasks[2].title, "第一行\nSecond line");
    assert!(app.draft.is_empty());
    let reloaded = TodoApp::load_from(directory.task_path()).unwrap();
    assert_eq!(reloaded.tasks[1].title, "第一行\nSecond line");

    // Holding Enter can insert repeated line breaks but cannot submit.
    type_text(&mut app, &mut context, "Held key");
    context
        .io_mut()
        .add_key_event(imgui::Key::KeypadEnter, true);
    draw_frames(&mut app, &mut context, 40);
    context
        .io_mut()
        .add_key_event(imgui::Key::KeypadEnter, false);
    draw_frames(&mut app, &mut context, 3);
    assert_eq!(app.tasks.len(), 3);
    assert!(app.draft.starts_with("Held key\n\n"));
    press_key(&mut app, &mut context, imgui::Key::KeypadEnter);
    assert_eq!(app.tasks.len(), 3);
    press_key(&mut app, &mut context, imgui::Key::KeypadEnter);
    assert_eq!(app.tasks.len(), 4);
    assert_eq!(app.tasks[3].title, "Held key");
    assert!(app.draft.is_empty());

    // Refocusing through the global-shortcut path cancels an armed Enter,
    // preserving the draft and requiring two fresh presses.
    type_text(&mut app, &mut context, "Keep draft");
    press_key(&mut app, &mut context, imgui::Key::Enter);
    app.request_new_task_focus();
    draw_frames(&mut app, &mut context, 3);
    press_key(&mut app, &mut context, imgui::Key::Enter);
    assert_eq!(app.tasks.len(), 4);
    press_key(&mut app, &mut context, imgui::Key::Enter);
    assert_eq!(app.tasks.len(), 5);
    assert_eq!(app.tasks[4].title, "Keep draft");
    assert!(app.draft.is_empty());
}

fn draw_frames(app: &mut TodoApp, context: &mut imgui::Context, count: usize) {
    for _ in 0..count {
        app.draw(context.frame());
        context.render();
    }
}

fn press_key(app: &mut TodoApp, context: &mut imgui::Context, key: imgui::Key) {
    context.io_mut().add_key_event(key, true);
    draw_frames(app, context, 3);
    context.io_mut().add_key_event(key, false);
    draw_frames(app, context, 3);
}

fn type_text(app: &mut TodoApp, context: &mut imgui::Context, text: &str) {
    for ch in text.chars() {
        context.io_mut().add_input_character(ch);
    }
    draw_frames(app, context, 3);
}

fn app_with_tasks(directory: &TestDirectory, titles: &[&str]) -> TodoApp {
    let mut app = TodoApp::load_from(directory.task_path()).unwrap();
    for title in titles {
        app.draft = (*title).into();
        assert!(app.add_task());
    }
    app.persist_tasks();
    assert!(app.save_error.is_none());
    app
}

#[test]
fn checking_removes_from_json_immediately_and_from_memory_at_five_seconds() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &["学习 Rust", "Keep this"]);
    let now = Instant::now();
    app.set_task_done(0, true, now);
    assert!(app.save_error.is_none());
    assert!(app.tasks[0].done);
    assert_eq!(app.tasks.len(), 2);
    let bytes = fs::read(directory.task_path()).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        saved,
        serde_json::json!([{"title": "Keep this", "done": false}])
    );
    assert_eq!(
        TodoApp::load_from(directory.task_path())
            .unwrap()
            .tasks
            .len(),
        1
    );
    app.tick(now + Duration::from_millis(4999));
    assert_eq!(app.tasks.len(), 2);
    app.tick(now + Duration::from_secs(5));
    assert_eq!(app.tasks.len(), 1);
    assert_eq!(app.tasks[0].title, "Keep this");
    // Expiry needs no second disk write: the JSON was already correct.
    assert_eq!(fs::read(directory.task_path()).unwrap(), bytes);
}

#[test]
fn unchecking_during_countdown_restores_original_title_and_order() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &["First", "買菜\n\nBuy tea", "Last"]);
    let now = Instant::now();
    app.set_task_done(1, true, now);
    app.tick(now + Duration::from_secs(4));
    app.set_task_done(1, false, now + Duration::from_secs(4));
    assert!(!app.tasks[1].done);
    assert!(app.tasks[1].removal.is_none());
    app.tick(now + Duration::from_secs(100));
    assert_eq!(app.tasks.len(), 3);
    let loaded = TodoApp::load_from(directory.task_path()).unwrap();
    assert_eq!(
        loaded
            .tasks
            .iter()
            .map(|task| task.title.as_str())
            .collect::<Vec<_>>(),
        ["First", "買菜\n\nBuy tea", "Last"]
    );
    assert!(
        loaded
            .tasks
            .iter()
            .all(|task| !task.done && task.removal.is_none())
    );
}

#[test]
fn rechecking_starts_a_fresh_countdown_and_does_not_duplicate_tasks() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &["Same title", "Same title"]);
    let now = Instant::now();
    app.set_task_done(0, true, now);
    app.set_task_done(0, false, now + Duration::from_secs(3));
    app.set_task_done(0, true, now + Duration::from_secs(4));
    app.tick(now + Duration::from_secs(5));
    assert_eq!(app.tasks.len(), 2);
    app.tick(now + Duration::from_secs(9));
    assert_eq!(app.tasks.len(), 1);
    assert!(!app.tasks[0].done);
    assert_eq!(
        TodoApp::load_from(directory.task_path())
            .unwrap()
            .tasks
            .len(),
        1
    );
}

#[test]
fn independent_countdowns_preserve_widget_ids_when_other_tasks_expire() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &["First", "Second", "Third"]);
    let now = Instant::now();
    let third_id = app.tasks[2].id;
    app.set_task_done(0, true, now);
    app.set_task_done(1, true, now + Duration::from_secs(2));
    app.tick(now + Duration::from_secs(5));
    assert_eq!(app.tasks.len(), 2);
    assert_eq!(app.tasks[0].title, "Second");
    app.tick(now + Duration::from_secs(7));
    assert_eq!(app.tasks.len(), 1);
    assert_eq!(app.tasks[0].id, third_id);
    app.draft = "Fourth".into();
    app.add_task();
    assert!(app.tasks[1].id > third_id);
}

#[test]
fn delay_defaults_for_old_settings_and_persists_without_changing_shortcut() {
    let directory = TestDirectory::new();
    app_with_tasks(&directory, &["Old countdown", "New countdown"]);
    let settings_path = directory.task_path().with_file_name("settings.json");
    fs::write(&settings_path, r#"{"add_todo_shortcut":"Ctrl+Alt+T"}"#).unwrap();
    let mut app = TodoApp::load_from(directory.task_path()).unwrap();
    assert_eq!(app.settings.completion_delay_secs, 5);
    assert_eq!(app.completion_delay_draft, "5");
    let now = Instant::now();
    app.set_task_done(0, true, now);
    app.completion_delay_draft = " 12 ".into();
    app.apply_completion_delay();
    assert!(app.completion_delay_error.is_none());
    assert_eq!(app.settings.completion_delay_secs, 12);
    assert_eq!(app.completion_delay_draft, "12");
    assert_eq!(app.shortcut(), "Ctrl+Alt+T");
    app.set_task_done(1, true, now);
    app.tick(now + Duration::from_secs(5));
    assert_eq!(app.tasks.len(), 1);
    assert_eq!(app.tasks[0].title, "New countdown");
    app.tick(now + Duration::from_secs(12));
    assert!(app.tasks.is_empty());
    let loaded = TodoApp::load_from(directory.task_path()).unwrap();
    assert_eq!(loaded.settings.completion_delay_secs, 12);
    assert_eq!(loaded.shortcut(), "Ctrl+Alt+T");
}

#[test]
fn invalid_delay_edits_preserve_the_previous_setting_and_file() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &[]);
    app.apply_completion_delay();
    let settings_path = directory.task_path().with_file_name("settings.json");
    let before = fs::read(&settings_path).unwrap();
    for text in ["", "0", "-1", "1.5", "five", "4294967296"] {
        app.completion_delay_draft = text.into();
        app.apply_completion_delay();
        assert!(app.completion_delay_error.is_some(), "accepted {text:?}");
        assert_eq!(app.settings.completion_delay_secs, 5);
        assert_eq!(fs::read(&settings_path).unwrap(), before);
    }
    app.completion_delay_draft = "1".into();
    app.apply_completion_delay();
    assert!(app.completion_delay_error.is_none());
    assert_eq!(app.settings.completion_delay_secs, 1);
}

#[test]
fn invalid_saved_delay_is_reported_without_overwriting_settings() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &[]);
    app.apply_completion_delay();
    let settings_path = directory.task_path().with_file_name("settings.json");
    for text in [
        r#"{"completion_delay_secs":0}"#,
        r#"{"completion_delay_secs":-1}"#,
    ] {
        fs::write(&settings_path, text).unwrap();
        assert!(TodoApp::load_from(directory.task_path()).is_err());
        assert_eq!(fs::read_to_string(&settings_path).unwrap(), text);
    }
}

#[test]
fn failed_delay_save_keeps_active_delay_and_can_be_retried() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &[]);
    let settings_path = directory.task_path().with_file_name("settings.json");
    fs::create_dir(&settings_path).unwrap();
    app.completion_delay_draft = "8".into();
    app.apply_completion_delay();
    assert!(app.completion_delay_error.is_some());
    assert_eq!(app.settings.completion_delay_secs, 5);
    fs::remove_dir(&settings_path).unwrap();
    app.apply_completion_delay();
    assert!(app.completion_delay_error.is_none());
    assert_eq!(
        TodoApp::load_from(directory.task_path())
            .unwrap()
            .settings
            .completion_delay_secs,
        8
    );
}

#[test]
fn failed_task_save_keeps_completed_rows_visible_until_retry_succeeds() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &["Do not lose this"]);
    let path = directory.task_path();
    let backup = path.with_extension("backup");
    fs::rename(&path, &backup).unwrap();
    fs::create_dir(&path).unwrap();
    let now = Instant::now();
    app.set_task_done(0, true, now);
    assert!(app.save_error.is_some());
    app.tick(now + Duration::from_secs(30));
    assert_eq!(app.tasks.len(), 1);
    fs::remove_dir(&path).unwrap();
    fs::rename(&backup, &path).unwrap();
    app.persist_tasks();
    assert!(app.save_error.is_none());
    assert!(TodoApp::load_from(path).unwrap().tasks.is_empty());
    app.tick(now + Duration::from_secs(30));
    assert!(app.tasks.is_empty());
}

#[test]
fn failed_undo_save_keeps_restored_task_available_for_retry() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &["Keep me"]);
    let now = Instant::now();
    app.set_task_done(0, true, now);
    let path = directory.task_path();
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    app.set_task_done(0, false, now + Duration::from_secs(1));
    assert!(app.save_error.is_some());
    assert!(!app.tasks[0].done);
    app.tick(now + Duration::from_secs(30));
    assert_eq!(app.tasks.len(), 1);
    fs::remove_dir(&path).unwrap();
    app.persist_tasks();
    assert!(app.save_error.is_none());
    assert_eq!(TodoApp::load_from(path).unwrap().tasks[0].title, "Keep me");
}

#[test]
fn legacy_completed_tasks_are_removed_on_load_and_not_written_back() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        r#"[{"title":"Old completed","done":true},{"title":"Keep","done":false}]"#,
    )
    .unwrap();
    let app = TodoApp::load_from(path.clone()).unwrap();
    assert!(app.save_error.is_none());
    assert_eq!(app.tasks.len(), 1);
    assert_eq!(app.tasks[0].title, "Keep");
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(saved, serde_json::json!([{"title":"Keep","done":false}]));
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
    app.completion_delay_draft = "9".into();
    app.apply_completion_delay();
    app.shortcut_result(" Ctrl+Alt+T ", Ok(()));
    assert!(app.shortcut_error.is_none());
    assert_eq!(fs::read(&path).unwrap(), task_bytes);

    let app = TodoApp::load_from(path.clone()).unwrap();
    assert_eq!(app.shortcut(), "Ctrl+Alt+T");
    assert_eq!(app.shortcut_draft, "Ctrl+Alt+T");
    assert_eq!(app.settings.completion_delay_secs, 9);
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
