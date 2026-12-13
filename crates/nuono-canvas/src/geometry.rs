//! 几何原语、描边样式与缩放/混合枚举定义。

use crate::color::Color;

/// 二维浮点坐标点。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    /// 横坐标（像素）。
    pub x: f32,
    /// 纵坐标（像素）。
    pub y: f32,
}

impl Point {
    /// 原点 `(0.0, 0.0)`。
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// 构造坐标点。
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// 整数像素尺寸。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Size {
    /// 宽度（像素）。
    pub width: u32,
    /// 高度（像素）。
    pub height: u32,
}

impl Size {
    /// 构造尺寸。
    #[must_use]
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// 二维浮点矩形区域。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// 左上角横坐标。
    pub x: f32,
    /// 左上角纵坐标。
    pub y: f32,
    /// 矩形宽度。
    pub width: f32,
    /// 矩形高度。
    pub height: f32,
}

impl Rect {
    /// 从左上角坐标和宽高构造矩形。
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// 从左右上下边界构造矩形。
    #[must_use]
    pub fn from_ltrb(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            x: left,
            y: top,
            width: (right - left).max(0.0),
            height: (bottom - top).max(0.0),
        }
    }

    /// 返回右边界横坐标。
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    /// 返回下边界纵坐标。
    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }
}

/// 矩形四个角的圆角半径。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Radius {
    /// 左上角半径。
    pub top_left: f32,
    /// 右上角半径。
    pub top_right: f32,
    /// 右下角半径。
    pub bottom_right: f32,
    /// 左下角半径。
    pub bottom_left: f32,
}

impl Radius {
    /// 直角（零圆角）。
    pub const ZERO: Self = Self::uniform(0.0);

    /// 构造四个角相同的圆角半径。
    #[must_use]
    pub const fn uniform(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }

    /// 分别指定四个角的圆角半径（顺时针：左上、右上、右下、左下）。
    #[must_use]
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    /// 是否所有圆角均为非正值。
    #[must_use]
    pub fn is_zero(self) -> bool {
        self.top_left <= 0.0
            && self.top_right <= 0.0
            && self.bottom_right <= 0.0
            && self.bottom_left <= 0.0
    }
}

/// 线段端点形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum LineCap {
    /// 平头端点。
    Butt,
    /// 圆形端点。
    #[default]
    Round,
    /// 方形外延端点。
    Square,
}

impl LineCap {
    pub(crate) fn to_tiny_skia(self) -> tiny_skia::LineCap {
        match self {
            Self::Butt => tiny_skia::LineCap::Butt,
            Self::Round => tiny_skia::LineCap::Round,
            Self::Square => tiny_skia::LineCap::Square,
        }
    }
}

/// 折线拐角连接形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum LineJoin {
    /// 尖角连接。
    Miter,
    /// 圆角连接。
    #[default]
    Round,
    /// 斜切连接。
    Bevel,
}

impl LineJoin {
    pub(crate) fn to_tiny_skia(self) -> tiny_skia::LineJoin {
        match self {
            Self::Miter => tiny_skia::LineJoin::Miter,
            Self::Round => tiny_skia::LineJoin::Round,
            Self::Bevel => tiny_skia::LineJoin::Bevel,
        }
    }
}

/// 描边样式。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    /// 线宽（像素）。
    pub width: f32,
    /// 描边颜色。
    pub color: Color,
    /// 端点样式。
    pub line_cap: LineCap,
    /// 拐角连接样式。
    pub line_join: LineJoin,
}

impl Stroke {
    /// 构造默认圆头圆角的描边样式。
    #[must_use]
    pub const fn new(width: f32, color: Color) -> Self {
        Self {
            width,
            color,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
        }
    }

    /// 设置端点样式。
    #[must_use]
    pub const fn line_cap(mut self, line_cap: LineCap) -> Self {
        self.line_cap = line_cap;
        self
    }

    /// 设置拐角样式。
    #[must_use]
    pub const fn line_join(mut self, line_join: LineJoin) -> Self {
        self.line_join = line_join;
        self
    }

    pub(crate) fn to_tiny_skia(self) -> tiny_skia::Stroke {
        tiny_skia::Stroke {
            width: self.width.max(0.0),
            line_cap: self.line_cap.to_tiny_skia(),
            line_join: self.line_join.to_tiny_skia(),
            ..tiny_skia::Stroke::default()
        }
    }
}

/// 图像适配目标尺寸时的裁剪与缩放模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum FitMode {
    /// 保持宽高比完整放入目标框内，输出尺寸可能小于目标框。
    #[default]
    Contain,
    /// 保持宽高比填满整个目标框，并居中裁去超出部分，输出严格等于目标尺寸。
    Cover,
    /// 忽略原始宽高比，直接拉伸到目标尺寸。
    Fill,
}

