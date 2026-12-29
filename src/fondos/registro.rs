//! Writes `fondos.txt`, only next to an `actualizacion` folder.

use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    static ULTIMO: RefCell<String> = const { RefCell::new(String::new()) };
}

fn archivo() -> Option<PathBuf> {
    let base = std::env::current_exe().ok()?.parent()?.parent()?.to_path_buf();
    base.join("actualizacion").is_dir().then(|| base.join("fondos.txt"))
}

pub fn apuntar(t: String) {
    let Some(a) = archivo() else { return };
    if ULTIMO.with(|u| *u.borrow() == t) {
        return;
    }
    let mucho = std::fs::metadata(&a).is_ok_and(|m| m.len() > 60_000);
    let f = std::fs::OpenOptions::new().create(true).write(true).append(!mucho).truncate(mucho).open(a);
    if let Ok(mut f) = f {
        let _ = f.write_all(format!("{} {t}\r\n", std::process::id()).as_bytes());
    }
    ULTIMO.with(|u| *u.borrow_mut() = t);
}

pub fn clase(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}

fn ventana(h: HWND) -> String {
    let mut r = RECT::default();
    let (estilo, extra) = unsafe {
        let _ = GetWindowRect(h, &mut r);
        (GetWindowLongW(h, GWL_STYLE) as u32, GetWindowLongW(h, GWL_EXSTYLE) as u32)
    };
    let se_ve = unsafe { IsWindowVisible(h).as_bool() };
    let mut alfa = 255;
    if extra & WS_EX_LAYERED.0 != 0 {
        let _ = unsafe { GetLayeredWindowAttributes(h, None, Some(&mut alfa), None) };
    }
    format!("{} {:?} {estilo:08X} {extra:08X} alfa {alfa} {} [{},{},{},{}]", clase(h), h.0, if se_ve { "visible" } else { "oculta" }, r.left, r.top, r.right, r.bottom)
}

pub fn escritorio() {
    unsafe extern "system" fn una(h: HWND, _: LPARAM) -> BOOL {
        if matches!(clase(h).as_str(), "Progman" | "WorkerW") {
            apuntar(format!("  {}", ventana(h)));
            let mut hija = GetWindow(h, GW_CHILD);
            while let Ok(v) = hija {
                apuntar(format!("    {}", ventana(v)));
                let mut nieta = GetWindow(v, GW_CHILD);
                while let Ok(n) = nieta {
                    apuntar(format!("      {}", ventana(n)));
                    nieta = GetWindow(n, GW_HWNDNEXT);
                }
                hija = GetWindow(v, GW_HWNDNEXT);
            }
        }
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(una), LPARAM(0));
    }
}
