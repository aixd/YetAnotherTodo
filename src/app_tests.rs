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
    app.tasks[0].done = true;
    app.persist_tasks(Instant::now());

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
    // task creation to double Enter or the arrow. No OS registration is needed.
    crate::glass::style(&mut context);
    context.io_mut().display_size = [960.0, 76.0];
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
    context.io_mut().display_size = LIST;
    app.draw_panel(context.frame());
    assert!(context.render().total_vtx_count > 0);
}

const LIST: [f32; 2] = [540.0, 560.0];
// Exercise a user-resized list as well as the default size when docked.
const PANEL: [f32; 2] = [380.0, 436.0];

fn with_ui(test: impl FnOnce(&mut imgui::Context)) {
    with_ui_scale(1.0, test);
}

fn with_ui_scale(raster_scale: f32, test: impl FnOnce(&mut imgui::Context)) {
    let _guard = IMGUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut context = imgui::Context::create();
    context.set_ini_filename(None);
    context.io_mut().display_size = LIST;
    crate::glass::style(&mut context);
    crate::fonts::configure(&mut context, raster_scale);
    context.fonts().build_alpha8_texture();
    context.fonts().clear_tex_data();
    test(&mut context);
}

fn clip_rects(frame: &imgui::DrawData) -> impl Iterator<Item = [f32; 4]> {
    frame
        .draw_lists()
        .flat_map(|list| list.commands())
        .filter_map(|cmd| match cmd {
            imgui::DrawCmd::Elements { cmd_params, .. } => Some(cmd_params.clip_rect),
            _ => None,
        })
}

// Drive real controls and sample both mouse down (drag) and release (click).
fn click<T>(
    context: &mut imgui::Context,
    app: &mut TodoApp,
    draw: fn(&mut TodoApp, &imgui::Ui) -> T,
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
        assert_eq!(list_click(38.0, 91.0), [Some(Drag), None]);
        assert!(!app.tasks[0].done);
        assert_eq!(
            click(context, &mut app, TodoApp::draw_panel, PANEL, [325.0, 37.0]),
            [Some(Drag), None]
        );
    });
}

#[test]
fn hovering_toolbar_and_task_rows_uses_a_hand_without_a_tooltip_window() {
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
        for (size, docked) in [
            (LIST, false),
            (LIST, true),
            (PANEL, true),
            ([360.0, 360.0], false),
        ] {
            let draw = if docked {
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
            ] {
                assert_eq!(
                    click(ctx, &mut app, draw, size, [x, 37.0]),
                    [None, Some(action)]
                );
            }
            let enabled = app.docking_enabled();
            assert_eq!(
                click(ctx, &mut app, draw, size, [171.0, 37.0]),
                [None, None]
            );
            assert_ne!(app.docking_enabled(), enabled);
            if docked {
                assert_eq!(
                    click(ctx, &mut app, draw, size, [size[0] - 55.0, 37.0]),
                    [Some(WindowAction::Drag), None]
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
        assert!(!app.tasks[0].done);
    });
}

#[test]
fn magnet_defaults_on_and_toggles_across_main_and_docked_layouts() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &[]);
        assert!(app.docking_enabled());
        let pos = [171.0, 37.0];
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw_panel, PANEL, pos),
            [None, None]
        );
        assert!(!app.docking_enabled());
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw, LIST, [260.0, 120.0]),
            [Some(WindowAction::Drag), None]
        );
        assert_eq!(click(ctx, &mut app, TodoApp::draw, LIST, pos), [None, None]);
        assert!(app.docking_enabled());
        assert!(!dir.task_path().with_file_name("settings.json").exists());
    });
}

