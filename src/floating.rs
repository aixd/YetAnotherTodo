use crate::{
    desktop,
    dock::{Dock, Rect},
};
use glium::winit::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::WindowEvent,
    window::{ResizeDirection, Window},
};
use std::time::Instant;

pub const MIN_LIST_SIZE: LogicalSize<f64> = LogicalSize::new(360.0, 360.0);

struct Resize {
    start: (i32, i32),
    size: PhysicalSize<u32>,
}

impl Resize {
    fn size_at(&self, (x, y): (i32, i32), scale: f64) -> PhysicalSize<u32> {
        let min = MIN_LIST_SIZE.to_physical::<u32>(scale);
        PhysicalSize::new(
            self.size
                .width
                .saturating_add_signed(x - self.start.0)
                .max(min.width),
            self.size
                .height
                .saturating_add_signed(y - self.start.1)
                .max(min.height),
        )
    }
}

#[derive(Default)]
pub struct Floating {
    pub dock: Option<Dock>,
    drag: Option<(Rect, (i32, i32))>,
    resize: Option<Resize>,
    native_move: bool,
    last_rect: Option<Rect>,
}

impl Floating {
    pub fn pause(&mut self) {
        self.drag = None;
        self.resize = None;
        self.native_move = false;
    }

    pub fn event(&mut self, window: &Window, event: &WindowEvent, now: Instant) {
        if matches!(event, WindowEvent::Focused(false)) {
            self.pause();
        }
        if let Some(dock) = &mut self.dock {
            match event {
                WindowEvent::CursorEntered { .. } | WindowEvent::CursorMoved { .. } => {
                    dock.hover(true, now)
                }
                WindowEvent::CursorLeft { .. } => dock.hover(false, now),
                _ => {}
            }
        } else if matches!(event, WindowEvent::Moved(_))
            && self.drag.is_none()
            && self.resize.is_none()
            && window.is_decorated()
            && desktop::pointer().is_some_and(|(_, down)| down)
        {
            // On macOS and X11 users can also move the native title bar.
            self.native_move = true;
        }
    }

    pub fn start_resize(&mut self, window: &Window) {
        self.pause();
        if let Some((start, true)) = desktop::pointer() {
            // The custom Windows frame has no native sizing border.
            self.resize = Some(Resize {
                start,
                size: window.inner_size(),
            });
        } else {
            let _ = window.drag_resize_window(ResizeDirection::SouthEast);
        }
    }

    pub fn start_drag(&mut self, window: &Window) {
        if let (Some(rect), Some((point, true))) = (desktop::bounds(window), desktop::pointer()) {
            self.drag = Some((rect, point));
        } else if window.outer_position().is_err() {
            // Wayland delegates positioning to the compositor.
            let _ = window.drag_window();
        }
    }

    fn snap(&mut self, window: &Window, now: Instant) {
        if window.is_maximized() || self.dock.is_some() {
            return;
        }
        let Some((area, scale)) = desktop::area(window, false) else {
            return;
        };
        let Some(rect) = desktop::bounds(window) else {
            return;
        };
        if let Some(dock) = Dock::snap(area, rect, window.inner_size().into(), scale, now) {
            // Override the system's normal minimum tracking width for a thin tab.
            window.set_min_inner_size(Some(PhysicalSize::new(1, 1)));
            window.set_decorations(false);
            window.set_resizable(false);
            self.dock = Some(dock);
        }
    }

    fn undock(&mut self, window: &Window) {
        if let Some(dock) = self.dock.take() {
            self.last_rect = None;
            window.set_decorations(!cfg!(target_os = "windows"));
            window.set_resizable(true);
            window.set_min_inner_size(Some(MIN_LIST_SIZE));
            let (w, h) = dock.restore_size;
            let rect = dock.area.centered(w as i32, h as i32);
            let _ = window.request_inner_size(PhysicalSize::new(w, h));
            window.set_outer_position(PhysicalPosition::new(rect.x, rect.y));
        }
    }

    pub fn tick(
        &mut self,
        window: &Window,
        now: Instant,
        editing_settings: bool,
        docking_enabled: bool,
    ) {
        if !docking_enabled {
            self.undock(window);
        }
        let can_snap = docking_enabled && !editing_settings;
        if let Some(resize) = &self.resize {
            if let Some((point, down)) = desktop::pointer() {
                let size = resize.size_at(point, window.scale_factor());
                if size != window.inner_size() {
                    let _ = window.request_inner_size(size);
                }
                if !down {
                    self.resize = None;
                }
            } else {
                self.resize = None;
            }
        } else if let Some((rect, start)) = self.drag {
            if let Some((p, down)) = desktop::pointer() {
                let (dx, dy) = (p.0 - start.0, p.1 - start.1);
                if dx.abs().max(dy.abs()) > 3 {
                    self.undock(window);
                    window.set_outer_position(PhysicalPosition::new(rect.x + dx, rect.y + dy));
                }
                if !down {
                    self.drag = None;
                    if can_snap && dx.abs().max(dy.abs()) > 3 {
                        self.snap(window, now);
                    }
                }
            } else {
                self.drag = None;
            }
        } else if self.native_move && !desktop::pointer().is_some_and(|(_, down)| down) {
            self.native_move = false;
            if can_snap {
                self.snap(window, now);
            }
        }
        if let Some(dock) = &mut self.dock {
            if editing_settings {
                dock.keep_open(now);
            } else {
                dock.tick(now);
            }
            let rect = dock.rect(now);
            if self.last_rect != Some(rect) {
                desktop::place(window, rect);
                self.last_rect = Some(rect);
                window.request_redraw();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn corner_drag_scales_the_minimum_but_keeps_screen_deltas_in_physical_pixels() {
        let resize = Resize {
            start: (-510, 850),
            size: PhysicalSize::new(810, 840),
        };
        assert_eq!(
            resize.size_at((-460, 835), 1.5),
            PhysicalSize::new(860, 825)
        );
        assert_eq!(resize.size_at((-1600, 0), 1.5), PhysicalSize::new(540, 540));
        assert_eq!(resize.size_at((-510, 0), 1.0), PhysicalSize::new(810, 360));
        assert_eq!(resize.size_at(resize.start, 1.5), resize.size);
    }

    #[test]
    fn pausing_for_settings_cancels_drag_and_keeps_the_panel_under_the_pointer() {
        let now = Instant::now();
        let area = Rect {
            x: 0,
            y: 0,
            w: 1200,
            h: 900,
        };
        let window = Rect {
            w: 540,
            h: 560,
            ..area
        };
        let mut dock = Dock::snap(area, window, (540, 560), 1.0, now).unwrap();
        let tab = dock.rect(now + Duration::from_secs(1));
        dock.hover(true, now + Duration::from_secs(1));
        let open = now + Duration::from_secs(2);
        let mut floating = Floating {
            dock: Some(dock),
            drag: Some((window, (127, 37))),
            native_move: true,
            ..Default::default()
        };
        floating.pause();
        assert!(floating.drag.is_none() && !floating.native_move);
        let dock = floating.dock.as_mut().unwrap();
        let resume = open + Duration::from_secs(20);
        assert!(dock.showing_list(resume));
        dock.tick(resume);
        assert!(dock.showing_list(resume));
        dock.hover(false, resume);
        dock.tick(resume + Duration::from_secs(1));
        assert_eq!(dock.rect(resume + Duration::from_secs(2)), tab);
    }
}
