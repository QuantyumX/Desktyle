//! Animation curves and image blending. Timings follow transitions.dev.

use crate::geometria::Rect;
use std::time::Instant;

pub const BREVE: f32 = 0.08;
pub const RAPIDO: f32 = 0.12;
pub const NORMAL: f32 = 0.18;
pub const LARGO: f32 = 0.24;
pub const CIRCULO: f32 = 0.32;

/// A late frame delays the animation instead of skipping ahead.
#[derive(Clone, Copy, Default, Debug)]
pub struct Paso {
    va: f32,
    antes: Option<Instant>,
}

impl Paso {
    pub fn avanza(&mut self) -> f32 {
        let ahora = Instant::now();
        self.va += self.antes.map_or(0., |t| (ahora - t).as_secs_f32().min(1. / 30.));
        self.antes = Some(ahora);
        self.va
    }

    pub fn lleva(&self) -> f32 {
        self.va
    }

    pub fn terminado(&self, dura: f32) -> bool {
        self.va >= dura
    }
}

fn curva(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let en = |a: f32, b: f32, t: f32| ((1. - 3. * b + 3. * a) * t + (3. * b - 6. * a)) * t * t + 3. * a * t;
    let (mut de, mut hasta) = (0., 1.);
    for _ in 0..16 {
        let t = (de + hasta) / 2.;
        if en(x1, x2, t) < x {
            de = t;
        } else {
            hasta = t;
        }
    }
    en(y1, y2, (de + hasta) / 2.)
}

pub fn suave(t: f32) -> f32 {
    match t {
        t if t <= 0. => 0.,
        t if t >= 1. => 1.,
        t => curva(0.2, 0.4, 0.2, 1., t),
    }
}

pub fn ida(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    if t < 0.5 { 4. * t * t * t } else { 1. - (2. - 2. * t).powi(3) / 2. }
}

pub fn mezclar(a: u32, b: u32, f: u32) -> u32 {
    let g = 256 - f;
    let par = ((a & 0xFF00FF) * g + (b & 0xFF00FF) * f) >> 8 & 0xFF00FF;
    let impar = ((a >> 8 & 0xFF00FF) * g + (b >> 8 & 0xFF00FF) * f) & 0xFF00FF00;
    par | impar
}

pub fn fraccion(t: f32) -> u32 {
    (t.clamp(0., 1.) * 256.) as u32
}

pub fn circulo(vieja: &[u32], nueva: &mut [u32], w: usize, centro: (i32, i32), t: f32) {
    let h = nueva.len() / w.max(1);
    let (cx, cy) = (centro.0 as f32, centro.1 as f32);
    let lejos = cx.max(w as f32 - cx).hypot(cy.max(h as f32 - cy));
    let radio = ida(t) * (lejos + 2.);
    for y in 0..h {
        let fila = y * w;
        let dy = y as f32 + 0.5 - cy;
        let medio = (radio * radio - dy * dy).max(0.).sqrt();
        for (x, p) in nueva[fila..fila + w].iter_mut().enumerate() {
            let dentro = medio - (x as f32 + 0.5 - cx).abs();
            if medio == 0. || dentro <= -1. {
                *p = vieja[fila + x];
            } else if dentro < 1. {
                *p = mezclar(vieja[fila + x], *p, fraccion((dentro + 1.) / 2.));
            }
        }
    }
}

pub struct Mezcla<'a> {
    pub vieja: &'a [u32],
    pub nueva: &'a [u32],
    pub sale: &'a mut [u32],
    pub w: usize,
    pub fondo: u32,
}

