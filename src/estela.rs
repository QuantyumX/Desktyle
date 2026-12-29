//! Mouse effects: math and drawing. The window lives in `win::estela`.

use crate::color::Color;
use crate::geometria::Rect;
use crate::lienzo::{pct, Lienzo};
use crate::modelo::{Colorido, EfectoClic, Estela, FormaClic, FormaEstela, Tinta};
use std::collections::VecDeque;
use std::f32::consts::TAU;

const TOPE: usize = 260;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Que {
    Disco,
    Anillo,
    Rayos,
    Punto,
    Estrella,
    Corazon,
    Papel,
    Burbuja,
}

struct Gota {
    que: Que,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    cae: f32,
    lado: f32,
    giro: f32,
    nace: f32,
    dura: f32,
    tinta: Tinta,
    tono: f32,
    pasa: f32,
    alfa: f32,
}

fn frena(v: f32) -> f32 {
    1. - (1. - v) * (1. - v)
}

impl Gota {
    fn en(&self, v: f32) -> (f32, f32) {
        (self.x + self.vx * frena(v), self.y + self.vy * frena(v) + self.cae * v * v)
    }

    fn vida(&self, ahora: f32) -> f32 {
        ((ahora - self.nace) / self.dura).clamp(0., 1.)
    }

    fn pintar(&self, l: &mut Lienzo, v: f32, (ox, oy): (f32, f32)) {
        let (x, y) = self.en(v);
        let (x, y) = (x - ox, y - oy);
        let alfa = |a: f32| (self.alfa * a.clamp(0., 1.) * 255.) as u8;
        let color = self.tinta.en(self.tono + self.pasa * v);
        match self.que {
            Que::Disco => {
                let (r, a) = (self.lado * (0.25 + 0.75 * frena(v)), 1. - v * v);
                disco_de(l, x, y, r, 1., &self.tinta, alfa(a * 0.75));
                if self.tinta.colores != Colorido::Varios {
                    l.arco(x, y, r, (self.lado / 14.).max(1.2), 0., 1., self.tinta.en(1.), alfa(a));
                }
            }
            Que::Anillo => l.arco(x, y, self.lado * (0.15 + 0.85 * frena(v)), (self.lado * 0.16 * (1. - v)).max(1.), 0., 1., color, alfa(1. - v * v)),
            Que::Rayos => {
                let (de, a) = (self.lado * (0.3 + 0.7 * frena(v)), self.lado * (0.45 + 0.55 * frena((v * 1.6).min(1.))));
                for i in 0..8 {
                    let (s, c) = ((i as f32 + 0.5) / 8. * TAU).sin_cos();
                    let color = self.tinta.en(if self.tinta.colores == Colorido::Dos { (i % 2) as f32 } else { i as f32 / 8. });
                    l.trazo(&[(x + c * de.min(a), y + s * de.min(a)), (x + c * a, y + s * a)], (self.lado * 0.11).max(1.5), |_| color, alfa(1. - v * v));
                }
            }
            Que::Punto => disco(l, x, y, self.lado * (1. - v * 0.7), 1., color, alfa(1. - v * v)),
            Que::Estrella => {
                let r = self.lado * (v * std::f32::consts::PI).sin().max(0.).sqrt();
                silueta(l, x, y, r, color, alfa(1. - v * v), |x, y| x.abs().sqrt() + y.abs().sqrt() <= 1.);
            }
            Que::Corazon => {
                let r = self.lado * (v * 6.).min(1.);
                silueta(l, x, y, r, color, alfa(1. - v * v * v), |x, y| {
                    let (x, y) = (x * 1.2, 0.1 - y * 1.2);
                    let q = x * x + y * y - 1.;
                    q * q * q <= x * x * y * y * y
                });
            }
            Que::Papel => {
                let (s, c) = (self.giro + v * 5.).sin_cos();
                let fino = 0.2 + 0.4 * (self.giro * 3. + v * 14.).sin().abs();
                silueta(l, x, y, self.lado, color, alfa((1. - v) * 3.), |x, y| (x * c + y * s).abs() <= 0.85 && (y * c - x * s).abs() <= fino);
            }
            Que::Burbuja => {
                let (r, a) = (self.lado * (0.4 + 0.6 * frena(v)), (1. - v) * 1.6);
                disco(l, x, y, r, 1., color, alfa(a * 0.18));
                l.arco(x, y, r, (r * 0.16).max(1.), 0., 1., color, alfa(a));
                disco(l, x - r * 0.35, y - r * 0.38, r * 0.17, 1., Color::BLANCO, alfa(a * 0.9));
            }
        }
    }
}

