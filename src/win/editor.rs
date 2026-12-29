//! Floating text box.

use super::modo;
use super::util::{ancho, copiar_z};
use crate::geometria::Rect;
use std::cell::{Cell, RefCell};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::{EM_LIMITTEXT, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

type AlCerrar = Box<dyn FnOnce(Option<String>)>;
type AlEscribir = Box<dyn Fn(&str)>;

thread_local! {
    static ACTUAL: RefCell<Option<(HWND, HFONT, AlCerrar)>> = const { RefCell::new(None) };
    static VIVO: RefCell<Option<(AlEscribir, String)>> = const { RefCell::new(None) };
    static INTRO: Cell<bool> = const { Cell::new(false) };
    static VARIAS: Cell<bool> = const { Cell::new(false) };
}

pub fn abierto() -> bool {
    ACTUAL.with_borrow(|a| a.is_some())
}

pub fn abrir(r: Rect, texto: &str, px: i32, al_aceptar: impl FnOnce(String) + 'static) {
    abrir_con(r, texto, px, 0, |t| {
        if let Some(t) = t {
            al_aceptar(t)
        }
    })
}

pub fn abrir_clave(r: Rect, px: i32, al_aceptar: impl FnOnce(String) + 'static) {
    abrir_con(r, "", px, ES_PASSWORD, |t| {
        if let Some(t) = t {
            al_aceptar(t)
        }
    })
}

pub fn abrir_largo(r: Rect, texto: &str, px: i32, maximo: usize, al_cerrar: impl FnOnce(String) + 'static) {
    abrir_con(r, &texto.replace('\n', "\r\n"), px, ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN, |t| al_cerrar(t.unwrap_or_default().replace("\r\n", "\n")));
    VARIAS.set(true);
    ACTUAL.with(|a| {
        if let Some((h, ..)) = *a.borrow() {
            unsafe {
                SendMessageW(h, EM_LIMITTEXT, Some(WPARAM(maximo)), None);
                SendMessageW(h, EM_SETSEL, Some(WPARAM(i32::MAX as usize)), Some(LPARAM(i32::MAX as isize)));
            }
        }
    });
}

pub fn abrir_vivo(r: Rect, px: i32, al_escribir: impl Fn(&str) + 'static, al_cerrar: impl FnOnce(bool) + 'static) {
    abrir_con(r, "", px, 0, |t| al_cerrar(t.is_some() && INTRO.get()));
    VIVO.with(|v| *v.borrow_mut() = Some((Box::new(al_escribir), String::new())));
}

fn escrito(h: HWND) -> String {
    unsafe {
        let mut b = vec![0u16; GetWindowTextLengthW(h) as usize + 1];
        GetWindowTextW(h, &mut b);
        super::util::de_z(&b)
    }
}

fn avisar_si_cambia(h: HWND) {
    let Some((f, antes)) = VIVO.with(|v| v.borrow_mut().take()) else { return };
    let ahora = escrito(h);
    if ahora != antes {
        f(&ahora);
    }
    if ACTUAL.with(|a| a.borrow().is_some()) {
        VIVO.with(|v| *v.borrow_mut() = Some((f, ahora)));
    }
}

fn abrir_con(r: Rect, texto: &str, px: i32, mas: i32, al_cerrar: impl FnOnce(Option<String>) + 'static) {
    cerrar(false);
    INTRO.set(false);
    VARIAS.set(false);
    let solo_una = if mas & ES_MULTILINE == 0 { ES_AUTOHSCROLL } else { 0 };
    unsafe {
        let Ok(h) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("EDIT"),
            &ancho(texto),
            WS_POPUP | WS_BORDER | WINDOW_STYLE((solo_una | mas) as u32),
            r.x,
            r.y,
            r.w.max(120),
            r.h.max(px + 10),
            super::con(|a| a.hwnd),
            None,
            None,
            None,
        ) else {
            return;
        };
        let mut f = LOGFONTW { lfHeight: -px, lfCharSet: DEFAULT_CHARSET, lfQuality: CLEARTYPE_QUALITY, ..Default::default() };
        copiar_z(&mut f.lfFaceName, "Segoe UI");
        let fuente = CreateFontIndirectW(&f);
        SendMessageW(h, WM_SETFONT, Some(WPARAM(fuente.0 as usize)), Some(LPARAM(1)));
        SendMessageW(h, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        let _ = SetWindowSubclass(h, Some(teclas), 1, 0);
        ACTUAL.with(|a| *a.borrow_mut() = Some((h, fuente, Box::new(al_cerrar))));
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let _ = SetFocus(Some(h));
    }
}

pub unsafe fn colores(dc: HDC) -> LRESULT {
    let (texto, fondo) = if modo::oscuro() { (0xF3ECEA, 0x3D312D) } else { (0x281F1C, 0xFFFFFF) };
    SetTextColor(dc, COLORREF(texto));
    SetBkColor(dc, COLORREF(fondo));
    SetDCBrushColor(dc, COLORREF(fondo));
    LRESULT(GetStockObject(DC_BRUSH).0 as isize)
}

fn cerrar(aceptar: bool) {
    let Some((h, fuente, f)) = ACTUAL.with(|a| a.borrow_mut().take()) else { return };
    VIVO.with(|v| v.borrow_mut().take());
    let texto = escrito(h);
    unsafe {
        let _ = DestroyWindow(h);
        let _ = DeleteObject(fuente.into());
    }
    f(aceptar.then_some(texto));
}

unsafe extern "system" fn teclas(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_KEYDOWN if wp.0 == VK_RETURN.0 as usize && !VARIAS.get() => {
            INTRO.set(true);
            cerrar(true);
            return LRESULT(0);
        }
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => {
            cerrar(VARIAS.get());
            return LRESULT(0);
        }
        WM_CHAR if wp.0 == 13 && !VARIAS.get() || wp.0 == 27 => return LRESULT(0),
        WM_KILLFOCUS => {
            let _ = PostMessageW(Some(h), WM_APP, WPARAM(0), LPARAM(0));
        }
        WM_APP => {
            cerrar(true);
            return LRESULT(0);
        }
        _ => {}
    }
    let r = DefSubclassProc(h, m, wp, lp);
    if matches!(m, WM_CHAR | WM_KEYDOWN | WM_PASTE | WM_CUT | WM_UNDO | WM_CLEAR) {
        avisar_si_cambia(h);
    }
    r
}
