//! Genera el fondo combinado. Corta cada monitor directamente de la imagen original
//! (sin lienzos gigantes intermedios) y lo escala a su resolución nativa.

use crate::model::{source_rects, Config, RectF};
use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::imageops;
use image::{DynamicImage, RgbImage};
use std::path::Path;

/// Consume la imagen para no tener dos copias en memoria.
pub fn render(cfg: &Config, src: DynamicImage) -> RgbImage {
    let src = src.into_rgb8();
    let regions = source_rects(cfg, src.width(), src.height());
    let minx = cfg.monitors.iter().map(|m| m.x).min().unwrap_or(0);
    let miny = cfg.monitors.iter().map(|m| m.y).min().unwrap_or(0);
    let cw = cfg.monitors.iter().map(|m| m.x + m.w as i32).max().unwrap_or(0) - minx;
    let ch = cfg.monitors.iter().map(|m| m.y + m.h as i32).max().unwrap_or(0) - miny;
    let parts: Vec<_> = cfg.monitors.iter().zip(regions).map(|(m, r)| scale_region(&src, r, m.w, m.h)).collect();
    // se libera la original antes de reservar el lienzo: baja el pico de memoria
    drop(src);
    let mut canvas = RgbImage::new(cw.max(1) as u32, ch.max(1) as u32);
    for (m, part) in cfg.monitors.iter().zip(parts) {
        if let Some(part) = part {
            imageops::replace(&mut canvas, &part, (m.x - minx) as i64, (m.y - miny) as i64);
        }
    }
    dim(&mut canvas, cfg.dim);
    canvas
}

/// Recorta y escala en un paso, sin copiar el recorte y con un búfer intermedio de 8 bits.
fn scale_region(src: &RgbImage, r: RectF, w: u32, h: u32) -> Option<RgbImage> {
    let (sw, sh) = (src.width() as f64, src.height() as f64);
    let (x, y) = (r.x.clamp(0.0, sw), r.y.clamp(0.0, sh));
    let view = ImageRef::new(src.width(), src.height(), src.as_raw(), PixelType::U8x3).ok()?;
    let mut dst = Image::new(w, h, PixelType::U8x3);
    let opts = ResizeOptions::new().crop(x, y, r.w.min(sw - x), r.h.min(sh - y)).resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3));
    Resizer::new().resize(&view, &mut dst, &opts).ok()?;
    RgbImage::from_raw(w, h, dst.into_vec())
}

/// Baja el brillo multiplicando cada canal (igual que el tinte de la vista previa).
fn dim(img: &mut RgbImage, amount: f64) {
    let k = 1.0 - amount.clamp(0.0, crate::model::DIM_MAX);
    if k < 1.0 {
        for v in img.iter_mut() {
            *v = (*v as f64 * k).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dim_lowers_brightness_only_when_asked() {
        let mut img = RgbImage::from_pixel(2, 2, image::Rgb([200, 100, 0]));
        dim(&mut img, 0.0);
        assert_eq!(img.get_pixel(0, 0).0, [200, 100, 0]);
        dim(&mut img, 0.5);
        assert_eq!(img.get_pixel(0, 0).0, [100, 50, 0]);
    }
}

pub fn save_png(img: &RgbImage, path: &Path) -> Result<(), String> {
    use image::codecs::png::{CompressionType, FilterType as PF, PngEncoder};
    use image::ImageEncoder;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let f = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    PngEncoder::new_with_quality(std::io::BufWriter::new(f), CompressionType::Fast, PF::NoFilter)
        .write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())
}

/// Genera y aplica el fondo. Devuelve la ruta del PNG.
pub fn apply(cfg: &Config) -> Result<std::path::PathBuf, String> {
    let src = image::open(&cfg.image).map_err(|e| format!("No se pudo abrir la imagen: {e}"))?;
    let out = render(cfg, src);
    let path = crate::model::data_dir().join("wallpaper.png");
    save_png(&out, &path)?;
    drop(out);
    crate::winapi::set_span_wallpaper(&path)?;
    Ok(path)
}
