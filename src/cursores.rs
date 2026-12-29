//! Draws the mouse cursors and encodes them as `.cur` and `.ani`.

use crate::color::Color;
use crate::lienzo::Imagen;
use crate::modelo::{Cursores, FormaCursor};
use std::f32::consts::TAU;

type P = (f32, f32);

enum Pieza {
    Capsula(P, P, f32),
    Poligono(Vec<P>, f32),
    Anillo(P, f32, f32),
}

struct Capa {
    piezas: Vec<Pieza>,
    color: Color,
    borde: bool,
    alfa: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cual {
    Flecha,
    Texto,
    Espera,
    Cruz,
    Arriba,
    Nwse,
    Nesw,
    Lados,
    Vertical,
    Todos,
    Prohibido,
    Mano,
    Trabajando,
    Ayuda,
}

pub const TODOS: [(Cual, u32, &str); 14] = [
    (Cual::Flecha, 32512, "flecha"),
    (Cual::Texto, 32513, "texto"),
    (Cual::Espera, 32514, "espera"),
    (Cual::Cruz, 32515, "cruz"),
    (Cual::Arriba, 32516, "arriba"),
    (Cual::Nwse, 32642, "nwse"),
    (Cual::Nesw, 32643, "nesw"),
    (Cual::Lados, 32644, "lados"),
    (Cual::Vertical, 32645, "vertical"),
    (Cual::Todos, 32646, "todos"),
    (Cual::Prohibido, 32648, "prohibido"),
    (Cual::Mano, 32649, "mano"),
    (Cual::Trabajando, 32650, "trabajando"),
    (Cual::Ayuda, 32651, "ayuda"),
];

pub const CUADROS: usize = 16;

impl Cual {
    pub fn animado(self) -> bool {
        matches!(self, Cual::Espera | Cual::Trabajando)
    }

    fn punta(self, c: &Cursores) -> P {
        let o = origen(c);
        match self {
            Cual::Flecha | Cual::Trabajando | Cual::Ayuda if c.forma == FormaCursor::Punto => (o + 7.5, o + 7.5),
            Cual::Flecha | Cual::Trabajando | Cual::Ayuda => (o + 0.5, o + 0.5),
            Cual::Mano => (11., 3.),
            Cual::Arriba => (16., 3.),
            _ => (16., 16.),
        }
    }
}

fn origen(c: &Cursores) -> f32 {
    (c.grosor as f32 / 10.).max(1.4) + 0.6
}

fn distancia(p: &Pieza, x: f32, y: f32) -> f32 {
    let al_segmento = |a: P, b: P| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx * dx + dy * dy;
        let t = if l == 0. { 0. } else { (((x - a.0) * dx + (y - a.1) * dy) / l).clamp(0., 1.) };
        (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
    };
    match p {
        Pieza::Capsula(a, b, r) => al_segmento(*a, *b) - r,
        Pieza::Anillo(c, r, g) => ((x - c.0).hypot(y - c.1) - r).abs() - g / 2.,
        Pieza::Poligono(v, r) => {
            let mut d = f32::MAX;
            let mut dentro = false;
            for i in 0..v.len() {
                let (a, b) = (v[i], v[(i + 1) % v.len()]);
                d = d.min(al_segmento(a, b));
                if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                    dentro = !dentro;
                }
            }
            (if dentro { -d } else { d }) - r
        }
    }
}

fn doble(giro: f32, ancho: f32) -> Vec<Pieza> {
    let (s, c) = (giro * TAU).sin_cos();
    let g = |x: f32, y: f32| (16. + x * c - y * s, 16. + x * s + y * c);
    let punta = |k: f32| Pieza::Poligono(vec![g(11. * k, 0.), g((11. - ancho * 1.2) * k, -ancho), g((11. - ancho * 1.2) * k, ancho)], 0.8);
    vec![Pieza::Capsula(g(-6., 0.), g(6., 0.), if ancho < 4. { 1. } else { 1.3 }), punta(1.), punta(-1.)]
}

