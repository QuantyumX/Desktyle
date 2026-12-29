//! The Desktyle logo, drawn here so one piece follows the accent color.

use crate::color::Color;
use crate::geometria::Rect;
use crate::lienzo::{Imagen, Lienzo};

const ANCHO: f32 = 260.;
const ALTO: f32 = 280.;
const HUECO: f32 = 16.;
const CAJA: Color = Color(0x15, 0x17, 0x1F);
const PIEZAS: Color = Color(0xF4, 0xF1, 0xEA);

fn pieza(l: &mut Lienzo, r: Rect, radios: [f32; 4], c: Color) {
    let (w, h) = (r.w as f32, r.h as f32);
    l.mascara(
        r,
        |x, y| {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let (izquierda, arriba) = (x < w / 2., y < h / 2.);
            let grande = (0..4).max_by(|a, b| radios[*a].total_cmp(&radios[*b])).unwrap_or(0);
            let en = |i: usize| {
                let k = radios[i];
                let dx = if matches!(i, 0 | 3) { k - x } else { x - (w - k) };
                let dy = if i < 2 { k - y } else { y - (h - k) };
                (dx > 0. && dy > 0.).then(|| (k - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0., 1.))
            };
            let suya = match (izquierda, arriba) {
                (true, true) => 0,
                (false, true) => 1,
                (false, false) => 2,
                (true, false) => 3,
            };
            (en(grande).or_else(|| en(suya)).unwrap_or(1.) * 255.) as u8
        },
        c,
        255,
    );
}

pub fn dibujar(l: &mut Lienzo, x: i32, y: i32, alto: i32, c: Color, acento: Color) {
    let k = alto as f32 / ALTO;
    let n = |v: f32| (v * k).round() as i32;
    let hueco = n(HUECO).max(1);
    let (ancho, x2, y2, medio) = (ancho(alto), n(128.), n(192.), n(148.));
    let (g, p, e) = (124. * k, 8. * k, 20. * k);
    let r = |dx: i32, dy: i32, w: i32, h: i32| Rect::new(x + dx, y + dy, w, h);
    pieza(l, r(0, 0, x2 - hueco, y2 - hueco), [e, p, p, p], c);
    pieza(l, r(0, y2, x2 - hueco, alto - y2), [p, p, p, e], c);
    pieza(l, r(x2, 0, ancho - x2, medio - hueco), [p, g, p, p], acento);
    pieza(l, r(x2, medio, ancho - x2, alto - medio), [p, p, g, p], c);
}

pub fn ancho(alto: i32) -> i32 {
    (alto as f32 * ANCHO / ALTO).round() as i32
}

pub fn icono(lado: i32, acento: Color) -> Imagen {
    let mut i = Imagen { w: lado, h: lado, px: vec![0; (lado * lado) as usize] };
    let mut l = Lienzo::nuevo(lado, lado, &mut i.px);
    l.caja(Rect::new(0, 0, lado, lado), lado as f32 * 0.23, CAJA, 255);
    let alto = (lado as f32 * if lado < 24 { 0.74 } else { 0.66 }).round() as i32;
    dibujar(&mut l, (lado - ancho(alto) + 1) / 2, (lado - alto) / 2, alto, PIEZAS, acento);
    i
}

const LOGOTIPO: &str = include_str!("logotipo.txt");
const IZQUIERDA: f32 = -4.;
const CON_BETA: f32 = 1878.;
const SIN_BETA: f32 = 1557.;
const ALTO_ENTERO: f32 = 357.;

struct Cobertura {
    w: usize,
    h: usize,
    area: Vec<f32>,
}

impl Cobertura {
    fn nueva(w: i32, h: i32) -> Self {
        let (w, h) = (w.max(1) as usize, h.max(1) as usize);
        Cobertura { w, h, area: vec![0.; (w + 2) * h] }
    }

