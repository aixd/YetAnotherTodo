use super::{Language, Phase, Text, TodoApp, WindowAction, task_row::SHATTER};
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

// ImGui only permits one active context per process.
static IMGUI_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn imgui_renders_empty_populated_and_error_states_without_a_desktop() {
    let _guard = IMGUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
    // task creation to double Enter or the arrow. No OS registration is needed.
    crate::glass::style(&mut context);
    context.io_mut().display_size = [1280.0, 76.0];
    app.draft = "Existing draft".into();
    app.set_quick(true);
    for _ in 0..3 {
        app.draw_quick(context.frame());
        context.render();
    }
    assert!(!app.focus_new_task, "new-task input never became active");
    assert_eq!(app.draft, "Existing draft");
    context.io_mut().add_input_character('x');
    app.draw_quick(context.frame());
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
    app.draw_quick(ui);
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
        app.draw_quick(context.frame());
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

    assert_eq!(app.take_window_action(), Some(WindowAction::Added));
    app.set_quick(false);
    app.draft = "带到快捷输入".to_owned();
    app.set_quick(true);
    draw_frames(&mut app, &mut context, 3);
    assert!(!app.focus_new_task);
    press_key(&mut app, &mut context, imgui::Key::End);
    type_text(&mut app, &mut context, "框");
    app.set_quick(false);
    draw_frames(&mut app, &mut context, 2);
    assert_eq!(app.draft, "带到快捷输入框");
    app.set_quick(true);
    draw_frames(&mut app, &mut context, 3);
    press_key(&mut app, &mut context, imgui::Key::End);
    press_key(&mut app, &mut context, imgui::Key::Enter);
    assert!(app.take_window_action().is_none());
    press_key(&mut app, &mut context, imgui::Key::Enter);
    assert_eq!(app.take_window_action(), Some(super::WindowAction::Added));
    app.set_quick(false);
    assert_eq!(
        TodoApp::load_from(directory.task_path())
            .unwrap()
            .tasks
            .last()
            .unwrap()
            .title,
        "带到快捷输入框"
    );
    context.io_mut().display_size = [22.0, 84.0];
    app.draw_handle(context.frame(), 1.0);
    assert!(context.render().total_vtx_count > 0);
    context.io_mut().display_size = [380.0, 436.0];
    app.draw_panel(context.frame());
    assert!(context.render().total_vtx_count > 0);
}

const LIST: [f32; 2] = [540.0, 560.0];
const PANEL: [f32; 2] = [380.0, 436.0];

fn with_ui(test: impl FnOnce(&mut imgui::Context)) {
    let _guard = IMGUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut context = imgui::Context::create();
    context.set_ini_filename(None);
    context.io_mut().display_size = LIST;
    crate::glass::style(&mut context);
    crate::fonts::configure(&mut context, 1.0);
    context.fonts().build_alpha8_texture();
    test(&mut context);
}

// Drive real controls and sample both mouse down (drag) and release (click).
fn click(
    context: &mut imgui::Context,
    app: &mut TodoApp,
    draw: fn(&mut TodoApp, &imgui::Ui),
    size: [f32; 2],
    pos: [f32; 2],
) -> [Option<WindowAction>; 2] {
    context.io_mut().display_size = size;
    context.io_mut().add_mouse_pos_event(pos);
    for _ in 0..3 {
        draw(app, context.frame());
        context.render();
    }
    [true, false].map(|down| {
        context
            .io_mut()
            .add_mouse_button_event(imgui::MouseButton::Left, down);
        draw(app, context.frame());
        context.render();
        app.take_window_action()
    })
}

#[test]
fn toolbar_buttons_activate_on_release_and_removed_controls_allow_dragging() {
    use WindowAction::*;
    with_ui(|context| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["First task"]);
        let mut list_click = |x, y| click(context, &mut app, TodoApp::draw, LIST, [x, y]);
        assert_eq!(list_click(39.0, 37.0), [None, Some(Minimize)]);
        assert_eq!(list_click(83.0, 37.0), [None, Some(Close)]);
        assert_eq!(list_click(127.0, 37.0), [None, Some(Settings)]);
        for (x, y) in [(465.0, 37.0), (125.0, 140.0), (400.0, 480.0), (87.0, 91.0)] {
            assert_eq!(list_click(x, y), [Some(Drag), None]);
        }
        assert_eq!(list_click(38.0, 91.0), [None, None]);
        assert!(app.tasks[0].done);
        assert_eq!(
            click(context, &mut app, TodoApp::draw_panel, PANEL, [325.0, 37.0]),
            [None, Some(Undock)]
        );
    });
}

