//! Interfaz: vista previa en milímetros reales; ajustas la altura de cada monitor y ves la imagen continua.

use crate::model::{self, bbox, phys_rects, source_rects, Config};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind};
use std::sync::mpsc::{channel, Receiver};
use std::thread;

struct App {
    cfg: Config,
    tex: Option<egui::TextureHandle>,
    img_size: (u32, u32),
    status: String,
    ok: bool,
    busy: bool,
    close_after: bool,
    rx: Option<Receiver<Result<std::path::PathBuf, String>>>,
}

impl App {
    fn new(cfg: Config) -> Self {
        App { cfg, tex: None, img_size: (0, 0), status: "Arrastra una imagen a la ventana o escribe su ruta.".into(), ok: true, busy: false, close_after: false, rx: None }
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
                self.status = format!("No se pudo abrir la imagen: {e}");
                self.ok = false;
            }
        }
    }

    fn apply(&mut self, close: bool) {
        if self.busy || self.cfg.image.is_empty() {
            return;
        }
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

    fn preview(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let (resp, painter) = ui.allocate_painter(avail, Sense::hover());
        painter.rect_filled(resp.rect, 0.0, Color32::from_gray(24));
        let rects = phys_rects(&self.cfg);
        if rects.is_empty() {
            return;
        }
        let bb = bbox(&rects);
        let maxh = rects.iter().map(|r| r.h).fold(0.0, f64::max);
        // escala fija respecto al ancho y a una altura de referencia, para que no "salte" al mover
        let pad = 24.0;
        let scale = ((resp.rect.width() as f64 - 2.0 * pad) / bb.w).min((resp.rect.height() as f64 - 2.0 * pad) / (maxh + 120.0));
        let cx = resp.rect.center().x as f64;
        let cy = resp.rect.center().y as f64;
        let to_screen = |x: f64, y: f64| pos2((cx + (x - bb.x - bb.w / 2.0) * scale) as f32, (cy + (y - maxh / 2.0) * scale) as f32);
        let srcs = if self.img_size.0 > 0 { source_rects(&self.cfg, self.img_size.0, self.img_size.1) } else { vec![] };
        for (i, r) in rects.iter().enumerate() {
            let rr = Rect::from_min_max(to_screen(r.x, r.y), to_screen(r.x + r.w, r.y + r.h));
            if let (Some(t), Some(s)) = (&self.tex, srcs.get(i)) {
                let (iw, ih) = (self.img_size.0 as f64, self.img_size.1 as f64);
                let uv = Rect::from_min_max(pos2((s.x / iw) as f32, (s.y / ih) as f32), pos2(((s.x + s.w) / iw) as f32, ((s.y + s.h) / ih) as f32));
                painter.image(t.id(), rr, uv, Color32::WHITE);
            } else {
                painter.rect_filled(rr, 0.0, Color32::from_gray(50));
            }
            painter.rect_stroke(rr, CornerRadius::ZERO, Stroke::new(2.0, Color32::from_rgb(47, 129, 247)), StrokeKind::Outside);
            let m = &self.cfg.monitors[i];
            painter.text(rr.left_top() + vec2(6.0, 6.0), Align2::LEFT_TOP, format!("{} · {}x{}", m.name, m.w, m.h), FontId::proportional(13.0), Color32::WHITE);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // arrastrar y soltar
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(p) = dropped {
            self.cfg.image = p.display().to_string();
            self.load_image(&ctx);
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
                    let r = ui.add(egui::TextEdit::singleline(&mut self.cfg.image).desired_width(230.0));
                    if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.button("Cargar").clicked() {
                        self.load_image(&ctx);
                    }
                });
                ui.separator();
                ui.label("Monitores (la altura es respecto a la fila; positivo = más bajo)");
                let mut redetect = false;
                for m in self.cfg.monitors.iter_mut() {
                    ui.group(|ui| {
                        ui.label(format!("{} · {}x{} px · pos ({}, {})", m.name, m.w, m.h, m.x, m.y));
                        ui.horizontal(|ui| {
                            ui.label("Pulgadas");
                            ui.add(egui::DragValue::new(&mut m.inches).speed(0.1).range(10.0..=60.0));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Altura");
                            if ui.button("▲").clicked() {
                                m.dy_mm -= 1.0;
                            }
                            ui.add(egui::DragValue::new(&mut m.dy_mm).speed(0.25).suffix(" mm").range(-300.0..=300.0));
                            if ui.button("▼").clicked() {
                                m.dy_mm += 1.0;
                            }
                        });
                    });
                }
                if ui.button("Detectar monitores").clicked() {
                    redetect = true;
                }
                if redetect {
                    let det = crate::winapi::detect();
                    self.cfg = model::merge_detected(&self.cfg, det);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Marcos (separación)");
                    ui.add(egui::DragValue::new(&mut self.cfg.gap_mm).speed(0.25).suffix(" mm").range(0.0..=100.0));
                });
                ui.add(egui::Slider::new(&mut self.cfg.zoom, 1.0..=3.0).text("Zoom"));
                ui.add(egui::Slider::new(&mut self.cfg.pan_x, -1.0..=1.0).text("Mover ←→"));
                ui.add(egui::Slider::new(&mut self.cfg.pan_y, -1.0..=1.0).text("Mover ↑↓"));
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
                let color = if self.ok { Color32::from_rgb(63, 185, 80) } else { Color32::from_rgb(248, 81, 73) };
                ui.colored_label(color, &self.status);
            });
        });
        egui::CentralPanel::default().show(ui, |ui| self.preview(ui));
    }
}

pub fn run() {
    crate::winapi::dpi_aware();
    let saved = model::load();
    let cfg = model::merge_detected(&saved, crate::winapi::detect());
    let mut app = App::new(cfg);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("SuperWallpaper").with_inner_size([1100.0, 620.0]),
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