    fn lado(&mut self, a: (f32, f32), b: (f32, f32)) {
        if a.1 == b.1 {
            return;
        }
        let (signo, a, b) = if a.1 < b.1 { (1., a, b) } else { (-1., b, a) };
        let paso = (b.0 - a.0) / (b.1 - a.1);
        let tope = self.w as f32;
        for fila in a.1.max(0.) as usize..(b.1.ceil().max(0.) as usize).min(self.h) {
            let (y0, y1) = (a.1.max(fila as f32), b.1.min(fila as f32 + 1.));
            if y1 <= y0 {
                continue;
            }
            let en = |y: f32| (a.0 + (y - a.1) * paso).clamp(0., tope);
            let (x0, x1) = (en(y0).min(en(y1)), en(y0).max(en(y1)));
            let alto = (y1 - y0) * signo;
            let base = fila * (self.w + 2);
            let mut antes = 0.;
            for x in x0 as usize..=(x1 as usize).min(self.w) {
                let d = x as f32 + 1.;
                let hasta = if x1 - x0 < 1e-4 {
                    d - x0.max(x as f32)
                } else {
                    let (p, q) = (x0.max(x as f32), x1.min(d));
                    let pasado = (x0.max(x as f32) - x0) / (x1 - x0);
                    pasado + (q - p) / (x1 - x0) * (d - (p + q) / 2.)
                };
                self.area[base + x] += (hasta - antes) * alto;
                antes = hasta;
            }
            self.area[base + x1 as usize + 1] += (1. - antes) * alto;
        }
    }

    fn trazo(&mut self, d: &str, punto: impl Fn(f32, f32) -> (f32, f32)) {
        let mut n = Vec::new();
        let (mut p, mut inicio) = ((0., 0.), (0., 0.));
        let mut resto = d.trim();
        while let Some(orden) = resto.chars().next() {
            let fin = resto[1..].find(|c: char| c.is_ascii_alphabetic()).map_or(resto.len(), |i| i + 1);
            n.clear();
            n.extend(resto[1..fin].split_ascii_whitespace().filter_map(|v| v.parse::<f32>().ok()));
            resto = &resto[fin..];
            let cada = match orden {
                'H' | 'V' => 1,
                'Q' => 4,
                'C' => 6,
                _ => 2,
            };
            for (i, v) in n.chunks_exact(cada).enumerate() {
                let q = match orden {
                    'H' => (v[0], p.1),
                    'V' => (p.0, v[0]),
                    _ => (v[cada - 2], v[cada - 1]),
                };
                match orden {
                    'M' if i == 0 => inicio = q,
                    'Q' | 'C' => {
                        let c1 = (v[0], v[1]);
                        let c2 = if orden == 'C' { (v[2], v[3]) } else { c1 };
                        const TRAMOS: usize = 10;
                        let mut de = p;
                        for k in 1..=TRAMOS {
                            let t = k as f32 / TRAMOS as f32;
                            let u = 1. - t;
                            let en = |a: f32, b: f32, c: f32, d: f32| {
                                if orden == 'C' { u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d } else { u * u * a + 2. * u * t * b + t * t * d }
                            };
                            let a = (en(p.0, c1.0, c2.0, q.0), en(p.1, c1.1, c2.1, q.1));
                            self.lado(punto(de.0, de.1), punto(a.0, a.1));
                            de = a;
                        }
                    }
                    _ => self.lado(punto(p.0, p.1), punto(q.0, q.1)),
                }
                p = q;
            }
            if orden == 'Z' {
                self.lado(punto(p.0, p.1), punto(inicio.0, inicio.1));
                p = inicio;
            }
        }
    }

    fn cerrar(mut self) -> Vec<f32> {
        let mut v = Vec::with_capacity(self.w * self.h);
        for fila in self.area.chunks_exact_mut(self.w + 2) {
            let mut suma = 0.;
            v.extend(fila[..self.w].iter().map(|a| {
                suma += a;
                suma.abs().min(1.)
            }));
        }
        v
    }
}

pub fn alto_entero(ancho: i32, beta: bool) -> i32 {
    (ancho as f32 * ALTO_ENTERO / if beta { CON_BETA } else { SIN_BETA }).ceil() as i32
}

