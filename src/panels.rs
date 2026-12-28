use super::{TodoApp, WindowAction};
use crate::{glass::View, i18n::Text, settings::HOLD_MS, task_input::VISIBLE_LINES};
use imgui::{Condition, StyleColor, Ui};

const BLUE: [f32; 4] = [0.13, 0.36, 0.91, 1.0];
const INK: [f32; 4] = [0.08, 0.14, 0.25, 1.0];

pub(super) fn pointer_on_hover(ui: &Ui) {
    if ui.is_item_hovered() {
        ui.set_mouse_cursor(Some(imgui::MouseCursor::Hand));
    }
}

pub(super) fn button(ui: &Ui, text: &str) -> bool {
    let clicked = ui.button(text);
    pointer_on_hover(ui);
    clicked
}

#[derive(Clone, Copy)]
enum Icon {
    Gear(bool),
    Close,
    Minimize,
    Magnet(bool),
    Submit,
}

fn icon_button(ui: &Ui, id: &str, icon: Icon, size: f32) -> bool {
    let [x, y] = ui.cursor_screen_pos();
    let clicked = ui.invisible_button(id, [size, size]);
    let hovered = ui.is_item_hovered();
    let active = ui.is_item_active();
    let submit = matches!(icon, Icon::Submit);
    pointer_on_hover(ui);
    let center = [x + size / 2.0, y + size / 2.0];
    let at = |dx: f32, dy: f32| [center[0] + dx, center[1] + dy];
    let alpha = ui.clone_style().alpha;
    let fade = |mut c: [f32; 4]| {
        c[3] *= alpha;
        c
    };
    let fill = match icon {
        Icon::Submit if active => [0.08, 0.27, 0.81, 1.0],
        Icon::Submit if hovered => [0.20, 0.45, 0.99, 1.0],
        Icon::Submit => BLUE,
        Icon::Magnet(true) | Icon::Gear(true) => {
            [0.23, 0.48, 0.99, if hovered { 0.39 } else { 0.23 }]
        }
        Icon::Close if hovered => [0.91, 0.21, 0.25, 1.0],
        _ if active => [0.68, 0.82, 1.0, 0.95],
        _ => [1.0, 1.0, 1.0, if hovered { 0.90 } else { 0.48 }],
    };
    let ink = fade(if submit || (hovered && matches!(icon, Icon::Close)) {
        [1.0; 4]
    } else if matches!(icon, Icon::Magnet(true) | Icon::Gear(true)) {
        [0.04, 0.27, 0.78, 1.0]
    } else {
        INK
    });
    let draw = ui.get_window_draw_list();
    draw.add_circle(center, size / 2.0, fade(fill))
        .num_segments(40)
        .filled(true)
        .build();
    let stroke = |a, b| draw.add_line(a, b, ink).thickness(2.0).build();
    match icon {
        Icon::Gear(_) => {
            // Trace the teeth and hub directly so the icon needs no symbol font.
            let mut teeth = Vec::with_capacity(49);
            for i in 0..8 {
                for (step, radius) in [
                    (-0.32, 7.3),
                    (-0.21, 7.3),
                    (-0.15, 9.4),
                    (0.15, 9.4),
                    (0.21, 7.3),
                    (0.32, 7.3),
                ] {
                    let angle = (i as f32 + step) * std::f32::consts::FRAC_PI_4;
                    teeth.push(at(radius * angle.cos(), radius * angle.sin()));
                }
            }
            teeth.push(teeth[0]);
            draw.add_polyline(teeth, ink).thickness(1.6).build();
            draw.add_circle(center, 3.6, ink).thickness(1.7).build();
        }
        Icon::Close => {
            stroke(at(-5.0, -5.0), at(5.0, 5.0));
            stroke(at(-5.0, 5.0), at(5.0, -5.0));
        }
        Icon::Minimize => stroke(at(-7.0, 0.0), at(7.0, 0.0)),
        Icon::Magnet(_) => {
            // Outline the horseshoe and mark both poles.
            for radius in [8.0, 3.5] {
                let arc = (0..=24).map(|i| {
                    let angle = i as f32 * std::f32::consts::PI / 24.0;
                    at(radius * angle.cos(), 0.5 + radius * angle.sin())
                });
                draw.add_polyline(arc.collect(), ink).thickness(1.8).build();
                for x in [-radius, radius] {
                    stroke(at(x, -8.0), at(x, 0.5));
                }
            }
            for sign in [-1.0, 1.0] {
                for y in [-8.0, -4.0] {
                    stroke(at(sign * 3.5, y), at(sign * 8.0, y));
                }
            }
        }
        Icon::Submit => {
            stroke(at(-9.0, 0.0), at(8.0, 0.0));
            draw.add_polyline(vec![at(1.0, -7.0), at(8.0, 0.0), at(1.0, 7.0)], ink)
                .thickness(2.2)
                .build();
        }
    }
    clicked
}

