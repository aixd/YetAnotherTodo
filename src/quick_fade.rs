use std::time::{Duration, Instant};

const ENTER: Duration = Duration::from_millis(160);
const EXIT: Duration = Duration::from_millis(120);

// Input stops immediately on dismissal. The native surface stays visible
// until the last frame has faded out, even when the list is a sleeping tab.
#[derive(Default)]
pub(super) struct QuickFade {
    pub open: bool,
    started: Option<Instant>,
    from: f32,
}

impl QuickFade {
    pub fn visible(&self) -> bool {
        self.started.is_some()
    }

    pub fn set(&mut self, open: bool, now: Instant) {
        if self.open != open {
            // Reverse from the current position without flashing on rapid reuse.
            self.from = self.progress(now);
            self.open = open;
            self.started = Some(now);
        }
    }

    fn progress(&self, now: Instant) -> f32 {
        let Some(start) = self.started else {
            return 0.0;
        };
        let elapsed = now.saturating_duration_since(start);
        if self.open {
            (self.from + elapsed.div_duration_f32(ENTER)).min(1.0)
        } else {
            (self.from - elapsed.div_duration_f32(EXIT)).max(0.0)
        }
    }

    pub fn opacity(&self, now: Instant) -> f32 {
        let t = self.progress(now);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn finish_close(&mut self, now: Instant) -> bool {
        if !self.open && self.visible() && self.progress(now) == 0.0 {
            self.started = None;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_accepts_input_while_opening_and_hides_once_after_fading() {
        let now = Instant::now();
        let mut fade = QuickFade::default();
        assert!(!fade.visible() && !fade.finish_close(now));
        fade.set(true, now);
        assert!(fade.open && fade.visible());
        assert_eq!(fade.opacity(now), 0.0);
        assert_eq!(fade.opacity(now + ENTER / 2), 0.5);
        let end = now + ENTER;
        assert_eq!(fade.opacity(end), 1.0);
        fade.set(false, end);
        assert!(!fade.open && fade.visible());
        assert_eq!(fade.opacity(end + EXIT / 2), 0.5);
        assert!(!fade.finish_close(end + EXIT - Duration::from_millis(1)));
        assert!(fade.finish_close(end + EXIT));
        assert!(!fade.visible() && !fade.finish_close(end + EXIT));
    }

    #[test]
    fn shortcut_reverses_a_fade_and_repeated_requests_do_not_restart_it() {
        let start = Instant::now();
        let mut fade = QuickFade::default();
        fade.set(true, start);
        fade.set(true, start + ENTER / 4);
        let dismiss = start + ENTER / 2;
        fade.set(false, dismiss);
        assert_eq!(fade.opacity(dismiss), 0.5);
        let reopen = dismiss + EXIT / 4;
        let before = fade.opacity(reopen);
        assert!(before > 0.0 && before < 0.5);
        fade.set(true, reopen);
        assert_eq!(fade.opacity(reopen), before);
        assert!(!fade.finish_close(dismiss + EXIT));
        assert_eq!(fade.opacity(reopen + ENTER), 1.0);
    }
}
