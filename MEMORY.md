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

## Windows console window

- User request: remove the command prompt window that appears while the app runs.
- Set `windows_subsystem = "windows"` for Windows app builds, including debug
  and release. Exclude unit test executables so test output remains available.
- This uses a Rust crate attribute and requires no new dependencies.
- The GUI build has no dedicated console for stdout/stderr. Native Windows
  launch interaction has not been exercised in this Linux environment.
- Updated the license instructions to point Windows users to the checked-in
  `assets/fonts/OFL.txt`; the embedded font and license remain in the binary.
- Validation: all 38 Linux unit tests pass; Linux and Windows x64 release
  builds succeed, and Windows release unit tests cross-compile. PE inspection
  confirms subsystem 2 (Windows GUI) for the app and subsystem 3 (Windows CUI)
  for its unit test executable. Formatting and whitespace checks pass.

## Multiline task content

- User feature: support multiline task content and submit with double Enter.
- Use ImGui's multiline editor. Enter inserts a line break. Two consecutive
  distinct Enter presses submit; no timing threshold. Keep Add as an alternative.
- Track the editor's actual UTF-8 buffer and caret via its safe always callback.
  Remove both gesture newlines, including when submitting in the middle of text.
  Clear the active ImGui buffer inside the callback so old content cannot return.
- Typing, caret/selection changes, navigation keys, modifiers, clicks, focus loss,
  shortcut refocusing, and native IME events reset the sequence. Holding a key
  and pasted blank lines cannot submit. Candidate-confirmation Enter stays guarded.
- Preserve internal line breaks in display, UTF-8 JSON, and completion undo;
  keep the existing trimming policy and ignore blank content. No schema migration,
  dependency changes, or extra resources are needed.
- Add eight input-state unit tests; extend the single headless ImGui test for
  actual multiline editing, double submission, held keypad Enter, cleared drafts,
  focus resets, and Chinese persistence. Extend undo coverage with multiline text.

## Multiline validation

- `cargo test --offline --locked`: all 38 tests pass, including the real ImGui
  multiline editor, Chinese commits, two distinct Enter presses, held keypad
  Enter, focus resets, persistence, and multiline completion undo.
- `cargo clippy --offline --locked --all-targets -- -D warnings`,
  `cargo fmt --check`, and `git diff --check` pass.
- Linux and Windows x64 release builds pass. Windows release unit tests also
  cross-compile with `--no-run`; they were not executed on Windows.
- The Windows executable is x86-64, about 14 MB, and imports only Windows
  system DLLs. Cargo manifest and lockfile remain unchanged.
- No interactive desktop GUI was launched. Native Windows/macOS multiline and
  IME interaction checks remain pending.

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

## Completed task removal

- User feature: remove Delete buttons. Checking a task removes it from local
  storage immediately, then removes its visible row after a configurable delay,
  default 5 seconds. Unchecking before expiry cancels removal and restores the
  task to storage as incomplete. Record this request in `FEATURES.md`.
- Keep pending completed tasks only in memory; serialize incomplete tasks only.
  This prevents completed tasks returning after closing/restarting mid-countdown.
  Undo restores the original title and order, including duplicate/Chinese titles.
- Store `completion_delay_secs` in `settings.json`; missing values default to 5.
  Accept positive whole seconds, save using Save delay/Enter, and preserve the
  shortcut. Invalid edits or failed saves leave the active delay unchanged.
- Capture a monotonic start time and duration on each completion. Existing
  timers keep their duration when settings change; rechecking starts a new one.
  Tick from the event loop even while minimized, without timer threads or sleeps.
- Show a countdown and uncheck-to-keep hint. Keep runtime widget IDs stable when
  other rows expire; IDs/timers are never written to the existing JSON schema.
- Hold all pending rows when task saving fails, retaining the existing retry UI
  and the ability to uncheck. Successful retry allows expired rows to disappear.
- Drop legacy saved `done: true` rows on load and save the filtered list using
  the existing temporary-file-and-rename approach; expose migration save errors.
- No Cargo dependencies or font/runtime resource requirements changed.

## Completion removal validation

- `cargo test --offline --locked`: all 30 tests pass, including 11 new tests for
  immediate JSON removal, the exact five-second boundary, undo and original
  order, repeated checking, independent timers, stable widget IDs, persisted
  delay/defaults, invalid values, legacy completed data, and save-error recovery.
- Updated the existing persistence/headless ImGui tests for the new storage
  policy; Chinese input, glyph rendering, shortcuts and settings still pass.
  Setting tests confirm that delay and shortcut changes preserve each other.
- Tests advance injected `Instant` values without sleeps or desktop shortcuts;
  they never touch the user's real data. No interactive GUI was launched.
- Clippy with `--all-targets -- -D warnings`, `cargo fmt --check`, and
  `git diff --check` pass. Cargo manifest and lockfile are unchanged.
- Linux and Windows x64 release builds pass. Windows release unit tests
  cross-compile with `--no-run`; native Windows execution was not performed.
- Windows executable remains x86-64 and imports only Windows system DLLs.

## Settings pane and global shortcut

- Add a settings pane alongside the task list pane.
- Initially include one setting: a configurable global shortcut for starting a
  new todo. The completion removal delay is now an additional requested setting.
- Example shortcut: Ctrl+Alt+T. Pressing it focuses the new-task text input,
  including when another app is focused; activate the todo window as needed.
- This prepares input; double Enter or Add submits the task.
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
  input, and settings for the global shortcut and completion removal delay.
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
  rebuilt with Chinese input, its embedded font, delayed completion removal,
  multiline tasks with double Enter submission, and no console window).
- Verified the PE executable is x86-64 using MinGW's `objdump`.
- `.cargo/config.toml` enables static C++ runtime linking for this target.
  Inspected imports: only Windows system DLLs remain; no MinGW DLLs are needed.
- SHA-256: `92b14d261a91d3290ada0262fad94388dbc6b8dfdf860d4f875c243ef54d7fee`.
- The user reports that the delivered app launches successfully. Agent-side
  Windows execution has not been tested; no Wine is installed.

## Questions for the user after completion

None; requirements were sufficient to finish the demo.