fn disco(l: &mut Lienzo, x: f32, y: f32, r: f32, borde: f32, c: Color, alfa: u8) {
    let m = r + 1.;
    let (x0, y0) = ((x - m).floor(), (y - m).floor());
    let lado = (2. * m).ceil() as i32 + 1;
    l.mascara(Rect::new(x0 as i32, y0 as i32, lado, lado), |i, j| (((r + 0.5 - (x0 + i as f32 + 0.5 - x).hypot(y0 + j as f32 + 0.5 - y)) / borde).clamp(0., 1.) * 255.) as u8, c, alfa);
}

fn disco_de(l: &mut Lienzo, x: f32, y: f32, r: f32, borde: f32, t: &Tinta, alfa: u8) {
    if t.colores == Colorido::Uno {
        return disco(l, x, y, r, borde, t.color, alfa);
    }
    let m = r + 1.;
    let (x0, y0) = ((x - m).floor(), (y - m).floor());
    let lado = (2. * m).ceil() as i32 + 1;
    let en = |i: i32, j: i32| (x0 + i as f32 + 0.5 - x, y0 + j as f32 + 0.5 - y);
    let cob = |i, j| {
        let (a, b) = en(i, j);
        (((r + 0.5 - a.hypot(b)) / borde).clamp(0., 1.) * 255.) as u8
    };
    let color = |i, j| {
        let (a, b) = en(i, j);
        t.en(if t.colores == Colorido::Dos { a.hypot(b) / r } else { a.atan2(-b) / TAU })
    };
    l.mascara_de(Rect::new(x0 as i32, y0 as i32, lado, lado), cob, color, alfa);
}

fn silueta(l: &mut Lienzo, x: f32, y: f32, r: f32, c: Color, alfa: u8, dentro: impl Fn(f32, f32) -> bool) {
    if r < 0.5 || alfa == 0 {
        return;
    }
    let (x0, y0) = ((x - r).floor(), (y - r).floor());
    let lado = (2. * r).ceil() as i32 + 1;
    let en = |i: i32, n: i32, de: f32, centro: f32| (de + i as f32 + (2 * n + 1) as f32 / 6. - centro) / r;
    l.mascara(Rect::new(x0 as i32, y0 as i32, lado, lado), |i, j| {
        let n = (0..9).filter(|n| dentro(en(i, n % 3, x0, x), en(j, n / 3, y0, y))).count();
        (n * 255 / 9) as u8
    }, c, alfa);
}

#[derive(Clone, Copy)]
struct Paso {
    x: f32,
    y: f32,
    cuando: f32,
    andado: f32,
}

#[derive(Default)]
pub struct Motor {
    gotas: Vec<Gota>,
    camino: VecDeque<Paso>,
    halo: Option<(f32, f32)>,
    antes: Option<(f32, f32)>,
    ahora: f32,
    andado: f32,
    sobra: f32,
    azar: u32,
}

impl Motor {
    fn azar(&mut self) -> f32 {
        let mut x = self.azar.max(1).wrapping_mul(0x9E37_79B9) | 1;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.azar = x;
        (x >> 8) as f32 / (1 << 24) as f32
    }

