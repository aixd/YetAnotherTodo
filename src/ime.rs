use glium::winit::{
    dpi::{LogicalPosition, LogicalSize},
    event::{ElementState, Ime, WindowEvent},
    keyboard::{Key, NamedKey},
    window::Window,
};
use imgui::{Io, Ui, sys};
use std::cell::Cell;

// ImGui calls this on the UI thread at EndFrame. Copy the caret data rather
// than retaining either of its borrowed C pointers or a pointer to the window.
thread_local! {
    static CARET: Cell<sys::ImGuiPlatformImeData> = Cell::default();
}

unsafe extern "C" fn update_caret(
    _viewport: *mut sys::ImGuiViewport,
    data: *mut sys::ImGuiPlatformImeData,
) {
    // SAFETY: ImGui supplies a valid data pointer for the duration of the call.
    CARET.set(unsafe { *data });
}

#[derive(Default)]
pub struct InputMethod {
    caret: sys::ImGuiPlatformImeData,
    preedit: String,
    selection: Option<(usize, usize)>,
    composing: bool,
    committed_this_frame: bool,
    enter_consumed: bool,
    allowed: bool,
}

impl InputMethod {
    pub fn install(io: &mut Io) -> Self {
        CARET.set(sys::ImGuiPlatformImeData::default());
        io.set_platform_ime_data_fn = Some(update_caret);
        Self::default()
    }

    pub fn composing(&self) -> bool {
        self.composing
    }

    // The windows use separate ImGui contexts on the same UI thread.
    // ImGui only invokes its caret callback when the position changes.
    pub fn begin_frame(&self) {
        CARET.set(self.caret);
    }

    /// Returns whether imgui-winit-support should receive the event. That
    /// backend handles ordinary keyboard text, but does not handle IME events.
    pub fn handle_event(&mut self, event: &WindowEvent, io: &mut Io) -> bool {
        match event {
            WindowEvent::Ime(event) => {
                self.handle_ime(event, io);
                false
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.forward_key(&event.logical_key, event.state)
            }
            WindowEvent::Focused(false) => {
                self.clear();
                true
            }
            _ => true,
        }
    }

    pub(crate) fn handle_ime(&mut self, event: &Ime, io: &mut Io) {
        match event {
            Ime::Preedit(text, selection) => {
                self.preedit.clone_from(text);
                self.selection = *selection;
                // Winit sends empty Preedit immediately before Commit. Keep
                // guarding editing keys until the whole event batch is drawn.
                self.composing |= !text.is_empty();
            }
            Ime::Commit(text) => {
                self.preedit.clear();
                self.selection = None;
                self.composing = false;
                self.committed_this_frame = true;
                for ch in text.chars().filter(|ch| !ch.is_control()) {
                    io.add_input_character(ch);
                }
            }
            Ime::Disabled => {
                self.preedit.clear();
                self.selection = None;
                // Do not erase the commit/Enter guard when Windows ends a
                // composition immediately after committing its result.
            }
            Ime::Enabled => {}
        }
    }

    pub(crate) fn forward_key(&mut self, key: &Key, state: ElementState) -> bool {
        if *key == Key::Named(NamedKey::Enter) {
            if state == ElementState::Released {
                self.enter_consumed = false;
            } else if self.composing || self.committed_this_frame || self.enter_consumed {
                self.enter_consumed = true;
                return false;
            }
        }
        // The IME owns editing/navigation keys during composition. Still
        // forward releases so ImGui cannot retain a key held before it began.
        !self.composing || state == ElementState::Released
    }

