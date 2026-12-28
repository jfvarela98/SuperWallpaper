//! Interfaz: vista previa en milímetros reales; ajustas altura y separación y ves la imagen continua.

use crate::model::{self, bbox, phys_rects, source_rects, Config};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind};
use std::sync::mpsc::{channel, Receiver};
use std::thread;

// Los monitores detectados pueden partir con desfases grandes: el límite de altura debe cubrirlos.
const DY_MAX: f64 = 1000.0;
const GAP_MAX: f64 = 100.0;
const BLUE: Color32 = Color32::from_rgb(47, 129, 247);
const GREEN: Color32 = Color32::from_rgb(63, 185, 80);

struct App {
    cfg: Config,
    tex: Option<egui::TextureHandle>,
    img_size: (u32, u32),
    status: String,
    ok: bool,
    busy: bool,
    close_after: bool,
    rx: Option<Receiver<Result<std::path::PathBuf, String>>>,
    view: Option<View>,
    /// Flecha que se mantiene pulsada y momento de la siguiente repetición.
    hold: Option<(egui::Id, f64)>,
    /// Reajuste automático al cambiar la resolución.
    auto: bool,
}

/// Encuadre de la vista previa. Se conserva mientras todo quepa, para que no "salte" al ajustar.
#[derive(Clone, Copy)]
struct View {
    canvas: Rect,
    scale: f64,
    cy_mm: f64,
}

