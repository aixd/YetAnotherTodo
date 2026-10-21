# Rust Todo Demo

A small native desktop app for Windows, macOS, and Linux, built with Rust and
[`imgui`](https://github.com/imgui-rs/imgui-rs), the Dear ImGui Rust bindings.
Winit creates the window, and Glium renders the interface with OpenGL.

- Type a task and press **Enter** or **Add**.
- Check a task to mark it complete; uncheck it to reopen it.
- Click **Delete** to remove a task.
- Tasks save locally after each change.

The JSON task file lives in the OS application data directory:

| OS | File |
| --- | --- |
| Windows | `%LOCALAPPDATA%\rust-todo-demo\tasks.json` |
| macOS | `~/Library/Application Support/rust-todo-demo/tasks.json` |
| Linux | `$XDG_DATA_HOME/rust-todo-demo/tasks.json` (defaults to `~/.local/share/`) |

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

The tests use temporary directories and do not touch your saved tasks. They cover
blank input, title trimming, saving/reloading changes, invalid JSON, filesystem
failures, and rendering ImGui frames without a desktop window.

Builds and tests have been checked on Linux. Windows and macOS use the same
source and still need native runtime checks on those systems.

Feature requests and their status are recorded in [FEATURES.md](FEATURES.md).
Project decisions and completion notes are recorded in [MEMORY.md](MEMORY.md).
