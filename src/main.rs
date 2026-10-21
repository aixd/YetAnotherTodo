mod app;

use glium::{Surface, backend::glutin::SimpleWindowBuilder, winit};
use imgui_winit_support::{HiDpiMode, WinitPlatform};
use std::{
    error::Error,
    time::{Duration, Instant},
};
use winit::event::{Event, WindowEvent};

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = app::TodoApp::load()?;
    let event_loop = winit::event_loop::EventLoop::new()?;
    let (window, display) = SimpleWindowBuilder::new()
        .with_title("Todo Demo")
        .with_inner_size(480, 560)
        .build(&event_loop);
    window.set_min_inner_size(Some(winit::dpi::LogicalSize::new(340.0, 300.0)));

    let mut imgui = imgui::Context::create();
    imgui.set_ini_filename(None);
    imgui.style_mut().use_light_colors();
    imgui.style_mut().window_padding = [20.0, 20.0];
    imgui.style_mut().frame_padding = [8.0, 6.0];
    imgui.style_mut().item_spacing = [8.0, 10.0];

    let mut platform = WinitPlatform::new(&mut imgui);
    platform.attach_window(imgui.io_mut(), &window, HiDpiMode::Default);
    let scale = platform.hidpi_factor() as f32;
    imgui
        .fonts()
        .add_font(&[imgui::FontSource::DefaultFontData {
            config: Some(imgui::FontConfig {
                size_pixels: 16.0 * scale,
                ..Default::default()
            }),
        }]);
    imgui.io_mut().font_global_scale = 1.0 / scale;

    let mut renderer = imgui_glium_renderer::Renderer::new(&mut imgui, &display)?;
    let mut last_frame = Instant::now();
    let mut next_frame = Instant::now();

    // Keep this small demo's window and renderer setup together.
    #[allow(deprecated)]
    event_loop.run(move |event, target| {
        platform.handle_event(imgui.io_mut(), &window, &event);
        match event {
            Event::AboutToWait => {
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
                    platform.prepare_render(ui, &window);

                    let mut frame = display.draw();
                    frame.clear_color(0.97, 0.97, 0.97, 1.0);
                    if let Err(error) = renderer.render(&mut frame, imgui.render()) {
                        eprintln!("Could not render the window: {error}");
                        target.exit();
                    }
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
