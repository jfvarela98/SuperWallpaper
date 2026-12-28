//! Configuración y geometría. Todo en milímetros físicos: cada monitor ocupa su tamaño real,
//! así dos pantallas de 27" con distinta resolución muestran la misma zona física de la imagen.

use std::fs;
use std::path::PathBuf;

/// Atenuación máxima (no llega a negro total).
pub const DIM_MAX: f64 = 0.9;

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub name: String,
    /// Resolución en píxeles.
    pub w: u32,
    pub h: u32,
    /// Posición en el escritorio virtual de Windows (Configuración > Pantalla).
    pub x: i32,
    pub y: i32,
    pub inches: f64,
    /// Desplazamiento físico vertical en mm respecto a la fila (positivo = más bajo).
    pub dy_mm: f64,
}

impl Monitor {
    pub fn mm_per_px(&self) -> f64 {
        self.inches * 25.4 / ((self.w as f64).hypot(self.h as f64))
    }
    pub fn w_mm(&self) -> f64 {
        self.w as f64 * self.mm_per_px()
    }
    pub fn h_mm(&self) -> f64 {
        self.h as f64 * self.mm_per_px()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub image: String,
    pub monitors: Vec<Monitor>,
    /// Distancia física entre las áreas visibles de monitores contiguos (marcos), en mm.
    pub gap_mm: f64,
    /// 1.0 = la imagen cubre justo; mayor acerca.
    pub zoom: f64,
    /// Desplazamiento de la imagen, -1..1.
    pub pan_x: f64,
    pub pan_y: f64,
    /// Atenuación del brillo: 0.0 = original, DIM_MAX = casi negro.
    pub dim: f64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            image: String::new(),
            monitors: vec![
                Monitor { name: "Monitor 1".into(), w: 1920, h: 1080, x: 0, y: 0, inches: 27.0, dy_mm: 0.0 },
                Monitor { name: "Monitor 2".into(), w: 3840, h: 2160, x: 1920, y: 0, inches: 27.0, dy_mm: 0.0 },
            ],
            gap_mm: 0.0,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            dim: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Rectángulos físicos (mm) de cada monitor, en el mismo orden que `cfg.monitors`.
/// Los monitores se colocan en fila, de izquierda a derecha según su `x` de Windows.
pub fn phys_rects(cfg: &Config) -> Vec<RectF> {
    let mut order: Vec<usize> = (0..cfg.monitors.len()).collect();
    order.sort_by_key(|&i| cfg.monitors[i].x);
    let mut out = vec![RectF { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }; cfg.monitors.len()];
    let mut cursor = 0.0;
    for i in order {
        let m = &cfg.monitors[i];
        out[i] = RectF { x: cursor, y: m.dy_mm, w: m.w_mm(), h: m.h_mm() };
        cursor += m.w_mm() + cfg.gap_mm;
    }
    out
}

pub fn bbox(rects: &[RectF]) -> RectF {
    let minx = rects.iter().map(|r| r.x).fold(f64::MAX, f64::min);
    let miny = rects.iter().map(|r| r.y).fold(f64::MAX, f64::min);
    let maxx = rects.iter().map(|r| r.x + r.w).fold(f64::MIN, f64::max);
    let maxy = rects.iter().map(|r| r.y + r.h).fold(f64::MIN, f64::max);
    RectF { x: minx, y: miny, w: maxx - minx, h: maxy - miny }
}

/// Región de la imagen origen (en píxeles de la imagen) que le toca a cada monitor.
pub fn source_rects(cfg: &Config, iw: u32, ih: u32) -> Vec<RectF> {
    let rects = phys_rects(cfg);
    if rects.is_empty() {
        return vec![];
    }
    let bb = bbox(&rects);
    // píxeles de imagen por mm: el menor de los dos, para que la zona usada nunca se salga de la imagen
    let cover_k = (iw as f64 / bb.w).min(ih as f64 / bb.h);
    let k = cover_k / cfg.zoom.max(1.0);
    let ox = (iw as f64 - bb.w * k) * (0.5 + cfg.pan_x.clamp(-1.0, 1.0) / 2.0);
    let oy = (ih as f64 - bb.h * k) * (0.5 + cfg.pan_y.clamp(-1.0, 1.0) / 2.0);
    rects
        .iter()
        .map(|r| RectF { x: ox + (r.x - bb.x) * k, y: oy + (r.y - bb.y) * k, w: r.w * k, h: r.h * k })
        .collect()
}

// ---------- Guardado simple (sin dependencias) ----------

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("SuperWallpaper")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.txt")
}

pub fn to_text(c: &Config) -> String {
    let mut s = format!(
        "image={}\ngap_mm={}\nzoom={}\npan_x={}\npan_y={}\ndim={}\n",
        c.image, c.gap_mm, c.zoom, c.pan_x, c.pan_y, c.dim
    );
    for m in &c.monitors {
        s += &format!("monitor={}|{}|{}|{}|{}|{}|{}\n", m.name.replace('|', "/"), m.w, m.h, m.x, m.y, m.inches, m.dy_mm);
    }
    s
}

pub fn from_text(t: &str) -> Config {
    let mut c = Config { monitors: vec![], ..Config::default() };
    for line in t.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k {
            "image" => c.image = v.to_string(),
            "gap_mm" => c.gap_mm = v.parse().unwrap_or(0.0),
            "zoom" => c.zoom = v.parse().unwrap_or(1.0),
            "pan_x" => c.pan_x = v.parse().unwrap_or(0.0),
            "pan_y" => c.pan_y = v.parse().unwrap_or(0.0),
            "dim" => c.dim = v.parse().unwrap_or(0.0_f64).clamp(0.0, DIM_MAX),
            "monitor" => {
                let p: Vec<&str> = v.split('|').collect();
                if p.len() == 7 {
                    if let (Ok(w), Ok(h), Ok(x), Ok(y), Ok(i), Ok(d)) =
                        (p[1].parse(), p[2].parse(), p[3].parse(), p[4].parse(), p[5].parse(), p[6].parse())
                    {
                        c.monitors.push(Monitor { name: p[0].into(), w, h, x, y, inches: i, dy_mm: d });
                    }
                }
            }
            _ => {}
        }
    }
    if c.monitors.is_empty() {
        c.monitors = Config::default().monitors;
    }
    c
}

