//! Finds the desktop windows and hides or restores its icons.

use super::util::ancho;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::Graphics::Gdi::{RedrawWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE};
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn localizar() -> Option<(HWND, HWND)> {
    unsafe {
        let vista = |padre: HWND| {
            let v = FindWindowExW(Some(padre), None, w!("SHELLDLL_DefView"), PCWSTR::null()).ok()?;
            let l = FindWindowExW(Some(v), None, w!("SysListView32"), PCWSTR::null()).ok()?;
            Some((padre, l))
        };
        if let Some(r) = FindWindowW(w!("Progman"), PCWSTR::null()).ok().and_then(vista) {
            return Some(r);
        }
        let mut h = None;
        while let Ok(sig) = FindWindowExW(None, h, w!("WorkerW"), PCWSTR::null()) {
            if let Some(r) = vista(sig) {
                return Some(r);
            }
            h = Some(sig);
        }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeWindows {
    ALaVista,
    Ocultos,
    /// Since Windows 11 24H2 a fully hidden list makes the desktop cover live wallpapers.
    Transparentes,
}

pub fn todo_en_progman() -> bool {
    unsafe { FindWindowW(w!("Progman"), PCWSTR::null()) }.is_ok_and(|p| unsafe { GetWindowLongW(p, GWL_EXSTYLE) } as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0)
}

pub fn iconos() -> Option<DeWindows> {
    let (_, lista) = localizar()?;
    unsafe {
        if GetWindowLongW(lista, GWL_STYLE) as u32 & WS_VISIBLE.0 == 0 {
            return Some(DeWindows::Ocultos);
        }
        let (mut alfa, mut que) = (255, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
        let capa = GetWindowLongW(lista, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0;
        let transparente = capa && GetLayeredWindowAttributes(lista, None, Some(&mut alfa), Some(&mut que)).is_ok() && que.contains(LWA_ALPHA) && alfa == 0;
        Some(if transparente { DeWindows::Transparentes } else { DeWindows::ALaVista })
    }
}

pub fn iconos_visibles() -> bool {
    iconos() == Some(DeWindows::ALaVista)
}

pub fn poner_iconos(como: DeWindows) {
    let Some((_, lista)) = localizar() else { return };
    unsafe {
        let capa = (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as i32;
        let extra = GetWindowLongW(lista, GWL_EXSTYLE);
        match como {
            DeWindows::Transparentes => {
                SetWindowLongW(lista, GWL_EXSTYLE, extra | capa);
                if SetLayeredWindowAttributes(lista, COLORREF(0), 0, LWA_ALPHA).is_err() {
                    SetWindowLongW(lista, GWL_EXSTYLE, extra & !capa);
                    let _ = ShowWindowAsync(lista, SW_HIDE);
                    return;
                }
                let _ = ShowWindowAsync(lista, SW_SHOWNA);
            }
            DeWindows::Ocultos => {
                let _ = ShowWindowAsync(lista, SW_HIDE);
            }
            DeWindows::ALaVista => {
                let (mut color, mut alfa, mut que) = (COLORREF(0), 255, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
                if let Ok(vista) = GetParent(lista) {
                    if GetLayeredWindowAttributes(vista, Some(&mut color), Some(&mut alfa), Some(&mut que)).is_ok() && que.contains(LWA_ALPHA) && alfa == 0 {
                        let _ = SetLayeredWindowAttributes(vista, color, 255, que);
                    }
                }
                if extra & capa != 0 {
                    SetWindowLongW(lista, GWL_EXSTYLE, extra & !capa);
                    let _ = RedrawWindow(Some(lista), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
                }
                let _ = ShowWindowAsync(lista, SW_SHOWNA);
            }
        }
    }
}

pub fn mostrar_iconos(si: bool) {
    poner_iconos(if si { DeWindows::ALaVista } else { DeWindows::Ocultos });
}

pub fn tamano_icono() -> Option<i32> {
    use windows::core::Interface;
    use windows::Win32::System::Com::{CoCreateInstance, IServiceProvider, CLSCTX_ALL};
    use windows::Win32::System::Registry::*;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::*;
    let vivo = || -> windows::core::Result<i32> {
        unsafe {
            let v: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let mut h = 0;
            let vacio = VARIANT::default();
            let d = v.FindWindowSW(&vacio, &vacio, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
            let n: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
            let f: IFolderView2 = n.QueryActiveShellView()?.cast()?;
            let (mut modo, mut px) = (FOLDERVIEWMODE::default(), 0);
            f.GetViewModeAndIconSize(&mut modo, &mut px)?;
            Ok(px)
        }
    };
    let guardado = || {
        let (mut v, mut n) = (0u32, 4u32);
        let r = unsafe {
            let sub = ancho("Software\\Microsoft\\Windows\\Shell\\Bags\\1\\Desktop");
            RegGetValueW(HKEY_CURRENT_USER, &sub, w!("IconSize"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n))
        };
        r.is_ok().then_some(v as i32)
    };
    let posible = |px: &i32| (24..=256).contains(px);
    vivo().ok().filter(posible).or_else(|| guardado().filter(posible))
}

pub fn clase(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}

pub fn es_escritorio(h: HWND) -> bool {
    matches!(clase(h).as_str(), "Progman" | "WorkerW" | "SHELLDLL_DefView" | "SysListView32") && {
        let raiz = unsafe { GetAncestor(h, GA_ROOT) };
        matches!(clase(raiz).as_str(), "Progman" | "WorkerW")
    }
}

pub fn en_escritorio(h: HWND) -> bool {
    let raiz = unsafe { GetAncestor(h, GA_ROOT) };
    matches!(clase(if raiz.is_invalid() { h } else { raiz }).as_str(), "Progman" | "WorkerW" | "#32769")
}

fn cima() -> Option<HWND> {
    unsafe {
        let mut h = GetTopWindow(None);
        while let Ok(v) = h {
            if matches!(clase(v).as_str(), "Progman" | "WorkerW") && IsWindowVisible(v).as_bool() {
                let mut r = windows::Win32::Foundation::RECT::default();
                let _ = GetWindowRect(v, &mut r);
                if r.right - r.left > 400 && r.bottom - r.top > 300 {
                    return Some(v);
                }
            }
            h = GetWindow(v, GW_HWNDNEXT);
        }
    }
    localizar().map(|(e, _)| e)
}

pub fn invisible(h: HWND) -> bool {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    let mut oculta = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut oculta as *mut u32).cast(), 4);
    }
    oculta != 0
}

pub fn es_programa(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return false;
        }
        let mut r = windows::Win32::Foundation::RECT::default();
        let _ = GetWindowRect(h, &mut r);
        !invisible(h) && r.right - r.left > 60 && r.bottom - r.top > 60
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sitio {
    Bien,
    Tapada,
    SobrePrograma,
}

pub fn sitio(panel: HWND) -> Sitio {
    let Some(c) = cima() else { return Sitio::Bien };
    let nuestra = clase(panel);
    let mut sobre = false;
    unsafe {
        let mut h = GetWindow(panel, GW_HWNDNEXT);
        while let Ok(v) = h {
            if v == c {
                return if sobre { Sitio::SobrePrograma } else { Sitio::Bien };
            }
            sobre = sobre || (![nuestra.as_str(), "ParcelaVelo"].contains(&clase(v).as_str()) && es_programa(v));
            h = GetWindow(v, GW_HWNDNEXT);
        }
    }
    Sitio::Tapada
}

/// Just above the desktop and never topmost, so it doesn't cover games.
pub fn sobre_el_fondo(panel: HWND) {
    const COMO: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0 | SWP_NOOWNERZORDER.0);
    let siempre_visible = |h: HWND| unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 };
    let poner = |tras: HWND| unsafe {
        let _ = SetWindowPos(panel, Some(tras), 0, 0, 0, 0, COMO);
    };
    if siempre_visible(panel) {
        poner(HWND_NOTOPMOST);
    }
    let Some(c) = cima() else { return poner(HWND_BOTTOM) };
    let mut encima = unsafe { GetWindow(c, GW_HWNDPREV) };
    let nuestra = clase(panel);
    while let Ok(v) = encima {
        if v != panel && clase(v) != nuestra && unsafe { IsWindowVisible(v) }.as_bool() {
            break;
        }
        encima = unsafe { GetWindow(v, GW_HWNDPREV) };
    }
    match encima {
        Ok(e) if !siempre_visible(e) => poner(e),
        _ => {
            poner(HWND_TOPMOST);
            poner(HWND_NOTOPMOST);
        }
    }
}

pub fn fondos() -> Vec<String> {
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
    let mut v: Vec<String> = Vec::new();
    unsafe {
        let texto = |p: windows::core::PWSTR| {
            let t = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            t
        };
        if let Ok(d) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) {
            for i in 0..d.GetMonitorDevicePathCount().unwrap_or(0) {
                let Ok(id) = d.GetMonitorDevicePathAt(i).map(texto) else { continue };
                v.extend(d.GetWallpaper(&ancho(&id)).map(texto).ok());
            }
        }
        let mut b = [0u16; 512];
        if SystemParametersInfoW(SPI_GETDESKWALLPAPER, b.len() as u32, Some(b.as_mut_ptr().cast()), Default::default()).is_ok() {
            v.push(super::util::de_z(&b));
        }
    }
    v.retain(|r| !r.is_empty());
    v
}

pub fn color_liso() -> u32 {
    let c = unsafe { windows::Win32::Graphics::Gdi::GetSysColor(windows::Win32::Graphics::Gdi::COLOR_BACKGROUND) };
    0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | c >> 16 & 255
}

pub fn arranque(activar: bool) -> bool {
    use windows::Win32::System::Registry::*;
    let Ok(exe) = std::env::current_exe() else { return false };
    let orden = super::util::z(&format!("\"{}\" --inicio", exe.display()));
    unsafe {
        let mut k = HKEY::default();
        let sub = ancho("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        if RegCreateKeyW(HKEY_CURRENT_USER, &sub, &mut k).is_err() {
            return false;
        }
        let _ = RegDeleteValueW(k, w!("Parcela"));
        let r = if activar {
            let datos = std::slice::from_raw_parts(orden.as_ptr().cast::<u8>(), orden.len() * 2);
            RegSetValueExW(k, w!("Desktyle"), None, REG_SZ, Some(datos)).is_ok()
        } else {
            let _ = RegDeleteValueW(k, w!("Desktyle"));
            true
        };
        let _ = RegCloseKey(k);
        r
    }
}
