use imgui::{FontConfig, FontGlyphRanges, FontId, FontSource};

pub const LICENSE: &str = include_str!("../assets/fonts/OFL.txt");
pub const LINE_HEIGHT: f32 = 19.0;

pub fn quick_scale() -> f32 {
    (LINE_HEIGHT * 1.5).floor() / LINE_HEIGHT
}

pub fn configure(context: &mut imgui::Context, scale: f32) -> FontId {
    let size = LINE_HEIGHT * scale;
    // Use the same proportional typeface for the controls and Chinese text.
    let font = context.fonts().add_font(&[FontSource::TtfData {
        // Embed the permanent, licensed font asset in every build. Chinese
        // rendering needs neither system fonts nor runtime downloads.
        data: include_bytes!("../assets/fonts/NotoSansSC-Regular.otf"),
        size_pixels: size,
        config: Some(FontConfig {
            glyph_ranges: FontGlyphRanges::chinese_full(),
            // Keep the full Chinese atlas reasonably small on HiDPI displays.
            oversample_h: 1,
            oversample_v: 1,
            ..Default::default()
        }),
    }]);
    context.fonts().tex_desired_width = 2048;
    context.io_mut().font_global_scale = 1.0 / scale;
    font
}