const ACTION_HEIGHT: f32 = 44.0;

pub(super) fn resize_grip(ui: &Ui) -> bool {
    let [w, h] = ui.io().display_size;
    // Stay in the outer padding, clear of the scrollbar and the save button.
    let [x, y] = ui.io().mouse_pos;
    let hovered =
        (w - 22.0..w).contains(&x) && (h - 22.0..h).contains(&y) && !ui.is_any_item_active();
    if hovered {
        ui.set_mouse_cursor(Some(imgui::MouseCursor::ResizeNWSE));
    }
    let ink = if hovered {
        BLUE
    } else {
        [0.15, 0.28, 0.48, 0.50]
    };
    let draw = ui.get_foreground_draw_list();
    let start = [w - 8.0, h - 21.0];
    let end = [w - 21.0, h - 8.0];
    draw.add_bezier_curve(start, [w - 9.0, h - 14.0], [w - 14.0, h - 9.0], end, ink)
        .thickness(2.5)
        .build();
    for point in [start, end] {
        draw.add_circle(point, 1.25, ink).filled(true).build();
    }
    hovered && ui.is_mouse_clicked(imgui::MouseButton::Left)
}

fn settings_button(ui: &Ui, width: f32, save: bool) -> bool {
    let [x, y] = ui.cursor_screen_pos();
    let id = if save {
        "##save-settings"
    } else {
        "##cancel-settings"
    };
    let clicked = ui.invisible_button(id, [width, ACTION_HEIGHT]);
    pointer_on_hover(ui);
    let opacity = if ui.is_item_active() {
        0.60
    } else if ui.is_item_hovered() {
        0.46
    } else {
        0.32
    };
    let alpha = ui.clone_style().alpha;
    let (fill, ink) = if save {
        (
            [0.08, 0.78, 0.43, opacity * alpha],
            [0.0, 0.34, 0.21, alpha],
        )
    } else {
        (
            [1.0, 0.23, 0.30, opacity * alpha],
            [0.68, 0.06, 0.15, alpha],
        )
    };
    let draw = ui.get_window_draw_list();
    draw.add_rect([x, y], [x + width, y + ACTION_HEIGHT], fill)
        .rounding(15.0)
        .filled(true)
        .build();
    let at = |dx, dy| [x + width * 0.5 + dx, y + ACTION_HEIGHT * 0.5 + dy];
    if save {
        draw.add_polyline(vec![at(-8.0, 0.0), at(-2.5, 5.5), at(8.0, -6.0)], ink)
            .thickness(2.6)
            .build();
    } else {
        for dx in [-6.0, 6.0] {
            draw.add_line(at(dx, -6.0), at(-dx, 6.0), ink)
                .thickness(2.5)
                .build();
        }
    }
    clicked
}

impl TodoApp {
    pub(super) fn heading(&mut self, ui: &Ui) {
        if icon_button(ui, "##minimize", Icon::Minimize, 34.0) {
            self.window_action = Some(WindowAction::Minimize);
        }
        ui.same_line();
        if icon_button(ui, "##quit", Icon::Close, 34.0) {
            self.window_action = Some(WindowAction::Close);
        }
        ui.same_line();
        if icon_button(ui, "##settings", Icon::Gear(self.settings_open), 34.0) {
            self.window_action = Some(if self.settings_open {
                WindowAction::CancelSettings
            } else {
                WindowAction::Settings
            });
        }
        ui.same_line();
        if icon_button(ui, "##magnet", Icon::Magnet(self.docking_enabled), 34.0) {
            self.docking_enabled = !self.docking_enabled;
        }
    }