#[test]
fn hovering_toolbar_and_checkboxes_uses_a_hand_without_a_tooltip_window() {
    with_ui(|context| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["First task"]);
        draw_frames(&mut app, context, 3);
        let mut hover = |pos| {
            context.io_mut().add_mouse_pos_event(pos);
            draw_frames(&mut app, context, 4);
            let ui = context.frame();
            app.draw(ui);
            let cursor = ui.mouse_cursor();
            (cursor, context.render().draw_lists_count())
        };
        let (cursor, lists) = hover([360.0, 37.0]);
        assert_eq!(cursor, Some(imgui::MouseCursor::Arrow));
        for pos in [
            [39.0, 37.0],
            [83.0, 37.0],
            [127.0, 37.0],
            [171.0, 37.0],
            [38.0, 91.0],
        ] {
            assert_eq!(hover(pos), (Some(imgui::MouseCursor::Hand), lists));
        }
    });
}

#[test]
fn settings_replaces_both_list_layouts_and_keeps_actions_above_the_bottom_edge() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["First task"]);
        for size in [LIST, PANEL, [360.0, 360.0]] {
            let draw = if size == PANEL {
                TodoApp::draw_panel
            } else {
                TodoApp::draw
            };
            ctx.io_mut().display_size = size;
            app.set_settings_open(true);
            draw_frames(&mut app, ctx, 16);
            assert_eq!(click(ctx, &mut app, draw, size, [38.0, 91.0]), [None, None]);
            assert!(!app.tasks[0].done);
            for (x, action) in [
                (39.0, WindowAction::Minimize),
                (83.0, WindowAction::Close),
                (127.0, WindowAction::CancelSettings),
                (171.0, WindowAction::SetPinned(!app.pinned())),
            ] {
                assert_eq!(
                    click(ctx, &mut app, draw, size, [x, 37.0]),
                    [None, Some(action)]
                );
            }
            if size == PANEL {
                assert_eq!(
                    click(ctx, &mut app, draw, size, [325.0, 37.0]),
                    [None, Some(WindowAction::Undock)]
                );
            }
            // Force extra error text above the footer at the smallest size.
            app.settings_error = Some(Text::ShortcutRollbackFailed);
            let y = size[1] - 42.0;
            assert_eq!(
                click(ctx, &mut app, draw, size, [size[0] * 0.75, y]),
                [None, Some(WindowAction::SaveSettings)]
            );
            assert_eq!(
                click(ctx, &mut app, draw, size, [size[0] * 0.25, y]),
                [None, Some(WindowAction::CancelSettings)]
            );
            app.set_settings_open(false);
            draw_frames(&mut app, ctx, 16);
        }
        click(ctx, &mut app, TodoApp::draw, LIST, [38.0, 91.0]);
        assert!(app.tasks[0].done);
    });
}

#[test]
fn pin_defaults_on_and_toggles_across_main_and_docked_layouts() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &[]);
        assert!(app.pinned());
        let pos = [171.0, 37.0];
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw, LIST, pos),
            [None, Some(WindowAction::SetPinned(false))]
        );
        assert!(!app.pinned());
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw_panel, PANEL, pos),
            [None, Some(WindowAction::SetPinned(true))]
        );
        assert!(app.pinned());
    });
}

#[test]
fn settings_body_fades_in_both_directions_and_locks_tasks_until_complete() {
    let dir = TestDirectory::new();
    let mut app = app_with_tasks(&dir, &[]);
    assert_eq!(app.advance_settings(0.0), (false, 1.0));
    app.set_settings_open(true);
    assert_eq!(app.advance_settings(0.055), (false, 0.5));
    assert_eq!(app.advance_settings(0.055), (true, 0.0));
    assert_eq!(app.advance_settings(0.055), (true, 0.5));
    assert_eq!(app.advance_settings(0.055), (true, 1.0));
    app.set_settings_open(false);
    assert_eq!(app.advance_settings(0.055), (true, 0.5));
    assert!(app.settings_active());
    assert_eq!(app.advance_settings(0.055), (true, 0.0));
    assert_eq!(app.advance_settings(0.055), (false, 0.5));
    assert_eq!(app.advance_settings(1.0), (false, 1.0));
    assert!(!app.settings_active());
}

