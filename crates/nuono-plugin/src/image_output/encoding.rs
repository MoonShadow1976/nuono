use anyhow::{Context, Result};
use nuono_canvas::{Color, Image};

use super::{ImageOutputFormat, ImageOutputSettings};

/// 在不改变原图宽高尺寸的前提下对生成的 [`Image`] 进行编码。
/// PNG 模式无损保留像素值与 Alpha 透明通道；JPEG 模式会在有损压缩前将透明像素合成到纯白背景上。
pub fn encode(image: &Image, settings: &ImageOutputSettings) -> Result<Vec<u8>> {
    settings.validate()?;
    match settings.format {
        ImageOutputFormat::Png => image.encode_png().context("生成图片 PNG 编码失败"),
        ImageOutputFormat::Jpeg => image
            .encode_jpeg(settings.jpeg_quality, Color::WHITE)
            .context("生成图片 JPEG 编码失败"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nuono_canvas::{Canvas, ImageFormat, Rect, detect_format};

    fn settings(format: ImageOutputFormat, jpeg_quality: u8) -> ImageOutputSettings {
        ImageOutputSettings {
            format,
            jpeg_quality,
        }
    }

    #[test]
    fn png_output_ignores_jpeg_quality_and_preserves_alpha() {
        let mut raw = Vec::with_capacity(16 * 16 * 4);
        for y in 0..16_u8 {
            for x in 0..16_u8 {
                let alpha = if x < 8 { 0 } else { 255 };
                raw.extend_from_slice(&[x.wrapping_mul(15), y.wrapping_mul(15), 200, alpha]);
            }
        }
        let image = Image::from_rgba8(16, 16, raw).unwrap();
        let low = encode(&image, &settings(ImageOutputFormat::Png, 10)).unwrap();
        let high = encode(&image, &settings(ImageOutputFormat::Png, 95)).unwrap();
        assert_eq!(low, high);
        assert_eq!(detect_format(&low), Some(ImageFormat::Png));

        let decoded = Image::decode(&low).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (16, 16));
        assert_eq!(decoded.pixel(2, 2).unwrap().a, 0);
        assert_eq!(decoded.pixel(12, 4).unwrap().a, 255);
    }

    #[test]
    fn jpeg_output_honors_quality_and_composites_transparency_on_white() {
        let mut canvas = Canvas::transparent(64, 32).unwrap();
        canvas.fill_rect(Rect::new(0.0, 0.0, 32.0, 32.0), Color::rgb(20, 40, 220));
        let image = canvas.into_image();

        let low = encode(&image, &settings(ImageOutputFormat::Jpeg, 20)).unwrap();
        let high = encode(&image, &settings(ImageOutputFormat::Jpeg, 95)).unwrap();
        assert_eq!(detect_format(&low), Some(ImageFormat::Jpeg));
        assert_eq!(detect_format(&high), Some(ImageFormat::Jpeg));
        assert!(high.len() > low.len());

        let decoded = Image::decode(&high).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (64, 32));
        let right = decoded.pixel(56, 16).unwrap();
        assert!(right.r >= 250 && right.g >= 250 && right.b >= 250);
        let left = decoded.pixel(8, 16).unwrap();
        assert!(left.b > 180 && left.r < 60);
    }

    #[test]
    fn invalid_settings_are_rejected() {
        let image = Canvas::new(4, 4, Color::WHITE).unwrap().into_image();
        assert!(encode(&image, &settings(ImageOutputFormat::Jpeg, 0)).is_err());
        assert!(encode(&image, &settings(ImageOutputFormat::Jpeg, 101)).is_err());
    }
}
