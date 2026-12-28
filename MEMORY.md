# Project memory

Start with the [agent handoff and delivery SOP](SOP.md). The user expects
agents to commit each completed, verified change locally without a reminder.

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

## AddTask fade, resize arc and docking magnet

- Keep the main window always on top. Replace the pin beside the gear with
  a magnet and remove the separate Undock button. Start with docking enabled
  each session. Turning it off restores a docked panel to its pre-dock size
  at the center of the work area. Dragging away leaves docking enabled.
- Show the resize arc on the undocked list and Settings. Track physical
  pointer movement from the original client size and enforce the existing
  360 × 360 logical minimum. Use native resizing when desktop coordinates
  are unavailable. Resizing cancels task gestures and cannot trigger docking.
- Fade AddTask in over 160 ms and out over 120 ms. Reverse from the current
  opacity on quick reopening. Stop editing immediately on dismissal and
  replay the last frame so double Enter cannot flash the empty hint.
  Fade the composed glass and contents together. Opaque visuals fade the
  contents into the glass. Preserve the original dimensions and type.
- All 85 Linux tests passed in debug and release. Formatting, strict Clippy
  for Linux and Windows GNU, both release builds and Windows x64 test
  compilation passed. Rust 1.101 also passed Linux Clippy and release tests.
  Checked the Windows GUI subsystem and DLL imports. Reviewed offscreen
  ImGui previews with simulated glass in `target/magnet-preview-data/`.
  Native OpenGL compositing, stacking and desktop dragging remain unverified.

## Half-width AddTask, stepped hold slider and full-size dock

- Label the control “长按删除” or “Hold to delete”. Keep the ms suffix by the
  input and show the allowed range in validation errors. Use 1000 ms for new
  or missing preferences. Preserve explicitly saved values, including 1500 ms.
- Snap only slider edits to the nearest 50 ms between 500 and 2500 ms. Keep
  exact integer input and continuous progress while holding a task.
- Center AddTask at 50% of the monitor work area. Retain the DPI-scaled
  360-pixel minimum when it fits, the existing height and the larger type.
- Reuse the pre-dock client size in physical pixels for expansion. Align it
  with the original window and clamp to the work area. Keep the collapsed
  tab, animation timing and original size for undocking.
- The shared shader brightened the rim and increased its opacity. Keep that
  effect only on AddTask. Preserve the glass gradient, clipping and rounded
  corners on the list, dock and settings page.
- All 80 Linux tests passed in debug and release. Tests cover the slider's
  full range, precise typed values, timing, half-width entry, docking at
  all four edges, DPI scaling and oversized windows. Formatting, strict
  Clippy, Linux and Windows x64 builds and Windows GNU test compilation
  passed. Rust 1.101 also passed strict Linux Clippy and release tests.
  Verified Windows GUI subsystem and DLL imports. Reviewed offscreen ImGui
  previews with a simulated glass background in `target/half-preview-data/`.
  Native OpenGL and Windows desktop behavior remain unverified.

## AddTask typography and adjustable hold duration

- The user's clarification keeps the original glass, transparent editor and
  submit arrow. Enlarge only the hint and input text. Derive bar height from
  three base lines plus one for padding, preserving 76 logical pixels at the
  current font size. Use a 28-pixel line for one or two lines, fit three
  lines to the available height, then scroll. Fit long hints to narrow bars.
- Rasterize the larger glyphs in the popup's own font atlas for sharper text.
  Keep the list at its original scale and free CPU texture data after upload.
- Both Settings layouts offer a slider and direct entry for 500–2500 ms.
  Valid input updates the slider immediately. Save validates the draft before
  rebinding shortcuts and persists `hold_to_delete_ms`. Cancel and failed
  saves preserve the active duration. Missing values default to 1500 ms.
  Keep `completion_delay_secs` independent for older settings files.
- Capture the saved duration at mouse down for both the fill and deletion.
  Tests check the halfway fill and exact threshold at 500, 1234 and 2500 ms
  in both lists, editing, rollback, persistence and multiline sizing.
- All 78 Linux tests passed in debug and release. Formatting, strict Clippy,
  Linux and Windows x64 release builds and Windows GNU test compilation passed.
  Verified the Windows GUI subsystem and DLL imports. Rust 1.101 also passed
  strict Linux Clippy and release tests. Reviewed offscreen Chinese and English
  previews in `target/new-preview/`. Native Windows interaction remains untested.

## Hold to delete, copy feedback and compact quick entry

- The earlier screenshot replaces checkboxes and delayed completion with a
  1.5-second left-button hold. Keep tasks on disk until the hold finishes
  over the same row. Cancel on release, dragging, scrolling, pointer exit,
  focus loss or opening another view. A sustained press can delete only one
  task. Show the fill during the hold and shatter only after the save succeeds.