#[test]
fn local_new_task_shortcut_requires_control_and_waits_for_the_list() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &[]);
        press_key(&mut app, ctx, imgui::Key::N);
        assert!(app.take_window_action().is_none());
        ctx.io_mut().add_key_event(imgui::Key::ModCtrl, true);
        for extra in [
            imgui::Key::ModAlt,
            imgui::Key::ModShift,
            imgui::Key::ModSuper,
        ] {
            ctx.io_mut().add_key_event(extra, true);
            press_key(&mut app, ctx, imgui::Key::N);
            assert!(app.take_window_action().is_none());
            ctx.io_mut().add_key_event(extra, false);
        }
        app.set_settings_open(true);
        press_key(&mut app, ctx, imgui::Key::N);
        assert!(app.take_window_action().is_none());
        app.set_settings_open(false);
        draw_frames(&mut app, ctx, 16);
        press_key(&mut app, ctx, imgui::Key::N);
        assert_eq!(app.take_window_action(), Some(WindowAction::QuickAdd));
    });
}

#[test]
fn checkbox_stays_centered_on_multiline_content_during_the_fill() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["第一行\n第二行\n第三行", "Next"]);
        // The row starts at y=74. The checkbox should miss the top of the
        // first line and extend into the third, including during undo.
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw, LIST, [38.0, 79.0]),
            [Some(WindowAction::Drag), None]
        );
        assert!(!app.tasks[0].done);
        click(ctx, &mut app, TodoApp::draw, LIST, [38.0, 115.0]);
        assert!(app.tasks[0].done);
        click(ctx, &mut app, TodoApp::draw, LIST, [38.0, 130.0]);
        assert!(app.tasks[0].done, "completion added an extra status line");
        click(ctx, &mut app, TodoApp::draw, LIST, [38.0, 115.0]);
        assert!(!app.tasks[0].done);
        click(ctx, &mut app, TodoApp::draw, LIST, [38.0, 157.0]);
        assert!(app.tasks[1].done);
    });
}

#[derive(Clone, Default)]
struct TestClipboard(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

impl imgui::ClipboardBackend for TestClipboard {
    fn get(&mut self) -> Option<String> {
        self.0.borrow().last().cloned()
    }

    fn set(&mut self, text: &str) {
        self.0.borrow_mut().push(text.to_owned());
    }
}

#[test]
fn double_click_copies_the_whole_multiline_task_in_both_layouts() {
    with_ui(|ctx| {
        let clipboard = TestClipboard::default();
        ctx.set_clipboard_backend(clipboard.clone());
        let dir = TestDirectory::new();
        let title = "学习 Rust\n\nRead chapter 2";
        let mut app = app_with_tasks(&dir, &[title, "Second"]);
        for compact in [false, true] {
            let (draw, size): (fn(&mut TodoApp, &imgui::Ui), _) = if compact {
                app.set_task_done(0, true, Instant::now());
                (TodoApp::draw_panel, PANEL)
            } else {
                (TodoApp::draw, LIST)
            };
            let saved = fs::read(dir.task_path()).unwrap();
            let pos = [96.0, if compact { 126.0 } else { 88.0 }];
            assert_eq!(
                click(ctx, &mut app, draw, size, pos),
                [Some(WindowAction::Drag), None]
            );
            assert_eq!(clipboard.0.borrow().len(), usize::from(compact));
            assert_eq!(click(ctx, &mut app, draw, size, pos), [None, None]);
            assert_eq!(clipboard.0.borrow().last().unwrap(), title);
            assert_eq!(app.tasks[0].done, compact);
            assert_eq!(fs::read(dir.task_path()).unwrap(), saved);
        }
        assert_eq!(*clipboard.0.borrow(), [title, title]);
    });
}

#[test]
fn double_click_does_not_copy_checkboxes_or_a_row_that_moved_between_presses() {
    with_ui(|ctx| {
        let clipboard = TestClipboard::default();
        ctx.set_clipboard_backend(clipboard.clone());
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["First", "Second"]);
        for done in [true, false] {
            click(ctx, &mut app, TodoApp::draw, LIST, [39.0, 93.0]);
            assert_eq!(app.tasks[0].done, done);
        }
        click(ctx, &mut app, TodoApp::draw, LIST, [85.0, 93.0]);
        app.tasks.remove(0);
        click(ctx, &mut app, TodoApp::draw, LIST, [85.0, 93.0]);
        click(ctx, &mut app, TodoApp::draw, LIST, [120.0, 93.0]);
        app.cancel_task_press();
        click(ctx, &mut app, TodoApp::draw, LIST, [120.0, 93.0]);
        assert!(clipboard.0.borrow().is_empty());
    });
}

