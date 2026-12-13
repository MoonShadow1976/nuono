//! 二维矢量画布与图像合成核心实现。

use std::path::Path;

use tiny_skia::{FillRule, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Shader, Transform};

use crate::color::{Color, LinearGradient};
use crate::encode::{pixmap_to_straight_rgba8, save_pixmap};
use crate::error::CanvasError;
use crate::geometry::{
    BlendMode, FitMode, Point, Radius, Rect, ResizeFilter, Size, Stroke, rounded_rect_path,
};
use crate::image::Image;
#[cfg(feature = "svg")]
use crate::svg::SvgIcon;
#[cfg(feature = "text")]
use crate::text::{FontBook, TextContext, TextMetrics, TextStyle};

/// 二维绘图画布，内部使用预乘 RGBA8 像素缓冲与 SIMD 矢量合成管线。
pub struct Canvas {
    pub(crate) pixmap: Pixmap,
    #[cfg(feature = "text")]
    text_ctx: Option<(u64, TextContext)>,
}

impl std::fmt::Debug for Canvas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Canvas")
            .field("width", &self.pixmap.width())
            .field("height", &self.pixmap.height())
            .finish_non_exhaustive()
    }
}

impl Canvas {
    /// 创建指定尺寸并填充纯色背景的新画布。
    ///
    /// # Errors
    /// 当宽或高为 0，或尺寸超出底层像素缓冲上限时返回错误。
    pub fn new(width: u32, height: u32, background: Color) -> Result<Self, CanvasError> {
        let mut pixmap =
            Pixmap::new(width, height).ok_or(CanvasError::InvalidDimensions { width, height })?;
        if background.a > 0 {
            pixmap.fill(background.to_tiny_skia());
        }
        Ok(Self {
            pixmap,
            #[cfg(feature = "text")]
            text_ctx: None,
        })
    }

    /// 创建指定尺寸的完全透明画布。
    ///
    /// # Errors
    /// 当宽或高为 0，或尺寸超出底层像素缓冲上限时返回错误。
    pub fn transparent(width: u32, height: u32) -> Result<Self, CanvasError> {
        Self::new(width, height, Color::TRANSPARENT)
    }

    /// 直接以现有 [`Image`] 作为画布底图（零拷贝接管像素缓冲）。
    #[must_use]
    pub fn from_image(image: Image) -> Self {
        Self {
            pixmap: image.pixmap,
            #[cfg(feature = "text")]
            text_ctx: None,
        }
    }

    /// 返回画布宽度（像素）。
    #[must_use]
    pub fn width(&self) -> u32 {
        self.pixmap.width()
    }

    /// 返回画布高度（像素）。
    #[must_use]
    pub fn height(&self) -> u32 {
        self.pixmap.height()
    }

    /// 返回画布尺寸。
    #[must_use]
    pub fn size(&self) -> Size {
        Size::new(self.width(), self.height())
    }

    /// 用指定颜色清空整个画布。
    pub fn clear(&mut self, color: Color) {
        self.pixmap.fill(color.to_tiny_skia());
    }

