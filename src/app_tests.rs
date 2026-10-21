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
    context.fonts().build_rgba32_texture();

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
}
