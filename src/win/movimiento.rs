//! Moving border. Repaints only the border pixels.

use super::util::{poner_capa_ya, Bufer};
use super::{animar, emergente, panel};
use crate::geometria::Rect;
use crate::lienzo::{pct, premul, Lienzo, Punto};
use crate::modelo::{ColorBorde, Estilo};
use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::Instant;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const T_MOVER: usize = 0xA42;
const PASO: u32 = 45;
const MIRAR: u32 = 22;
const TONOS: usize = 1024;

pub struct Cinta {
    puntos: Vec<Punto>,
    estilo: (ColorBorde, crate::color::Color, crate::color::Color, u32),
    alfa: u32,
}

struct Una {
    ventana: isize,
    cinta: Cinta,
    buf: Bufer,
    marco: Rect,
    origen: (i32, i32),
    alfa: u8,
    tapada: bool,
}

#[derive(Default)]
struct Todas {
    v: Vec<Una>,
    principal: isize,
    paso: u32,
    parado: bool,
    cuadros: u32,
    ms: f32,
}

thread_local! {
    static TODAS: RefCell<Todas> = RefCell::default();
}

pub fn empezar(principal: HWND) {
    TODAS.with_borrow_mut(|t| t.principal = principal.0 as isize);
}

fn vivo(e: &Estilo) -> bool {
    e.borde_mueve && e.borde_color != ColorBorde::Uno && e.borde_grosor > 0 && e.borde_opacidad > 0 && animar::activas()
}

fn fase(vuelta_ms: u32) -> f32 {
    static INICIO: OnceLock<Instant> = OnceLock::new();
    let t = INICIO.get_or_init(Instant::now).elapsed().as_millis() as u64;
    (t % vuelta_ms as u64) as f32 / vuelta_ms as f32
}

pub fn fase_de_la_musica() -> f32 {
    fase(9000)
}

pub fn marco(l: &mut Lienzo, r: Rect, e: &Estilo, escala: f32, solo_titulo: bool) {
    if vivo(e) {
        panel::cuerpo(l, r, e, escala, solo_titulo);
    } else {
        panel::marco(l, r, e, escala, solo_titulo);
    }
}

impl Cinta {
    /// Two frames in the same window move together.
    pub fn juntar(&mut self, otra: Cinta) {
        self.puntos.extend(otra.puntos);
    }
}

fn pintar(px: &mut [u32], c: &Cinta) {
    let (cual, a, b, vuelta) = c.estilo;
    let f = fase(vuelta);
    let tonos: Vec<u32> = (0..TONOS).map(|i| premul(cual.en(a, b, i as f32 / TONOS as f32 - f), c.alfa)).collect();
    for p in &c.puntos {
        px[p.sitio as usize] = p.con(tonos[p.vuelta as usize % TONOS]);
    }
}

pub fn borde(buf: &mut Bufer, r: Rect, e: &Estilo, escala: f32, atenuada: i32) -> Option<Cinta> {
    if !vivo(e) {
        return None;
    }
    let (w, h) = (buf.w, buf.h);
    let puntos = Lienzo::nuevo(w, h, buf.px()).puntos_del_contorno(r, e.redondeo as f32 * escala, e.borde_grosor as f32 * escala, TONOS as u16);
    let c = Cinta { puntos, estilo: (e.borde_color, e.borde, e.borde_final, e.borde_ritmo.vuelta()), alfa: pct(e.borde_opacidad * atenuada / 100) as u32 };
    pintar(buf.px(), &c);
    Some(c)
}

pub fn borde_entero(buf: &mut Bufer, r: Rect, e: &Estilo, escala: f32) -> Option<Cinta> {
    if !vivo(e) {
        let (w, h) = (buf.w, buf.h);
        panel::contorno(&mut Lienzo::nuevo(w, h, buf.px()), r, e, escala);
    }
    borde(buf, r, e, escala, 100)
}

pub fn seguir(h: HWND, cinta: Option<Cinta>, buf: Bufer, marco: Rect, alfa: u8) {
    seguir_en(h, cinta, buf, marco, (0, 0), alfa);
}

pub fn seguir_en(h: HWND, cinta: Option<Cinta>, buf: Bufer, marco: Rect, origen: (i32, i32), alfa: u8) {
    TODAS.with_borrow_mut(|t| {
        let sitio = t.v.iter().position(|u| u.ventana == h.0 as isize);
        let Some(cinta) = cinta else {
            if let Some(i) = sitio {
                t.v.remove(i);
            }
            return;
        };
        let una = Una { ventana: h.0 as isize, cinta, buf, marco, origen, alfa, tapada: false };
        match sitio {
            Some(i) => t.v[i] = Una { tapada: t.v[i].tapada, ..una },
            None => t.v.push(una),
        }
        if t.v.len() == 1 && sitio.is_none() {
            t.paso = 0;
            unsafe { SetTimer(Some(HWND(t.principal as *mut _)), T_MOVER, PASO, None) };
        }
    })
}

fn ahorrando() -> bool {
    let mut e = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut e).is_ok() && e.SystemStatusFlag == 1 }
}

fn tapada(h: HWND) -> bool {
    unsafe {
        let d = GetForegroundWindow();
        let encima = GetWindowLongPtrW(GetAncestor(h, GA_ROOT), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
        !encima && IsZoomed(d).as_bool() && MonitorFromWindow(d, MONITOR_DEFAULTTONEAREST) == MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
    }
}

pub fn paso() {
    TODAS.with_borrow_mut(|t| {
        t.v.retain(|u| unsafe { IsWindow(Some(HWND(u.ventana as *mut _))).as_bool() });
        if t.v.is_empty() {
            unsafe {
                let _ = KillTimer(Some(HWND(t.principal as *mut _)), T_MOVER);
            }
            return;
        }
        if t.paso % MIRAR == 0 {
            t.parado = emergente::no_molestar() || ahorrando();
            t.v.iter_mut().for_each(|u| u.tapada = tapada(HWND(u.ventana as *mut _)));
        }
        t.paso = t.paso.wrapping_add(1);
        if t.parado {
            return;
        }
        let antes = Instant::now();
        for u in &mut t.v {
            let h = HWND(u.ventana as *mut _);
            if u.tapada || animar::en_ello(h) || !unsafe { IsWindowVisible(h).as_bool() } {
                continue;
            }
            pintar(u.buf.px(), &u.cinta);
            unsafe { poner_capa_ya(h, u.marco, u.origen, u.buf.dc, u.alfa) };
        }
        t.cuadros += 1;
        t.ms += antes.elapsed().as_secs_f32() * 1000.;
    })
}

pub fn informe() -> String {
    TODAS.with_borrow(|t| format!("{} bordes, {} cuadros de {:.2} ms{}", t.v.len(), t.cuadros, t.ms / t.cuadros.max(1) as f32, if t.parado { ", en pausa" } else { "" }))
}
