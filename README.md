# Rust Todo Demo

[![CI](https://github.com/aixd/YetAnotherTodo/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/aixd/YetAnotherTodo/actions/workflows/ci.yml)

Contributors and agents should follow the [development and delivery SOP](SOP.md).

A small native desktop app for Windows, macOS, and Linux, built with Rust and
[`imgui`](https://github.com/imgui-rs/imgui-rs), the Dear ImGui Rust bindings.
Winit creates the window, and Glium renders the interface with OpenGL.
On Windows, the app uses a custom glass frame without a native title bar
or separate console. The list always stays on top. The upper-left icons
minimize (−), quit (×), switch to Settings (gear) and toggle edge docking
(magnet), in that order. A blue magnet means docking is enabled.

Drag the background or task text to move the list. When undocked, drag the
small arc in the lower-right corner to resize the window, including while
editing Settings. The minimum size is 360 × 360 logical pixels.

- Press **Ctrl+N** in the list (**Cmd+N** also works on macOS) to add a task.
- Press **Enter** once in a blank editor to close it. With text, use **Enter**
  for a new line. Press **Enter twice** or click **→** to save.
- Double-click task text in either list to copy the full task to the system
  clipboard, including line breaks. The copied row flashes twice.
- Hold the left mouse button on a task to delete it. The default is **1 second**.
  Release early or drag to cancel.
- Tasks save locally after each change.

The JSON task file lives in the OS application data directory.

| OS | File |
| --- | --- |
| Windows | `%LOCALAPPDATA%\rust-todo-demo\tasks.json` |
| macOS | `~/Library/Application Support/rust-todo-demo/tasks.json` |
| Linux | `$XDG_DATA_HOME/rust-todo-demo/tasks.json` (defaults to `~/.local/share/`) |

## Settings and language

Click the gear in the main or floating list. The gear turns blue and the
settings form fades in below the same toolbar. The toolbar buttons and its
drag area stay active. Quick entry pauses until you return to the list.

Preview **简体中文** (default) or **English** under **界面语言 / Language**.
Click the **green check** at the bottom right to save the language, global
shortcut and hold duration in `settings.json` next to `tasks.json`.
The **red ×** at the bottom left, Escape or the gear discards pending changes.
The × on the **top toolbar** quits the app. Existing task text stays unchanged.

## Multiline tasks

The task field supports multiple lines and scrolls for longer content. Enter
inserts a line break. Press Enter twice consecutively to submit. The two line
breaks used to submit are removed, and the editor clears for the next task.
Existing internal line breaks are preserved in the list and local JSON storage.

Typing, moving the caret, or leaving the field resets the Enter sequence. Holding
Enter or pasting text with blank lines does not submit. You can also click →.

## Hold to delete

Under **长按删除 / Hold to delete** in Settings, drag the slider in **50 ms**
steps or type any whole number from **500 to 2500 ms** in the box on the right.
The two controls update together. Click the green check to apply the duration
to both lists. The default is 1000 ms. Existing saved values are preserved.

The row fills from left to right as you hold. Releasing early, leaving the row,
scrolling or moving the window cancels the hold and leaves the saved task intact.
When the row fills, the task leaves `tasks.json`. The row shatters and the gap
closes over 360 ms. Continuing to hold does not delete the next task.

If saving fails, the row stays visible with an error and **Retry save**.
The older completion delay setting has no effect on the hold duration.

## Chinese input

Focus the new-task field, switch to your OS's Chinese input method (for example
Microsoft Pinyin on Windows), and type normally. Select/confirm a candidate to
insert Chinese text. Press Enter twice afterward or click → to create the task.
Composition text appears near the caret, where the native IME candidate window
is also positioned. Chinese titles save and reload normally.

Noto Sans SC is embedded in each executable, so Chinese rendering works without
installed Chinese fonts, adjacent font files, or runtime downloads. The source
contains the permanent font asset and its SIL Open Font License in
[`assets/fonts`](assets/fonts/README.md). Run `todo-demo --font-license` on
Linux/macOS to print the embedded license, or read [OFL.txt](assets/fonts/OFL.txt).
The Windows GUI build does not open a console for command output.
Text composition uses the input method configured in the operating system.

## Glass quick entry and global shortcut

In **Settings**, enter a combination such as `Ctrl+Alt+T` under **添加任务的全局快捷键 /
Global add-task shortcut** and click the green check.

While the app is running and Settings is closed, the shortcut centers a glass
bar on the display under the pointer. The bar spans 50% of the
available width and is 76 logical pixels tall. On narrow displays, it keeps
at least 360 logical pixels of width when space permits. The transparent
editor uses larger text for the hint and the first two lines. At three lines,
the text scales down to fit. Longer tasks scroll inside the same glass bar.
The bar fades in over 160 ms. You can type immediately. Press Enter twice
or click the right arrow to save. The bar fades out over 120 ms.
Escape or clicking away hides the editor and keeps the draft for this session.
If saving fails, the placeholder prompts you to click the arrow to retry.

Both windows use rounded glass with a tinted gradient. Only the quick entry
bar has a bright rim. The list and its settings page have a plain edge.
Windows clips the window to the same rounded outline as the shader and
disables system Acrylic and frame shadows to avoid square corners. macOS
requests native blur. Transparency depends on OS settings and the compositor.

The global shortcut starts disabled. Clear the field and save to disable
it again. If the combination is already taken, Settings shows an error and keeps
the previous shortcut active. Use Ctrl, Alt, or Super/Command, optionally with
Shift, followed by one key.

Global shortcuts are supported on Windows, macOS, and Linux X11. The app uses
X11 when available on Linux. Native Wayland global shortcuts and window
activation are not supported by the current backend.

## Floating task list

Docking starts enabled each time you launch the app. With the magnet on,
drag the task list to within 24 logical pixels of any edge of the display's
work area and release. The list shrinks into a small floating tab. Move the
pointer over the tab to expand the list to its size before docking, limited
by the available work area. Copy or hold to delete tasks, or
use the shortcut for quick entry. After a quick save the dock briefly shows the
updated list. When the pointer leaves, the panel waits 120 ms and slides
back in 160 ms. Returning during the delay keeps it open. The panel stays
expanded while you edit settings.

Drag the expanded panel away from the edge to undock it and keep docking
enabled. To disable docking, click the **magnet**. A docked panel returns to
the center of the display at its previous size. On Linux, use X11 for
positioning and edge docking. Native Wayland controls window placement.

## Run

Install a current stable [Rust toolchain](https://rustup.rs/), then run:

```sh
cargo run --release
```

Run this command from this directory on each target operating system. This demo
uses a native desktop window and requires a graphical session.

On Ubuntu/Debian, install the native build prerequisites first:

```sh
sudo apt install build-essential pkg-config libx11-dev libxi-dev libxcursor-dev libxrandr-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev
```

Windows requires the C++ build tools used by Rust's MSVC toolchain. macOS requires
the Xcode command line tools (`xcode-select --install`).

The window requires an OpenGL 3.3 compatible driver (OpenGL 3.2 on macOS).

## GitHub Actions builds

[CI](https://github.com/aixd/YetAnotherTodo/actions/workflows/ci.yml) runs on
pull requests, pushes to `main` that change more than Markdown, and manual
**Run workflow** requests. Linux and Windows runners lint the code, run
headless tests and build release executables using stable Rust and
`Cargo.lock`. Linux also checks formatting. For macOS, build locally with
`cargo build --release --locked`.

Open a run and download the artifact for your OS and architecture under
**Artifacts**. Builds are retained for 14 days. Extract the ZIP and run
`todo-demo.exe` on Windows. On Linux, extract `todo-demo.tar.gz`
with `tar -xzf todo-demo.tar.gz`, then run `./todo-demo`. Each download
includes the project and font licenses.

## Cross-compile Windows x64 from Linux

Install the MinGW C/C++ toolchain (Debian/Ubuntu package
`g++-mingw-w64-x86-64-posix`), then run:

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --locked --target x86_64-pc-windows-gnu
```

The executable is `target/x86_64-pc-windows-gnu/release/todo-demo.exe`.
The target configuration links the MinGW runtime statically so you can copy
the executable to Windows without installing MinGW there.

## Unit tests

```sh
cargo test --locked
```

The 85 Linux tests use temporary directories and do not touch your saved tasks or
register desktop shortcuts. They cover task and settings persistence, invalid
data, filesystem failures, shortcut validation, safe rebinding and disabling,
and typing into the real ImGui input after requesting focus without a desktop
window. They also verify Chinese glyph coverage, IME composition/confirmation,
Chinese text entry and persistence, cancellation, and composition key handling.
Deletion tests cover slider and numeric edits, invalid values, the default and
custom thresholds, fill progress, early releases, movement, scrolling, row
identity, shatter timing, legacy settings and recovery from save errors.
They advance a supplied monotonic clock without sleeping.
Clipboard tests simulate successful and failed writes and verify both flashes.
Multiline tests cover double Enter, held keys, pasted blank lines, caret/selection
changes, focus resets, Unicode content, and real ImGui entry and persistence.
Window configuration tests check the platform-specific native decoration setting.
Quick entry tests cover text sizing, blank Enter, draft handoff, focus, arrow
submission, save retries, input during dismissal and reopening mid-fade.
Headless checks exercise the magnet, resize arc, cursor changes, Ctrl+N,
language preview, cancellation, failed preference writes and gestures on
multiline and wrapped rows. Geometry tests cover the
rounded outline from 100% to 200% scaling and popup placement on small,
high-DPI and secondary displays.
An additional Windows-only test checks the native frame style flags.
Dock tests cover scaling, negative display origins, all four edges, restoring
resized windows, fitting small displays, hover timing and automatic retraction
after adding a task.

Headless tests run on Linux and Windows in CI. The user confirmed that the
initial Windows demo launches. Interactive checks of the updated shortcut,
IME, glass and docking on native desktops are still pending.

Feature requests and their status are recorded in [FEATURES.md](FEATURES.md).
Project decisions and completion notes are recorded in [MEMORY.md](MEMORY.md).
