use crate::{
    i18n::{Language, Text},
    settings::Settings,
};
#[path = "panels.rs"]
mod panels;
use imgui::{Condition, Ui};
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Deserialize, Serialize)]
struct Task {
    title: String,
    done: bool,
    #[serde(skip)]
    id: usize,
    #[serde(skip)]
    removal: Option<(Instant, Duration)>,
}

impl Task {
    fn set_done(&mut self, done: bool, now: Instant, delay: Duration) {
        self.done = done;
        self.removal = done.then_some((now, delay));
    }

    fn remaining(&self, now: Instant) -> Option<Duration> {
        self.removal
            .map(|(started, delay)| delay.saturating_sub(now.saturating_duration_since(started)))
    }
}

#[derive(Debug, PartialEq)]
pub enum WindowAction {
    Drag,
    Undock,
    QuickAdd,
    Settings,
    CancelSettings,
    SaveSettings,
    SetPinned(bool),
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
    language_draft: Language,
    shortcut_error: Option<Text>,
    settings_error: Option<Text>,
    focus_new_task: bool,
    next_task_id: usize,
    completion_delay_draft: String,
    task_input: crate::task_input::TaskInput,
    window_action: Option<WindowAction>,
    settings_open: bool,
    settings_progress: f32,
    pinned: bool,
    quick: bool,
    retry_quick: bool,
    editor_session: usize,
    scroll_to_latest: bool,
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
        let completion_delay_draft = settings.completion_delay_secs.to_string();
        let mut app = Self {
            tasks,
            draft: String::new(),
            path,
            save_error: None,
            language_draft: settings.language,
            settings,
            shortcut_draft,
            shortcut_error: None,
            settings_error: None,
            focus_new_task: false,
            next_task_id,
            completion_delay_draft,
            task_input: Default::default(),
            window_action: None,
            settings_open: false,
            settings_progress: 0.0,
            pinned: true,
            quick: false,
            retry_quick: false,
            editor_session: 0,
            scroll_to_latest: false,
        };
        if migrated {
            app.persist_tasks();
        }
        Ok(app)
    }

    fn save(&self) -> Result<(), Box<dyn Error>> {
        fs::create_dir_all(self.path.parent().ok_or("Invalid task file path")?)?;
        let temporary = self.path.with_extension("json.tmp");
        // The countdown is an in-memory undo opportunity. Checked tasks must
        // already be absent from storage, even if the app closes mid-countdown.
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
            removal: None,
        });
        self.next_task_id += 1;
        true
    }

    fn persist_tasks(&mut self) {
        self.save_error = self.save().err().map(|error| error.to_string());
    }

    fn set_task_done(&mut self, index: usize, done: bool, now: Instant) {
        self.tasks[index].set_done(
            done,
            now,
            Duration::from_secs(self.settings.completion_delay_secs.into()),
        );
        // Unchecking restores the task to JSON in its original list position.
        self.persist_tasks();
    }

    pub fn tick(&mut self, now: Instant) {
        // Preserve the user's chance to undo/retry when storage is unavailable.
        if self.save_error.is_none() {
            self.tasks.retain(|task| {
                !task.done || task.remaining(now).is_none_or(|left| !left.is_zero())
            });
        }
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

    pub fn pinned(&self) -> bool {
        self.pinned
    }

    pub fn settings_active(&self) -> bool {
        self.settings_open || self.settings_progress > 0.0
    }

    pub fn set_settings_open(&mut self, open: bool) {
        self.settings_open = open;
        if open {
            self.set_quick(false);
            self.language_draft = self.language();
            self.shortcut_draft
                .clone_from(&self.settings.add_todo_shortcut);
            self.completion_delay_draft = self.settings.completion_delay_secs.to_string();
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

    fn commit_settings(
        &mut self,
        apply: &mut impl FnMut(&str) -> Result<(), Text>,
    ) -> Result<(), Text> {
        let candidate = Settings {
            language: self.language_draft,
            add_todo_shortcut: self.shortcut_draft.trim().to_owned(),
            completion_delay_secs: self
                .completion_delay_draft
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|&s| s > 0)
                .ok_or(Text::InvalidDelay)?,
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
        self.completion_delay_draft = self.settings.completion_delay_secs.to_string();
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

    pub fn quick_open(&self) -> bool {
        self.quick
    }

    pub fn set_quick(&mut self, open: bool) {
        if open && self.settings_active() {
            return;
        }
        if self.quick != open {
            // Don't reuse an editor buffer from a previous session.
            self.editor_session = self.editor_session.wrapping_add(1);
            self.quick = open;
            self.retry_quick = false;
        }
        if open {
            self.request_new_task_focus();
        } else {
            self.reset_task_submission();
            self.focus_new_task = false;
        }
    }

    fn editor(&mut self, ui: &Ui, size: [f32; 2]) -> Option<String> {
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

    fn submit_quick(&mut self, content: Option<String>, add: bool) {
        if !add && content.is_none() {
            return;
        }
        if !self.retry_quick {
            let added = match content {
                Some(text) => self.add_task_content(&text),
                None => add && self.add_task(),
            };
            if !added {
                self.request_new_task_focus();
                return;
            }
            self.scroll_to_latest = true;
        }
        self.persist_tasks();
        self.retry_quick = self.save_error.is_some();
        if !self.retry_quick {
            self.window_action = Some(WindowAction::Added);
        }
    }

    pub fn draw(&mut self, ui: &Ui) {
        self.list_window(ui, false);
    }

    fn list_window(&mut self, ui: &Ui, compact: bool) {
        let (settings, opacity) = self.advance_settings(ui.io().delta_time);
        ui.window("##list")
            .position([0.0, 0.0], Condition::Always)
            .size(ui.io().display_size, Condition::Always)
            .no_decoration()
            .movable(false)
            .build(|| {
                self.heading(ui, compact);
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
                    self.draw_list(ui);
                }
            });
        if !self.settings_active() {
            self.drag_background(ui);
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
        ui.text_wrapped(lang.text(Text::Delay));
        ui.set_next_item_width(-1.0);
        ui.input_text("##completion-delay", &mut self.completion_delay_draft)
            .build();
        ui.text_wrapped(lang.delay(self.settings.completion_delay_secs));
    }

    fn draw_list(&mut self, ui: &Ui) {
        let lang = self.language();
        if let Some(error) = &self.save_error {
            ui.text_colored([0.75, 0.15, 0.15, 1.0], lang.text(Text::SaveTasks));
            ui.text_wrapped(error);
            if panels::button(ui, lang.text(Text::Retry)) {
                self.persist_tasks();
            }
        }

        let now = Instant::now();
        let mut toggled = None;
        ui.child_window("tasks").size([0.0, 0.0]).build(|| {
            if self.tasks.is_empty() {
                ui.text_disabled(lang.text(Text::Empty));
            }
            let box_size = ui.frame_height();
            let [gap, spacing] = ui.clone_style().item_spacing;
            let indent = box_size + gap;
            let wrap = (ui.content_region_avail()[0] - indent).max(1.0);
            let height = |s: &str| ui.calc_text_size_with_opts(s, false, wrap)[1];
            for (index, task) in self.tasks.iter().enumerate() {
                let _id = ui.push_id_usize(task.id);
                let status = task.remaining(now).map(|left| {
                    if self.save_error.is_some() {
                        lang.text(Text::Waiting).to_owned()
                    } else {
                        lang.countdown(left.as_secs_f64().ceil() as u64)
                    }
                });
                // Use the same available width as ImGui, including the scrollbar.
                // Group both columns so the next row starts below the taller one.
                let text_height =
                    height(&task.title) + status.as_deref().map_or(0.0, |s| spacing + height(s));
                let row_height = box_size.max(text_height);
                let [x, y] = ui.cursor_pos();
                ui.group(|| {
                    ui.set_cursor_pos([x, y + ((row_height - box_size) / 2.0).floor()]);
                    let mut done = task.done;
                    if ui.checkbox("##done", &mut done) {
                        toggled = Some((index, done));
                    }
                    panels::pointer_on_hover(ui);
                    ui.set_cursor_pos([x + indent, y + ((row_height - text_height) / 2.0).floor()]);
                    let _color = task.done.then(|| {
                        ui.push_style_color(imgui::StyleColor::Text, [0.32, 0.38, 0.48, 1.0])
                    });
                    let _wrap = ui.push_text_wrap_pos();
                    ui.text(&task.title);
                    if let Some(status) = status {
                        ui.set_cursor_pos([x + indent, ui.cursor_pos()[1]]);
                        ui.text(status);
                    }
                });
            }
            if self.scroll_to_latest {
                ui.set_scroll_here_y_with_ratio(1.0);
                self.scroll_to_latest = false;
            }
        });

        if let Some((index, done)) = toggled {
            self.set_task_done(index, done, now);
        }
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