#[test]
fn resize_arc_owns_the_corner_in_the_list_and_settings_at_each_window_size() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["Keep me"]);
        for settings in [false, true] {
            app.set_settings_open(settings);
            draw_frames(&mut app, ctx, 16);
            for size in [LIST, [360.0, 360.0], [690.0, 710.0]] {
                let [w, h] = size;
                let point = [w - 12.0, h - 12.0];
                assert_eq!(
                    click(ctx, &mut app, TodoApp::draw, size, point),
                    [Some(WindowAction::Resize), None]
                );
                let ui = ctx.frame();
                app.draw(ui);
                assert_eq!(ui.mouse_cursor(), Some(imgui::MouseCursor::ResizeNWSE));
                ctx.render();
                assert!(app.hold.is_none());
                let outside = click(ctx, &mut app, TodoApp::draw, size, [w - 42.0, h - 42.0]);
                if settings {
                    assert_eq!(outside, [None, Some(WindowAction::SaveSettings)]);
                } else {
                    assert_eq!(outside, [Some(WindowAction::Drag), None]);
                }
            }
        }
        assert!(!app.tasks[0].done);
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

// Advance the real list without sleeping. The first row starts at y=74.
fn pointer_frame(
    ctx: &mut imgui::Context,
    app: &mut TodoApp,
    now: Instant,
    compact: bool,
) -> Option<WindowAction> {
    app.list_window(ctx.frame(), compact, now);
    ctx.render();
    app.take_window_action()
}

fn begin_hold(
    ctx: &mut imgui::Context,
    app: &mut TodoApp,
    now: Instant,
    compact: bool,
    pos: [f32; 2],
) {
    ctx.io_mut().display_size = if compact { PANEL } else { LIST };
    ctx.io_mut().add_mouse_pos_event(pos);
    for _ in 0..3 {
        pointer_frame(ctx, app, now, compact);
    }
    ctx.io_mut()
        .add_mouse_button_event(imgui::MouseButton::Left, true);
    assert_eq!(
        pointer_frame(ctx, app, now, compact),
        Some(WindowAction::Drag)
    );
    assert!(app.hold.is_some());
}

#[test]
fn hold_deletes_only_at_1000_ms_then_shatters_once_and_keeps_the_next_row() {
    with_ui(|ctx| {
        for compact in [false, true] {
            let dir = TestDirectory::new();
            let mut app = app_with_tasks(&dir, &["第一行\n第二行\n第三行", "Keep this"]);
            let start = Instant::now();
            let full = start + Duration::from_millis(1000);
            let saved = fs::read(dir.task_path()).unwrap();
            let keep_id = app.tasks[1].id;
            begin_hold(
                ctx,
                &mut app,
                start,
                compact,
                [38.0, if compact { 130.0 } else { 90.0 }],
            );
            pointer_frame(ctx, &mut app, full - Duration::from_millis(1), compact);
            assert!(!app.tasks[0].done);
            assert_eq!(fs::read(dir.task_path()).unwrap(), saved);
            pointer_frame(ctx, &mut app, full, compact);
            assert!(app.hold.is_none());
            assert_eq!(app.tasks[0].phase(full), Phase::Breaking(0.0));
            let remaining = fs::read(dir.task_path()).unwrap();
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&remaining).unwrap(),
                serde_json::json!([{"title": "Keep this", "done": false}])
            );
            app.tick(full + SHATTER / 2);
            assert_eq!(app.tasks[0].phase(full + SHATTER / 2), Phase::Breaking(0.5));
            pointer_frame(ctx, &mut app, full + SHATTER / 2, compact);
            app.tick(full + SHATTER);
            pointer_frame(ctx, &mut app, full + Duration::from_secs(3), compact);
            assert_eq!(app.tasks.len(), 1);
            assert_eq!(app.tasks[0].id, keep_id);
            assert!(!app.tasks[0].done);
            assert_eq!(fs::read(dir.task_path()).unwrap(), remaining);
            ctx.io_mut()
                .add_mouse_button_event(imgui::MouseButton::Left, false);
            pointer_frame(ctx, &mut app, full + Duration::from_secs(4), compact);
        }
    });
}

