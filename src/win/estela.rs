//! Mouse effects window. Exists only while an effect is on, and is as small as what it draws.

use super::util::{cursor, poner_capa_ya, Bufer, Monitor};
use crate::estela::Motor;
use crate::geometria::Rect;
use crate::lienzo::Lienzo;
use crate::modelo::{Cursores, EfectoClic, Estela, FormaClic, FormaEstela};
use std::cell::RefCell;
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const T_ESTELA: usize = 0xA43;
const MIRAR: u32 = 400;

#[derive(Default)]
struct Todo {
    principal: isize,
    clic: EfectoClic,
    estela: Estela,
    pantallas: Vec<(Rect, f32)>,
    motor: Motor,
    ventana: Option<HWND>,
    buf: Option<Bufer>,
    sucio: (i32, i32),
    a_la_vista: bool,
    corre: Option<Instant>,
    cuadros: u32,
    ms: f32,
}

thread_local! {
    static TODO: RefCell<Todo> = RefCell::default();
}

pub fn empezar(principal: HWND) {
    TODO.with_borrow_mut(|t| t.principal = principal.0 as isize);
}

pub fn activa() -> bool {
    TODO.with_borrow(|t| t.ventana.is_some())
}

pub fn al_dia(c: &Cursores, pantallas: &[Monitor]) {
    TODO.with_borrow_mut(|t| {
        t.pantallas = pantallas.iter().map(|m| (m.entera, m.escala)).collect();
        if (&t.clic, &t.estela) != (&c.clic, &c.estela) {
            (t.clic, t.estela) = (c.clic.clone(), c.estela.clone());
            t.motor = Motor::default();
            t.esconder();
        }
        if !c.con_efectos() {
            t.parar();
            if let Some(h) = t.ventana.take() {
                unsafe {
                    let _ = DestroyWindow(h);
                }
            }
        } else if t.ventana.is_none() {
            let e = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            t.ventana = unsafe { CreateWindowExW(e, super::panel::CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 1, 1, None, None, None, None).ok() };
        }
    })
}

fn hay_puntero() -> bool {
    let mut i = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    unsafe { GetCursorInfo(&mut i) }.is_err() || i.flags.0 & CURSOR_SHOWING.0 != 0
}

impl Todo {
    fn escala(&self, x: i32, y: i32) -> f32 {
        self.pantallas.iter().find(|(r, _)| r.contiene(x, y)).map_or(1., |p| p.1)
    }

    fn principal(&self) -> HWND {
        HWND(self.principal as *mut _)
    }

    fn esconder(&mut self) {
        if let Some(h) = self.ventana.filter(|_| self.a_la_vista) {
            unsafe {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
        self.a_la_vista = false;
        (self.buf, self.sucio) = (None, (0, 0));
    }

    fn parar(&mut self) {
        super::reloj::quitar(self.principal(), T_ESTELA);
        self.corre = None;
        unsafe {
            let _ = KillTimer(Some(self.principal()), T_ESTELA);
        }
    }

    fn correr(&mut self) {
        if self.corre.is_none() {
            self.corre = Some(Instant::now());
            super::reloj::poner(self.principal(), T_ESTELA);
        }
    }

    fn encima(&self) {
        if let Some(h) = self.ventana {
            unsafe {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW);
            }
        }
    }

    fn pintar(&mut self, k: f32) {
        let Some((h, r)) = self.ventana.zip(self.motor.caja(&self.estela, k)) else { return self.esconder() };
        let todas = self.pantallas.iter().map(|p| p.0).reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Rect::new(x, y, a.der().max(b.der()) - x, a.aba().max(b.aba()) - y)
        });
        let t = todas.unwrap_or(r);
        let (x, y) = (r.x.max(t.x), r.y.max(t.y));
        let r = Rect::new(x, y, r.der().min(t.der()) - x, r.aba().min(t.aba()) - y);
        if r.w <= 0 || r.h <= 0 {
            return self.esconder();
        }
        if self.buf.as_ref().is_none_or(|b| b.w < r.w || b.h < r.h) {
            let (w, h) = self.buf.as_ref().map_or((0, 0), |b| (b.w, b.h));
            self.buf = Bufer::nuevo(w.max(r.w + 63 & !63), h.max(r.h + 63 & !63));
            self.sucio = (0, 0);
        }
        let Some(b) = &mut self.buf else { return };
        let (w, alto, dc) = (b.w, b.h, b.dc);
        let px = b.px();
        px.chunks_exact_mut(w as usize).take(self.sucio.1 as usize).for_each(|f| f[..self.sucio.0 as usize].fill(0));
        let mut l = Lienzo::nuevo(w, alto, px);
        l.recortar(Rect::new(0, 0, r.w, r.h));
        self.motor.pintar(&mut l, (r.x as f32, r.y as f32), &self.estela, k);
        self.sucio = (r.w, r.h);
        unsafe { poner_capa_ya(h, r, (0, 0), dc, 255) };
        if !self.a_la_vista {
            self.a_la_vista = true;
            self.encima();
        }
    }
}

pub fn raton(izquierdo: bool, derecho: bool) {
    TODO.with_borrow_mut(|t| {
        if t.ventana.is_none() || !hay_puntero() {
            return;
        }
        let c = cursor();
        let (x, y, k) = (c.x as f32, c.y as f32, t.escala(c.x, c.y));
        if t.estela.forma != FormaEstela::Ninguna {
            t.motor.mover(&t.estela, x, y, k);
            t.correr();
        }
        let derecho = derecho && t.clic.derecho;
        if t.clic.forma != FormaClic::Ninguno && (izquierdo || derecho) {
            t.motor.clic(&t.clic, x, y, derecho, k);
            if t.a_la_vista {
                t.encima();
            }
            t.correr();
        }
    })
}

pub fn paso() {
    TODO.with_borrow_mut(|t| {
        super::reloj::visto(t.principal(), T_ESTELA);
        if t.ventana.is_none() {
            return t.parar();
        }
        let antes = Instant::now();
        let dt = t.corre.map_or(0., |c| (antes - c).as_secs_f32().min(0.05));
        let hay = hay_puntero();
        if !hay {
            t.motor.sin_puntero();
        } else if t.corre.is_none() && t.motor.con_halo() {
            return;
        }
        let c = cursor();
        let k = t.escala(c.x, c.y);
        if hay && t.estela.forma != FormaEstela::Ninguna {
            t.motor.mover(&t.estela, c.x as f32, c.y as f32, k);
        }
        t.motor.avanza(dt, t.estela.ms);
        t.pintar(k);
        t.cuadros += 1;
        t.ms += antes.elapsed().as_secs_f32() * 1000.;
        if t.motor.vivo() {
            t.corre = Some(antes);
            return;
        }
        t.parar();
        if t.motor.con_halo() {
            unsafe { SetTimer(Some(t.principal()), T_ESTELA, MIRAR, None) };
        } else {
            t.esconder();
        }
    })
}

pub fn informe() -> String {
    TODO.with_borrow(|t| {
        if t.ventana.is_none() {
            return "ninguno".into();
        }
        format!("clic {:?}, al mover {:?}; {} cuadros, {:.2} ms cada uno", t.clic.forma, t.estela.forma, t.cuadros, t.ms / t.cuadros.max(1) as f32)
    })
}
