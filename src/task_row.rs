use super::{Task, panels};
use imgui::{MouseButton, StyleColor, StyleVar, Ui};
use std::time::{Duration, Instant};

pub(super) const SHATTER: Duration = Duration::from_millis(360);
const PAD: f32 = 4.0;
const LETTER_FADE_END: f32 = 0.48;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Phase {
    Idle,
    Filling(f32),
    Breaking(f32),
    Gone,
}

pub(super) enum RowAction {
    Toggle(bool),
    Press,
}

impl Task {
    pub(super) fn phase(&self, now: Instant) -> Phase {
        let Some((start, delay)) = self.removal else {
            return Phase::Idle;
        };
        let elapsed = now.saturating_duration_since(start);
        if elapsed < delay {
            Phase::Filling(elapsed.div_duration_f32(delay))
        } else if elapsed < delay + SHATTER {
            Phase::Breaking((elapsed - delay).div_duration_f32(SHATTER))
        } else {
            Phase::Gone
        }
    }

    pub(super) fn draw_row(&self, ui: &Ui, phase: Phase, divider: bool) -> Option<RowAction> {
        if phase == Phase::Gone {
            return None;
        }
        let _id = ui.push_id_usize(self.id);
        let style = ui.clone_style();
        let [gap, spacing] = style.item_spacing;
        let origin @ [x, y] = ui.cursor_screen_pos();
        let width = ui.content_region_avail()[0].max(1.0);
        let box_size = ui.frame_height();
        let indent = PAD + box_size + gap;
        let wrap = (width - indent - PAD).max(1.0);
        let text_height = ui.calc_text_size_with_opts(&self.title, false, wrap)[1];
        let height = box_size.max(text_height) + 2.0 * PAD;
        let end = [x + width, y + height];
        let t = match phase {
            Phase::Breaking(t) => t,
            _ => 0.0,
        };
        // Close the space only after the letters have dispersed.
        let collapse = ((t - LETTER_FADE_END) / (1.0 - LETTER_FADE_END)).max(0.0);
        let space = 1.0 - collapse * collapse * (3.0 - 2.0 * collapse);
        let mut action = None;
        if ui.is_rect_visible([x, y - spacing], end) {
            if divider {
                let mid = y - spacing / 2.0;
                ui.get_window_draw_list()
                    .add_line(
                        [x + PAD, mid],
                        [end[0] - PAD, mid],
                        [1.0, 1.0, 1.0, 0.64 * style.alpha * space],
                    )
                    .build();
            }
            match phase {
                Phase::Filling(fraction) => {
                    let draw = ui.get_window_draw_list();
                    draw.with_clip_rect_intersect(origin, [x + width * fraction, end[1]], || {
                        draw.add_rect(origin, end, [0.14, 0.31, 0.54, 0.20 * style.alpha])
                            .rounding(11.0)
                            .filled(true)
                            .build();
                    });
                }
                Phase::Breaking(t) => shards(ui, origin, [width, height], t, self.id, style.alpha),
                _ => {}
            }

            if t < LETTER_FADE_END {
                let breaking = matches!(phase, Phase::Breaking(_));
                let _fade =
                    ui.push_style_var(StyleVar::Alpha(style.alpha * (1.0 - t / LETTER_FADE_END)));
                ui.set_cursor_screen_pos([x + PAD, y + ((height - box_size) / 2.0).floor()]);
                let mut done = self.done;
                {
                    let _lock = ui.begin_disabled(breaking);
                    if ui.checkbox("##done", &mut done) {
                        action = Some(RowAction::Toggle(done));
                    }
                    panels::pointer_on_hover(ui);
                }
                ui.set_cursor_screen_pos([x + indent, y + ((height - text_height) / 2.0).floor()]);
                let _color = self
                    .done
                    .then(|| ui.push_style_color(StyleColor::Text, [0.18, 0.26, 0.38, 1.0]));
                let _wrap = ui.push_text_wrap_pos_with_pos(ui.cursor_pos()[0] + wrap);
                if breaking {
                    scatter_text(ui, &self.title, t, self.id);
                } else {
                    ui.text(&self.title);
                    if ui.is_mouse_clicked(MouseButton::Left)
                        && ui.is_window_hovered()
                        && ui.is_mouse_hovering_rect([x + indent, y], end)
                        && !ui.is_any_item_active()
                    {
                        action = Some(RowAction::Press);
                    }
                }
            }
        }
        // Reserve the same height for checked, unchecked and clipped rows.
        ui.set_cursor_screen_pos(origin);
        let _spacing = ui.push_style_var(StyleVar::ItemSpacing([gap, spacing * space]));
        ui.dummy([width, height * space]);
        action
    }
}