#[test]
fn row_dividers_fill_and_shatter_follow_the_rendered_bounds() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["中文\nSecond line"]);
        app.set_task_done(0, true, Instant::now());
        let mut row = |phase, divider| {
            let ui = ctx.frame();
            let mut height = 0.0;
            let mut halfway = 0.0;
            ui.window("##row-test")
                .size(PANEL, imgui::Condition::Always)
                .position([0.0, 0.0], imgui::Condition::Always)
                .no_decoration()
                .build(|| {
                    let [x, y] = ui.cursor_screen_pos();
                    halfway = x + ui.content_region_avail()[0] * 0.5;
                    app.tasks[0].draw_row(ui, phase, divider);
                    height = ui.cursor_screen_pos()[1] - y;
                });
            let data = ctx.render();
            if data.draw_lists_count() == 0 {
                return (height, data.total_vtx_count, false);
            }
            let clipped_at_half = data.draw_lists().flat_map(|l| l.commands()).any(|cmd| {
                matches!(cmd, imgui::DrawCmd::Elements { cmd_params, .. }
                    if (cmd_params.clip_rect[2] - halfway).abs() < 0.1)
            });
            (height, data.total_vtx_count, clipped_at_half)
        };
        let (height, plain, _) = row(Phase::Idle, false);
        let (_, separated, _) = row(Phase::Idle, true);
        assert!(separated > plain);
        let (checked, filled, clipped) = row(Phase::Filling(0.5), true);
        assert_eq!(checked, height);
        assert!(clipped && filled > separated);
        let (early, shards, _) = row(Phase::Breaking(0.2), true);
        assert_eq!(early, height);
        assert!(shards > filled);
        let (late, _, _) = row(Phase::Breaking(0.8), true);
        assert!(late > 0.0 && late < height);
        assert_eq!(row(Phase::Gone, true), (0.0, 0, false));
    });
}

#[test]
fn breaking_rows_ignore_checkbox_clicks_but_save_errors_keep_undo_available() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["First", "Keep this"]);
        let start = Instant::now();
        app.set_task_done(0, true, start);
        let now = start + Duration::from_millis(5050);
        // Use a fixed time across mouse-down and mouse-up frames.
        ctx.io_mut().add_mouse_pos_event([40.0, 40.0]);
        for down in [false, false, true, false] {
            ctx.io_mut()
                .add_mouse_button_event(imgui::MouseButton::Left, down);
            let ui = ctx.frame();
            ui.window("##tasks-test")
                .size(LIST, imgui::Condition::Always)
                .position([0.0, 0.0], imgui::Condition::Always)
                .no_decoration()
                .build(|| {
                    app.draw_list(ui, now);
                });
            ctx.render();
        }
        assert!(app.tasks[0].done);
        app.save_error = Some("Disk unavailable".into());
        app.tick(now + SHATTER);
        assert_eq!(app.tasks.len(), 2);
        app.set_task_done(0, false, now + SHATTER);
        assert_eq!(app.tasks[0].phase(now + SHATTER), Phase::Idle);
        assert_eq!(TodoApp::load_from(dir.task_path()).unwrap().tasks.len(), 2);
    });
}

