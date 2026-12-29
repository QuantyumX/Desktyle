//! Selection box on the desktop. Explorer doesn't draw its own when its icons are hidden.

use super::util::{cursor, Bufer};
use super::{escritorio, App};
use crate::geometria::Rect;
use crate::lienzo::Lienzo;
use crate::modelo::TipoParcela;
use std::collections::HashSet;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Lazo {
    inicio: (i32, i32),
    fin: (i32, i32),
    hwnd: Option<HWND>,
    antes: Vec<(u32, HashSet<String>)>,
}

pub fn cambiados() -> bool {
    unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }
}

pub fn pulsado() -> bool {
    let b = if cambiados() { VK_RBUTTON } else { VK_LBUTTON };
    unsafe { GetAsyncKeyState(b.0 as i32) < 0 }
}

impl App {
    pub fn lazo_empezar(&mut self) {
        let c = cursor();
        if self.lazo.is_some() || self.ocultas || !self.iconos_propios() || !escritorio::en_escritorio(unsafe { WindowFromPoint(c) }) {
            return;
        }
        let ctrl = unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) < 0 };
        let antes = if ctrl { self.paneles.iter().map(|p| (p.id, p.elegidos.clone())).collect() } else { vec![] };
        self.lazo = Some(Lazo { inicio: (c.x, c.y), fin: (c.x, c.y), hwnd: None, antes });
        self.temporizador(super::T_LAZO, 10);
    }

    pub fn lazo_seguir(&mut self) {
        let Some(z) = &mut self.lazo else { return };
        if !pulsado() {
            if let Some(h) = self.lazo.take().and_then(|z| z.hwnd) {
                unsafe {
                    let _ = DestroyWindow(h);
                }
            }
            self.escuchar_clics();
            return;
        }
        let c = cursor();
        let umbral = unsafe { GetSystemMetrics(SM_CXDRAG) }.max(4);
        let (x, y) = z.inicio;
        let cambia = z.fin != (c.x, c.y) && (z.hwnd.is_some() || (c.x - x).abs() > umbral || (c.y - y).abs() > umbral);
        if cambia {
            z.fin = (c.x, c.y);
            let r = Rect::new(x.min(c.x), y.min(c.y), (x - c.x).abs().max(1), (y - c.y).abs().max(1));
            self.lazo_elegir(r);
            self.lazo_pintar(r);
        }
        self.temporizador(super::T_LAZO, 10);
    }

    fn lazo_elegir(&mut self, r: Rect) {
        for i in 0..self.paneles.len() {
            let p = &self.paneles[i];
            let Some(q) = self.cfg.parcela(p.id).filter(|_| p.visible) else { continue };
            if !matches!(q.tipo, TipoParcela::Iconos | TipoParcela::Sueltos) {
                continue;
            }
            let e = q.estilo(&self.cfg.estilo);
            let mut v = self.lazo.iter().flat_map(|z| &z.antes).find(|a| a.0 == p.id).map(|a| a.1.clone()).unwrap_or_default();
            if !p.plegada(q, &e) {
                v.extend(p.en_recuadro(&e, Rect { x: r.x - p.marco.x, y: r.y - p.marco.y, ..r }));
            }
            if v != p.elegidos {
                self.paneles[i].elegidos = v;
                self.pintar(i);
            }
        }
    }

    fn lazo_pintar(&mut self, r: Rect) {
        let encima = self.sobre_las_parcelas();
        let color = self.cfg.estilo.acento.toque();
        let Some(z) = &mut self.lazo else { return };
        if z.hwnd.is_none() {
            let e = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            z.hwnd = unsafe { CreateWindowExW(e, super::panel::CLASE, w!("Desktyle"), WS_POPUP, r.x, r.y, r.w, r.h, None, None, None, None).ok() };
            if let Some(h) = z.hwnd {
                unsafe {
                    let _ = SetWindowPos(h, Some(encima), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
            }
        }
        let (Some(h), Some(mut buf)) = (z.hwnd, Bufer::nuevo(r.w, r.h)) else { return };
        let dc = buf.dc;
        let mut l = Lienzo::nuevo(r.w, r.h, buf.px());
        let todo = Rect::new(0, 0, r.w, r.h);
        l.caja(todo, 0., color, 60);
        l.contorno(todo, 0., 1., color, 220);
        unsafe {
            let mezcla = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let (punto, tamano) = (POINT { x: r.x, y: r.y }, SIZE { cx: r.w, cy: r.h });
            let _ = UpdateLayeredWindow(h, None, Some(&punto), Some(&tamano), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&mezcla), ULW_ALPHA);
        }
    }

    fn sobre_las_parcelas(&self) -> HWND {
        unsafe {
            let mut h = GetTopWindow(None).ok();
            let mut previa = None;
            while let Some(v) = h {
                if self.paneles.iter().any(|p| p.visible && p.hwnd == v) {
                    break;
                }
                previa = Some(v);
                h = GetWindow(v, GW_HWNDNEXT).ok();
            }
            let siempre_visible = |v: HWND| GetWindowLongW(v, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            previa.filter(|v| h.is_some() && !siempre_visible(*v)).unwrap_or(HWND_TOP)
        }
    }

    pub fn elegidas(&self, id: u32) -> (Vec<String>, Vec<String>) {
        let (suya, resto): (Vec<_>, Vec<_>) = self.paneles.iter().partition(|p| p.id == id);
        suya.into_iter().chain(resto).flat_map(|p| p.elementos.iter().filter(|e| p.elegidos.contains(&e.clave))).map(|e| (e.clave.clone(), e.ruta.clone())).unzip()
    }

    pub fn parcela_en(&self, id: u32, x: i32, y: i32) -> u32 {
        let dentro = |p: &&super::panel::Panel| {
            p.visible && self.cfg.parcela(p.id).filter(|q| !q.suelta()).is_some_and(|q| {
                let (w, h) = p.tamano(q, &q.estilo(&self.cfg.estilo));
                Rect::new(p.marco.x, p.marco.y, w, h).contiene(x, y)
            })
        };
        let suya = self.panel(id).filter(|_| self.cfg.parcela(id).is_some_and(|q| !q.suelta()));
        let Some(p) = suya.or_else(|| self.paneles.iter().find(dentro)) else { return id };
        let e = self.cfg.parcela(p.id).map(|q| q.estilo(&self.cfg.estilo));
        e.and_then(|e| p.pestana_en(&e, x, y)).unwrap_or(p.id)
    }

    pub fn soltar_otras(&mut self, i: usize) {
        for n in 0..self.paneles.len() {
            if n != i && !self.paneles[n].elegidos.is_empty() {
                self.paneles[n].elegidos.clear();
                self.pintar(n);
            }
        }
    }
}