pub fn entero(l: &mut Lienzo, x: i32, y: i32, ancho: i32, beta: bool, c: Color, acento: Color) {
    let k = ancho as f32 / if beta { CON_BETA } else { SIN_BETA };
    let r = Rect::new(x, y, ancho, alto_entero(ancho, beta));
    let partes = |nombres: &[&str]| {
        let mut m = Cobertura::nueva(r.w, r.h);
        for t in LOGOTIPO.split('[').filter_map(|t| t.split_once(']')).filter(|t| nombres.contains(&t.0)) {
            m.trazo(t.1, |x, y| ((x - IZQUIERDA) * k, (y - IZQUIERDA) * k));
        }
        m.cerrar()
    };
    let en = |x: i32, y: i32| (y * r.w + x) as usize;
    let letras = partes(&["texto"]);
    l.mascara(r, |x, y| (letras[en(x, y)] * 255.) as u8, c, 255);
    let (color, calado) = if beta { (partes(&["acento_cuarto", "acento_placa_beta"]), partes(&["fondo_letras_beta"])) } else { (partes(&["acento_cuarto"]), Vec::new()) };
    l.mascara(r, |x, y| (color[en(x, y)] * (1. - calado.get(en(x, y)).unwrap_or(&0.)) * 255.) as u8, acento, 255);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_piezas_no_se_tocan_ni_se_salen() {
        for alto in 9..80 {
            let (w, h) = (ancho(alto) + 2, alto + 2);
            let mut px = vec![0u32; (w * h) as usize];
            dibujar(&mut Lienzo::nuevo(w, h, &mut px), 1, 1, alto, Color(255, 0, 0), Color(0, 255, 0));
            let en = |x: i32, y: i32| px[(y * w + x) as usize];
            assert!((0..w).all(|x| en(x, 0) == 0 && en(x, h - 1) == 0) && (0..h).all(|y| en(0, y) == 0 && en(w - 1, y) == 0));
            assert!((2..w - 2).any(|x| (0..h).all(|y| en(x, y) == 0)), "{alto}");
            assert!(px.iter().all(|p| p & 0xFF_0000 == 0 || p & 0xFF00 == 0) && px.iter().any(|p| p & 0xFF00 != 0));
        }
    }

    #[test]
    fn la_cobertura_es_el_area_exacta() {
        let mut m = Cobertura::nueva(12, 6);
        m.trazo("M1.5 1H5.5V5H1.5ZM2.5 2V4H4.5V2Z M8 1L11 1L8 4Z", |x, y| (x, y));
        let v = m.cerrar();
        assert!((v.iter().sum::<f32>() - (16. - 4. + 4.5)).abs() < 1e-3, "{v:?}");
        assert!(v[12 + 1] == 0.5 && v[12 + 3] == 1. && v[2 * 12 + 3] == 0. && v[7] == 0.);
    }

    #[test]
    fn el_logotipo_entero_cabe_y_lleva_sus_dos_colores() {
        for (ancho, beta) in [(120, true), (184, true), (230, true), (230, false), (460, true)] {
            let (w, h) = (ancho + 2, alto_entero(ancho, beta) + 2);
            let mut px = vec![0u32; (w * h) as usize];
            entero(&mut Lienzo::nuevo(w, h, &mut px), 1, 1, ancho, beta, Color(255, 0, 0), Color(0, 255, 0));
            let cuantos = |canal: u32, x0: i32| px.iter().enumerate().filter(|(i, p)| *i as i32 % w >= x0 && *p & canal != 0).count();
            assert!(cuantos(0xFF_0000, 0) > 500 * ancho as usize / 460 && cuantos(0xFF00, 0) > 30, "{ancho}");
            let placa = 1 + ancho * 1565 / 1878;
            assert_eq!(beta, cuantos(0xFF_0000, placa) == 0 && cuantos(0xFF00, placa) > 20);
            assert!((0..w).all(|x| px[x as usize] == 0) && (0..h).all(|y| px[(y * w) as usize] == 0));
        }
    }
}