impl Mezcla<'_> {
    fn alto(&self) -> i32 {
        (self.sale.len() / self.w.max(1)) as i32
    }

    fn dentro(&self, z: Rect) -> Rect {
        let (x, y) = (z.x.max(0), z.y.max(0));
        Rect::new(x, y, (z.der().min(self.w as i32) - x).max(0), (z.aba().min(self.alto()) - y).max(0))
    }

    pub fn fundir(&mut self, t: f32) {
        let f = fraccion(suave(t));
        for ((s, a), b) in self.sale.iter_mut().zip(self.vieja).zip(self.nueva) {
            *s = mezclar(*a, *b, f);
        }
    }

    pub fn pagina(&mut self, zona: Rect, mover: (i32, i32), t: f32) {
        self.fundir(t * 1.6);
        let z = self.dentro(zona);
        let q = suave((t - 0.2) / 0.8);
        let (mx, my) = ((mover.0 as f32 * (1. - q)).round() as i32, (mover.1 as f32 * (1. - q)).round() as i32);
        let (se_va, llega) = (fraccion(t / 0.3), fraccion(suave((t - 0.22) / 0.7)));
        let mut fila = vec![0; z.w as usize];
        for y in z.y..z.aba() {
            let oy = y - my;
            fila.fill(self.fondo);
            if (z.y..z.aba()).contains(&oy) {
                let (de, hasta) = ((z.x + mx).max(z.x), (z.der() + mx).min(z.der()));
                let o = oy as usize * self.w;
                fila[(de - z.x) as usize..(hasta - z.x) as usize].copy_from_slice(&self.nueva[o + (de - mx) as usize..o + (hasta - mx) as usize]);
            }
            let i = y as usize * self.w + z.x as usize;
            for ((s, a), b) in self.sale[i..].iter_mut().zip(&self.vieja[i..]).zip(&fila) {
                *s = mezclar(mezclar(*a, self.fondo, se_va), *b, llega);
            }
        }
    }

    pub fn hoja(&mut self, zona: Rect, hacia: (i32, i32), hueco: i32, t: f32) {
        self.sale.copy_from_slice(self.nueva);
        let z = self.dentro(zona);
        self.rellenar(z);
        let q = suave(t);
        let (ax, ay) = (hacia.0 * (z.w + hueco), hacia.1 * (z.h + hueco));
        let (dx, dy) = ((ax as f32 * q).round() as i32, (ay as f32 * q).round() as i32);
        self.poner(false, z, (z.x - dx, z.y - dy), z);
        self.poner(true, z, (z.x + ax - dx, z.y + ay - dy), z);
    }

    pub fn mover(&mut self, zona: Rect, piezas: &[(Rect, Rect)], t: f32) {
        self.sale.copy_from_slice(self.nueva);
        let z = self.dentro(zona);
        for (de, a) in piezas {
            for r in [de, a] {
                self.rellenar(cruce(*r, z));
            }
        }
        let q = suave(t);
        let entre = |a: i32, b: i32| a + ((b - a) as f32 * q).round() as i32;
        for (de, a) in piezas {
            let nueva = cruce(*a, z).h >= cruce(*de, z).h;
            let r = if nueva { *a } else { *de };
            let c = cruce(r, z);
            self.poner(nueva, c, (entre(de.x, a.x) + c.x - r.x, entre(de.y, a.y) + c.y - r.y), z);
        }
    }

    pub fn desplegar(&mut self, zona: Rect, y0: i32, alto: i32, t: f32) {
        self.sale.copy_from_slice(self.nueva);
        let z = self.dentro(zona);
        let q = suave(t);
        let abre = alto > 0;
        let k = (alto.abs() as f32 * if abre { q } else { 1. - q }).round() as i32;
        let y0 = y0.clamp(z.y, z.aba());
        let (corte, fondo) = ((y0 + k).min(z.aba()), self.fondo);
        let f = fraccion(if abre { q } else { 1. - q });
        let de = if abre { self.nueva } else { self.vieja };
        for y in y0..corte {
            let i = y as usize * self.w + z.x as usize;
            for (s, p) in self.sale[i..i + z.w as usize].iter_mut().zip(&de[i..]) {
                *s = mezclar(fondo, *p, f);
            }
        }
        for y in corte..z.aba() {
            let (nueva, oy) = match (abre, y + alto - k) {
                (true, oy) if oy < z.aba() => (true, oy),
                (true, _) => (false, y - k),
                (false, _) => (true, y - k),
            };
            self.poner(nueva, Rect::new(z.x, oy, z.w, 1), (z.x, y), z);
        }
    }

    fn rellenar(&mut self, r: Rect) {
        for y in r.y..r.aba() {
            let i = y as usize * self.w + r.x as usize;
            self.sale[i..i + r.w as usize].fill(self.fondo);
        }
    }

    fn poner(&mut self, nueva: bool, r: Rect, sitio: (i32, i32), zona: Rect) {
        let de = if nueva { self.nueva } else { self.vieja };
        let c = cruce(Rect::new(sitio.0, sitio.1, r.w, r.h), zona);
        for y in c.y..c.aba() {
            let a = y as usize * self.w + c.x as usize;
            let o = (y - sitio.1 + r.y) as usize * self.w + (c.x - sitio.0 + r.x) as usize;
            self.sale[a..a + c.w as usize].copy_from_slice(&de[o..o + c.w as usize]);
        }
    }
}

