use crate::{fonts, ime::InputMethod};
use glium::{
    Blend, Display, DrawParameters, Program, Surface,
    draw_parameters::{BlendingFunction, LinearBlendingFactor},
    glutin::{
        config::{ConfigTemplateBuilder, GlConfig},
        context::ContextAttributesBuilder,
        display::{GetGlDisplay, GlDisplay},
        prelude::NotCurrentGlContext,
        surface::WindowSurface,
    },
    index::{NoIndices, PrimitiveType},
    uniform,
    vertex::EmptyVertexAttributes,
    winit::{
        event::{Event, WindowEvent},
        event_loop::EventLoop,
        raw_window_handle::HasWindowHandle,
        window::{CursorIcon, Window, WindowAttributes},
    },
};
use glutin_winit::{DisplayBuilder, GlWindow};
use imgui::{Context, StyleColor, SuspendedContext};
use imgui_glium_renderer::Renderer;
use imgui_winit_support::{HiDpiMode, WinitPlatform};
use std::{error::Error, time::Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const CORNER_RADIUS: f32 = 22.0;

// ImGui's fallback clipboard is private to one context on Linux. Open the
// system clipboard lazily and keep the X11 selection alive between frames.
#[derive(Default)]
pub struct Clipboard(Option<arboard::Clipboard>);

impl Clipboard {
    pub fn write(&mut self, value: &str) -> bool {
        match self.open().and_then(|clipboard| clipboard.set_text(value)) {
            Ok(()) => true,
            Err(error) => {
                eprintln!("Could not copy text: {error}");
                false
            }
        }
    }

    fn open(&mut self) -> std::result::Result<&mut arboard::Clipboard, arboard::Error> {
        if let Some(ref mut clipboard) = self.0 {
            return Ok(clipboard);
        }
        Ok(self.0.insert(arboard::Clipboard::new()?))
    }
}

impl imgui::ClipboardBackend for Clipboard {
    fn get(&mut self) -> Option<String> {
        self.open()
            .ok()?
            .get_text()
            .ok()
            .filter(|s| !s.contains('\0'))
    }

    fn set(&mut self, value: &str) {
        self.write(value);
    }
}

#[cfg(any(target_os = "windows", test))]
fn corner_diameter(width: u32, height: u32, scale: f64) -> i32 {
    ((2.0 * f64::from(CORNER_RADIUS) * scale).round() as u32)
        .min(width)
        .min(height) as i32
}

// imgui-winit-support 0.13 translates Hand to Grab. Keep the native cursor
// stable across frames and use the pointing hand for clickable controls.
fn native_cursor(cursor: imgui::MouseCursor) -> CursorIcon {
    use imgui::MouseCursor::*;
    match cursor {
        Arrow => CursorIcon::Default,
        Hand => CursorIcon::Pointer,
        TextInput => CursorIcon::Text,
        ResizeAll => CursorIcon::Move,
        ResizeNS => CursorIcon::NsResize,
        ResizeEW => CursorIcon::EwResize,
        ResizeNESW => CursorIcon::NeswResize,
        ResizeNWSE => CursorIcon::NwseResize,
        NotAllowed => CursorIcon::NotAllowed,
    }
}

#[cfg(target_os = "windows")]
#[path = "windows_frame.rs"]
mod windows_frame;

fn create_window(
    events: &EventLoop<u32>,
    attrs: WindowAttributes,
) -> Result<(Window, Display<WindowSurface>, bool)> {
    let attrs = attrs
        .with_transparent(true)
        .with_blur(!cfg!(target_os = "windows"));
    #[cfg(target_os = "windows")]
    let attrs = {
        use glium::winit::platform::windows::{
            BackdropType, CornerPreference, WindowAttributesExtWindows,
        };
        attrs
            // A full-window Acrylic backdrop is still visible outside our
            // alpha contour, even when Windows accepts a rounded HWND region.
            .with_system_backdrop(BackdropType::None)
            .with_undecorated_shadow(false)
            .with_corner_preference(CornerPreference::DoNotRound)
            .with_border_color(None)
    };
    // Prefer ARGB visuals on X11, but accept an opaque visual if the driver
    // offers no others. WGL transparency comes from DWM, not TRANSPARENT_ARB.
    let template = ConfigTemplateBuilder::new()
        .with_alpha_size(8)
        .with_transparency(cfg!(target_os = "macos"));
    let (window, config) = DisplayBuilder::new()
        .with_window_attributes(Some(attrs))
        .build(events, template, |configs| {
            configs
                .reduce(|a, b| {
                    if a.supports_transparency() != Some(true)
                        && b.supports_transparency() == Some(true)
                    {
                        b
                    } else {
                        a
                    }
                })
                .expect("OpenGL requires a compatible framebuffer")
        })?;
    let window = window.ok_or("Could not create the desktop window")?;
    #[cfg(target_os = "windows")]
    windows_frame::install(&window)?;
    let transparent = cfg!(target_os = "windows") || config.supports_transparency().unwrap_or(true);
    let gl = config.display();
    let surface_attrs = window.build_surface_attributes(Default::default())?;
    let context_attrs =
        ContextAttributesBuilder::new().build(Some(window.window_handle()?.as_raw()));
    // SAFETY: both objects use the selected config and the live native window.
    let (surface, context) = unsafe {
        (
            gl.create_window_surface(&config, &surface_attrs)?,
            gl.create_context(&config, &context_attrs)?,
        )
    };
    let display = Display::from_context_surface(context.make_current(&surface)?, surface)?;
    Ok((window, display, transparent))
}

pub fn style(context: &mut Context) {
    use StyleColor::*;
    let s = context.style_mut();
    s.use_light_colors();
    s.window_padding = [22.0, 20.0];
    s.frame_padding = [10.0, 7.0];
    s.item_spacing = [10.0, 10.0];
    s.window_border_size = 0.0;
    s.frame_border_size = 1.0;
    s.frame_rounding = 10.0;
    s.child_rounding = 12.0;
    s.scrollbar_size = 7.0;
    s.scrollbar_rounding = 5.0;
    s.colors[WindowBg as usize] = [0.0; 4];
    s.colors[ChildBg as usize] = [0.0; 4];
    s.colors[Text as usize] = [0.08, 0.14, 0.25, 1.0];
    s.colors[TextDisabled as usize] = [0.23, 0.30, 0.42, 1.0];
    s.colors[Border as usize] = [1.0, 1.0, 1.0, 0.78];
    s.colors[Separator as usize] = [0.18, 0.32, 0.49, 0.18];
    s.colors[FrameBg as usize] = [1.0, 1.0, 1.0, 0.60];
    s.colors[FrameBgHovered as usize] = [1.0, 1.0, 1.0, 0.78];
    s.colors[FrameBgActive as usize] = [1.0, 1.0, 1.0, 0.9];
    s.colors[Button as usize] = [1.0, 1.0, 1.0, 0.45];
    s.colors[ButtonHovered as usize] = [1.0, 1.0, 1.0, 0.83];
    s.colors[ButtonActive as usize] = [0.68, 0.82, 1.0, 0.95];
    s.colors[CheckMark as usize] = [0.16, 0.38, 0.92, 1.0];
}

pub enum View {
    List,
    Quick { opacity: f32, closing: bool },
}

// Multiply the already composed, premultiplied frame once. This keeps the
// glass, rim, input, IME text and custom arrow in sync without fading twice.
fn fade_blend(opacity: f32, transparent: bool) -> Blend {
    let multiply = BlendingFunction::Addition {
        // Opaque visuals can fade the contents into the glass but cannot
        // reveal the desktop through the native window.
        source: if transparent {
            LinearBlendingFactor::Zero
        } else {
            LinearBlendingFactor::OneMinusConstantAlpha
        },
        destination: LinearBlendingFactor::ConstantAlpha,
    };
    Blend {
        color: multiply,
        alpha: multiply,
        constant_value: (0.0, 0.0, 0.0, opacity),
    }
}

pub struct Glass {
    context: Option<SuspendedContext>,
    platform: WinitPlatform,
    cursor: Option<CursorIcon>,
    pub ime: InputMethod,
    renderer: Renderer,
    last_entry: imgui::OwnedDrawData,
    shader: Program,
    display: Display<WindowSurface>,
    transparent: bool,
    last_frame: Instant,
    #[cfg(target_os = "windows")]
    clip_geometry: (glium::winit::dpi::PhysicalSize<u32>, f64),
    pub window: Window,
}

impl Glass {
    pub fn new(
        events: &EventLoop<u32>,
        attrs: WindowAttributes,
        raster_scale: f32,
    ) -> Result<Self> {
        let (window, display, transparent) = create_window(events, attrs)?;
        let mut ctx = Context::create();
        ctx.set_ini_filename(None);
        ctx.set_clipboard_backend(Clipboard::default());
        style(&mut ctx);
        let mut platform = WinitPlatform::new(&mut ctx);
        platform.attach_window(ctx.io_mut(), &window, HiDpiMode::Default);
        // Rasterize the larger entry glyphs at their display size. Limit extra
        // atlas memory on HiDPI screens without reducing the native list scale.
        let scale = window.scale_factor() as f32;
        fonts::configure(&mut ctx, (scale * raster_scale).min(2.0).max(scale));
        let ime = InputMethod::install(ctx.io_mut());
        let renderer = Renderer::new(&mut ctx, &display)?;
        ctx.fonts().clear_tex_data();
        let shader = Program::from_source(
            &display,
            "#version 150
            void main() {
                vec2 corner = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
                gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
            }",
            include_str!("glass.frag"),
            None,
        )?;
        Ok(Self {
            context: Some(ctx.suspend()),
            platform,
            cursor: Some(CursorIcon::Default),
            ime,
            renderer,
            last_entry: Default::default(),
            shader,
            display,
            transparent,
            last_frame: Instant::now(),
            #[cfg(target_os = "windows")]
            clip_geometry: (window.inner_size(), window.scale_factor()),
            window,
        })
    }

    fn activate(&mut self) -> Context {
        self.context
            .take()
            .unwrap()
            .activate()
            .expect("only one ImGui window can draw at a time")
    }

    pub fn handle(&mut self, event: &Event<u32>) {
        let Event::WindowEvent { event: e, .. } = event else {
            return;
        };
        let mut ctx = self.activate();
        if self.ime.handle_event(e, ctx.io_mut()) {
            self.platform
                .handle_event(ctx.io_mut(), &self.window, event);
        }
        if let WindowEvent::Resized(size) = e
            && size.width > 0
            && size.height > 0
        {
            self.display.resize((*size).into());
        }
        #[cfg(target_os = "windows")]
        if matches!(
            e,
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
        ) {
            // Changing a Win32 region can itself send window-position messages.
            // Apply each size/DPI combination only once, even during docking.
            let geometry = (self.window.inner_size(), self.window.scale_factor());
            if geometry != self.clip_geometry {
                self.clip_geometry = geometry;
                windows_frame::clip(&self.window, geometry.0);
            }
        }
        self.context = Some(ctx.suspend());
    }

    pub fn hide_popup(&mut self) {
        self.window.set_visible(false);
        self.last_entry = Default::default();
    }

    pub fn draw(&mut self, paint: impl FnOnce(&imgui::Ui) -> View) -> Result<()> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let mut ctx = self.activate();
        let now = Instant::now();
        ctx.io_mut().update_delta_time(now - self.last_frame);
        self.last_frame = now;
        self.platform.prepare_frame(ctx.io_mut(), &self.window)?;
        self.ime.begin_frame();
        let ui = ctx.frame();
        let view = paint(ui);
        let quick = matches!(view, View::Quick { .. });
        let closing = matches!(view, View::Quick { closing: true, .. });
        if !closing {
            self.ime.draw_preedit(ui);
        }
        let cursor = ui
            .mouse_cursor()
            .filter(|_| !ui.io().mouse_draw_cursor)
            .map(native_cursor);
        if self.cursor != cursor {
            self.window.set_cursor_visible(cursor.is_some());
            if let Some(icon) = cursor {
                self.window.set_cursor(icon);
            }
            self.cursor = cursor;
        }
        let mut frame = self.display.draw();
        let drawn = (|| -> Result<()> {
            let (w, h) = frame.get_dimensions();
            let uniforms = uniform! {
                size: [w as f32, h as f32],
                scale: self.window.scale_factor() as f32,
                rounding: if self.transparent { CORNER_RADIUS } else { 0.0 },
                opacity: if !self.transparent { 1.0f32 } else if quick { 0.78 } else { 0.87 },
                quick: quick,
                nativeClip: cfg!(target_os = "windows"),
            };
            frame.draw(
                EmptyVertexAttributes { len: 3 },
                NoIndices(PrimitiveType::TrianglesList),
                &self.shader,
                &uniforms,
                &Default::default(),
            )?;
            let data = ctx.render();
            if closing {
                // Drain input events without editing or submitting another task.
                if let Some(saved) = self.last_entry.draw_data() {
                    self.renderer.render(&mut frame, saved)?;
                }
            } else {
                if quick {
                    self.last_entry = data.into();
                }
                self.renderer.render(&mut frame, data)?;
            }
            if let View::Quick { opacity, .. } = view
                && opacity < 1.0
            {
                frame.draw(
                    EmptyVertexAttributes { len: 3 },
                    NoIndices(PrimitiveType::TrianglesList),
                    &self.shader,
                    &uniforms,
                    &DrawParameters {
                        blend: fade_blend(opacity, self.transparent),
                        ..Default::default()
                    },
                )?;
            }
            Ok(())
        })();
        self.ime.update_window(&self.window, ctx.io());
        self.context = Some(ctx.suspend());
        frame.finish()?;
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use imgui::MouseCursor;

    #[test]
    fn hand_is_a_native_pointer_and_editing_retains_the_text_cursor() {
        assert_eq!(native_cursor(MouseCursor::Hand), CursorIcon::Pointer);
        assert_eq!(native_cursor(MouseCursor::TextInput), CursorIcon::Text);
        assert_eq!(native_cursor(MouseCursor::Arrow), CursorIcon::Default);
    }

    #[test]
    fn corner_diameter_scales_for_all_windows_and_clamps_to_the_tab() {
        for (scale, diameter) in [(1.0, 44), (1.25, 55), (1.5, 66), (2.0, 88)] {
            for size in [
                crate::QUICK_FALLBACK,
                crate::LIST_SIZE,
                crate::floating::MIN_LIST_SIZE,
            ] {
                let physical = size.to_physical::<u32>(scale);
                assert_eq!(
                    corner_diameter(physical.width, physical.height, scale),
                    diameter
                );
            }
        }
        assert_eq!(corner_diameter(33, 126, 1.5), 33);
        assert_eq!(corner_diameter(126, 33, 1.5), 33);
    }
}
