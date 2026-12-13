//! 图像安全解码、EXIF 方向修正、SIMD 缩放与裁剪。

use std::io::Cursor;
use std::path::Path;

use fast_image_resize::images::{Image as FirImage, ImageRef as FirImageRef};
use fast_image_resize::{PixelType, ResizeOptions, Resizer};
use image::{ImageDecoder, ImageReader, Limits, metadata::Orientation};
use tiny_skia::{Mask, Pixmap, PixmapPaint, Transform};

#[cfg(feature = "jpeg")]
use crate::color::Color;
use crate::encode::{pixmap_to_straight_rgba8, save_pixmap, straight_rgba8_to_pixmap};
use crate::error::CanvasError;
use crate::geometry::{FitMode, Radius, Rect, ResizeFilter, Size, rounded_rect_path};

/// 图像解码安全上限配置，用于防御超大尺寸或高压缩比图片炸弹。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeLimits {
    /// 允许的最大输入字节数（默认 32 MiB）。
    pub max_bytes: usize,
    /// 允许的最大单边宽度（默认 8192 像素）。
    pub max_width: u32,
    /// 允许的最大单边高度（默认 8192 像素）。
    pub max_height: u32,
    /// 允许的最大总像素数（默认 2500 万像素）。
    pub max_pixels: u64,
    /// 解码器内部允许的最大内存分配字节数（默认 128 MiB）。
    pub max_alloc: u64,
}

impl Default for DecodeLimits {
    fn default() -> Self {
        Self {
            max_bytes: 32 * 1024 * 1024,
            max_width: 8192,
            max_height: 8192,
            max_pixels: 25_000_000,
            max_alloc: 128 * 1024 * 1024,
        }
    }
}

impl DecodeLimits {
    /// 创建默认安全上限。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置输入字节数上限。
    #[must_use]
    pub const fn max_bytes(mut self, max_bytes: usize) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    /// 设置单边最大宽高。
    #[must_use]
    pub const fn max_dimensions(mut self, max_width: u32, max_height: u32) -> Self {
        self.max_width = max_width;
        self.max_height = max_height;
        self
    }

    /// 设置总像素数上限。
    #[must_use]
    pub const fn max_pixels(mut self, max_pixels: u64) -> Self {
        self.max_pixels = max_pixels;
        self
    }

    /// 设置解码器最大内存分配字节数。
    #[must_use]
    pub const fn max_alloc(mut self, max_alloc: u64) -> Self {
        self.max_alloc = max_alloc;
        self
    }
}

/// 支持的常见光栅图像格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImageFormat {
    /// PNG 无损格式。
    Png,
    /// JPEG 有损格式。
    Jpeg,
    /// WebP 格式。
    WebP,
    /// GIF 格式。
    Gif,
}

impl ImageFormat {
    /// 返回标准 MIME 类型字符串。
    #[must_use]
    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::WebP => "image/webp",
            Self::Gif => "image/gif",
        }
    }

    /// 返回标准小写文件扩展名（不含前导点）。
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
            Self::Gif => "gif",
        }
    }

    /// 按 MIME 类型解析图像格式（忽略大小写与参数后缀）。
    #[must_use]
    pub fn from_mime(mime: &str) -> Option<Self> {
        let essence = mime.split(';').next().unwrap_or("").trim();
        if essence.eq_ignore_ascii_case("image/png") {
            Some(Self::Png)
        } else if essence.eq_ignore_ascii_case("image/jpeg")
            || essence.eq_ignore_ascii_case("image/jpg")
        {
            Some(Self::Jpeg)
        } else if essence.eq_ignore_ascii_case("image/webp") {
            Some(Self::WebP)
        } else if essence.eq_ignore_ascii_case("image/gif") {
            Some(Self::Gif)
        } else {
            None
        }
    }

    pub(crate) fn from_upstream(format: image::ImageFormat) -> Option<Self> {
        match format {
            image::ImageFormat::Png => Some(Self::Png),
            image::ImageFormat::Jpeg => Some(Self::Jpeg),
            image::ImageFormat::WebP => Some(Self::WebP),
            image::ImageFormat::Gif => Some(Self::Gif),
            _ => None,
        }
    }

    pub(crate) fn to_upstream(self) -> image::ImageFormat {
        match self {
            Self::Png => image::ImageFormat::Png,
            Self::Jpeg => image::ImageFormat::Jpeg,
            Self::WebP => image::ImageFormat::WebP,
            Self::Gif => image::ImageFormat::Gif,
        }
    }
}

