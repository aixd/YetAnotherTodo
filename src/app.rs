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
        Ok(Self {
            tasks,
            draft: String::new(),
            path,
            save_error: None,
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

    pub fn draw(&mut self, ui: &Ui) {
        ui.window("Todo")
            .position([0.0, 0.0], Condition::Always)
            .size(ui.io().display_size, Condition::Always)
            .title_bar(false)
            .resizable(false)
            .movable(false)
            .collapsible(false)
            .build(|| {
                ui.text("My tasks");
                let remaining = self.tasks.iter().filter(|task| !task.done).count();
                ui.text_disabled(format!("{remaining} remaining"));
                ui.spacing();

                ui.set_next_item_width((ui.content_region_avail()[0] - 65.0).max(60.0));
                let enter = ui
                    .input_text("##new-task", &mut self.draft)
                    .hint("What needs to get done?")
                    .enter_returns_true(true)
                    .build();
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
            });
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
