//! `nuono-canvas` 公开 API 端到端集成测试。

use nuono_canvas::{
    BlendMode, Canvas, CanvasError, Color, FitMode, Image, LinearGradient, Point, Radius, Rect,
    ResizeFilter, Stroke,
};

fn pixel_at(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let idx = (y as usize * width as usize + x as usize) * 4;
    [rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3]]
}

#[test]
fn color_hex_parsing_and_opacity() -> Result<(), CanvasError> {
    assert_eq!(Color::parse_hex("#fff")?, Color::WHITE);
    assert_eq!(Color::parse_hex("0008")?, Color::rgba(0, 0, 0, 136));
    assert_eq!(Color::parse_hex("#3b82f6")?, Color::rgb(0x3b, 0x82, 0xf6));
    assert_eq!(
        Color::parse_hex("#3b82f680")?,
        Color::rgba(0x3b, 0x82, 0xf6, 0x80)
    );
    assert!(matches!(
        Color::parse_hex("#zzzzzz"),
        Err(CanvasError::InvalidParameter(_))
    ));
    assert_eq!(Color::WHITE.with_opacity(0.5).a, 128);
    Ok(())
}

#[test]
fn invalid_dimensions_return_error() {
    assert!(matches!(
        Canvas::new(0, 100, Color::WHITE),
        Err(CanvasError::InvalidDimensions {
            width: 0,
            height: 100
        })
    ));
    assert!(matches!(
        Image::from_rgba8(10, 10, vec![0; 10]),
        Err(CanvasError::PixelBufferMismatch {
            expected: 400,
            actual: 10
        })
    ));
}

#[test]
fn straight_rgba_premultiplied_round_trip() -> Result<(), CanvasError> {
    let mut raw = Vec::with_capacity(4 * 4);
    raw.extend_from_slice(&[255, 0, 0, 255]);
    raw.extend_from_slice(&[0, 200, 100, 128]);
    raw.extend_from_slice(&[50, 60, 70, 0]);
    raw.extend_from_slice(&[12, 34, 56, 255]);

    let img = Image::from_rgba8(2, 2, raw)?;
    let out = img.to_rgba8();

    assert_eq!(&out[0..4], &[255, 0, 0, 255]);
    // 半透明像素经预乘再反预乘允许 +-2 以内舍入误差。
    assert!((i16::from(out[5]) - 200).abs() <= 2);
    assert!((i16::from(out[6]) - 100).abs() <= 2);
    assert_eq!(out[7], 128);
    // 完全透明像素的 RGB 在预乘后归零。
    assert_eq!(&out[8..12], &[0, 0, 0, 0]);
    assert_eq!(&out[12..16], &[12, 34, 56, 255]);
    Ok(())
}

#[test]
fn vector_drawing_gradient_and_compositing() -> Result<(), CanvasError> {
    let mut canvas = Canvas::new(200, 120, Color::rgb(240, 244, 250))?;
    canvas.fill_rounded_rect(
        Rect::new(10.0, 10.0, 180.0, 100.0),
        Radius::uniform(16.0),
        Color::WHITE,
    );
    canvas.stroke_rounded_rect(
        Rect::new(10.0, 10.0, 180.0, 100.0),
        Radius::uniform(16.0),
        Stroke::new(2.0, Color::rgb(200, 210, 225)),
    );
    canvas.fill_circle(50.0, 60.0, 20.0, Color::rgb(16, 185, 129));
    canvas.stroke_ring(140.0, 60.0, 24.0, 5.0, 75.0, Color::rgb(59, 130, 246));
    canvas.stroke_line(
        Point::new(80.0, 90.0),
        Point::new(120.0, 90.0),
        Stroke::new(3.0, Color::BLACK),
    );
    canvas.stroke_polyline(
        &[
            Point::new(80.0, 30.0),
            Point::new(95.0, 20.0),
            Point::new(110.0, 35.0),
        ],
        Stroke::new(2.0, Color::rgb(239, 68, 68)),
    );
    canvas.fill_polygon(
        &[
            Point::new(15.0, 15.0),
            Point::new(25.0, 15.0),
            Point::new(20.0, 25.0),
        ],
        Color::rgb(245, 158, 11),
    );

    let gradient = LinearGradient::vertical(
        80.0,
        120.0,
        Color::rgba(0, 0, 0, 0),
        Color::rgba(0, 0, 0, 128),
    );
    canvas.fill_linear_gradient(Rect::new(0.0, 80.0, 200.0, 40.0), Radius::ZERO, &gradient);

    let rgba = canvas.to_rgba8();
    assert_eq!(pixel_at(&rgba, 200, 50, 60), [16, 185, 129, 255]);
    assert_eq!(pixel_at(&rgba, 200, 100, 60), [255, 255, 255, 255]);
    Ok(())
}