#[test]
fn saved_hold_duration_controls_both_fill_and_deletion_in_each_list() {
    with_ui(|ctx| {
        for compact in [false, true] {
            for ms in [500, 1234, 1500, 2500] {
                let dir = TestDirectory::new();
                let mut app = app_with_tasks(&dir, &["Keep until the bar fills"]);
                app.set_settings_open(true);
                app.hold_ms_draft = ms.to_string();
                app.save_settings(|_| panic!("unchanged shortcut"));
                let mut app = TodoApp::load_from(dir.task_path()).unwrap();
                let start = Instant::now();
                let duration = Duration::from_millis(ms);
                begin_hold(ctx, &mut app, start, compact, [100.0, 90.0]);
                let middle = ctx.io().display_size[0] / 2.0;
                app.list_window(ctx.frame(), compact, start + duration / 2);
                assert!(
                    clip_rects(ctx.render()).any(|rect| (rect[2] - middle).abs() < 0.1),
                    "missing halfway fill for {ms} ms"
                );
                let end = start + duration;
                pointer_frame(ctx, &mut app, end - Duration::from_millis(1), compact);
                assert!(!app.tasks[0].done);
                pointer_frame(ctx, &mut app, end, compact);
                assert_eq!(app.tasks[0].phase(end), Phase::Breaking(0.0));
                assert!(
                    TodoApp::load_from(dir.task_path())
                        .unwrap()
                        .tasks
                        .is_empty()
                );
                ctx.io_mut()
                    .add_mouse_button_event(imgui::MouseButton::Left, false);
                pointer_frame(ctx, &mut app, end, compact);
            }
        }
    });
}

#[test]
fn releasing_early_cancels_and_a_fresh_hold_restarts_at_zero() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["First", "Second"]);
        let start = Instant::now();
        let saved = fs::read(dir.task_path()).unwrap();
        begin_hold(ctx, &mut app, start, false, [100.0, 94.0]);
        ctx.io_mut()
            .add_mouse_button_event(imgui::MouseButton::Left, false);
        pointer_frame(ctx, &mut app, start + Duration::from_millis(999), false);
        assert!(app.hold.is_none());
        app.tick(start + Duration::from_secs(8));
        assert_eq!(fs::read(dir.task_path()).unwrap(), saved);
        let next = start + Duration::from_secs(10);
        begin_hold(ctx, &mut app, next, false, [40.0, 94.0]);
        pointer_frame(ctx, &mut app, next + Duration::from_millis(500), false);
        assert_eq!(app.hold.unwrap().started, next);
        assert!(!app.tasks[0].done);
    });
}

#[test]
fn dragging_even_within_one_row_and_returning_cannot_delete() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["Same", "Same"]);
        let start = Instant::now();
        begin_hold(ctx, &mut app, start, true, [90.0, 95.0]);
        for (i, pos) in [[102.0, 95.0], [102.0, 145.0], [90.0, 95.0]]
            .into_iter()
            .enumerate()
        {
            ctx.io_mut().add_mouse_pos_event(pos);
            pointer_frame(
                ctx,
                &mut app,
                start + Duration::from_secs(1 + i as u64),
                true,
            );
            assert!(app.hold.is_none());
            assert!(app.tasks.iter().all(|task| !task.done));
        }
    });
}

#[test]
fn interrupted_holds_cannot_finish_in_a_hidden_list_or_after_a_row_change() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["Same", "Same"]);
        let start = Instant::now();
        begin_hold(ctx, &mut app, start, false, [38.0, 90.0]);
        app.tasks.remove(0);
        pointer_frame(ctx, &mut app, start + Duration::from_secs(2), false);
        assert!(!app.tasks[0].done);
        assert!(app.hold.is_none());
        let interruptions: [fn(&mut TodoApp); 3] = [
            TodoApp::cancel_task_press,
            |a| a.set_quick(true),
            |a| a.set_settings_open(true),
        ];
        for cancel in interruptions {
            app.hold = Some(super::Hold {
                id: app.tasks[0].id,
                started: start,
                duration: Duration::from_millis(1000),
            });
            cancel(&mut app);
            app.tick(start + Duration::from_secs(5));
            assert!(app.hold.is_none());
            assert!(!app.tasks[0].done);
        }
    });
}