fn capas(cual: Cual, c: &Cursores, cuadro: usize) -> Vec<Capa> {
    use Pieza::*;
    let capa = |piezas, color, borde| Capa { piezas, color, borde, alfa: 1. };
    let o = origen(c);
    let en = |v: &[P], r| Poligono(v.iter().map(|p| (p.0 + o, p.1 + o)).collect(), r);
    let flecha = || match c.forma {
        FormaCursor::Clasica => {
            vec![capa(vec![en(&[(0.5, 0.6), (0.5, 19.2), (4.9, 15.2), (8.1, 22.2), (11.1, 20.8), (8., 14.), (13.9, 13.8)], 0.5)], c.color, true)]
        }
        FormaCursor::Moderna => vec![capa(vec![en(&[(1.3, 1.3), (7.3, 19.1), (10.5, 10.5), (19.1, 7.3)], 1.3)], c.color, true)],
        FormaCursor::Punto => {
            vec![capa(vec![Anillo((o + 7.5, o + 7.5), 6.4, 1.8)], c.color, true), capa(vec![Capsula((o + 7.5, o + 7.5), (o + 7.5, o + 7.5), 1.7)], c.acento, false)]
        }
    };
    let rueda = |x: f32, y: f32, r: f32, gordo: f32| {
        let mut v = vec![capa(vec![Anillo((x, y), r, gordo * 1.5)], c.color, true)];
        for n in 0..5 {
            let a = (cuadro as f32 / CUADROS as f32 - n as f32 * 0.055) * TAU;
            let p = (x + a.sin() * r, y - a.cos() * r);
            v.push(Capa { piezas: vec![Capsula(p, p, gordo * 0.75)], color: c.acento, borde: false, alfa: 1. - n as f32 * 0.17 });
        }
        v
    };
    match cual {
        Cual::Flecha => flecha(),
        Cual::Trabajando => {
            let mut v = flecha();
            v.extend(rueda(23.4, 23.4, 4.2, 2.3));
            v
        }
        Cual::Espera => rueda(16., 16., 8.5, 3.6),
        Cual::Ayuda => {
            let mut v = flecha();
            let mut signo: Vec<Pieza> = (0..8)
                .map(|n| {
                    let p = |n: i32| {
                        let a = (-0.25 + n as f32 * 0.0875) * TAU;
                        (24. + a.sin() * 3.2, 14.4 - a.cos() * 3.2)
                    };
                    Capsula(p(n), p(n + 1), 1.)
                })
                .collect();
            signo.push(Capsula((24., 17.6), (24., 19.6), 1.));
            signo.push(Capsula((24., 23.6), (24., 23.6), 1.3));
            v.push(capa(signo, c.color, true));
            v
        }
        Cual::Mano => {
            let dedos = vec![
                Capsula((11., 5.), (11., 17.), 1.9),
                Capsula((15.2, 13.), (15.2, 18.), 1.9),
                Capsula((19.2, 14.), (19.2, 19.), 1.9),
                Capsula((23., 15.4), (23., 20.), 1.8),
                Capsula((5.4, 17.2), (9.6, 22.4), 1.9),
                Poligono(vec![(11., 17.), (23., 17.), (23., 21.), (21., 27.), (12.4, 27.), (9., 21.)], 1.6),
            ];
            let entre = [13.1, 17.2, 21.2].map(|x| Capsula((x, 15.6), (x, 19.), 0.35));
            vec![capa(dedos, c.color, true), Capa { piezas: entre.into(), color: c.borde, borde: false, alfa: 0.75 }]
        }
        Cual::Texto => vec![capa(
            vec![
                Capsula((16., 7.), (16., 25.), 0.8),
                Capsula((16., 7.), (12.6, 5.4), 0.8),
                Capsula((16., 7.), (19.4, 5.4), 0.8),
                Capsula((16., 25.), (12.6, 26.6), 0.8),
                Capsula((16., 25.), (19.4, 26.6), 0.8),
            ],
            c.color,
            true,
        )],
        Cual::Cruz => vec![capa(vec![Capsula((16., 5.), (16., 27.), 0.8), Capsula((5., 16.), (27., 16.), 0.8)], c.color, true)],
        Cual::Arriba => vec![capa(vec![Poligono(vec![(16., 4.), (9.5, 12.), (22.5, 12.)], 0.9), Capsula((16., 11.), (16., 26.), 1.8)], c.color, true)],
        Cual::Lados => vec![capa(doble(0., 4.5), c.color, true)],
        Cual::Vertical => vec![capa(doble(0.25, 4.5), c.color, true)],
        Cual::Nwse => vec![capa(doble(0.125, 4.5), c.color, true)],
        Cual::Nesw => vec![capa(doble(-0.125, 4.5), c.color, true)],
        Cual::Todos => {
            let mut v = doble(0., 3.2);
            v.extend(doble(0.25, 3.2));
            vec![capa(v, c.color, true)]
        }
        Cual::Prohibido => vec![capa(vec![Anillo((16., 16.), 9., 3.4), Capsula((9.8, 9.8), (22.2, 22.2), 1.7)], Color(239, 68, 68), true)],
    }
}

pub fn dibujar(cual: Cual, c: &Cursores, lado: i32, cuadro: usize) -> Imagen {
    let k = lado as f32 / 32.;
    let capas = capas(cual, c, cuadro);
    let grosor = (c.grosor as f32 / 10.).max(1. / k);
    let mut px = vec![0u32; (lado * lado) as usize];
    let mut poner = |i: usize, color: Color, alfa: f32| {
        if alfa <= 0. {
            return;
        }
        let d = px[i];
        let mezcla = |s: u8, n: u32| (s as f32 * alfa + (d >> n & 255) as f32 * (1. - alfa)).round() as u32;
        px[i] = mezcla(255, 24) << 24 | mezcla(color.0, 16) << 16 | mezcla(color.1, 8) << 8 | mezcla(color.2, 0);
    };
    for y in 0..lado {
        for x in 0..lado {
            let i = (y * lado + x) as usize;
            let (fx, fy) = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
            for q in &capas {
                let d = |x: f32, y: f32| q.piezas.iter().map(|p| distancia(p, x, y)).fold(f32::MAX, f32::min);
                let cob = |d: f32| (0.5 - d * k).clamp(0., 1.);
                let a = d(fx, fy);
                if q.borde {
                    if c.sombra {
                        let s = d(fx - 0.6, fy - 1.2) - grosor;
                        poner(i, Color::NEGRO, (0.5 - s / 3.2).clamp(0., 1.) * 0.32);
                    }
                    poner(i, c.borde, cob(a - grosor));
                }
                poner(i, q.color, cob(a) * q.alfa);
            }
        }
    }
    Imagen { w: lado, h: lado, px }
}

