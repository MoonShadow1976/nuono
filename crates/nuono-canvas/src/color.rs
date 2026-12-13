//! 颜色与渐变定义。

use crate::error::CanvasError;
use crate::geometry::Point;

/// 非预乘 RGBA8 颜色值。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Color {
    /// 红色通道（0..=255）。
    pub r: u8,
    /// 绿色通道（0..=255）。
    pub g: u8,
    /// 蓝色通道（0..=255）。
    pub b: u8,
    /// 不透明度通道（0 表示完全透明，255 表示完全不透明）。
    pub a: u8,
}

impl Color {
    /// 完全透明色。
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    /// 纯黑色。
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// 纯白色。
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    /// 构造不透明 RGB 颜色。
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// 构造带透明通道的 RGBA 颜色。
    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// 从 `0xRRGGBB` 十六进制整数构造不透明颜色。
    #[must_use]
    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as u8,
            g: ((hex >> 8) & 0xFF) as u8,
            b: (hex & 0xFF) as u8,
            a: 255,
        }
    }

    /// 从 `0xRRGGBBAA` 十六进制整数构造颜色。
    #[must_use]
    pub const fn from_hex_rgba(hex: u32) -> Self {
        Self {
            r: ((hex >> 24) & 0xFF) as u8,
            g: ((hex >> 16) & 0xFF) as u8,
            b: ((hex >> 8) & 0xFF) as u8,
            a: (hex & 0xFF) as u8,
        }
    }

    /// 解析 CSS 风格十六进制颜色字符串，支持 `#RGB`、`#RGBA`、`#RRGGBB`、`#RRGGBBAA`（可省略 `#`）。
    ///
    /// # Errors
    /// 当字符串长度不合法或包含非十六进制字符时返回 [`CanvasError::InvalidParameter`]。
    pub fn parse_hex(input: &str) -> Result<Self, CanvasError> {
        let hex = input.trim().strip_prefix('#').unwrap_or(input.trim());
        let parse_pair = |slice: &str| -> Result<u8, CanvasError> {
            u8::from_str_radix(slice, 16)
                .map_err(|_| CanvasError::InvalidParameter(format!("无效的颜色值: {input}")))
        };
        let parse_nibble = |slice: &str| -> Result<u8, CanvasError> {
            let value = u8::from_str_radix(slice, 16)
                .map_err(|_| CanvasError::InvalidParameter(format!("无效的颜色值: {input}")))?;
            Ok(value * 17)
        };

        match hex.len() {
            3 => Ok(Self::rgb(
                parse_nibble(&hex[0..1])?,
                parse_nibble(&hex[1..2])?,
                parse_nibble(&hex[2..3])?,
            )),
            4 => Ok(Self::rgba(
                parse_nibble(&hex[0..1])?,
                parse_nibble(&hex[1..2])?,
                parse_nibble(&hex[2..3])?,
                parse_nibble(&hex[3..4])?,
            )),
            6 => Ok(Self::rgb(
                parse_pair(&hex[0..2])?,
                parse_pair(&hex[2..4])?,
                parse_pair(&hex[4..6])?,
            )),
            8 => Ok(Self::rgba(
                parse_pair(&hex[0..2])?,
                parse_pair(&hex[2..4])?,
                parse_pair(&hex[4..6])?,
                parse_pair(&hex[6..8])?,
            )),
            _ => Err(CanvasError::InvalidParameter(format!(
                "无效的颜色值: {input}"
            ))),
        }
    }

    /// 替换不透明度通道并返回新颜色。
    #[must_use]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// 按 `0.0..=1.0` 的浮点不透明度缩放当前颜色的透明通道。
    #[must_use]
    pub fn with_opacity(self, opacity: f32) -> Self {
        let clamped = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let a = (f32::from(self.a) * clamped).round() as u8;
        Self { a, ..self }
    }

    /// 转换为 `[r, g, b, a]` 数组。
    #[must_use]
    pub const fn to_rgba(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    pub(crate) fn to_tiny_skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(self.r, self.g, self.b, self.a)
    }
}

impl From<[u8; 3]> for Color {
    fn from([r, g, b]: [u8; 3]) -> Self {
        Self::rgb(r, g, b)
    }
}

impl From<[u8; 4]> for Color {
    fn from([r, g, b, a]: [u8; 4]) -> Self {
        Self::rgba(r, g, b, a)
    }
}

/// 线性渐变上的单个色标。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    /// 色标位置，范围为 `0.0..=1.0`。
    pub offset: f32,
    /// 该位置对应的颜色。
    pub color: Color,
}

impl GradientStop {
    /// 构造一个渐变色标，位置自动钳位到 `0.0..=1.0`。
    #[must_use]
    pub fn new(offset: f32, color: Color) -> Self {
        let offset = if offset.is_finite() {
            offset.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self { offset, color }
    }
}

/// 线性渐变填充描述。
#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient {
    /// 渐变起点。
    pub start: Point,
    /// 渐变终点。
    pub end: Point,
    /// 渐变色标列表（按 `offset` 从小到大排列）。
    pub stops: Vec<GradientStop>,
}

impl LinearGradient {
    /// 构造指定起止点的线性渐变。
    #[must_use]
    pub fn new(start: Point, end: Point) -> Self {
        Self {
            start,
            end,
            stops: Vec::new(),
        }
    }

    /// 构造从上到下的垂直线性渐变。
    #[must_use]
    pub fn vertical(top_y: f32, bottom_y: f32, top_color: Color, bottom_color: Color) -> Self {
        Self::new(Point::new(0.0, top_y), Point::new(0.0, bottom_y))
            .stop(0.0, top_color)
            .stop(1.0, bottom_color)
    }

    /// 构造从左到右的水平线性渐变。
    #[must_use]
    pub fn horizontal(left_x: f32, right_x: f32, left_color: Color, right_color: Color) -> Self {
        Self::new(Point::new(left_x, 0.0), Point::new(right_x, 0.0))
            .stop(0.0, left_color)
            .stop(1.0, right_color)
    }

    /// 追加一个渐变色标。
    #[must_use]
    pub fn stop(mut self, offset: f32, color: Color) -> Self {
        self.stops.push(GradientStop::new(offset, color));
        self
    }

    pub(crate) fn to_shader(&self) -> Option<tiny_skia::Shader<'static>> {
        if self.stops.len() < 2 {
            return None;
        }
        let stops: Vec<tiny_skia::GradientStop> = self
            .stops
            .iter()
            .map(|stop| tiny_skia::GradientStop::new(stop.offset, stop.color.to_tiny_skia()))
            .collect();
        tiny_skia::LinearGradient::new(
            tiny_skia::Point::from_xy(self.start.x, self.start.y),
            tiny_skia::Point::from_xy(self.end.x, self.end.y),
            stops,
            tiny_skia::SpreadMode::Pad,
            tiny_skia::Transform::identity(),
        )
    }
}
