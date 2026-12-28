use crate::{
    i18n::{Language, Text},
    settings::{HOLD_MS, Settings},
    task_input::EditorAction,
};
#[path = "panels.rs"]
mod panels;
#[path = "quick_fade.rs"]
mod quick_fade;
#[path = "task_row.rs"]
mod task_row;
use imgui::{Condition, Ui};
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};
use task_row::Phase;

#[derive(Clone, Copy)]
struct Hold {
    id: usize,
    started: Instant,
    duration: Duration,
}

#[derive(Deserialize, Serialize)]
struct Task {
    title: String,
    done: bool,
    #[serde(skip)]
    id: usize,
    #[serde(skip)]
    removed_at: Option<Instant>,
    #[serde(skip)]
    copied_at: Option<Instant>,
}

#[derive(Debug, PartialEq)]
pub enum WindowAction {
    Drag,
    Resize,
    Copy(usize),
    QuickAdd,
    DismissQuick,
    Settings,
    CancelSettings,
    SaveSettings,
    Added,
    Minimize,
    Close,
}

pub struct TodoApp {
    tasks: Vec<Task>,
    draft: String,
    path: PathBuf,
    save_error: Option<String>,
    settings: Settings,
    shortcut_draft: String,
    hold_ms_draft: String,
    language_draft: Language,
    shortcut_error: Option<Text>,
    settings_error: Option<Text>,
    focus_new_task: bool,
    next_task_id: usize,
    task_input: crate::task_input::TaskInput,
    window_action: Option<WindowAction>,
    settings_open: bool,
    settings_progress: f32,
    docking_enabled: bool,
    quick: quick_fade::QuickFade,
    retry_quick: bool,
    editor_session: usize,
    scroll_to_latest: bool,
    pressed_task: Option<usize>,
    hold: Option<Hold>,
}

impl TodoApp {
    pub fn load() -> Result<Self, Box<dyn Error>> {
        let path = dirs::data_local_dir()
            .ok_or("Could not locate the local application data directory")?
            .join("rust-todo-demo")
            .join("tasks.json");
        Self::load_from(path)
    }

    fn load_from(path: PathBuf) -> Result<Self, Box<dyn Error>> {
        let mut tasks: Vec<Task> = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        // Completed rows from older versions follow the new removal policy.
        let previous_count = tasks.len();
        tasks.retain(|task| !task.done);
        let migrated = tasks.len() != previous_count;
        for (id, task) in tasks.iter_mut().enumerate() {
            task.id = id;
        }
        let next_task_id = tasks.len();
        let settings = Settings::load(&path.with_file_name("settings.json"))?;
        let shortcut_draft = settings.add_todo_shortcut.clone();
        let mut app = Self {
            tasks,
            draft: String::new(),
            path,
            save_error: None,
            language_draft: settings.language,
            hold_ms_draft: settings.hold_to_delete_ms.to_string(),
            settings,
            shortcut_draft,
            shortcut_error: None,
            settings_error: None,
            focus_new_task: false,
            next_task_id,
            task_input: Default::default(),
            window_action: None,
            settings_open: false,
            settings_progress: 0.0,
            docking_enabled: true,
            quick: Default::default(),
            retry_quick: false,
            editor_session: 0,
            scroll_to_latest: false,
            pressed_task: None,
            hold: None,
        };
        if migrated {
            app.persist_tasks(Instant::now());
        }
        Ok(app)
    }

    fn save(&self) -> Result<(), Box<dyn Error>> {
        fs::create_dir_all(self.path.parent().ok_or("Invalid task file path")?)?;
        let temporary = self.path.with_extension("json.tmp");
        // Only the shatter animation remains in memory after a deletion.
        let active: Vec<_> = self.tasks.iter().filter(|task| !task.done).collect();
        fs::write(&temporary, serde_json::to_vec_pretty(&active)?)?;
        fs::rename(temporary, &self.path)?;
        Ok(())
    }

    fn add_task(&mut self) -> bool {
        let added = self.add_task_content(&self.draft.clone());
        if added {
            self.draft.clear();
            self.reset_task_submission();
        }
        added
    }

    fn add_task_content(&mut self, content: &str) -> bool {
        let title = content.trim();
        if title.is_empty() {
            return false;
        }
        self.tasks.push(Task {
            title: title.to_owned(),
            done: false,
            id: self.next_task_id,
            removed_at: None,
            copied_at: None,
        });
        self.next_task_id += 1;
        true
    }