    fn soltar(&mut self, g: Gota) {
        if self.gotas.len() < TOPE {
            self.gotas.push(g);
        }
    }

    pub fn clic(&mut self, e: &EfectoClic, x: f32, y: f32, derecho: bool, k: f32) {
        let tinta = if derecho { Tinta { color: e.color_derecho, ..e.tinta } } else { e.tinta };
        let (lado, dura) = (e.tamano as f32 * k, e.ms as f32 / 1000.);
        let una = |que, nace| Gota { que, x, y, vx: 0., vy: 0., cae: 0., lado, giro: 0., nace, dura, tinta, tono: 0., pasa: 0., alfa: e.opacidad as f32 / 100. };
        let ahora = self.ahora;
        match e.forma {
            FormaClic::Ninguno => {}
            FormaClic::Circulo => self.soltar(una(Que::Disco, ahora)),
            FormaClic::Anillo => self.soltar(Gota { pasa: 1., ..una(Que::Anillo, ahora) }),
            FormaClic::Ondas => (0..3).for_each(|i| self.soltar(Gota { dura: dura * 0.6, tono: i as f32 / 2.5, ..una(Que::Anillo, ahora + dura * 0.2 * i as f32) })),
            FormaClic::Rayos => self.soltar(una(Que::Rayos, ahora)),
            FormaClic::Chispas => {
                for i in 0..18 {
                    let (a, r) = ((i as f32 + self.azar()) / 18. * TAU, lado * (0.45 + 0.5 * self.azar()));
                    let dura = dura * (0.6 + 0.4 * self.azar());
                    let g = (lado * 0.055).max(1.3 * k);
                    self.soltar(Gota { vx: a.cos() * r, vy: a.sin() * r, cae: lado * 0.25, lado: g, dura, tono: i as f32 * 0.381 % 1., ..una(Que::Punto, ahora) });
                }
            }
            FormaClic::Confeti => {
                for i in 0..26 {
                    let (a, r) = ((i as f32 + self.azar()) / 26. * TAU, lado * (0.35 + 0.65 * self.azar()));
                    let (giro, dura) = (self.azar() * TAU, dura * (0.7 + 0.3 * self.azar()));
                    let g = (lado * 0.07).max(2.5 * k);
                    self.soltar(Gota { vx: a.cos() * r, vy: a.sin() * r - lado * 0.3, cae: lado * 0.9, lado: g, giro, dura, tono: i as f32 * 0.381 % 1., ..una(Que::Papel, ahora) });
                }
            }
            FormaClic::Corazones => {
                for i in 0..6 {
                    let (vx, vy) = ((i as f32 - 2.5) / 2.5 * lado * 0.7 + (self.azar() - 0.5) * lado * 0.2, -lado * (0.5 + 0.5 * self.azar()));
                    let (g, dura) = (lado * (0.11 + 0.07 * self.azar()), dura * (0.7 + 0.3 * self.azar()));
                    self.soltar(Gota { vx, vy, lado: g, dura, tono: i as f32 / 5.5, ..una(Que::Corazon, ahora) });
                }
            }
        }
    }

    pub fn mover(&mut self, e: &Estela, x: f32, y: f32, k: f32) {
        let Some((ax, ay)) = self.antes.replace((x, y)) else {
            self.halo = (e.forma == FormaEstela::Halo).then_some((x, y));
            return;
        };
        let salto = (x - ax).hypot(y - ay);
        if salto == 0. {
            return;
        }
        match e.forma {
            FormaEstela::Ninguna => {}
            FormaEstela::Halo => self.halo = Some((x, y)),
            FormaEstela::Cinta | FormaEstela::Arcoiris => {
                if self.camino.is_empty() {
                    self.camino.push_back(Paso { x: ax, y: ay, cuando: self.ahora, andado: self.andado });
                }
                self.andado += salto;
                self.camino.push_back(Paso { x, y, cuando: self.ahora, andado: self.andado });
            }
            _ => {
                let lado = e.tamano as f32 * k;
                let cada = match e.forma {
                    FormaEstela::Puntos => lado * 1.6,
                    FormaEstela::Chispas => 7. * k,
                    FormaEstela::Estrellas => lado * 1.5,
                    _ => lado * 2.2,
                };
                self.sobra += salto;
                self.andado += salto;
                self.sobra = self.sobra.min(cada * 24.);
                while self.sobra >= cada {
                    self.sobra -= cada;
                    let f = 1. - (self.sobra / salto).min(1.);
                    self.suelta_una(e, ax + (x - ax) * f, ay + (y - ay) * f, lado, k);
                }
            }
        }
    }

