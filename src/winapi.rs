//! Llamadas a Windows sin dependencias externas. En otros sistemas son simulaciones.

use crate::model::Monitor;
use std::path::Path;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct MonitorInfo {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SetProcessDPIAware() -> i32;
        fn EnumDisplayMonitors(
            hdc: isize,
            clip: *const Rect,
            cb: extern "system" fn(isize, isize, *mut Rect, isize) -> i32,
            data: isize,
        ) -> i32;
        fn GetMonitorInfoW(h: isize, info: *mut MonitorInfo) -> i32;
        fn SystemParametersInfoW(action: u32, param: u32, pv: *mut u16, flags: u32) -> i32;
    }

    pub fn dpi_aware() {
        unsafe {
            SetProcessDPIAware();
        }
    }

    extern "system" fn cb(h: isize, _: isize, _: *mut Rect, data: isize) -> i32 {
        let v = unsafe { &mut *(data as *mut Vec<Rect>) };
        let mut info = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: Rect::default(), work: Rect::default(), flags: 0 };
        if unsafe { GetMonitorInfoW(h, &mut info) } != 0 {
            v.push(info.monitor);
        }
        1
    }

    pub fn detect() -> Vec<Monitor> {
        dpi_aware();
        let mut v: Vec<Rect> = vec![];
        unsafe {
            EnumDisplayMonitors(0, std::ptr::null(), cb, &mut v as *mut _ as isize);
        }
        v.sort_by_key(|r| (r.left, r.top));
        v.iter()
            .enumerate()
            .map(|(i, r)| Monitor {
                name: format!("Monitor {}", i + 1),
                w: (r.right - r.left) as u32,
                h: (r.bottom - r.top) as u32,
                x: r.left,
                y: r.top,
                inches: 27.0,
                dy_mm: 0.0,
            })
            .collect()
    }

    pub fn set_span_wallpaper(path: &Path) -> Result<(), String> {
        // 22 = Abarcar (span), TileWallpaper=0
        for (name, val) in [("WallpaperStyle", "22"), ("TileWallpaper", "0")] {
            Command::new("reg")
                .args(["add", r"HKCU\Control Panel\Desktop", "/v", name, "/t", "REG_SZ", "/d", val, "/f"])
                .creation_flags(0x0800_0000)
                .output()
                .map_err(|e| e.to_string())?;
        }
        let mut w: Vec<u16> = path.as_os_str().encode_wide().collect();
        w.push(0);
        // SPI_SETDESKWALLPAPER = 0x14; SPIF_UPDATEINIFILE | SPIF_SENDCHANGE = 3
        let ok = unsafe { SystemParametersInfoW(0x14, 0, w.as_mut_ptr(), 3) };
        if ok == 0 {
            Err("Windows rechazó el cambio de fondo".into())
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn dpi_aware() {}
    pub fn detect() -> Vec<Monitor> {
        crate::model::Config::default().monitors
    }
    pub fn set_span_wallpaper(path: &Path) -> Result<(), String> {
        println!("(simulado fuera de Windows) fondo generado en {}", path.display());
        Ok(())
    }
}

pub use imp::{detect, dpi_aware, set_span_wallpaper};