/// 仅通过文件头魔数嗅探图像格式，不解码像素数据。
#[must_use]
pub fn detect_format(bytes: &[u8]) -> Option<ImageFormat> {
    image::guess_format(bytes)
        .ok()
        .and_then(ImageFormat::from_upstream)
}

/// 统计 GIF 图像包含的动画帧数（仅启用 `gif` feature 时可用）。
///
/// # Errors
/// 当输入不是合法 GIF 或帧数据损坏时返回 [`CanvasError::DecodeFailed`]。
#[cfg(feature = "gif")]
pub fn gif_frame_count(bytes: &[u8]) -> Result<usize, CanvasError> {
    use image::AnimationDecoder;
    let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
        .map_err(|err| CanvasError::DecodeFailed(err.to_string()))?;
    decoder.into_frames().try_fold(0_usize, |count, frame| {
        frame
            .map(|_| count + 1)
            .map_err(|err| CanvasError::DecodeFailed(err.to_string()))
    })
}

/// 仅解析图像头得到的元信息（尺寸已按 EXIF 方向折算为展示宽高）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageInfo {
    /// 展示宽度（像素）。
    pub width: u32,
    /// 展示高度（像素）。
    pub height: u32,
    /// 识别出的图像格式。
    pub format: ImageFormat,
}

/// 内存中的位图图像，内部以预乘 RGBA8 存储，可直接零拷贝贴图到 [`crate::Canvas`]。
#[derive(Debug, Clone)]
pub struct Image {
    pub(crate) pixmap: Pixmap,
}