#[test]
fn double_click_copies_the_whole_task_and_never_arms_a_second_hold() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let title = "学习 Rust\n\nRead chapter 2";
        let mut app = app_with_tasks(&dir, &[title, "Second"]);
        let saved = fs::read(dir.task_path()).unwrap();
        let mut clipboard = Vec::new();
        for compact in [false, true] {
            let (draw, size): (fn(&mut TodoApp, &imgui::Ui), _) = if compact {
                (TodoApp::draw_panel, PANEL)
            } else {
                (TodoApp::draw, LIST)
            };
            let pos = [96.0, if compact { 126.0 } else { 88.0 }];
            assert_eq!(
                click(ctx, &mut app, draw, size, pos),
                [Some(WindowAction::Drag), None]
            );
            assert!(app.hold.is_none());
            ctx.io_mut()
                .add_mouse_button_event(imgui::MouseButton::Left, true);
            let now = Instant::now();
            let id = app.tasks[0].id;
            assert_eq!(
                pointer_frame(ctx, &mut app, now, compact),
                Some(WindowAction::Copy(id))
            );
            app.copy_task(id, now, |s| {
                clipboard.push(s.to_owned());
                true
            });
            assert!(app.hold.is_none());
            pointer_frame(ctx, &mut app, now + Duration::from_secs(2), compact);
            assert!(!app.tasks[0].done);
            ctx.io_mut()
                .add_mouse_button_event(imgui::MouseButton::Left, false);
            pointer_frame(ctx, &mut app, now + Duration::from_secs(3), compact);
        }
        assert_eq!(clipboard, [title, title]);
        assert_eq!(fs::read(dir.task_path()).unwrap(), saved);
    });
}

#[test]
fn only_a_successful_copy_flashes_the_target_twice() {
    let dir = TestDirectory::new();
    let mut app = app_with_tasks(&dir, &["相同", "相同"]);
    let start = Instant::now();
    let id = app.tasks[1].id;
    app.copy_task(id, start, |_| false);
    assert_eq!(app.tasks[1].phase(start), Phase::Idle);
    app.copy_task(id, start, |_| true);
    for (ms, brightness) in [(0, 0.0), (140, 1.0), (280, 0.0), (420, 1.0)] {
        let now = start + Duration::from_millis(ms);
        let Phase::Flash(level) = app.tasks[1].phase(now) else {
            panic!("missing flash")
        };
        assert!((level - brightness).abs() < 0.001);
        assert_eq!(app.tasks[0].phase(now), Phase::Idle);
    }
    assert_eq!(
        app.tasks[1].phase(start + Duration::from_millis(560)),
        Phase::Idle
    );
}

#[test]
fn double_click_requires_the_same_task_without_a_window_move() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["First", "Second"]);
        for x in [85.0, 120.0] {
            let pos = [x, 93.0];
            click(ctx, &mut app, TodoApp::draw, LIST, pos);
            if x == 85.0 {
                app.tasks.remove(0);
            } else {
                app.cancel_task_press();
            }
            assert_eq!(
                click(ctx, &mut app, TodoApp::draw, LIST, pos),
                [Some(WindowAction::Drag), None]
            );
        }
    });
}