pub fn punta(cual: Cual, c: &Cursores, lado: i32) -> (i32, i32) {
    let p = cual.punta(c);
    let f = |v: f32| ((v * lado as f32 / 32.) as i32).clamp(0, lado - 1);
    (f(p.0), f(p.1))
}

fn cur(i: &Imagen, (x, y): (i32, i32)) -> Vec<u8> {
    let mascara = ((i.w + 31) / 32 * 4 * i.h) as u32;
    let datos = 40 + (i.w * i.h * 4) as u32 + mascara;
    let mut v = vec![];
    let corto = |v: &mut Vec<u8>, n: i32| v.extend((n as u16).to_le_bytes());
    [0, 2, 1].into_iter().for_each(|n| corto(&mut v, n));
    v.extend([i.w as u8, i.h as u8, 0, 0]);
    corto(&mut v, x);
    corto(&mut v, y);
    [datos, 22, 40, i.w as u32, i.h as u32 * 2].into_iter().for_each(|n| v.extend(n.to_le_bytes()));
    corto(&mut v, 1);
    corto(&mut v, 32);
    v.extend([0u8; 24]);
    for y in (0..i.h).rev() {
        for x in 0..i.w {
            let p = i.px[(y * i.w + x) as usize];
            let a = p >> 24;
            let c = |n: u32| if a == 0 { 0 } else { ((p >> n & 255) * 255 / a).min(255) as u8 };
            v.extend([c(0), c(8), c(16), a as u8]);
        }
    }
    v.extend(std::iter::repeat_n(0u8, mascara as usize));
    v
}

fn ani(cuadros: &[Vec<u8>], pasos: u32) -> Vec<u8> {
    let trozo = |id: &[u8], d: &[u8]| {
        let mut v = [id, &(d.len() as u32).to_le_bytes(), d].concat();
        v.resize(v.len().next_multiple_of(2), 0);
        v
    };
    let n = cuadros.len() as u32;
    let cabeza: Vec<u8> = [36, n, n, 0, 0, 0, 0, pasos, 1].iter().flat_map(|x: &u32| x.to_le_bytes()).collect();
    let mut lista = b"fram".to_vec();
    cuadros.iter().for_each(|c| lista.extend(trozo(b"icon", c)));
    let dentro = [b"ACON".to_vec(), trozo(b"anih", &cabeza), trozo(b"LIST", &lista)].concat();
    trozo(b"RIFF", &dentro)
}

pub fn archivo(cual: Cual, c: &Cursores, lado: i32) -> Vec<u8> {
    let p = punta(cual, c, lado);
    if !cual.animado() {
        return cur(&dibujar(cual, c, lado, 0), p);
    }
    let v: Vec<Vec<u8>> = (0..CUADROS).map(|n| cur(&dibujar(cual, c, lado, n), p)).collect();
    ani(&v, 4)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_punta_cae_en_el_dibujo() {
        for forma in [FormaCursor::Clasica, FormaCursor::Moderna, FormaCursor::Punto] {
            for (lado, grosor) in [(24, 0), (32, 13), (48, 20), (96, 5), (160, 20)] {
                let c = Cursores { forma, grosor, ..Default::default() };
                for (q, _, n) in TODOS {
                    if q == Cual::Espera {
                        continue;
                    }
                    let (x, y) = punta(q, &c, lado);
                    let i = dibujar(q, &c, lado, 0);
                    assert!(i.px[(y * lado + x) as usize] >> 24 > 100, "{n} {forma:?} {lado}");
                    assert!(i.px[..lado as usize].iter().all(|p| p >> 24 < 150), "{n} {forma:?} {lado} se corta");
                }
            }
        }
    }

    #[test]
    fn archivos_bien_formados() {
        let c = Cursores::default();
        let v = archivo(Cual::Mano, &c, 48);
        assert_eq!(&v[..6], [0, 0, 2, 0, 1, 0]);
        assert_eq!((v[6], v[7], v[10], v[12]), (48, 48, 16, 4));
        assert_eq!(v.len(), 22 + 40 + 48 * 48 * 4 + 8 * 48);
        let a = archivo(Cual::Espera, &c, 32);
        assert_eq!((&a[..4], &a[8..16]), (&b"RIFF"[..], &b"ACONanih"[..]));
        assert_eq!(u32::from_le_bytes(a[4..8].try_into().unwrap()) as usize, a.len() - 8);
        assert_eq!(a.windows(4).filter(|w| w == b"icon").count(), CUADROS);
    }
}
