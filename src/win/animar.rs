//! Fades and moves layered windows. Images and timer exist only during an animation.

use super::util::{poner_capa_ya, Bufer};
use crate::geometria::Rect;
use crate::transicion::{fraccion, mezclar, suave, Paso};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

static PRINCIPAL: AtomicIsize = AtomicIsize::new(0);
pub const T_ANIMAR: usize = 0xA41;
static ACTIVAS: AtomicBool = AtomicBool::new(true);

struct Una {
    ventana: isize,
    marco: Rect,
    antes: Vec<u32>,
    despues: Vec<u32>,
    altos: Option<(i32, i32)>,
    va: Paso,
    dura: f32,
    vuelo: Option<Vuelo>,
    imagen: Option<Bufer>,
}

#[derive(Clone, Copy)]
struct Vuelo {
    alfa: (f32, f32),
    baja: (f32, f32),
    fin: Fin,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Fin {
    Quedarse,
    Esconder,
    Destruir,
}


thread_local! {
    static TODAS: RefCell<Vec<Una>> = const { RefCell::new(vec![]) };
}

pub fn poner(principal: HWND, si: bool) {
    PRINCIPAL.store(principal.0 as isize, Ordering::Relaxed);
    ACTIVAS.store(si, Ordering::Relaxed);
}

pub fn activas() -> bool {
    ACTIVAS.load(Ordering::Relaxed) && super::tareas::animaciones_de_windows()
}

fn empezar(u: Una) {
    TODAS.with_borrow_mut(|v| {
        v.retain(|x| x.ventana != u.ventana);
        v.push(u);
    });
    if paso() {
        return;
    }
    super::reloj::poner(principal(), T_ANIMAR);
}

fn principal() -> HWND {
    HWND(PRINCIPAL.load(Ordering::Relaxed) as *mut _)
}

pub fn paso() -> bool {
    super::reloj::visto(principal(), T_ANIMAR);
    let mut idas = vec![];
    TODAS.with_borrow_mut(|v| {
        v.retain_mut(|u| {
            let sigue = unsafe { u.cuadro() };
            if let (false, Some(b)) = (sigue, u.vuelo) {
                idas.push((HWND(u.ventana as *mut _), b.fin));
            }
            sigue
        });
    });
    for (h, fin) in idas {
        unsafe {
            let _ = match fin {
                Fin::Quedarse => continue,
                Fin::Esconder => ShowWindow(h, SW_HIDE).ok(),
                Fin::Destruir => DestroyWindow(h),
            };
        }
    }
    let nada = TODAS.with_borrow(|v| v.is_empty());
    if nada {
        super::reloj::quitar(principal(), T_ANIMAR);
    }
    nada
}

impl Vuelo {
    fn en(&self, t: f32) -> (i32, u8) {
        let q = suave(t);
        let entre = |(a, b): (f32, f32)| (a + (b - a) * q).round();
        (entre(self.baja) as i32, entre(self.alfa) as u8)
    }
}

impl Una {
    unsafe fn cuadro(&mut self) -> bool {
        let h = HWND(self.ventana as *mut _);
        if !IsWindow(Some(h)).as_bool() {
            return false;
        }
        let t = self.va.avanza() / self.dura;
        if let Some(b) = self.vuelo {
            let (baja, alfa) = b.en(t);
            if let Some(i) = &self.imagen {
                poner_capa_ya(h, Rect { y: self.marco.y + baja, ..self.marco }, (0, 0), i.dc, alfa);
            }
            return t < 1.;
        }
        if t >= 1. && self.altos.is_some() && !self.despues.is_empty() {
            self.antes = std::mem::take(&mut self.despues);
        }
        let q = suave(t);
        let alto = self.altos.map_or(self.marco.h, |(a, b)| a + ((b - a) as f32 * q).round() as i32).max(1);
        let Some(mut b) = Bufer::nuevo(self.marco.w, alto) else { return false };
        let n = (self.marco.w * alto) as usize;
        if self.altos.is_some() {
            let de = if self.antes.is_empty() { &self.despues } else { &self.antes };
            let n = n.min(de.len());
            b.px()[..n].copy_from_slice(&de[..n]);
        } else {
            let f = fraccion(q);
            let (antes, despues) = (self.antes.iter().chain(std::iter::repeat(&0)), self.despues.iter().chain(std::iter::repeat(&0)));
            for ((p, a), d) in b.px().iter_mut().zip(antes).zip(despues) {
                *p = mezclar(*a, *d, f);
            }
        }
        poner_capa_ya(h, Rect { h: alto, ..self.marco }, (0, 0), b.dc, 255);
        t < 1.
    }
}

fn alfa_de(h: HWND) -> Option<f32> {
    TODAS.with_borrow(|v| {
        let u = v.iter().find(|u| u.ventana == h.0 as isize)?;
        Some(u.vuelo?.en(u.va.lleva() / u.dura).1 as f32)
    })
}

fn volar(h: HWND, marco: Rect, imagen: Option<Bufer>, dura: f32, vuelo: Vuelo) {
    empezar(Una { ventana: h.0 as isize, marco, antes: vec![], despues: vec![], altos: None, va: Paso::default(), dura, vuelo: Some(vuelo), imagen });
}

pub fn aparecer(h: HWND, marco: Rect, sube: i32, dura: f32) {
    if activas() {
        let de = alfa_de(h).unwrap_or(0.);
        volar(h, marco, None, dura, Vuelo { alfa: (de, 255.), baja: (sube as f32, 0.), fin: Fin::Quedarse });
    }
}

pub fn irse(h: HWND, marco: Rect, imagen: Bufer, baja: i32, dura: f32, fin: Fin) {
    let de = alfa_de(h).unwrap_or(255.);
    volar(h, marco, Some(imagen), dura, Vuelo { alfa: (de, 0.), baja: (0., baja as f32), fin });
}

pub fn volando(h: HWND, r: Rect, nueva: impl FnOnce() -> Option<Bufer>) -> bool {
    TODAS.with_borrow_mut(|v| {
        let Some(i) = v.iter().position(|u| u.ventana == h.0 as isize) else { return false };
        let Some(b) = v[i].vuelo else { return false };
        if b.fin != Fin::Quedarse {
            return true;
        }
        let img = if r == v[i].marco { nueva() } else { None };
        let Some(img) = img else {
            v.remove(i);
            return false;
        };
        let (baja, alfa) = b.en(v[i].va.lleva() / v[i].dura);
        unsafe { poner_capa_ya(h, Rect { y: r.y + baja, ..r }, (0, 0), img.dc, alfa) };
        v[i].imagen = Some(img);
        true
    })
}

pub fn en_ello(h: HWND) -> bool {
    TODAS.with_borrow(|v| v.iter().any(|u| u.ventana == h.0 as isize))
}

pub fn cambiar(h: HWND, marco: Rect, antes: Vec<u32>, dura: f32) {
    let despues = antes.clone();
    empezar(Una { ventana: h.0 as isize, marco, antes, despues, altos: None, va: Paso::default(), dura, vuelo: None, imagen: None });
}

pub fn plegar(h: HWND, marco: Rect, abierta: Vec<u32>, altos: (i32, i32), dura: f32) {
    empezar(Una { ventana: h.0 as isize, marco, antes: abierta, despues: vec![], altos: Some(altos), va: Paso::default(), dura, vuelo: None, imagen: None });
}

pub fn recoger(h: HWND, r: Rect, px: impl FnOnce() -> Vec<u32>) -> bool {
    TODAS.with_borrow_mut(|v| {
        let Some(i) = v.iter().position(|u| u.ventana == h.0 as isize) else { return false };
        let u = &mut v[i];
        let suya = u.altos.map_or(u.marco.h, |a| a.1);
        if (r.x, r.y, r.w, r.h) != (u.marco.x, u.marco.y, u.marco.w, suya) {
            v.remove(i);
            return false;
        }
        u.despues = px();
        if u.altos.is_some_and(|a| a.1 > a.0) {
            u.antes = u.despues.clone();
        }
        true
    })
}