    pub fn draw_panel(&mut self, ui: &Ui) {
        self.list_window(ui, true, std::time::Instant::now());
    }

    pub fn draw_handle(&self, ui: &Ui, opacity: f32) {
        let [w, h] = ui.io().display_size;
        let c = [w * 0.5, h * 0.5];
        let draw = ui.get_foreground_draw_list();
        let axis = if w < h { [0.0, 1.0] } else { [1.0, 0.0] };
        let point = |d: f32| [c[0] + d * axis[0], c[1] + d * axis[1]];
        let mut color = BLUE;
        color[3] = opacity;
        draw.add_line(point(-17.0), point(17.0), color)
            .thickness(4.0)
            .build();
        for offset in [-17.0, 17.0] {
            draw.add_circle(point(offset), 2.0, color)
                .filled(true)
                .build();
        }
    }

    pub(super) fn settings_page(&mut self, ui: &Ui) {
        let lang = self.language_draft;
        let [width, height] = ui.content_region_avail();
        let [gap, spacing] = ui.clone_style().item_spacing;
        let error = self.settings_error.map(|key| lang.text(key));
        let error_height = error.map_or(0.0, |text| {
            ui.calc_text_size_with_opts(text, false, width)[1] + spacing
        });
        // Only the fields scroll, so Save and Cancel stay reachable in the dock.
        let fields = (height - ACTION_HEIGHT - spacing - error_height).max(1.0);
        ui.child_window("preferences")
            .size([0.0, fields])
            .build(|| self.settings_fields(ui));
        if let Some(error) = error {
            let _color = ui.push_style_color(StyleColor::Text, [0.72, 0.12, 0.16, 1.0]);
            ui.text_wrapped(error);
        }
        let half = (width - gap) / 2.0;
        if settings_button(ui, half, false) {
            self.window_action = Some(WindowAction::CancelSettings);
        }
        ui.same_line();
        if settings_button(ui, half, true) {
            self.window_action = Some(WindowAction::SaveSettings);
        }
    }

    pub(super) fn hold_duration_field(&mut self, ui: &Ui) {
        const STEP_MS: u32 = 50;
        let (min, max) = HOLD_MS.into_inner();
        ui.text(self.language_draft.text(Text::HoldDuration));

        let style = ui.clone_style();
        let height = ui.frame_height();
        let radius = height * 0.32;
        let input_width = ui.calc_text_size("00000")[0] + 2.0 * style.frame_padding[0];
        let width = (ui.content_region_avail()[0]
            - input_width
            - ui.calc_text_size("ms")[0]
            - 2.0 * style.item_spacing[0])
            .max(2.0 * radius + 1.0);
        let [x, y] = ui.cursor_screen_pos();
        let left = x + radius;
        let travel = width - 2.0 * radius;
        ui.invisible_button("##hold-slider", [width, height]);
        pointer_on_hover(ui);
        let active = ui.is_item_active();
        if active {
            // Snap pointer edits only. Typed and saved values retain millisecond precision.
            let fraction = ((ui.io().mouse_pos[0] - left) / travel).clamp(0.0, 1.0);
            let steps = (max - min) / STEP_MS;
            let step = (fraction * steps as f32).round() as u32;
            self.hold_ms_draft = (min + step * STEP_MS).to_string();
        }
        ui.same_line();
        ui.set_next_item_width(input_width);
        ui.input_text("##hold-ms", &mut self.hold_ms_draft)
            .auto_select_all(true)
            .chars_decimal(true)
            .build();
        ui.same_line();
        ui.text_disabled("ms");

        // Draw after editing so a typed value moves the thumb in this frame.
        // Allow partial numbers while typing, but never commit them.
        let draft = self.draft_hold_ms();
        if draft.is_ok() && self.settings_error == Some(Text::InvalidHoldDuration) {
            self.settings_error = None;
        }
        let ms = draft.unwrap_or(self.settings.hold_to_delete_ms);
        let fraction = (ms - min) as f32 / (max - min) as f32;
        let mid = y + height * 0.5;
        let thumb = left + fraction * travel;
        let alpha = style.alpha;
        let draw = ui.get_window_draw_list();
        let track = |end, color| {
            draw.add_rect([left, mid - 3.0], [end, mid + 3.0], color)
                .rounding(3.0)
                .filled(true)
                .build();
        };
        track(left + travel, [0.16, 0.27, 0.46, 0.20 * alpha]);
        if thumb > left {
            track(thumb, [BLUE[0], BLUE[1], BLUE[2], alpha]);
        }
        draw.add_circle(
            [thumb, mid + 1.0],
            radius + 1.0,
            [0.1, 0.2, 0.4, 0.22 * alpha],
        )
        .filled(true)
        .build();
        let knob = if active {
            [0.88, 0.94, 1.0, alpha]
        } else {
            [1.0, 1.0, 1.0, alpha]
        };
        draw.add_circle([thumb, mid], radius, knob)
            .filled(true)
            .build();
    }