    fn suelta_una(&mut self, e: &Estela, x: f32, y: f32, lado: f32, k: f32) {
        let mut al_lado = |m: f32| (self.azar() - 0.5) * 2. * m;
        let (a, b, c) = (al_lado(1.), al_lado(1.), al_lado(1.));
        let dura = e.ms as f32 / 1000.;
        let base = Gota { que: Que::Punto, x, y, vx: 0., vy: 0., cae: 0., lado: lado / 2., giro: 0., nace: self.ahora, dura, tinta: e.tinta, tono: a.abs(), pasa: 0., alfa: e.opacidad as f32 / 100. };
        self.soltar(match e.forma {
            FormaEstela::Chispas => Gota { vx: a * 16. * k, vy: b * 10. * k, cae: 26. * k, lado: lado / 2. * (0.6 + 0.4 * c.abs()), dura: dura * (0.6 + 0.4 * b.abs()), ..base },
            FormaEstela::Estrellas => Gota { que: Que::Estrella, x: x + a * lado * 0.6, y: y + b * lado * 0.6, cae: 8. * k, lado: lado * (0.55 + 0.45 * c.abs()), dura: dura * (0.7 + 0.3 * a.abs()), ..base },
            FormaEstela::Burbujas => Gota { que: Que::Burbuja, x: x + a * lado * 0.4, vx: b * 14. * k, vy: -(20. + 18. * c.abs()) * k, lado: lado * (0.35 + 0.3 * c.abs()), dura: dura * (0.7 + 0.3 * b.abs()), ..base },
            _ => Gota { tono: self.andado / k / 400. % 1. * (e.tinta.colores == Colorido::Varios) as u8 as f32, pasa: if e.tinta.colores == Colorido::Dos { 1. } else { 0. }, ..base },
        });
    }

    pub fn avanza(&mut self, dt: f32, ms: i32) {
        self.ahora += dt;
        let ahora = self.ahora;
        self.gotas.retain(|g| ahora < g.nace + g.dura);
        while self.camino.front().is_some_and(|p| ahora - p.cuando >= ms as f32 / 1000.) {
            self.camino.pop_front();
        }
        if self.camino.len() == 1 && self.gotas.is_empty() {
            self.camino.clear();
        }
        if !self.vivo() {
            self.ahora = 0.;
        }
    }

    pub fn vivo(&self) -> bool {
        !self.gotas.is_empty() || !self.camino.is_empty()
    }

    pub fn con_halo(&self) -> bool {
        self.halo.is_some()
    }

    pub fn sin_puntero(&mut self) {
        (self.halo, self.antes) = (None, None);
        self.camino.clear();
    }

    pub fn caja(&self, e: &Estela, k: f32) -> Option<Rect> {
        let mut c: Option<(f32, f32, f32, f32)> = None;
        let mut meter = |x: f32, y: f32, m: f32| {
            let (a, b, d, f) = c.unwrap_or((x, y, x, y));
            c = Some(if c.is_none() { (x - m, y - m, x + m, y + m) } else { (a.min(x - m), b.min(y - m), d.max(x + m), f.max(y + m)) });
        };
        let lado = e.tamano as f32 * k;
        if let Some((x, y)) = self.halo {
            meter(x, y, lado + 2.);
        }
        self.camino.iter().for_each(|p| meter(p.x, p.y, lado / 2. + 6.));
        for g in self.gotas.iter().filter(|g| self.ahora >= g.nace) {
            let (x, y) = g.en(g.vida(self.ahora));
            meter(x, y, g.lado * 1.1 + 3.);
        }
        c.map(|(a, b, d, f)| {
            let (x, y) = (a.floor() as i32, b.floor() as i32);
            Rect::new(x, y, d.ceil() as i32 - x, f.ceil() as i32 - y)
        })
    }