#[test]
fn row_dividers_fill_and_shatter_follow_the_rendered_bounds() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let app = app_with_tasks(&dir, &["中文\nSecond line"]);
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
            let clipped_at_half = clip_rects(data).any(|rect| (rect[2] - halfway).abs() < 0.1);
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
fn quick_entry_enlarges_type_while_fitting_three_lines_before_the_arrow() {
    with_ui_scale(crate::fonts::quick_scale(), |ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &[]);
        let padding = ctx.style().frame_padding[1];
        for (width, height) in [(960.0, 76.0), (360.0, 76.0), (320.0, 64.0)] {
            ctx.io_mut().display_size = [width, height];
            for (lines, text) in [
                (1.0, "中文"),
                (2.0, "中文\nTask"),
                (3.0, "中文\nTask\n第三行"),
            ] {
                app.set_quick(true);
                app.draft = text.to_owned();
                draw_frames(&mut app, ctx, 3);
                let ui = ctx.frame();
                app.draw_quick(ui);
                assert_eq!(ui.text_line_height(), crate::fonts::LINE_HEIGHT);
                let [left, top, right, bottom] = clip_rects(ctx.render())
                    .find(|rect| rect[0] > 0.0)
                    .expect("missing multiline editor");
                assert_eq!((left, right), (12.0, width - 64.0));
                assert_eq!(top + bottom, height);
                let text_height = bottom - top - 2.0 * padding;
                let expected = (lines * 28.0_f32).min(height - 2.0 * padding);
                assert!((text_height - expected).abs() < lines);
                app.set_quick(false);
            }
        }
    });
}

#[test]
fn double_enter_freezes_the_last_entry_and_ignores_typing_until_reopened() {
    use crate::glass::View;
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &[]);
        ctx.io_mut().display_size = [960.0, 76.0];
        app.set_quick(true);
        draw_frames(&mut app, ctx, 3);
        type_text(&mut app, ctx, "买花");
        press_key(&mut app, ctx, imgui::Key::Enter);

        ctx.io_mut().add_key_event(imgui::Key::Enter, true);
        let submitted = app.draw_quick(ctx.frame());
        ctx.render();
        assert!(matches!(submitted, View::Quick { closing: true, .. }));
        assert_eq!(app.take_window_action(), Some(WindowAction::Added));
        assert_eq!(app.tasks[0].title, "买花");
        app.set_quick(false);
        ctx.io_mut().add_key_event(imgui::Key::Enter, false);
        ctx.io_mut().add_input_character('x');
        for _ in 0..3 {
            let closing = app.draw_quick(ctx.frame());
            assert!(matches!(closing, View::Quick { closing: true, .. }));
            assert_eq!(ctx.render().total_vtx_count, 0);
        }
        assert!(app.take_window_action().is_none());
        app.set_quick(true);
        draw_frames(&mut app, ctx, 3);
        assert!(app.draft.is_empty());
        type_text(&mut app, ctx, "读书");
        assert_eq!(app.draft, "读书");
        assert_eq!(app.tasks.len(), 1);
    });
}

#[test]
fn arrow_submits_multiline_text_at_the_right_edge_of_the_half_width_editor() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &[]);
        app.set_quick(true);
        app.draft = "用箭头提交\n第二行".into();
        let size = [960.0, 76.0];
        assert_eq!(
            click(ctx, &mut app, TodoApp::draw_quick, size, [924.0, 38.0]),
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
    app.persist_tasks(Instant::now());
    assert!(app.save_error.is_none());
    app
}

#[test]
fn one_enter_on_an_empty_editor_closes_without_saving_anything() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = TodoApp::load_from(dir.task_path()).unwrap();
        ctx.io_mut().display_size = [960.0, 76.0];
        for (key, text) in [(imgui::Key::Enter, ""), (imgui::Key::KeypadEnter, "  ")] {
            app.set_quick(true);
            draw_frames(&mut app, ctx, 3);
            type_text(&mut app, ctx, text);
            press_key(&mut app, ctx, key);
            assert_eq!(app.take_window_action(), Some(WindowAction::DismissQuick));
            app.set_quick(false);
            assert!(app.draft.is_empty() && app.tasks.is_empty());
            assert!(!dir.task_path().exists());
        }
        app.set_quick(true);
        draw_frames(&mut app, ctx, 3);
        type_text(&mut app, ctx, "中文");
        press_key(&mut app, ctx, imgui::Key::Enter);
        assert_eq!(app.draft, "中文\n");
        assert!(app.take_window_action().is_none());
        press_key(&mut app, ctx, imgui::Key::Enter);
        assert_eq!(app.take_window_action(), Some(WindowAction::Added));
        assert_eq!(app.tasks[0].title, "中文");
    });
}