// Reuse the same fracture pattern and velocity for a piece across frames.
fn variation(seed: usize) -> [f32; 3] {
    let bits = (seed as u32).wrapping_mul(0x9e37_79b9);
    let [a, b, c, d] = bits.to_le_bytes();
    [a ^ c, b ^ d, c ^ d].map(|byte| f32::from(byte) / 255.0 - 0.5)
}

// Rotate around the piece's own center. Gravity pulls the pieces back down
// after a short upward impulse.
fn motion(center: [f32; 2], seed: usize, t: f32) -> impl Fn([f32; 2]) -> [f32; 2] {
    let [vx, vy, spin] = variation(seed);
    let dx = vx * 64.0 * t;
    let dy = (72.0 * t - 42.0 - 54.0 * vy) * t;
    let (sin, cos) = (spin * 6.0 * t).sin_cos();
    let size = 1.0 - t * t;
    move |[x, y]| {
        let (u, v) = (x - center[0], y - center[1]);
        [
            center[0] + dx + size * (u * cos - v * sin),
            center[1] + dy + size * (v * cos + u * sin),
        ]
    }
}

fn shards(ui: &Ui, [x, y]: [f32; 2], [w, h]: [f32; 2], t: f32, id: usize, alpha: f32) {
    let draw = ui.get_window_draw_list();
    // Neighbors share irregular fracture points. Cap the mesh even
    // when a long multiline task extends far beyond the scroll viewport.
    let cols = (w / 30.0).round().clamp(1.0, 32.0) as usize;
    let rows = (h / 22.0).round().clamp(1.0, 24.0) as usize;
    let point = |i: usize, j: usize| {
        let [dx, dy, _] = variation(id + i + j * (cols + 1));
        let u = if i == 0 || i == cols { 0.0 } else { dx * 0.54 };
        let v = if j == 0 || j == rows { 0.0 } else { dy * 0.54 };
        [
            x + w * (i as f32 + u) / cols as f32,
            y + h * (j as f32 + v) / rows as f32,
        ]
    };
    let fade = alpha * (1.0 - t) * (1.0 - t * t);
    for j in 0..rows {
        for i in 0..cols {
            let mut cell = [
                point(i, j),
                point(i + 1, j),
                point(i + 1, j + 1),
                point(i, j + 1),
            ];
            if variation(id + j * cols + i)[2] > 0.0 {
                cell.rotate_left(1);
            }
            let [a, b, c, d] = cell;
            for (k, [p, q, r]) in [[a, b, c], [c, d, a]].into_iter().enumerate() {
                let seed = id + 2 * (j * cols + i) + k;
                let center = [(p[0] + q[0] + r[0]) / 3.0, (p[1] + q[1] + r[1]) / 3.0];
                let [p, q, r] = [p, q, r].map(motion(center, seed, t));
                let tint = [0.14, 0.31, 0.54, (0.17 + (seed % 5) as f32 * 0.022) * fade];
                draw.add_triangle(p, q, r, tint).filled(true).build();
                draw.add_line(r, p, [1.0, 1.0, 1.0, 0.36 * fade]).build();
            }
        }
    }
}

fn scatter_text(ui: &Ui, title: &str, t: f32, id: usize) {
    // Let ImGui wrap and clip the actual title, then move each visible glyph
    // as one piece. This preserves the exact line breaks for Chinese and Latin.
    // SAFETY: the active window owns this draw list for the whole call.
    let list = unsafe { imgui::sys::igGetWindowDrawList() };
    let start = unsafe { (*list).VtxBuffer.Size as usize };
    ui.text(title);
    // SAFETY: reacquire the buffer after text may have reallocated it. Only
    // touch the appended vertices, with no ImGui calls while borrowed.
    let vertices = unsafe {
        let buffer = &(*list).VtxBuffer;
        if buffer.Size as usize <= start {
            return;
        }
        std::slice::from_raw_parts_mut(buffer.Data.add(start), buffer.Size as usize - start)
    };
    let (glyphs, _) = vertices.as_chunks_mut::<4>();
    for (i, glyph) in glyphs.iter_mut().enumerate() {
        let (a, c) = (glyph[0].pos, glyph[2].pos);
        let transform = motion([(a.x + c.x) / 2.0, (a.y + c.y) / 2.0], id + i, t);
        for vertex in glyph {
            vertex.pos = transform([vertex.pos.x, vertex.pos.y]).into();
        }
    }
}
