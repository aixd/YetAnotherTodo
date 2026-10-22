#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod app;
mod fonts;
mod ime;
mod settings;
mod shortcut;
mod task_input;

use glium::{Surface, backend::glutin::SimpleWindowBuilder, winit};
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use imgui_winit_support::{HiDpiMode, WinitPlatform};
use std::{
    error::Error,
    time::{Duration, Instant},
};
use winit::event::{Event, WindowEvent};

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
    let saved_shortcut = app.shortcut().to_owned();
    let result = match &mut shortcuts {
        Ok(shortcuts) => shortcuts.apply(&saved_shortcut),
        Err(error) => Err(format!("Global shortcuts unavailable: {error}")),
    };
    app.shortcut_result(&saved_shortcut, result);
    let (window, display) = SimpleWindowBuilder::new()
        .with_title("Todo Demo")
        .with_inner_size(860, 560)
        .build(&event_loop);
    window.set_min_inner_size(Some(winit::dpi::LogicalSize::new(660.0, 360.0)));

    let mut imgui = imgui::Context::create();
    imgui.set_ini_filename(None);
    imgui.style_mut().use_light_colors();
    imgui.style_mut().window_padding = [20.0, 20.0];
    imgui.style_mut().frame_padding = [8.0, 6.0];
    imgui.style_mut().item_spacing = [8.0, 10.0];

    let mut platform = WinitPlatform::new(&mut imgui);
    platform.attach_window(imgui.io_mut(), &window, HiDpiMode::Default);
    let scale = platform.hidpi_factor() as f32;
    fonts::configure(&mut imgui, scale);
    let mut input_method = ime::InputMethod::install(imgui.io_mut());

    let mut renderer = imgui_glium_renderer::Renderer::new(&mut imgui, &display)?;
    let mut last_frame = Instant::now();
    let mut next_frame = Instant::now();

    // Keep this small demo's window and renderer setup together.
    #[allow(deprecated)]
    event_loop.run(move |event, target| {
        let forward = match &event {
            Event::WindowEvent { event, .. } => {
                if matches!(event, WindowEvent::Ime(_) | WindowEvent::Focused(false)) {
                    app.reset_task_submission();
                }
                input_method.handle_event(event, imgui.io_mut())
            }
            _ => true,
        };
        if forward {
            platform.handle_event(imgui.io_mut(), &window, &event);
        }
        match event {
            Event::UserEvent(id) => {
                if shortcuts
                    .as_ref()
                    .is_ok_and(|shortcuts| shortcuts.matches(id))
                {
                    window.set_minimized(false);
                    window.focus_window();
                    app.request_new_task_focus();
                    window.request_redraw();
                }
            }
            Event::AboutToWait => {
                // Completion countdowns advance even while the window is minimized.
                app.tick(Instant::now());
                // Bound redraws so an idle todo window does not spin at full speed.
                if Instant::now() >= next_frame {
                    window.request_redraw();
                    next_frame = Instant::now() + Duration::from_millis(16);
                }
                target.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(next_frame));
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => target.exit(),
                WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                    display.resize((size.width, size.height));
                }
                WindowEvent::RedrawRequested => {
                    let size = window.inner_size();
                    if size.width == 0 || size.height == 0 {
                        return;
                    }
                    let now = Instant::now();
                    imgui.io_mut().update_delta_time(now - last_frame);
                    last_frame = now;
                    if let Err(error) = platform.prepare_frame(imgui.io_mut(), &window) {
                        eprintln!("Could not prepare the window: {error}");
                        target.exit();
                        return;
                    }
                    let ui = imgui.frame();
                    app.draw(ui);
                    input_method.draw_preedit(ui);
                    if let Some(text) = app.take_shortcut_request() {
                        let result = match &mut shortcuts {
                            Ok(shortcuts) => shortcuts.apply(&text),
                            Err(error) => Err(format!("Global shortcuts unavailable: {error}")),
                        };
                        app.shortcut_result(&text, result);
                    }
                    platform.prepare_render(ui, &window);

                    let mut frame = display.draw();
                    frame.clear_color(0.97, 0.97, 0.97, 1.0);
                    if let Err(error) = renderer.render(&mut frame, imgui.render()) {
                        eprintln!("Could not render the window: {error}");
                        target.exit();
                    }
                    input_method.update_window(&window, imgui.io());
                    if let Err(error) = frame.finish() {
                        eprintln!("Could not present the window: {error}");
                        target.exit();
                    }
                }
                _ => {}
            },
            _ => {}
        }
    })?;
    Ok(())
}
