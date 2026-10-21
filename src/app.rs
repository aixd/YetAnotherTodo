use crate::settings::Settings;
use imgui::{Condition, Ui};
use serde::{Deserialize, Serialize};
use std::{error::Error, fs, io, path::PathBuf};

#[derive(Deserialize, Serialize)]
struct Task {
    title: String,
    done: bool,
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
        let tasks = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        let settings = Settings::load(&path.with_file_name("settings.json"))?;
        let shortcut_draft = settings.add_todo_shortcut.clone();
        Ok(Self {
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
        })
    }

    fn save(&self) -> Result<(), Box<dyn Error>> {
        fs::create_dir_all(self.path.parent().ok_or("Invalid task file path")?)?;
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(&self.tasks)?)?;
        fs::rename(temporary, &self.path)?;
        Ok(())
    }

    fn add_task(&mut self) -> bool {
        let title = self.draft.trim();
        if title.is_empty() {
            return false;
        }
        self.tasks.push(Task {
            title: title.to_owned(),
            done: false,
        });
        self.draft.clear();
        true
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
        self.focus_new_task = true;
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
    }

    fn draw_tasks(&mut self, ui: &Ui, focus: bool) {
        ui.text("My tasks");
        let remaining = self.tasks.iter().filter(|task| !task.done).count();
        ui.text_disabled(format!("{remaining} remaining"));
        ui.spacing();

        ui.set_next_item_width((ui.content_region_avail()[0] - 65.0).max(60.0));
        if focus {
            ui.set_keyboard_focus_here();
        }
        let enter = ui
            .input_text("##new-task", &mut self.draft)
            .hint("What needs to get done?")
            .enter_returns_true(true)
            .build();
        if focus && ui.is_item_active() {
            self.focus_new_task = false;
        }
        ui.same_line();
        let add = ui.button("Add");
        let mut changed = false;
        if enter || add {
            changed = self.add_task();
        }
        ui.separator();

        if let Some(error) = &self.save_error {
            ui.text_colored([0.75, 0.15, 0.15, 1.0], "Could not save tasks");
            ui.text_wrapped(error);
            changed |= ui.button("Retry save");
        }

        ui.child_window("tasks").size([0.0, 0.0]).build(|| {
            if self.tasks.is_empty() {
                ui.text_disabled("No tasks yet. Add your first one above.");
            }
            let mut remove = None;
            for (index, task) in self.tasks.iter_mut().enumerate() {
                let _id = ui.push_id_usize(index);
                changed |= ui.checkbox("##done", &mut task.done);
                ui.same_line();
                if ui.small_button("Delete") {
                    remove = Some(index);
                }
                ui.same_line();
                let color = if task.done {
                    [0.50, 0.50, 0.50, 1.0]
                } else {
                    [0.10, 0.10, 0.10, 1.0]
                };
                let _color = ui.push_style_color(imgui::StyleColor::Text, color);
                ui.text_wrapped(&task.title);
            }
            if let Some(index) = remove {
                self.tasks.remove(index);
                changed = true;
            }
        });

        if changed {
            self.save_error = self.save().err().map(|error| error.to_string());
        }
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