    /// 填充实心矩形。
    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        let Some(sk_rect) = tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.width, rect.height)
        else {
            return;
        };
        let paint = solid_paint(color);
        self.pixmap
            .fill_rect(sk_rect, &paint, Transform::identity(), None);
    }

    /// 描边矩形。
    pub fn stroke_rect(&mut self, rect: Rect, stroke: Stroke) {
        let Some(sk_rect) = tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.width, rect.height)
        else {
            return;
        };
        let path = PathBuilder::from_rect(sk_rect);
        let paint = solid_paint(stroke.color);
        self.pixmap.stroke_path(
            &path,
            &paint,
            &stroke.to_tiny_skia(),
            Transform::identity(),
            None,
        );
    }

    /// 填充抗锯齿圆角矩形。
    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: Radius, color: Color) {
        if radius.is_zero() {
            self.fill_rect(rect, color);
            return;
        }
        let Some(path) = rounded_rect_path(rect, radius) else {
            return;
        };
        let paint = solid_paint(color);
        self.pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    /// 描边抗锯齿圆角矩形。
    pub fn stroke_rounded_rect(&mut self, rect: Rect, radius: Radius, stroke: Stroke) {
        if radius.is_zero() {
            self.stroke_rect(rect, stroke);
            return;
        }
        let Some(path) = rounded_rect_path(rect, radius) else {
            return;
        };
        let paint = solid_paint(stroke.color);
        self.pixmap.stroke_path(
            &path,
            &paint,
            &stroke.to_tiny_skia(),
            Transform::identity(),
            None,
        );
    }

    /// 使用线性渐变填充矩形或圆角矩形区域（适合背景暗化遮罩、渐变卡片等）。
    pub fn fill_linear_gradient(&mut self, rect: Rect, radius: Radius, gradient: &LinearGradient) {
        let Some(shader) = gradient.to_shader() else {
            return;
        };
        let paint = shader_paint(shader);
        if radius.is_zero() {
            if let Some(sk_rect) =
                tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.width, rect.height)
            {
                self.pixmap
                    .fill_rect(sk_rect, &paint, Transform::identity(), None);
            }
            return;
        }
        if let Some(path) = rounded_rect_path(rect, radius) {
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    /// 填充抗锯齿实心圆。
    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Color) {
        if radius <= 0.0 || !radius.is_finite() {
            return;
        }
        let Some(path) = PathBuilder::from_circle(cx, cy, radius) else {
            return;
        };
        let paint = solid_paint(color);
        self.pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    /// 描边抗锯齿空心圆。
    pub fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, stroke: Stroke) {
        if radius <= 0.0 || !radius.is_finite() {
            return;
        }
        let Some(path) = PathBuilder::from_circle(cx, cy, radius) else {
            return;
        };
        let paint = solid_paint(stroke.color);
        self.pixmap.stroke_path(
            &path,
            &paint,
            &stroke.to_tiny_skia(),
            Transform::identity(),
            None,
        );
    }

    /// 绘制圆弧描边；`start_deg` 与 `sweep_deg` 单位为角度，`0°` 指向正右方，顺时针递增。
    pub fn stroke_arc(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        start_deg: f32,
        sweep_deg: f32,
        stroke: Stroke,
    ) {
        if radius <= 0.0
            || !radius.is_finite()
            || !start_deg.is_finite()
            || !sweep_deg.is_finite()
            || sweep_deg.abs() <= f32::EPSILON
        {
            return;
        }
        if sweep_deg.abs() >= 360.0 {
            self.stroke_circle(cx, cy, radius, stroke);
            return;
        }
        let Some(path) = arc_path(cx, cy, radius, start_deg, sweep_deg) else {
            return;
        };
        let paint = solid_paint(stroke.color);
        self.pixmap.stroke_path(
            &path,
            &paint,
            &stroke.to_tiny_skia(),
            Transform::identity(),
            None,
        );
    }

    /// 绘制从顶部正上方（12 点钟方向）顺时针展开的百分比进度圆环（`percent` 范围 `0.0..=100.0`）。
    pub fn stroke_ring(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        thickness: f32,
        percent: f32,
        color: Color,
    ) {
        let clamped = if percent.is_finite() {
            percent.clamp(0.0, 100.0)
        } else {
            0.0
        };
        if clamped <= 0.0 {
            return;
        }
        self.stroke_arc(
            cx,
            cy,
            radius,
            -90.0,
            360.0 * (clamped / 100.0),
            Stroke::new(thickness, color),
        );
    }

    /// 绘制抗锯齿直线段。
    pub fn stroke_line(&mut self, from: Point, to: Point, stroke: Stroke) {
        let mut pb = PathBuilder::new();
        pb.move_to(from.x, from.y);
        pb.line_to(to.x, to.y);
        let Some(path) = pb.finish() else {
            return;
        };
        let paint = solid_paint(stroke.color);
        self.pixmap.stroke_path(
            &path,
            &paint,
            &stroke.to_tiny_skia(),
            Transform::identity(),
            None,
        );
    }

    /// 绘制抗锯齿折线（至少需要 2 个顶点）。
    pub fn stroke_polyline(&mut self, points: &[Point], stroke: Stroke) {
        let Some((first, rest)) = points.split_first() else {
            return;
        };
        if rest.is_empty() {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(first.x, first.y);
        for pt in rest {
            pb.line_to(pt.x, pt.y);
        }
        let Some(path) = pb.finish() else {
            return;
        };
        let paint = solid_paint(stroke.color);
        self.pixmap.stroke_path(
            &path,
            &paint,
            &stroke.to_tiny_skia(),
            Transform::identity(),
            None,
        );
    }

    /// 填充抗锯齿多边形（至少需要 3 个顶点）。
    pub fn fill_polygon(&mut self, points: &[Point], color: Color) {
        if points.len() < 3 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(points[0].x, points[0].y);
        for pt in &points[1..] {
            pb.line_to(pt.x, pt.y);
        }
        pb.close();
        let Some(path) = pb.finish() else {
            return;
        };
        let paint = solid_paint(color);
        self.pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    /// 将图像按原尺寸合成到画布 `(x, y)` 位置（标准 Alpha 叠加）。
    pub fn paste(&mut self, image: &Image, x: i32, y: i32) {
        self.paste_with(image, x, y, 1.0, BlendMode::SourceOver);
    }

    /// 将图像按指定不透明度与混合模式合成到画布 `(x, y)` 位置。
    pub fn paste_with(
        &mut self,
        image: &Image,
        x: i32,
        y: i32,
        opacity: f32,
        blend_mode: BlendMode,
    ) {
        let opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if opacity <= 0.0 {
            return;
        }
        let paint = PixmapPaint {
            opacity,
            blend_mode: blend_mode.to_tiny_skia(),
            quality: tiny_skia::FilterQuality::Bilinear,
        };
        self.pixmap.draw_pixmap(
            x,
            y,
            image.pixmap.as_ref(),
            &paint,
            Transform::identity(),
            None,
        );
    }

    /// 将图像按圆角裁剪后合成到画布 `(x, y)` 位置。
    pub fn paste_rounded(&mut self, image: &Image, x: i32, y: i32, radius: Radius) {
        if radius.is_zero() {
            self.paste(image, x, y);
            return;
        }
        let rounded = image.round_corners(radius);
        self.paste(&rounded, x, y);
    }

    /// 将图像自动居中裁切并 SIMD 缩放到 `diameter x diameter` 后，以圆形遮罩贴到 `(x, y)`（头像高频场景）。
    ///
    /// # Errors
    /// 当直径为 0 或缩放失败时返回错误。
    pub fn paste_circle(
        &mut self,
        image: &Image,
        x: i32,
        y: i32,
        diameter: u32,
    ) -> Result<(), CanvasError> {
        let fitted =
            image.resize_fit(diameter, diameter, FitMode::Cover, ResizeFilter::Lanczos3)?;
        let circle = fitted.crop_circle();
        self.paste(&circle, x, y);
        Ok(())
    }

    /// 为整张画布应用抗锯齿圆角裁剪（四角外区域变为透明）。
    pub fn round_corners(&mut self, radius: Radius) {
        if radius.is_zero() {
            return;
        }
        let rect = Rect::new(0.0, 0.0, self.width() as f32, self.height() as f32);
        let Some(path) = rounded_rect_path(rect, radius) else {
            return;
        };
        let Some(mut mask) = Mask::new(self.width(), self.height()) else {
            return;
        };
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
        let Some(mut out) = Pixmap::new(self.width(), self.height()) else {
            return;
        };
        out.draw_pixmap(
            0,
            0,
            self.pixmap.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            Some(&mask),
        );
        self.pixmap = out;
    }

    /// 对当前画布执行原地 SIMD 高斯模糊（需启用 `blur` feature）。
    ///
    /// # Errors
    /// 当模糊内核返回错误时返回 [`CanvasError::BlurFailed`]。
    #[cfg(feature = "blur")]
    pub fn blur(&mut self, radius: u32) -> Result<(), CanvasError> {
        crate::image::blur_pixmap_in_place(&mut self.pixmap, radius)
    }

    /// 将预渲染的 SVG 图标按原色贴到画布 `(x, y)` 位置。
    #[cfg(feature = "svg")]
    pub fn paste_svg(&mut self, icon: &SvgIcon, x: i32, y: i32) {
        self.paste(icon.as_image(), x, y);
    }

    /// 将预渲染的 SVG 图标着染为指定颜色后贴到画布 `(x, y)` 位置。
    #[cfg(feature = "svg")]
    pub fn paste_svg_tinted(&mut self, icon: &SvgIcon, x: i32, y: i32, color: Color) {
        let tinted = icon.tinted(color);
        self.paste(&tinted, x, y);
    }

    /// 使用字体库绘制文字并返回实际排版边界；同一画布内多次调用自动复用内部排版与字形缓存。
    #[cfg(feature = "text")]
    pub fn draw_text(
        &mut self,
        fonts: &FontBook,
        text: &str,
        x: f32,
        y: f32,
        style: &TextStyle,
    ) -> TextMetrics {
        let font_id = fonts.id();
        let needs_rebuild = self
            .text_ctx
            .as_ref()
            .is_none_or(|(cached_id, _)| *cached_id != font_id);
        if needs_rebuild {
            self.text_ctx = Some((font_id, fonts.create_context()));
        }
        let (_, ctx) = self
            .text_ctx
            .as_mut()
            .expect("刚刚确保了 text_ctx 已初始化");
        crate::text::draw_text_on_pixmap(&mut self.pixmap, ctx, text, x, y, style)
    }

    /// 使用调用方跨画布复用的 [`TextContext`] 绘制文字，进一步减少高频出图时的字形光栅化开销。
    #[cfg(feature = "text")]
    pub fn draw_text_with_context(
        &mut self,
        ctx: &mut TextContext,
        text: &str,
        x: f32,
        y: f32,
        style: &TextStyle,
    ) -> TextMetrics {
        crate::text::draw_text_on_pixmap(&mut self.pixmap, ctx, text, x, y, style)
    }

    /// 读取指定坐标的非预乘 RGBA8 像素颜色；越界返回 `None`。
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<Color> {
        crate::image::pixmap_pixel(&self.pixmap, x, y)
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

    /// 消费画布并返回 `(width, height, 非预乘 RGBA8 字节)`。
    #[must_use]
    pub fn into_rgba8(self) -> (u32, u32, Vec<u8>) {
        let width = self.width();
        let height = self.height();
        let rgba = pixmap_to_straight_rgba8(&self.pixmap);
        (width, height, rgba)
    }

    /// 消费画布并零拷贝转换为 [`Image`]。
    #[must_use]
    pub fn into_image(self) -> Image {
        Image {
            pixmap: self.pixmap,
        }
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
    /// 当质量越界、尺寸超出上限或编码失败时返回错误。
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

    /// 按文件扩展名保存画布到磁盘。
    ///
    /// # Errors
    /// 当格式不支持、编码失败或写入失败时返回错误。
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), CanvasError> {
        save_pixmap(&self.pixmap, path.as_ref())
    }

    /// 导出为 `image::DynamicImage`（非预乘 RGBA8，需启用 `image-interop` feature）。
    #[cfg(feature = "image-interop")]
    #[must_use]
    pub fn to_dynamic_image(&self) -> image::DynamicImage {
        let raw = self.to_rgba8();
        let buffer = image::RgbaImage::from_raw(self.width(), self.height(), raw)
            .expect("反预乘 RGBA8 缓冲区长度始终与宽高一致");
        image::DynamicImage::ImageRgba8(buffer)
    }
}

fn solid_paint(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(color.to_tiny_skia());
    paint.anti_alias = true;
    paint
}

fn shader_paint(shader: Shader<'static>) -> Paint<'static> {
    Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    }
}

/// 用多段三次贝塞尔曲线精确逼近任意圆弧（每段跨度不超过 90°）。
fn arc_path(
    cx: f32,
    cy: f32,
    radius: f32,
    start_deg: f32,
    sweep_deg: f32,
) -> Option<tiny_skia::Path> {
    let segments = (sweep_deg.abs() / 90.0).ceil().max(1.0) as usize;
    let step_rad = (sweep_deg / segments as f32).to_radians();
    let mut angle = start_deg.to_radians();

    let mut pb = PathBuilder::new();
    pb.move_to(cx + radius * angle.cos(), cy + radius * angle.sin());

    for _ in 0..segments {
        let next = angle + step_rad;
        let alpha = (4.0 / 3.0) * (step_rad / 4.0).tan();
        let (sin1, cos1) = angle.sin_cos();
        let (sin2, cos2) = next.sin_cos();

        let p1x = cx + radius * cos1;
        let p1y = cy + radius * sin1;
        let p2x = cx + radius * cos2;
        let p2y = cy + radius * sin2;

        let c1x = p1x - alpha * radius * sin1;
        let c1y = p1y + alpha * radius * cos1;
        let c2x = p2x + alpha * radius * sin2;
        let c2y = p2y - alpha * radius * cos2;

        pb.cubic_to(c1x, c1y, c2x, c2y, p2x, p2y);
        angle = next;
    }

    pb.finish()
}
