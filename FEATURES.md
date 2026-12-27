# Feature record

This document tracks the user's requested features and the existing demo.
Keep it updated when new features are requested or implemented.
Follow the [agent handoff and delivery SOP](SOP.md) for each change.

## Product requirements

| Requirement | Status |
| --- | --- |
| Rust desktop todo app | Implemented |
| Dear ImGui Rust bindings | Implemented |
| Cross-platform source for Windows, macOS, and Linux | Implemented; native macOS runtime validation pending |
| GitHub Actions CI for Linux and Windows | Tests, release builds and downloadable artifacts. Keep macOS builds local. |
| Windows x64 executable | Built and delivered; user reports the app launches |
| Brief demo with a small feature set | Ongoing constraint |
| Switch to Settings inside the list with a fade | Implemented, replaces the separate Settings window |
| Keep all toolbar buttons in place and highlight the gear with no Settings heading | Implemented in both layouts |
| Translucent red cancel and green save buttons below the form | Implemented and tested |
| Start on top and toggle the pin to the right of Settings | Implemented, native stacking check pending |
| Remove the dark outer stroke | Shader and Windows frame updated, native visual check pending |
| Retract the floating list sooner and faster on pointer leave | Implemented and tested |
| Drag the list from any non-interactive area | Implemented, native dragging check pending |
| Minimal Quick add with a right-arrow submit button | Implemented |
| Configurable global shortcut for centered glass quick entry | Implemented; native desktop checks pending |
| Floating list with animated edge docking and hover expansion | Implemented; native desktop checks pending |
| Chinese text input in the new-task field | Implemented; native IME interaction checks pending |
| Portable releases with Chinese font included | Implemented; font embedded in each executable |
| Remove Delete buttons; automatically remove completed tasks with undo | Implemented |
| Configurable completion removal delay, default 5 seconds | Implemented |
| Multiline task content with double Enter to submit | Implemented |
| Launch on Windows without a command prompt window | Implemented |
| Remove the native Windows title bar | Implemented |
| Eliminate the rectangular Windows backdrop around glass corners | System backdrop and shadow disabled, native visual check pending |
| Remove the heading, count, inline editor, Add and Quick add controls | Implemented for the main and floating lists |
| Center checkboxes on the full task height | Implemented and tested with multiline, wrapped and completed tasks |
| Prevent task interaction while editing settings | Implemented with page switching and shortcut suppression |
| Center the Add task bar at two thirds of the work area width | Implemented with a localized hint and DPI-aware sizing |
| Double-click a task to copy its full text | Implemented in both lists, including multiline tasks |
| Replace the countdown text with a darker fill and shatter the row at the end | Implemented with the existing delay and undo behavior |
| Add a light separator between adjacent tasks | Implemented in both lists |
| Persistent Simplified Chinese and English language choice | Implemented, including migration and rollback on save errors |
| Remove hover tips and use the clickable hand cursor | Implemented and tested in ImGui and the cursor mapper |
| Expand regression tests for the revised UI and settings | 74 passed on Linux, Windows test build passed |

## Existing demo behavior

- Press Ctrl+N in the list or use a configured global shortcut to open the editor.
- Enter adds a line. Double Enter or the arrow submits the task.
- Double-click task text to copy it. Dragging the text still moves the list.
- Check a task to start the background fill. Uncheck during the fill to keep it.
- Remove completed tasks from storage immediately and from the list after the
  fill and shatter animation.
- Save tasks locally and reload them on startup.

The user supplied Windows screenshots of the previous glass layout. Native
checks of the revised frame and controls are pending.

## Window refinements requested after Windows testing

- Remove the three Windows caption controls from the list and quick entry.
  Align the native window outline with the glass corners. Remove the decorative
  checkmarks while keeping functional task checkboxes.
- Allow dragging from the entire list surface, including task text and empty
  space. Keep editing, scrolling, buttons and checkboxes interactive.
- Show only the editor, its placeholder and a right-arrow submit icon in Quick add.
- Keep minimize, exit, settings and pin at the top left. Use a pointing hand
  on buttons and checkboxes. Hovering must never create a tooltip window.
- Center each checkbox relative to the full task text. Allow dragging
  from the space vacated by the previous input and shortcut controls.
- Prevent Windows from painting a rectangular backdrop or shadow behind the
  rounded shader. Remove the dark edge tint and native border painting.
  Clip the frame to the same radius after resize and DPI changes.

## Implemented: glass quick entry and floating task list

- Center the editor on the pointer's monitor at two thirds of the available
  width. Keep it 76 logical pixels tall. Focus the saved draft or show
  “连续按两次回车添加任务” in Chinese and “Press Enter twice to add a task” in English.
- Keep Chinese input and multiline editing. Double Enter or the right arrow
  saves and dismisses. Escape and focus loss keep the draft. Failed saves
  offer a retry without duplicating the task.
- Drag the list near the left, right, top or bottom edge and release to
  shrink the list into a small tab. Hover to expand over 280 ms. On pointer
  leave, wait 120 ms and retract over 160 ms. Returning during the wait
  cancels retraction. Use **Undock** or drag away to restore the full window.
