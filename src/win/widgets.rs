//! Widget drawing and button layout.

use super::musica::{Cancion, Pulsacion};
use super::texto::{Texto, Tipo};
use crate::idioma::{t, tf};
use crate::color::Color;
use crate::correo::{cuando, Buzon, Fallo, Mensaje};
use crate::barra::Pieza;
use crate::equipo::{avisos, duracion, tamano, Historial, Muestra, HISTORIAL};
use crate::fechas::*;
use crate::geometria::{esc, Rect};
use crate::lienzo::{Imagen, Lienzo};
use crate::lista::toca_carpeta;
use crate::modelo::*;
use crate::pilas::{Aparato, Forma};
use crate::sonido::{Cuadro, BANDAS};
use std::sync::Arc;

#[derive(Default)]
pub struct Datos {
    pub ahora: Ahora,
    pub historial: Historial,
    pub cancion: Option<Cancion>,
    pub local: Option<Cancion>,
    pub ultima_local: bool,
    pub cuadro: Cuadro,
    pub denegado: bool,
    pub correo: Buzon,
    pub estado_correo: EstadoCorreo,
    pub pilas: Option<Vec<Aparato>>,
    pub desfase: i64,
    pub nivel: (f32, bool),
    portadas: Vec<(Arc<Imagen>, i32, Imagen)>,
}

impl Datos {
    pub fn ejemplo() -> Datos {
        let cancion = Cancion { titulo: t("Tu canción").into(), artista: t("Quien la canta").into(), sonando: true, posicion: 80., duracion: 200., ..Default::default() };
        let m = |de: &str, asunto: &str, fecha, visto| Mensaje { de: t(de).into(), asunto: t(asunto).into(), fecha, visto, hilo: 0 };
        let mensajes = vec![
            m("Universidad", "Horario de la semana", 36000, false),
            m("Una amiga", "¿Quedamos el sábado?", 30600, false),
            m("Tienda", "Tu pedido está en camino", 28200, true),
            m("Banco", "Resumen del mes", 25200, true),
        ];
        let a = |n: &str, bateria, forma| Aparato { nombre: t(n).into(), conectado: true, bateria: Some(bateria), forma };
        let pilas = vec![a("Auriculares", 80, Forma::Auriculares), a("Ratón", 45, Forma::Raton), a("Mando", 15, Forma::Mando)];
        let ahora = Ahora { ano: 1970, mes: 1, dia: 1, hora: 10, ..Default::default() };
        Datos { historial: Historial::ejemplo(), cancion: Some(cancion), correo: Buzon { sin_leer: 2, mensajes }, nivel: (0.6, false), estado_correo: EstadoCorreo::Bien, pilas: Some(pilas), ahora, ..Default::default() }
    }

    pub fn es_carpeta(&self, f: Fuente) -> bool {
        let suena = |c: &Option<Cancion>| c.as_ref().map(|c| c.sonando);
        toca_carpeta(f, suena(&self.cancion), suena(&self.local), self.ultima_local)
    }

    pub fn cancion_de(&self, f: Fuente) -> Option<&Cancion> {
        if self.es_carpeta(f) { self.local.as_ref() } else { self.cancion.as_ref() }
    }