#[test]
fn enter_immediately_after_opening_an_empty_editor_dismisses_it() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = TodoApp::load_from(dir.task_path()).unwrap();
        app.set_quick(true);
        press_key(&mut app, ctx, imgui::Key::Enter);
        assert_eq!(app.take_window_action(), Some(WindowAction::DismissQuick));
        assert!(!dir.task_path().exists());
    });
}

#[test]
fn text_arriving_with_enter_keeps_quick_entry_open() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = TodoApp::load_from(dir.task_path()).unwrap();
        app.set_quick(true);
        draw_frames(&mut app, ctx, 3);
        ctx.io_mut().add_input_character('茶');
        press_key(&mut app, ctx, imgui::Key::Enter);
        assert!(app.draft.contains('茶'));
        assert!(app.take_window_action().is_none());
        assert!(!dir.task_path().exists());
    });
}

#[test]
fn scrolling_cancels_a_hold_even_if_the_task_stays_under_the_mouse() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["First"]);
        let start = Instant::now();
        begin_hold(ctx, &mut app, start, false, [50.0, 90.0]);
        ctx.io_mut().add_mouse_wheel_event([0.0, 1.0]);
        pointer_frame(ctx, &mut app, start + Duration::from_secs(1), false);
        assert!(app.hold.is_none());
        pointer_frame(ctx, &mut app, start + Duration::from_secs(2), false);
        assert!(!app.tasks[0].done);
    });
}

#[test]
fn wrapped_task_can_be_held_on_its_last_line_in_the_floating_list() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &[&"长任务".repeat(24), "Second"]);
        let ui = ctx.frame();
        let wrap = PANEL[0] - 2.0 * ui.clone_style().window_padding[0] - 16.0;
        let height = ui.calc_text_size_with_opts(&app.tasks[0].title, false, wrap)[1];
        assert!(height > ui.text_line_height() * 2.0);
        ctx.render();
        let start = Instant::now();
        begin_hold(ctx, &mut app, start, true, [45.0, 74.0 + height]);
        pointer_frame(ctx, &mut app, start + Duration::from_millis(1000), true);
        assert!(app.tasks[0].done);
        assert!(!app.tasks[1].done);
    });
}

#[test]
fn a_legacy_delay_does_not_extend_the_hold_or_restart_the_shatter() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        app_with_tasks(&dir, &["First", "Second"]);
        fs::write(
            dir.task_path().with_file_name("settings.json"),
            r#"{"completion_delay_secs":60}"#,
        )
        .unwrap();
        let mut app = TodoApp::load_from(dir.task_path()).unwrap();
        let start = Instant::now();
        begin_hold(ctx, &mut app, start, false, [90.0, 90.0]);
        let full = start + Duration::from_millis(1000);
        pointer_frame(ctx, &mut app, full, false);
        app.persist_tasks(full + SHATTER / 2);
        app.tick(full + SHATTER);
        assert_eq!(app.tasks.len(), 1);
        assert_eq!(app.tasks[0].title, "Second");
    });
}

#[test]
fn modified_enter_and_failed_save_do_not_dismiss_quick_entry() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = TodoApp::load_from(dir.task_path()).unwrap();
        app.set_quick(true);
        draw_frames(&mut app, ctx, 3);
        ctx.io_mut().add_key_event(imgui::Key::ModShift, true);
        press_key(&mut app, ctx, imgui::Key::Enter);
        assert!(app.take_window_action().is_none());
        ctx.io_mut().add_key_event(imgui::Key::ModShift, false);
        app.retry_quick = true;
        draw_frames(&mut app, ctx, 3);
        press_key(&mut app, ctx, imgui::Key::Enter);
        assert!(app.take_window_action().is_none());
        assert!(app.retry_quick);
    });
}

