//! Records how the last run ended, so crashes outside Rust leave a trace.

use super::fecha;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT};

static ANTES: OnceLock<(PathBuf, String)> = OnceLock::new();

pub fn empezar(dir: &Path) {
    let r = dir.join("ultimo-cierre.txt");
    let antes = std::fs::read_to_string(&r).unwrap_or_else(|_| "no consta".into());
    let _ = ANTES.set((r, antes));
    apuntar("sin despedirse, abierto");
    unsafe {
        SetUnhandledExceptionFilter(Some(caida));
        #[cfg(feature = "wine")]
        if std::env::args().any(|a| a == "--caer") {
            std::ptr::null_mut::<u32>().wrapping_add(4).write_volatile(1);
        }
    }
}

pub fn apuntar(que: &str) {
    if let Some((r, _)) = ANTES.get() {
        let _ = std::fs::write(r, format!("{que}, {}", fecha(true)));
    }
}

pub fn informe() -> &'static str {
    ANTES.get().map_or("", |a| a.1.trim())
}

unsafe extern "system" fn caida(p: *const EXCEPTION_POINTERS) -> i32 {
    super::tareas::devolver_si_esta();
    if let Some(r) = p.as_ref().and_then(|p| p.ExceptionRecord.as_ref()) {
        let sitio = r.ExceptionAddress as usize;
        let (mut m, mut b) = (HMODULE::default(), [0u16; 260]);
        let banderas = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        let _ = GetModuleHandleExW(banderas, PCWSTR(sitio as *const u16), &mut m);
        let n = GetModuleFileNameW(Some(m), &mut b) as usize;
        let ruta = String::from_utf16_lossy(&b[..n.min(b.len())]);
        let nombre = ruta.rsplit('\\').next().unwrap_or("");
        apuntar(&format!("caída {:#x} en {nombre}+{:#x}", r.ExceptionCode.0, sitio.wrapping_sub(m.0 as usize)));
    }
    0
}
