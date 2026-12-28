use super::*;

const AREA: Rect = Rect {
    x: -1920,
    y: 40,
    w: 1920,
    h: 1040,
};
const LIST: Rect = Rect {
    x: -1500,
    y: 240,
    w: 860,
    h: 560,
};

fn dock(window: Rect, now: Instant) -> Dock {
    Dock::snap(AREA, window, (860, 560), 1.0, now).unwrap()
}

#[test]
fn centering_and_snap_threshold_respect_scale_and_negative_origins() {
    assert_eq!(
        AREA.centered(840, 306),
        Rect {
            x: -1380,
            y: 407,
            w: 840,
            h: 306
        }
    );
    let near = Rect {
        x: AREA.x + 36,
        ..LIST
    };
    let t = Instant::now();
    assert!(Dock::snap(AREA, near, (860, 560), 1.0, t).is_none());
    let dock = Dock::snap(AREA, near, (860, 560), 1.5, t).unwrap();
    assert_eq!(dock.rect(t + SLIDE).w, 33);
}

#[test]
fn every_edge_shrinks_to_a_reachable_handle_and_expands_inside_the_work_area() {
    let t = Instant::now();
    for window in [
        Rect { x: AREA.x, ..LIST },
        Rect { x: -LIST.w, ..LIST },
        Rect { y: AREA.y, ..LIST },
        Rect {
            y: 1080 - LIST.h,
            ..LIST
        },
    ] {
        let mut dock = dock(window, t);
        let tab = dock.rect(t + SLIDE);
        let edge = Edge::nearest(AREA, window, 0).unwrap();
        assert_eq!(Edge::nearest(AREA, tab, 0), Some(edge));
        assert_eq!(tab.w * tab.h, 22 * 84);
        assert_eq!(dock.rect(t), window);
        let mid = dock.rect(t + SLIDE / 2);
        assert!(mid.w > tab.w && mid.w < window.w);
        dock.hover(true, t + SLIDE);
        for i in 0..=20 {
            let r = dock.rect(t + SLIDE + SLIDE * i / 20);
            assert_eq!(Edge::nearest(AREA, r, 0), Some(edge));
            assert!(AREA.contains((r.x, r.y)));
            assert!(AREA.contains((r.x + r.w - 1, r.y + r.h - 1)));
        }
        assert!(dock.showing_list(t + SLIDE * 2));
        assert_eq!(dock.rect(t + SLIDE * 2), window);
    }
}

#[test]
fn expanded_panel_uses_the_original_client_size_without_applying_dpi_twice() {
    let t = Instant::now();
    let window = Rect {
        x: AREA.x + 10,
        y: 100,
        w: 831,
        h: 890,
    };
    // The decorated outer bounds can be larger than the saved client area.
    let mut dock = Dock::snap(AREA, window, (811, 841), 1.5, t).unwrap();
    dock.hover(true, t + SLIDE);
    let panel = dock.rect(t + SLIDE * 2);
    assert_eq!((panel.w, panel.h), (811, 841));
    assert_eq!(panel.x, AREA.x);
    assert_eq!(panel.y, window.y + (window.h - panel.h) / 2);
    assert_eq!(dock.restore_size, (811, 841));
}

#[test]
fn oversized_panel_fits_the_work_area_without_losing_its_restore_size() {
    let t = Instant::now();
    let window = Rect {
        w: 2000,
        h: 1200,
        ..AREA
    };
    let mut dock = Dock::snap(AREA, window, (2000, 1200), 1.0, t).unwrap();
    dock.reveal_added(t + SLIDE);
    assert_eq!(dock.rect(t + SLIDE * 2), AREA);
    assert_eq!(dock.restore_size, (2000, 1200));
}

#[test]
fn leaving_briefly_keeps_panel_open_and_leaving_for_good_retracts_it() {
    let t = Instant::now();
    let mut dock = dock(Rect { x: -860, ..LIST }, t);
    dock.hover(true, t + SLIDE);
    let shown = t + SLIDE * 2;
    dock.hover(false, shown);
    dock.hover(true, shown + LEAVE_DELAY / 2);
    let reentered = shown + LEAVE_DELAY;
    dock.tick(reentered);
    assert!(dock.showing_list(reentered));
    dock.hover(false, reentered);
    let hiding = reentered + LEAVE_DELAY;
    dock.tick(hiding);
    assert_eq!(dock.rect(hiding), dock.panel);
    assert_eq!(dock.rect(hiding + SLIDE), dock.tab);
}

#[test]
fn new_task_reveals_the_docked_list_without_permanently_opening_it() {
    let t = Instant::now();
    let mut dock = dock(Rect { y: AREA.y, ..LIST }, t);
    dock.reveal_added(t + SLIDE);
    assert!(dock.showing_list(t + SLIDE * 2));
    let later = t + Duration::from_secs(3);
    dock.tick(later);
    assert_eq!(dock.rect(later + SLIDE), dock.tab);
}

#[test]
fn pointer_leave_finishes_retraction_in_280ms_without_speeding_up_expansion() {
    let start = Instant::now();
    let mut dock = dock(Rect { x: AREA.x, ..LIST }, start);
    let enter = start + SLIDE;
    dock.hover(true, enter);
    assert!(dock.animating(enter + Duration::from_millis(200)));
    let leave = enter + SLIDE;
    dock.hover(false, leave);
    dock.tick(leave + Duration::from_millis(119));
    assert!(dock.showing_list(leave + Duration::from_millis(119)));
    let closing = leave + Duration::from_millis(120);
    dock.tick(closing);
    assert!(dock.animating(closing));
    assert_eq!(dock.list_alpha(closing + Duration::from_millis(50)), 0.0);
    let end = leave + Duration::from_millis(280);
    assert_eq!(dock.rect(end), dock.tab);
    assert!(!dock.animating(end));
}

#[test]
fn entering_settings_reverses_a_retraction_and_waits_for_the_user_to_leave() {
    let start = Instant::now();
    let mut dock = dock(Rect { x: AREA.x, ..LIST }, start);
    dock.hover(true, start + SLIDE);
    let leave = start + SLIDE * 2;
    dock.hover(false, leave);
    dock.tick(leave + LEAVE_DELAY);
    let open = leave + LEAVE_DELAY + Duration::from_millis(20);
    let before = dock.rect(open);
    dock.keep_open(open);
    assert_eq!(dock.rect(open), before);
    let later = open + Duration::from_secs(5);
    dock.keep_open(later);
    assert_eq!(dock.rect(later), dock.panel);
    dock.hover(true, later);
    dock.tick(later + LEAVE_DELAY);
    assert!(dock.showing_list(later + LEAVE_DELAY));
}

#[test]
fn returning_before_the_short_leave_deadline_preserves_the_expanded_list() {
    let start = Instant::now();
    let mut dock = dock(Rect { x: AREA.x, ..LIST }, start);
    dock.hover(true, start + SLIDE);
    let leave = start + SLIDE * 2;
    dock.hover(false, leave);
    dock.hover(true, leave + Duration::from_millis(100));
    let later = leave + Duration::from_secs(1);
    dock.tick(later);
    assert!(dock.showing_list(later));
}
