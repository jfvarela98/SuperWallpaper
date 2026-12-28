//! Activa o desactiva el reajuste automático (entrada "Run" del usuario + proceso `--watch`).

use std::process::Command;

const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "SuperWallpaper";

fn reg(args: &[&str]) -> Result<bool, String> {
    let mut c = Command::new("reg");
    c.args(args);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // sin ventana
    c.output().map(|o| o.status.success()).map_err(|e| e.to_string())
}

pub fn enabled() -> bool {
    reg(&["query", KEY, "/v", NAME]).unwrap_or(false)
}

/// Registra el ejecutable actual para que arranque con Windows y lo deja vigilando ya.
pub fn enable() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let cmd = format!("\"{}\" --watch", exe.display());
    if !reg(&["add", KEY, "/v", NAME, "/t", "REG_SZ", "/d", &cmd, "/f"])? {
        return Err("No se pudo registrar el inicio con Windows".into());
    }
    // si ya hay uno vigilando, el nuevo sale solo
    Command::new(exe).arg("--watch").spawn().map(drop).map_err(|e| e.to_string())
}

pub fn disable() -> Result<(), String> {
    crate::winapi::stop_watcher();
    if enabled() && !reg(&["delete", KEY, "/v", NAME, "/f"])? {
        return Err("No se pudo quitar el inicio con Windows".into());
    }
    Ok(())
}