#[derive(Clone, Copy)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl App {
    fn new(cfg: Config) -> Self {
        App {
            cfg,
            tex: None,
            img_size: (0, 0),
            status: "Arrastra una imagen a la ventana o pulsa Explorar.".into(),
            ok: true,
            busy: false,
            close_after: false,
            rx: None,
            view: None,
            hold: None,
            auto: crate::autostart::enabled(),
        }
    }

    fn load_image(&mut self, ctx: &egui::Context) {
        match image::open(&self.cfg.image) {
            Ok(img) => {
                self.img_size = (img.width(), img.height());
                let t = img.thumbnail(1600, 1000).to_rgba8();
                let ci = egui::ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw());
                self.tex = Some(ctx.load_texture("preview", ci, egui::TextureOptions::LINEAR));
                self.status = format!("Imagen cargada ({}x{} px).", img.width(), img.height());
                self.ok = true;
            }
            Err(e) => {
                self.tex = None;
                self.img_size = (0, 0);
                self.status = format!("No se pudo abrir la imagen: {e}");
                self.ok = false;
            }
        }
    }

    fn set_image(&mut self, ctx: &egui::Context, path: std::path::PathBuf) {
        self.cfg.image = path.display().to_string();
        self.load_image(ctx);
    }

    fn browse(&mut self, ctx: &egui::Context) {
        if let Some(p) = crate::winapi::pick_image() {
            self.set_image(ctx, p);
        }
    }

    fn apply(&mut self, close: bool) {
        if self.busy || self.cfg.image.is_empty() {
            return;
        }
        // la resolución puede haber cambiado desde que se abrió la app
        self.cfg = model::merge_detected(&self.cfg, crate::winapi::detect());
        self.view = None;
        let _ = model::save(&self.cfg);
        let cfg = self.cfg.clone();
        let (tx, rx) = channel();
        thread::spawn(move || {
            let _ = tx.send(crate::render::apply(&cfg));
        });
        self.rx = Some(rx);
        self.busy = true;
        self.close_after = close;
        self.status = "Generando fondo…".into();
    }

    fn set_auto(&mut self) {
        let res = if self.auto {
            // el proceso en segundo plano usa los ajustes guardados
            model::save(&self.cfg).map_err(|e| e.to_string()).and_then(|()| crate::autostart::enable())
        } else {
            crate::autostart::disable()
        };
        self.ok = res.is_ok();
        self.status = match res {
            Ok(()) if self.auto => "Reajuste automático activado.".into(),
            Ok(()) => "Reajuste automático desactivado.".into(),
            Err(e) => {
                self.auto = crate::autostart::enabled();
                e
            }
        };
    }

    /// Botón de flecha dibujado sobre la vista previa. `true` cuando toca dar un paso
    /// (al pulsar y, si se mantiene, repetidamente).
    fn arrow(&mut self, ui: &egui::Ui, painter: &egui::Painter, id: egui::Id, center: egui::Pos2, dir: Dir, tip: &str) -> bool {
        let rect = Rect::from_center_size(center, vec2(28.0, 28.0));
        let resp = ui.interact(rect, id, Sense::click());
        let down = resp.is_pointer_button_down_on();
        let fill = if down {
            BLUE
        } else if resp.hovered() {
            Color32::from_black_alpha(230)
        } else {
            Color32::from_black_alpha(160)
        };
        painter.rect_filled(rect, CornerRadius::same(6), fill);
        let (fwd, side) = match dir {
            Dir::Up => (vec2(0.0, -1.0), vec2(1.0, 0.0)),
            Dir::Down => (vec2(0.0, 1.0), vec2(1.0, 0.0)),
            Dir::Left => (vec2(-1.0, 0.0), vec2(0.0, 1.0)),
            Dir::Right => (vec2(1.0, 0.0), vec2(0.0, 1.0)),
        };
        let tri = vec![center + fwd * 7.0, center - fwd * 4.0 + side * 7.0, center - fwd * 4.0 - side * 7.0];
        painter.add(egui::Shape::convex_polygon(tri, Color32::WHITE, Stroke::NONE));
        let clicked = resp.clicked();
        resp.on_hover_text(tip);

        let now = ui.input(|i| i.time);
        let held = self.hold.filter(|h| h.0 == id);
        if down {
            ui.ctx().request_repaint();
            match held {
                Some((_, next)) if now < next => false,
                Some(_) => {
                    self.hold = Some((id, now + 0.05));
                    true
                }
                None => {
                    self.hold = Some((id, now + 0.4));
                    true
                }
            }
        } else if held.is_some() {
            // al soltar no se repite el paso ya dado al pulsar
            self.hold = None;
            false
        } else {
            clicked
        }
    }

    fn preview(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let (resp, painter) = ui.allocate_painter(avail, Sense::hover());
        let canvas = resp.rect;
        painter.rect_filled(canvas, 0.0, Color32::from_gray(24));
        let tint = tint(self.cfg.dim);
        let rects = phys_rects(&self.cfg);
        if rects.is_empty() {
            return;
        }
        let bb = bbox(&rects);
        let cx = canvas.center().x as f64;
        let cy = canvas.center().y as f64;
        let fits = |v: &View| {
            let top = cy + (bb.y - v.cy_mm) * v.scale;
            let bottom = cy + (bb.y + bb.h - v.cy_mm) * v.scale;
            v.canvas == canvas
                && bb.w * v.scale <= canvas.width() as f64 - 16.0
                && top >= canvas.top() as f64 + 8.0
                && bottom <= canvas.bottom() as f64 - 8.0
        };
        let view = match self.view.filter(fits) {
            Some(v) => v,
            None => {
                let pad = 24.0;
                // 100 mm de holgura para mover las pantallas sin reencuadrar a cada paso
                let sx = (canvas.width() as f64 - 2.0 * pad) / (bb.w + 100.0);
                let sy = (canvas.height() as f64 - 2.0 * pad) / (bb.h + 100.0);
                View { canvas, scale: sx.min(sy).max(0.01), cy_mm: bb.y + bb.h / 2.0 }
            }
        };
        self.view = Some(view);
        let to_screen = |x: f64, y: f64| pos2((cx + (x - bb.x - bb.w / 2.0) * view.scale) as f32, (cy + (y - view.cy_mm) * view.scale) as f32);
        let srcs = if self.img_size.0 > 0 { source_rects(&self.cfg, self.img_size.0, self.img_size.1) } else { vec![] };
        let screens: Vec<Rect> = rects.iter().map(|r| Rect::from_min_max(to_screen(r.x, r.y), to_screen(r.x + r.w, r.y + r.h))).collect();
        for (i, rr) in screens.iter().copied().enumerate() {
            if let (Some(t), Some(s)) = (&self.tex, srcs.get(i)) {
                painter.image(t.id(), rr, uv_of(s, self.img_size), tint);
            } else {
                painter.rect_filled(rr, 0.0, Color32::from_gray(50));
            }
            painter.rect_stroke(rr, CornerRadius::ZERO, Stroke::new(2.0, BLUE), StrokeKind::Outside);
            let m = &self.cfg.monitors[i];
            label(&painter, rr.left_top() + vec2(6.0, 6.0), Align2::LEFT_TOP, format!("{} · {}x{}", m.name, m.w, m.h));
        }

        // flechas sobre cada pantalla; con Mayús el paso es de 10 mm
        let step = if ui.input(|i| i.modifiers.shift) { 10.0 } else { 1.0 };
        let leftmost = self.cfg.monitors.iter().map(|m| m.x).min().unwrap_or(0);
        let several = screens.len() > 1;
        for (i, rr) in screens.iter().enumerate() {
            let c = rr.center();
            let id = resp.id.with(i);
            if self.arrow(ui, &painter, id.with("up"), c + vec2(0.0, -32.0), Dir::Up, "Subir (Mayús: 10 mm)") {
                self.cfg.monitors[i].dy_mm = (self.cfg.monitors[i].dy_mm - step).max(-DY_MAX);
            }
            if self.arrow(ui, &painter, id.with("down"), c + vec2(0.0, 32.0), Dir::Down, "Bajar (Mayús: 10 mm)") {
                self.cfg.monitors[i].dy_mm = (self.cfg.monitors[i].dy_mm + step).min(DY_MAX);
            }
            label(&painter, c, Align2::CENTER_CENTER, format!("{:.0} mm", self.cfg.monitors[i].dy_mm));
            if several {
                // alejar la pantalla de las demás aumenta la separación; acercarla la reduce
                let out = if self.cfg.monitors[i].x == leftmost { Dir::Left } else { Dir::Right };
                for (dir, key, dx) in [(Dir::Left, "left", -48.0), (Dir::Right, "right", 48.0)] {
                    let more = matches!((dir, out), (Dir::Left, Dir::Left) | (Dir::Right, Dir::Right));
                    let (delta, tip) = if more { (step, "Más separación (Mayús: 10 mm)") } else { (-step, "Menos separación (Mayús: 10 mm)") };
                    if self.arrow(ui, &painter, id.with(key), c + vec2(dx, 0.0), dir, tip) {
                        self.cfg.gap_mm = (self.cfg.gap_mm + delta).clamp(0.0, GAP_MAX);
                    }
                }
            }
        }
        if several {
            label(&painter, canvas.center_bottom() + vec2(0.0, -6.0), Align2::CENTER_BOTTOM, format!("Separación: {:.0} mm", self.cfg.gap_mm));
        }
    }

    /// Cuadro con la imagen completa y, marcada, la zona que toma cada monitor.
    /// También sirve para soltar un archivo o, si está vacío, explorar con un clic.
    fn full_image(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
        let area = resp.rect;
        painter.rect_filled(area, CornerRadius::same(6), Color32::from_gray(18));
        match &self.tex {
            Some(t) => {
                let (iw, ih) = (self.img_size.0 as f32, self.img_size.1 as f32);
                let k = ((area.width() - 8.0) / iw).min((area.height() - 8.0) / ih).max(0.0);
                let img = Rect::from_center_size(area.center(), vec2(iw * k, ih * k));
                painter.image(t.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint(self.cfg.dim));
                for (s, m) in source_rects(&self.cfg, self.img_size.0, self.img_size.1).iter().zip(&self.cfg.monitors) {
                    let uv = uv_of(s, self.img_size);
                    let at = |p: egui::Pos2| img.min + vec2(p.x * img.width(), p.y * img.height());
                    let zone = Rect::from_min_max(at(uv.min), at(uv.max));
                    painter.rect_stroke(zone, CornerRadius::ZERO, Stroke::new(2.0, BLUE), StrokeKind::Inside);
                    label(&painter, zone.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, m.name.clone());
                }
            }
            None => {
                painter.text(area.center(), Align2::CENTER_CENTER, "Arrastra una imagen aquí o haz clic para explorar", FontId::proportional(15.0), Color32::from_gray(160));
                if resp.clicked() {
                    let ctx = ui.ctx().clone();
                    self.browse(&ctx);
                }
            }
        }
        if ui.input(|i| !i.raw.hovered_files.is_empty()) {
            painter.rect_stroke(area, CornerRadius::same(6), Stroke::new(3.0, GREEN), StrokeKind::Inside);
            label(&painter, area.center(), Align2::CENTER_CENTER, "Suelta para cargar".into());
        }
    }
}