    fn portada(&mut self, f: Fuente, lado: i32) -> Option<&Imagen> {
        let p = self.cancion_de(f)?.portada.clone()?;
        let es = |x: &(Arc<Imagen>, i32, Imagen)| Arc::ptr_eq(&x.0, &p) && x.1 == lado;
        if !self.portadas.iter().any(es) {
            self.portadas.retain(|x| Arc::strong_count(&x.0) > 1);
            if self.portadas.len() > 8 {
                self.portadas.clear();
            }
            self.portadas.push((p.clone(), lado, p.cuadrada(lado)));
        }
        self.portadas.iter().find(|x| es(x)).map(|x| &x.2)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boton {
    Musica(Pulsacion),
    Avance,
    Volumen,
    Silencio,
    MesAntes,
    MesDespues,
    MesHoy,
    Mensaje(u8),
    Buzon,
}

impl Boton {
    pub fn nombre(self) -> Option<&'static str> {
        match self {
            Boton::Musica(p) => Some(p.nombre()),
            Boton::MesAntes => Some(t("Mes anterior")),
            Boton::MesDespues => Some(t("Mes siguiente")),
            Boton::Silencio => Some(t("Silenciar")),
            Boton::MesHoy | Boton::Mensaje(_) | Boton::Buzon | Boton::Avance | Boton::Volumen => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum EstadoCorreo {
    #[default]
    SinCuenta,
    SinServidor,
    SinClave,
    Leyendo,
    Bien,
    Fallo(Fallo),
}

const ALERTA: Color = Color(248, 113, 113);
const ATENCION: Color = Color(251, 191, 36);
const BIEN: Color = Color(74, 222, 128);

struct Pluma<'a, 'b> {
    l: &'a mut Lienzo<'b>,
    t: &'a mut Texto,
    e: &'a Estilo,
    escala: f32,
}

impl Pluma<'_, '_> {
    fn s(&self, v: i32) -> i32 {
        esc(v, self.escala)
    }

    fn tipo(&self, px: i32, alfa: u8, negrita: bool, alin: Alineacion) -> Tipo<'_> {
        Tipo { familia: &self.e.fuente, px, negrita, color: self.e.texto_color, alfa, alin, varias: false, sombra: self.e.texto_sombra }
    }

    fn escribir(&mut self, t: &str, r: Rect, px: i32, alfa: u8, negrita: bool, alin: Alineacion) {
        let e = self.e;
        let tipo = Tipo { familia: &e.fuente, ..self.tipo(px, alfa, negrita, alin) };
        self.t.dibujar(self.l, t, r, &tipo);
    }

    #[allow(clippy::too_many_arguments)]
    fn escribir_de(&mut self, color: Color, t: &str, r: Rect, px: i32, alfa: u8, negrita: bool, alin: Alineacion) {
        let e = self.e;
        let tipo = Tipo { familia: &e.fuente, color, ..self.tipo(px, alfa, negrita, alin) };
        self.t.dibujar(self.l, t, r, &tipo);
    }

    fn medir(&mut self, t: &str, px: i32, negrita: bool) -> i32 {
        let e = self.e;
        let tipo = Tipo { familia: &e.fuente, ..self.tipo(px, 255, negrita, Alineacion::Izquierda) };
        self.t.medir(t, &tipo)
    }

    fn encajar(&mut self, t: &str, w: i32, h: i32, negrita: bool) -> i32 {
        let ancho = self.medir(t, 100, negrita).max(1);
        (w * 100 / ancho).min(h * 100 / 135).max(8)
    }

    fn texto_px(&self) -> i32 {
        self.s(self.e.texto_tamano)
    }
}

pub fn zona(e: &Estilo, w: i32, h: i32, escala: f32) -> Rect {
    let s = |v| esc(v, escala);
    let (arriba, m) = (s(e.alto_titulo()), s(12.max(e.redondeo / 2)));
    Rect::new(m, arriba + if arriba > 0 { s(4) } else { m }, w - 2 * m, h - arriba - m - if arriba > 0 { s(4) } else { m })
}

pub fn botones(w: &Widget, z: Rect, escala: f32) -> Vec<(Boton, Rect)> {
    let s = |v| esc(v, escala);
    match w.clase {
        Clase::Calendario => {
            let lado = cabecera(z, escala);
            vec![
                (Boton::MesAntes, Rect::new(z.x, z.y, lado, lado)),
                (Boton::MesDespues, Rect::new(z.der() - lado, z.y, lado, lado)),
                (Boton::MesHoy, Rect::new(z.x + lado, z.y, z.w - 2 * lado, lado)),
            ]
        }
        Clase::Musica => {
            let d = Disposicion::nueva(w, z, escala);
            let lado = s(30);
            let mut v = vec![];
            if let Some(b) = d.botones {
                v.extend(PULSACIONES.into_iter().enumerate().map(|(i, p)| (Boton::Musica(p), Rect::new(b.x + i as i32 * lado, b.y + (b.h - lado) / 2, lado, lado))));
            }
            if let Some(r) = d.textos {
                v.push((Boton::Avance, Rect::new(r.x, r.aba() - s(12), r.w, s(16))));
            }
            if let Some(r) = d.volumen {
                let (altavoz, barra) = del_volumen(r, escala);
                v.extend([(Boton::Silencio, altavoz), (Boton::Volumen, Rect { y: r.y, h: r.h, ..barra })]);
            }
            v
        }
        Clase::Correo => {
            let mut v = vec![(Boton::Buzon, Rect { h: s(ALTO_BUZON), ..z })];
            v.extend((0..filas_de_correo(z, escala)).map(|i| (Boton::Mensaje(i as u8), fila_de_correo(z, escala, i))));
            v
        }
        _ => vec![],
    }
}

/// Speaker and bar.
fn del_volumen(r: Rect, escala: f32) -> (Rect, Rect) {
    let s = |v| esc(v, escala);
    let (lado, g) = (s(26), s(5).max(3));
    let x = r.x + lado + s(8);
    (Rect { w: lado, ..r }, Rect::new(x, r.y + (r.h - g) / 2, r.der() - s(6) - x, g))
}

/// How far along the button the mouse is, from 0 to 1.
pub fn parte(w: &Widget, z: Rect, escala: f32, b: Boton, x: i32) -> Option<f32> {
    let r = botones(w, z, escala).into_iter().find(|v| v.0 == b)?.1;
    Some(((x - r.x) as f32 / r.w.max(1) as f32).clamp(0., 1.))
}

const ALTO_BUZON: i32 = 28;
const ALTO_MENSAJE: i32 = 44;

fn filas_de_correo(z: Rect, escala: f32) -> i32 {
    ((z.h - esc(ALTO_BUZON + 4, escala)) / esc(ALTO_MENSAJE, escala).max(1)).clamp(0, 15)
}

fn fila_de_correo(z: Rect, escala: f32, i: i32) -> Rect {
    let alto = esc(ALTO_MENSAJE, escala);
    Rect::new(z.x, z.y + esc(ALTO_BUZON + 4, escala) + i * alto, z.w, alto)
}

#[allow(clippy::too_many_arguments)]
pub fn dibujar(l: &mut Lienzo, t: &mut Texto, w: &Widget, e: &Estilo, z: Rect, escala: f32, d: &mut Datos, mes: i32, sobre: Option<Boton>) {
    if z.w < 8 || z.h < 8 {
        return;
    }
    let mut p = Pluma { l, t, e, escala };
    match w.clase {
        Clase::Reloj => reloj(&mut p, w, z, &d.ahora),
        Clase::Calendario => calendario(&mut p, w, z, &d.ahora, mes),
        Clase::Musica => musica(&mut p, w, z, d),
        Clase::Monitor => monitor(&mut p, w, z, &d.historial),
        Clase::Diagnostico => diagnostico(&mut p, w, z, &d.historial),
        Clase::Correo => correo(&mut p, z, d, sobre),
        Clase::Baterias => baterias(&mut p, w, z, d.pilas.as_deref()),
    }
    let sonando = d.cancion_de(w.fuente).is_some_and(|c| c.sonando);
    for (b, r) in botones(w, z, escala) {
        if sobre == Some(b) && !matches!(b, Boton::Avance | Boton::Volumen) {
            p.l.caja(r, r.h as f32 * 0.3, e.acento.toque(), 60);
        }
        simbolo(&mut p, b, r, sonando);
    }
}

fn simbolo(p: &mut Pluma, b: Boton, r: Rect, sonando: bool) {
    let (cx, cy) = (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.);
    let (c, k) = (p.e.texto_color, p.escala);
    let mut angulo = |dir: f32| {
        let pts = [(cx - dir * 2.2 * k, cy - 4.5 * k), (cx + dir * 2.2 * k, cy), (cx - dir * 2.2 * k, cy + 4.5 * k)];
        p.l.trazo(&pts, 1.8 * k, |_| c, 220);
    };
    match b {
        Boton::MesAntes => return angulo(-1.),
        Boton::MesDespues => return angulo(1.),
        Boton::MesHoy | Boton::Mensaje(_) | Boton::Buzon | Boton::Avance | Boton::Volumen | Boton::Silencio => return,
        Boton::Musica(_) => {}
    }
    let caja = |x: f32, y: f32, w: f32, h: f32| Rect::new((cx + x * k).round() as i32, (cy + y * k).round() as i32, ((w * k).round() as i32).max(1), ((h * k).round() as i32).max(1));
    match b {
        Boton::Musica(Pulsacion::Alternar) if sonando => {
            p.l.caja(caja(-5., -6.5, 3.6, 13.), k, c, 240);
            p.l.caja(caja(1.6, -6.5, 3.6, 13.), k, c, 240);
        }
        Boton::Musica(Pulsacion::Alternar) => triangulo(p.l, cx - 4. * k, cy, 11. * k, 7. * k, c),
        Boton::Musica(Pulsacion::Siguiente) => {
            triangulo(p.l, cx - 5. * k, cy, 8. * k, 5. * k, c);
            p.l.caja(caja(3.4, -5., 2., 10.), k, c, 240);
        }
        _ => {
            triangulo(p.l, cx + 5. * k, cy, -8. * k, 5. * k, c);
            p.l.caja(caja(-5.4, -5., 2., 10.), k, c, 240);
        }
    }
}

fn triangulo(l: &mut Lienzo, x: f32, cy: f32, largo: f32, medio: f32, c: Color) {
    let (x0, x1) = (x.min(x + largo).floor() as i32, x.max(x + largo).ceil() as i32);
    let r = Rect::new(x0, (cy - medio).floor() as i32, x1 - x0, (2. * medio).ceil() as i32 + 1);
    let cob = |px: i32, py: i32| {
        let dentro = (0..16)
            .filter(|i| {
                let (fx, fy) = ((r.x + px) as f32 + (i % 4) as f32 / 4. + 0.125, (r.y + py) as f32 + (i / 4) as f32 / 4. + 0.125);
                let f = (fx - x) / largo;
                (0. ..=1.).contains(&f) && (fy - cy).abs() <= medio * (1. - f)
            })
            .count();
        (dentro * 255 / 16) as u8
    };
    l.mascara(r, cob, c, 240);
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sobre {
    Boton(Pulsacion),
    Altavoz,
    Barra,
    Cerrar,
}

impl Sobre {
    pub fn nombre(self) -> Option<&'static str> {
        match self {
            Sobre::Boton(p) => Some(p.nombre()),
            Sobre::Altavoz => Some(t("Silenciar")),
            Sobre::Cerrar => Some(t("Cerrar")),
            Sobre::Barra => None,
        }
    }
}

pub struct Emergente {
    pub w: i32,
    pub h: i32,
    portada: Rect,
    textos: Rect,
    botones: [Rect; 3],
    altavoz: Rect,
    pub barra: Rect,
    cifra: Rect,
    cerrar: Rect,
    aspa: i32,
    cancion: i32,
    volumen: i32,
}

const PULSACIONES: [Pulsacion; 3] = [Pulsacion::Anterior, Pulsacion::Alternar, Pulsacion::Siguiente];

impl Emergente {
    pub fn nuevo(cancion: bool, volumen: bool, escala: f32, como: &crate::modelo::Emergente) -> Emergente {
        let s = |v| esc(v, escala);
        let aspa = if como.cruz == Cruz::Nunca { 0 } else { s(como.cruz_tamano) };
        let zona = if aspa > 0 { aspa + s(11) } else { 0 };
        let izquierda = como.cruz_izquierda && aspa > 0;
        let (antes, despues) = if izquierda { (zona, 0) } else { (0, if cancion { 0 } else { zona }) };
        let (m, w) = (s(12), if cancion { s(380) } else { s(300) });
        let (hc, hv) = (if cancion { s(56) } else { 0 }, if volumen { s(28) } else { 0 });
        let entre = if cancion && volumen { s(8) } else { 0 };
        let lado = s(32);
        let bx = w - m - 3 * lado;
        let tx = m + hc + s(12);
        let y = m + hc + entre;
        let g = s(6);
        let bv = m + s(28) + s(10);
        let (ancho, alto) = (antes + w + despues, 2 * m + hc + entre + hv);
        let aire = s(4);
        let cx = if izquierda { aire } else { ancho - aire - zona };
        let cy = if cancion { aire } else { (alto - zona) / 2 };
        let mover = |r: Rect| Rect { x: r.x + antes, ..r };
        Emergente {
            w: ancho,
            h: alto,
            portada: mover(Rect::new(m, m, hc, hc)),
            textos: mover(Rect::new(tx, m, bx - s(8) - tx, hc)),
            botones: [0, 1, 2].map(|i| mover(Rect::new(bx + i * lado, m + (hc - lado) / 2, lado, lado))),
            altavoz: mover(Rect::new(m, y, s(28), hv)),
            barra: mover(Rect::new(bv, y + (hv - g) / 2, w - m - s(44) - bv, g)),
            cifra: mover(Rect::new(w - m - s(38), y, s(38), hv)),
            cerrar: Rect::new(cx, cy, zona, zona),
            aspa,
            cancion: hc,
            volumen: hv,
        }
    }

    pub fn en(&self, x: i32, y: i32) -> Option<Sobre> {
        if self.cerrar.contiene(x, y) {
            return Some(Sobre::Cerrar);
        }
        if self.cancion > 0 {
            if let Some(i) = self.botones.iter().position(|b| b.contiene(x, y)) {
                return Some(Sobre::Boton(PULSACIONES[i]));
            }
        }
        if self.volumen == 0 {
            return None;
        }
        let b = Rect { y: self.altavoz.y, h: self.volumen, ..self.barra };
        if self.altavoz.contiene(x, y) {
            Some(Sobre::Altavoz)
        } else {
            b.contiene(x, y).then_some(Sobre::Barra)
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn emergente(l: &mut Lienzo, t: &mut Texto, e: &Estilo, z: &Emergente, escala: f32, d: &mut Datos, f: Fuente, nivel: (f32, bool), sobre: Option<Sobre>, cruz: u8) {
    let mut p = Pluma { l, t, e, escala };
    let (c, acento) = (e.texto_color, e.acento);
    let encima = sobre == Some(Sobre::Cerrar);
    if z.aspa > 0 && (cruz > 0 || encima) {
        if encima {
            p.l.caja(z.cerrar, z.cerrar.w as f32 / 2., c, 30);
        }
        let (x, y) = (z.cerrar.x as f32 + z.cerrar.w as f32 / 2., z.cerrar.y as f32 + z.cerrar.h as f32 / 2.);
        let (d, grosor) = (z.aspa as f32 / 2. * 0.86, (z.aspa as f32 * 0.14).max(1.2));
        for s in [-1., 1.] {
            p.l.trazo(&[(x - d, y - d * s), (x + d, y + d * s)], grosor, |_| c, if encima { 255 } else { cruz });
        }
    }
    if z.cancion > 0 {
        match d.portada(f, z.portada.w) {
            Some(img) => p.l.imagen_redonda(img, z.portada.x, z.portada.y, escala * 8.),
            None => {
                p.l.caja(z.portada, escala * 8., c, 26);
                nota_musical(&mut p, z.portada);
            }
        }
        let px = p.s(e.texto_tamano.clamp(11, 15));
        if let Some(k) = d.cancion_de(f) {
            titulo_y_avance(&mut p, z.textos, &k.titulo, &k.artista, px, k.avance());
        }
        let sonando = d.cancion_de(f).is_some_and(|c| c.sonando);
        for (r, q) in z.botones.iter().zip(PULSACIONES) {
            if sobre == Some(Sobre::Boton(q)) {
                p.l.caja(*r, r.w as f32 / 2., c, 30);
            }
            simbolo(&mut p, Boton::Musica(q), *r, sonando);
        }
    }
    if z.volumen > 0 {
        let (v, silencio) = nivel;
        if sobre == Some(Sobre::Altavoz) {
            p.l.caja(z.altavoz, p.escala * 8., c, 30);
        }
        altavoz(&mut p, z.altavoz, if silencio { 0. } else { v });
        let b = z.barra;
        let radio = b.h as f32 / 2.;
        p.l.caja(b, radio, c, 45);
        let ancho = (b.w as f32 * v) as i32;
        if ancho > 0 {
            p.l.caja(Rect { w: ancho.max(b.h), ..b }, radio, if silencio { c } else { acento }, if silencio { 90 } else { 255 });
        }
        if sobre == Some(Sobre::Barra) {
            p.l.circulo(b.x + ancho, b.y + b.h / 2, b.h, c, 255);
        }
        let px = p.s(e.texto_tamano.clamp(11, 15));
        p.escribir(&format!("{}", (v * 100.).round() as i32), z.cifra, px + p.s(1), if silencio { 130 } else { 255 }, true, Alineacion::Derecha);
    }
}

fn altavoz(p: &mut Pluma, r: Rect, nivel: f32) {
    let (c, k) = (p.e.texto_color, p.escala);
    let (x, y) = (r.x as f32 + r.w as f32 / 2. - 3. * k, r.y as f32 + r.h as f32 / 2.);
    p.l.caja(Rect::new((x - 6. * k).round() as i32, (y - 2.5 * k).round() as i32, (4. * k).round() as i32, (5. * k).round() as i32), k, c, 235);
    triangulo(p.l, x + 2.5 * k, y, -9. * k, 6.5 * k, c);
    if nivel <= 0. {
        for d in [-1., 1.] {
            p.l.trazo(&[(x + 5.5 * k, y - 2.8 * k * d), (x + 11. * k, y + 2.8 * k * d)], 1.6 * k, |_| c, 235);
        }
        return;
    }
    p.l.arco(x + 2. * k, y, 4.5 * k, 1.6 * k, 0.14, 0.22, c, 235);
    if nivel > 0.5 {
        p.l.arco(x + 2. * k, y, 8. * k, 1.6 * k, 0.14, 0.22, c, 235);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum EnBarra {
    Boton(Pulsacion),
    Pieza(Pieza),
}

fn botones_de_barra(r: Rect, escala: f32) -> [Rect; 3] {
    let lado = esc(26, escala);
    let x = r.der() - 3 * lado - esc(4, escala);
    [0, 1, 2].map(|i| Rect::new(x + i * lado, r.y + (r.h - lado) / 2, lado, lado))
}

pub fn en_barra(piezas: &[(Pieza, Rect)], escala: f32, x: i32, y: i32) -> Option<EnBarra> {
    let (p, r) = piezas.iter().find(|(_, r)| r.contiene(x, y))?;
    let boton = botones_de_barra(*r, escala).iter().position(|b| b.contiene(x, y)).filter(|_| *p == Pieza::Musica);
    Some(boton.map_or(EnBarra::Pieza(*p), |i| EnBarra::Boton(PULSACIONES[i])))
}

pub fn barra(l: &mut Lienzo, t: &mut Texto, e: &Estilo, piezas: &[(Pieza, Rect)], escala: f32, d: &mut Datos, raton: Option<(i32, i32)>) {
    let mut p = Pluma { l, t, e, escala };
    let sobre = raton.and_then(|(x, y)| en_barra(piezas, escala, x, y));
    let (c, px) = (e.texto_color, p.s(12));
    for (pieza, r) in piezas {
        let encima = matches!(sobre, Some(EnBarra::Pieza(q)) if q == *pieza);
        p.l.caja(*r, 5. * escala, c, if encima { 26 } else { 1 });
        let z = Rect { x: r.x + p.s(6), w: r.w - p.s(12), ..*r };
        let lineas = |p: &mut Pluma, v: [(&str, String, Option<f32>); 2]| {
            let alto = z.h / 2;
            for (i, (nombre, dato, uso)) in v.iter().enumerate() {
                let f = Rect::new(z.x, z.y + i as i32 * alto, z.w, alto);
                p.escribir(nombre, f, p.s(11), 170, false, Alineacion::Izquierda);
                p.escribir_de(if uso.is_some_and(|u| u >= 90.) { ALERTA } else { c }, dato, f, px, 255, true, Alineacion::Derecha);
            }
        };
        match pieza {
            Pieza::Inicio => {
                let alto = p.s(20);
                let (x, y) = (r.x + (r.w - crate::logo::ancho(alto)) / 2, r.y + (r.h - alto) / 2);
                crate::logo::dibujar(p.l, x, y, alto, c, e.acento);
            }
            Pieza::Musica => {
                let lado = r.h - p.s(8);
                let caja = Rect::new(r.x + p.s(4), r.y + p.s(4), lado, lado);
                match d.portada(Fuente::Ambas, lado) {
                    Some(img) => p.l.imagen_redonda(img, caja.x, caja.y, escala * 5.),
                    None => {
                        p.l.caja(caja, escala * 5., c, 26);
                        nota_musical(&mut p, caja);
                    }
                }
                let b = botones_de_barra(*r, escala);
                let Some(k) = d.cancion_de(Fuente::Ambas) else { continue };
                let x = caja.der() + p.s(8);
                let textos = Rect::new(x, r.y, b[0].x - p.s(4) - x, r.h);
                let px = p.s(11);
                titulo_y_avance(&mut p, textos, &k.titulo, &k.artista, px, None);
                for (b, q) in b.iter().zip(PULSACIONES) {
                    if sobre == Some(EnBarra::Boton(q)) {
                        p.l.caja(*b, b.w as f32 / 2., c, 36);
                    }
                    simbolo(&mut p, Boton::Musica(q), *b, k.sonando);
                }
            }
            Pieza::Equipo => {
                let (a, b) = d.historial.ultima().map_or((None, None), |m| (Some(m.cpu), Some(m.memoria)));
                let cifra = |v: Option<f32>| v.map_or("–".into(), |v| format!("{v:.0} %"));
                lineas(&mut p, [("CPU", cifra(a), a), ("RAM", cifra(b), b)]);
            }
            Pieza::Red => {
                let v = |f: fn(&Muestra) -> f32| d.historial.ultima().map_or("–".into(), |m| format!("{}/s", tamano(f(m) as u64)));
                lineas(&mut p, [("↓", v(|m| m.baja), None), ("↑", v(|m| m.sube), None)]);
            }
            Pieza::Pilas => {
                let ancho = p.s(56);
                for (i, a) in d.pilas.iter().flatten().take(PILAS_EN_BARRA).enumerate() {
                    let f = Rect::new(z.x + i as i32 * ancho, r.y, ancho, r.h);
                    let (lado, px) = (p.s(20), p.s(15));
                    signo(&mut p, a.forma.signo(), Rect { w: lado, ..f }, px, c);
                    let dato = a.bateria.map_or("–".into(), |n| n.to_string());
                    let color = tono_de_pila(a.bateria, c);
                    p.escribir_de(color, &dato, Rect::new(f.x + p.s(23), f.y, f.w - p.s(23), f.h), p.s(13), 255, true, Alineacion::Izquierda);
                }
            }
            Pieza::Correo => {
                let (w, h) = (p.s(20), p.s(14));
                sobre_de_carta(&mut p, Rect::new(z.x, r.y + (r.h - h) / 2, w, h));
                let dato = match d.estado_correo {
                    EstadoCorreo::Bien => d.correo.sin_leer.to_string(),
                    EstadoCorreo::Leyendo => "…".into(),
                    EstadoCorreo::Fallo(Fallo::Red) => "–".into(),
                    _ => "!".into(),
                };
                let x = z.x + w + p.s(4);
                p.escribir(&dato, Rect::new(x, r.y, z.der() - x, r.h), p.s(14), 255, true, Alineacion::Centro);
            }
        }
    }
}

fn reloj(p: &mut Pluma, w: &Widget, z: Rect, a: &Ahora) {
    let fecha = fecha_larga(a);
    match w.reloj {
        FormaReloj::Digital => {
            let mitad = if w.horas24 { "" } else if a.hora < 12 { t("a. m.") } else { t("p. m.") };
            let h = hora(a, w.horas24, w.segundos);
            let molde: String = h.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
            let hueco = if mitad.is_empty() { z.w } else { z.w * 80 / 100 };
            let alto = if w.fecha { z.h * 74 / 100 } else { z.h };
            let px = p.encajar(&molde, hueco, alto, true);
            let px_f = if w.fecha { (px * 27 / 100).clamp(p.s(10), p.s(40)).min(p.encajar(&fecha, z.w, z.h, false)) } else { 0 };
            let (hh, hf) = (px * 125 / 100, px_f * 150 / 100);
            let y = z.y + (z.h - hh - hf) / 2;
            let ancho = p.medir(&h, px, true);
            let px_m = (px * 28 / 100).max(p.s(8));
            let resto = if mitad.is_empty() { 0 } else { p.medir(mitad, px_m, false) + px / 10 };
            let x = z.x + (z.w - ancho - resto) / 2;
            let c = if w.hora_realce { p.e.acento } else { p.e.texto_color };
            p.escribir_de(c, &h, Rect::new(x - 2, y, ancho + 4, hh), px, 255, true, Alineacion::Centro);
            p.escribir(mitad, Rect::new(x + ancho + px / 10, y + hh * 40 / 100, resto + 4, hh / 2), px_m, 190, false, Alineacion::Izquierda);
            if w.fecha {
                p.escribir(&fecha, Rect::new(z.x, y + hh, z.w, hf), px_f, 200, false, Alineacion::Centro);
            }
        }
        FormaReloj::Palabras => {
            let t = en_palabras(a.hora, a.minuto);
            let pie = if w.fecha { p.texto_px() * 170 / 100 } else { 0 };
            let h = (z.h - pie).max(1);
            let ancho = p.medir(&t, 100, true);
            let lineas = |px: i32| (ancho * px / 100 * 125 / 100 + z.w - 1) / z.w;
            let px = (p.s(10)..p.s(90)).rev().find(|px| lineas(*px) * px * 136 / 100 <= h && px * 5 <= z.w).unwrap_or(p.s(10));
            let n = if ancho * px / 100 <= z.w { 1 } else { lineas(px) };
            let alto = n * px * 136 / 100;
            let e = p.e;
            let color = if w.hora_realce { e.acento } else { e.texto_color };
            let tipo = Tipo { familia: &e.fuente, varias: true, color, ..p.tipo(px, 255, true, Alineacion::Centro) };
            p.t.dibujar(p.l, &t, Rect::new(z.x, z.y + (h - alto) / 2, z.w, alto), &tipo);
            if w.fecha {
                p.escribir(&fecha, Rect::new(z.x, z.aba() - pie, z.w, pie), p.texto_px(), 190, false, Alineacion::Centro);
            }
        }
        FormaReloj::Agujas => {
            let lado = w.fecha && z.w > z.h * 17 / 10;
            let pie = if w.fecha && !lado { p.texto_px() * 170 / 100 } else { 0 };
            let d = (z.h - pie).min(z.w).max(8);
            let cx = if lado { z.x as f32 + d as f32 / 2. } else { z.x as f32 + z.w as f32 / 2. };
            let (cy, r) = (z.y as f32 + (z.h - pie) as f32 / 2., d as f32 / 2.);
            let (c, acento) = (p.e.texto_color, p.e.acento);
            p.l.arco(cx, cy, r - 1.5, (r * 0.025).max(1.), 0., 1., c, 60);
            let en = |v: f32, k: f32| {
                let (s, co) = (v * std::f32::consts::TAU).sin_cos();
                (cx + s * r * k, cy - co * r * k)
            };
            for i in 0..12 {
                let v = i as f32 / 12.;
                let grande = i % 3 == 0;
                if w.numeros {
                    let (x, y) = en(v, 0.8);
                    let (px, lado) = ((r * if grande { 0.2 } else { 0.15 }) as i32, (r * 0.4) as i32);
                    let caja = Rect::new(x as i32 - lado / 2, y as i32 - lado / 2, lado, lado);
                    p.escribir(&(if i == 0 { 12 } else { i }).to_string(), caja, px.max(6), if grande { 240 } else { 150 }, grande, Alineacion::Centro);
                    continue;
                }
                p.l.trazo(&[en(v, if grande { 0.8 } else { 0.86 }), en(v, 0.92)], (r * if grande { 0.045 } else { 0.025 }).max(1.), |_| c, if grande { 220 } else { 110 });
            }
            let min = (a.minuto as f32 + a.segundo as f32 / 60. * w.segundos as i32 as f32) / 60.;
            let hor = ((a.hora % 12) as f32 + a.minuto as f32 / 60.) / 12.;
            let ch = if w.hora_realce { acento } else { c };
            p.l.trazo(&[en(hor, -0.08), en(hor, 0.5)], (r * 0.075).max(2.), |_| ch, 255);
            p.l.trazo(&[en(min, -0.08), en(min, 0.74)], (r * 0.05).max(1.5), |_| c, 255);
            if w.segundos {
                let v = a.segundo as f32 / 60.;
                p.l.trazo(&[en(v, -0.16), en(v, 0.8)], (r * 0.02).max(1.), |_| acento, 255);
            }
            p.l.trazo(&[(cx, cy)], (r * 0.13).max(3.), |_| acento, 255);
            if lado {
                let x = z.x + d + p.s(16);
                let r = Rect::new(x, z.y, z.der() - x, z.h);
                let (dia, resto) = fecha.split_once(", ").unwrap_or((&fecha, ""));
                let px = p.encajar(resto, r.w, z.h / 4, false).min(p.s(26));
                p.escribir(dia, Rect::new(r.x, r.y + r.h / 2 - px * 14 / 10, r.w, px * 14 / 10), px, 255, true, Alineacion::Izquierda);
                p.escribir(resto, Rect::new(r.x, r.y + r.h / 2, r.w, px * 14 / 10), px, 190, false, Alineacion::Izquierda);
            } else if w.fecha {
                p.escribir(&fecha, Rect::new(z.x, z.aba() - pie, z.w, pie), p.texto_px(), 200, false, Alineacion::Centro);
            }
        }
    }
}

fn cabecera(z: Rect, escala: f32) -> i32 {
    (z.h * 14 / 100).clamp(esc(22, escala), esc(44, escala))
}

fn calendario(p: &mut Pluma, w: &Widget, z: Rect, a: &Ahora, mes: i32) {
    if a.mes == 0 {
        return;
    }
    let (ano, m) = sumar_meses(a.ano, a.mes, mes);
    let cab = cabecera(z, p.escala);
    let cols = 7 + w.semanas as i32;
    let resto = Rect::new(z.x, z.y + cab, z.w, z.h - cab);
    let (cw, ch) = (resto.w as f32 / cols as f32, resto.h as f32 / 7.);
    let celda = |c: i32, f: i32| {
        let (x, y) = ((resto.x as f32 + c as f32 * cw) as i32, (resto.y as f32 + f as f32 * ch) as i32);
        Rect::new(x, y, (resto.x as f32 + (c + 1) as f32 * cw) as i32 - x, (resto.y as f32 + (f + 1) as f32 * ch) as i32 - y)
    };
    let nombre = t(MESES[(m - 1) as usize]);
    let nombre = format!("{}{} {ano}", nombre[..1].to_uppercase(), &nombre[1..]);
    let px_c = p.encajar(&nombre, z.w - 2 * cab, cab, true).min(p.s(22));
    p.escribir(&nombre, Rect::new(z.x + cab, z.y, z.w - 2 * cab, cab), px_c, 255, true, Alineacion::Centro);

    let px = ((cw * 0.46).min(ch * 0.66) as i32).clamp(p.s(8), p.s(24));
    let columna = |dia: i32| if w.desde_domingo { (dia + 1) % 7 } else { dia };
    let ini = w.semanas as i32;
    for (i, d) in iniciales().into_iter().enumerate() {
        p.escribir(d, celda(ini + columna(i as i32), 0), (px * 85 / 100).max(p.s(8)), 130, false, Alineacion::Centro);
    }
    let primera = columna(dia_semana(ano, m, 1));
    for d in 1..=dias_del_mes(ano, m) {
        let n = primera + d - 1;
        let r = celda(ini + n % 7, 1 + n / 7);
        let ds = dia_semana(ano, m, d);
        let hoy = mes == 0 && d == a.dia;
        if hoy {
            let radio = r.w.min(r.h) as f32 * 0.48;
            let acento = p.e.acento;
            p.l.trazo(&[(r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.)], radio * 2., |_| acento, 255);
            let e = p.e;
            let tipo = Tipo { familia: &e.fuente, color: acento.contraste(), sombra: false, ..p.tipo(px, 255, true, Alineacion::Centro) };
            p.t.dibujar(p.l, &d.to_string(), r, &tipo);
        } else {
            let (c, alfa) = match (ds >= 5, w.finde_realce) {
                (true, true) => (p.e.acento, 255),
                (true, _) => (p.e.texto_color, 150),
                _ => (p.e.texto_color, 245),
            };
            p.escribir_de(c, &d.to_string(), r, px, alfa, false, Alineacion::Centro);
        }
        if w.semanas && (d == 1 || n % 7 == 0) {
            let numero = if w.desde_domingo && ds == 6 { siguiente_semana(ano, m, d) } else { semana(ano, m, d) };
            p.escribir(&numero.to_string(), celda(0, 1 + n / 7), (px * 75 / 100).max(p.s(7)), 100, false, Alineacion::Centro);
        }
    }
}

fn siguiente_semana(a: i32, m: i32, d: i32) -> i32 {
    if d < dias_del_mes(a, m) {
        return semana(a, m, d + 1);
    }
    let (a, m) = sumar_meses(a, m, 1);
    semana(a, m, 1)
}

struct Disposicion {
    onda: Rect,
    portada: Option<Rect>,
    textos: Option<Rect>,
    botones: Option<Rect>,
    volumen: Option<Rect>,
}

impl Disposicion {
    fn nueva(w: &Widget, z: Rect, escala: f32) -> Disposicion {
        let s = |v| esc(v, escala);
        if w.volumen && z.h >= s(110) && z.w >= s(110) {
            let alto = s(24);
            let resto = Disposicion::nueva(&Widget { volumen: false, ..w.clone() }, Rect { h: z.h - alto - s(4), ..z }, escala);
            return Disposicion { volumen: Some(Rect::new(z.x, z.aba() - alto, z.w, alto)), ..resto };
        }
        let ancho_b = 3 * s(30);
        let hay = w.cancion || w.controles;
        if hay && w.onda == FormaOnda::Circulo && z.w > z.h * 16 / 10 {
            let onda = Rect::new(z.x, z.y, z.h, z.h);
            let x = onda.der() + s(14);
            let (tx, bx) = (if w.cancion { s(46) } else { 0 }, if w.controles && z.h >= s(80) { s(38) } else { 0 });
            let y = z.y + (z.h - tx - bx) / 2;
            return Disposicion {
                onda,
                portada: None,
                textos: w.cancion.then(|| Rect::new(x, y, z.der() - x, tx)),
                botones: (bx > 0).then(|| Rect::new(x - s(6), y + tx, ancho_b, bx)),
                volumen: None,
            };
        }
        let alto = if hay && z.h >= s(84) { s(46) } else { 0 };
        let onda = Rect::new(z.x, z.y, z.w, z.h - if alto > 0 { alto + s(8) } else { 0 });
        if alto == 0 {
            return Disposicion { onda, portada: None, textos: None, botones: None, volumen: None };
        }
        let fila = Rect::new(z.x, z.aba() - alto, z.w, alto);
        let botones = (w.controles && (z.w >= s(190) || !w.cancion)).then(|| {
            let x = if w.cancion { fila.der() - ancho_b } else { fila.x + (fila.w - ancho_b) / 2 };
            Rect::new(x, fila.y, ancho_b, fila.h)
        });
        let portada = (w.cancion && w.onda != FormaOnda::Circulo && z.w >= s(150)).then(|| Rect::new(fila.x, fila.y, alto, alto));
        let textos = w.cancion.then(|| {
            let x = portada.map_or(fila.x, |p| p.der() + s(10));
            Rect::new(x, fila.y, botones.map_or(fila.der(), |b| b.x - s(6)) - x, fila.h)
        });
        Disposicion { onda, portada, textos, botones, volumen: None }
    }
}

fn musica(p: &mut Pluma, w: &Widget, z: Rect, d: &mut Datos) {
    let sitio = Disposicion::nueva(w, z, p.escala);
    let (c, acento) = (p.e.texto_color, p.e.acento);
    if w.onda == FormaOnda::Circulo {
        let c = Corona::nueva(sitio.onda, p.escala, w);
        let r = Rect::new((c.cx - c.lado as f32 / 2.).round() as i32, (c.cy - c.lado as f32 / 2.).round() as i32, c.lado, c.lado);
        match if w.cancion { d.portada(w.fuente, c.lado) } else { None } {
            Some(img) => p.l.imagen_redonda(img, r.x, r.y, c.lado as f32),
            None => {
                p.l.caja(r, c.lado as f32, acento, 36);
                nota_musical(p, r.dentro(c.lado / 5));
            }
        }
    }

    if let Some(r) = sitio.portada {
        match d.portada(w.fuente, r.w) {
            Some(img) => p.l.imagen_redonda(img, r.x, r.y, p.escala * 8.),
            None => {
                p.l.caja(r, p.escala * 8., c, 26);
                nota_musical(p, r);
            }
        }
    }
    if let Some(r) = sitio.volumen {
        let (n, silencio) = d.nivel;
        let (z, b) = del_volumen(r, p.escala);
        altavoz(p, z, if silencio { 0. } else { n });
        let radio = b.h as f32 / 2.;
        p.l.caja(b, radio, c, 45);
        let ancho = (b.w as f32 * n) as i32;
        if ancho > 0 {
            p.l.caja(Rect { w: ancho.max(b.h), ..b }, radio, if silencio { c } else { acento }, if silencio { 90 } else { 255 });
        }
        p.l.circulo(b.x + ancho, b.y + b.h / 2, b.h, c, 255);
    }
    let Some(r) = sitio.textos else { return };
    let cancion = d.cancion_de(w.fuente);
    let (titulo, artista) = match cancion {
        Some(k) if !k.titulo.is_empty() => (k.titulo.as_str(), k.artista.as_str()),
        _ if w.fuente == Fuente::Carpeta => (t("No hay canciones"), t("Elige otra carpeta en Personalizar")),
        _ if d.cuadro.nivel > 0. => (t("Sonido del equipo"), ""),
        _ => (t("Nada sonando"), t("Pon música y aparecerá aquí")),
    };
    let px = p.texto_px();
    titulo_y_avance(p, r, titulo, artista, px, cancion.and_then(|c| c.avance()));
}

fn titulo_y_avance(p: &mut Pluma, r: Rect, titulo: &str, artista: &str, px: i32, avance: Option<f32>) {
    let (c, acento) = (p.e.texto_color, p.e.acento);
    let (h1, h2) = ((px + p.s(1)) * 145 / 100, if artista.is_empty() { 0 } else { px * 140 / 100 });
    let barra = if avance.is_some() { p.s(7) } else { 0 };
    let y = r.y + (r.h - h1 - h2 - barra) / 2;
    p.escribir(titulo, Rect::new(r.x, y, r.w, h1), px + p.s(1), 255, true, Alineacion::Izquierda);
    p.escribir(artista, Rect::new(r.x, y + h1, r.w, h2), px, 180, false, Alineacion::Izquierda);
    if let Some(f) = avance {
        let g = p.s(3).max(2);
        let b = Rect::new(r.x, y + h1 + h2 + p.s(4), r.w, g);
        p.l.caja(b, g as f32 / 2., c, 45);
        p.l.caja(Rect { w: ((b.w as f32 * f) as i32).max(g), ..b }, g as f32 / 2., acento, 255);
    }
}

fn nota_musical(p: &mut Pluma, r: Rect) {
    let c = p.e.texto_color;
    let (x, y, k) = (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2., r.w as f32 / 44.);
    p.l.trazo(&[(x - 5. * k, y + 7. * k), (x - 5. * k, y - 7. * k), (x + 7. * k, y - 10. * k), (x + 7. * k, y + 4. * k)], 2. * k, |_| c, 150);
    for (cx, cy) in [(x - 7.5 * k, y + 7. * k), (x + 4.5 * k, y + 4. * k)] {
        p.l.trazo(&[(cx, cy)], 6.5 * k, |_| c, 150);
    }
}

fn color_onda(w: &Widget, acento: Color, f: f32) -> Color {
    let f = if w.onda_mueve && w.onda_color != ColorOnda::Realce { 1. - (2. * (f / 2. - super::movimiento::fase_de_la_musica()).rem_euclid(1.) - 1.).abs() } else { f };
    match w.onda_color {
        ColorOnda::Realce => acento,
        ColorOnda::Degradado => {
            let (h, s, v) = acento.hsv();
            Color::de_hsv((h + 85. * f) % 360., s.max(0.55), v.max(0.85))
        }
        ColorOnda::Arcoiris => Color::de_hsv(300. * f, 0.68, 1.),
        ColorOnda::Propio => w.onda_a.mezcla(w.onda_b, f.clamp(0., 1.)),
    }
}

struct Corona {
    cx: f32,
    cy: f32,
    radio: f32,
    dentro: f32,
    n: usize,
    grosor: f32,
    lado: i32,
}

impl Corona {
    fn nueva(r: Rect, k: f32, w: &Widget) -> Corona {
        let radio = r.w.min(r.h) as f32 / 2.;
        let dentro = radio * 0.58;
        let n = ((radio * 4.) / (7. * k * w.grosor as f32 / 100.)).clamp(18., 72.) as usize / 2 * 2;
        let grosor = (std::f32::consts::TAU * dentro / n as f32 * (0.9 - w.hueco as f32 / 100.)).max(1.5);
        let (cx, cy) = (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.);
        Corona { cx, cy, radio, dentro, n, grosor, lado: (((dentro - grosor * 0.3) * 2.) as i32).max(1) }
    }
}

pub fn onda(l: &mut Lienzo, w: &Widget, e: &Estilo, z: Rect, k: f32, q: &Cuadro) {
    let r = Disposicion::nueva(w, z, k).onda;
    if r.w < 10 || r.h < 6 {
        return;
    }
    let antes = l.recortar(r);
    let ganancia = w.sensibilidad as f32 / 100.;
    let (acento, golpe) = (e.acento, (q.golpe * ganancia.min(1.4)).min(1.));
    let bandas = &q.bandas[w.reaccion as usize];
    let de = |v: &[f32; BANDAS], i: usize, n: usize| {
        let (a, b) = (i * BANDAS / n, ((i + 1) * BANDAS).div_ceil(n).min(BANDAS));
        (v[a..b.max(a + 1)].iter().fold(0f32, |m, v| m.max(*v)) * ganancia).min(1.)
    };
    let banda = |i: usize, n: usize| de(bandas, i, n);
    let pico = |i: usize, n: usize| de(&q.picos, i, n).max(banda(i, n));
    let vivos = matches!(w.onda_color, ColorOnda::Degradado | ColorOnda::Arcoiris);
    let sombra = if e.fondo.luz() > 0.6 && e.opacidad > 40 && vivos { 0.25 } else { 0. };
    let color = |f: f32| color_onda(w, acento, f).mezcla(Color::NEGRO, sombra);
    let en_x = |x: i32| color((x - r.x) as f32 / r.w as f32);
    let (rw, rh) = (r.w as f32, r.h as f32);
    let medio = r.y as f32 + rh / 2.;
    let grueso = w.grosor as f32 / 100.;
    if w.brillo && golpe > 0.02 && w.onda != FormaOnda::Circulo {
        let pts: Vec<(f32, f32)> = (0..=24)
            .map(|i| {
                let f = i as f32 / 24.;
                (r.x as f32 + f * rw, r.aba() as f32 - rh * golpe * 0.95 * (f * std::f32::consts::PI).sin().max(0.))
            })
            .collect();
        l.relleno(&pts, r.aba(), en_x, (70. * golpe) as u8);
    }
    match w.onda {
        FormaOnda::Barras | FormaOnda::Espejo | FormaOnda::Puntos => {
            let paso = if w.onda == FormaOnda::Puntos { 9. } else { 8. } * k * grueso;
            let n = ((rw / paso) as usize).clamp(5, BANDAS);
            let (paso, ancho) = (rw / n as f32, (rw / n as f32 * (1. - w.hueco as f32 / 100.)).max(1.));
            for i in 0..n {
                let c = color(i as f32 / (n - 1) as f32);
                let x = r.x as f32 + paso * (i as f32 + 0.5);
                match w.onda {
                    FormaOnda::Barras => {
                        let v = banda(i, n);
                        let marca = if w.marcas { (2. * k).max(1.) } else { 0. };
                        let alto = rh - 2. * marca;
                        let h = (alto * v).max(ancho.min(3. * k));
                        let (x0, an) = ((x - ancho / 2.).round() as i32, (ancho.round() as i32).max(1));
                        l.caja(Rect::new(x0, r.aba() - h as i32, an, h as i32), ancho / 2.5, c, 130 + (125. * v) as u8);
                        let p = pico(i, n);
                        if w.marcas && p > 0.02 {
                            let y = r.aba() as f32 - (alto * p).max(h) - 2. * marca;
                            l.caja(Rect::new(x0, y as i32, an, (marca.round() as i32).max(1)), marca / 2., c, 235);
                        }
                    }
                    FormaOnda::Espejo => {
                        let lejos = (2 * i as i32 - n as i32 + 1).unsigned_abs() as usize / 2;
                        let (j, m) = (lejos.min(n / 2), n / 2 + 1);
                        let v = banda(j, m);
                        let h = (rh * v).max(ancho.min(rh));
                        let linea = |l: &mut Lienzo, h: f32, alfa: u8| {
                            l.trazo(&[(x, medio - (h - ancho).max(0.) / 2.), (x, medio + (h - ancho).max(0.) / 2.)], ancho, |_| c, alfa)
                        };
                        if w.marcas && pico(j, m) > 0.02 {
                            linea(l, (rh * pico(j, m)).max(h), 60);
                        }
                        linea(l, h, 130 + (125. * v) as u8);
                    }
                    _ => {
                        let filas = ((rh / paso) as i32).max(2);
                        let en = |v: f32| (v * filas as f32).round() as i32;
                        let (llenas, alta) = (en(banda(i, n)), en(pico(i, n)) - 1);
                        for f in 0..filas {
                            let y = r.aba() as f32 - (f as f32 + 0.5) * rh / filas as f32;
                            let alfa = if f < llenas { 255 } else if w.marcas && f == alta { 190 } else { 30 };
                            l.trazo(&[(x, y)], ancho.min(rh / filas as f32), |_| c, alfa);
                        }
                    }
                }
            }
        }
        FormaOnda::Onda => {
            let n = q.onda.len();
            let pts: Vec<(f32, f32)> = (0..n)
                .map(|i| {
                    let f = i as f32 / (n - 1) as f32;
                    let borde = (f * std::f32::consts::PI).sin().max(0.).sqrt();
                    let v = (q.onda[i] * (1.7 + 0.9 * golpe) * ganancia).tanh();
                    (r.x as f32 + 2. * k + f * (rw - 4. * k), medio - v * borde * rh * 0.46)
                })
                .collect();
            if w.brillo {
                l.trazo(&pts, (7. + 7. * golpe) * k * grueso, en_x, 40 + (50. * golpe) as u8);
            }
            l.trazo(&pts, (2.2 + 1.2 * golpe) * k * grueso, en_x, 255);
        }
        FormaOnda::Lineas => {
            const N: usize = 5;
            for j in (0..N).rev() {
                let grupo = &bandas[j * BANDAS / N..(j + 1) * BANDAS / N];
                let mayor = grupo.iter().fold(0f32, |m, v| m.max(*v));
                let v = ((grupo.iter().sum::<f32>() / grupo.len() as f32 * 0.7 + mayor * 0.6) * ganancia).min(1.);
                let jf = j as f32;
                let pts: Vec<(f32, f32)> = (0..=60)
                    .map(|i| {
                        let f = i as f32 / 60.;
                        let sobre = (f * std::f32::consts::PI).sin().powi(2);
                        let a = f * (5. + jf * 2.3);
                        let y = (a + q.fase * (1.4 + jf * 0.35) + jf * 1.3).sin() * 0.7 + (a * 1.7 - q.fase * (1. + jf * 0.2)).sin() * 0.3;
                        (r.x as f32 + 2. * k + f * (rw - 4. * k), medio + y * sobre * rh * 0.48 * (0.05 + 0.95 * v))
                    })
                    .collect();
                let c = color(jf / (N - 1) as f32);
                l.trazo(&pts, (1.6 + 2.2 * v) * k * grueso, |_| c, 235 - 22 * j as u8);
            }
        }
        FormaOnda::Circulo => {
            let Corona { cx, cy, radio, dentro, n, grosor, .. } = Corona::nueva(r, k, w);
            let base = dentro + grosor + (radio - dentro) * 0.24 * golpe;
            if w.brillo && golpe > 0.02 {
                let c = color(0.);
                l.arco(cx, cy, dentro + (radio - dentro) * 0.3 * golpe, (radio - dentro) * 0.6 * golpe, 0., 1., c, (80. * golpe) as u8);
            }
            for i in 0..n {
                let cerca = i.min(n - 1 - i);
                let v = banda(cerca, n / 2);
                let (s, c) = ((0.5 + (i as f32 + 0.5) / n as f32) * std::f32::consts::TAU).sin_cos();
                let hasta = |v: f32| base + (radio - base - 0.6 * grosor).max(0.) * v;
                let col = color(cerca as f32 / (n / 2) as f32);
                l.trazo(&[(cx + s * base, cy - c * base), (cx + s * hasta(v), cy - c * hasta(v))], grosor, |_| col, 150 + (105. * v) as u8);
                let p = pico(cerca, n / 2);
                if w.marcas && p > v + 0.04 {
                    l.trazo(&[(cx + s * hasta(p), cy - c * hasta(p))], grosor, |_| col, 200);
                }
            }
        }
    }
    l.recorte = antes;
}

struct Medida {
    nombre: &'static str,
    valor: String,
    serie: Vec<f32>,
    limite: bool,
    tono: f32,
}

fn medidas(w: &Widget, h: &Historial) -> Vec<Medida> {
    let Some(m) = h.ultima() else { return vec![] };
    let mut v = Vec::new();
    let mut pct = |nombre, tono, f: &dyn Fn(&crate::equipo::Muestra) -> f32| {
        v.push(Medida { nombre: t(nombre), valor: format!("{:.0} %", f(m)), serie: h.0.iter().map(|m| f(m) / 100.).collect(), limite: true, tono })
    };
    if w.cpu {
        pct("CPU", 0., &|m| m.cpu);
    }
    if w.memoria {
        pct("Memoria", 60., &|m| m.memoria);
    }
    if w.gpu && m.gpu.is_some() {
        pct("GPU", 130., &|m| m.gpu.unwrap_or(0.));
    }
    if w.disco && m.disco.is_some() {
        pct("Disco", 210., &|m| m.disco.unwrap_or(0.));
    }
    if w.red {
        let total = |m: &crate::equipo::Muestra| m.baja + m.sube;
        let max = h.0.iter().map(total).fold(200_000., f32::max);
        let valor = format!("↓ {}/s  ↑ {}/s", tamano(m.baja as u64), tamano(m.sube as u64));
        v.push(Medida { nombre: t("Red"), valor, serie: h.0.iter().map(|m| total(m) / max).collect(), limite: false, tono: 290. });
    }
    v
}

fn monitor(p: &mut Pluma, w: &Widget, z: Rect, h: &Historial) {
    let v = medidas(w, h);
    let px = p.texto_px();
    if v.is_empty() {
        let t = t(if h.ultima().is_none() { "Leyendo…" } else { "Elige qué medir en Personalizar" });
        return p.escribir(t, z, px, 150, false, Alineacion::Centro);
    }
    let (n, acento, c) = (v.len() as i32, p.e.acento, p.e.texto_color);
    let (h0, sat, val) = acento.hsv();
    let color = |m: &Medida| match () {
        _ if m.limite && m.serie.last().is_some_and(|x| *x >= 0.9) => ALERTA,
        _ if w.medidas_color => Color::de_hsv((h0 + m.tono) % 360., sat.max(0.55), val.max(0.8)),
        _ => acento,
    };
    let ahora = |m: &Medida| m.serie.last().copied().unwrap_or(0.).clamp(0., 1.);
    let hueco = p.s(10);
    match w.monitor {
        FormaMonitor::Graficas => {
            let cols = if n > 1 && z.w >= p.s(240) { 2 } else { 1 };
            let filas = (n + cols - 1) / cols;
            let alto = (z.h - hueco * (filas - 1)) / filas;
            for (i, m) in v.iter().enumerate() {
                let i = i as i32;
                let solo = cols == 2 && i == n - 1 && n % 2 == 1;
                let ancho = if solo || cols == 1 { z.w } else { (z.w - hueco) / 2 };
                let r = Rect::new(z.x + (i % cols) * (ancho + hueco), z.y + (i / cols) * (alto + hueco), ancho, alto);
                p.l.caja(r, p.escala * 8., c, 16);
                let d = r.dentro(p.s(7));
                let lin = px * 140 / 100;
                p.escribir(m.nombre, Rect::new(d.x, d.y, d.w, lin), px, 185, false, Alineacion::Izquierda);
                let izq = d.x + p.medir(m.nombre, px, false) + p.s(6);
                p.escribir(&m.valor, Rect::new(izq, d.y, d.der() - izq, lin), px, 255, true, Alineacion::Derecha);
                let g = Rect::new(d.x, d.y + lin + p.s(3), d.w, d.h - lin - p.s(3));
                if g.h < p.s(6) {
                    continue;
                }
                let paso = g.w as f32 / (HISTORIAL - 1) as f32;
                let ini = HISTORIAL - m.serie.len();
                let pts: Vec<(f32, f32)> = m
                    .serie
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (g.x as f32 + (ini + i) as f32 * paso, g.aba() as f32 - 1. - v.clamp(0., 1.) * (g.h as f32 - 2.)))
                    .collect();
                let col = color(m);
                p.l.relleno(&pts, g.aba(), |_| col, 110);
                p.l.trazo(&pts, 1.6 * p.escala, |_| col, 255);
            }
        }
        FormaMonitor::Anillos => {
            let pie = px * 150 / 100;
            let lado = |cols: i32| {
                let filas = (n + cols - 1) / cols;
                ((z.w - hueco * (cols - 1)) / cols).min((z.h - hueco * (filas - 1)) / filas - pie)
            };
            let cols = (1..=n).max_by_key(|c| lado(*c)).unwrap_or(1);
            let (d, filas) = (lado(cols).max(p.s(20)), (n + cols - 1) / cols);
            let y0 = z.y + (z.h - filas * (d + pie) - (filas - 1) * hueco) / 2;
            for (i, m) in v.iter().enumerate() {
                let (f, col_i) = (i as i32 / cols, i as i32 % cols);
                let en_fila = if f == filas - 1 { n - f * cols } else { cols };
                let cw = z.w as f32 / en_fila as f32;
                let cx = z.x as f32 + (col_i as f32 + 0.5) * cw;
                let y = y0 + f * (d + pie + hueco);
                let g = (d as f32 * 0.1).max(2.);
                let radio = (d as f32 - g) / 2.;
                let (cy, col) = (y as f32 + d as f32 / 2., color(m));
                p.l.arco(cx, cy, radio, g, 0., 1., c, 30);
                p.l.arco(cx, cy, radio, g, 0., ahora(m).max(0.004), col, 255);
                let caja = Rect::new((cx - d as f32 * 0.36) as i32, y, (d as f32 * 0.72) as i32, d);
                if m.limite {
                    let t = p.encajar("100 %", caja.w, d / 2, true);
                    p.escribir(&m.valor, caja, t, 255, true, Alineacion::Centro);
                } else {
                    let (a, b) = m.valor.split_once("  ").unwrap_or((&m.valor, ""));
                    let t = p.encajar("↓ 88,8 MB/s", caja.w, d / 3, false);
                    p.escribir(a, Rect::new(caja.x, y + d / 2 - t * 14 / 10, caja.w, t * 14 / 10), t, 255, false, Alineacion::Centro);
                    p.escribir(b, Rect::new(caja.x, y + d / 2, caja.w, t * 14 / 10), t, 200, false, Alineacion::Centro);
                }
                p.escribir(m.nombre, Rect::new((cx - cw / 2.) as i32, y + d, cw as i32, pie), px, 190, false, Alineacion::Centro);
            }
        }
        FormaMonitor::Barras => {
            let alto = (z.h / n).min(p.s(52));
            let y0 = z.y + (z.h - alto * n) / 2;
            for (i, m) in v.iter().enumerate() {
                let r = Rect::new(z.x, y0 + i as i32 * alto, z.w, alto);
                barra_con_texto(p, r, m.nombre, &m.valor, ahora(m), color(m));
            }
        }
    }
}

fn barra_con_texto(p: &mut Pluma, r: Rect, nombre: &str, valor: &str, f: f32, color: Color) {
    let (px, c) = (p.texto_px(), p.e.texto_color);
    let g = p.s(5);
    let lin = (px * 140 / 100).min(r.h - g);
    let y = r.y + (r.h - lin - g - p.s(3)) / 2;
    p.escribir(nombre, Rect::new(r.x, y, r.w, lin), px, 190, false, Alineacion::Izquierda);
    let izq = r.x + p.medir(nombre, px, false) + p.s(8);
    p.escribir(valor, Rect::new(izq, y, r.der() - izq, lin), px, 255, true, Alineacion::Derecha);
    let b = Rect::new(r.x, y + lin + p.s(3), r.w, g);
    p.l.caja(b, g as f32 / 2., c, 34);
    if f > 0. {
        p.l.caja(Rect { w: ((b.w as f32 * f.min(1.)) as i32).max(g), ..b }, g as f32 / 2., color, 255);
    }
}

pub const PILAS_EN_BARRA: usize = 4;

fn signo(p: &mut Pluma, c: char, r: Rect, px: i32, color: Color) {
    let tipo = Tipo { familia: super::tareas::SIGNOS, px, negrita: false, color, alfa: 255, alin: Alineacion::Centro, varias: false, sombra: false };
    p.t.dibujar(p.l, &c.to_string(), r, &tipo);
}

fn tono_de_pila(n: Option<u8>, normal: Color) -> Color {
    match n {
        Some(0..=10) => ALERTA,
        Some(11..=20) => ATENCION,
        _ => normal,
    }
}

fn este_equipo() -> Option<Aparato> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut b = SYSTEM_POWER_STATUS::default();
    let hay = unsafe { GetSystemPowerStatus(&mut b) }.is_ok() && b.BatteryFlag & 128 == 0 && b.BatteryLifePercent <= 100;
    hay.then(|| Aparato { nombre: t("Este equipo").into(), conectado: true, bateria: Some(b.BatteryLifePercent), forma: Forma::Equipo })
}

fn baterias(p: &mut Pluma, w: &Widget, z: Rect, pilas: Option<&[Aparato]>) {
    let px = p.texto_px();
    let mut v: Vec<Aparato> = este_equipo().into_iter().filter(|_| w.este_equipo).collect();
    v.extend(pilas.unwrap_or_default().iter().cloned());
    if v.is_empty() {
        let nota = t(if pilas.is_none() { "Leyendo…" } else { "No hay ningún aparato Bluetooth conectado" });
        let e = p.e;
        let tipo = Tipo { familia: &e.fuente, varias: true, ..p.tipo(px, 170, false, Alineacion::Centro) };
        return p.t.dibujar(p.l, nota, z, &tipo);
    }
    let normal = p.s(44).max(px * 5 / 2);
    let alto = (z.h / v.len() as i32).clamp((px * 2).min(normal), normal);
    let (acento, texto) = (p.e.acento, p.e.texto_color);
    for (i, a) in v.iter().take((z.h / alto).max(1) as usize).enumerate() {
        let r = Rect::new(z.x, z.y + i as i32 * alto, z.w, alto);
        let lado = p.s(24);
        signo(p, a.forma.signo(), Rect { w: lado, ..r }, p.s(18), texto);
        let r = Rect::new(r.x + lado + p.s(10), r.y, r.w - lado - p.s(10), r.h);
        let valor = a.bateria.map_or("–".to_string(), |n| format!("{n} %"));
        let f = a.bateria.map_or(0., |n| n as f32 / 100.);
        barra_con_texto(p, r, &a.nombre, &valor, f, tono_de_pila(a.bateria, acento));
    }
}

fn sobre_de_carta(p: &mut Pluma, r: Rect) {
    let c = p.e.acento;
    let (x0, y0, x1, y1) = (r.x as f32, r.y as f32, r.der() as f32, r.aba() as f32);
    let g = 1.6 * p.escala;
    p.l.contorno(r, 3. * p.escala, g, c, 255);
    p.l.trazo(&[(x0 + g, y0 + g), ((x0 + x1) / 2., (y0 + y1) / 2. + g), (x1 - g, y0 + g)], g, |_| c, 255);
}

fn correo(p: &mut Pluma, z: Rect, d: &Datos, sobre: Option<Boton>) {
    let px = p.texto_px();
    let (c, acento) = (p.e.texto_color, p.e.acento);
    let cab = Rect { h: p.s(ALTO_BUZON), ..z };
    if sobre == Some(Boton::Buzon) {
        p.l.caja(cab, 6. * p.escala, c, 16);
    }
    let carta = Rect::new(z.x + p.s(3), z.y + (cab.h - p.s(13)) / 2, p.s(18), p.s(13));
    sobre_de_carta(p, carta);
    let x = carta.der() + p.s(10);
    let n = d.correo.sin_leer;
    let hay = !d.correo.mensajes.is_empty();
    let titulo = match (d.estado_correo, n) {
        (EstadoCorreo::Bien, 0) => t("Todo leído").to_string(),
        (EstadoCorreo::Bien, _) => tf("{} sin leer", &[&n]),
        (EstadoCorreo::Fallo(Fallo::Red), _) if hay => t("Sin conexión").into(),
        _ => t("Correo").into(),
    };
    p.escribir(&titulo, Rect::new(x, z.y, z.der() - x, cab.h), px + p.s(2), 255, true, Alineacion::Izquierda);

    let nota = match d.estado_correo {
        EstadoCorreo::SinCuenta => "Pulsa aquí arriba para añadir tu cuenta",
        EstadoCorreo::SinServidor => "Este correo aún no se puede leer. Pulsa arriba para ver por qué",
        EstadoCorreo::SinClave => "Falta la clave de aplicación. Pulsa arriba para ponerla",
        EstadoCorreo::Leyendo if !hay => "Leyendo…",
        EstadoCorreo::Fallo(Fallo::Clave) => "El servidor no acepta la clave. Pulsa arriba para cambiarla",
        EstadoCorreo::Fallo(_) if !hay => "No se puede conectar. Se vuelve a intentar solo",
        EstadoCorreo::Bien if !hay => "No hay correos",
        _ => "",
    };
    if !nota.is_empty() {
        let r = Rect::new(z.x, cab.aba(), z.w, z.aba() - cab.aba());
        let e = p.e;
        let tipo = Tipo { familia: &e.fuente, varias: true, ..p.tipo(px, 170, false, Alineacion::Centro) };
        return p.t.dibujar(p.l, t(nota), r, &tipo);
    }
    let filas = filas_de_correo(z, p.escala);
    for (i, m) in d.correo.mensajes.iter().take(filas as usize).enumerate() {
        let r = fila_de_correo(z, p.escala, i as i32);
        if sobre == Some(Boton::Mensaje(i as u8)) {
            p.l.caja(r, 6. * p.escala, c, 16);
        }
        if !m.visto {
            p.l.circulo(r.x + p.s(6), r.y + r.h / 2, p.s(3), acento, 255);
        }
        let x = r.x + p.s(16);
        let alto = (r.h - p.s(4)) / 2;
        let hora = cuando(m.fecha, &d.ahora, d.desfase);
        let pequeno = (px - p.s(1)).max(8);
        let ancho = p.medir(&hora, pequeno, false) + p.s(4);
        let derecha = r.der() - p.s(4);
        p.escribir(&hora, Rect::new(derecha - ancho, r.y + p.s(2), ancho, alto), pequeno, 150, false, Alineacion::Derecha);
        p.escribir(&m.de, Rect::new(x, r.y + p.s(2), derecha - ancho - p.s(6) - x, alto), px, if m.visto { 190 } else { 255 }, !m.visto, Alineacion::Izquierda);
        let asunto = if m.asunto.is_empty() { t("(sin asunto)") } else { &m.asunto };
        p.escribir(asunto, Rect::new(x, r.y + p.s(2) + alto, derecha - x, alto), px, if m.visto { 130 } else { 200 }, false, Alineacion::Izquierda);
    }
}

fn diagnostico(p: &mut Pluma, w: &Widget, z: Rect, h: &Historial) {
    let px = p.texto_px();
    let Some(m) = h.ultima() else { return p.escribir(t("Leyendo…"), z, px, 150, false, Alineacion::Centro) };
    let v = avisos(h);
    let cuantos = if v.len() == 1 { t("1 aviso").into() } else { tf("{} avisos", &[&v.len()]) };
    let (color, titulo) = match v.as_slice() {
        [] => (BIEN, t("Todo en orden").to_string()),
        [(true, _), ..] => (ALERTA, cuantos),
        _ => (ATENCION, cuantos),
    };
    let alto = px * 180 / 100;
    let r = p.s(6);
    let cy = z.y + alto / 2;
    p.l.circulo(z.x + r, cy, r + p.s(3), color, 60);
    p.l.circulo(z.x + r, cy, r, color, 255);
    let x = z.x + 2 * r + p.s(10);
    p.escribir(&titulo, Rect::new(x, z.y, z.der() - x, alto), px + p.s(2), 255, true, Alineacion::Izquierda);
    let mut y = z.y + alto + p.s(2);
    let lin = px * 150 / 100;
    for (urgente, t) in v.iter().take(3) {
        if y + lin > z.aba() {
            return;
        }
        let c = if *urgente { ALERTA } else { ATENCION };
        p.l.circulo(z.x + r, y + lin / 2, p.s(2), c, 255);
        p.escribir(t, Rect::new(x, y, z.der() - x, lin), px, 230, false, Alineacion::Izquierda);
        y += lin;
    }
    y += p.s(4);
    let acento = p.e.acento;
    let tono = |f: f32| if f >= 0.95 { ALERTA } else if f >= 0.9 { ATENCION } else { acento };
    let mut filas: Vec<(String, String, Option<f32>)> = Vec::new();
    for d in m.discos.iter().filter(|_| w.discos) {
        filas.push((tf("Disco {}", &[&d.nombre]), tf("{} libres", &[&tamano(d.libre)]), Some(d.usado() / 100.)));
    }
    filas.push((t("Memoria").into(), tf("{} de {}", &[&tamano(m.memoria_usada), &tamano(m.memoria_total)]), Some(m.memoria / 100.)));
    if let Some((c, enchufada)) = m.bateria.filter(|_| w.detalles) {
        filas.push((t("Batería").into(), format!("{c} %{}", if enchufada { t(", cargando") } else { "" }), None));
    }
    if let Some(si) = m.red.filter(|_| w.detalles) {
        filas.push((t("Red").into(), t(if si { "Conectada" } else { "Sin conexión" }).into(), None));
    }
    if w.detalles {
        filas.push((t("Encendido desde hace").into(), duracion(m.encendido), None));
    }
    for (n, valor, f) in filas {
        let alto = if f.is_some() { lin + p.s(12) } else { lin + p.s(3) };
        if y + alto > z.aba() + p.s(4) {
            break;
        }
        let r = Rect::new(z.x, y, z.w, alto);
        match f {
            Some(f) => barra_con_texto(p, r, &n, &valor, f, tono(f)),
            None => {
                p.escribir(&n, r, px, 190, false, Alineacion::Izquierda);
                let izq = r.x + p.medir(&n, px, false) + p.s(8);
                p.escribir(&valor, Rect::new(izq, r.y, r.der() - izq, r.h), px, 255, true, Alineacion::Derecha);
            }
        }
        y += alto;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_volumen_del_widget_cabe() {
        for escala in [1., 1.25, 2.] {
            for onda in [FormaOnda::Barras, FormaOnda::Circulo] {
                let estrecho = if onda == FormaOnda::Barras { 180 } else { 240 };
                for (w, h) in [(356, 166), (estrecho, 120), (120, 300)] {
                    let q = Widget { clase: Clase::Musica, onda, ..Default::default() };
                    let z = Rect::new(12, 12, esc(w, escala), esc(h, escala));
                    let v = botones(&q, z, escala);
                    assert!(v.iter().any(|b| b.0 == Boton::Volumen), "{w}x{h}");
                    assert!(v.iter().all(|(_, r)| r.w > 0 && r.x >= z.x - esc(6, escala) && r.der() <= z.der() && r.aba() <= z.aba()), "{w}x{h}: {v:?}");
                    for (i, a) in v.iter().enumerate() {
                        assert!(v[i + 1..].iter().all(|b| !a.1.pisa(&b.1)), "{w}x{h}: {v:?}");
                    }
                    let (_, barra) = *v.iter().find(|b| b.0 == Boton::Volumen).unwrap();
                    assert_eq!(parte(&q, z, escala, Boton::Volumen, barra.x), Some(0.));
                    assert_eq!(parte(&q, z, escala, Boton::Volumen, z.der() + 50), Some(1.));
                    let sin = botones(&Widget { volumen: false, ..q.clone() }, z, escala);
                    assert!(!sin.iter().any(|b| matches!(b.0, Boton::Volumen | Boton::Silencio)));
                }
            }
        }
    }

    #[test]
    fn el_emergente_cabe_y_se_acierta() {
        for escala in [0.7, 1., 1.25, 1.5, 3.2] {
            for (cancion, volumen, cruz_tamano, cruz_izquierda) in [(true, false), (false, true), (true, true)].iter().flat_map(|c| [(c.0, c.1, 9, false), (c.0, c.1, 18, true)]) {
                let como = crate::modelo::Emergente { cruz_tamano, cruz_izquierda, ..Default::default() };
                let z = Emergente::nuevo(cancion, volumen, escala, &como);
                let todo = Rect::new(0, 0, z.w, z.h);
                let medio = |r: Rect| (r.x + r.w / 2, r.y + r.h / 2);
                let (arriba, abajo) = ([z.portada, z.textos, z.botones[2]], [z.altavoz, z.barra, z.cifra]);
                for r in arriba.into_iter().filter(|_| cancion).chain(abajo.into_iter().filter(|_| volumen)) {
                    let (x, y) = medio(r);
                    assert!(todo.contiene(x, y) && r.der() <= z.w, "{cancion} {volumen} {escala}");
                }
                let en = |r: Rect| z.en(medio(r).0, medio(r).1);
                assert_eq!(en(z.cerrar), Some(Sobre::Cerrar));
                assert!(z.cerrar.x >= 0 && z.cerrar.der() <= z.w && z.cerrar.y >= 0 && z.cerrar.aba() <= z.h);
                assert!(!cancion || !z.cerrar.dentro(1).pisa(&z.botones[2]) || cruz_tamano > 9, "{escala}");
                assert!(!volumen || !z.cerrar.pisa(&z.barra) && !z.cerrar.pisa(&z.cifra));
                assert!(!cancion || en(z.botones[1]) == Some(Sobre::Boton(Pulsacion::Alternar)));
                if volumen {
                    assert_eq!(en(z.barra), Some(Sobre::Barra));
                    assert_eq!(en(z.altavoz), Some(Sobre::Altavoz));
                    assert!(z.cifra.x >= z.barra.der());
                }
                assert!(!cancion || z.textos.w > 0 && z.textos.der() <= z.botones[0].x);
            }
        }
    }
}