impl Image {
    /// 从非预乘 RGBA8 像素缓冲区构造图像（内部自动通过 SIMD 预乘）。
    ///
    /// # Errors
    /// 当宽高为 0 或缓冲区字节数不等于 `width * height * 4` 时返回错误。
    pub fn from_rgba8(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, CanvasError> {
        let pixmap = straight_rgba8_to_pixmap(width, height, rgba)?;
        Ok(Self { pixmap })
    }

    /// 从已经预乘的 RGBA8 像素缓冲区构造图像。
    ///
    /// # Errors
    /// 当宽高为 0 或缓冲区字节数不匹配时返回错误。
    pub fn from_premultiplied_rgba8(
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Result<Self, CanvasError> {
        if width == 0 || height == 0 {
            return Err(CanvasError::InvalidDimensions { width, height });
        }
        let expected = usize::try_from(width)
            .ok()
            .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(CanvasError::InvalidDimensions { width, height })?;
        if rgba.len() != expected {
            return Err(CanvasError::PixelBufferMismatch {
                expected,
                actual: rgba.len(),
            });
        }
        let size = tiny_skia::IntSize::from_wh(width, height)
            .ok_or(CanvasError::InvalidDimensions { width, height })?;
        let pixmap =
            Pixmap::from_vec(rgba, size).ok_or(CanvasError::InvalidDimensions { width, height })?;
        Ok(Self { pixmap })
    }

    /// 仅解析头部元数据并校验安全上限，不分配整图解码内存。
    ///
    /// # Errors
    /// 当数据超限、格式不受支持或文件头损坏时返回错误。
    pub fn inspect(bytes: &[u8], limits: DecodeLimits) -> Result<ImageInfo, CanvasError> {
        let (mut decoder, format) = open_checked_decoder(bytes, None, limits)?;
        let (raw_w, raw_h) = decoder.dimensions();
        let orientation = decoder
            .orientation()
            .map_err(|err| CanvasError::DecodeFailed(err.to_string()))?;
        let (width, height) = oriented_dimensions(raw_w, raw_h, orientation);
        Ok(ImageInfo {
            width,
            height,
            format,
        })
    }

    /// 使用默认安全上限解码内存中的图像字节，自动按 EXIF 方向旋转扶正。
    ///
    /// # Errors
    /// 当数据超限、格式不支持或像素数据损坏时返回错误。
    pub fn decode(bytes: &[u8]) -> Result<Self, CanvasError> {
        Self::decode_with_limits(bytes, DecodeLimits::default())
    }

    /// 使用自定义安全上限解码内存中的图像字节，自动按 EXIF 方向旋转扶正。
    ///
    /// # Errors
    /// 当数据超限、格式不支持或像素数据损坏时返回错误。
    pub fn decode_with_limits(bytes: &[u8], limits: DecodeLimits) -> Result<Self, CanvasError> {
        let (decoder, _) = open_checked_decoder(bytes, None, limits)?;
        decode_from_decoder(decoder)
    }

    /// 按显式期望格式与安全上限解码图像字节，并自动按 EXIF 方向旋转扶正。
    ///
    /// # Errors
    /// 当实际文件头格式与 `expected_format` 不符、数据超限或像素损坏时返回错误。
    pub fn decode_as(
        bytes: &[u8],
        expected_format: ImageFormat,
        limits: DecodeLimits,
    ) -> Result<Self, CanvasError> {
        let (decoder, _) = open_checked_decoder(bytes, Some(expected_format), limits)?;
        decode_from_decoder(decoder)
    }

    /// 从文件路径读取并按默认安全上限解码图像。
    ///
    /// # Errors
    /// 当文件读取失败或图像解码失败时返回错误。
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CanvasError> {
        Self::open_with_limits(path, DecodeLimits::default())
    }

    /// 从文件路径读取并按指定安全上限解码图像。
    ///
    /// # Errors
    /// 当文件读取失败、文件体积超限或解码失败时返回错误。
    pub fn open_with_limits(
        path: impl AsRef<Path>,
        limits: DecodeLimits,
    ) -> Result<Self, CanvasError> {
        let metadata = std::fs::metadata(path.as_ref())?;
        if metadata.len() > limits.max_bytes as u64 {
            return Err(CanvasError::ImageTooLarge {
                bytes: usize::try_from(metadata.len()).unwrap_or(usize::MAX),
                max_bytes: limits.max_bytes,
            });
        }
        let bytes = std::fs::read(path.as_ref())?;
        Self::decode_with_limits(&bytes, limits)
    }

    /// 返回图像宽度（像素）。
    #[must_use]
    pub fn width(&self) -> u32 {
        self.pixmap.width()
    }

    /// 返回图像高度（像素）。
    #[must_use]
    pub fn height(&self) -> u32 {
        self.pixmap.height()
    }

    /// 返回图像尺寸。
    #[must_use]
    pub fn size(&self) -> Size {
        Size::new(self.width(), self.height())
    }

    /// 读取指定坐标的非预乘 RGBA8 像素颜色；越界返回 `None`。
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<crate::color::Color> {
        pixmap_pixel(&self.pixmap, x, y)
    }

    /// 返回内部预乘 RGBA8 像素只读切片。
    #[must_use]
    pub fn as_premultiplied_rgba8(&self) -> &[u8] {
        self.pixmap.data()
    }

    /// 导出标准非预乘 RGBA8 像素数组（SIMD 反预乘）。
    #[must_use]
    pub fn to_rgba8(&self) -> Vec<u8> {
        pixmap_to_straight_rgba8(&self.pixmap)
    }

    /// 消费当前图像并返回 `(width, height, 非预乘 RGBA8 字节)`。
    #[must_use]
    pub fn into_rgba8(self) -> (u32, u32, Vec<u8>) {
        let width = self.width();
        let height = self.height();
        let rgba = pixmap_to_straight_rgba8(&self.pixmap);
        (width, height, rgba)
    }

    /// 使用 SIMD 精确缩放到指定宽高。
    ///
    /// # Errors
    /// 当目标宽高为 0 或缩放器返回错误时返回错误。
    pub fn resize_exact(
        &self,
        width: u32,
        height: u32,
        filter: ResizeFilter,
    ) -> Result<Self, CanvasError> {
        if width == 0 || height == 0 {
            return Err(CanvasError::InvalidDimensions { width, height });
        }
        if width == self.width() && height == self.height() {
            return Ok(self.clone());
        }
        let options = ResizeOptions::new()
            .resize_alg(filter.to_resize_alg())
            // 内部像素已是预乘 RGBA8，直接重采样可避免重复乘除 Alpha 并杜绝透明边缘黑边。
            .use_alpha(false);
        resize_pixmap(&self.pixmap, width, height, options).map(|pixmap| Self { pixmap })
    }

    /// 按指定适配模式（`Contain` / `Cover` / `Fill`）使用 SIMD 缩放图像。
    ///
    /// # Errors
    /// 当目标宽高为 0 或缩放失败时返回错误。
    pub fn resize_fit(
        &self,
        width: u32,
        height: u32,
        mode: FitMode,
        filter: ResizeFilter,
    ) -> Result<Self, CanvasError> {
        if width == 0 || height == 0 {
            return Err(CanvasError::InvalidDimensions { width, height });
        }
        match mode {
            FitMode::Fill => self.resize_exact(width, height, filter),
            FitMode::Contain => {
                let scale = (f64::from(width) / f64::from(self.width()))
                    .min(f64::from(height) / f64::from(self.height()));
                let target_w = (f64::from(self.width()) * scale).round().max(1.0) as u32;
                let target_h = (f64::from(self.height()) * scale).round().max(1.0) as u32;
                self.resize_exact(target_w.min(width), target_h.min(height), filter)
            }
            FitMode::Cover => {
                let options = ResizeOptions::new()
                    .resize_alg(filter.to_resize_alg())
                    .fit_into_destination(Some((0.5, 0.5)))
                    .use_alpha(false);
                resize_pixmap(&self.pixmap, width, height, options).map(|pixmap| Self { pixmap })
            }
        }
    }

    /// 裁剪指定矩形区域并返回新图像。
    ///
    /// # Errors
    /// 当裁剪区域宽高为 0 或越界时返回错误。
    pub fn crop(&self, x: u32, y: u32, width: u32, height: u32) -> Result<Self, CanvasError> {
        if width == 0 || height == 0 {
            return Err(CanvasError::InvalidDimensions { width, height });
        }
        let end_x = x
            .checked_add(width)
            .ok_or(CanvasError::InvalidDimensions { width, height })?;
        let end_y = y
            .checked_add(height)
            .ok_or(CanvasError::InvalidDimensions { width, height })?;
        if end_x > self.width() || end_y > self.height() {
            return Err(CanvasError::InvalidParameter(format!(
                "裁剪区域 ({x}, {y}, {width}x{height}) 超出原图范围 ({}x{})",
                self.width(),
                self.height()
            )));
        }
        let rect = tiny_skia::IntRect::from_xywh(
            i32::try_from(x).map_err(|_| CanvasError::InvalidDimensions { width, height })?,
            i32::try_from(y).map_err(|_| CanvasError::InvalidDimensions { width, height })?,
            width,
            height,
        )
        .ok_or(CanvasError::InvalidDimensions { width, height })?;
        let pixmap = self
            .pixmap
            .clone_rect(rect)
            .ok_or(CanvasError::InvalidDimensions { width, height })?;
        Ok(Self { pixmap })
    }

    /// 调整整张图像的不透明度（`0.0..=1.0`）并返回新图像。
    #[must_use]
    pub fn with_opacity(&self, opacity: f32) -> Self {
        let clamped = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut pixmap = self.pixmap.clone();
        let factor = (clamped * 255.0).round() as u32;
        if factor == 255 {
            return Self { pixmap };
        }
        for px in pixmap.data_mut().as_chunks_mut::<4>().0 {
            if factor == 0 {
                px.fill(0);
            } else {
                // 预乘 RGBA 各通道同乘不透明度系数，仍满足 r/g/b <= a 不变量。
                let a = ((u32::from(px[3]) * factor + 127) / 255) as u8;
                px[0] = (((u32::from(px[0]) * factor + 127) / 255) as u8).min(a);
                px[1] = (((u32::from(px[1]) * factor + 127) / 255) as u8).min(a);
                px[2] = (((u32::from(px[2]) * factor + 127) / 255) as u8).min(a);
                px[3] = a;
            }
        }
        Self { pixmap }
    }

    /// 为图像应用抗锯齿圆角裁剪遮罩并返回新图像。
    #[must_use]
    pub fn round_corners(&self, radius: Radius) -> Self {
        if radius.is_zero() {
            return self.clone();
        }
        let Some(mut out) = Pixmap::new(self.width(), self.height()) else {
            return self.clone();
        };
        let rect = Rect::new(0.0, 0.0, self.width() as f32, self.height() as f32);
        let Some(path) = rounded_rect_path(rect, radius) else {
            return self.clone();
        };
        let Some(mut mask) = Mask::new(self.width(), self.height()) else {
            return self.clone();
        };
        mask.fill_path(
            &path,
            tiny_skia::FillRule::Winding,
            true,
            Transform::identity(),
        );
        out.draw_pixmap(
            0,
            0,
            self.pixmap.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            Some(&mask),
        );
        Self { pixmap: out }
    }

    /// 居中裁剪为正方形并应用抗锯齿圆形遮罩（适合头像处理）。
    #[must_use]
    pub fn crop_circle(&self) -> Self {
        let side = self.width().min(self.height());
        let x = (self.width() - side) / 2;
        let y = (self.height() - side) / 2;
        let square = self.crop(x, y, side, side).unwrap_or_else(|_| self.clone());
        let Some(mut out) = Pixmap::new(side, side) else {
            return square;
        };
        let center = side as f32 / 2.0;
        let Some(path) = tiny_skia::PathBuilder::from_circle(center, center, center) else {
            return square;
        };
        let Some(mut mask) = Mask::new(side, side) else {
            return square;
        };
        mask.fill_path(
            &path,
            tiny_skia::FillRule::Winding,
            true,
            Transform::identity(),
        );
        out.draw_pixmap(
            0,
            0,
            square.pixmap.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            Some(&mask),
        );
        Self { pixmap: out }
    }

    /// 使用纯 Rust SIMD 高斯模糊处理图像并返回新图像（半径为 0 时直接返回克隆）。
    ///
    /// # Errors
    /// 当模糊内核返回错误时返回 [`CanvasError::BlurFailed`]。
    #[cfg(feature = "blur")]
    pub fn blur(&self, radius: u32) -> Result<Self, CanvasError> {
        let mut pixmap = self.pixmap.clone();
        blur_pixmap_in_place(&mut pixmap, radius)?;
        Ok(Self { pixmap })
    }

    /// 编码为 PNG 字节。
    ///
    /// # Errors
    /// 当 PNG 编码失败时返回错误。
    #[cfg(feature = "png")]
    pub fn encode_png(&self) -> Result<Vec<u8>, CanvasError> {
        crate::encode::encode_png(&self.pixmap)
    }

    /// 编码为 JPEG 字节，透明区域合成到 `background` 背景色上。
    ///
    /// # Errors
    /// 当质量超出 `1..=100`、尺寸超出 JPEG 上限或编码失败时返回错误。
    #[cfg(feature = "jpeg")]
    pub fn encode_jpeg(&self, quality: u8, background: Color) -> Result<Vec<u8>, CanvasError> {
        crate::encode::encode_jpeg(&self.pixmap, quality, background)
    }

    /// 编码为无损 WebP 字节。
    ///
    /// # Errors
    /// 当 WebP 编码失败时返回错误。
    #[cfg(feature = "webp")]
    pub fn encode_webp(&self) -> Result<Vec<u8>, CanvasError> {
        crate::encode::encode_webp(&self.pixmap)
    }

    /// 按文件扩展名保存图像到磁盘。
    ///
    /// # Errors
    /// 当格式不受支持、编码失败或文件写入失败时返回错误。
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), CanvasError> {
        save_pixmap(&self.pixmap, path.as_ref())
    }

    /// 从 `image::DynamicImage` 转换为本库图像。
    ///
    /// # Errors
    /// 当源图像尺寸为 0 时返回错误。
    #[cfg(feature = "image-interop")]
    pub fn from_dynamic_image(dynamic: &image::DynamicImage) -> Result<Self, CanvasError> {
        let rgba = dynamic.to_rgba8();
        let (width, height) = rgba.dimensions();
        Self::from_rgba8(width, height, rgba.into_raw())
    }

    /// 导出为 `image::DynamicImage`（非预乘 RGBA8）。
    #[cfg(feature = "image-interop")]
    #[must_use]
    pub fn to_dynamic_image(&self) -> image::DynamicImage {
        let raw = self.to_rgba8();
        let buffer = image::RgbaImage::from_raw(self.width(), self.height(), raw)
            .expect("反预乘 RGBA8 缓冲区长度始终与宽高一致");
        image::DynamicImage::ImageRgba8(buffer)
    }
}

pub(crate) fn resize_pixmap(
    src: &Pixmap,
    dst_width: u32,
    dst_height: u32,
    options: ResizeOptions,
) -> Result<Pixmap, CanvasError> {
    let src_view = FirImageRef::new(src.width(), src.height(), src.data(), PixelType::U8x4)
        .map_err(|err| CanvasError::ResizeFailed(err.to_string()))?;
    let mut dst_image = FirImage::new(dst_width, dst_height, PixelType::U8x4);
    let mut resizer = Resizer::new();
    resizer
        .resize(&src_view, &mut dst_image, Some(&options))
        .map_err(|err| CanvasError::ResizeFailed(err.to_string()))?;

    let mut data = dst_image.into_vec();
    // 卷积滤波（如 Lanczos3）可能产生轻微振铃，需将预乘通道钳位到 <= alpha 以满足 tiny-skia 不变量。
    clamp_premultiplied(&mut data);

    let size = tiny_skia::IntSize::from_wh(dst_width, dst_height).ok_or(
        CanvasError::InvalidDimensions {
            width: dst_width,
            height: dst_height,
        },
    )?;
    Pixmap::from_vec(data, size).ok_or(CanvasError::InvalidDimensions {
        width: dst_width,
        height: dst_height,
    })
}

/// 在预乘 RGBA8 空间执行原地 SIMD 高斯模糊，并在结束后修正舍入误差以保持预乘不变量。
#[cfg(feature = "blur")]
pub(crate) fn blur_pixmap_in_place(pixmap: &mut Pixmap, radius: u32) -> Result<(), CanvasError> {
    if radius == 0 {
        return Ok(());
    }
    let width = pixmap.width();
    let height = pixmap.height();
    let mut view = libblur::BlurImageMut::borrow(
        pixmap.data_mut(),
        width,
        height,
        libblur::FastBlurChannels::Channels4,
    );
    libblur::fast_gaussian(
        &mut view,
        libblur::AnisotropicRadius::new(radius),
        libblur::ThreadingPolicy::Single,
        libblur::EdgeMode2D::new(libblur::EdgeMode::Clamp),
    )
    .map_err(|err| CanvasError::BlurFailed(err.to_string()))?;
    clamp_premultiplied(pixmap.data_mut());
    Ok(())
}

/// 保证预乘像素满足 `r <= a, g <= a, b <= a`。
pub(crate) fn clamp_premultiplied(data: &mut [u8]) {
    for px in data.as_chunks_mut::<4>().0 {
        let a = px[3];
        if px[0] > a {
            px[0] = a;
        }
        if px[1] > a {
            px[1] = a;
        }
        if px[2] > a {
            px[2] = a;
        }
    }
}

pub(crate) fn pixmap_pixel(pixmap: &Pixmap, x: u32, y: u32) -> Option<crate::color::Color> {
    let p = pixmap.pixel(x, y)?;
    let demul = p.demultiply();
    Some(crate::color::Color::rgba(
        demul.red(),
        demul.green(),
        demul.blue(),
        demul.alpha(),
    ))
}

fn decode_from_decoder(mut decoder: impl ImageDecoder) -> Result<Image, CanvasError> {
    let orientation = decoder
        .orientation()
        .map_err(|err| CanvasError::DecodeFailed(err.to_string()))?;
    let mut dynamic = image::DynamicImage::from_decoder(decoder)
        .map_err(|err| CanvasError::DecodeFailed(err.to_string()))?;
    dynamic.apply_orientation(orientation);
    let rgba = dynamic.into_rgba8();
    let (width, height) = rgba.dimensions();
    Image::from_rgba8(width, height, rgba.into_raw())
}

fn open_checked_decoder(
    bytes: &[u8],
    expected_format: Option<ImageFormat>,
    limits: DecodeLimits,
) -> Result<(impl ImageDecoder + '_, ImageFormat), CanvasError> {
    if bytes.len() > limits.max_bytes {
        return Err(CanvasError::ImageTooLarge {
            bytes: bytes.len(),
            max_bytes: limits.max_bytes,
        });
    }

    let actual_format = detect_format(bytes).ok_or_else(|| {
        CanvasError::UnsupportedFormat("无法识别图像格式或仅支持 PNG/JPEG/WebP/GIF".to_owned())
    })?;
    if let Some(expected) = expected_format
        && actual_format != expected
    {
        return Err(CanvasError::UnsupportedFormat(format!(
            "期望格式为 {}，实际检测到 {}",
            expected.mime_type(),
            actual_format.mime_type()
        )));
    }

    let upstream_format = actual_format.to_upstream();
    // 先仅读图像头校验宽高与总像素，确保返回精确的维度/像素超限错误，再注入底层解码器内存限额。
    let probe = ImageReader::with_format(Cursor::new(bytes), upstream_format);
    let (raw_w, raw_h) = probe
        .into_dimensions()
        .map_err(|err| CanvasError::DecodeFailed(err.to_string()))?;
    validate_dimensions(raw_w, raw_h, limits)?;

    let mut reader = ImageReader::with_format(Cursor::new(bytes), upstream_format);
    let mut img_limits = Limits::default();
    img_limits.max_image_width = Some(limits.max_width);
    img_limits.max_image_height = Some(limits.max_height);
    img_limits.max_alloc = Some(limits.max_alloc);
    reader.limits(img_limits);
    let decoder = reader
        .into_decoder()
        .map_err(|err| CanvasError::DecodeFailed(err.to_string()))?;
    Ok((decoder, actual_format))
}

fn validate_dimensions(width: u32, height: u32, limits: DecodeLimits) -> Result<(), CanvasError> {
    if width == 0 || height == 0 {
        return Err(CanvasError::InvalidDimensions { width, height });
    }
    if width > limits.max_width || height > limits.max_height {
        return Err(CanvasError::DimensionLimitExceeded {
            width,
            height,
            max_dimension: limits.max_width.max(limits.max_height),
        });
    }
    let pixels = u64::from(width) * u64::from(height);
    if pixels > limits.max_pixels {
        return Err(CanvasError::PixelLimitExceeded {
            pixels,
            max_pixels: limits.max_pixels,
        });
    }
    Ok(())
}

fn oriented_dimensions(width: u32, height: u32, orientation: Orientation) -> (u32, u32) {
    match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => (height, width),
        _ => (width, height),
    }
}
