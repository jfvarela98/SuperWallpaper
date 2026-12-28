#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! SuperWallpaper. Sin argumentos abre la interfaz; al cerrarla el programa termina (nada queda en segundo plano).
//!   superwallpaper --apply            aplica los ajustes guardados y sale
//!   superwallpaper --out salida.png   genera el PNG con los ajustes guardados, sin cambiar el fondo
//!   superwallpaper --watch            reaplica al cambiar la resolución (proceso oculto, opcional)

#[cfg(feature = "gui")]
mod autostart;
mod model;
mod render;
mod watch;
mod winapi;
#[cfg(feature = "gui")]
mod gui;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = |msg: &str| {
        // en modo ventana de Windows no hay consola; se ignora silenciosamente
        eprintln!("{msg}");
    };
    match args.first().map(String::as_str) {
        Some("--apply") => {
            winapi::dpi_aware();
            let cfg = model::merge_detected(&model::load(), winapi::detect());
            match render::apply(&cfg) {
                Ok(p) => cli(&format!("Fondo aplicado: {}", p.display())),
                Err(e) => {
                    cli(&format!("Error: {e}"));
                    std::process::exit(1);
                }
            }
        }
        Some("--watch") => watch::run(),
        Some("--out") => {
            let Some(out) = args.get(2).or(args.get(1)) else { return cli("uso: --out salida.png") };
            let cfg = model::merge_detected(&model::load(), winapi::detect());
            let res = image::open(&cfg.image)
                .map_err(|e| e.to_string())
                .and_then(|i| render::save_png(&render::render(&cfg, i), std::path::Path::new(out)));
            match res {
                Ok(()) => cli(&format!("Generado: {out}")),
                Err(e) => {
                    cli(&format!("Error: {e}"));
                    std::process::exit(1);
                }
            }
        }
        #[cfg(feature = "gui")]
        None => gui::run(),
        _ => cli("uso: superwallpaper [--apply | --watch | --out salida.png]"),
    }
}
