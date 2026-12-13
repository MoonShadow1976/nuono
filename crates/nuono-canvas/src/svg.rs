//! 可选 SVG 解析、归一化光栅化与单色着染支持（需启用 `svg` feature）。

use tiny_skia::{Pixmap, Transform};

use crate::color::Color;
use crate::error::CanvasError;
use crate::geometry::Size;
use crate::image::Image;

/// 已光栅化的 SVG 图标资源，可直接反复贴图或按任意颜色单色着染。
#[derive(Debug, Clone)]
pub struct SvgIcon {
    image: Image,
}

impl SvgIcon {
    /// 解析 SVG 字节并按目标尺寸等比居中光栅化（按实际可见边界归一化，忽略不一致的 viewBox 留白）。
    ///
    /// # Errors
    /// 当目标宽高为 0、SVG 语法无效或可见内容为空时返回错误。
    pub fn from_bytes(svg: &[u8], width: u32, height: u32) -> Result<Self, CanvasError> {
        Self::from_bytes_padded(svg, width, height, 0.0)
    }

    /// 解析 SVG 字节并预留指定内边距后居中光栅化。
    ///
    /// # Errors
    /// 当目标尺寸不足、SVG 语法无效或可见内容为空时返回错误。
    pub fn from_bytes_padded(
        svg: &[u8],
        width: u32,
        height: u32,
        padding: f32,
    ) -> Result<Self, CanvasError> {
        if width == 0 || height == 0 {
            return Err(CanvasError::InvalidDimensions { width, height });
        }
        let pad = padding.max(0.0);
        let avail_w = width as f32 - pad * 2.0;
        let avail_h = height as f32 - pad * 2.0;
        if avail_w <= 0.0 || avail_h <= 0.0 {
            return Err(CanvasError::InvalidParameter(
                "SVG 内边距超过画布可用尺寸".to_owned(),
            ));
        }

        let tree = resvg::usvg::Tree::from_data(
            svg,
            &resvg::usvg::Options::default(),
            &resvg::usvg::Resolvers::default(),
        )
        .map_err(|err| CanvasError::SvgFailed(err.to_string()))?;
        let Some(bounds) = tree.root().abs_bounding_box() else {
            return Err(CanvasError::SvgFailed("SVG 可见内容尺寸为空".to_owned()));
        };
        if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
            return Err(CanvasError::SvgFailed("SVG 可见内容尺寸为空".to_owned()));
        }

        let scale = (avail_w / bounds.width()).min(avail_h / bounds.height());
        let tx = (width as f32 - bounds.width() * scale) / 2.0 - bounds.x() * scale;
        let ty = (height as f32 - bounds.height() * scale) / 2.0 - bounds.y() * scale;
        let transform = Transform::from_row(scale, 0.0, 0.0, scale, tx, ty);

        let mut pixmap =
            Pixmap::new(width, height).ok_or(CanvasError::InvalidDimensions { width, height })?;
        resvg::render(&tree, transform, &mut pixmap.as_mut());

        Ok(Self {
            image: Image { pixmap },
        })
    }

    /// 返回图标尺寸。
    #[must_use]
    pub fn size(&self) -> Size {
        self.image.size()
    }

    /// 返回图标宽度（像素）。
    #[must_use]
    pub fn width(&self) -> u32 {
        self.image.width()
    }

    /// 返回图标高度（像素）。
    #[must_use]
    pub fn height(&self) -> u32 {
        self.image.height()
    }

    /// 返回底层预乘位图引用。
    #[must_use]
    pub fn as_image(&self) -> &Image {
        &self.image
    }

    /// 消费当前图标并返回底层位图。
    #[must_use]
    pub fn into_image(self) -> Image {
        self.image
    }

    /// 保留 SVG 光栅化后的抗锯齿透明通道，将所有像素统一着染为指定颜色（适合单色状态图标）。
    #[must_use]
    pub fn tinted(&self, color: Color) -> Image {
        let mut pixmap = self.image.pixmap.clone();
        let tint_r = u32::from(color.r);
        let tint_g = u32::from(color.g);
        let tint_b = u32::from(color.b);
        let tint_a = u32::from(color.a);

        for px in pixmap.data_mut().as_chunks_mut::<4>().0 {
            let src_a = u32::from(px[3]);
            let a = (src_a * tint_a + 127) / 255;
            if a == 0 {
                px.fill(0);
            } else {
                // 直接计算预乘颜色分量并限制 <= a。
                let a_u8 = a as u8;
                px[0] = (((tint_r * a + 127) / 255) as u8).min(a_u8);
                px[1] = (((tint_g * a + 127) / 255) as u8).min(a_u8);
                px[2] = (((tint_b * a + 127) / 255) as u8).min(a_u8);
                px[3] = a_u8;
            }
        }
        Image { pixmap }
    }
}
