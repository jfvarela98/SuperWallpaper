//! Proceso opcional en segundo plano: vuelve a aplicar el fondo cuando cambian los monitores.

use crate::{model, render, winapi};
use std::sync::Mutex;

/// Disposición (ancho, alto, x, y) con la que se generó el último fondo.
static LAST: Mutex<Vec<(u32, u32, i32, i32)>> = Mutex::new(Vec::new());

pub fn run() {
    winapi::dpi_aware();
    winapi::watch_display(reapply);
}

fn reapply() {
    let detected = winapi::detect();
    let layout: Vec<_> = detected.iter().map(|m| (m.w, m.h, m.x, m.y)).collect();
    let Ok(mut last) = LAST.lock() else { return };
    if layout.is_empty() || *last == layout {
        return;
    }
    // no se guarda la configuración: un monitor apagado un momento no debe borrar sus ajustes
    let cfg = model::merge_detected(&model::load(), detected);
    if render::apply(&cfg).is_ok() {
        *last = layout;
    }
}