    fn persist_tasks(&mut self, now: Instant) {
        self.save_error = self.save().err().map(|error| error.to_string());
        if self.save_error.is_none() {
            for task in &mut self.tasks {
                if task.done {
                    task.removed_at.get_or_insert(now);
                }
            }
        }
    }

    pub fn copy_task(&mut self, id: usize, now: Instant, write: impl FnOnce(&str) -> bool) {
        if let Some(task) = self
            .tasks
            .iter_mut()
            .find(|task| task.id == id && !task.done)
            && write(&task.title)
        {
            task.copied_at = Some(now);
        }
    }

    pub fn tick(&mut self, now: Instant) {
        self.tasks.retain(|task| task.phase(now) != Phase::Gone);
    }

    pub fn shortcut(&self) -> &str {
        &self.settings.add_todo_shortcut
    }

    pub fn restore_shortcut(&mut self, apply: impl FnOnce(&str) -> Result<(), Text>) {
        if !self.shortcut().is_empty() {
            self.shortcut_error = apply(self.shortcut()).err();
        }
    }

    pub fn language(&self) -> Language {
        self.settings.language
    }

    pub fn docking_enabled(&self) -> bool {
        self.docking_enabled
    }

    pub fn settings_active(&self) -> bool {
        self.settings_open || self.settings_progress > 0.0
    }

    pub fn set_settings_open(&mut self, open: bool) {
        self.settings_open = open;
        if open {
            self.cancel_task_press();
            self.set_quick(false);
            self.language_draft = self.language();
            self.shortcut_draft
                .clone_from(&self.settings.add_todo_shortcut);
            self.hold_ms_draft = self.settings.hold_to_delete_ms.to_string();
            self.settings_error = self.shortcut_error;
        }
    }

    pub fn save_settings(&mut self, mut apply: impl FnMut(&str) -> Result<(), Text>) {
        match self.commit_settings(&mut apply) {
            Ok(()) => {
                self.settings_error = None;
                self.set_settings_open(false);
            }
            Err(error) => self.settings_error = Some(error),
        }
    }

    fn draft_hold_ms(&self) -> Result<u32, Text> {
        self.hold_ms_draft
            .trim()
            .parse()
            .ok()
            .filter(|ms| HOLD_MS.contains(ms))
            .ok_or(Text::InvalidHoldDuration)
    }

    fn commit_settings(
        &mut self,
        apply: &mut impl FnMut(&str) -> Result<(), Text>,
    ) -> Result<(), Text> {
        let candidate = Settings {
            language: self.language_draft,
            add_todo_shortcut: self.shortcut_draft.trim().to_owned(),
            hold_to_delete_ms: self.draft_hold_ms()?,
            completion_delay_secs: self.settings.completion_delay_secs,
        };
        let bind = candidate.add_todo_shortcut != self.shortcut() || self.shortcut_error.is_some();
        if bind {
            apply(&candidate.add_todo_shortcut)?;
        }
        if candidate
            .save(&self.path.with_file_name("settings.json"))
            .is_err()
        {
            // A failed write must not leave an unsaved hotkey active. A
            // shortcut that failed at startup had no live binding to restore.
            if bind {
                let previous = if self.shortcut_error.is_none() {
                    self.shortcut()
                } else {
                    ""
                };
                if apply(previous).is_err() {
                    self.shortcut_error = Some(Text::ShortcutRollbackFailed);
                    return Err(Text::ShortcutRollbackFailed);
                }
            }
            return Err(Text::SettingsSaveFailed);
        }
        self.shortcut_error = None;
        self.settings = candidate;
        Ok(())
    }

    // Fade through the unchanged glass surface to keep the two pages legible.
    fn advance_settings(&mut self, dt: f32) -> (bool, f32) {
        let step = dt / 0.22;
        self.settings_progress = (self.settings_progress
            + if self.settings_open { step } else { -step })
        .clamp(0.0, 1.0);
        let t = (self.settings_progress * 2.0 - 1.0).abs();
        (self.settings_progress >= 0.5, t * t * (3.0 - 2.0 * t))
    }

