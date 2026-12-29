//! Minimal immediate mode UI. Sizes are logical and scaled here.

use super::texto::{Texto, Tipo};
use crate::transicion::{suave, Paso, NORMAL};
use crate::color::Color;
use crate::geometria::{esc, Rect};
use crate::idioma::t as traducir;
use crate::lienzo::{Imagen, Lienzo};
use crate::modelo::Alineacion;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Default, Debug)]
pub struct Entrada {
    pub x: i32,
    pub y: i32,
    pub pulsa: bool,
    pub suelta: bool,
    pub abajo: bool,
    pub doble: bool,
}

#[derive(Default)]
pub struct Memoria {
    pub activo: Option<u64>,
    pub color_abierto: Option<u64>,
    pub mas_temas: Option<bool>,
    pub nombre: Option<&'static str>,
    pub hsv: (f32, f32, f32),
    altos: HashMap<(usize, i32, bool, i32), i32>,
    van: HashMap<u64, (f32, f32, Paso)>,
    pub piezas: Vec<(u64, Rect)>,
    pub hoja: Option<(Rect, i32)>,
    pub pulsada: Option<i32>,
    vistas: HashMap<(u64, i32, i32, Color), Rc<Imagen>>,
    pub sigue: bool,
}

impl Memoria {
    pub fn quieta(&mut self) {
        self.van.clear();
        self.vistas.clear();
    }

    fn hacia(&mut self, id: u64, meta: f32) -> f32 {
        let Some((de, a, paso)) = self.van.get_mut(&id).filter(|_| super::animar::activas()) else {
            self.van.insert(id, (meta, meta, Paso::default()));
            return meta;
        };
        let en = |de: f32, a: f32, va: f32| de + (a - de) * suave(va / NORMAL);
        if *a != meta {
            (*de, *a, *paso) = (en(*de, *a, paso.avanza()), meta, Paso::default());
        }
        if *de == *a {
            return meta;
        }
        let x = en(*de, *a, paso.avanza());
        if paso.terminado(NORMAL) {
            *de = *a;
        } else {
            self.sigue = true;
        }
        x
    }
}

#[derive(Clone, Copy)]
pub struct Paleta {
    pub fondo: Color,
    pub lateral: Color,
    pub tarjeta: Color,
    pub control: Color,
    pub texto: Color,
    pub tenue: Color,
    pub acento: Color,
}

pub struct Ui<'a> {
    pub l: Lienzo<'a>,
    pub t: &'a mut Texto,
    pub m: &'a mut Memoria,
    pub e: Entrada,
    pub s: f32,
    pub p: Paleta,
    pub x: i32,
    pub w: i32,
    pub y: i32,
    pub sal: u64,
    pub ventana: Rect,
    pub portada: bool,
}

