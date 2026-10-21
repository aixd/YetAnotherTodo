# Project memory

## User requirements

- Build a brief Rust desktop todo demo for Windows, macOS, and Linux.
- Use Dear ImGui's Rust bindings; the user explicitly rejected egui.
- Keep the feature set small. Include unit tests.
- While the user is away, make routine decisions here and save questions until
  after completing the demo.
- Manage project dependencies and implementation decisions autonomously,
  including fetching Rust crates through Cargo. For missing system-level
  dependencies, ask the user to install them and wait for confirmation. Never
  substitute temporary or portable copies for system-level dependencies.
- Use Git version control and Conventional Commits. The user installed Git.
- Record every feature request in `FEATURES.md`, including its requirements and
  implementation status.
- Keep builds portable between users' machines. Chinese support must not rely
  on the build machine's installed fonts or temporary dependency changes.

## Chinese task input

- The user requested Chinese input in the task entry field and authorized full
  implementation. Support simplified/traditional Chinese glyphs, native IME
  composition and candidate positioning, and existing UTF-8 task persistence.
- Keep Cargo dependencies unchanged. An initial system-font approach was
  replaced after the user clarified portability: embed unmodified Noto Sans SC
  Regular 2.004 and its SIL OFL 1.1 license in every executable. The permanent
  asset, provenance and SHA-256 are in `assets/fonts`; commit them with source.
- No installed fonts, adjacent font resources, or runtime downloads are required.
  Composition uses the OS's configured input method; the app does not ship an IME.
- Bridge winit IME events explicitly because imgui-winit-support 0.13 handles
  normal keyboard text but ignores IME. Commit confirmed characters only once;
  preedit stays separate from the task draft and is drawn near the caret.
- Use ImGui's platform IME callback to copy caret coordinates on the UI thread.
  Update winit's cursor area in logical pixels, so OS scaling is applied once.
  Enable IME for focused text fields and clear preedit when focus is lost.
- Guard composition editing keys and confirmation Enter, including repeats,
  until release. Enter/Add after confirmation keeps the existing submit behavior.
- Embed a readable license exposed via `--font-license`, usable before opening
  the window or accessing user data. No extra settings or task features added.

## Chinese input validation

- `cargo test --offline --locked`: all 19 tests pass. The headless ImGui test
  loads the embedded font and verifies non-fallback simplified/traditional
  Chinese glyphs and punctuation, then feeds preedit/commit events into the real
  focused task input. Candidate-confirmation Enter leaves the draft unsubmitted;
  a new Enter creates and persists the Chinese title. Additional unit tests
  cover editing keys, held confirmation Enter, cancellation and focus reset.
- `cargo clippy --offline --locked --all-targets -- -D warnings`,
  `cargo fmt --check`, and `git diff --check`: pass.
- Native Linux and Windows x64 release builds pass. Windows release unit tests
  cross-compile successfully with `--no-run`; they were not executed on Windows.
- The native `--font-license` output exactly matches the checked-in license,
  when run from `/tmp` without opening a GUI or accessing task data.
- Windows PE architecture is x86-64; imports contain only Windows system DLLs.
  Release size is about 14 MB with the font and license embedded. No changes to
  `Cargo.toml` or `Cargo.lock`, and no new system packages were installed.
- Native Windows/macOS IME candidate selection/positioning and keyboard input
  still need interaction checks on those OSes; headless tests do not prove those
  native interactions. No desktop GUI was launched for this change.

## Settings pane and global shortcut

- Add a settings pane alongside the task list pane.
- Include one setting: a configurable global shortcut for starting a new todo.
- Example shortcut: Ctrl+Alt+T. Pressing it focuses the new-task text input,
  including when another app is focused; activate the todo window as needed.
- This prepares input; the existing Enter/Add action submits the task.
- The user authorized implementation after recording the requirements. The
  settings pane, persisted shortcut, and global activation/focus are implemented.
- Manage the permanent `global-hotkey` Cargo dependency directly. No system-level
  dependencies were needed for this feature.
- Keep settings in a separate `settings.json` alongside `tasks.json`, preserving
  compatibility with the initial demo's task storage.
- Default to no shortcut; Ctrl+Alt+T remains an example. Blank input disables it.
  Require Ctrl, Alt, or Super/Command so plain typing keys cannot be grabbed.
- Register a replacement before removing the current shortcut; conflicts or
  invalid input preserve the old registration. Ignore stale events and releases.
- Restore/activate the native window and focus the actual ImGui task input on a
  press. Preserve draft text until the user edits it; do not create a blank task.
- Use X11 for the Linux window when available, matching the shortcut backend.
  Native Wayland global shortcuts and activation remain unsupported.
- The user reports that the delivered demo launches successfully. Complete
  workflow and global-hotkey checks remain pending.

## Settings feature validation

- `cargo test --offline --locked`: all 16 tests pass, including actual ImGui
  focus/typing, settings persistence and error recovery, and safe hotkey rebinding.
- `cargo clippy --offline --locked --all-targets -- -D warnings`: passes.
- `cargo fmt --check`: passes.
- Linux and Windows x64 release builds pass.
- Windows release unit tests cross-compile with `cargo test --release --offline
  --locked --target x86_64-pc-windows-gnu --no-run`; they were not executed.
- Windows executable imports `RegisterHotKey`, `UnregisterHotKey`, and
  `SetForegroundWindow`. No MinGW DLL imports remain.
- Native OS interaction was not exercised by the headless tests. Windows/macOS
  global-hotkey activation and minimized-window restoration need native checks.

## Decisions

- Project directory: `/home/sorick/dev/playground/todo`.
- Use `imgui` 0.12 with the compatible `imgui-winit-support` and
  `imgui-glium-renderer` 0.13, plus Glium 0.35 for native OpenGL rendering.
- Keep the feature set to the requested todo actions, local saving, Chinese
  input, and the settings pane with its one global-shortcut setting.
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

## Initial demo completion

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
- Executable: `target/x86_64-pc-windows-gnu/release/todo-demo.exe` (about 14 MB,
  rebuilt with Chinese input and its embedded font).
- Verified the PE executable is x86-64 using MinGW's `objdump`.
- `.cargo/config.toml` enables static C++ runtime linking for this target.
  Inspected imports: only Windows system DLLs remain; no MinGW DLLs are needed.
- SHA-256: `fe212b716bce5fb9a3a9831e9ee517ee78ed81d38f133a227089dbde4ccb06f8`.
- The user reports that the delivered app launches successfully. Agent-side
  Windows execution has not been tested; no Wine is installed.

## Questions for the user after completion

None; requirements were sufficient to finish the demo.