fn cruce(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (w, h) = (a.der().min(b.der()) - x, a.aba().min(b.aba()) - y);
    if w <= 0 || h <= 0 { Rect::new(b.x, b.y, 0, 0) } else { Rect::new(x, y, w, h) }
}

pub fn donde_se_abre(vieja: &[u32], nueva: &[u32], w: usize, zona: Rect, desde: i32, alto: i32) -> Option<i32> {
    let fila = |v: &[u32], y: i32| -> Vec<u32> { v[y as usize * w + zona.x as usize..][..zona.w as usize].iter().map(|p| p & 0xFFFFFF).collect() };
    let y0 = (desde.max(zona.y)..zona.aba()).find(|y| fila(vieja, *y) != fila(nueva, *y))?;
    let (a, b) = if alto > 0 { (vieja, nueva) } else { (nueva, vieja) };
    let (mut iguales, mut todas) = (0, 0);
    for y in (y0..zona.aba() - alto.abs()).step_by(3) {
        todas += 1;
        iguales += (-1..=1).any(|d| (0..zona.aba()).contains(&(y + alto.abs() + d)) && fila(a, y) == fila(b, y + alto.abs() + d)) as i32;
    }
    (iguales * 10 >= todas * 7).then_some(y0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_curvas_empiezan_y_acaban_en_su_sitio() {
        for f in [suave, ida] {
            assert_eq!([f(-1.), f(0.), f(1.), f(2.)], [0., 0., 1., 1.]);
            assert!((0..100).all(|i| f(i as f32 / 100.) <= f((i + 1) as f32 / 100.)));
        }
    }

    #[test]
    fn mezcla_exacta_en_los_extremos() {
        let (a, b) = (0xFF102030, 0x80405060);
        assert_eq!([mezclar(a, b, 0), mezclar(a, b, 256)], [a, b]);
        assert_eq!(mezclar(0, 0xFFFFFFFF, 128), 0x7F7F7F7F);
    }

    #[test]
    fn el_circulo_va_de_nada_a_todo() {
        for centro in [(0, 0), (20, 10), (39, 29), (-5, 40)] {
            let vieja = vec![1u32; 40 * 30];
            let mut v = vec![2u32; 40 * 30];
            circulo(&vieja, &mut v, 40, centro, 0.);
            assert!(v.iter().all(|p| *p == 1), "{centro:?}");
            let mut v = vec![2u32; 40 * 30];
            circulo(&vieja, &mut v, 40, centro, 1.);
            assert!(v.iter().all(|p| *p == 2), "{centro:?}");
        }
    }

    fn con(vieja: &[u32], nueva: &[u32], f: impl Fn(&mut Mezcla)) -> Vec<u32> {
        let mut sale = vec![0; vieja.len()];
        f(&mut Mezcla { vieja, nueva, sale: &mut sale, w: 40, fondo: 9 });
        sale
    }

    #[test]
    fn todas_empiezan_en_lo_viejo_y_acaban_en_lo_nuevo() {
        let vieja: Vec<u32> = (0..1200).map(|i| 5000 + i).collect();
        let nueva: Vec<u32> = (0..1200).map(|i| 9000 + i).collect();
        let todo = Rect::new(0, 0, 40, 30);
        let z = Rect::new(10, 5, 25, 20);
        type Una<'a> = (&'a str, Box<dyn Fn(&mut Mezcla, f32)>);
        let casos: [Una; 6] = [
            ("fundir", Box::new(|m, t| m.fundir(t))),
            ("pagina", Box::new(move |m, t| m.pagina(z, (7, -3), t))),
            ("hoja", Box::new(move |m, t| m.hoja(todo, (1, 0), 4, t))),
            ("hoja arriba", Box::new(move |m, t| m.hoja(todo, (0, -1), 0, t))),
            ("mover", Box::new(move |m, t| m.mover(todo, &[(todo, todo)], t))),
            ("desplegar", Box::new(move |m, t| m.desplegar(todo, 0, 40, t))),
        ];
        for (nombre, f) in casos {
            assert_eq!(con(&vieja, &nueva, |m| f(m, 1.)), nueva, "{nombre}");
            if nombre != "mover" {
                assert_eq!(con(&vieja, &nueva, |m| f(m, 0.)), vieja, "{nombre}");
            }
            (0..20).for_each(|i| drop(con(&vieja, &nueva, |m| f(m, i as f32 / 19.))));
        }
    }

    #[test]
    fn lo_de_debajo_baja_con_lo_que_se_abre() {
        let fila = |n: u32| vec![n; 40];
        let cerrada: Vec<u32> = (0..30).flat_map(fila).collect();
        let abierta: Vec<u32> = (0..30).flat_map(|y| fila(if y < 10 { y } else if y < 16 { 100 + y } else { y - 6 })).collect();
        let z = Rect::new(0, 0, 40, 30);
        assert_eq!(donde_se_abre(&cerrada, &abierta, 40, z, 3, 6), Some(10));
        assert_eq!(donde_se_abre(&abierta, &cerrada, 40, z, 3, -6), Some(10));
        assert_eq!(donde_se_abre(&cerrada, &vec![7; 1200], 40, z, 3, 6), None);
        for t in [0., 0.2, 0.5, 0.9, 1.] {
            for (a, b, alto) in [(&cerrada, &abierta, 6), (&abierta, &cerrada, -6)] {
                let v = con(a, b, |m| m.desplegar(z, 10, alto, t));
                let filas: Vec<u32> = v.chunks(40).map(|f| f[0]).collect();
                let k = filas.iter().position(|f| *f == 10).unwrap() as i32 - 10;
                assert!((0..=6).contains(&k), "{t} {alto}: {filas:?}");
                assert!((10 + k..30).all(|y| filas[y as usize] == (y - k) as u32), "{t} {alto}: {filas:?}");
            }
        }
    }

    #[test]
    fn las_piezas_no_se_salen_de_la_zona() {
        let (vieja, nueva) = (vec![1; 1200], vec![2; 1200]);
        let z = Rect::new(5, 5, 20, 20);
        let piezas = [(Rect::new(5, 5, 8, 8), Rect::new(15, 40, 8, 8)), (Rect::new(6, -30, 8, 8), Rect::new(8, 10, 8, 8))];
        for t in [0., 0.3, 0.7, 1.] {
            let v = con(&vieja, &nueva, |m| m.mover(z, &piezas, t));
            assert!((0..1200).all(|i| z.contiene(i % 40, i / 40) || v[i as usize] == 2));
        }
    }
}
