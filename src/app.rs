use crate::settings::Settings;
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

pub struct TodoApp {
    tasks: Vec<Task>,
    draft: String,
    path: PathBuf,
    save_error: Option<String>,
    settings: Settings,
    shortcut_draft: String,
    shortcut_request: Option<String>,
    shortcut_error: Option<String>,
    shortcut_registered: bool,
    focus_new_task: bool,
    next_task_id: usize,
    completion_delay_draft: String,
    completion_delay_error: Option<String>,
    task_input: crate::task_input::TaskInput,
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
            settings,
            shortcut_draft,
            shortcut_request: None,
            shortcut_error: None,
            shortcut_registered: false,
            focus_new_task: false,
            next_task_id,
            completion_delay_draft,
            completion_delay_error: None,
            task_input: Default::default(),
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

    fn apply_completion_delay(&mut self) {
        let seconds = match self.completion_delay_draft.trim().parse::<u32>() {
            Ok(seconds) if seconds > 0 => seconds,
            _ => {
                self.completion_delay_error =
                    Some("Enter a whole number of seconds, at least 1.".into());
                return;
            }
        };
        let previous = self.settings.completion_delay_secs;
        self.settings.completion_delay_secs = seconds;
        self.completion_delay_error = match self
            .settings
            .save(&self.path.with_file_name("settings.json"))
        {
            Ok(()) => {
                self.completion_delay_draft = seconds.to_string();
                None
            }
            Err(error) => {
                self.settings.completion_delay_secs = previous;
                Some(format!(
                    "Could not save delay: {error}. Click Save delay to retry."
                ))
            }
        };
    }

    pub fn shortcut(&self) -> &str {
        &self.settings.add_todo_shortcut
    }

    pub fn take_shortcut_request(&mut self) -> Option<String> {
        self.shortcut_request.take()
    }

    pub fn shortcut_result(&mut self, text: &str, result: Result<(), String>) {
        match result {
            Ok(()) => {
                self.settings.add_todo_shortcut = text.trim().to_owned();
                self.shortcut_registered = !text.trim().is_empty();
                self.shortcut_error = self
                    .settings
                    .save(&self.path.with_file_name("settings.json"))
                    .err()
                    .map(|error| {
                        format!(
                            "Setting applied, but could not save it: {error}. Click Apply to retry."
                        )
                    });
            }
            Err(error) => self.shortcut_error = Some(error),
        }
    }

    pub fn request_new_task_focus(&mut self) {
        self.reset_task_submission();
        self.focus_new_task = true;
    }

    pub fn reset_task_submission(&mut self) {
        self.task_input.reset();
    }

    pub fn draw(&mut self, ui: &Ui) {
        ui.window("Todo")
            .position([0.0, 0.0], Condition::Always)
            .size(ui.io().display_size, Condition::Always)
            .title_bar(false)
            .resizable(false)
            .movable(false)
            .collapsible(false)
            .build(|| {
                let width = ui.content_region_avail()[0];
                let tasks_width = (width * 0.60 - ui.clone_style().item_spacing[0]).max(100.0);
                let focus = self.focus_new_task && !ui.io().app_focus_lost;
                ui.child_window("task-pane")
                    .size([tasks_width, 0.0])
                    .focused(focus)
                    .build(|| self.draw_tasks(ui, focus));
                ui.same_line();
                ui.child_window("settings-pane")
                    .size([0.0, 0.0])
                    .build(|| self.draw_settings(ui));
            });
    }

    fn draw_settings(&mut self, ui: &Ui) {
        ui.text("Settings");
        ui.separator();
        ui.text_wrapped("Add todo shortcut");
        ui.set_next_item_width(-1.0);
        let enter = ui
            .input_text("##shortcut", &mut self.shortcut_draft)
            .hint("Ctrl+Alt+T")
            .enter_returns_true(true)
            .build();
        if ui.button("Apply") || enter {
            self.shortcut_request = Some(self.shortcut_draft.trim().to_owned());
        }
        ui.text_wrapped("Use modifiers and a key, e.g. Ctrl+Alt+T. Leave blank to disable.");
        if self.shortcut_registered {
            ui.text_wrapped(format!("Active: {}", self.settings.add_todo_shortcut));
        } else {
            ui.text_disabled("Shortcut inactive");
        }
        if let Some(error) = &self.shortcut_error {
            let _color = ui.push_style_color(imgui::StyleColor::Text, [0.75, 0.15, 0.15, 1.0]);
            ui.text_wrapped(error);
        }
        ui.spacing();
        ui.separator();
        ui.text_wrapped("Remove completed tasks after (seconds)");
        ui.set_next_item_width(-1.0);
        let enter = ui
            .input_text("##completion-delay", &mut self.completion_delay_draft)
            .enter_returns_true(true)
            .build();
        if ui.button("Save delay") || enter {
            self.apply_completion_delay();
        }
        ui.text_wrapped(format!(
            "Current: {} seconds. Applies when a task is checked.",
            self.settings.completion_delay_secs
        ));
        if let Some(error) = &self.completion_delay_error {
            ui.text_colored([0.75, 0.15, 0.15, 1.0], "Could not apply delay");
            ui.text_wrapped(error);
        }
    }

    fn draw_tasks(&mut self, ui: &Ui, focus: bool) {
        ui.text("My tasks");
        let remaining = self.tasks.iter().filter(|task| !task.done).count();
        ui.text_disabled(format!("{remaining} remaining"));
        ui.spacing();

        let input_size = [
            (ui.content_region_avail()[0] - 65.0).max(60.0),
            ui.text_line_height_with_spacing() * 3.0,
        ];
        if focus {
            ui.set_keyboard_focus_here();
        }
        let submitted = self.task_input.draw(ui, &mut self.draft, input_size);
        if focus && ui.is_item_active() {
            self.focus_new_task = false;
        }
        ui.same_line();
        let add = ui.button("Add");
        let mut changed = if let Some(content) = submitted {
            self.add_task_content(&content)
        } else {
            add && self.add_task()
        };
        ui.text_wrapped("Enter: new line. Enter twice: add task.");
        ui.separator();

        if let Some(error) = &self.save_error {
            ui.text_colored([0.75, 0.15, 0.15, 1.0], "Could not save tasks");
            ui.text_wrapped(error);
            changed |= ui.button("Retry save");
        }

        let now = Instant::now();
        let mut toggled = None;
        ui.child_window("tasks").size([0.0, 0.0]).build(|| {
            if self.tasks.is_empty() {
                ui.text_disabled("No tasks yet. Add your first one above.");
            }
            for (index, task) in self.tasks.iter().enumerate() {
                let _id = ui.push_id_usize(task.id);
                let mut done = task.done;
                if ui.checkbox("##done", &mut done) {
                    toggled = Some((index, done));
                }
                ui.same_line();
                let color = if task.done {
                    [0.50, 0.50, 0.50, 1.0]
                } else {
                    [0.10, 0.10, 0.10, 1.0]
                };
                let _color = ui.push_style_color(imgui::StyleColor::Text, color);
                ui.text_wrapped(&task.title);
                if let Some(left) = task.remaining(now) {
                    if self.save_error.is_some() {
                        ui.text_wrapped("Waiting for save; uncheck to keep.");
                    } else {
                        ui.text_wrapped(format!(
                            "Removing in {}s; uncheck to keep.",
                            left.as_secs_f64().ceil() as u64
                        ));
                    }
                }
            }
        });

        if let Some((index, done)) = toggled {
            self.set_task_done(index, done, now);
        } else if changed {
            self.persist_tasks();
        }
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
