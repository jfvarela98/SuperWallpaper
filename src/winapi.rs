//! Llamadas a Windows sin dependencias externas. En otros sistemas son simulaciones.

use crate::model::Monitor;
use std::path::Path;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::OnceLock;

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
        fn SetProcessDpiAwarenessContext(context: isize) -> i32;
        fn GetActiveWindow() -> isize;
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
            // -4 = PER_MONITOR_AWARE_V2: píxeles reales aunque cada monitor tenga distinta escala
            SetProcessDpiAwarenessContext(-4);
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

    #[repr(C)]
    struct OpenFileName {
        size: u32,
        owner: isize,
        instance: isize,
        filter: *const u16,
        custom_filter: *mut u16,
        max_custom_filter: u32,
        filter_index: u32,
        file: *mut u16,
        max_file: u32,
        file_title: *mut u16,
        max_file_title: u32,
        initial_dir: *const u16,
        title: *const u16,
        flags: u32,
        file_offset: u16,
        file_extension: u16,
        def_ext: *const u16,
        cust_data: isize,
        hook: isize,
        template_name: *const u16,
        reserved_ptr: isize,
        reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(ofn: *mut OpenFileName) -> i32;
    }

    /// Diálogo "Abrir" de Windows. `None` si se cancela.
    pub fn pick_image() -> Option<PathBuf> {
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let filter = wide("Imágenes\0*.jpg;*.jpeg;*.png;*.webp;*.bmp\0Todos los archivos\0*.*\0");
        let title = wide("Elegir imagen");
        let mut file = vec![0u16; 4096];
        // SAFETY: todo a cero es válido para esta estructura.
        let mut ofn: OpenFileName = unsafe { std::mem::zeroed() };
        ofn.size = std::mem::size_of::<OpenFileName>() as u32;
        ofn.owner = unsafe { GetActiveWindow() };
        ofn.filter = filter.as_ptr();
        ofn.title = title.as_ptr();
        ofn.file = file.as_mut_ptr();
        ofn.max_file = file.len() as u32;
        // OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        ofn.flags = 0x0008_0000 | 0x1000 | 0x0800 | 0x0008;
        // SAFETY: los punteros de `ofn` viven hasta que la llamada vuelve.
        if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
            return None;
        }
        let len = file.iter().position(|&c| c == 0).unwrap_or(file.len());
        Some(PathBuf::from(OsString::from_wide(&file[..len])))
    }

    #[repr(C)]
    struct WndClass {
        style: u32,
        proc: extern "system" fn(isize, u32, usize, isize) -> isize,
        class_extra: i32,
        window_extra: i32,
        instance: isize,
        icon: isize,
        cursor: isize,
        background: isize,
        menu_name: *const u16,
        class_name: *const u16,
    }

    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt_x: i32,
        pt_y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(class: *const WndClass) -> u16;
        #[allow(clippy::too_many_arguments)]
        fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, instance: isize, param: isize) -> isize;
        fn DefWindowProcW(h: isize, msg: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, h: isize, min: u32, max: u32) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn SetTimer(h: isize, id: usize, ms: u32, f: isize) -> usize;
        fn KillTimer(h: isize, id: usize) -> i32;
        fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        fn PostMessageW(h: isize, msg: u32, w: usize, l: isize) -> i32;
        fn DestroyWindow(h: isize) -> i32;
        fn PostQuitMessage(code: i32);
    }

    const WATCH_CLASS: &str = "SuperWallpaperWatch";
    const WM_DESTROY: u32 = 0x02;
    const WM_CLOSE: u32 = 0x10;
    const WM_DISPLAYCHANGE: u32 = 0x7E;
    const WM_TIMER: u32 = 0x113;

    static ON_CHANGE: OnceLock<fn()> = OnceLock::new();

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn find_watcher() -> isize {
        let class = wide(WATCH_CLASS);
        unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) }
    }

    extern "system" fn watch_proc(h: isize, msg: u32, w: usize, l: isize) -> isize {
        unsafe {
            match msg {
                // llegan varios avisos seguidos: se espera a que Windows termine de acomodarse
                WM_DISPLAYCHANGE => {
                    SetTimer(h, 1, 3000, 0);
                }
                WM_TIMER => {
                    KillTimer(h, 1);
                    if let Some(f) = ON_CHANGE.get() {
                        f();
                    }
                }
                WM_CLOSE => {
                    DestroyWindow(h);
                }
                WM_DESTROY => PostQuitMessage(0),
                _ => return DefWindowProcW(h, msg, w, l),
            }
        }
        0
    }

    /// Llama a `on_change` al empezar y tras cada cambio de pantalla. Bloquea hasta `stop_watcher`.
    pub fn watch_display(on_change: fn()) {
        if find_watcher() != 0 {
            return;
        }
        let _ = ON_CHANGE.set(on_change);
        let name = wide(WATCH_CLASS);
        // `name` vive mientras dura la ventana
        let class = WndClass { style: 0, proc: watch_proc, class_extra: 0, window_extra: 0, instance: 0, icon: 0, cursor: 0, background: 0, menu_name: std::ptr::null(), class_name: name.as_ptr() };
        unsafe {
            RegisterClassW(&class);
            // ventana oculta de nivel superior: las de "solo mensajes" no reciben WM_DISPLAYCHANGE
            let h = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 0, 0, 0, 0, 0, 0);
            if h == 0 {
                return;
            }
            on_change();
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        }
    }

    pub fn stop_watcher() {
        let h = find_watcher();
        if h != 0 {
            unsafe {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
        }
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
    pub fn watch_display(on_change: fn()) {
        on_change();
    }
    pub fn stop_watcher() {}
    pub fn pick_image() -> Option<std::path::PathBuf> {
        None
    }
    #[repr(C)]
    struct WndClass {
        style: u32,
        proc: extern "system" fn(isize, u32, usize, isize) -> isize,
        class_extra: i32,
        window_extra: i32,
        instance: isize,
        icon: isize,
        cursor: isize,
        background: isize,
        menu_name: *const u16,
        class_name: *const u16,
    }

    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt_x: i32,
        pt_y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(class: *const WndClass) -> u16;
        #[allow(clippy::too_many_arguments)]
        fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, instance: isize, param: isize) -> isize;
        fn DefWindowProcW(h: isize, msg: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, h: isize, min: u32, max: u32) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn SetTimer(h: isize, id: usize, ms: u32, f: isize) -> usize;
        fn KillTimer(h: isize, id: usize) -> i32;
        fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        fn PostMessageW(h: isize, msg: u32, w: usize, l: isize) -> i32;
        fn DestroyWindow(h: isize) -> i32;
        fn PostQuitMessage(code: i32);
    }

    const WATCH_CLASS: &str = "SuperWallpaperWatch";
    const WM_DESTROY: u32 = 0x02;
    const WM_CLOSE: u32 = 0x10;
    const WM_DISPLAYCHANGE: u32 = 0x7E;
    const WM_TIMER: u32 = 0x113;

    static ON_CHANGE: OnceLock<fn()> = OnceLock::new();

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn find_watcher() -> isize {
        let class = wide(WATCH_CLASS);
        unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) }
    }

    extern "system" fn watch_proc(h: isize, msg: u32, w: usize, l: isize) -> isize {
        unsafe {
            match msg {
                // llegan varios avisos seguidos: se espera a que Windows termine de acomodarse
                WM_DISPLAYCHANGE => {
                    SetTimer(h, 1, 3000, 0);
                }
                WM_TIMER => {
                    KillTimer(h, 1);
                    if let Some(f) = ON_CHANGE.get() {
                        f();
                    }
                }
                WM_CLOSE => {
                    DestroyWindow(h);
                }
                WM_DESTROY => PostQuitMessage(0),
                _ => return DefWindowProcW(h, msg, w, l),
            }
        }
        0
    }

    /// Llama a `on_change` al empezar y tras cada cambio de pantalla. Bloquea hasta `stop_watcher`.
    pub fn watch_display(on_change: fn()) {
        if find_watcher() != 0 {
            return;
        }
        let _ = ON_CHANGE.set(on_change);
        let name = wide(WATCH_CLASS);
        // `name` vive mientras dura la ventana
        let class = WndClass { style: 0, proc: watch_proc, class_extra: 0, window_extra: 0, instance: 0, icon: 0, cursor: 0, background: 0, menu_name: std::ptr::null(), class_name: name.as_ptr() };
        unsafe {
            RegisterClassW(&class);
            // ventana oculta de nivel superior: las de "solo mensajes" no reciben WM_DISPLAYCHANGE
            let h = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 0, 0, 0, 0, 0, 0);
            if h == 0 {
                return;
            }
            on_change();
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        }
    }

    pub fn stop_watcher() {
        let h = find_watcher();
        if h != 0 {
            unsafe {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
        }
    }

    pub fn set_span_wallpaper(path: &Path) -> Result<(), String> {
        println!("(simulado fuera de Windows) fondo generado en {}", path.display());
        Ok(())
    }
}

#[cfg(feature = "gui")]
pub use imp::pick_image;
pub use imp::{detect, dpi_aware, set_span_wallpaper, watch_display};
#[cfg(feature = "gui")]
pub use imp::stop_watcher;
