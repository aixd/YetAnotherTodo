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
| Keep the list always on top and replace the pin and Undock controls with a magnet | Implemented and tested in the list, floating panel and Settings |
| Resize the main window by dragging a small arc at the bottom right | Implemented for the undocked list and Settings with a DPI-aware minimum |
| Remove the dark outer stroke | Shader and Windows frame updated, native visual check pending |
| Remove the faint highlight around the main window | Removed from both list layouts and Settings. Quick entry retains its highlight. |
| Match the expanded dock to the undocked list size | Uses the pre-dock client size, capped at the work area |
| Retract the floating list sooner and faster on pointer leave | Implemented and tested |
| Drag the list from any non-interactive area | Implemented, native dragging check pending |
| Minimal Quick add with a right-arrow submit button | Implemented |
| Fade AddTask in and out | Implemented with reversible timing and input blocked on dismissal |
| Enlarge only the AddTask text and hint, preserving the original glass and dimensions | Implemented with multiline fitting |
| Configurable global shortcut for centered glass quick entry | Implemented; native desktop checks pending |
| Floating list with animated edge docking and hover expansion | Implemented; native desktop checks pending |
| Chinese text input in the new-task field | Implemented; native IME interaction checks pending |
| Portable releases with Chinese font included | Implemented; font embedded in each executable |
| Hold a task to delete it without a checkbox | Implemented in both lists with early cancellation |
| Shorten the setting label to “长按删除” and omit the range beside it | Implemented. The numeric field keeps its ms unit. |
| Adjust hold time with a left slider and right millisecond field | 50 ms slider steps, exact input from 500 to 2500 ms, default 1000 ms |
| Press Enter once in an empty editor to dismiss it | Implemented for Enter and keypad Enter |
| Multiline task content with double Enter to submit | Implemented |
| Launch on Windows without a command prompt window | Implemented |
| Remove the native Windows title bar | Implemented |
| Eliminate the rectangular Windows backdrop around glass corners | System backdrop and shadow disabled, native visual check pending |
| Remove the heading, count, inline editor, Add and Quick add controls | Implemented for the main and floating lists |
| Prevent task interaction while editing settings | Implemented with page switching and shortcut suppression |
| Center the Add task bar at 50% of the work area width | Implemented with a localized hint and DPI-aware sizing |
| Double-click a task to copy its full text | Implemented in both lists, with two soft flashes after a successful write |
| Replace the countdown text with a darker fill and shatter the row at the end | Fill while holding, shatter after saving |
| Add a light separator between adjacent tasks | Implemented in both lists |
| Persistent Simplified Chinese and English language choice | Implemented, including migration and rollback on save errors |
| Remove hover tips and use the clickable hand cursor | Implemented and tested in ImGui and the cursor mapper |
| Expand regression tests for the revised UI and settings | 85 passed on Linux, Windows test build passed |

## Existing demo behavior

- Press Ctrl+N in the list or use a configured global shortcut to open the editor.
- Enter closes a blank editor. With content, Enter inserts a line and double
  Enter or the arrow submits the task.
- Double-click a task to copy it. Dragging the text still moves the list.
- Hold a task to delete it. The default is 1000 ms. Release early to cancel.
- Save tasks locally and reload them on startup.

The user supplied Windows screenshots of the previous glass layout. Native
checks of the revised frame and controls are pending.

## Window refinements requested after Windows testing

- Remove the three Windows caption controls from the list and quick entry.
  Align the native window outline with the glass corners. Remove the decorative
  checkmarks and task checkboxes.
- Allow dragging from the entire list surface, including task text and empty
  space. Keep editing, scrolling and buttons interactive.
- Show only the editor, its placeholder and a right-arrow submit icon in Quick add.
- Keep minimize, exit, settings and magnet at the top left. Use a pointing hand
  on buttons and tasks. Hovering must never create a tooltip window.
- Show a resize cursor and highlight the lower-right arc on hover. Keep
  resizing separate from moving the window, holding a task and saving Settings.
- Allow dragging from the space vacated by the previous input and shortcut controls.
- Prevent Windows from painting a rectangular backdrop or shadow behind the
  rounded shader. Remove the dark edge tint and native border painting.
  Clip the frame to the same radius after resize and DPI changes.

## Implemented: glass quick entry and floating task list

- Center the editor on the pointer's monitor at 50% of the available
  width. Keep it 76 logical pixels tall. Focus the saved draft or show
  “连续按两次回车添加任务” in Chinese and “Press Enter twice to add a task” in English.
- Preserve the transparent field and arrow position. Enlarge the type for
  one or two lines and fit three visible lines before scrolling.
- Fade the entire bar in over 160 ms and out over 120 ms. Accept input as
  soon as it opens. Reopening during dismissal reverses the animation.
- Keep Chinese input and multiline editing. Double Enter or the right arrow
  saves and dismisses. Escape and focus loss keep the draft. Failed saves
  offer a retry without duplicating the task.
- Drag the list near the left, right, top or bottom edge and release to
  shrink the list into a small tab. Hover to restore the previous size over
  280 ms, fitting the panel within the work area. On pointer
  leave, wait 120 ms and retract over 160 ms. Returning during the wait
  cancels retraction. Drag the panel away to restore the full window.
- Keep the list always on top. Enable docking at launch and highlight the
  magnet in blue. Turning it off prevents snapping and restores a docked
  window to its previous size at the center of the display.
- Preserve copying, deletion and scrolling in the floating list. Briefly reveal
  new tasks after quick entry. Preserve the saved task format.
- Native blur depends on the compositor. Native Wayland does not provide
  absolute window placement. Native interaction checks remain pending.

## Inline Settings and global add-task shortcut

### Summary

Settings contains a language selector, global shortcut and gesture instructions.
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

## Task gestures and deletion

- Double-click the same row to copy its full text. Only a successful clipboard
  write triggers two soft blue flashes. Holding the second click cannot delete.
- In Settings, drag the slider in 50 ms steps or type an integer from 500 to 2500 ms.
  Valid edits move the thumb immediately. Save applies the duration to both
  lists and persists `hold_to_delete_ms`. Cancel restores the saved value.
- Fill the row from left to right over the selected duration. Cancel on
  early release, leaving the row, dragging, scrolling, loss of focus,
  Quick add or Settings.
- Remove the task from `tasks.json` only at the threshold. After saving, scatter
  the letters and glass fragments and close the gap over 360 ms. The next task
  requires a fresh press. On failure, keep the row visible and offer **Retry save**.
- Continue reading older task files and preserve the unused delay value when
  saving existing settings.

## Implemented: multiline tasks and double Enter submission

The user requested multiline task content and double Enter to submit.

- Replace the single-line task field with a multiline editor. Enter inserts a
  line break; two consecutive distinct Enter presses submit nonblank content.
- Remove the two submission line breaks, clear the editor, and retain internal
  line breaks in task display, JSON storage and clipboard copies.
- Use the right arrow as an alternative submission action. Ignore blank
  content and trim leading and trailing whitespace.
- Typing, caret/selection changes, focus loss, shortcut refocusing, or IME events
  reset the Enter sequence. Holding Enter and pasted blank lines do not submit.
- Keep Chinese IME confirmation separate from task submission. Support regular
  and keypad Enter. There is no timing limit between the two presses.
- Preserve the existing JSON schema and dependencies. Existing tasks stay compatible.
- Unit tests cover ImGui editing and persistence. Interactive desktop
  checks are still pending on each OS.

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