#[test]
fn checkbox_hit_area_follows_automatic_wrapping_in_the_floating_list() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let title = "长任务".repeat(24);
        let mut app = app_with_tasks(&dir, &[&title]);
        let ui = ctx.frame();
        let width = PANEL[0]
            - 2.0 * ui.clone_style().window_padding[0]
            - ui.frame_height()
            - ui.clone_style().item_spacing[0];
        let height = ui.calc_text_size_with_opts(&title, false, width)[1];
        assert!(height > ui.frame_height() * 2.0);
        ctx.render();
        click(ctx, &mut app, TodoApp::draw_panel, PANEL, [38.0, 90.0]);
        assert!(!app.tasks[0].done);
        click(
            ctx,
            &mut app,
            TodoApp::draw_panel,
            PANEL,
            [38.0, 74.0 + height * 0.5],
        );
        assert!(app.tasks[0].done);
    });
}

#[test]
fn arrow_submits_multiline_text_at_the_right_edge_of_the_wider_editor() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &[]);
        app.set_quick(true);
        app.draft = "用箭头提交\n第二行".into();
        let size = [1280.0, 76.0];
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw_quick, size, [1244.0, 38.0]),
            [None, Some(WindowAction::Added)]
        );
        assert_eq!(app.tasks[0].title, "用箭头提交\n第二行");
        assert!(app.draft.is_empty());
    });
}

#[test]
fn settings_language_is_previewed_then_cancelled_or_saved() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &[]);
        let file = dir.task_path().with_file_name("settings.json");
        for save in [false, true] {
            app.set_settings_open(true);
            draw_frames(&mut app, ctx, 16);
            assert_eq!(app.language_draft, Language::Chinese);
            click(ctx, &mut app, TodoApp::draw, LIST, [210.0, 90.0]);
            assert_eq!(app.language_draft, Language::English);
            assert_eq!(app.language(), Language::Chinese);
            assert!(!file.exists());
            if save {
                app.save_settings(|_| panic!("unchanged shortcut"));
                assert_eq!(
                    TodoApp::load_from(dir.task_path()).unwrap().language(),
                    Language::English
                );
            } else {
                app.set_settings_open(false);
                assert!(!file.exists());
            }
            draw_frames(&mut app, ctx, 16);
        }
    });
}

fn draw_frames(app: &mut TodoApp, context: &mut imgui::Context, count: usize) {
    for _ in 0..count {
        if app.quick_open() {
            app.draw_quick(context.frame());
        } else {
            app.draw(context.frame());
        }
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
fn checking_removes_from_json_immediately_then_fills_and_shatters() {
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
    let full = now + Duration::from_secs(5);
    assert_eq!(app.tasks[0].phase(now), Phase::Filling(0.0));
    assert_eq!(
        app.tasks[0].phase(now + Duration::from_millis(2500)),
        Phase::Filling(0.5)
    );
    assert_eq!(app.tasks[0].phase(full), Phase::Breaking(0.0));
    assert_eq!(app.tasks[0].phase(full + SHATTER / 2), Phase::Breaking(0.5));
    app.tick(full + SHATTER - Duration::from_millis(1));
    assert_eq!(app.tasks.len(), 2);
    app.tick(full + SHATTER);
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
    app.tick(now + Duration::from_secs(9) + SHATTER);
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
    app.tick(now + Duration::from_secs(5) + SHATTER);
    assert_eq!(app.tasks.len(), 2);
    assert_eq!(app.tasks[0].title, "Second");
    app.tick(now + Duration::from_secs(7) + SHATTER);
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
    app.save_settings(|_| Ok(()));
    assert!(app.settings_error.is_none());
    assert_eq!(app.settings.completion_delay_secs, 12);
    assert_eq!(app.completion_delay_draft, "12");
    assert_eq!(app.shortcut(), "Ctrl+Alt+T");
    app.set_task_done(1, true, now);
    app.tick(now + Duration::from_secs(5) + SHATTER);
    assert_eq!(app.tasks.len(), 1);
    assert_eq!(app.tasks[0].title, "New countdown");
    app.tick(now + Duration::from_secs(12) + SHATTER);
    assert!(app.tasks.is_empty());
    let loaded = TodoApp::load_from(directory.task_path()).unwrap();
    assert_eq!(loaded.settings.completion_delay_secs, 12);
    assert_eq!(loaded.shortcut(), "Ctrl+Alt+T");
}

#[test]
fn invalid_delay_edits_preserve_the_previous_setting_and_file() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &[]);
    app.save_settings(|_| Ok(()));
    let settings_path = directory.task_path().with_file_name("settings.json");
    let before = fs::read(&settings_path).unwrap();
    for text in ["", "0", "-1", "1.5", "five", "4294967296"] {
        app.completion_delay_draft = text.into();
        app.save_settings(|_| Ok(()));
        assert!(app.settings_error.is_some(), "accepted {text:?}");
        assert_eq!(app.settings.completion_delay_secs, 5);
        assert_eq!(fs::read(&settings_path).unwrap(), before);
    }
    app.completion_delay_draft = "1".into();
    app.save_settings(|_| Ok(()));
    assert!(app.settings_error.is_none());
    assert_eq!(app.settings.completion_delay_secs, 1);
}