    pub fn request_new_task_focus(&mut self) {
        self.reset_task_submission();
        self.focus_new_task = true;
    }

    pub fn reset_task_submission(&mut self) {
        self.task_input.reset();
    }

    pub fn take_window_action(&mut self) -> Option<WindowAction> {
        self.window_action.take()
    }

    pub fn cancel_task_press(&mut self) {
        self.pressed_task = None;
        self.hold = None;
    }

    pub fn quick_open(&self) -> bool {
        self.quick.open
    }

    pub fn quick_visible(&self) -> bool {
        self.quick.visible()
    }

    pub fn finish_quick_close(&mut self, now: Instant) -> bool {
        self.quick.finish_close(now)
    }

    pub fn set_quick(&mut self, open: bool) {
        if open && self.settings_active() {
            return;
        }
        if self.quick.open != open {
            // Don't reuse an editor buffer from a previous session.
            self.editor_session = self.editor_session.wrapping_add(1);
            self.quick.set(open, Instant::now());
            self.retry_quick = false;
        }
        if open {
            self.cancel_task_press();
            self.request_new_task_focus();
        } else {
            self.reset_task_submission();
            self.focus_new_task = false;
        }
    }

    fn editor(&mut self, ui: &Ui, size: [f32; 2]) -> Option<EditorAction> {
        let _id = ui.push_id_usize(self.editor_session);
        if self.focus_new_task && !ui.io().app_focus_lost {
            ui.set_keyboard_focus_here();
        }
        let result = self.task_input.draw(ui, &mut self.draft, size);
        if ui.is_item_active() {
            self.focus_new_task = false;
        }
        result
    }

    fn submit_quick(&mut self, content: Option<EditorAction>, add: bool) {
        if !add && (self.retry_quick || content.is_none()) {
            return;
        }
        if !self.retry_quick {
            let added = match content {
                Some(EditorAction::Dismiss) => {
                    self.window_action = Some(WindowAction::DismissQuick);
                    return;
                }
                Some(EditorAction::Submit(text)) => self.add_task_content(&text),
                None => add && self.add_task(),
            };
            if !added {
                self.request_new_task_focus();
                return;
            }
            self.scroll_to_latest = true;
        }
        self.persist_tasks(Instant::now());
        self.retry_quick = self.save_error.is_some();
        if !self.retry_quick {
            self.window_action = Some(WindowAction::Added);
        }
    }

    pub fn draw(&mut self, ui: &Ui) {
        self.list_window(ui, false, Instant::now());
    }

    fn list_window(&mut self, ui: &Ui, docked: bool, now: Instant) {
        let (settings, opacity) = self.advance_settings(ui.io().delta_time);
        let mut copied = false;
        ui.window("##list")
            .position([0.0, 0.0], Condition::Always)
            .size(ui.io().display_size, Condition::Always)
            .no_decoration()
            .movable(false)
            .build(|| {
                self.heading(ui);
                if self.settings_active() && ui.io().mouse_pos[1] < ui.cursor_pos()[1] {
                    self.drag_background(ui);
                }
                ui.separator();
                // The toolbar stays in place and interactive on both pages.
                let alpha = ui.clone_style().alpha * opacity;
                let _locked = ui.begin_disabled(opacity < 1.0);
                let _fade = ui.push_style_var(imgui::StyleVar::Alpha(alpha));
                if settings {
                    self.settings_page(ui);
                } else {
                    copied = self.draw_list(ui, now);
                }
            });
        if !docked && panels::resize_grip(ui) {
            self.cancel_task_press();
            self.window_action = Some(WindowAction::Resize);
            return;
        }
        if !self.settings_active() {
            if !copied {
                self.drag_background(ui);
            }
            let io = ui.io();
            if ((io.key_ctrl && !io.key_super)
                || (cfg!(target_os = "macos") && io.key_super && !io.key_ctrl))
                && !io.key_shift
                && !io.key_alt
                && ui.is_key_pressed_no_repeat(imgui::Key::N)
            {
                self.window_action = Some(WindowAction::QuickAdd);
            }
        }
    }

    fn drag_background(&mut self, ui: &Ui) {
        // Interactive widgets claim a press when drawn, including the child
        // scrollbars. A press left over anywhere else can move the window.
        if ui.is_mouse_clicked(imgui::MouseButton::Left) && !ui.is_any_item_active() {
            self.window_action = Some(WindowAction::Drag);
        }
    }

