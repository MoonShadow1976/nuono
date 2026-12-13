//! 统一错误类型定义。

use thiserror::Error;

/// 画布与图像处理过程中可能返回的错误。
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CanvasError {
    /// 宽高参数无效（例如宽或高为 0，或超出底层画布允许范围）。
    #[error("无效的图像尺寸: {width}x{height}")]
    InvalidDimensions {
        /// 宽度（像素）。
        width: u32,
        /// 高度（像素）。
        height: u32,
    },

    /// 传入的原始像素缓冲区长度与声明的宽高不匹配。
    #[error("像素缓冲区字节数不匹配：期望 {expected} 字节，实际 {actual} 字节")]
    PixelBufferMismatch {
        /// 期望字节数。
        expected: usize,
        /// 实际字节数。
        actual: usize,
    },

    /// 输入图片字节数超过安全上限。
    #[error("图片字节数超出上限：{bytes} > {max_bytes}")]
    ImageTooLarge {
        /// 实际输入字节数。
        bytes: usize,
        /// 允许的最大字节数。
        max_bytes: usize,
    },

    /// 输入图片单边尺寸超过安全上限。
    #[error("图片尺寸超出上限：{width}x{height}，单边上限为 {max_dimension}")]
    DimensionLimitExceeded {
        /// 图片宽度。
        width: u32,
        /// 图片高度。
        height: u32,
        /// 单边像素上限。
        max_dimension: u32,
    },

    /// 输入图片总像素数超过安全上限。
    #[error("图片总像素超出上限：{pixels} > {max_pixels}")]
    PixelLimitExceeded {
        /// 图片总像素数。
        pixels: u64,
        /// 总像素上限。
        max_pixels: u64,
    },

    /// 输入格式不受支持，或对应的编码/解码 feature 未启用。
    #[error("不支持的图像格式: {0}")]
    UnsupportedFormat(String),

    /// 解码图像数据失败。
    #[error("图像解码失败: {0}")]
    DecodeFailed(String),

    /// 编码图像数据失败。
    #[error("图像编码失败: {0}")]
    EncodeFailed(String),

    /// 缩放图像失败。
    #[error("图像缩放失败: {0}")]
    ResizeFailed(String),

    /// 高斯模糊处理失败。
    #[error("图像模糊失败: {0}")]
    BlurFailed(String),

    /// SVG 解析或光栅化失败。
    #[error("SVG 渲染失败: {0}")]
    SvgFailed(String),

    /// 参数不符合约束条件（例如无效的颜色十六进制字符串、质量值越界等）。
    #[error("参数无效: {0}")]
    InvalidParameter(String),

    /// 底层文件读写失败。
    #[error("文件读写失败: {0}")]
    Io(#[from] std::io::Error),
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync + 'static>() {}
    assert_send_sync::<CanvasError>();
};
