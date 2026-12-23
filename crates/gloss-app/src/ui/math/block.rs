//! 块级公式的矢量栅格化：公式渲染库（latex-rust）出矢量图，矢量栅格化库
//! （resvg）按像素密度转像素容器。
//!
//! 纯数据变换，不依赖界面库（egui）绘制侧（像素容器只是数据载体）；
//! 纹理装入随界面库上下文，留在绘制侧的渲染接入点，失败返回空（None）隔离降级。

use latex_rust::{MathFont, SvgOptions};

static MATH_FONT: std::sync::OnceLock<Option<MathFont>> = std::sync::OnceLock::new();

pub(crate) fn display_math_image(
    latex: &str,
    font_px: f32,
    color: (u8, u8, u8),
    pixels_per_point: f32,
) -> Option<(egui::ColorImage, egui::Vec2)> {
    let font = math_font()?;
    let options = SvgOptions {
        font_size_pt: latex_rust::Dim::ratio((font_px * 3.0).round() as i64, 4),
        color: latex_rust::Color {
            r: color.0,
            g: color.1,
            b: color.2,
        },
        display: true,
    };
    let svg = latex_rust::latex_to_svg(latex, font, &options).ok()?;
    rasterize(svg.as_bytes(), pixels_per_point)
}

fn math_font() -> Option<&'static MathFont> {
    MATH_FONT
        .get_or_init(|| MathFont::stix_two_math().ok())
        .as_ref()
}

fn rasterize(svg: &[u8], pixels_per_point: f32) -> Option<(egui::ColorImage, egui::Vec2)> {
    use resvg::tiny_skia::Pixmap;
    use resvg::usvg::{Options, Transform, Tree};

    let tree = Tree::from_data(svg, &Options::default()).ok()?;
    let size = tree.size();
    let width_px = (size.width() * pixels_per_point).ceil().max(1.0) as u32;
    let height_px = (size.height() * pixels_per_point).ceil().max(1.0) as u32;
    let mut pixmap = Pixmap::new(width_px, height_px)?;
    resvg::render(
        &tree,
        Transform::from_scale(pixels_per_point, pixels_per_point),
        &mut pixmap.as_mut(),
    );
    Some((
        egui::ColorImage::from_rgba_premultiplied(
            [width_px as usize, height_px as usize],
            pixmap.data(),
        ),
        egui::vec2(size.width(), size.height()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fraction_rasterizes_to_a_pixel_container() {
        let (image, size) = display_math_image(r"\frac{1}{2}", 15.0, (0, 0, 0), 2.0)
            .expect("a simple fraction must rasterize");
        assert!(image.width() > 0 && image.height() > 0);
        assert!(size.x > 0.0 && size.y > 0.0);
        assert_eq!(image.width(), (size.x * 2.0).ceil() as usize);
    }

    #[test]
    fn malformed_latex_returns_none() {
        assert!(display_math_image("\\frac{1}{", 15.0, (0, 0, 0), 1.0).is_none());
    }
}
