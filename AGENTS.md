# Repository Guidelines

## Project Structure & Module Organization

This Rust 2024 desktop app uses Dear ImGui, Winit, and Glium. Start in
`src/main.rs` for window setup and the event loop. Edit `src/app.rs` for task
state, rendering, and JSON persistence. Within `src/`, `task_input.rs` handles
multiline editing, `ime.rs` handles text composition, and `settings.rs` and
`shortcut.rs` manage preferences and global shortcuts.

Keep Noto Sans SC and its license together in `assets/fonts/`. The app embeds
both through `src/fonts.rs` so Chinese text works without installed fonts.

## Build, Test, and Development Commands

Use stable Rust and install the platform prerequisites listed in `README.md`.
Run these commands from the repository root.

- `cargo build --release --locked` builds an optimized executable using `Cargo.lock`.
- `cargo run --release --locked` launches the app in a graphical session.
- `cargo test --locked` runs the headless unit tests.
- `cargo fmt --check` checks formatting with rustfmt.
- `cargo clippy --locked --all-targets -- -D warnings` lints all targets and treats warnings as errors.

## Coding Style & Naming Conventions

Use four spaces per indentation level and run `cargo fmt` to apply formatting.
Use `snake_case` for modules, functions, and variables, `UpperCamelCase` for
types such as `TodoApp`, and `SCREAMING_SNAKE_CASE` for constants.

## Testing Guidelines

Use Rust’s built-in `#[test]` harness. Follow the module’s existing layout,
either inline under `#[cfg(test)]` or in a sibling file such as
`src/task_input_tests.rs`. Name tests after observable behavior, as in
`pasted_blank_lines_are_content_and_do_not_submit`. Run just the input tests
with `cargo test --locked task_input::tests`.

Cover changed behavior and failure cases. No coverage percentage is configured.
Use temporary directories for persistence, fake shortcut registrations, and
supplied `Instant` values for countdowns. Keep tests independent of desktop
sessions and personal data.

## Commit & Pull Request Guidelines

Follow Conventional Commits with a short imperative subject. Recent commits
use `feat:`, `fix:`, and `docs:`, as in `fix: hide console window for Windows app`.

Record feature requests and their status in `FEATURES.md`. Document project
decisions and validation results in `MEMORY.md`.

In pull requests, describe the behavior change, link related issues when
available, and list checks run. For UI changes, include a screenshot when
helpful and distinguish native desktop checks from cross-compilation.