    pub fn pintar(&self, l: &mut Lienzo, o: (f32, f32), e: &Estela, k: f32) {
        self.cinta(l, o, e, k);
        if let Some((x, y)) = self.halo {
            let r = e.tamano as f32 * k;
            disco_de(l, x - o.0, y - o.1, r, (r * 0.22).max(1.), &e.tinta, pct(e.opacidad));
        }
        for g in self.gotas.iter().filter(|g| self.ahora >= g.nace) {
            g.pintar(l, g.vida(self.ahora), o);
        }
    }

    fn cinta(&self, l: &mut Lienzo, (ox, oy): (f32, f32), e: &Estela, k: f32) {
        if self.camino.len() < 2 {
            return;
        }
        let p: Vec<&Paso> = self.camino.iter().collect();
        let (lado, alfa, dura) = (e.tamano as f32 * k, e.opacidad as f32 / 100., e.ms as f32 / 1000.);
        let punto = |x: f32, y: f32, cuando: f32, andado: f32| {
            let queda = (1. - (self.ahora - cuando) / dura).clamp(0., 1.);
            let color = e.tinta.en(if e.tinta.colores == Colorido::Dos { 1. - queda } else { andado / k / 400. });
            (x - ox, y - oy, lado * queda.sqrt(), color, alfa * queda.sqrt())
        };
        let mut v = vec![punto(p[0].x, p[0].y, p[0].cuando, p[0].andado)];
        for i in 0..p.len() - 1 {
            let (a, b, c, d) = (p[i.saturating_sub(1)], p[i], p[i + 1], p[(i + 2).min(p.len() - 1)]);
            let largo = (c.x - b.x).hypot(c.y - b.y);
            let n = ((largo / (6. * k)) as i32).clamp(1, 12);
            for j in 1..=n {
                let t = j as f32 / n as f32;
                let curva = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2. * b + (c - a) * t + (2. * a - 5. * b + 4. * c - d) * t * t + (3. * b - a - 3. * c + d) * t * t * t);
                let desigual = |q: &Paso, r: &Paso| (q.x - r.x).hypot(q.y - r.y) > largo * 4.;
                let recta = |b: f32, c: f32| b + (c - b) * t;
                let (x, y) = if desigual(a, b) || desigual(c, d) { (recta(b.x, c.x), recta(b.y, c.y)) } else { (curva(a.x, b.x, c.x, d.x), curva(a.y, b.y, c.y, d.y)) };
                v.push(punto(x, y, recta(b.cuando, c.cuando), recta(b.andado, c.andado)));
            }
        }
        l.cinta(&v);
    }
}