    pub fn draw_preedit(&self, ui: &Ui) {
        let caret = CARET.get();
        if self.preedit.is_empty() || !caret.WantVisible || !ui.io().want_text_input {
            return;
        }
        let size = ui.calc_text_size(&self.preedit);
        let [width, height] = ui.io().display_size;
        let x = caret
            .InputPos
            .x
            .clamp(0.0, (width - size[0] - 8.0).max(0.0));
        let y = (caret.InputPos.y - caret.InputLineHeight)
            .clamp(0.0, (height - size[1] - 8.0).max(0.0));
        let draw = ui.get_foreground_draw_list();
        draw.add_rect(
            [x, y],
            [x + size[0] + 8.0, y + size[1] + 8.0],
            [1.0, 1.0, 1.0, 1.0],
        )
        .filled(true)
        .build();
        draw.add_text([x + 4.0, y + 2.0], [0.1, 0.1, 0.1, 1.0], &self.preedit);
        // Preedit cursor offsets from winit are UTF-8 byte offsets.
        if let Some((start, end)) = self.selection
            && let (Some(prefix), Some(selected)) =
                (self.preedit.get(..start), self.preedit.get(start..end))
        {
            let left = x + 4.0 + ui.calc_text_size(prefix)[0];
            let right = left + ui.calc_text_size(selected)[0].max(1.0);
            draw.add_line(
                [left, y + size[1] + 3.0],
                [right, y + size[1] + 3.0],
                [0.15, 0.35, 0.75, 1.0],
            )
            .build();
        }
    }

    pub fn update_window(&mut self, window: &Window, io: &Io) {
        let caret = CARET.get();
        self.caret = caret;
        let allowed = io.want_text_input && !io.app_focus_lost;
        if self.allowed != allowed {
            window.set_ime_allowed(allowed);
            self.allowed = allowed;
        }
        if allowed && caret.WantVisible {
            window.set_ime_cursor_area(
                LogicalPosition::new(caret.InputPos.x, caret.InputPos.y),
                LogicalSize::new(1.0, caret.InputLineHeight),
            );
        } else {
            self.clear();
        }
        self.finish_frame();
    }

    pub(crate) fn finish_frame(&mut self) {
        self.composing = !self.preedit.is_empty();
        self.committed_this_frame = false;
    }

    fn clear(&mut self) {
        self.preedit.clear();
        self.selection = None;
        self.composing = false;
        self.committed_this_frame = false;
        self.enter_consumed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composition_owns_editing_keys_but_does_not_leave_stuck_keys() {
        let mut input = InputMethod {
            preedit: "zhong wen".into(),
            composing: true,
            ..Default::default()
        };
        for key in [
            Key::Character("a".into()),
            Key::Named(NamedKey::Space),
            Key::Named(NamedKey::Backspace),
            Key::Named(NamedKey::ArrowLeft),
            Key::Named(NamedKey::Escape),
        ] {
            assert!(!input.forward_key(&key, ElementState::Pressed));
            assert!(input.forward_key(&key, ElementState::Released));
        }
        input.finish_frame();
        assert!(input.composing);
    }

    #[test]
    fn committing_guards_enter_and_its_repeats_until_release() {
        let mut input = InputMethod {
            committed_this_frame: true,
            ..Default::default()
        };
        let enter = Key::Named(NamedKey::Enter);
        assert!(!input.forward_key(&enter, ElementState::Pressed));
        input.finish_frame();
        assert!(!input.forward_key(&enter, ElementState::Pressed));
        // Ordinary typing can resume immediately after the commit.
        assert!(input.forward_key(&Key::Character("x".into()), ElementState::Pressed));
        assert!(input.forward_key(&enter, ElementState::Released));
        assert!(input.forward_key(&enter, ElementState::Pressed));
    }

    #[test]
    fn canceled_composition_and_focus_loss_restore_normal_typing() {
        let mut input = InputMethod {
            composing: true,
            ..Default::default()
        };
        input.finish_frame(); // Empty/canceled preedit ends at the frame boundary.
        assert!(input.forward_key(&Key::Named(NamedKey::Enter), ElementState::Pressed));
        input.preedit = "拼音".into();
        input.selection = Some((0, 3));
        input.composing = true;
        input.enter_consumed = true;
        input.committed_this_frame = true;
        input.clear(); // Same reset as losing window focus or leaving text input.
        assert!(input.preedit.is_empty());
        assert!(input.selection.is_none());
        assert!(input.forward_key(&Key::Named(NamedKey::Enter), ElementState::Pressed));
    }
}