- Replace the old delay field with localized gesture instructions. Preserve
  existing `completion_delay_secs` values on disk for older versions.
- Double-clicking copies the whole title and suppresses the second hold.
  Two blue pulses over 560 ms acknowledge a successful clipboard write.
- Quick entry uses 60% of the monitor work area. Plain Enter or keypad Enter
  dismisses an empty or whitespace-only draft. Keep two-Enter submission for
  real text, IME confirmation handling and explicit retry after a failed save.
- All 74 Linux tests passed in debug and release. Formatting, strict Clippy,
  Windows GNU test compilation and both release builds passed. Verified
  the GUI subsystem and DLL imports. An offscreen ImGui preview with a simulated
  clipboard and desktop is in `target/press-preview/hold-to-delete.png`.
  Native clipboard exchange and interactive Windows behavior remain unverified.
- The user requested a commit and normal push to GitHub for this change.
  Keep hosted CI limited to Linux and Windows.

## Earlier quick entry, task copying and animated completion

- The user requested four refinements in a screenshot. Center Quick add on
  the pointer's work area at two thirds of its physical width. Scale the
  76-pixel height and 360-pixel minimum width with DPI, clamp both to the
  available area and recenter after a DPI change.
- In either list, double-clicking the same task's text copies the entire
  title, including newlines. Both ImGui contexts use the text-only
  `arboard` backend. Dragging, losing focus or opening Settings invalidates
  the previous press. Checkboxes continue to toggle completion.
- Draw a pale line between adjacent tasks. Use a darker left-to-right fill
  for the configured undo interval. After it fills, scatter the glass and
  glyphs and close the gap over 360 ms. Preserve immediate JSON removal,
  undo during the fill, independent timers and recovery from save failures.
- All 74 Linux tests passed in debug and release. Formatting, strict Clippy,
  Linux and Windows x64 GNU release builds and Windows test compilation passed.
  Verified the Windows GUI subsystem and system DLL imports. Clipboard tests
  use a fake backend. Reviewed offscreen ImGui previews of the main list,
  compact panel and quick entry over a simulated desktop. The animation
  preview is in `target/preview/task-animation.png`. Native clipboard exchange,
  mixed-DPI behavior and Windows animation timing need desktop validation.

## GitHub Actions CI

- The user requested a GitHub CI workflow and a real build. Limit hosted
  runners to Linux and Windows to control costs. Build macOS locally only.
  Use stable Rust for Clippy, headless release tests and release builds
  against `Cargo.lock`.
  Check formatting on Linux. Keep the matrix running if one platform fails.
- Run on pull requests, manual dispatch and pushes to `main` except Markdown-only
  updates. Limit repository permissions to read-only contents. Cache Cargo
  downloads and keep each executable and its licenses available for 14 days.
- Local validation passed for formatting, Clippy, all 69 Linux release tests,
  both Linux and Windows GNU builds and the Windows GNU test build. Verified
  both packaging paths locally, including license copies and Unix permissions.