pub fn huella(sal: u64, t: &str) -> u64 {
    t.bytes().fold(0xcbf29ce484222325 ^ sal, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

const FILA: i32 = 42;

pub const LETRA: &str = "Segoe UI";
pub const TITULAR: i32 = 22;
pub const TITULO: i32 = 17;
pub const CUERPO: i32 = 14;
pub const DETALLE: i32 = 12;
const INTERLINEA: f32 = 1.5;
const RENGLON: i32 = 480;
pub const COLUMNA: i32 = 256;
pub const CONTROL: i32 = 480;

impl Ui<'_> {
    pub fn r(&self, x: i32, y: i32, w: i32, h: i32) -> Rect {
        let s = |v| esc(v, self.s);
        Rect::new(s(x), s(y), s(x + w) - s(x), s(y + h) - s(y))
    }

    pub fn raton_en(&self, r: Rect) -> bool {
        r.contiene(self.e.x, self.e.y) && self.ventana.contiene(self.e.x, self.e.y)
    }

    fn clic(&mut self, id: u64, r: Rect) -> bool {
        let dentro = self.raton_en(r);
        if dentro && self.e.pulsa {
            self.m.activo = Some(id);
        }
        let si = self.e.suelta && dentro && self.m.activo == Some(id);
        if si {
            self.m.pulsada = Some(r.aba());
        }
        si
    }

    pub fn escribir(&mut self, t: &str, r: Rect, px: i32, c: Color, negrita: bool, alin: Alineacion) {
        self.parrafo(t, r, px, c, negrita, alin, false);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn parrafo(&mut self, t: &str, r: Rect, px: i32, c: Color, negrita: bool, alin: Alineacion, varias: bool) {
        let tipo = Tipo { familia: "Segoe UI", px: esc(px, self.s), negrita, color: c, alfa: 255, alin, varias, sombra: false };
        self.t.interlinea = INTERLINEA;
        self.t.dibujar(&mut self.l, t, r, &tipo);
        self.t.interlinea = 0.;
    }

    pub fn alto_detalle(&mut self, t: &str, w: i32) -> i32 {
        let tipo = Tipo { familia: "Segoe UI", px: esc(DETALLE, self.s), negrita: false, color: Color::BLANCO, alfa: 255, alin: Alineacion::Izquierda, varias: true, sombra: false };
        self.t.interlinea = INTERLINEA;
        let h = self.t.alto(t, &tipo, esc(w, self.s));
        self.t.interlinea = 0.;
        (h as f32 / self.s).ceil() as i32
    }

    pub fn ancho_texto(&mut self, t: &str, px: i32) -> i32 {
        let tipo = Tipo { familia: "Segoe UI", px: esc(px, self.s), negrita: false, color: Color::BLANCO, alfa: 255, alin: Alineacion::Izquierda, varias: false, sombra: false };
        (self.t.medir(t, &tipo) as f32 / self.s).ceil() as i32
    }

    pub fn alto_texto(&mut self, t: &'static str, px: i32, negrita: bool, w: i32) -> i32 {
        let (letra, ancho) = (esc(px, self.s), esc(w, self.s));
        let clave = (t.as_ptr() as usize, letra, negrita, ancho);
        if let Some(h) = self.m.altos.get(&clave) {
            return *h;
        }
        if self.m.altos.len() > 2000 {
            self.m.altos.clear();
        }
        let tipo = Tipo { familia: "Segoe UI", px: letra, negrita, color: Color::BLANCO, alfa: 255, alin: Alineacion::Izquierda, varias: true, sombra: false };
        self.t.interlinea = INTERLINEA;
        let h = (self.t.alto(t, &tipo, ancho) as f32 / self.s).ceil() as i32;
        self.t.interlinea = 0.;
        self.m.altos.insert(clave, h);
        h
    }

    pub fn titulo(&mut self, t: &str) {
        let t = traducir(t);
        let (px, antes, alto) = if std::mem::take(&mut self.portada) { (TITULAR, 8, 40) } else { (TITULO, 18, 32) };
        self.y += antes;
        let r = self.r(self.x, self.y, self.w, alto - 4);
        self.escribir(t, r, px, self.p.texto, true, Alineacion::Izquierda);
        self.y += alto;
    }

    pub fn nota(&mut self, t: &str) {
        let t = traducir(t);
        let w = self.w.min(RENGLON);
        let alto = self.alto_detalle(t, w);
        let r = self.r(self.x, self.y, w, alto + 2);
        self.parrafo(t, r, DETALLE, self.p.tenue, false, Alineacion::Izquierda, true);
        self.y += alto + 10;
    }

    pub fn boton_en(&mut self, x: i32, y: i32, w: i32, t: &str, principal: bool) -> bool {
        let r = self.r(x, y, w, 32);
        let id = huella(self.sal ^ (x as u64) << 32 ^ y as u64, t);
        let clic = self.clic(id, r);
        let fondo = if principal { self.p.acento } else { self.p.control };
        let fondo = if self.raton_en(r) { fondo.mezcla(self.p.texto, 0.12) } else { fondo };
        self.l.caja(r, esc(8, self.s) as f32, fondo, 255);
        let c = if principal { fondo.contraste() } else { self.p.texto };
        self.escribir(traducir(t), r, CUERPO, c, principal, Alineacion::Centro);
        clic
    }

    pub fn botones(&mut self, ts: &[(&str, bool)]) -> Option<usize> {
        let mut x = self.x;
        let mut sale = None;
        for (i, (t, principal)) in ts.iter().enumerate() {
            let w = self.ancho_texto(traducir(t), CUERPO) + 34;
            if x > self.x && x + w > self.x + self.w {
                x = self.x;
                self.y += 40;
            }
            if self.boton_en(x, self.y, w, t, *principal) {
                sale = Some(i);
            }
            x += w + 8;
        }
        self.y += 44;
        sale
    }

    fn etiqueta(&mut self, t: &str) -> (i32, i32) {
        let ancho = self.columna();
        let r = self.r(self.x, self.y, ancho, FILA - 8);
        self.escribir(traducir(t), r, CUERPO, self.p.texto, false, Alineacion::Izquierda);
        (self.x + ancho + 8, (self.w - ancho - 8).min(CONTROL))
    }

    fn columna(&self) -> i32 {
        (self.w * 38 / 100).min(COLUMNA)
    }

    pub fn vista(&mut self, id: u64, r: Rect, pintar: impl FnOnce(&mut Lienzo, Rect)) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        if self.m.vistas.len() > 64 {
            self.m.vistas.clear();
        }
        let img = self.m.vistas.entry((id, r.w, r.h, self.p.acento)).or_insert_with(|| {
            let mut px = vec![0; (r.w * r.h) as usize];
            pintar(&mut Lienzo::nuevo(r.w, r.h, &mut px), Rect::new(0, 0, r.w, r.h));
            Rc::new(Imagen { w: r.w, h: r.h, px })
        });
        self.l.imagen(img, r.x, r.y, 255);
    }

    pub fn llave(&mut self, id: u64, b: Rect, si: bool) {
        let f = self.m.hacia(id, si as u8 as f32);
        let c = self.p.control.mezcla(self.p.texto, 0.12).mezcla(self.p.acento, f);
        self.l.caja(b, b.h as f32 / 2., c, 255);
        let radio = b.h / 2 - esc(3, self.s);
        let cx = b.x + b.h / 2 + ((b.w - b.h) as f32 * f).round() as i32;
        self.l.circulo(cx, b.y + b.h / 2, radio, Color::BLANCO.mezcla(self.p.acento.contraste(), f), 255);
    }

    pub fn enlace(&mut self, t: &str) -> bool {
        let que = traducir(t);
        let w = self.ancho_texto(que, CUERPO);
        let r = self.r(self.x, self.y, w, 24);
        let c = self.p.acento.mezcla(self.p.texto, if self.raton_en(r) { 0.45 } else { 0.15 });
        self.escribir(que, r, CUERPO, c, false, Alineacion::Izquierda);
        let raya = self.r(self.x, self.y + 21, w, 1);
        self.l.caja(raya, 0., c, 200);
        self.y += 32;
        self.zona(t, r)
    }

    pub fn interruptor(&mut self, t: &str, detalle: &str, v: &mut bool) -> bool {
        let detalle = if detalle.is_empty() { "" } else { traducir(detalle) };
        let w = (self.w - 60).min(RENGLON);
        let de_detalle = if detalle.is_empty() { 0 } else { self.alto_detalle(detalle, w) };
        let alto = if detalle.is_empty() { FILA - 4 } else { 27 + de_detalle + 9 };
        let nombre = self.ancho_texto(traducir(t), CUERPO) + 4;
        let hueco = (self.columna() + 8).max(nombre + 10).min(self.w - 42);
        let fila = self.r(self.x, self.y, (hueco + 42).max(if detalle.is_empty() { 0 } else { w }), alto);
        let clic = self.clic(huella(self.sal, t), fila);
        if clic {
            *v = !*v;
        }
        let r = self.r(self.x, self.y + if detalle.is_empty() { 4 } else { 3 }, hueco - 6, if detalle.is_empty() { alto - 8 } else { 22 });
        self.escribir(traducir(t), r, CUERPO, self.p.texto, false, Alineacion::Izquierda);
        if !detalle.is_empty() {
            let r = self.r(self.x, self.y + 27, w, de_detalle + 2);
            self.parrafo(detalle, r, DETALLE, self.p.tenue, false, Alineacion::Izquierda, true);
        }
        let b = self.r(self.x + hueco, self.y + if detalle.is_empty() { (alto - 22) / 2 } else { 3 }, 42, 22);
        self.llave(huella(self.sal, t), b, *v);
        self.y += alto;
        clic
    }

    pub fn deslizador(&mut self, t: &str, v: &mut i32, min: i32, max: i32, unidad: &str) {
        let (x, w) = self.etiqueta(t);
        let id = huella(self.sal, t);
        let pista = self.r(x + 8, self.y + 15, w - 72, 4);
        let zona = self.r(x, self.y, w - 56, FILA - 8);
        if self.raton_en(zona) && self.e.pulsa {
            self.m.activo = Some(id);
        }
        if self.m.activo == Some(id) && self.e.abajo {
            let f = ((self.e.x - pista.x) as f32 / pista.w as f32).clamp(0., 1.);
            *v = min + (f * (max - min) as f32).round() as i32;
        }
        let f = (*v - min) as f32 / (max - min) as f32;
        let cx = pista.x + (pista.w as f32 * f) as i32;
        self.l.caja(pista, 2. * self.s, self.p.control.mezcla(self.p.texto, 0.12), 255);
        self.l.caja(Rect { w: cx - pista.x, ..pista }, 2. * self.s, self.p.acento, 255);
        let grande = self.raton_en(zona) || self.m.activo == Some(id);
        self.l.circulo(cx, pista.y + pista.h / 2, esc(if grande { 9 } else { 8 }, self.s), self.p.acento, 255);
        self.l.circulo(cx, pista.y + pista.h / 2, esc(3, self.s), self.p.tarjeta, 255);
        let r = self.r(x + w - 54, self.y, 54, FILA - 8);
        self.escribir(&format!("{v}{}", traducir(unidad)), r, CUERPO, self.p.tenue, false, Alineacion::Derecha);
        self.y += FILA - 4;
    }

    pub fn segmentos<T: PartialEq + Copy>(&mut self, t: &str, v: &mut T, ops: &[(T, &str)]) {
        let (x, w) = self.etiqueta(t);
        self.segmentos_en(x, self.y + 2, w.min(150 * ops.len() as i32), t, v, ops);
        self.y += FILA - 2;
    }

    pub fn opciones<T: PartialEq + Copy>(&mut self, id: &str, v: &mut T, ops: &[(T, &str)]) {
        self.segmentos_en(self.x, self.y + 2, self.w.min(150 * ops.len() as i32), id, v, ops);
        self.y += FILA - 2;
    }

    pub fn segmentos_en<T: PartialEq + Copy>(&mut self, x: i32, y: i32, w: i32, t: &str, v: &mut T, ops: &[(T, &str)]) {
        let n = ops.len() as i32;
        let cada = w / n;
        let textos: Vec<i32> = ops.iter().map(|o| self.ancho_texto(traducir(o.1), CUERPO) * 112 / 100).collect();
        let iguales = textos.iter().all(|t| t + 18 <= cada);
        let sobra = (w - textos.iter().sum::<i32>()) / n;
        let anchos: Vec<i32> = textos.iter().map(|t| if iguales { cada } else { t + sobra }).collect();
        let caja = self.r(x, y, anchos.iter().sum(), 30);
        self.l.caja(caja, esc(8, self.s) as f32, self.p.control, 255);
        let sitio = |i: usize| (anchos[..i].iter().sum::<i32>() as f32, anchos[i] as f32);
        let mut pulsada = None;
        for i in 0..ops.len() {
            let r = self.r(x + sitio(i).0 as i32, y, anchos[i], 30);
            if self.clic(huella(self.sal ^ i as u64 + 1, t), r) {
                pulsada = Some(i);
            }
        }
        if let Some(i) = pulsada {
            *v = ops[i].0;
        }
        let mut pastilla = (0., 0.);
        if let Some((px, pw)) = ops.iter().position(|o| o.0 == *v).map(sitio) {
            let id = huella(self.sal, t);
            let (px, pw) = (self.m.hacia(id ^ 0x5151, px), self.m.hacia(id ^ 0xA2A2, pw));
            pastilla = (px, px + pw);
            let mut r = self.r(x, y, 0, 30);
            (r.x, r.w) = (r.x + (px * self.s).round() as i32, (pw * self.s).round() as i32);
            self.l.caja(r.dentro(esc(3, self.s)), esc(6, self.s) as f32, self.p.acento, 255);
        }
        let mut x = x;
        for (i, (op, nombre)) in ops.iter().enumerate() {
            let r = self.r(x, y, anchos[i], 30);
            x += anchos[i];
            let puesto = *v == *op;
            if !puesto && self.raton_en(r) {
                self.l.caja(r.dentro(esc(3, self.s)), esc(6, self.s) as f32, self.p.texto, 18);
            }
            let (de, ancho) = sitio(i);
            let tapado = (pastilla.1.min(de + ancho) - pastilla.0.max(de)) / ancho.max(1.);
            let c = if tapado > 0.5 { self.p.acento.contraste() } else { self.p.texto };
            self.escribir(traducir(nombre), r, CUERPO, c, puesto, Alineacion::Centro);
        }
    }

    pub fn campo(&mut self, t: &str, valor: &str, pista: &str) -> Option<Rect> {
        let (x, w) = self.etiqueta(t);
        let r = self.r(x, self.y + 2, w, 30);
        let clic = self.clic(huella(self.sal, t), r);
        self.l.caja(r, esc(8, self.s) as f32, self.p.control, 255);
        if self.raton_en(r) {
            self.l.contorno(r, esc(8, self.s) as f32, self.s.max(1.), self.p.acento, 200);
        }
        let d = self.r(x + 10, self.y + 2, w - 20, 30);
        let (texto, c) = if valor.is_empty() { (traducir(pista), self.p.tenue) } else { (valor, self.p.texto) };
        self.escribir(texto, d, CUERPO, c, false, Alineacion::Izquierda);
        self.y += FILA - 2;
        clic.then_some(r)
    }

    pub fn etiqueta_sola(&mut self, t: &str) {
        let r = self.r(self.x, self.y, self.w, 24);
        self.escribir(traducir(t), r, CUERPO, self.p.texto, false, Alineacion::Izquierda);
        self.y += 28;
    }

    pub fn fichas(&mut self, ts: &[(&str, bool)]) -> Option<usize> {
        let mut x = self.x;
        let mut sale = None;
        for (i, (t, puesta)) in ts.iter().enumerate() {
            let w = self.ancho_texto(traducir(t), CUERPO) + 26;
            if x > self.x && x + w > self.x + self.w {
                x = self.x;
                self.y += 34;
            }
            let r = self.r(x, self.y, w, 28);
            if self.clic(huella(self.sal ^ 77, t), r) {
                sale = Some(i);
            }
            let sobre = self.raton_en(r);
            let fondo = if *puesta { self.p.acento } else { self.p.control };
            self.l.caja(r, r.h as f32 / 2., if sobre { fondo.mezcla(self.p.texto, 0.12) } else { fondo }, 255);
            let c = if *puesta { fondo.contraste() } else { self.p.texto };
            self.escribir(traducir(t), r, CUERPO, c, false, Alineacion::Centro);
            x += w + 6;
        }
        self.y += 40;
        sale
    }

    pub fn color(&mut self, t: &str, c: &mut Color) -> Option<Rect> {
        let (x, w) = self.etiqueta(t);
        let id = huella(self.sal, t);
        let muestra = self.r(x, self.y + 3, 56, 28);
        let codigo = self.r(x + 64, self.y + 3, 92, 28);
        if self.clic(id, muestra) {
            self.m.color_abierto = if self.m.color_abierto == Some(id) { None } else { Some(id) };
            self.m.hsv = c.hsv();
        }
        let radio = esc(8, self.s) as f32;
        self.l.caja(muestra, radio, *c, 255);
        self.l.contorno(muestra, radio, self.s.max(1.), self.p.texto, if self.raton_en(muestra) { 190 } else { 60 });
        self.l.caja(codigo, radio, self.p.control, 255);
        self.escribir(&c.hex(), codigo, CUERPO, self.p.texto, false, Alineacion::Centro);
        let editar = self.clic(id ^ 1, codigo);
        self.y += FILA - 4;

        if self.m.color_abierto == Some(id) {
            let (h, s, v) = self.m.hsv;
            if Color::de_hsv(h, s, v) != *c {
                self.m.hsv = c.hsv();
            }
            let ancho = w.min(300);
            let sv = self.r(x, self.y + 2, ancho, 130);
            let barra = self.r(x, self.y + 142, ancho, 16);
            for (n, r) in [(2u64, sv), (3, barra)] {
                if self.raton_en(r) && self.e.pulsa {
                    self.m.activo = Some(id ^ n);
                }
                if self.m.activo == Some(id ^ n) && self.e.abajo {
                    let fx = ((self.e.x - r.x) as f32 / (r.w - 1) as f32).clamp(0., 1.);
                    let fy = ((self.e.y - r.y) as f32 / (r.h - 1) as f32).clamp(0., 1.);
                    if n == 2 {
                        (self.m.hsv.1, self.m.hsv.2) = (fx, 1. - fy);
                    } else {
                        self.m.hsv.0 = fx * 359.9;
                    }
                    *c = Color::de_hsv(self.m.hsv.0, self.m.hsv.1, self.m.hsv.2);
                }
            }
            let (h, s, v) = self.m.hsv;
            self.l.cuadro_sv(sv, h);
            self.l.barra_tono(barra);
            let (px, py) = (sv.x + (s * (sv.w - 1) as f32) as i32, sv.y + ((1. - v) * (sv.h - 1) as f32) as i32);
            self.l.circulo(px, py, esc(8, self.s), Color::BLANCO, 255);
            self.l.circulo(px, py, esc(6, self.s), *c, 255);
            let bx = barra.x + (h / 360. * (barra.w - 1) as f32) as i32;
            self.l.caja(Rect::new(bx - esc(3, self.s), barra.y - esc(3, self.s), esc(6, self.s), barra.h + esc(6, self.s)), 3. * self.s, Color::BLANCO, 255);
            self.y += 172;
        }
        editar.then_some(codigo)
    }

    pub fn engranaje(&mut self, r: Rect, c: Color) {
        let medio = r.w as f32 / 2.;
        let dentro = |x: f32, y: f32| {
            let (dx, dy) = ((x - medio) / medio, (y - medio) / medio);
            let (d, a) = (dx.hypot(dy), dy.atan2(dx));
            let diente = (a * 8.).cos() > 0.;
            d > 0.32 && d < if diente { 0.98 } else { 0.74 }
        };
        let cob = |px: i32, py: i32| {
            let n = (0..16).filter(|i| dentro(px as f32 + (i % 4) as f32 / 4. + 0.125, py as f32 + (i / 4) as f32 / 4. + 0.125)).count();
            (n * 255 / 16) as u8
        };
        self.l.mascara(r, cob, c, 255);
    }

    pub fn nombrar(&mut self, r: Rect, nombre: &'static str) {
        if self.raton_en(r) {
            self.m.nombre = Some(traducir(nombre));
        }
    }

    pub fn zona(&mut self, nombre: &str, r: Rect) -> bool {
        self.clic(huella(self.sal ^ 991, nombre), r)
    }
}