#[test]
fn invalid_saved_delay_is_reported_without_overwriting_settings() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &[]);
    app.save_settings(|_| Ok(()));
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
    app.save_settings(|_| Ok(()));
    assert!(app.settings_error.is_some());
    assert_eq!(app.settings.completion_delay_secs, 5);
    fs::remove_dir(&settings_path).unwrap();
    app.save_settings(|_| Ok(()));
    assert!(app.settings_error.is_none());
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
    app.save_settings(|_| Ok(()));
    app.shortcut_draft = " Ctrl+Alt+T ".into();
    app.save_settings(|shortcut| {
        assert_eq!(shortcut, "Ctrl+Alt+T");
        Ok(())
    });
    assert!(app.shortcut_error.is_none());
    assert_eq!(fs::read(&path).unwrap(), task_bytes);

    let mut app = TodoApp::load_from(path.clone()).unwrap();
    assert_eq!(app.shortcut(), "Ctrl+Alt+T");
    assert_eq!(app.shortcut_draft, "Ctrl+Alt+T");
    assert_eq!(app.settings.completion_delay_secs, 9);
    assert_eq!(app.tasks[0].title, "Keep existing tasks");
    app.restore_shortcut(|text| {
        assert_eq!(text, "Ctrl+Alt+T");
        Err(Text::ShortcutInUse)
    });
    app.set_settings_open(true);
    assert_eq!(app.settings_error, Some(Text::ShortcutInUse));
}

#[test]
fn failed_shortcut_change_keeps_saved_setting_and_reports_error() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    let mut app = TodoApp::load_from(path.clone()).unwrap();
    app.shortcut_draft = "Ctrl+Alt+T".into();
    app.save_settings(|_| Ok(()));
    app.set_settings_open(true);
    app.language_draft = Language::English;
    app.completion_delay_draft = "29".into();
    app.shortcut_draft = "Ctrl+Shift+N".into();
    app.save_settings(|_| Err(Text::ShortcutInUse));
    assert_eq!(app.shortcut(), "Ctrl+Alt+T");
    assert_eq!(app.settings_error, Some(Text::ShortcutInUse));
    assert!(app.settings_active());
    assert_eq!(app.language(), Language::Chinese);
    assert_eq!(app.settings.completion_delay_secs, 5);
    assert_eq!(
        TodoApp::load_from(path.clone()).unwrap().shortcut(),
        "Ctrl+Alt+T"
    );

    app.shortcut_draft.clear();
    app.save_settings(|text| {
        assert!(text.is_empty());
        Ok(())
    });
    assert!(app.shortcut().is_empty());
    assert!(TodoApp::load_from(path).unwrap().shortcut().is_empty());
}

#[test]
fn settings_save_failure_restores_the_previous_shortcut_and_keeps_all_drafts_for_retry() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    let mut app = TodoApp::load_from(path.clone()).unwrap();
    app.shortcut_draft = "Ctrl+Alt+T".into();
    app.save_settings(|_| Ok(()));
    app.set_settings_open(true);
    app.shortcut_draft = "Ctrl+Alt+U".into();
    app.language_draft = Language::English;
    app.completion_delay_draft = "10".into();
    let temp = path.with_file_name("settings.json.tmp");
    fs::create_dir(&temp).unwrap();
    let mut bindings = Vec::new();
    app.save_settings(|text| {
        bindings.push(text.to_owned());
        Ok(())
    });
    assert_eq!(bindings, ["Ctrl+Alt+U", "Ctrl+Alt+T"]);
    assert_eq!(app.settings_error, Some(Text::SettingsSaveFailed));
    assert!(app.settings_active());
    assert_eq!(app.shortcut(), "Ctrl+Alt+T");
    assert_eq!(app.language(), Language::Chinese);
    assert_eq!(app.settings.completion_delay_secs, 5);
    fs::remove_dir(temp).unwrap();
    app.save_settings(|text| {
        assert_eq!(text, "Ctrl+Alt+U");
        Ok(())
    });
    assert!(app.settings_error.is_none());
    assert!(!app.settings_open);
    let saved = TodoApp::load_from(path).unwrap();
    assert_eq!(saved.shortcut(), "Ctrl+Alt+U");
    assert_eq!(saved.language(), Language::English);
    assert_eq!(saved.settings.completion_delay_secs, 10);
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

