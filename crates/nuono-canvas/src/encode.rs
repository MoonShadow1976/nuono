//! 图像编码与文件保存。

use std::path::Path;

use fast_image_resize::{MulDiv, PixelType, images::Image as FirImage};
use tiny_skia::Pixmap;

#[cfg(feature = "jpeg")]
use crate::color::Color;
use crate::error::CanvasError;

/// 将预乘 RGBA8 `Pixmap` 通过 SIMD 反预乘转换为标准非预乘 RGBA8 字节数组。
pub(crate) fn pixmap_to_straight_rgba8(pixmap: &Pixmap) -> Vec<u8> {
    let mut data = pixmap.data().to_vec();
    if let Ok(mut view) =
        FirImage::from_slice_u8(pixmap.width(), pixmap.height(), &mut data, PixelType::U8x4)
    {
        let mul_div = MulDiv::default();
        if mul_div.divide_alpha_inplace(&mut view).is_ok() {
            return data;
        }
    }
    // 兜底标量反预乘路径，仅在极端对齐不满足时触发。
    for px in data.as_chunks_mut::<4>().0 {
        let a = u16::from(px[3]);
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a < 255 {
            px[0] = ((u16::from(px[0]) * 255 + a / 2) / a).min(255) as u8;
            px[1] = ((u16::from(px[1]) * 255 + a / 2) / a).min(255) as u8;
            px[2] = ((u16::from(px[2]) * 255 + a / 2) / a).min(255) as u8;
        }
    }
    data
}

/// 将非预乘 RGBA8 字节数组通过 SIMD 预乘转换为 `tiny_skia::Pixmap`。
pub(crate) fn straight_rgba8_to_pixmap(
    width: u32,
    height: u32,
    mut rgba: Vec<u8>,
) -> Result<Pixmap, CanvasError> {
    let expected = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(CanvasError::InvalidDimensions { width, height })?;

    if width == 0 || height == 0 {
        return Err(CanvasError::InvalidDimensions { width, height });
    }
    if rgba.len() != expected {
        return Err(CanvasError::PixelBufferMismatch {
            expected,
            actual: rgba.len(),
        });
    }

    let mut premultiplied = false;
    if let Ok(mut view) = FirImage::from_slice_u8(width, height, &mut rgba, PixelType::U8x4) {
        let mul_div = MulDiv::default();
        if mul_div.multiply_alpha_inplace(&mut view).is_ok() {
            premultiplied = true;
        }
    }
    if !premultiplied {
        for px in rgba.as_chunks_mut::<4>().0 {
            let a = u16::from(px[3]);
            if a == 0 {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
            } else if a < 255 {
                px[0] = ((u16::from(px[0]) * a + 127) / 255) as u8;
                px[1] = ((u16::from(px[1]) * a + 127) / 255) as u8;
                px[2] = ((u16::from(px[2]) * a + 127) / 255) as u8;
            }
        }
    }

    let size = tiny_skia::IntSize::from_wh(width, height)
        .ok_or(CanvasError::InvalidDimensions { width, height })?;
    Pixmap::from_vec(rgba, size).ok_or(CanvasError::InvalidDimensions { width, height })
}

/// 将 `Pixmap` 编码为 PNG 字节（固定使用 Fast 压缩与 Paeth 滤波，在服务端出图速度与体积之间取得均衡）。
#[cfg(feature = "png")]
pub(crate) fn encode_png(pixmap: &Pixmap) -> Result<Vec<u8>, CanvasError> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::{ExtendedColorType, ImageEncoder};

    let straight = pixmap_to_straight_rgba8(pixmap);
    let mut output = Vec::new();
    PngEncoder::new_with_quality(&mut output, CompressionType::Fast, FilterType::Paeth)
        .write_image(
            &straight,
            pixmap.width(),
            pixmap.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|err| CanvasError::EncodeFailed(err.to_string()))?;
    Ok(output)
}

/// 将 `Pixmap` 编码为 JPEG 字节，透明区域自动合成到指定的纯色背景上。
#[cfg(feature = "jpeg")]
pub(crate) fn encode_jpeg(
    pixmap: &Pixmap,
    quality: u8,
    background: Color,
) -> Result<Vec<u8>, CanvasError> {
    use image::ExtendedColorType;
    use image::codecs::jpeg::JpegEncoder;

    if quality == 0 || quality > 100 {
        return Err(CanvasError::InvalidParameter(format!(
            "JPEG 压缩质量必须在 1..=100 之间，实际为 {quality}"
        )));
    }
    let width = pixmap.width();
    let height = pixmap.height();
    if width > u32::from(u16::MAX) || height > u32::from(u16::MAX) {
        return Err(CanvasError::InvalidDimensions { width, height });
    }

    // `Pixmap` 内部已是预乘 RGBA8，直接按 `out = src_premul + bg * (255 - a) / 255` 一次合成到 RGB8，省去反预乘开销。
    let bg_r = u32::from(background.r);
    let bg_g = u32::from(background.g);
    let bg_b = u32::from(background.b);
    let mut rgb = Vec::with_capacity(pixmap.data().len() / 4 * 3);
    for px in pixmap.data().as_chunks::<4>().0 {
        let a = u32::from(px[3]);
        if a == 255 {
            rgb.push(px[0]);
            rgb.push(px[1]);
            rgb.push(px[2]);
        } else if a == 0 {
            rgb.push(background.r);
            rgb.push(background.g);
            rgb.push(background.b);
        } else {
            let inv = 255 - a;
            rgb.push((u32::from(px[0]) + (bg_r * inv + 127) / 255).min(255) as u8);
            rgb.push((u32::from(px[1]) + (bg_g * inv + 127) / 255).min(255) as u8);
            rgb.push((u32::from(px[2]) + (bg_b * inv + 127) / 255).min(255) as u8);
        }
    }

    let mut output = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut output, quality);
    encoder
        .encode(&rgb, width, height, ExtendedColorType::Rgb8)
        .map_err(|err| CanvasError::EncodeFailed(err.to_string()))?;
    Ok(output)
}

/// 将 `Pixmap` 编码为无损 WebP 字节。
#[cfg(feature = "webp")]
pub(crate) fn encode_webp(pixmap: &Pixmap) -> Result<Vec<u8>, CanvasError> {
    use image::codecs::webp::WebPEncoder;
    use image::{ExtendedColorType, ImageEncoder};

    let straight = pixmap_to_straight_rgba8(pixmap);
    let mut output = Vec::new();
    WebPEncoder::new_lossless(&mut output)
        .write_image(
            &straight,
            pixmap.width(),
            pixmap.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|err| CanvasError::EncodeFailed(err.to_string()))?;
    Ok(output)
}

/// 根据文件扩展名自动选择编码格式并写入磁盘。
pub(crate) fn save_pixmap(pixmap: &Pixmap, path: &Path) -> Result<(), CanvasError> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    let encoded: Option<Vec<u8>> = match ext.as_str() {
        #[cfg(feature = "png")]
        "png" => Some(encode_png(pixmap)?),
        #[cfg(feature = "jpeg")]
        "jpg" | "jpeg" => Some(encode_jpeg(pixmap, 90, Color::WHITE)?),
        #[cfg(feature = "webp")]
        "webp" => Some(encode_webp(pixmap)?),
        _ => {
            let _ = pixmap;
            None
        }
    };
    let Some(bytes) = encoded else {
        return Err(CanvasError::UnsupportedFormat(format!(
            "无法按扩展名 `.{ext}` 保存图像（请检查格式支持或对应 feature）"
        )));
    };
    std::fs::write(path, bytes)?;
    Ok(())
}