pub fn conjuntos() -> Vec<(&'static str, EfectoClic, Estela)> {
    let uno = |n, (c, tc, derecho): (FormaClic, Tinta, Color), (e, te): (FormaEstela, Tinta)| (n, EfectoClic { tinta: tc, color_derecho: derecho, ..EfectoClic::de(c) }, Estela { tinta: te, ..Estela::de(e) });
    let (azul, rojo, oro) = (Color(56, 189, 248), Color(255, 59, 72), Color(255, 226, 130));
    let amarillo = Tinta::uno(Color::AMARILLO);
    vec![
        ("Sin efectos", EfectoClic::default(), Estela::default()),
        uno("Tutorial", (FormaClic::Circulo, amarillo, azul), (FormaEstela::Halo, amarillo)),
        uno("Señalar", (FormaClic::Anillo, Tinta::uno(rojo), azul), (FormaEstela::Cinta, Tinta::uno(rojo))),
        uno("Neón", (FormaClic::Ondas, Tinta::dos(Color(255, 64, 200), Color(120, 110, 255)), Color(120, 255, 214)), (FormaEstela::Cinta, Tinta::dos(Color(0, 229, 255), Color(150, 90, 255)))),
        uno("Fiesta", (FormaClic::Confeti, Tinta::varios(), azul), (FormaEstela::Arcoiris, Tinta::varios())),
        uno("Mágico", (FormaClic::Chispas, Tinta::dos(oro, Color(255, 150, 200)), Color(196, 160, 255)), (FormaEstela::Estrellas, Tinta::uno(oro))),
    ]
}

pub fn mejor_momento(clic: &EfectoClic) -> f32 {
    if clic.forma == FormaClic::Ninguno { 0.75 } else { 1.2 + clic.ms as f32 / 1000. * 0.42 }
}

const VUELTA: f32 = 3.6;