    pub fn draw_quick(&mut self, ui: &Ui) -> View {
        if self.quick.open {
            self.quick_entry(ui);
        }
        // Double Enter clears ImGui's editor during this frame. Start replaying
        // the previous frame before the cleared field can reach the screen.
        View::Quick {
            opacity: self.quick.opacity(std::time::Instant::now()),
            closing: !self.quick.open || self.window_action == Some(WindowAction::Added),
        }
    }

    fn quick_entry(&mut self, ui: &Ui) {
        use imgui::StyleVar;
        let [w, h] = ui.io().display_size;
        let base_line = ui.text_line_height();
        let _padding = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
        let _border = ui.push_style_var(StyleVar::FrameBorderSize(0.0));
        let _frame = ui.push_style_color(StyleColor::FrameBg, [0.0; 4]);
        ui.window("##quick-entry")
            .position([0.0, 0.0], Condition::Always)
            .size([w, h], Condition::Always)
            .no_decoration()
            .movable(false)
            .build(|| {
                const BUTTON: f32 = 40.0;
                let arrow_x = w - BUTTON - 16.0;
                let width = (arrow_x - 20.0).max(32.0);
                let [pad_x, pad_y] = ui.clone_style().frame_padding;
                let lines = self.draft.split('\n').take(VISIBLE_LINES).count() as f32;
                // Preserve the glass and arrow geometry. Fit the larger text
                // into the available space before the editor starts scrolling.
                let max_line = ((h - 2.0 * pad_y) / lines).floor().max(1.0);
                let scale = crate::fonts::quick_scale().min(max_line / base_line);
                ui.set_window_font_scale(scale);
                let text_height = ui.text_line_height() * lines;
                let inset = ((h - text_height) * 0.5 - pad_y).max(0.0).floor();
                ui.set_cursor_pos([12.0, inset]);
                let content = {
                    let _disabled = ui.begin_disabled(self.retry_quick);
                    self.editor(ui, [width, h - 2.0 * inset])
                };
                if self.draft.is_empty() {
                    let (color, hint) = if self.retry_quick {
                        (
                            [0.68, 0.12, 0.14, 1.0],
                            self.language().text(Text::RetryEntry),
                        )
                    } else {
                        (
                            [0.28, 0.36, 0.48, 0.90],
                            self.language().text(Text::Placeholder),
                        )
                    };
                    let available = (width - 2.0 * pad_x).max(1.0);
                    let fit = (available / ui.calc_text_size(hint)[0]).min(1.0);
                    ui.set_window_font_scale(scale * fit);
                    let y = ((h - ui.text_line_height()) * 0.5).floor();
                    ui.get_window_draw_list().add_text([25.0, y], color, hint);
                }
                ui.set_cursor_pos([arrow_x, (h - BUTTON) / 2.0]);
                let add = icon_button(ui, "##submit", Icon::Submit, BUTTON);
                self.submit_quick(content, add);
            });
    }
}
