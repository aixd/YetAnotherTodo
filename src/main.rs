#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod app;
mod desktop;
mod dock;
mod floating;
mod fonts;
mod glass;
mod i18n;
mod ime;
mod settings;
mod shortcut;
mod task_input;

use app::{TodoApp, WindowAction};
use glass::Glass;
use glium::winit::{
    self,
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    keyboard::{Key, NamedKey},
    window::{Window, WindowLevel},
};
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use i18n::{Language, Text};
use std::{
    error::Error,
    time::{Duration, Instant},
};

// Used while hidden and when the window system cannot identify a monitor.
const QUICK_FALLBACK: LogicalSize<f64> = LogicalSize::new(760.0, 76.0);
const LIST_SIZE: LogicalSize<f64> = LogicalSize::new(540.0, 560.0);

fn popup_attributes(title: &str) -> winit::window::WindowAttributes {
    let attrs = Window::default_attributes()
        .with_title(title)
        .with_visible(false)
        .with_decorations(false)
        .with_resizable(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_inner_size(QUICK_FALLBACK);
    #[cfg(target_os = "windows")]
    let attrs = {
        use winit::platform::windows::WindowAttributesExtWindows;
        attrs.with_skip_taskbar(true)
    };
    attrs
}

fn show_popup(window: &Window, list: &Window) {
    if window.is_minimized() == Some(true) {
        window.set_minimized(false);
    }
    center_popup(window, list);
    window.set_visible(true);
    window.focus_window();
    window.request_redraw();
}

fn quick_rect(area: dock::Rect, scale: f64) -> dock::Rect {
    // The work area is already in physical pixels. Only scale the minimum
    // width for the localized hint and the fixed height of the editor.
    let width = (f64::from(area.w) * 0.60).max(360.0 * scale);
    area.centered(
        width.round() as i32,
        (QUICK_FALLBACK.height * scale).round() as i32,
    )
}

fn center_popup(window: &Window, list: &Window) {
    if let Some((area, scale)) = desktop::area(list, true) {
        desktop::place(window, quick_rect(area, scale));
    }
}

fn open_quick(app: &mut TodoApp, window: &Window, list: &Window) {
    app.set_quick(true);
    if app.quick_open() {
        show_popup(window, list);
    }
}

fn dismiss(app: &mut TodoApp, window: &Window) {
    app.set_quick(false);
    window.set_visible(false);
}

fn closing(event: &WindowEvent, popup: &Glass) -> bool {
    matches!(event, WindowEvent::CloseRequested)
        || matches!(event, WindowEvent::KeyboardInput { event: key, .. }
            if key.logical_key == Key::Named(NamedKey::Escape)
                && key.state.is_pressed() && !popup.ime.composing())
}

fn window_level(pinned: bool) -> WindowLevel {
    if pinned {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }
}

fn apply_shortcut(
    shortcuts: &mut Result<shortcut::Shortcuts, String>,
    text: &str,
) -> Result<(), Text> {
    match shortcuts {
        Ok(shortcuts) => shortcuts.apply(text),
        Err(_) if text.is_empty() => Ok(()),
        Err(_) => Err(Text::ShortcutUnavailable),
    }
}

fn window_attributes(language: Language, pinned: bool) -> winit::window::WindowAttributes {
    winit::window::Window::default_attributes()
        .with_title(language.text(Text::List))
        .with_inner_size(LIST_SIZE)
        .with_window_level(window_level(pinned))
        .with_visible(false)
        .with_decorations(!cfg!(target_os = "windows"))
}

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--font-license")
    {
        print!("{}", fonts::LICENSE);
        return Ok(());
    }
    let mut app = app::TodoApp::load()?;
    let mut event_loop_builder = winit::event_loop::EventLoop::<u32>::with_user_event();
    // The global-hotkey backend uses X11. Use the same window system when it is
    // available so activation can work as well as receiving the shortcut.
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some() {
        use winit::platform::x11::EventLoopBuilderExtX11;
        event_loop_builder.with_x11();
    }
    let event_loop = event_loop_builder.build()?;
    let proxy = event_loop.create_proxy();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state == HotKeyState::Pressed {
            let _ = proxy.send_event(event.id);
        }
    }));
    let mut shortcuts = shortcut::Shortcuts::new();
    app.restore_shortcut(|text| apply_shortcut(&mut shortcuts, text));
    let atlas = imgui::SharedFontAtlas::create();
    let language = app.language();
    let mut list = Glass::new(
        &event_loop,
        window_attributes(language, app.pinned()),
        atlas.clone(),
        None,
    )?;
    list.window
        .set_min_inner_size(Some(floating::MIN_LIST_SIZE));
    let font_scale = Some(list.window.scale_factor() as f32);
    let mut quick = Glass::new(
        &event_loop,
        popup_attributes(language.text(Text::AddTask)),
        atlas,
        font_scale,
    )?;
    list.window.set_visible(true);
    let mut floating = floating::Floating::default();
    let mut clipboard = glass::Clipboard::default();
    let mut recenter_quick = false;
    let mut next_frame = Instant::now();

    #[allow(deprecated)]
    event_loop.run(move |event, target| {
        let now = Instant::now();
        match &event {
            Event::UserEvent(id) if shortcuts.as_ref().is_ok_and(|s| s.matches(*id)) => {
                if app.settings_active() {
                    list.window.focus_window();
                } else {
                    open_quick(&mut app, &quick.window, &list.window);
                }
                next_frame = now;
            }
            Event::AboutToWait => {
                if now >= next_frame {
                    app.tick(now);
                    floating.tick(&list.window, now, app.settings_active());
                    let idle_tab = floating
                        .dock
                        .as_ref()
                        .is_some_and(|dock| !dock.showing_list(now) && !dock.animating(now));
                    if !idle_tab || app.settings_active() {
                        list.window.request_redraw();
                    }
                    if app.quick_open() {
                        quick.window.request_redraw();
                    }
                    let delay = if idle_tab && !app.quick_open() && !app.settings_active() {
                        250
                    } else {
                        16
                    };
                    next_frame = now + Duration::from_millis(delay);
                }
                target.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(next_frame));
            }
            Event::WindowEvent {
                window_id,
                event: e,
            } => {
                let is_quick = *window_id == quick.window.id();
                if is_quick {
                    if app.quick_open() && closing(e, &quick) {
                        dismiss(&mut app, &quick.window);
                        return;
                    }
                    quick.handle(&event);
                    if !app.quick_open() {
                        return;
                    }
                    match e {
                        WindowEvent::ScaleFactorChanged { .. } => {
                            // Winit applies the OS's suggested rectangle after
                            // this callback. Recenter once that resize is done.
                            recenter_quick = true;
                            quick.window.request_redraw();
                        }
                        WindowEvent::RedrawRequested if recenter_quick => {
                            recenter_quick = false;
                            center_popup(&quick.window, &list.window);
                        }
                        WindowEvent::Focused(false) => {
                            dismiss(&mut app, &quick.window);
                            return;
                        }
                        WindowEvent::Ime(_) => app.reset_task_submission(),
                        _ => {}
                    }
                } else {
                    if app.settings_active() && closing(e, &list) {
                        app.set_settings_open(false);
                        list.window.request_redraw();
                        return;
                    }
                    list.handle(&event);
                    if matches!(
                        e,
                        WindowEvent::Moved(_)
                            | WindowEvent::Focused(false)
                            | WindowEvent::CursorLeft { .. }
                            | WindowEvent::MouseWheel { .. }
                    ) {
                        // After a drag, the pointer can still be over the same
                        // text at the same window-relative coordinates.
                        app.cancel_task_press();
                    }
                    floating.event(&list.window, e, now);
                    if floating.dock.is_some()
                        && matches!(
                            e,
                            WindowEvent::CursorEntered { .. } | WindowEvent::CursorMoved { .. }
                        )
                    {
                        next_frame = next_frame.min(now + Duration::from_millis(16));
                    }
                    if matches!(e, WindowEvent::CloseRequested) {
                        target.exit();
                    }
                }
                if !matches!(e, WindowEvent::RedrawRequested) {
                    return;
                }
                let result = if is_quick {
                    quick.draw(true, |ui| app.draw_quick(ui))
                } else {
                    list.draw(false, |ui| match &floating.dock {
                        None => app.draw(ui),
                        Some(dock) => {
                            let alpha = dock.list_alpha(now);
                            if alpha > 0.0 {
                                let _fade = ui.push_style_var(imgui::StyleVar::Alpha(alpha));
                                app.draw_panel(ui);
                            }
                            if alpha < 1.0 {
                                app.draw_handle(ui, 1.0 - alpha);
                            }
                        }
                    })
                };
                if let Err(error) = result {
                    eprintln!("Could not render window: {error}");
                    target.exit();
                    return;
                }
                match app.take_window_action() {
                    Some(WindowAction::Drag) => floating.start_drag(&list.window),
                    Some(WindowAction::Copy(id)) => {
                        app.copy_task(id, now, |text| clipboard.write(text));
                    }
                    Some(WindowAction::DismissQuick) => dismiss(&mut app, &quick.window),
                    Some(WindowAction::Undock) => floating.undock(&list.window),
                    Some(WindowAction::QuickAdd) => {
                        open_quick(&mut app, &quick.window, &list.window)
                    }
                    Some(WindowAction::Settings) => {
                        if app.quick_open() {
                            quick.window.set_visible(false);
                        }
                        floating.pause();
                        app.set_settings_open(true);
                    }
                    Some(WindowAction::CancelSettings) => app.set_settings_open(false),
                    Some(WindowAction::SaveSettings) => {
                        app.save_settings(|text| apply_shortcut(&mut shortcuts, text));
                        list.window.set_title(app.language().text(Text::List));
                        quick.window.set_title(app.language().text(Text::AddTask));
                    }
                    Some(WindowAction::SetPinned(pinned)) => {
                        list.window.set_window_level(window_level(pinned))
                    }
                    Some(WindowAction::Added) => {
                        dismiss(&mut app, &quick.window);
                        if let Some(dock) = &mut floating.dock {
                            dock.reveal_added(now);
                        }
                        list.window.request_redraw();
                    }
                    Some(WindowAction::Minimize) => {
                        list.window.set_minimized(true);
                    }
                    Some(WindowAction::Close) => target.exit(),
                    None => {}
                }
            }
            _ => {}
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_windows_disables_native_window_decorations() {
        let attributes = window_attributes(Language::Chinese, true);
        assert_eq!(attributes.decorations, !cfg!(target_os = "windows"));
        assert_eq!(attributes.title, "待办事项");
        assert_eq!(window_attributes(Language::English, false).title, "Tasks");
    }

    #[test]
    fn pin_controls_the_main_window_level() {
        assert_eq!(
            window_attributes(Language::Chinese, true).window_level,
            WindowLevel::AlwaysOnTop
        );
        assert_eq!(
            window_attributes(Language::Chinese, false).window_level,
            WindowLevel::Normal
        );
    }

    #[test]
    fn quick_entry_starts_hidden_without_native_controls_and_fits_small_work_areas() {
        let area = dock::Rect {
            x: -900,
            y: 40,
            w: 900,
            h: 650,
        };
        let attrs = popup_attributes(Language::English.text(Text::AddTask));
        assert!(!attrs.visible && !attrs.decorations && !attrs.resizable);
        assert_eq!(attrs.inner_size, Some(QUICK_FALLBACK.into()));
        for scale in [1.0, 1.5] {
            let rect = quick_rect(area, scale);
            assert_eq!(rect.w, 540);
            assert_eq!(rect.h, (76.0 * scale) as i32);
            assert_eq!(rect.x - area.x, (area.w - rect.w) / 2);
            assert_eq!(rect.y - area.y, (area.h - rect.h) / 2);
        }
        let tiny = dock::Rect {
            w: 320,
            h: 70,
            ..area
        };
        assert_eq!(quick_rect(tiny, 1.25), tiny);
    }

    #[test]
    fn quick_entry_uses_sixty_percent_of_the_target_work_area_at_every_dpi() {
        for (width, scale, expected) in [(1920, 1.0, 1152), (2560, 1.5, 1536), (3840, 2.0, 2304)] {
            let area = dock::Rect {
                x: -width,
                y: -150,
                w: width,
                h: 1080,
            };
            let rect = quick_rect(area, scale);
            assert_eq!(rect.w, expected);
            assert_eq!(rect, area.centered(expected, (76.0 * scale) as i32));
        }
    }
}
