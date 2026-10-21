# Feature record

This document tracks the user's requested features and the existing demo.
Keep it updated when new features are requested or implemented.

## Product requirements

| Requirement | Status |
| --- | --- |
| Rust desktop todo app | Implemented |
| Dear ImGui Rust bindings | Implemented |
| Cross-platform source for Windows, macOS, and Linux | Implemented; native macOS runtime validation pending |
| Windows x64 executable | Built and delivered; user reports the app launches |
| Brief demo with a small feature set | Ongoing constraint |
| Settings pane alongside the task list pane | Implemented |
| Configurable global shortcut to focus new-task input | Implemented; native Windows/macOS interaction checks pending |
| Chinese text input in the new-task field | Implemented; native IME interaction checks pending |
| Portable releases with Chinese font included | Implemented; font embedded in each executable |

## Existing demo behavior

- Add a task by typing a title and pressing Enter or clicking Add.
- Check or uncheck tasks to change completion state.
- Delete tasks.
- Show the number of remaining tasks.
- Save tasks locally and reload them on startup.

These describe the delivered demo; the user's latest report confirms that it
launches, with further interaction checks still pending.

## Implemented: settings pane and global add-todo shortcut

### Summary

Add a settings pane alongside the task list as a peer pane. Initially it contains
one setting: a keyboard shortcut for starting a new todo.

The user chooses a combination, for example **Ctrl+Alt+T**. Pressing that
combination focuses the new-task text input, ready for typing. The shortcut must
work both while the todo app is focused and while another application is focused.
When necessary, activate the todo window so the user can type into that input.

### Acceptance criteria

1. A settings pane is available alongside the task list pane.
2. It contains one configurable option: the add-todo shortcut.
3. After setting Ctrl+Alt+T, pressing it within the todo app focuses the new-task
   input.
4. After switching to another app, pressing the same shortcut activates the todo
   app and focuses its new-task input.
5. Triggering the shortcut prepares input; submitting the title creates the task
   through the existing Enter/Add behavior.

### Scope notes

- This requires a system-wide hotkey while the todo application is running.
- Ctrl+Alt+T is the user's example, not a mandated default or fixed shortcut.
- Continue using Rust and Dear ImGui, with platform-specific global-hotkey
  registration and window activation as needed.
- Settings are saved separately in `settings.json`; existing `tasks.json` data
  remains compatible. No shortcut is enabled until the user configures one.
- Blank input disables the shortcut. Invalid or unavailable combinations show an
  error and keep the previous registration.
- The OS backend supports Windows, macOS, and Linux X11. Native Wayland global
  shortcuts and activation are currently unsupported.
- Sixteen unit tests pass, including real ImGui input focus and typing, settings
  persistence, and safe shortcut replacement using a fake OS registrar.
- Native Windows/macOS interaction checks of the new shortcut are pending.

## Implemented: Chinese task input

The user requested Chinese input in the task entry field, and clarified that
the app must remain portable across machines rather than depend on the build
machine's installed fonts or temporary dependency changes.

- Render Chinese titles in both the input and task list with bundled Noto Sans
  SC. The font and its license are compiled into every executable; users do not
  need to install a font or download app resources at runtime.
- Use the operating system's Chinese input method (for example Microsoft Pinyin)
  to compose text, show preedit text, and position its candidate window at the
  input caret, including on displays with scaling.
- Insert confirmed text once. Enter used to confirm a candidate does not also
  submit the task; a subsequent Enter or Add creates it.
- Preserve Chinese titles through saving and reopening the app.
- Keep the Rust and Dear ImGui architecture. No Cargo dependencies were changed.
- Unit coverage includes actual Chinese glyphs, IME commits into the focused
  task input, composition key handling, cancellation, and Chinese persistence.
- Native Windows/macOS Chinese IME interaction still needs checking on those OSes.

## Development requirements

- Include unit tests.
- Track the project in Git and use Conventional Commits.
- Record project decisions in `MEMORY.md` and feature requests in this file.
- When the user is away, record routine decisions and defer questions until the
  requested work is complete.
- Manage project dependencies autonomously. Ask the user to install missing
  system-level dependencies and wait; never use temporary or portable substitutes
  for system-level dependencies.