/// 图像重采样滤波算法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ResizeFilter {
    /// 最近邻采样，速度最快，适合像素画或二维码。
    Nearest,
    /// 双线性滤波，适合实时缩略图与轻度缩放。
    Bilinear,
    /// 双三次 Catmull-Rom 滤波，清晰度与速度均衡。
    CatmullRom,
    /// Mitchell-Netravali 双三次滤波，减少振铃伪影。
    Mitchell,
    /// Lanczos3 高质量重采样，适合封面与头像精缩。
    #[default]
    Lanczos3,
}

impl ResizeFilter {
    pub(crate) fn to_resize_alg(self) -> fast_image_resize::ResizeAlg {
        use fast_image_resize::{FilterType, ResizeAlg};
        match self {
            Self::Nearest => ResizeAlg::Nearest,
            Self::Bilinear => ResizeAlg::Convolution(FilterType::Bilinear),
            Self::CatmullRom => ResizeAlg::Convolution(FilterType::CatmullRom),
            Self::Mitchell => ResizeAlg::Convolution(FilterType::Mitchell),
            Self::Lanczos3 => ResizeAlg::Convolution(FilterType::Lanczos3),
        }
    }
}

/// 图层混合模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum BlendMode {
    /// 标准 Alpha 叠加（SourceOver）。
    #[default]
    SourceOver,
    /// 正片叠底。
    Multiply,
    /// 滤色。
    Screen,
    /// 叠加。
    Overlay,
    /// 变暗。
    Darken,
    /// 变亮。
    Lighten,
}

impl BlendMode {
    pub(crate) fn to_tiny_skia(self) -> tiny_skia::BlendMode {
        match self {
            Self::SourceOver => tiny_skia::BlendMode::SourceOver,
            Self::Multiply => tiny_skia::BlendMode::Multiply,
            Self::Screen => tiny_skia::BlendMode::Screen,
            Self::Overlay => tiny_skia::BlendMode::Overlay,
            Self::Darken => tiny_skia::BlendMode::Darken,
            Self::Lighten => tiny_skia::BlendMode::Lighten,
        }
    }
}

/// 构造圆角矩形矢量路径；支持四角独立圆角，自动按矩形边长等比约束防止圆角重叠。
pub(crate) fn rounded_rect_path(rect: Rect, radius: Radius) -> Option<tiny_skia::Path> {
    if rect.width <= 0.0
        || rect.height <= 0.0
        || !rect.width.is_finite()
        || !rect.height.is_finite()
    {
        return None;
    }

    let mut tl = radius.top_left.max(0.0);
    let mut tr = radius.top_right.max(0.0);
    let mut br = radius.bottom_right.max(0.0);
    let mut bl = radius.bottom_left.max(0.0);

    // 按 CSS 规范等比缩放四个圆角半径，确保相邻圆角之和不超过对应边长。
    let scale = [
        if tl + tr > 0.0 {
            rect.width / (tl + tr)
        } else {
            1.0
        },
        if bl + br > 0.0 {
            rect.width / (bl + br)
        } else {
            1.0
        },
        if tl + bl > 0.0 {
            rect.height / (tl + bl)
        } else {
            1.0
        },
        if tr + br > 0.0 {
            rect.height / (tr + br)
        } else {
            1.0
        },
    ]
    .into_iter()
    .fold(1.0_f32, f32::min);

    tl *= scale;
    tr *= scale;
    br *= scale;
    bl *= scale;

    let left = rect.x;
    let top = rect.y;
    let right = rect.x + rect.width;
    let bottom = rect.y + rect.height;

    // 用三次贝塞尔曲线逼近四分之一圆弧的标准控制点系数：4/3 * (sqrt(2) - 1)。
    const KAPPA: f32 = 0.552_284_8;

    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(left + tl, top);
    pb.line_to(right - tr, top);
    if tr > 0.0 {
        let c = tr * KAPPA;
        pb.cubic_to(right - tr + c, top, right, top + tr - c, right, top + tr);
    }
    pb.line_to(right, bottom - br);
    if br > 0.0 {
        let c = br * KAPPA;
        pb.cubic_to(
            right,
            bottom - br + c,
            right - br + c,
            bottom,
            right - br,
            bottom,
        );
    }
    pb.line_to(left + bl, bottom);
    if bl > 0.0 {
        let c = bl * KAPPA;
        pb.cubic_to(
            left + bl - c,
            bottom,
            left,
            bottom - bl + c,
            left,
            bottom - bl,
        );
    }
    pb.line_to(left, top + tl);
    if tl > 0.0 {
        let c = tl * KAPPA;
        pb.cubic_to(left, top + tl - c, left + tl - c, top, left + tl, top);
    }
    pb.close();
    pb.finish()
}
