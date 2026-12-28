use imgui::{InputTextCallbackHandler, InputTextMultilineCallback, Key, TextCallbackData, Ui};

pub const VISIBLE_LINES: usize = 3;

struct EnterSnapshot {
    text: String,
    cursor: usize,
}

pub enum EditorAction {
    Submit(String),
    Dismiss,
}

#[derive(Default)]
pub struct TaskInput {
    first_enter: Option<EnterSnapshot>,
}

impl TaskInput {
    pub fn reset(&mut self) {
        self.first_enter = None;
    }

    // Inspect the actual editor buffer/caret after ImGui processes this frame.
    // Two newlines in pasted text alone are never a submission gesture.
    fn update(&mut self, text: &str, cursor: usize, selected: bool, enter: bool) -> Option<String> {
        if selected || !text.is_char_boundary(cursor) {
            self.reset();
            return None;
        }
        if enter && cursor > 0 && text.get(cursor - 1..cursor) == Some("\n") {
            if let Some(mut first) = self.first_enter.take() {
                let mut expected = first.text.clone();
                expected.insert(first.cursor, '\n');
                if text == expected && cursor == first.cursor + 1 {
                    // Both Enter presses form the submission delimiter, even
                    // when the caret is in the middle of Unicode content.
                    first.text.remove(first.cursor - 1);
                    return Some(first.text.trim().to_owned());
                }
            }
            if !text.trim().is_empty() {
                self.first_enter = Some(EnterSnapshot {
                    text: text.to_owned(),
                    cursor,
                });
            }
        } else if self
            .first_enter
            .as_ref()
            .is_some_and(|first| first.text != text || first.cursor != cursor)
        {
            self.reset();
        }
        None
    }

    pub fn draw(&mut self, ui: &Ui, draft: &mut String, size: [f32; 2]) -> Option<EditorAction> {
        let io = ui.io();
        let modified = io.key_ctrl || io.key_shift || io.key_alt || io.key_super;
        let navigated = [
            Key::LeftArrow,
            Key::RightArrow,
            Key::UpArrow,
            Key::DownArrow,
            Key::Home,
            Key::End,
            Key::PageUp,
            Key::PageDown,
            Key::Backspace,
            Key::Delete,
            Key::Escape,
            Key::Tab,
            Key::Insert,
        ]
        .into_iter()
        .any(|key| ui.is_key_pressed(key));
        if modified
            || navigated
            || imgui::MouseButton::VARIANTS
                .into_iter()
                .any(|button| ui.is_mouse_clicked(button))
        {
            self.reset();
        }
        let enter = !modified
            && (ui.is_key_pressed_no_repeat(Key::Enter)
                || ui.is_key_pressed_no_repeat(Key::KeypadEnter));
        let dismiss_empty = enter && !io.app_focus_lost && draft.trim().is_empty();
        let mut action = None;
        ui.input_text_multiline("##new-task", draft, size)
            .callback(
                InputTextMultilineCallback::ALWAYS,
                EditorCallback {
                    input: self,
                    enter,
                    dismiss_empty,
                    action: &mut action,
                },
            )
            .build();
        if !ui.is_item_active() {
            self.reset();
            // An Enter can arrive on the very first frame, before ImGui
            // activates the field and starts calling the editor callback.
            if dismiss_empty && draft.trim().is_empty() {
                draft.clear();
                return Some(EditorAction::Dismiss);
            }
        }
        action
    }
}

struct EditorCallback<'a> {
    input: &'a mut TaskInput,
    enter: bool,
    dismiss_empty: bool,
    action: &'a mut Option<EditorAction>,
}

impl InputTextCallbackHandler for EditorCallback<'_> {
    fn on_always(&mut self, mut data: TextCallbackData) {
        // Recheck the active editor after processing queued text, so a
        // character arriving alongside Enter is kept.
        if self.dismiss_empty && data.str().trim().is_empty() {
            self.input.reset();
            *self.action = Some(EditorAction::Dismiss);
            data.clear();
        } else if let Some(content) = self.input.update(
            data.str(),
            data.cursor_pos(),
            data.has_selection(),
            self.enter,
        ) {
            *self.action = Some(EditorAction::Submit(content));
            // Clear ImGui's active editor as well as the Rust String, so the
            // previous draft cannot reappear on the next frame after submission.
            data.clear();
        }
    }
}

#[cfg(test)]
#[path = "task_input_tests.rs"]
mod tests;
