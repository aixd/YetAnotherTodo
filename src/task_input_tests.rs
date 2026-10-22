use super::TaskInput;

#[test]
fn single_enter_inserts_line_break_and_second_submits_without_delimiter() {
    let mut input = TaskInput::default();
    assert_eq!(input.update("Read Rust\n", 10, false, true), None);
    assert_eq!(input.update("Read Rust\n", 10, false, false), None);
    assert_eq!(
        input.update("Read Rust\n\n", 11, false, true),
        Some("Read Rust".into())
    );
    assert!(input.first_enter.is_none());
}

#[test]
fn typing_between_enters_keeps_internal_lines() {
    let mut input = TaskInput::default();
    input.update("First\n", 6, false, true);
    input.update("First\n第二行", "First\n第二行".len(), false, false);
    let content = "First\n第二行\n";
    assert_eq!(input.update(content, content.len(), false, true), None);
    let content = "First\n第二行\n\n";
    assert_eq!(
        input.update(content, content.len(), false, true),
        Some("First\n第二行".into())
    );
}

#[test]
fn pasted_blank_lines_are_content_and_do_not_submit() {
    let mut input = TaskInput::default();
    let pasted = "First\n\nSecond\n\n";
    assert_eq!(input.update(pasted, pasted.len(), false, false), None);
    let first = format!("{pasted}\n");
    assert_eq!(input.update(&first, first.len(), false, true), None);
    let second = format!("{first}\n");
    assert_eq!(
        input.update(&second, second.len(), false, true),
        Some("First\n\nSecond".into())
    );
}

#[test]
fn moving_cursor_or_selecting_text_breaks_the_sequence() {
    let mut input = TaskInput::default();
    input.update("First\n", 6, false, true);
    input.update("First\n", 5, false, false);
    assert_eq!(input.update("First\n\n", 7, false, true), None);
    input.update("First\n\n", 7, true, false);
    assert_eq!(input.update("First\n\n\n", 8, false, true), None);
}

#[test]
fn held_enter_and_programmatic_newlines_do_not_submit() {
    let mut input = TaskInput::default();
    input.update("First\n", 6, false, true);
    assert_eq!(input.update("First\n\n", 7, false, false), None);
    assert!(input.first_enter.is_none());
    assert_eq!(input.update("First\n\n\n", 8, false, true), None);
}

#[test]
fn focus_or_ime_reset_requires_a_new_pair_of_enters() {
    let mut input = TaskInput::default();
    input.update("中文\n", 7, false, true);
    input.reset();
    assert_eq!(input.update("中文\n\n", 8, false, true), None);
    assert_eq!(
        input.update("中文\n\n\n", 9, false, true),
        Some("中文".into())
    );
}

#[test]
fn submitting_in_middle_of_unicode_content_preserves_both_sides() {
    let mut input = TaskInput::default();
    input.update("中文\n尾部\nNext", 7, false, true);
    assert_eq!(
        input.update("中文\n\n尾部\nNext", 8, false, true),
        Some("中文尾部\nNext".into())
    );
}

#[test]
fn blank_input_and_invalid_utf8_cursor_positions_do_not_submit() {
    let mut input = TaskInput::default();
    for text in ["\n", "\n\n", " \n\n", "\u{3000}\n\n"] {
        assert_eq!(input.update(text, text.len(), false, true), None);
    }
    input.update("中文\n", 7, false, true);
    assert_eq!(input.update("中文\n", 1, false, true), None);
    assert!(input.first_enter.is_none());
    assert_eq!(input.update("中文", usize::MAX, false, true), None);
}