pub fn muestra(l: &mut Lienzo, r: Rect, clic: &EfectoClic, estela: &Estela, k: f32, t: f32) -> (f32, f32) {
    let (con_clic, con_estela) = (clic.forma != FormaClic::Ninguno, estela.forma != FormaEstela::Ninguna);
    let cabe = r.h as f32 * 0.44 / k;
    let clic = EfectoClic { tamano: clic.tamano.min(cabe as i32), ..clic.clone() };
    let estela = Estela { tamano: if estela.forma == FormaEstela::Halo { estela.tamano.min(cabe as i32) } else { estela.tamano }, ..estela.clone() };
    let en = |t: f32| {
        let (cx, cy) = (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.);
        if !con_estela {
            return (cx, cy);
        }
        let a = t / VUELTA * 2. * TAU;
        (cx + a.sin() * r.w as f32 * 0.32, cy + (2. * a).sin() * r.h as f32 * 0.2)
    };
    let t = t.rem_euclid(VUELTA);
    let mut m = Motor::default();
    // Fixed steps, so every spark looks the same in all frames.
    const PASO: f32 = 1. / 40.;
    let pasos = ((t + 1.2) / PASO) as i32;
    for i in 0..=pasos {
        let va = i as f32 * PASO - 1.2;
        let (x, y) = en(va);
        m.mover(&estela, x, y, k);
        if con_clic && i % 36 == 24 {
            m.clic(&clic, x, y, false, k);
        }
        m.avanza(PASO, estela.ms);
    }
    m.pintar(l, (0., 0.), &estela, k);
    en(pasos as f32 * PASO - 1.2)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CLICS: [FormaClic; 7] = [FormaClic::Circulo, FormaClic::Anillo, FormaClic::Ondas, FormaClic::Rayos, FormaClic::Chispas, FormaClic::Confeti, FormaClic::Corazones];
    const ESTELAS: [FormaEstela; 7] = [FormaEstela::Halo, FormaEstela::Cinta, FormaEstela::Arcoiris, FormaEstela::Puntos, FormaEstela::Chispas, FormaEstela::Estrellas, FormaEstela::Burbujas];

    fn cabe(m: &Motor, e: &Estela, k: f32) -> usize {
        let mut px = vec![0; 800 * 800];
        m.pintar(&mut Lienzo::nuevo(800, 800, &mut px), (0., 0.), e, k);
        let c = m.caja(e, k);
        let v: Vec<_> = (0..800 * 800).filter(|i| px[*i as usize] != 0).collect();
        for i in &v {
            assert!(c.is_some_and(|c| c.contiene(i % 800, i / 800)), "{:?}: {},{} fuera de {c:?}", e.forma, i % 800, i / 800);
        }
        v.len()
    }

    #[test]
    fn cada_clic_se_ve_cabe_y_se_acaba() {
        for f in CLICS {
            let c = EfectoClic::de(f);
            let (mut m, e) = (Motor::default(), Estela::default());
            m.clic(&c, 400., 400., false, 1.25);
            let mut visto = 0;
            for _ in 0..200 {
                m.avanza(0.01, e.ms);
                visto = visto.max(cabe(&m, &e, 1.25));
            }
            assert!(visto > 60, "{f:?} no se ve");
            assert!(!m.vivo() && m.caja(&e, 1.25).is_none(), "{f:?} no se acaba");
        }
    }

    #[test]
    fn cada_estela_se_ve_cabe_y_se_acaba() {
        for f in ESTELAS {
            let e = Estela::de(f);
            let mut m = Motor::default();
            let mut visto = 0;
            for i in 0..60 {
                let a = i as f32 * 0.2;
                m.mover(&e, 400. + a.cos() * 150., 400. + (a * 1.7).sin() * 150., 1.25);
                m.avanza(0.016, e.ms);
                visto = visto.max(cabe(&m, &e, 1.25));
            }
            assert!(visto > 200, "{f:?} no se ve");
            (0..200).for_each(|_| m.avanza(0.016, e.ms));
            assert!(!m.vivo(), "{f:?} no se acaba");
            assert_eq!(m.con_halo(), f == FormaEstela::Halo);
            m.sin_puntero();
            assert!(m.caja(&e, 1.).is_none());
        }
    }

    #[test]
    fn un_salto_enorme_no_llena_la_pantalla() {
        let e = Estela::de(FormaEstela::Chispas);
        let mut m = Motor::default();
        for i in 0..100 {
            m.mover(&e, (i % 2) as f32 * 5000., 0., 1.);
        }
        assert!(m.gotas.len() <= TOPE);
    }

    #[test]
    fn apagados_de_entrada_y_cada_uno_recuerda_lo_suyo() {
        let mut c = crate::modelo::Cursores::default();
        assert!(!c.algo());
        c.poner_clic(FormaClic::Anillo);
        c.clic.tinta = Tinta { con_tono: true, cuanto: 30, ..Tinta::varios() };
        let anillo = c.clic.clone();
        c.poner_clic(FormaClic::Confeti);
        c.poner_estela(FormaEstela::Halo);
        c.estela.tinta.color = Color(1, 2, 3);
        assert_eq!((c.clic_de(FormaClic::Anillo), c.clics.len()), (anillo.clone(), 1));
        c.usar(false);
        assert!(!c.algo());
        let c2: crate::modelo::Cursores = toml::from_str(&toml::to_string(&c).unwrap()).unwrap();
        assert_eq!(c, c2);
        c.usar(true);
        assert!(!c.activo && c.clic == EfectoClic::de(FormaClic::Confeti) && c.estela.tinta.color == Color(1, 2, 3));
        c.poner_clic(FormaClic::Anillo);
        assert!(c.clic == anillo && c.clics.is_empty());
    }

    #[test]
    fn lee_los_colores_de_antes() {
        let c: crate::modelo::Cursores = toml::from_str("[clic]\nforma = \"anillo\"\ncolor = \"#010203\"\ncolor_derecho = \"#040506\"\n").unwrap();
        assert_eq!((c.clic.forma, c.clic.tinta.color, c.clic.color_derecho), (FormaClic::Anillo, Color(1, 2, 3), Color(4, 5, 6)));
    }

    #[test]
    fn el_tono_se_nota_en_los_de_varios_colores() {
        let t = Tinta { con_tono: true, tono: Color(0, 0, 255), cuanto: 100, ..Tinta::varios() };
        assert!((0..10).all(|i| t.en(i as f32 / 10.) == Color(0, 0, 255)));
        assert_ne!(Tinta { cuanto: 40, ..t }.en(0.), Tinta { cuanto: 40, ..t }.en(0.3));
    }
}
