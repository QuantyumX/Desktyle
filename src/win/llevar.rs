//! Moves a container or widget without holding the button: it follows the mouse until the next click.

use super::con;
use super::util::cursor;
use crate::geometria::{Bordes, Rect};
use std::cell::Cell;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: windows::core::PCWSTR = w!("ParcelaLlevar");

#[derive(Clone, Copy)]
struct Llevada {
    id: u32,
    /// From the mouse to the corner.
    desde: (i32, i32),
}

thread_local!(static LLEVADA: Cell<Option<Llevada>> = const { Cell::new(None) });

pub fn empezar(id: u32) {
    let c = cursor();
    let Some(Some(r)) = con(|a| a.panel(id).map(|p| p.marco)) else { return };
    // From the menu the mouse may be outside, so it is picked up by the nearest point.
    let dentro = |v: i32, desde: i32, largo: i32| (v - desde).clamp(largo.min(16), (largo - 16).max(1));
    LLEVADA.set(Some(Llevada { id, desde: (dentro(c.x, r.x, r.w), dentro(c.y, r.y, r.h)) }));
    unsafe {
        let m = |i| GetSystemMetrics(i);
        let estilo = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        let sitio = Rect::new(m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN), m(SM_CXVIRTUALSCREEN), m(SM_CYVIRTUALSCREEN));
        let Ok(velo) = CreateWindowExW(estilo, CLASE, w!("Desktyle"), WS_POPUP, sitio.x, sitio.y, sitio.w, sitio.h, None, None, None, None) else {
            LLEVADA.set(None);
            return;
        };
        // Almost invisible: with nothing at all, clicks would go through it.
        let _ = SetLayeredWindowAttributes(velo, COLORREF(0), 1, LWA_ALPHA);
        let _ = ShowWindow(velo, SW_SHOW);
        let _ = SetForegroundWindow(velo);
        let _ = SetFocus(Some(velo));
    }
    seguir();
}

fn seguir() {
    let Some(l) = LLEVADA.get() else { return };
    let c = cursor();
    con(|a| {
        if let Some(i) = a.paneles.iter().position(|p| p.id == l.id) {
            let r = Rect { x: c.x - l.desde.0, y: c.y - l.desde.1, ..a.paneles[i].marco };
            a.mover(i, r, Bordes::TODOS);
        }
    });
}

fn acabar(velo: HWND, dejar: bool) {
    let Some(l) = LLEVADA.take() else { return };
    unsafe {
        let _ = DestroyWindow(velo);
    }
    con(|a| {
        if let Some(i) = a.paneles.iter().position(|p| p.id == l.id) {
            if dejar {
                a.fijar_sitio(i, Bordes::TODOS);
            } else {
                a.situar(i);
                a.pintar(i);
            }
        }
    });
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(None, IDC_SIZEALL).ok());
            return LRESULT(1);
        }
        WM_MOUSEMOVE => seguir(),
        WM_LBUTTONUP => {
            seguir();
            acabar(h, true);
        }
        WM_RBUTTONUP => acabar(h, false),
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => acabar(h, false),
        WM_KILLFOCUS => acabar(h, false),
        WM_ERASEBKGND => return LRESULT(1),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
