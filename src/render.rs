//! Genera el fondo combinado. Corta cada monitor directamente de la imagen original
//! (sin lienzos gigantes intermedios) y lo escala a su resolución nativa.

use crate::model::{source_rects, Config};
use image::imageops::{self, FilterType};
use image::{DynamicImage, RgbImage};
use std::path::Path;

pub fn render(cfg: &Config, src: &DynamicImage) -> RgbImage {
    let src = src.to_rgb8();
    let regions = source_rects(cfg, src.width(), src.height());
    let minx = cfg.monitors.iter().map(|m| m.x).min().unwrap_or(0);
    let miny = cfg.monitors.iter().map(|m| m.y).min().unwrap_or(0);
    let cw = cfg.monitors.iter().map(|m| m.x + m.w as i32).max().unwrap_or(0) - minx;
    let ch = cfg.monitors.iter().map(|m| m.y + m.h as i32).max().unwrap_or(0) - miny;
    let mut canvas = RgbImage::new(cw.max(1) as u32, ch.max(1) as u32);
    for (m, r) in cfg.monitors.iter().zip(regions) {
        let x = (r.x.round().max(0.0) as u32).min(src.width().saturating_sub(1));
        let y = (r.y.round().max(0.0) as u32).min(src.height().saturating_sub(1));
        let w = (r.w.round() as u32).clamp(1, src.width() - x);
        let h = (r.h.round() as u32).clamp(1, src.height() - y);
        let part = imageops::crop_imm(&src, x, y, w, h).to_image();
        let part = imageops::resize(&part, m.w, m.h, FilterType::Lanczos3);
        imageops::replace(&mut canvas, &part, (m.x - minx) as i64, (m.y - miny) as i64);
    }
    canvas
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
    let out = render(cfg, &src);
    drop(src);
    let path = crate::model::data_dir().join("wallpaper.png");
    save_png(&out, &path)?;
    drop(out);
    crate::winapi::set_span_wallpaper(&path)?;
    Ok(path)
}