#[test]
fn failed_deletion_stays_visible_and_only_shatters_after_a_successful_retry() {
    with_ui(|ctx| {
        let dir = TestDirectory::new();
        let mut app = app_with_tasks(&dir, &["待删除", "保留"]);
        let path = dir.task_path();
        let saved = fs::read(&path).unwrap();
        let temp = path.with_extension("json.tmp");
        fs::create_dir(&temp).unwrap();
        let start = Instant::now();
        begin_hold(ctx, &mut app, start, false, [40.0, 90.0]);
        pointer_frame(ctx, &mut app, start + Duration::from_millis(1000), false);
        assert!(app.save_error.is_some());
        let retry = start + Duration::from_secs(10);
        app.tick(retry);
        assert_eq!(app.tasks.len(), 2);
        assert_eq!(app.tasks[0].phase(retry), Phase::Idle);
        assert_eq!(fs::read(&path).unwrap(), saved);
        fs::remove_dir(&temp).unwrap();
        app.persist_tasks(retry);
        assert!(app.save_error.is_none());
        assert_eq!(app.tasks[0].phase(retry), Phase::Breaking(0.0));
        app.tick(retry + SHATTER);
        assert_eq!(app.tasks.len(), 1);
        let reloaded = TodoApp::load_from(path).unwrap();
        assert_eq!(reloaded.tasks.len(), 1);
        assert_eq!(reloaded.tasks[0].title, "保留");
    });
}

#[test]
fn hold_slider_and_number_field_edit_the_same_draft_without_enter() {
    with_ui(|ctx| {
        for (size, y) in [(LIST, 352.0), (PANEL, 312.0)] {
            let dir = TestDirectory::new();
            let mut app = app_with_tasks(&dir, &[]);
            let draw = if size == PANEL {
                TodoApp::draw_panel
            } else {
                TodoApp::draw
            };
            let frame = |ctx: &mut imgui::Context, app: &mut TodoApp| {
                draw(app, ctx.frame());
                ctx.render();
            };
            ctx.io_mut().display_size = size;
            app.set_settings_open(true);
            ctx.io_mut().add_mouse_pos_event([25.0, y]);
            for _ in 0..16 {
                frame(ctx, &mut app);
            }
            ctx.io_mut()
                .add_mouse_button_event(imgui::MouseButton::Left, true);
            frame(ctx, &mut app);
            assert_eq!(app.hold_ms_draft, "500");
            // Drag one pixel at a time across the rail and past its right end.
            let mut previous = 500;
            for x in 26..=(size[0] as u32 - 50) {
                ctx.io_mut().add_mouse_pos_event([x as f32, y]);
                frame(ctx, &mut app);
                let current = app.draft_hold_ms().unwrap();
                assert!(current == previous || current == previous + 50);
                previous = current;
            }
            assert_eq!(previous, 2500);
            ctx.io_mut()
                .add_mouse_button_event(imgui::MouseButton::Left, false);
            frame(ctx, &mut app);

            click(ctx, &mut app, draw, size, [size[0] - 80.0, y]);
            for ch in "1237".chars() {
                ctx.io_mut().add_input_character(ch);
                frame(ctx, &mut app);
            }
            assert_eq!(app.draft_hold_ms(), Ok(1237));
            assert_eq!(app.settings.hold_to_delete_ms, 1000);
            assert!(!dir.task_path().with_file_name("settings.json").exists());
            click(ctx, &mut app, draw, size, [25.0, y]);
            assert_eq!(app.draft_hold_ms(), Ok(500));
            app.save_settings(|_| panic!("unchanged shortcut"));
            assert_eq!(app.settings.hold_to_delete_ms, 500);
        }
    });
}

