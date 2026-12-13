# nuono-canvas

纯 Rust、零 C/C++ 依赖的高性能二维画布、图像合成与文字排版库，面向服务端出图、卡片渲染、海报合成与头像处理场景。

## 核心特性

- **纯 Rust 零原生工具链依赖**：无需安装系统图形库或 Fontconfig，跨平台开箱即编，且全库开启 `#![forbid(unsafe_code)]`。
- **全链路 SIMD 与预乘 Alpha 管线**：内部统一采用预乘 RGBA8 像素表示，矢量光栅化（`tiny-skia`）、图像缩放（`fast_image_resize`）与可选高斯模糊（`libblur`）均走 SIMD 路径，杜绝透明边缘黑边。
- **开箱防图片炸弹**：解码默认携带字节数、单边尺寸、总像素与内存分配上限（`DecodeLimits`），并自动按 EXIF 方向旋转扶正。
- **完整多语言与彩色 Emoji 排版**：基于 `cosmic-text` 提供中英混排、自动换行、九宫格锚点对齐、多行省略号截断与彩色位图 Emoji 渲染；默认不扫描系统字体，保证不同环境出图一致。
- **按需裁剪的 Feature 体系**：按场景自由组合格式、文字、模糊、SVG 与 `image` 互转能力。

## Feature 列表

| Feature | 默认启用 | 说明 |
| --- | --- | --- |
| `png` / `jpeg` / `webp` / `gif` | 是 | 对应格式的解码、编码与 GIF 帧数检测（`gif_frame_count`） |
| `text` | 是 | `FontBook`、`TextContext`、`TextStyle` 与 `Canvas::draw_text` |
| `system-fonts` | 否 | 允许通过 `FontBook::with_system_fonts()` 扫描系统已安装字体 |
| `blur` | 否 | 纯 Rust SIMD 高斯模糊（`Image::blur` / `Canvas::blur`） |
| `svg` | 否 | `SvgIcon` SVG 归一化光栅化与单色着染 |
| `image-interop` | 否 | `Image::from_dynamic_image` / `to_dynamic_image` / `Canvas::to_dynamic_image` 并重导出对应版本 `image` |

## 快速上手

### 矢量绘制与导出

```rust
use nuono_canvas::{Canvas, Color, Radius, Rect};

# fn main() -> Result<(), nuono_canvas::CanvasError> {
let mut canvas = Canvas::new(800, 400, Color::rgb(245, 248, 253))?;
canvas.fill_rounded_rect(
    Rect::new(32.0, 32.0, 736.0, 336.0),
    Radius::uniform(24.0),
    Color::WHITE,
);
canvas.fill_circle(700.0, 100.0, 42.0, Color::rgb(59, 130, 246));

let png_bytes = canvas.encode_png()?;
assert!(!png_bytes.is_empty());
# Ok(())
# }
```

### 安全解码、圆形头像与文字排版

```rust
use std::sync::LazyLock;

use nuono_canvas::{
    Canvas, Color, DecodeLimits, FontBook, FontWeight, Image, TextAnchor, TextOverflow, TextStyle,
};

static FONTS: LazyLock<FontBook> = LazyLock::new(|| {
    let mut book = FontBook::new();
    // 零拷贝引用内嵌字体字节
    book.load_bytes(include_bytes!("assets/NotoSansSC-Regular.otf"));
    book.load_bytes(include_bytes!("assets/NotoColorEmoji.ttf"));
    book
});

fn render_badge(name: &str, avatar_bytes: &[u8]) -> Result<Vec<u8>, nuono_canvas::CanvasError> {
    let avatar = Image::decode_with_limits(avatar_bytes, DecodeLimits::default())?;

    let mut canvas = Canvas::new(600, 180, Color::WHITE)?;
    canvas.paste_circle(&avatar, 24, 34, 112)?;

    let style = TextStyle::new(32.0, Color::rgb(28, 43, 75))
        .weight(FontWeight::Bold)
        .max_width(400.0)
        .overflow(TextOverflow::Ellipsis { max_lines: 1 })
        .anchor(TextAnchor::LeftCenter);
    canvas.draw_text(&FONTS, name, 160.0, 90.0, &style);

    canvas.encode_png()
}
```

### 格式检测、头解析与像素访问

```rust
use nuono_canvas::{DecodeLimits, Image, ImageFormat, detect_format};

// 仅按文件头魔数嗅探格式
let fmt = detect_format(&raw_bytes);

// 仅解析图像头获取 EXIF 扶正后的展示尺寸与格式，不分配像素缓冲
let info = Image::inspect(&raw_bytes, DecodeLimits::default())?;

// 按期望格式与安全上限解码，并读取指定坐标的非预乘 RGBA8 像素颜色
let image = Image::decode_as(&raw_bytes, ImageFormat::Png, DecodeLimits::default())?;
let top_left = image.pixel(0, 0);
```

## 开源协议

本项目采用 `MIT OR Apache-2.0` 双协议开源。