#[test]
fn quick_add_retry_saves_once_without_duplicating_the_task() {
    let directory = TestDirectory::new();
    let path = directory.task_path();
    let mut app = TodoApp::load_from(path.clone()).unwrap();
    app.set_quick(true);
    app.submit_quick(Some("  ".into()), false);
    assert!(app.take_window_action().is_none());
    fs::write(path.parent().unwrap(), "blocked").unwrap();
    app.draft = "买牛奶".into();
    app.submit_quick(None, true);
    assert!(app.save_error.is_some() && app.retry_quick);
    assert!(app.take_window_action().is_none());
    fs::remove_file(path.parent().unwrap()).unwrap();
    app.submit_quick(None, true);
    assert_eq!(app.take_window_action(), Some(super::WindowAction::Added));
    let saved = TodoApp::load_from(path).unwrap();
    assert_eq!(saved.tasks.len(), 1);
    assert_eq!(saved.tasks[0].title, "买牛奶");
}

#[test]
fn changing_language_upgrades_old_settings_without_touching_tasks_or_preferences() {
    let dir = TestDirectory::new();
    let path = dir.task_path();
    app_with_tasks(&dir, &["中文\nEnglish"]);
    let original = fs::read(&path).unwrap();
    let settings = path.with_file_name("settings.json");
    fs::write(
        &settings,
        r#"{"add_todo_shortcut":"Ctrl+Alt+T","completion_delay_secs":13}"#,
    )
    .unwrap();
    let mut app = TodoApp::load_from(path.clone()).unwrap();
    assert_eq!(app.language(), Language::Chinese);
    assert_eq!(
        app.language().text(Text::Placeholder),
        "连续按两次回车添加任务"
    );
    app.language_draft = Language::English;
    app.save_settings(|_| Ok(()));
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    assert_eq!(saved["language"], "en");
    assert_eq!(saved["add_todo_shortcut"], "Ctrl+Alt+T");
    assert_eq!(saved["completion_delay_secs"], 13);
    app.completion_delay_draft = "8".into();
    app.save_settings(|_| Ok(()));
    app.shortcut_draft = "Ctrl+Alt+S".into();
    app.save_settings(|_| Ok(()));
    let app = TodoApp::load_from(path.clone()).unwrap();
    assert_eq!(app.language(), Language::English);
    assert_eq!(
        app.language().text(Text::Placeholder),
        "Press Enter twice to add a task"
    );
    assert_eq!(app.settings.completion_delay_secs, 8);
    assert_eq!(app.shortcut(), "Ctrl+Alt+S");
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn failed_language_save_rolls_back_and_retry_preserves_other_settings() {
    let dir = TestDirectory::new();
    let mut app = app_with_tasks(&dir, &[]);
    app.shortcut_draft = "Ctrl+Alt+T".into();
    app.save_settings(|_| Ok(()));
    let path = dir.task_path().with_file_name("settings.json");
    let old = fs::read(&path).unwrap();
    let temp = path.with_extension("json.tmp");
    fs::create_dir(&temp).unwrap();
    app.language_draft = Language::English;
    app.save_settings(|_| Ok(()));
    assert_eq!(app.language(), Language::Chinese);
    assert_eq!(app.settings_error, Some(Text::SettingsSaveFailed));
    assert_eq!(fs::read(&path).unwrap(), old);
    fs::remove_dir(temp).unwrap();
    app.language_draft = Language::English;
    app.save_settings(|_| Ok(()));
    assert!(app.settings_error.is_none());
    let loaded = TodoApp::load_from(dir.task_path()).unwrap();
    assert_eq!(loaded.language(), Language::English);
    assert_eq!(loaded.shortcut(), "Ctrl+Alt+T");
}

#[test]
fn language_switch_translates_active_errors_without_restarting_the_fill() {
    let dir = TestDirectory::new();
    let mut app = app_with_tasks(&dir, &["买牛奶"]);
    let now = Instant::now();
    app.set_task_done(0, true, now);
    app.completion_delay_draft = "0".into();
    app.save_settings(|_| Ok(()));
    assert_eq!(
        app.language_draft.text(app.settings_error.unwrap()),
        "请输入大于零的整数秒数。"
    );
    assert_eq!(
        app.tasks[0].phase(now + Duration::from_secs(1)),
        Phase::Filling(0.2)
    );
    app.language_draft = Language::English;
    app.save_settings(|_| Ok(()));
    assert_eq!(
        app.language_draft.text(app.settings_error.unwrap()),
        "Enter a positive whole number of seconds."
    );
    app.completion_delay_draft = "7".into();
    app.save_settings(|_| Ok(()));
    assert_eq!(
        app.tasks[0].phase(now + Duration::from_secs(1)),
        Phase::Filling(0.2)
    );
    assert_eq!(app.tasks[0].title, "买牛奶");
}

#[test]
fn settings_dismisses_quick_entry_and_blocks_reopening_without_losing_the_draft() {
    let dir = TestDirectory::new();
    let mut app = app_with_tasks(&dir, &[]);
    app.set_quick(true);
    app.draft = "留在草稿里\n第二行".into();
    app.set_settings_open(true);
    assert!(!app.quick_open());
    app.set_quick(true);
    assert!(!app.quick_open());
    assert!(!app.focus_new_task);
    app.set_settings_open(false);
    app.set_quick(true);
    assert!(app.quick_open() && app.focus_new_task);
    assert_eq!(app.draft, "留在草稿里\n第二行");
    assert!(app.tasks.is_empty());
}

#[test]
fn toolbar_stays_clickable_during_the_fade_but_tasks_do_not() {
    with_ui(|ctx| {
        let directory = TestDirectory::new();
        let mut app = app_with_tasks(&directory, &["Untouched"]);
        draw_frames(&mut app, ctx, 3);
        app.set_settings_open(true);
        ctx.io_mut().delta_time = 0.004;
        click(ctx, &mut app, TodoApp::draw, LIST, [38.0, 91.0]);
        assert!(!app.tasks[0].done);
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw, LIST, [171.0, 37.0]),
            [None, Some(WindowAction::SetPinned(false))]
        );
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw, LIST, [370.0, 37.0]),
            [Some(WindowAction::Drag), None]
        );
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw, LIST, [127.0, 37.0]),
            [None, Some(WindowAction::CancelSettings)]
        );
        assert!(app.settings_progress > 0.0 && app.settings_progress < 0.5);
    });
}