#[test]
fn simd_resize_crop_and_paste_circle() -> Result<(), CanvasError> {
    let mut raw = Vec::with_capacity(80 * 40 * 4);
    for _ in 0..(80 * 40) {
        raw.extend_from_slice(&[30, 120, 240, 255]);
    }
    let src = Image::from_rgba8(80, 40, raw)?;

    let contain = src.resize_fit(40, 40, FitMode::Contain, ResizeFilter::Lanczos3)?;
    assert_eq!((contain.width(), contain.height()), (40, 20));

    let cover = src.resize_fit(40, 40, FitMode::Cover, ResizeFilter::CatmullRom)?;
    assert_eq!((cover.width(), cover.height()), (40, 40));

    let cropped = src.crop(10, 5, 20, 15)?;
    assert_eq!((cropped.width(), cropped.height()), (20, 15));

    let mut canvas = Canvas::new(100, 100, Color::WHITE)?;
    canvas.paste_circle(&src, 20, 20, 60)?;
    canvas.paste_with(&cropped, 0, 0, 0.5, BlendMode::SourceOver);

    let rgba = canvas.to_rgba8();
    assert_eq!(pixel_at(&rgba, 100, 50, 50), [30, 120, 240, 255]);
    assert_eq!(pixel_at(&rgba, 100, 21, 21), [255, 255, 255, 255]);
    Ok(())
}

#[test]
fn canvas_round_corners_makes_outer_corners_transparent() -> Result<(), CanvasError> {
    let mut canvas = Canvas::new(64, 64, Color::rgb(20, 30, 40))?;
    canvas.round_corners(Radius::uniform(20.0));
    let rgba = canvas.to_rgba8();
    assert_eq!(pixel_at(&rgba, 64, 0, 0)[3], 0);
    assert_eq!(pixel_at(&rgba, 64, 32, 32), [20, 30, 40, 255]);
    Ok(())
}

#[cfg(all(feature = "png", feature = "jpeg", feature = "webp"))]
#[test]
fn encode_decode_and_limits_round_trip() -> Result<(), CanvasError> {
    use nuono_canvas::DecodeLimits;

    let mut canvas = Canvas::transparent(32, 24)?;
    canvas.fill_rect(Rect::new(0.0, 0.0, 16.0, 24.0), Color::rgb(220, 40, 60));

    let png = canvas.encode_png()?;
    assert_eq!(
        nuono_canvas::detect_format(&png),
        Some(nuono_canvas::ImageFormat::Png)
    );
    let info = Image::inspect(&png, DecodeLimits::default())?;
    assert_eq!((info.width, info.height), (32, 24));
    assert_eq!(info.format, nuono_canvas::ImageFormat::Png);
    assert!(matches!(
        Image::decode_as(
            &png,
            nuono_canvas::ImageFormat::Jpeg,
            DecodeLimits::default()
        ),
        Err(CanvasError::UnsupportedFormat(_))
    ));

    assert!(matches!(
        Image::decode_with_limits(&png, DecodeLimits::new().max_bytes(8)),
        Err(CanvasError::ImageTooLarge { .. })
    ));
    assert!(matches!(
        Image::decode_with_limits(&png, DecodeLimits::new().max_dimensions(16, 16)),
        Err(CanvasError::DimensionLimitExceeded { .. })
    ));
    assert!(matches!(
        Image::decode_with_limits(&png, DecodeLimits::new().max_pixels(100)),
        Err(CanvasError::PixelLimitExceeded { .. })
    ));

    let decoded_png = Image::decode(&png)?;
    let rgba = decoded_png.to_rgba8();
    assert_eq!(pixel_at(&rgba, 32, 4, 4), [220, 40, 60, 255]);
    assert_eq!(pixel_at(&rgba, 32, 24, 4)[3], 0);

    let jpeg = canvas.encode_jpeg(92, Color::WHITE)?;
    let decoded_jpeg = Image::decode(&jpeg)?;
    let jpeg_rgba = decoded_jpeg.to_rgba8();
    let bg_px = pixel_at(&jpeg_rgba, 32, 28, 12);
    assert!(bg_px[0] > 245 && bg_px[1] > 245 && bg_px[2] > 245);

    let webp = canvas.encode_webp()?;
    let decoded_webp = Image::decode(&webp)?;
    assert_eq!(
        pixel_at(&decoded_webp.to_rgba8(), 32, 4, 4),
        [220, 40, 60, 255]
    );
    Ok(())
}

