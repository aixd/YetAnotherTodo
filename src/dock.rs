use std::time::{Duration, Instant};

const SLIDE: Duration = Duration::from_millis(280);
const LEAVE_DELAY: Duration = Duration::from_millis(120);
const RETRACT: Duration = Duration::from_millis(160);

/// All geometry is in physical desktop pixels, including negative monitor origins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn centered(self, width: i32, height: i32) -> Self {
        let w = width.min(self.w);
        let h = height.min(self.h);
        Self {
            x: self.x + (self.w - w) / 2,
            y: self.y + (self.h - h) / 2,
            w,
            h,
        }
    }

    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }

    fn interpolate(self, to: Self, t: f32) -> Self {
        let mix = |a: i32, b: i32| a + ((b - a) as f32 * t).round() as i32;
        Self {
            x: mix(self.x, to.x),
            y: mix(self.y, to.y),
            w: mix(self.w, to.w),
            h: mix(self.h, to.h),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    fn nearest(area: Rect, window: Rect, threshold: i32) -> Option<Self> {
        // A window dragged partly off screen also counts as touching the edge.
        [
            (window.x - area.x, Self::Left),
            (area.x + area.w - window.x - window.w, Self::Right),
            (window.y - area.y, Self::Top),
            (area.y + area.h - window.y - window.h, Self::Bottom),
        ]
        .into_iter()
        .min_by_key(|(distance, _)| *distance)
        .filter(|(distance, _)| *distance <= threshold)
        .map(|(_, edge)| edge)
    }

    fn align(self, area: Rect, anchor: Rect, width: i32, height: i32) -> Rect {
        let mut r = area.centered(width, height);
        r.x = (anchor.x + (anchor.w - r.w) / 2).clamp(area.x, area.x + area.w - r.w);
        r.y = (anchor.y + (anchor.h - r.h) / 2).clamp(area.y, area.y + area.h - r.h);
        match self {
            Self::Left => r.x = area.x,
            Self::Right => r.x = area.x + area.w - r.w,
            Self::Top => r.y = area.y,
            Self::Bottom => r.y = area.y + area.h - r.h,
        }
        r
    }
}

pub struct Dock {
    pub area: Rect,
    pub restore_size: (u32, u32),
    tab: Rect,
    panel: Rect,
    from: Rect,
    started: Instant,
    duration: Duration,
    open: bool,
    hide_at: Option<Instant>,
    hovered: bool,
}

impl Dock {
    pub fn snap(
        area: Rect,
        window: Rect,
        restore_size: (u32, u32),
        scale: f64,
        now: Instant,
    ) -> Option<Self> {
        let px = |v: f64| (v * scale).round() as i32;
        let edge = Edge::nearest(area, window, px(24.0))?;
        let (w, h) = match edge {
            Edge::Left | Edge::Right => (22.0, 84.0),
            Edge::Top | Edge::Bottom => (84.0, 22.0),
        };
        let tab = edge.align(area, window, px(w), px(h));
        // The pre-dock client size is already in physical pixels. Align to
        // the original window so rounding the tab cannot shift odd sizes.
        let (width, height) = restore_size;
        let panel = edge.align(area, window, width as i32, height as i32);
        Some(Self {
            area,
            restore_size,
            tab,
            panel,
            from: window,
            started: now,
            duration: SLIDE,
            open: false,
            hide_at: None,
            hovered: false,
        })
    }

    pub fn animating(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) < self.duration
    }

    fn progress(&self, now: Instant) -> f32 {
        (now.saturating_duration_since(self.started).as_secs_f32() / self.duration.as_secs_f32())
            .min(1.0)
    }

    pub fn rect(&self, now: Instant) -> Rect {
        let t = self.progress(now);
        if self.open {
            // A small overshoot gives the panel a springy finish. Keep it on the display.
            let u = t - 1.0;
            let progress = 1.0 + 2.1 * u.powi(3) + 1.1 * u.powi(2);
            let mut r = self.from.interpolate(self.panel, progress);
            r.w = r.w.min(self.area.w);
            r.h = r.h.min(self.area.h);
            r.x = r.x.clamp(self.area.x, self.area.x + self.area.w - r.w);
            r.y = r.y.clamp(self.area.y, self.area.y + self.area.h - r.h);
            r
        } else {
            self.from.interpolate(self.tab, t * t * (3.0 - 2.0 * t))
        }
    }

    pub fn showing_list(&self, now: Instant) -> bool {
        self.open && !self.animating(now)
    }

    // Fade the list while there is still room for the controls, then let the
    // small grip take over. Do not squeeze the text into a narrow column.
    pub fn list_alpha(&self, now: Instant) -> f32 {
        let t = self.progress(now);
        if self.open {
            ((t - 0.28) / 0.42).clamp(0.0, 1.0)
        } else {
            (1.0 - t / 0.25).max(0.0)
        }
    }

    fn transition(&mut self, open: bool, now: Instant) {
        if open != self.open {
            self.from = self.rect(now);
            self.started = now;
            self.duration = if open { SLIDE } else { RETRACT };
            self.open = open;
        }
    }

    pub fn hover(&mut self, inside: bool, now: Instant) {
        self.hovered = inside;
        if inside {
            // Ignore enter events caused by the shrinking window passing under the pointer.
            if self.open || !self.animating(now) {
                self.transition(true, now);
                self.hide_at = None;
            }
        } else if self.open {
            let deadline = now + LEAVE_DELAY;
            self.hide_at = Some(self.hide_at.map_or(deadline, |at| at.min(deadline)));
        }
    }

    pub fn keep_open(&mut self, now: Instant) {
        // Opening settings during a dock animation must finish the expansion.
        self.transition(true, now);
        if !self.hovered {
            self.hide_at = Some(now + LEAVE_DELAY);
        }
    }

    pub fn reveal_added(&mut self, now: Instant) {
        self.transition(true, now);
        self.hide_at = Some(now + Duration::from_millis(1800));
    }

    pub fn tick(&mut self, now: Instant) {
        if self.hide_at.is_some_and(|deadline| now >= deadline) && !self.hovered {
            self.transition(false, now);
            self.hide_at = None;
        }
    }
}

#[cfg(test)]
#[path = "dock_tests.rs"]
mod tests;