#[test]
fn cancelling_settings_restores_all_fields_without_writing() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &[]);
    app.shortcut_draft = "Ctrl+Alt+T".into();
    app.save_settings(|_| Ok(()));
    let path = directory.task_path().with_file_name("settings.json");
    let old = fs::read(&path).unwrap();
    app.set_settings_open(true);
    app.shortcut_draft = "Ctrl+Alt+U".into();
    app.completion_delay_draft = "18".into();
    app.language_draft = Language::English;
    app.set_settings_open(false);
    app.set_settings_open(true);
    assert_eq!(app.shortcut_draft, "Ctrl+Alt+T");
    assert_eq!(app.completion_delay_draft, "5");
    assert_eq!(app.language_draft, Language::Chinese);
    assert_eq!(fs::read(path).unwrap(), old);
}

#[test]
fn invalid_delay_rejects_the_whole_form_before_changing_shortcut() {
    let directory = TestDirectory::new();
    let mut app = app_with_tasks(&directory, &[]);
    app.set_settings_open(true);
    app.shortcut_draft = "Ctrl+Alt+T".into();
    app.completion_delay_draft = "-1".into();
    app.language_draft = Language::English;
    app.save_settings(|_| panic!("invalid form changed the active shortcut"));
    assert_eq!(app.settings_error, Some(Text::InvalidDelay));
    assert!(app.settings_active());
    assert_eq!(app.language(), Language::Chinese);
    assert!(
        !directory
            .task_path()
            .with_file_name("settings.json")
            .exists()
    );
}