#[cfg(feature = "blur")]
#[test]
fn simd_gaussian_blur_smooths_edges() -> Result<(), CanvasError> {
    let mut canvas = Canvas::new(64, 64, Color::BLACK)?;
    canvas.fill_rect(Rect::new(0.0, 0.0, 32.0, 64.0), Color::WHITE);
    canvas.blur(6)?;

    let rgba = canvas.to_rgba8();
    let left = pixel_at(&rgba, 64, 2, 32)[0];
    let edge = pixel_at(&rgba, 64, 32, 32)[0];
    let right = pixel_at(&rgba, 64, 61, 32)[0];
    assert!(left > 240, "左侧内部应接近白色，实际 {left}");
    assert!(edge > 40 && edge < 215, "边界像素应呈过渡灰阶，实际 {edge}");
    assert!(right < 15, "右侧内部应接近黑色，实际 {right}");
    Ok(())
}

#[cfg(feature = "svg")]
#[test]
fn svg_rasterize_and_tint() -> Result<(), CanvasError> {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
        <circle cx="50" cy="50" r="40" fill="black"/>
    </svg>"#;
    let icon = nuono_canvas::SvgIcon::from_bytes(svg, 40, 40)?;
    assert_eq!((icon.width(), icon.height()), (40, 40));

    let mut canvas = Canvas::new(60, 60, Color::WHITE)?;
    canvas.paste_svg_tinted(&icon, 10, 10, Color::rgb(239, 68, 68));
    let rgba = canvas.to_rgba8();
    assert_eq!(pixel_at(&rgba, 60, 30, 30), [239, 68, 68, 255]);
    assert_eq!(pixel_at(&rgba, 60, 2, 2), [255, 255, 255, 255]);
    Ok(())
}

#[cfg(feature = "text")]
#[test]
fn text_layout_and_rendering_with_font_file() -> Result<(), CanvasError> {
    use nuono_canvas::{FontBook, TextAnchor, TextOverflow, TextStyle};

    let candidates = [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    let Some(font_path) = candidates
        .iter()
        .find(|path| std::path::Path::new(path).exists())
    else {
        return Ok(());
    };

    let mut fonts = FontBook::new();
    fonts.load_file(font_path)?;

    let style = TextStyle::new(28.0, Color::rgb(20, 30, 40))
        .max_width(140.0)
        .overflow(TextOverflow::Ellipsis { max_lines: 1 })
        .anchor(TextAnchor::CenterTop);

    let mut canvas = Canvas::new(240, 100, Color::WHITE)?;
    let metrics = canvas.draw_text(
        &fonts,
        "Hello nuono-canvas typography overflow test",
        120.0,
        20.0,
        &style,
    );
    assert_eq!(metrics.line_count, 1);
    assert!(metrics.width > 0.0 && metrics.width <= 145.0);
    assert!(metrics.height > 0.0);

    let rgba = canvas.to_rgba8();
    let non_white = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] < 240 || px[1] < 240 || px[2] < 240)
        .count();
    assert!(non_white > 50, "渲染后非白像素数过少: {non_white}");
    Ok(())
}

#[cfg(feature = "image-interop")]
#[test]
fn dynamic_image_interop() -> Result<(), CanvasError> {
    let mut canvas = Canvas::new(16, 16, Color::rgb(10, 20, 30))?;
    canvas.fill_rect(Rect::new(0.0, 0.0, 8.0, 8.0), Color::rgb(200, 100, 50));
    let dyn_img = canvas.to_dynamic_image();
    let round_trip = Image::from_dynamic_image(&dyn_img)?;
    assert_eq!(
        pixel_at(&round_trip.to_rgba8(), 16, 2, 2),
        [200, 100, 50, 255]
    );
    assert_eq!(
        pixel_at(&round_trip.to_rgba8(), 16, 12, 12),
        [10, 20, 30, 255]
    );
    Ok(())
}