/// Tinte de la vista previa equivalente a la atenuación que se aplica al fondo.
fn tint(dim: f64) -> Color32 {
    Color32::from_gray((255.0 * (1.0 - dim.clamp(0.0, model::DIM_MAX))).round() as u8)
}

/// Coordenadas de textura (0..1) de una región de la imagen original.
fn uv_of(s: &model::RectF, (iw, ih): (u32, u32)) -> Rect {
    let (iw, ih) = (iw as f64, ih as f64);
    Rect::from_min_max(pos2((s.x / iw) as f32, (s.y / ih) as f32), pos2(((s.x + s.w) / iw) as f32, ((s.y + s.h) / ih) as f32))
}

/// Texto con fondo oscuro, legible sobre cualquier imagen.
fn label(painter: &egui::Painter, pos: egui::Pos2, align: Align2, text: String) {
    let galley = painter.layout_no_wrap(text, FontId::proportional(13.0), Color32::WHITE);
    let rect = align.anchor_size(pos, galley.size());
    painter.rect_filled(rect.expand2(vec2(4.0, 2.0)), CornerRadius::same(4), Color32::from_black_alpha(160));
    painter.galley(rect.min, galley, Color32::WHITE);
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // arrastrar y soltar
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(p) = dropped {
            self.set_image(&ctx, p);
        }
        // resultado del hilo
        if let Some(rx) = &self.rx {
            if let Ok(res) = rx.try_recv() {
                self.busy = false;
                self.rx = None;
                match res {
                    Ok(_) => {
                        self.status = "Fondo aplicado.".into();
                        self.ok = true;
                        if self.close_after {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    Err(e) => {
                        self.status = e;
                        self.ok = false;
                    }
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }

        egui::Panel::left("controles").exact_size(330.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("SuperWallpaper");
                ui.label("Imagen");
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.cfg.image).desired_width(220.0));
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.load_image(&ctx);
                    }
                    if ui.button("Explorar…").clicked() {
                        self.browse(&ctx);
                    }
                });
                ui.separator();
                ui.label("Monitores (la altura es respecto a la fila; positivo = más bajo)");
                for m in self.cfg.monitors.iter_mut() {
                    ui.group(|ui| {
                        ui.label(format!("{} · {}x{} px · pos ({}, {})", m.name, m.w, m.h, m.x, m.y));
                        ui.horizontal(|ui| {
                            ui.label("Pulgadas");
                            ui.add(egui::DragValue::new(&mut m.inches).speed(0.1).range(10.0..=60.0));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Altura");
                            ui.add(egui::DragValue::new(&mut m.dy_mm).speed(0.25).suffix(" mm").range(-DY_MAX..=DY_MAX));
                        });
                    });
                }
                if ui.button("Detectar monitores").clicked() {
                    let det = crate::winapi::detect();
                    self.cfg = model::merge_detected(&self.cfg, det);
                    self.view = None;
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Marcos (separación)");
                    ui.add(egui::DragValue::new(&mut self.cfg.gap_mm).speed(0.25).suffix(" mm").range(0.0..=GAP_MAX));
                });
                ui.add(egui::Slider::new(&mut self.cfg.zoom, 1.0..=3.0).text("Zoom"));
                ui.add(egui::Slider::new(&mut self.cfg.pan_x, -1.0..=1.0).text("Mover horizontal"));
                ui.add(egui::Slider::new(&mut self.cfg.pan_y, -1.0..=1.0).text("Mover vertical"));
                ui.add(egui::Slider::new(&mut self.cfg.dim, 0.0..=model::DIM_MAX).text("Atenuación").custom_formatter(|v, _| format!("{:.0} %", v * 100.0)).custom_parser(|s| s.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|v| v / 100.0)));
                ui.separator();
                ui.add_enabled_ui(!self.busy, |ui| {
                    if ui.button("Aplicar y cerrar").clicked() {
                        self.apply(true);
                    }
                    if ui.button("Aplicar (seguir ajustando)").clicked() {
                        self.apply(false);
                    }
                    if ui.button("Guardar ajustes").clicked() {
                        self.status = match model::save(&self.cfg) {
                            Ok(()) => "Ajustes guardados.".into(),
                            Err(e) => format!("Error al guardar: {e}"),
                        };
                    }
                });
                if ui.checkbox(&mut self.auto, "Reajustar solo al cambiar la resolución").on_hover_text("Deja un proceso pequeño en segundo plano que arranca con Windows").changed() {
                    self.set_auto();
                }
                let color = if self.ok { GREEN } else { Color32::from_rgb(248, 81, 73) };
                ui.colored_label(color, &self.status);
            });
        });
        egui::Panel::bottom("imagen").resizable(true).default_size(240.0).size_range(120.0..=600.0).show(ui, |ui| self.full_image(ui));
        egui::CentralPanel::default().show(ui, |ui| self.preview(ui));
    }
}

pub fn run() {
    crate::winapi::dpi_aware();
    let saved = model::load();
    let cfg = model::merge_detected(&saved, crate::winapi::detect());
    let mut app = App::new(cfg);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("SuperWallpaper").with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "SuperWallpaper",
        opts,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            if !app.cfg.image.is_empty() {
                app.load_image(&cc.egui_ctx);
            }
            Ok(Box::new(app))
        }),
    );
}