#[test]
fn invalid_hold_duration_blocks_settings_and_shortcut_changes_until_corrected() {
    let dir = TestDirectory::new();
    let mut app = app_with_tasks(&dir, &[]);
    app.set_settings_open(true);
    app.shortcut_draft = "Ctrl+Alt+T".into();
    for invalid in [
        "",
        "4",
        "499",
        "2501",
        "-1000",
        "1.5",
        "700ms",
        "999999999999",
    ] {
        app.hold_ms_draft = invalid.into();
        app.save_settings(|_| panic!("invalid draft must not rebind a shortcut"));
        assert_eq!(app.settings_error, Some(Text::InvalidHoldDuration));
        assert!(app.settings_open);
        assert_eq!(app.settings.hold_to_delete_ms, 1000);
        assert!(!dir.task_path().with_file_name("settings.json").exists());
    }
    app.hold_ms_draft = "875".into();
    app.save_settings(|_| Ok(()));
    assert_eq!(app.settings_error, None);
    assert_eq!(app.settings.hold_to_delete_ms, 875);
}

#[test]
fn fresh_settings_have_no_completion_delay_and_describe_the_gestures_in_both_languages() {
    let dir = TestDirectory::new();
    let mut app = app_with_tasks(&dir, &[]);
    app.save_settings(|_| Ok(()));
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.task_path().with_file_name("settings.json")).unwrap())
            .unwrap();
    assert!(saved.get("completion_delay_secs").is_none());
    assert_eq!(saved["hold_to_delete_ms"], 1000);
    assert_eq!(Language::Chinese.text(Text::HoldDuration), "长按删除");
    assert_eq!(Language::English.text(Text::HoldDuration), "Hold to delete");
    for language in [Language::Chinese, Language::English] {
        assert!(!language.text(Text::TaskGestures).contains("1.5"));
        assert!(language.text(Text::InvalidHoldDuration).contains("2500"));
    }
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
        r#"{"hold_to_delete_ms":499}"#,
        r#"{"hold_to_delete_ms":2501}"#,
        r#"{"hold_to_delete_ms":1010.5}"#,
    ] {
        fs::write(&settings_path, text).unwrap();
        assert!(TodoApp::load_from(directory.task_path()).is_err());
        assert_eq!(fs::read_to_string(&settings_path).unwrap(), text);
    }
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
    app.shortcut_draft = "Ctrl+Shift+N".into();
    app.save_settings(|_| Err(Text::ShortcutInUse));
    assert_eq!(app.shortcut(), "Ctrl+Alt+T");
    assert_eq!(app.settings_error, Some(Text::ShortcutInUse));
    assert!(app.settings_active());
    assert_eq!(app.language(), Language::Chinese);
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
    app.hold_ms_draft = "1925".into();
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
    assert_eq!(app.settings.hold_to_delete_ms, 1000);
    assert_eq!(app.hold_ms_draft, "1925");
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
    assert_eq!(saved.settings.hold_to_delete_ms, 1925);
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
    app.submit_quick(Some(super::EditorAction::Submit("  ".into())), false);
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
    assert_eq!(saved["hold_to_delete_ms"], 1000);
    app.save_settings(|_| Ok(()));
    app.shortcut_draft = "Ctrl+Alt+S".into();
    app.save_settings(|_| Ok(()));
    let app = TodoApp::load_from(path.clone()).unwrap();
    assert_eq!(app.language(), Language::English);
    assert_eq!(
        app.language().text(Text::Placeholder),
        "Press Enter twice to add a task"
    );
    assert_eq!(app.settings.completion_delay_secs.unwrap().get(), 13);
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
            [None, None]
        );
        assert!(!app.docking_enabled());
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
    app.hold_ms_draft = "825".into();
    app.save_settings(|_| Ok(()));
    let path = directory.task_path().with_file_name("settings.json");
    let old = fs::read(&path).unwrap();
    app.set_settings_open(true);
    app.shortcut_draft = "Ctrl+Alt+U".into();
    app.language_draft = Language::English;
    app.hold_ms_draft = "2500".into();
    app.set_settings_open(false);
    app.set_settings_open(true);
    assert_eq!(app.shortcut_draft, "Ctrl+Alt+T");
    assert_eq!(app.language_draft, Language::Chinese);
    assert_eq!(app.hold_ms_draft, "825");
    assert_eq!(fs::read(path).unwrap(), old);
}