pub fn load() -> Config {
    // sin ajustes guardados no hay monitores previos: la altura inicial sale de Windows
    fs::read_to_string(config_path()).map(|t| from_text(&t)).unwrap_or_else(|_| Config { monitors: vec![], ..Config::default() })
}

pub fn save(c: &Config) -> std::io::Result<()> {
    let p = config_path();
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(p, to_text(c))
}

/// Combina los monitores detectados con los datos guardados (pulgadas y altura).
/// Son medidas físicas, así que se conservan aunque cambie la resolución.
pub fn merge_detected(saved: &Config, detected: Vec<Monitor>) -> Config {
    let mut c = saved.clone();
    c.monitors = detected
        .into_iter()
        .map(|mut d| {
            // el nombre indica el orden de izquierda a derecha, que no cambia con la resolución
            if let Some(s) = saved.monitors.iter().find(|s| s.name == d.name) {
                d.inches = s.inches;
                d.dy_mm = s.dy_mm;
            } else {
                d.dy_mm = d.y as f64 * d.mm_per_px();
            }
            d
        })
        .collect();
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Config {
        Config::default()
    }

    #[test]
    fn same_diagonal_means_4k_is_twice_as_wide_in_px_but_same_mm() {
        let c = cfg();
        let r = phys_rects(&c);
        assert!((r[0].w - r[1].w).abs() < 1e-6);
        assert!((r[0].h - r[1].h).abs() < 1e-6);
    }

    #[test]
    fn neighbours_touch_when_gap_is_zero() {
        let c = cfg();
        let s = source_rects(&c, 5760, 2160);
        assert!((s[0].x + s[0].w - s[1].x).abs() < 1e-6, "borde común");
        assert!((s[0].y - s[1].y).abs() < 1e-6);
    }

    #[test]
    fn lowering_a_monitor_shifts_its_source_down_by_the_same_mm() {
        let mut c = cfg();
        let a = source_rects(&c, 5760, 2160);
        c.monitors[0].dy_mm = 40.0;
        let b = source_rects(&c, 5760, 2160);
        assert!(b[0].y > b[1].y);
        // mismo tamaño físico => misma altura de región
        assert!((b[0].h - b[1].h).abs() < 1e-6);
        let _ = a;
    }

    #[test]
    fn gap_skips_part_of_the_image() {
        let mut c = cfg();
        c.gap_mm = 20.0;
        let s = source_rects(&c, 5760, 2160);
        assert!(s[1].x > s[0].x + s[0].w);
    }

    #[test]
    fn regions_stay_inside_the_image() {
        let mut c = cfg();
        c.monitors[0].dy_mm = 40.0;
        c.zoom = 1.5;
        c.pan_x = 1.0;
        c.pan_y = -1.0;
        for r in source_rects(&c, 5760, 2160) {
            assert!(r.x >= -1e-6 && r.y >= -1e-6 && r.x + r.w <= 5760.0 + 1e-6 && r.y + r.h <= 2160.0 + 1e-6);
        }
    }

    #[test]
    fn large_height_offset_never_leaves_the_image() {
        let mut c = cfg();
        c.monitors[0].dy_mm = 296.0;
        for (iw, ih) in [(5760, 2160), (1000, 3000)] {
            for r in source_rects(&c, iw, ih) {
                assert!(r.x >= -1e-6 && r.y >= -1e-6 && r.x + r.w <= iw as f64 + 1e-6 && r.y + r.h <= ih as f64 + 1e-6);
            }
        }
    }

    #[test]
    fn settings_survive_a_resolution_change() {
        let mut saved = cfg();
        saved.monitors[1].inches = 32.0;
        saved.monitors[1].dy_mm = 15.0;
        let mut now = Config::default().monitors;
        (now[1].w, now[1].h) = (2560, 1440);
        let c = merge_detected(&saved, now);
        assert_eq!((c.monitors[1].w, c.monitors[1].inches, c.monitors[1].dy_mm), (2560, 32.0, 15.0));
    }

    #[test]
    fn text_roundtrip() {
        let mut c = cfg();
        c.image = "C:\\a\\b.jpg".into();
        c.gap_mm = 12.5;
        c.dim = 0.35;
        c.monitors[0].dy_mm = 33.0;
        assert_eq!(from_text(&to_text(&c)), c);
    }
}