- Start pinned and toggle the window level using the pin. Keep the selection
  through docking, undocking and page changes for the current session.
- Preserve completion, undo and scrolling in the floating list. Briefly reveal
  new tasks after quick entry. Preserve the saved task format.
- Native blur depends on the compositor. Native Wayland does not provide
  absolute window placement. Native interaction checks remain pending.

## Inline Settings and global add-task shortcut

### Summary

Settings contains a language selector, global shortcut and completion delay.
Preview the language on the form. Keep changes pending until the user saves.
Validate all values before committing the new preferences. Retain the draft
and report any save error so the user can retry.

The user chooses a combination, for example **Ctrl+Alt+T**. Pressing that
combination focuses the new-task text input, ready for typing. The shortcut must
work both while the todo app is focused and while another application is focused.
Activate the quick entry window so the user can type into that input.

### Acceptance criteria

1. Clicking the gear highlights it and fades the list into Settings over
   220 ms. Keep the toolbar interactive and omit a separate Settings heading.
2. Keep the dock expanded while editing. Block quick entry and task changes.
   The translucent green check on the right saves all settings. Cancel with
   the translucent red × on the left, Escape or a second click on the gear.
   Keep the footer reachable even when the fields need to scroll.
3. After setting Ctrl+Alt+T, pressing it within the todo app focuses the new-task
   input in Quick add.
4. After switching to another app, pressing the same shortcut activates
   Quick add and focuses its new-task input.
5. Triggering the shortcut prepares input; submitting the title creates the task
   through double Enter or the right arrow.

### Scope notes

- This requires a system-wide hotkey while the todo application is running.
- Ctrl+Alt+T is the user's example, not a mandated default or fixed shortcut.
- Continue using Rust and Dear ImGui, with platform-specific global-hotkey
  registration and window activation as needed.
- Save `language` as `zh-CN` or `en` in `settings.json`. Older files default to
  Simplified Chinese. Global shortcuts start disabled. Ctrl+N works in the list
  even when no global shortcut is configured.
- Blank input disables the shortcut. Invalid or unavailable combinations show an
  error and keep the previous registration.
- The OS backend supports Windows, macOS, and Linux X11. Native Wayland global
  shortcuts and activation are currently unsupported.
- Tests cover real ImGui input focus, typing, language selection, settings
  persistence and safe shortcut replacement using a fake OS registrar.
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
  submit the task. Double Enter afterward or the right arrow creates it.
- Preserve Chinese titles through saving and reopening the app.
- Keep the Rust and Dear ImGui architecture. No Cargo dependencies were changed.
- Unit coverage includes actual Chinese glyphs, IME commits into the focused
  task input, composition key handling, cancellation, and Chinese persistence.
- Native Windows/macOS Chinese IME interaction still needs checking on those OSes.

## Implemented: delayed removal of completed tasks

The user requested removal of the Delete buttons. Checking a task completes it
and starts a user-defined removal delay, defaulting to **5 seconds**, configured
in Settings. During that interval, unchecking cancels removal and keeps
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
  saved with the green check. Existing settings default to 5 seconds.
- Save the delay alongside the global shortcut in `settings.json`; changing
  either setting preserves the other.
- Each completion captures its delay. Setting changes apply to subsequent
  completions; timers already running retain their original duration.
- Fill the row from left to right with a darker translucent tint. Keep the
  checkbox centered and the row height fixed throughout the undo interval.
- When full, scatter the letters and glass fragments, then close the gap
  within 360 ms. Advance timers while minimized and retain stable widget
  identities when rows expire.

## Implemented: multiline tasks and double Enter submission

The user requested multiline task content and double Enter to submit.

- Replace the single-line task field with a multiline editor. Enter inserts a
  line break; two consecutive distinct Enter presses submit nonblank content.
- Remove the two submission line breaks, clear the editor, and retain internal
  line breaks in task display, JSON storage, and completion undo.
- Use the right arrow as an alternative submission action. Ignore blank
  content and trim leading and trailing whitespace.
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

## Implemented: Windows window without a native title bar

- The user clarified that the unwanted shell window meant the native title bar.
- Disable native window decorations when creating the Windows app window.
- Use the full non-interactive surface to move the window. Put minimize and
  quit icons next to the gear in the list toolbar.
- Keep the existing native decorations on Linux/macOS and keep the Windows
  console suppression. No dependency changes are needed.
- Add a unit test for platform-specific window attributes. Native Windows
  interaction still needs checking on Windows.

## Development requirements

- Include unit tests.
- Commit each completed, verified change locally using Conventional Commits.
  Include the commit hash in the handoff. Push only with user authorization.
- Record project decisions in `MEMORY.md` and feature requests in this file.
- When the user is away, record routine decisions and defer questions until the
  requested work is complete.
- Manage project dependencies autonomously. Ask the user to install missing
  system-level dependencies and wait; never use temporary or portable substitutes
  for system-level dependencies.
