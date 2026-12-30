//! Windows API helpers.

use crate::geometria::Rect;
use crate::idioma::t;
use windows::core::{BOOL, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn ancho(t: &str) -> HSTRING {
    HSTRING::from(t)
}

pub fn z(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}

pub fn de_z(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}

pub fn copiar_z(destino: &mut [u16], t: &str) {
    let n = destino.len() - 1;
    let v: Vec<u16> = t.encode_utf16().take(n).collect();
    destino[..v.len()].copy_from_slice(&v);
    destino[v.len()] = 0;
}

pub fn cursor() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}

pub fn punto(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}

pub struct Bufer {
    pub dc: HDC,
    bmp: HBITMAP,
    antes: HGDIOBJ,
    px: *mut u32,
    pub w: i32,
    pub h: i32,
}

impl Bufer {
    pub fn nuevo(w: i32, h: i32) -> Option<Bufer> {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            let info = BITMAPINFO { bmiHeader: cabecera(w, h), ..Default::default() };
            let dc = CreateCompatibleDC(None);
            let mut px = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut px, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let antes = SelectObject(dc, bmp.into());
            Some(Bufer { dc, bmp, antes, px: px.cast(), w, h })
        }
    }

    pub fn copia(&self) -> Option<Bufer> {
        let c = Bufer::nuevo(self.w, self.h)?;
        unsafe { BitBlt(c.dc, 0, 0, self.w, self.h, Some(self.dc), 0, 0, SRCCOPY).ok()? };
        Some(c)
    }

    pub fn px(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.px, (self.w * self.h) as usize)
        }
    }
}

impl Drop for Bufer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.antes);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub fn cabecera(w: i32, h: i32) -> BITMAPINFOHEADER {
    BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: -h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub nombre: String,
    pub area: Rect,
    pub entera: Rect,
    pub escala: f32,
    pub principal: bool,
}

pub fn de_rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

pub fn virtual_() -> Rect {
    let m = |i| unsafe { GetSystemMetrics(i) };
    Rect::new(m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN), m(SM_CXVIRTUALSCREEN), m(SM_CYVIRTUALSCREEN))
}

pub fn monitores() -> Vec<Monitor> {
    unsafe extern "system" fn uno(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let lista = &mut *(l.0 as *mut Vec<Monitor>);
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, &mut i as *mut _ as *mut MONITORINFO).as_bool() {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            lista.push(Monitor {
                nombre: de_z(&i.szDevice),
                area: de_rect(i.monitorInfo.rcWork),
                entera: de_rect(i.monitorInfo.rcMonitor),
                escala: x as f32 / 96.,
                principal: i.monitorInfo.dwFlags & 1 != 0,
            });
        }
        true.into()
    }
    let mut v: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(uno), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| !m.principal);
    if v.is_empty() {
        v.push(Monitor { nombre: String::new(), area: Rect::new(0, 0, 1280, 720), entera: Rect::new(0, 0, 1280, 720), escala: 1., principal: true });
    }
    v
}

pub fn aviso(titulo: &str, texto: &str) {
    unsafe {
        MessageBoxW(None, &ancho(t(texto)), &ancho(t(titulo)), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND);
    }
}

pub fn preguntar(titulo: &str, texto: &str) -> bool {
    unsafe { MessageBoxW(None, &ancho(t(texto)), &ancho(t(titulo)), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) == IDYES }
}

/// Only moves or shows the window if needed: each move makes Windows bring back a hidden pointer.
pub unsafe fn poner_capa(h: HWND, r: Rect, origen: (i32, i32), dc: HDC, alfa: u8) {
    poner_capa_quieta(h, r, origen, dc, alfa);
    if !IsWindowVisible(h).as_bool() {
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    }
}

pub unsafe fn poner_capa_quieta(h: HWND, r: Rect, origen: (i32, i32), dc: HDC, alfa: u8) {
    if !super::animar::volando(h, r, || copia(dc, r.w, r.h)) && !super::animar::recoger(h, r, || pixeles(dc, r.w, r.h)) {
        poner_capa_ya(h, r, origen, dc, alfa);
    }
}

pub fn en_mapa(w: i32, h: i32, px: &[u32]) -> Option<Bufer> {
    let mut b = Bufer::nuevo(w, h).filter(|b| (b.w * b.h) as usize == px.len())?;
    b.px().copy_from_slice(px);
    Some(b)
}

fn copia(dc: HDC, w: i32, h: i32) -> Option<Bufer> {
    let b = Bufer::nuevo(w, h)?;
    unsafe { BitBlt(b.dc, 0, 0, w, h, Some(dc), 0, 0, SRCCOPY).ok()? };
    Some(b)
}

fn pixeles(dc: HDC, w: i32, h: i32) -> Vec<u32> {
    copia(dc, w, h).map_or(vec![], |mut b| b.px().to_vec())
}

pub unsafe fn poner_capa_ya(h: HWND, r: Rect, origen: (i32, i32), dc: HDC, alfa: u8) {
    let mut a = RECT::default();
    let _ = GetWindowRect(h, &mut a);
    let punto = POINT { x: r.x - origen.0, y: r.y - origen.1 };
    let mover = (a.left, a.top) != (r.x, r.y);
    let mezcla = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: alfa, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
    let _ = UpdateLayeredWindow(h, None, mover.then_some(&punto as *const _), Some(&SIZE { cx: r.w, cy: r.h }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&mezcla), ULW_ALPHA);
}

/// The first program running with one of these file names, in lower case.
pub fn programa_abierto(nombres: &[&str]) -> Option<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let lista = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut sigue = Process32FirstW(lista, &mut p).is_ok();
        let mut cual = None;
        while sigue && cual.is_none() {
            cual = nombres.contains(&de_z(&p.szExeFile).to_lowercase().as_str()).then_some(p.th32ProcessID);
            sigue = Process32NextW(lista, &mut p).is_ok();
        }
        let _ = windows::Win32::Foundation::CloseHandle(lista);
        cual
    }
}