    fn settings_fields(&mut self, ui: &Ui) {
        let roomy = ui.content_region_avail()[1] > 340.0;
        let divider = || {
            if roomy {
                ui.spacing();
            }
            ui.separator();
            if roomy {
                ui.spacing();
            }
        };
        ui.align_text_to_frame_padding();
        ui.text(self.language_draft.text(Text::LanguageLabel));
        for (language, label) in [
            (Language::Chinese, "简体中文"),
            (Language::English, "English"),
        ] {
            ui.same_line();
            ui.radio_button(label, &mut self.language_draft, language);
            panels::pointer_on_hover(ui);
        }

        let lang = self.language_draft;
        divider();
        ui.text_wrapped(lang.text(Text::Shortcut));
        ui.set_next_item_width(-1.0);
        ui.input_text("##shortcut", &mut self.shortcut_draft)
            .hint("Ctrl+Alt+T")
            .build();
        ui.text_wrapped(lang.text(Text::ShortcutHint));
        if self.shortcut().is_empty() || self.shortcut_error.is_some() {
            ui.text_disabled(lang.text(Text::Inactive));
        } else {
            ui.text_wrapped(format!("{}  {}", lang.text(Text::Active), self.shortcut()));
        }
        divider();
        self.hold_duration_field(ui);
        ui.text_wrapped(lang.text(Text::TaskGestures));
    }

    fn draw_list(&mut self, ui: &Ui, now: Instant) -> bool {
        let lang = self.language();
        if let Some(error) = &self.save_error {
            ui.text_colored([0.75, 0.15, 0.15, 1.0], lang.text(Text::SaveTasks));
            ui.text_wrapped(error);
            if panels::button(ui, lang.text(Text::Retry)) {
                self.persist_tasks(now);
            }
        }

        let mut hovered = None;
        ui.child_window("tasks").size([0.0, 0.0]).build(|| {
            if self.tasks.is_empty() {
                ui.text_disabled(lang.text(Text::Empty));
            }
            for (index, task) in self.tasks.iter().enumerate() {
                let phase = if let Some(hold) = self.hold.filter(|hold| hold.id == task.id) {
                    let elapsed = now.saturating_duration_since(hold.started);
                    Phase::Filling(elapsed.div_duration_f32(hold.duration).min(1.0))
                } else {
                    task.phase(now)
                };
                if task.draw_row(ui, phase, index > 0) {
                    hovered = Some(task.id);
                }
            }
            if self.scroll_to_latest {
                ui.set_scroll_here_y_with_ratio(1.0);
                self.scroll_to_latest = false;
            }
        });

        self.task_pointer(ui, hovered, now)
    }

    // Only a live frame with the button down over the original task can
    // delete it. Background ticks, hidden panels and stale timers cannot.
    fn task_pointer(&mut self, ui: &Ui, hovered: Option<usize>, now: Instant) -> bool {
        use imgui::MouseButton::Left;
        if self.settings_active()
            || self.quick_open()
            || ui.io().app_focus_lost
            || ui.io().mouse_wheel != 0.0
            || ui.is_mouse_dragging_with_threshold(Left, 4.0)
        {
            self.cancel_task_press();
            return false;
        }
        if ui.is_mouse_clicked(Left) {
            let previous = self.pressed_task;
            self.cancel_task_press();
            let Some(id) = hovered.filter(|_| !ui.is_any_item_active()) else {
                return false;
            };
            if previous == Some(id) && ui.is_mouse_double_clicked(Left) {
                self.window_action = Some(WindowAction::Copy(id));
                return true;
            }
            self.pressed_task = Some(id);
            self.hold = Some(Hold {
                id,
                started: now,
                duration: Duration::from_millis(self.settings.hold_to_delete_ms.into()),
            });
        } else if !ui.is_mouse_down(Left) {
            self.hold = None;
        } else if let Some(hold) = self.hold {
            if hovered != Some(hold.id) {
                self.cancel_task_press();
            } else if now.saturating_duration_since(hold.started) >= hold.duration {
                self.cancel_task_press();
                if let Some(task) = self.tasks.iter_mut().find(|task| task.id == hold.id) {
                    task.done = true;
                    self.persist_tasks(now);
                }
            }
        }
        false
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
