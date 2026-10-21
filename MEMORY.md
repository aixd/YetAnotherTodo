# Project memory

## User requirements

- Build a brief Rust desktop todo demo for Windows, macOS, and Linux.
- Use Dear ImGui's Rust bindings; the user explicitly rejected egui.
- Keep the feature set small. Include unit tests.
- While the user is away, make routine decisions here and save questions until
  after completing the demo.
- Never download temporary or portable copies of missing dependencies. Ask the
  user to install them, then wait for confirmation before continuing.
- Use Git version control and Conventional Commits. The user installed Git.
- Record every feature request in `FEATURES.md`, including its requirements and
  implementation status.

## Latest feature request

- Add a settings pane alongside the task list pane.
- Include one setting: a configurable global shortcut for starting a new todo.
- Example shortcut: Ctrl+Alt+T. Pressing it focuses the new-task text input,
  including when another app is focused; activate the todo window as needed.
- This prepares input; the existing Enter/Add action submits the task.
- The user asked to summarize and record the feature. It is documented in
  `FEATURES.md` as requested, with implementation pending.
- The user reports that the delivered demo launches successfully. Complete
  workflow and global-hotkey checks remain pending.

## Decisions

- Project directory: `/home/sorick/dev/playground/todo`.
- Use `imgui` 0.12 with the compatible `imgui-winit-support` and
  `imgui-glium-renderer` 0.13, plus Glium 0.35 for native OpenGL rendering.
- Limit features to adding, checking/unchecking, and deleting tasks, with a
  remaining count and local JSON saving after changes.
- Use the OS local application data directory, without a server or account.
- Write a temporary file before replacing the task file. Report save failures
  in the window with a retry button. Refuse to overwrite invalid existing JSON.
- Keep tests independent of the user's real tasks and graphical session.
- Keep dependency versions in `Cargo.lock` for repeatable demo builds.
- Initialize this project as its own Git repository on `main`; exclude generated
  binaries and build output through `/target` in `.gitignore`.
- No Git author identity is configured. Use `Codex <codex@localhost>` for the
  agent-created initial commit, without changing global Git configuration.
- Bound the redraw loop to approximately 60 frames per second to avoid an
  unrestricted idle render loop.
- Add six unit tests for input handling, persistence, missing/invalid files,
  filesystem error recovery, and headless ImGui rendering. Use only standard
  library test helpers; no additional test dependencies.
- Verify locally on Linux. Windows and macOS need native runtime checks on those
  systems before claiming they have been tested.

## Completion

- Demo implementation and README are complete.
- `cargo test --offline --locked`: all six unit tests pass.
- `cargo clippy --offline --locked --all-targets -- -D warnings`: passes.
- `cargo fmt --check`: passes.
- `cargo build --release --offline --locked`: passes on Linux.
- Linux executable: `target/release/todo-demo` (about 6.4 MB).
- Headless ImGui frames were exercised by tests. No desktop window was launched;
  interactive GUI behavior and native Windows/macOS execution remain unverified.
- Run with `cargo run --release --locked` from the project directory.

## Windows x64 cross-compilation

- The user installed the MinGW dependencies. Rust's `x86_64-pc-windows-gnu`
  target is installed.
- `cargo build --release --offline --locked --target x86_64-pc-windows-gnu`
  succeeds.
- Executable: `target/x86_64-pc-windows-gnu/release/todo-demo.exe` (about 5.8 MB).
- Verified the PE executable is x86-64 using MinGW's `objdump`.
- `.cargo/config.toml` enables static C++ runtime linking for this target.
  Inspected imports: only Windows system DLLs remain; no MinGW DLLs are needed.
- SHA-256: `2b062ce956c8aa25998b4f1eeaf559f959b1e74292b0529f41e1d7b5af8fdf71`.
- The user reports that the delivered app launches successfully. Agent-side
  Windows execution has not been tested; no Wine is installed.

## Questions for the user after completion

None; requirements were sufficient to finish the demo.
