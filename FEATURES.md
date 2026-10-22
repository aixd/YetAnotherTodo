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
| Remove Delete buttons; automatically remove completed tasks with undo | Implemented |
| Configurable completion removal delay, default 5 seconds | Implemented |
| Multiline task content with double Enter to submit | Implemented |
| Launch on Windows without a command prompt window | Implemented |

## Existing demo behavior

- Add a task with multiline content; Enter adds a line, double Enter or Add submits.
- Check a task to complete it and start its removal countdown.
- Uncheck it during the countdown to keep it.
- Remove completed tasks from storage immediately and from the list after the delay.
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
   through double Enter or Add.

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
  submit the task; double Enter afterward or Add creates it.
- Preserve Chinese titles through saving and reopening the app.
- Keep the Rust and Dear ImGui architecture. No Cargo dependencies were changed.
- Unit coverage includes actual Chinese glyphs, IME commits into the focused
  task input, composition key handling, cancellation, and Chinese persistence.
- Native Windows/macOS Chinese IME interaction still needs checking on those OSes.

## Implemented: delayed removal of completed tasks

The user requested removal of the Delete buttons. Checking a task completes it
and starts a user-defined removal delay, defaulting to **5 seconds**, configured
in the settings pane. During that interval, unchecking cancels removal and keeps
the task.

### Storage and undo

- Remove a checked task from `tasks.json` immediately, keeping its visible row
  only in memory during the countdown.
- Unchecking restores the task to JSON as incomplete, with its original title
  and position. Rechecking starts a fresh countdown.
- Expiration removes only the in-memory row; it needs no further disk write.
- Closing/restarting during the countdown leaves the completed task removed.
- If saving fails, keep the row visible and show the existing error/retry UI.
  Do not discard completed rows until the storage update succeeds.
- Completed rows saved by older versions are removed when loading the new app.

### Setting and timing

- **Remove completed tasks after (seconds)** accepts positive whole seconds,
  with **Save delay** or Enter to apply. Existing settings default to 5 seconds.
- Save the delay alongside the global shortcut in `settings.json`; changing
  either setting preserves the other.
- Each completion captures its delay. Setting changes apply to subsequent
  completions; timers already running retain their original duration.
- Show remaining seconds and an uncheck-to-keep hint. Advance timers while the
  app is minimized, and retain stable widget identities when rows expire.
- No new dependencies or runtime resources are required.

## Implemented: multiline tasks and double Enter submission

The user requested multiline task content and double Enter to submit.

- Replace the single-line task field with a multiline editor. Enter inserts a
  line break; two consecutive distinct Enter presses submit nonblank content.
- Remove the two submission line breaks, clear the editor, and retain internal
  line breaks in task display, JSON storage, and completion undo.
- Keep Add as an alternative submission action. Empty/whitespace-only content
  does not create a task; leading/trailing whitespace is trimmed as before.
- Typing, caret/selection changes, focus loss, shortcut refocusing, or IME events
  reset the Enter sequence. Holding Enter and pasted blank lines do not submit.
- Keep Chinese IME confirmation separate from task submission. Support regular
  and keypad Enter. There is no timing limit between the two presses.
- Preserve the existing JSON schema and dependencies. Existing tasks stay compatible.
- Eight new unit tests and expanded headless ImGui/persistence/undo checks cover
  the feature; native desktop interaction still needs checking on each OS.

## Implemented: Windows launch without a console

- The user reported a command prompt window appearing alongside the app.
- Build the Windows app with the Windows GUI subsystem so launching it does not
  open a console. Apply this to both debug and release app builds.
- Keep unit test executables as console programs for test output.
- No dependency changes are required.

## Development requirements

- Include unit tests.
- Track the project in Git and use Conventional Commits.
- Record project decisions in `MEMORY.md` and feature requests in this file.
- When the user is away, record routine decisions and defer questions until the
  requested work is complete.
- Manage project dependencies autonomously. Ask the user to install missing
  system-level dependencies and wait; never use temporary or portable substitutes
  for system-level dependencies.
