//! Effects on other programs' windows: border color, dimming and transparency.

use super::util::virtual_;
use super::{con, escritorio, App};
use crate::color::Color;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaVelo");
const T_FUNDIDO: usize = 1;
const FUNDIDO: f32 = 0.18;
const DE_WINDOWS: u32 = 0xFFFF_FFFF;

static MOVIENDO: AtomicIsize = AtomicIsize::new(0);

#[derive(Default)]
pub struct Ventanas {
    con_borde: Option<HWND>,
    velo: Option<HWND>,
    opacidad: f32,
    meta: f32,
    cuadro: Option<Instant>,
    gancho: Option<HWINEVENTHOOK>,
}

fn borde(h: HWND, c: u32) {
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, (&c as *const u32).cast(), 4);
    }
}

fn numero(c: Color) -> u32 {
    c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16
}

pub fn en_uso() -> Option<HWND> {
    let f = unsafe { GetForegroundWindow() };
    let del_sistema = |c: &str| matches!(c, "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "ParcelaInicio" | "ParcelaDock");
    (!f.is_invalid() && !escritorio::es_escritorio(f) && escritorio::es_programa(f) && !del_sistema(&escritorio::clase(f))).then_some(f)
}

fn siempre_visible(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

impl App {
    pub fn ventanas_al_dia(&mut self) {
        let c = self.cfg.efectos().clone();
        self.escuchar_movimiento(c.mover);
        let v = &mut self.ventanas;
        if !c.borde && !c.atenuar && v.con_borde.is_none() && v.velo.is_none() {
            return;
        }
        let f = en_uso();
        if v.con_borde != f.filter(|_| c.borde) {
            v.con_borde.take().into_iter().for_each(|h| borde(h, DE_WINDOWS));
        }
        if let Some(h) = f.filter(|_| c.borde) {
            v.con_borde = Some(h);
            self.ventanas_color();
        }
        self.velo(f.filter(|h| c.atenuar && !siempre_visible(*h) && !super::barra::llena(*h)));
    }

    pub fn ventanas_color(&mut self) {
        let c = &self.cfg.efectos();
        let Some(h) = self.ventanas.con_borde else { return };
        if c.borde_vivo {
            let t = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } % 12_000;
            borde(h, numero(Color::de_hsv(t as f32 * 0.03, 0.75, 1.)));
            self.temporizador(super::T_BORDE, 100);
        } else {
            borde(h, numero(c.borde_color));
        }
    }

    fn velo(&mut self, delante: Option<HWND>) {
        let v = &mut self.ventanas;
        v.meta = if delante.is_some() { self.cfg.efectos().cuanto.clamp(5, 90) as f32 / 100. } else { 0. };
        if delante.is_some() && v.velo.is_none() {
            let e = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            v.velo = unsafe { CreateWindowExW(e, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).ok() };
            (v.opacidad, v.cuadro) = (0., None);
        }
        let Some(h) = v.velo else { return };
        unsafe {
            if let Some(d) = delante {
                let r = virtual_();
                let _ = SetWindowPos(h, Some(d), r.x, r.y, r.w, r.h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER);
            }
            super::reloj::poner(h, T_FUNDIDO);
        }
        self.velo_cuadro();
    }

    fn velo_cuadro(&mut self) {
        let v = &mut self.ventanas;
        let Some(h) = v.velo else { return };
        super::reloj::visto(h, T_FUNDIDO);
        let ahora = Instant::now();
        let paso = v.cuadro.map_or(0.016, |t| (ahora - t).as_secs_f32().min(0.05)) / FUNDIDO;
        let dif = v.meta - v.opacidad;
        v.opacidad += dif.clamp(-paso, paso);
        v.cuadro = Some(ahora);
        unsafe {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), (v.opacidad * 255.) as u8, LWA_ALPHA);
            if (v.meta - v.opacidad).abs() < 0.001 {
                super::reloj::quitar(h, T_FUNDIDO);
                v.cuadro = None;
                if v.meta == 0. {
                    v.velo = None;
                    let _ = DestroyWindow(h);
                }
            }
        }
    }

    fn escuchar_movimiento(&mut self, si: bool) {
        let g = &mut self.ventanas.gancho;
        if si && g.is_none() {
            let h = unsafe { SetWinEventHook(EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND, None, Some(al_mover), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
            *g = (!h.is_invalid()).then_some(h);
        } else if !si {
            if let Some(h) = g.take() {
                unsafe {
                    let _ = UnhookWinEvent(h);
                }
                devolver();
            }
        }
    }

    pub fn ventanas_quitar(&mut self) {
        self.ventanas.con_borde.take().into_iter().for_each(|h| borde(h, DE_WINDOWS));
        self.escuchar_movimiento(false);
        if let Some(h) = self.ventanas.velo.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }
}

pub fn devolver() {
    let h = HWND(MOVIENDO.swap(0, Ordering::Relaxed) as *mut _);
    if !h.is_invalid() {
        unsafe {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) & !(WS_EX_LAYERED.0 as i32));
        }
    }
}

unsafe extern "system" fn al_mover(_: HWINEVENTHOOK, evento: u32, h: HWND, objeto: i32, _: i32, _: u32, _: u32) {
    if objeto != 0 {
        return;
    }
    devolver();
    if evento != EVENT_SYSTEM_MOVESIZESTART {
        return;
    }
    let estilo = GetWindowLongW(h, GWL_EXSTYLE);
    if estilo as u32 & WS_EX_LAYERED.0 != 0 {
        return;
    }
    let Some(cuanta) = con(|a| a.cfg.efectos().mover_opacidad.clamp(20, 100)) else { return };
    MOVIENDO.store(h.0 as isize, Ordering::Relaxed);
    SetWindowLongW(h, GWL_EXSTYLE, estilo | WS_EX_LAYERED.0 as i32);
    let _ = SetLayeredWindowAttributes(h, COLORREF(0), (cuanta * 255 / 100) as u8, LWA_ALPHA);
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => {
            con(|a| a.velo_cuadro());
            LRESULT(0)
        }
        WM_ERASEBKGND => {
            use windows::Win32::Graphics::Gdi::{FillRect, GetStockObject, BLACK_BRUSH, HBRUSH, HDC};
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            FillRect(HDC(wp.0 as *mut _), &r, HBRUSH(GetStockObject(BLACK_BRUSH).0));
            LRESULT(1)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
