# Rust Todo Demo

A small native desktop app for Windows, macOS, and Linux, built with Rust and
[`imgui`](https://github.com/imgui-rs/imgui-rs), the Dear ImGui Rust bindings.
Winit creates the window, and Glium renders the interface with OpenGL.
On Windows, the app launches without a separate command prompt window.

- Type a task, using **Enter** for a new line.
- Press **Enter twice consecutively** or click **Add** to create it.
- Check a task to complete it; it disappears after **5 seconds** by default.
- Uncheck it before it disappears to keep it.
- Tasks save locally after each change.

The JSON task file lives in the OS application data directory:

| OS | File |
| --- | --- |
| Windows | `%LOCALAPPDATA%\rust-todo-demo\tasks.json` |
| macOS | `~/Library/Application Support/rust-todo-demo/tasks.json` |
| Linux | `$XDG_DATA_HOME/rust-todo-demo/tasks.json` (defaults to `~/.local/share/`) |

## Multiline tasks

The task field supports multiple lines and scrolls for longer content. Enter
inserts a line break; press Enter twice consecutively to submit. The two line
breaks used to submit are removed, and the editor clears for the next task.
Existing internal line breaks are preserved in the list and local JSON storage.

Typing, moving the caret, or leaving the field resets the Enter sequence. Holding
Enter or pasting text with blank lines does not submit. You can also click Add.

## Completion removal delay

In **Settings**, set **Remove completed tasks after (seconds)** and click
**Save delay** (or press Enter). The default is **5 seconds**; enter a positive
whole number. The saved delay applies to tasks checked afterward. Tasks already
counting down keep their original delay.

A checked task is removed from `tasks.json` immediately, but stays visible with
a countdown so you can uncheck it. Unchecking restores it to storage as an
incomplete task. When the countdown ends, its row disappears. There are no
Delete buttons.

Closing the app during the countdown leaves the completed task removed. If
saving fails, the row stays visible with an error and **Retry save**; you can
still uncheck it. Completed tasks saved by older versions are removed on startup.

## Chinese input

Focus the new-task field, switch to your OS's Chinese input method (for example
Microsoft Pinyin on Windows), and type normally. Select/confirm a candidate to
insert Chinese text. Press Enter twice afterward or click Add to create the task.
Composition text appears near the caret, where the native IME candidate window
is also positioned. Chinese titles save and reload normally.

Noto Sans SC is embedded in each executable, so Chinese rendering works without
installed Chinese fonts, adjacent font files, or runtime downloads. The source
contains the permanent font asset and its SIL Open Font License in
[`assets/fonts`](assets/fonts/README.md). Run `todo-demo --font-license` on
Linux/macOS to print the embedded license, or read [OFL.txt](assets/fonts/OFL.txt).
The Windows GUI build does not open a console for command output.
Text composition uses the input method configured in the operating system.

## Global add-todo shortcut

The **Settings** pane sits beside the task list. Enter a combination such as
`Ctrl+Alt+T` in **Add todo shortcut** and click **Apply** (or press Enter).

While the app is running, the shortcut restores and activates its window and
focuses the new-task input, including when you are using another app. Type the
content and press Enter twice to add the task. Existing draft text is kept until
you edit it. The shortcut itself does not create a task.

The setting is saved in `settings.json` next to `tasks.json` and restored on
startup. It starts disabled; leave the setting blank and Apply to disable it
again. If the combination is already taken, the pane shows an error and keeps
the previous shortcut active. Use Ctrl, Alt, or Super/Command, optionally with
Shift, followed by one key.

Global shortcuts are supported on Windows, macOS, and Linux X11. The app uses
X11 when available on Linux. Native Wayland global shortcuts and window
activation are not supported by the current backend.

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

The 38 tests use temporary directories and do not touch your saved tasks or
register desktop shortcuts. They cover task and settings persistence, invalid
data, filesystem failures, shortcut validation, safe rebinding and disabling,
and typing into the real ImGui input after requesting focus without a desktop
window. They also verify Chinese glyph coverage, IME composition/confirmation,
Chinese text entry and persistence, cancellation, and composition key handling.
Completion tests cover immediate JSON removal, countdown boundaries, undo,
rechecking, independent timers, delay settings, old data, and save-error recovery.
They advance a supplied monotonic clock without sleeping.
Multiline tests cover double Enter, held keys, pasted blank lines, caret/selection
changes, focus resets, Unicode content, and real ImGui entry and persistence.

Builds and tests have been checked on Linux, and the Windows x64 release has been
cross-compiled. The user confirmed that the initial Windows demo launches.
Interactive checks of the global shortcut and Chinese IME on Windows/macOS are
still pending.

Feature requests and their status are recorded in [FEATURES.md](FEATURES.md).
Project decisions and completion notes are recorded in [MEMORY.md](MEMORY.md).
