//! Creates a container by drawing it on the desktop.

use super::util::{cursor, monitores, poner_capa_ya, Bufer};
use super::{con, panel};
use crate::geometria::Rect;
use crate::lienzo::Lienzo;
use std::cell::Cell;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: windows::core::PCWSTR = w!("ParcelaTrazar");

thread_local! {
    static INICIO: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static MUESTRA: Cell<Option<HWND>> = const { Cell::new(None) };
    static AL_ACABAR: Cell<Option<fn(Rect)>> = const { Cell::new(None) };
}

pub fn empezar(al_acabar: fn(Rect)) {
    AL_ACABAR.set(Some(al_acabar));
    INICIO.set(None);
    unsafe {
        let m = |i| GetSystemMetrics(i);
        let Ok(h) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            CLASE,
            w!("Dibuja el contenedor"),
            WS_POPUP,
            m(SM_XVIRTUALSCREEN),
            m(SM_YVIRTUALSCREEN),
            m(SM_CXVIRTUALSCREEN),
            m(SM_CYVIRTUALSCREEN),
            None,
            None,
            None,
            None,
        ) else {
            return;
        };
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 120, LWA_ALPHA);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let _ = SetFocus(Some(h));
    }
}

/// The container as it will look, over the veil.
unsafe fn mostrar(velo: HWND, r: Rect) {
    if r.w < 8 || r.h < 8 {
        return;
    }
    let nueva = || CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, w!("Static"), None, WS_POPUP, r.x, r.y, 1, 1, Some(velo), None, None, None).ok();
    let Some(h) = MUESTRA.get().or_else(nueva) else { return };
    MUESTRA.set(Some(h));
    let Some(mut b) = Bufer::nuevo(r.w, r.h) else { return };
    let dc = b.dc;
    let hay = con(|a| {
        let m = a.monitores.iter().find(|m| m.area.contiene(r.x, r.y)).unwrap_or(&a.monitores[0]);
        let (e, todo) = (&a.cfg.estilo, Rect::new(0, 0, r.w, r.h));
        let mut l = Lienzo::nuevo(r.w, r.h, b.px());
        panel::marco(&mut l, todo, e, m.escala, false);
        l.contorno(todo, e.redondeo as f32 * m.escala, 2. * m.escala, e.acento.toque(), 255);
    });
    if hay.is_some() {
        poner_capa_ya(h, r, (0, 0), dc, 255);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    }
}

fn entre(a: (i32, i32), b: (i32, i32)) -> Rect {
    Rect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs())
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let c = cursor();
    let fin = |r: Option<Rect>| {
        INICIO.set(None);
        let f = AL_ACABAR.take();
        let _ = ReleaseCapture();
        MUESTRA.take().into_iter().for_each(|v| drop(DestroyWindow(v)));
        let _ = DestroyWindow(h);
        if let (Some(f), Some(r)) = (f, r) {
            f(r);
        }
    };
    match m {
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(None, IDC_CROSS).ok());
            return LRESULT(1);
        }
        WM_LBUTTONDOWN => {
            INICIO.set(Some((c.x, c.y)));
            SetCapture(h);
        }
        WM_MOUSEMOVE => INICIO.get().into_iter().for_each(|i| mostrar(h, entre(i, (c.x, c.y)))),
        WM_LBUTTONUP => {
            if let Some(i) = INICIO.get() {
                let r = entre(i, (c.x, c.y));
                fin(Some(if r.w < 30 || r.h < 30 { Rect::new(i.0, i.1, 340, 240) } else { r }));
            }
        }
        WM_RBUTTONUP => fin(None),
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => fin(None),
        WM_KILLFOCUS if INICIO.get().is_none() && AL_ACABAR.get().is_some() => fin(None),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let (w, al) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let (ox, oy) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let mem = CreateCompatibleDC(Some(dc));
            let bmp = CreateCompatibleBitmap(dc, w, al);
            let antes = SelectObject(mem, bmp.into());
            let pintar = |r: &RECT, c: u32| {
                let b = CreateSolidBrush(COLORREF(c));
                FillRect(mem, r, b);
                let _ = DeleteObject(b.into());
            };
            pintar(&RECT { left: 0, top: 0, right: w, bottom: al }, 0x1C1410);
            let mut t: Vec<u16> = crate::idioma::t("Dibuja el contenedor con el ratón. Esc para cancelar.").encode_utf16().collect();
            let a = monitores()[0].area;
            let mut r = RECT { left: a.x - ox, top: a.y - oy + 40, right: a.der() - ox, bottom: a.y - oy + 120 };
            let f = CreateFontW(-26, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
            let fa = SelectObject(mem, f.into());
            SetTextColor(mem, COLORREF(0xFFFFFF));
            SetBkMode(mem, TRANSPARENT);
            DrawTextW(mem, &mut t, &mut r, DT_CENTER);
            SelectObject(mem, fa);
            let _ = DeleteObject(f.into());
            let _ = BitBlt(dc, 0, 0, w, al, Some(mem), 0, 0, SRCCOPY);
            SelectObject(mem, antes);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            let _ = EndPaint(h, &ps);
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
