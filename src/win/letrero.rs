//! Tooltip, shared by the whole program.

use super::texto::Tipo;
use super::util::*;
use super::{modo, App, T_LETRERO};
use crate::transicion::RAPIDO;
use crate::color::Color;
use crate::geometria::{esc, Rect};
use crate::lienzo::Lienzo;
use crate::modelo::Alineacion;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaLetrero");
pub const ESPERA: u32 = 2000;
const MIRAR: u32 = 100;

#[derive(Default)]
pub struct Letrero {
    hwnd: Option<HWND>,
    de: Option<(isize, String)>,
}

impl Letrero {
    pub fn a_la_vista(&self, en: HWND) -> bool {
        self.hwnd.is_some() && self.de.as_ref().is_some_and(|d| d.0 == en.0 as isize)
    }
}

fn pulsado() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().filter(|k| unsafe { GetAsyncKeyState(k.0 as i32) } != 0).count() > 0
}

fn debajo(en: isize) -> bool {
    unsafe { WindowFromPoint(cursor()).0 as isize == en }
}

impl App {
    pub fn letrero_sobre(&mut self, en: HWND, que: Option<&str>) {
        let en = en.0 as isize;
        match (que.filter(|q| !q.trim().is_empty()), &self.letrero.de) {
            (Some(q), Some(d)) if d.0 == en && d.1 == q => {}
            (None, d) if d.as_ref().is_none_or(|d| d.0 != en) => {}
            (q, _) => {
                let q = q.map(|q| (en, q.to_string()));
                self.letrero_quitar();
                if q.is_some() {
                    self.letrero.de = q;
                    self.temporizador(T_LETRERO, ESPERA);
                }
            }
        }
    }

    pub fn letrero_quitar(&mut self) {
        self.letrero.de = None;
        self.letrero_esconder();
        unsafe {
            let _ = KillTimer(Some(self.hwnd), T_LETRERO);
        }
    }

    fn letrero_esconder(&mut self) {
        if let Some(h) = self.letrero.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }

    pub fn letrero_tic(&mut self) {
        let Some((en, texto)) = self.letrero.de.clone() else { return self.letrero_quitar() };
        if !debajo(en) {
            return self.letrero_quitar();
        }
        let pulsado = pulsado();
        if self.letrero.hwnd.is_none() {
            self.letrero_poner(HWND(en as *mut _), &texto, None);
            self.temporizador(T_LETRERO, MIRAR);
        } else if pulsado {
            self.letrero_esconder();
            unsafe {
                let _ = KillTimer(Some(self.hwnd), T_LETRERO);
            }
        }
    }

    pub fn letrero_ya(&mut self, en: HWND, texto: &str, sitio: Rect, colores: (Color, Color)) {
        self.letrero.de = Some((en.0 as isize, texto.into()));
        pulsado();
        self.letrero_poner(en, texto, Some((sitio, colores)));
        self.temporizador(T_LETRERO, MIRAR);
    }

    fn letrero_poner(&mut self, en: HWND, texto: &str, junto_a: Option<(Rect, (Color, Color))>) {
        let nuevo = self.letrero.hwnd.is_none();
        if nuevo {
            let e = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT;
            self.letrero.hwnd = unsafe { CreateWindowExW(e, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).ok() };
        }
        let Some(h) = self.letrero.hwnd else { return };
        let escala = unsafe { GetDpiForWindow(en) }.max(96) as f32 / 96.;
        let s = |v| esc(v, escala);
        let de_siempre = if modo::oscuro() { (Color(45, 49, 61), Color(234, 236, 243)) } else { (Color(255, 255, 255), Color(28, 31, 40)) };
        let (fondo, color) = junto_a.map_or(de_siempre, |j| j.1);
        let tipo = Tipo { familia: "Segoe UI", px: s(12), negrita: false, color, alfa: 255, alin: Alineacion::Centro, varias: false, sombra: false };
        let lineas: Vec<&str> = texto.lines().filter(|l| !l.trim().is_empty()).take(6).collect();
        let fila = s(18);
        let w = lineas.iter().map(|x| self.texto.medir(x, &tipo)).max().unwrap_or(0).min(s(420)) + s(18);
        let alto = fila * lineas.len() as i32 + s(8);
        let raton = cursor();
        let pantalla = unsafe {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(raton, MONITOR_DEFAULTTONEAREST), &mut i);
            de_rect(i.rcMonitor)
        };
        let (x, y) = match junto_a {
            Some((r, _)) => (r.x + (r.w - w) / 2, if r.y > pantalla.y + alto + s(8) { r.y - alto - s(6) } else { r.aba() + s(6) }),
            None => (raton.x, if raton.y + s(22) + alto <= pantalla.aba() { raton.y + s(22) } else { raton.y - alto - s(8) }),
        };
        let x = x.clamp(pantalla.x + s(4), (pantalla.der() - w - s(4)).max(pantalla.x + s(4)));
        let Some(mut buf) = Bufer::nuevo(w, alto) else { return };
        let dc = buf.dc;
        let mut l = Lienzo::nuevo(w, alto, buf.px());
        let z = Rect::new(0, 0, w, alto);
        l.caja(z, 0., fondo, 250);
        l.contorno(z, 0., 1., color, 60);
        for (i, x) in lineas.iter().enumerate() {
            self.texto.dibujar(&mut l, x, Rect::new(s(9), s(4) + i as i32 * fila, w - s(18), fila), &tipo);
        }
        let r = Rect::new(x, y, w, alto);
        if nuevo {
            super::animar::aparecer(h, r, s(4), RAPIDO);
        }
        unsafe { poner_capa(h, r, (0, 0), dc, 255) };
    }
}
