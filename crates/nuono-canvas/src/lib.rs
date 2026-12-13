//! 纯 Rust 高性能二维画布、图像合成与文字排版库。
//!
//! 本库内部统一采用预乘 RGBA8 像素管线，结合 SIMD 加速的矢量光栅化、图像重采样与文字排版引擎，
//! 在零 C/C++ 原生依赖的前提下提供简洁、安全的服务端出图能力。
//!
//! # 快速示例
//!
//! ```
//! use nuono_canvas::{Canvas, Color, Radius, Rect};
//!
//! # fn main() -> Result<(), nuono_canvas::CanvasError> {
//! let mut canvas = Canvas::new(400, 200, Color::rgb(245, 248, 253))?;
//! canvas.fill_rounded_rect(
//!     Rect::new(20.0, 20.0, 360.0, 160.0),
//!     Radius::uniform(16.0),
//!     Color::WHITE,
//! );
//! canvas.fill_circle(330.0, 64.0, 20.0, Color::rgb(59, 130, 246));
//!
//! #[cfg(feature = "png")]
//! {
//!     let bytes = canvas.encode_png()?;
//!     assert!(!bytes.is_empty());
//! }
//! # Ok(())
//! # }
//! ```

mod canvas;
mod color;
mod encode;
mod error;
mod geometry;
mod image;
#[cfg(feature = "svg")]
mod svg;
#[cfg(feature = "text")]
mod text;

pub use crate::canvas::Canvas;
pub use crate::color::{Color, GradientStop, LinearGradient};
pub use crate::error::CanvasError;
pub use crate::geometry::{
    BlendMode, FitMode, LineCap, LineJoin, Point, Radius, Rect, ResizeFilter, Size, Stroke,
};
#[cfg(feature = "gif")]
pub use crate::image::gif_frame_count;
pub use crate::image::{DecodeLimits, Image, ImageFormat, ImageInfo, detect_format};
#[cfg(feature = "svg")]
pub use crate::svg::SvgIcon;
#[cfg(feature = "text")]
pub use crate::text::{
    FontBook, FontStyle, FontWeight, TextAlign, TextAnchor, TextContext, TextMetrics, TextOverflow,
    TextStyle,
};

/// 启用 `image-interop` feature 时重导出对应版本的 `image` crate，便于调用方类型对齐。
#[cfg(feature = "image-interop")]
pub use ::image as image_crate;