- The [first run](https://github.com/aixd/YetAnotherTodo/actions/runs/52138101438)
  failed at Clippy on Linux and Windows. Rust 1.101.0 reproduced
  `clippy::items_after_test_module` locally. Moved the IME tests to the end
  of `src/ime.rs`, preserving their contents and keeping warnings fatal.
  Both Rust 1.99.1 and 1.101.0 passed the 69 Linux release tests afterward.
- The [three-platform run](https://github.com/aixd/YetAnotherTodo/actions/runs/52139400113)
  finished successfully. The macOS job had started before the request to
  remove it took effect. Commit `484fcd2` removed macOS from all CI triggers.
- The [next run](https://github.com/aixd/YetAnotherTodo/actions/runs/52141011267)
  passed on Windows and Linux and uploaded both x64 release artifacts.
  GitHub scheduled only those two jobs. The tests ran without a desktop.

## Agent handoff workflow

- The previous UI work was left uncommitted until the user asked. The
  contributor guide and application changes were committed as `099a96d`
  and `c026d51`. Future agents should verify the commit and working tree
  before handing off, and report the commit hash.
- The repository now keeps the procedure in `SOP.md`, linked from the README,
  feature record and project memory. This documentation-only change preserves
  the existing contributor guide.
- Verified local links in all four updated Markdown files and checked the
  two historical commit IDs against Git. No application files changed.

## Current inline Settings, pin and glass frame

- The user replaced the separate Settings popup with a page inside the list.
  Only the body fades, over 220 ms in either direction. The follow-up keeps
  the same toolbar, buttons and drag area throughout the transition. Highlight
  the active gear in blue and omit the Settings heading. Quick entry retains
  its own window.
- Keep pending changes to language, shortcut and delay in a draft. Preview
  language changes on the page. Save all fields with the translucent green
  check on the right. The translucent red × on the left, Escape or the active
  gear cancels. The toolbar × still quits. Keep the footer fixed and scroll
  the fields on small windows. Invalid delays and unavailable shortcuts leave
  committed values intact. On a failed file write, restore the old binding
  and show an error if the OS rejects that restoration.
- Start each launch on top. The pin directly right of the gear toggles the
  native level and shows blue when enabled. Keep the choice for this session
  when switching pages, docking and undocking.
- Shorten the hover leave delay from 420 to 120 ms and the retraction from
  280 to 160 ms. Initial docking and expansion still take 280 ms. Track pointer
  movements and keep the dock expanded throughout editing and the return fade.
- The Windows screenshot showed a dark outer stroke. Remove the shader's
  edge darkening, let the Win32 region clip the glass once, and suppress
  non-client border painting while preserving focus events.

### Validation for inline Settings

- All 69 Linux tests passed in debug and release. New checks include fixed
  toolbar input during fades, pin levels, the compact footer, cancellation,
  save rollback and faster retraction with pointer reentry.
- Formatting, Clippy with warnings denied on Linux and Windows x64 GNU, both
  release builds and the Windows release test build with `--no-run` passed.
  MinGW objdump reports the Windows GUI subsystem and system DLL imports.
- Reviewed Chinese and English offscreen layouts for the full and floating
  lists using a simulated desktop. Captured a 22-frame transition preview
  from the shared ImGui window in `target/todo-settings-fade.png` and the
  two page layouts in `target/todo-inline-settings.png`. Native Windows border composition,
  pin behavior and animation timing remain unverified on a Windows desktop.

## Earlier list, modal Settings, language and Windows frame

- The latest Windows screenshots showed a rectangular gray surface beyond
  the rounded glass. Disable the Windows system backdrop, non-client rendering,
  extra shadow and thick frame on all three windows. Keep the shader tint,
  transparency and highlights. Match the native clip to its 22 logical pixel
  radius, capped at half the shorter side for the dock tab. This supersedes
  the earlier Windows Acrylic and extended-frame design.
- Remove the list heading, count, inline editor, Add, instructions, Quick add
  and floating +. Order the icons as minimize, quit, settings. Hide all hover
  tips. Map ImGui Hand directly to winit Pointer because the 0.13 adapter
  selects Grab. Use wrapped text height plus any removal status to position
  the checkbox and its click target.
- Open the 760 × 76 editor with the global shortcut or Ctrl+N in a focused
  list. Also accept Cmd+N on macOS. The local shortcut keeps entry available
  before global registration. Show the localized double-Enter hint and retain
  the arrow, draft recovery and IME support.
- Settings is a separate 420 × 520 modal window. Disable the Windows owner
  while open, suppress list input, close and docking events, and leave
  countdowns running. Global activation returns focus to Settings. Re-enable
  the list before dismissing the popup and restoring focus.
- Centralize labels, errors and dynamic messages in `src/i18n.rs`. Save
  `language` in `settings.json` as `zh-CN` (default for old or missing files)
  or `en`. Restore the previous choice if saving fails. Preserve task contents,
  the shortcut and the completion delay.

### Validation for this revision

- `cargo test --offline --locked` and the same command with `--release`
  passed all 60 Linux tests, up from 44.
  New tests exercise real ImGui hover, mouse and key input, modal blocking
  and recovery, checkbox placement, popup sizing, dock pause, cursor mapping,
  language persistence, write failures and 100–200% corner scaling.
- `cargo fmt --check` and Clippy with warnings denied passed for the current
  source, including all targets on Linux and Windows x64 GNU. Both release
  builds passed. The Windows release tests cross-compiled with `--no-run`,
  including one Windows-only frame style test.
- Inspected Chinese and English offscreen ImGui layouts for the list,
  expanded dock, Settings and quick entry on a simulated desktop. This session
  lacks desktop OpenGL libraries. Windows composition, cursor appearance,
  native modal focus, hotkeys, IME and docking still need a native run.
- Verified the Windows x64 GUI executable with MinGW objdump. Imports include
  `EnableWindow`, `SetWindowRgn` and `DwmSetWindowAttribute` from system DLLs.

## Earlier Windows frame, minimal quick entry and independent Settings

- The user supplied two Windows screenshots showing system caption buttons
  through the glass and different corner curves. Remove those controls on all
  three windows. Filter caption and system-menu styles when winit reapplies
  them, disable DWM's additional rounding and clip the backdrop to the same
  22 logical pixel radius as the shader. Refresh the region on size/DPI changes.
- Remove decorative checkmarks throughout. Keep functional task checkboxes.
  Begin a list drag on any unclaimed primary press, including on text and
  empty space. Leave editor selection, scrolling and button presses to ImGui.
- Reduce Quick add to a 560 × 76 glass field with a placeholder and a drawn
  right arrow. Preserve double Enter, multiline Chinese drafts and Escape.
  A save error changes the placeholder and the arrow retries the pending write.
- The follow-up request moved Settings into a separate window. Both list
  layouts have gear, quit and minimize icons in that order at the upper left.
  The Settings close icon and Escape hide only that popup. Keep the existing
  shortcut and delay persistence. The single-column list starts at 540 × 560.
  These decisions supersede the earlier side pane and heading-only drag area.
- Validation passed for 44 Linux tests, formatting, Clippy on Linux and Windows
  targets, both release builds and Windows test compilation. Headless ImGui
  clicks exercise the toolbar, settings dismissal, task text and background
  drag, checkbox and editor interactions, and multiline submission by arrow.
  Inspected offscreen layouts for the three windows and expanded list. The
  Windows GUI executable imports the frame and clipping APIs from system DLLs.
  Native Windows visuals, resizing, dragging and keyboard focus still need
  runtime verification, particularly at 150% scaling.

## Earlier glass quick entry and floating edge list

- The user requested an Apple-style glass input centered on the current
  desktop when the configured shortcut fires. Dragging the task list to an
  edge should shrink it with an animation and hovering should expand it.
- Use two native windows with independent ImGui contexts, a shared font
  atlas and a single draft. Center on the pointer's work area with the list
  display as fallback. Save with double Enter or Add task. Dismissing keeps
  the draft. Retry a failed write without adding a second copy.
- Request Windows 11 Acrylic and native blur where available. Render the
  tinted gradient, rim highlights and rounded contour in `src/glass.frag`.
  Use the bundled font for both Latin and Chinese text.
- Snap within 24 logical pixels of any work-area edge. The tab measures
  22 by 84 logical pixels, rotated for horizontal edges. Animate over 280 ms,
  allow 420 ms to return after leaving, and reveal new tasks for 1.8 seconds.
  Restore the full list and settings via Undock or dragging the heading away.
  Keep the dock state in memory. Native Wayland lacks absolute positioning.
- Added direct Cargo references to existing locked graphics and platform
  crates. No new crate versions, storage migrations or font files.
- Validation passed for 44 Linux unit tests, rustfmt, Clippy with warnings
  denied, and Linux and Windows x64 release builds. Windows tests were
  cross-compiled only. The executable uses the GUI subsystem and system DLLs.
- Inspected offscreen ImGui layouts for the main list, editor, handle and
  expanded panel using temporary data. This environment lacks Linux OpenGL
  runtime libraries. GPU rendering, blur, global activation, IME placement
  and native drag/hover interaction still require desktop validation.

## Windows title bar

- User clarification: remove the native Windows title bar, rather than only the
  console window. Keep the previous no-console behavior as well.
- Set `with_decorations(false)` in the Windows window attributes before window
  creation; Linux/macOS keep their native decorations. Preserve title metadata
  for the taskbar and window switcher.
- Use the existing My tasks heading as a drag handle with a hover hint. Place
  Minimize and Close buttons in Settings, without adding a replacement title bar.
  Dispatch these actions through winit on the event-loop thread after rendering.
- Add a platform attributes unit test. No Cargo dependencies changed.
- Validation: all 39 Linux unit tests pass. Clippy with warnings denied,
  formatting, and whitespace checks pass. Linux and Windows x64 release builds
  succeed; Windows release unit tests cross-compile without running. The Windows
  executable still uses the GUI subsystem and only Windows system DLL imports.
- Native Windows title-bar removal, dragging, and button interaction have not
  been exercised in this Linux environment.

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
  input, and settings for the global shortcut and language.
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
- Executable: `target/x86_64-pc-windows-gnu/release/todo-demo.exe` (about 15 MB,
  rebuilt with glass quick entry, edge docking and the embedded font).
- Verified the PE executable is x86-64 using MinGW's `objdump`.
- `.cargo/config.toml` enables static C++ runtime linking for this target.
  Inspected imports: only Windows system DLLs remain; no MinGW DLLs are needed.
- The Windows executable built for the inline Settings revision had SHA-256
  `adf1ab8548b4ed8039d6c36d110445fc716388dccca9625f05f4261d6406628d`.
- The user reports that the delivered app launches successfully. Agent-side
  Windows execution has not been tested; no Wine is installed.

## Questions for the user after completion

None; requirements were sufficient to finish the demo.
