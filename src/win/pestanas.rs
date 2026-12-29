//! Tabs: several containers in the same place.

use super::panel::Gesto;
use super::util::cursor;
use super::App;
use crate::geometria::{esc, Bordes, Rect};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;

impl App {
    fn indice(&self, id: u32) -> Option<usize> {
        self.paneles.iter().position(|p| p.id == id)
    }

    pub fn cambiar_pestana(&mut self, id: u32) {
        let Some(vieja) = self.cfg.pestanas(id).iter().find(|p| !p.detras).map(|p| p.id).filter(|v| *v != id) else { return };
        let (Some(i), Some(j)) = (self.indice(vieja), self.indice(id)) else { return };
        let era = if super::animar::activas() { self.imagen(i, None) } else { None };
        self.cfg.activar(id);
        self.paneles[j].abierta = std::mem::take(&mut self.paneles[i].abierta);
        self.paneles[i].sobre = Default::default();
        self.paneles[i].elegidos.clear();
        self.situar(j);
        if let Some((r, v)) = era {
            super::animar::cambiar(self.paneles[j].hwnd, r, v, crate::transicion::RAPIDO);
        }
        self.pintar(j);
        const COMO: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0 | SWP_NOOWNERZORDER.0);
        unsafe {
            let _ = SetWindowPos(self.paneles[j].hwnd, Some(self.paneles[i].hwnd), 0, 0, 0, 0, COMO | SWP_SHOWWINDOW);
            let _ = SetWindowPos(self.paneles[i].hwnd, None, 0, 0, 0, 0, COMO | SWP_HIDEWINDOW | SWP_NOZORDER);
        }
        (self.paneles[i].visible, self.paneles[j].visible) = (false, true);
        self.guardar_pronto();
    }

    pub fn cambiar_puesto(&mut self, una: u32, otra: u32) {
        let puesto = |a: &App, id| a.cfg.parcela(id).map_or(0, |p| p.puesto);
        let (a, b) = (puesto(self, una), puesto(self, otra));
        for (id, n) in [(una, b), (otra, a)] {
            if let Some(p) = self.cfg.parcela_mut(id) {
                p.puesto = n;
            }
        }
        let vista = self.cfg.pestanas(una).iter().find(|p| !p.detras).map(|p| p.id);
        if let Some(i) = vista.and_then(|v| self.indice(v)) {
            self.pintar(i);
        }
        self.guardar_pronto();
    }

    pub fn sacar_pestana(&mut self, id: u32) {
        let antes = self.cfg.clone();
        self.cfg.separar(id);
        self.cambio(antes);
        let Some(i) = self.indice(id) else { return };
        let (c, p) = (cursor(), &mut self.paneles[i]);
        let (dx, dy) = (esc(50, p.escala), esc(14, p.escala));
        p.gesto = Gesto::Mover { dx, dy };
        unsafe {
            let _ = ReleaseCapture();
            SetCapture(p.hwnd);
        }
        let r = Rect { x: c.x - dx, y: c.y - dy, ..p.marco };
        self.mover(i, r, Bordes::TODOS);
        unsafe {
            let _ = SetWindowPos(self.paneles[i].hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn separar_pestana(&mut self, id: u32) {
        let antes = self.cfg.clone();
        self.cfg.separar(id);
        let Some(p) = self.cfg.parcela(id) else { return };
        let m = self.monitor_de(p).clone();
        let s = |v: i32| esc(v, m.escala);
        let (w, h, cerca) = (s(p.ancho), s(p.alto), (m.area.x + s(p.x), m.area.y + s(p.y)));
        let r = self.sitio_libre(&m, w, h, Some(cerca));
        let l = |v: i32| (v as f32 / m.escala).round() as i32;
        if let Some(p) = self.cfg.parcela_mut(id) {
            (p.x, p.y, p.ancho, p.alto) = (l(r.x - m.area.x), l(r.y - m.area.y), l(r.w), l(r.h));
        }
        self.cambio(antes);
    }

    pub fn marcar_union(&mut self, id: u32, si: bool) -> Option<u32> {
        let c = cursor();
        let cual = self.cfg.parcela(id).filter(|p| p.admite_pestanas()).and_then(|yo| {
            let destino = |p: &&super::Panel| {
                p.id != id && p.visible && self.cfg.parcela(p.id).filter(|q| q.admite_pestanas() && (q.grupo == 0 || q.grupo != yo.grupo)).is_some_and(|q| {
                    let alto = esc(q.estilo(&self.cfg.estilo).alto_titulo(), p.escala);
                    Rect { h: alto, ..p.marco }.contiene(c.x, c.y)
                })
            };
            self.paneles.iter().find(destino).map(|p| p.id)
        });
        for i in 0..self.paneles.len() {
            let recibe = si && Some(self.paneles[i].id) == cual;
            if self.paneles[i].recibe != recibe {
                self.paneles[i].recibe = recibe;
                self.pintar(i);
            }
        }
        cual
    }
}
