//! Software drawing on a premultiplied BGRA buffer. Only repaints on changes, so no GPU is needed.

use crate::color::Color;
use crate::modelo::Hacia;
use crate::geometria::Rect;

pub struct Lienzo<'a> {
    pub w: i32,
    pub h: i32,
    pub px: &'a mut [u32],
    pub recorte: Rect,
}

#[derive(Clone, Debug, Default)]
pub struct Imagen {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

#[inline]
pub fn premul(c: Color, a: u32) -> u32 {
    let m = |v: u8| (v as u32 * a + 127) / 255;
    a << 24 | m(c.0) << 16 | m(c.1) << 8 | m(c.2)
}

#[inline]
fn atenuar(p: u32, a: u32) -> u32 {
    let a = a + (a >> 7);
    let rb = ((p & 0x00FF_00FF) * a >> 8) & 0x00FF_00FF;
    let ag = ((p >> 8) & 0x00FF_00FF) * a & 0xFF00_FF00;
    rb | ag
}

#[inline]
fn sobre(dst: &mut u32, src: u32) {
    let a = src >> 24;
    *dst = match a {
        0 => *dst,
        255 => src,
        _ => src + atenuar(*dst, 255 - a),
    };
}

#[inline]
fn distancia(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - hw + r;
    let qy = (py - cy).abs() - hh + r;
    let fuera = (qx.max(0.).powi(2) + qy.max(0.).powi(2)).sqrt();
    fuera + qx.max(qy).min(0.) - r
}

impl Imagen {
    /// Turns a photo upright from its EXIF orientation, 1 to 8.
    pub fn girada(self, giro: u16) -> Imagen {
        if !(2..=8).contains(&giro) {
            return self;
        }
        let (w, h) = if giro > 4 { (self.h, self.w) } else { (self.w, self.h) };
        let (dx, dy) = (self.w - 1, self.h - 1);
        let de = |x: i32, y: i32| match giro {
            2 => (dx - x, y),
            3 => (dx - x, dy - y),
            4 => (x, dy - y),
            5 => (y, x),
            6 => (y, dy - x),
            7 => (dx - y, dy - x),
            _ => (dx - y, x),
        };
        let px = (0..h).flat_map(|y| (0..w).map(move |x| de(x, y))).map(|(x, y)| self.px[(y * self.w + x) as usize]).collect();
        Imagen { w, h, px }
    }

    pub fn cuadrada(&self, lado: i32) -> Imagen {
        let corta = self.w.min(self.h);
        if corta <= 0 || lado <= 0 {
            return Imagen::default();
        }
        let (ox, oy) = ((self.w - corta) / 2, (self.h - corta) / 2);
        let mut px = Vec::with_capacity((lado * lado) as usize);
        let tramo = |i: i32| {
            let a = (i as i64 * corta as i64 / lado as i64) as i32;
            (a, (((i + 1) as i64 * corta as i64 / lado as i64) as i32).max(a + 1))
        };
        for y in 0..lado {
            let (y0, y1) = tramo(y);
            for x in 0..lado {
                let (x0, x1) = tramo(x);
                let mut s = [0u32; 4];
                for fy in y0..y1 {
                    for fx in x0..x1 {
                        let p = self.px[((fy + oy) * self.w + fx + ox) as usize];
                        (0..4).for_each(|i| s[i] += p >> (8 * i) & 255);
                    }
                }
                let n = ((x1 - x0) * (y1 - y0)) as u32;
                px.push((0..4).fold(0, |p, i| p | (s[i] / n) << (8 * i)));
            }
        }
        Imagen { w: lado, h: lado, px }
    }
}

pub struct Punto {
    pub sitio: u32,
    pub vuelta: u16,
    debajo: u32,
    cubre: u8,
}

impl Punto {
    pub fn con(&self, c: u32) -> u32 {
        let mut d = self.debajo;
        sobre(&mut d, atenuar(c, self.cubre as u32));
        d
    }
}

fn vuelta(r: Rect, x: i32, y: i32) -> f32 {
    let (izq, arr, der, aba) = (x - r.x, y - r.y, r.der() - 1 - x, r.aba() - 1 - y);
    let (w, h) = (r.w, r.h);
    let v = match izq.min(arr).min(der).min(aba) {
        d if d == arr => izq,
        d if d == der => w + arr,
        d if d == aba => w + h + der,
        _ => 2 * w + h + aba,
    };
    v as f32 / (2 * (w + h)).max(1) as f32
}

pub fn atenuar_todo(px: &mut [u32], por: u32) {
    for p in px.iter_mut().filter(|p| **p >> 24 != 0) {
        *p = atenuar(*p, por * 255 / 100).max(1 << 24);
    }
}

pub fn pct(v: i32) -> u8 {
    (v.clamp(0, 100) * 255 / 100) as u8
}

impl<'a> Lienzo<'a> {
    /// A window can end up with no room (the taskbar shrinks while it hides): then nothing is drawn.
    pub fn nuevo(w: i32, h: i32, px: &'a mut [u32]) -> Self {
        let (w, h) = (w.max(0), h.max(0));
        assert!(px.len() >= (w * h) as usize);
        Lienzo { w, h, px, recorte: Rect::new(0, 0, w, h) }
    }

    pub fn recortar(&mut self, r: Rect) -> Rect {
        let antes = self.recorte;
        let (x0, y0) = (r.x.max(antes.x), r.y.max(antes.y));
        let (x1, y1) = (r.der().min(antes.der()), r.aba().min(antes.aba()));
        self.recorte = Rect::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0));
        antes
    }

    fn limites(&self, r: Rect) -> (i32, i32, i32, i32) {
        let c = self.recorte;
        (r.x.max(c.x).max(0), r.y.max(c.y).max(0), r.der().min(c.der()).min(self.w), r.aba().min(c.aba()).min(self.h))
    }

    fn forma(&mut self, r: Rect, radio: f32, color: impl Fn(i32, i32) -> u32) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        let radio = radio.clamp(0., r.w.min(r.h) as f32 / 2.);
        let (x0, y0, x1, y1) = self.limites(r);
        let k = radio.ceil() as i32;
        let (hw, hh) = (r.w as f32 / 2., r.h as f32 / 2.);
        let (cx, cy) = (r.x as f32 + hw, r.y as f32 + hh);
        for y in y0..y1 {
            let fila = (y * self.w) as usize;
            let esquina = y < r.y + k || y >= r.aba() - k;
            for x in x0..x1 {
                let c = color(x, y);
                let d = &mut self.px[fila + x as usize];
                if esquina && (x < r.x + k || x >= r.der() - k) {
                    let cob = 0.5 - distancia(x as f32 + 0.5, y as f32 + 0.5, cx, cy, hw, hh, radio);
                    if cob > 0. {
                        sobre(d, atenuar(c, (cob.min(1.) * 255.) as u32));
                    }
                } else {
                    sobre(d, c);
                }
            }
        }
    }

    pub fn caja(&mut self, r: Rect, radio: f32, c: Color, alfa: u8) {
        let p = premul(c, alfa as u32);
        self.bandas(r, radio, |_| p);
    }

    pub fn caja_degradada(&mut self, r: Rect, radio: f32, a: Color, b: Color, hacia: Hacia, alfa: u8) {
        let (ancho, alto) = ((r.w - 1).max(1), (r.h - 1).max(1));
        if hacia == Hacia::Abajo {
            return self.bandas(r, radio, |y| premul(a.mezcla(b, (y - r.y) as f32 / alto as f32), alfa as u32));
        }
        let baja = if hacia == Hacia::Diagonal { ancho } else { 0 };
        let total = 2 * ancho * if baja > 0 { alto } else { 1 };
        let tonos: Vec<u32> = (0..256).map(|i| premul(a.mezcla(b, i as f32 / 255.), alfa as u32)).collect();
        self.forma(r, radio, |x, y| {
            let n = if baja > 0 { (x - r.x) as i64 * alto as i64 + (y - r.y) as i64 * baja as i64 } else { 2 * (x - r.x) as i64 };
            tonos[(n * 255 / total.max(1) as i64).clamp(0, 255) as usize]
        });
    }

    fn bandas(&mut self, r: Rect, radio: f32, color: impl Fn(i32) -> u32) {
        let (x0, y0, x1, y1) = self.limites(r);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let k = radio.clamp(0., r.w.min(r.h) as f32 / 2.).ceil() as i32;
        let antes = self.recorte;
        for y in y0..y1 {
            let c = color(y);
            let (mut a, mut b) = (x0, x1);
            if k > 0 && (y < r.y + k || y >= r.aba() - k) {
                (a, b) = ((r.x + k).clamp(x0, x1), (r.der() - k).clamp(x0, x1).max((r.x + k).clamp(x0, x1)));
                for (de, hasta) in [(x0, a), (b, x1)] {
                    self.recorte = Rect::new(de, y, hasta - de, 1);
                    self.forma(r, radio, |_, _| c);
                }
                self.recorte = antes;
            }
            let fila = &mut self.px[(y * self.w) as usize..][a as usize..b as usize];
            match c >> 24 {
                0 => {}
                255 => fila.fill(c),
                _ => fila.iter_mut().for_each(|d| sobre(d, c)),
            }
        }
    }

    pub fn paisaje(&mut self, r: Rect, radio: f32, acento: Color) {
        const CIELO: [(f32, f32, f32); 2] = [(-10., 0.45, 0.36), (-4., 0.40, 0.45)];
        const COLINAS: [(f32, f32, f32, f32, (f32, f32, f32)); 3] = [(0.50, 0.12, 4.6, 0.2, (4., 0.52, 0.42)), (0.68, 0.10, 5.6, 2.4, (0., 0.56, 0.32)), (0.86, 0.08, 6.6, 4.4, (-6., 0.58, 0.25))];
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        let (tono, viveza, _) = acento.hsv();
        let gama = |(giro, s, v): (f32, f32, f32)| Color::de_hsv((tono + giro).rem_euclid(360.), s * (viveza * 2.5).min(1.), v);
        let (cielo, colinas) = (CIELO.map(gama), COLINAS.map(|c| gama(c.4)));
        let (w, h) = (r.w as f32, r.h as f32);
        let filas: Vec<Color> = (0..r.h).map(|y| cielo[0].mezcla(cielo[1], y as f32 / h)).collect();
        let perfiles: Vec<[f32; 3]> = (0..r.w).map(|x| COLINAS.map(|(alto, sube, veces, fase, _)| (alto + sube * (x as f32 / w * veces + fase).sin()) * h)).collect();
        self.forma(r, radio, |x, y| {
            let (perfil, y) = (&perfiles[(x - r.x) as usize], y - r.y);
            let mut c = filas[y as usize];
            for (borde, colina) in perfil.iter().zip(colinas) {
                let cob = (y as f32 - borde + 0.5).clamp(0., 1.);
                if cob > 0. {
                    c = c.mezcla(colina, cob);
                }
            }
            premul(c, 255)
        });
    }

    pub fn contorno(&mut self, r: Rect, radio: f32, grosor: f32, c: Color, alfa: u8) {
        if alfa > 0 {
            let p = premul(c, alfa as u32);
            self.por_el_contorno(r, radio, grosor, |d, cob, _, _, _| sobre(d, atenuar(p, cob)));
        }
    }

    pub fn contorno_de(&mut self, r: Rect, radio: f32, grosor: f32, alfa: u8, color: impl Fn(f32) -> Color) {
        if alfa > 0 {
            self.por_el_contorno(r, radio, grosor, |d, cob, _, x, y| sobre(d, atenuar(premul(color(vuelta(r, x, y)), alfa as u32), cob)));
        }
    }

    pub fn puntos_del_contorno(&mut self, r: Rect, radio: f32, grosor: f32, tonos: u16) -> Vec<Punto> {
        let mut v = vec![];
        self.por_el_contorno(r, radio, grosor, |d, cob, sitio, x, y| {
            let vuelta = (vuelta(r, x, y) * tonos as f32) as u16 % tonos;
            v.push(Punto { sitio: sitio as u32, debajo: *d, vuelta, cubre: cob as u8 });
        });
        v
    }

    fn por_el_contorno(&mut self, r: Rect, radio: f32, grosor: f32, mut f: impl FnMut(&mut u32, u32, usize, i32, i32)) {
        if grosor <= 0. || r.w <= 0 || r.h <= 0 {
            return;
        }
        let radio = radio.clamp(0., r.w.min(r.h) as f32 / 2.);
        let (x0, y0, x1, y1) = self.limites(r);
        let k = radio.max(grosor).ceil() as i32 + 1;
        let (hw, hh) = (r.w as f32 / 2., r.h as f32 / 2.);
        let (cx, cy) = (r.x as f32 + hw, r.y as f32 + hh);
        for y in y0..y1 {
            let franja = y < r.y + k || y >= r.aba() - k;
            let mut x = x0;
            while x < x1 {
                if !franja && x >= r.x + k && x < r.der() - k {
                    x = r.der() - k;
                    continue;
                }
                let d = distancia(x as f32 + 0.5, y as f32 + 0.5, cx, cy, hw, hh, radio);
                let cob = (0.5 - d).clamp(0., 1.) - (0.5 - d - grosor).clamp(0., 1.);
                if cob > 0. {
                    let sitio = (y * self.w + x) as usize;
                    f(&mut self.px[sitio], (cob * 255.) as u32, sitio, x, y);
                }
                x += 1;
            }
        }
    }

    pub fn circulo(&mut self, cx: i32, cy: i32, radio: i32, c: Color, alfa: u8) {
        self.caja(Rect::new(cx - radio, cy - radio, radio * 2, radio * 2), radio as f32, c, alfa);
    }

    pub fn imagen(&mut self, img: &Imagen, x: i32, y: i32, alfa: u8) {
        let (x0, y0, x1, y1) = self.limites(Rect::new(x, y, img.w, img.h));
        for fy in y0..y1 {
            for fx in x0..x1 {
                let s = img.px[((fy - y) * img.w + fx - x) as usize];
                let s = if alfa == 255 { s } else { atenuar(s, alfa as u32) };
                sobre(&mut self.px[(fy * self.w + fx) as usize], s);
            }
        }
    }

    /// Scales and places an image at subpixel positions, so it moves smoothly.
    pub fn imagen_en(&mut self, img: &Imagen, x: f32, y: f32, w: f32, h: f32, alfa: u8) {
        if img.w <= 0 || img.h <= 0 || w <= 0. || h <= 0. {
            return;
        }
        let r = Rect::new(x.floor() as i32, y.floor() as i32, w.ceil() as i32 + 1, h.ceil() as i32 + 1);
        let (x0, y0, x1, y1) = self.limites(r);
        let (ex, ey) = (img.w as f32 / w, img.h as f32 / h);
        let punto = |px: i32, py: i32| if px < 0 || py < 0 || px >= img.w || py >= img.h { 0 } else { img.px[(py * img.w + px) as usize] };
        for fy in y0..y1 {
            let v = (fy as f32 + 0.5 - y) * ey - 0.5;
            let (iy, ty) = (v.floor(), ((v - v.floor()) * 256.) as u32);
            for fx in x0..x1 {
                let u = (fx as f32 + 0.5 - x) * ex - 0.5;
                let (ix, tx) = (u.floor(), ((u - u.floor()) * 256.) as u32);
                let (ix, iy) = (ix as i32, iy as i32);
                let (a, b, c, d) = (punto(ix, iy), punto(ix + 1, iy), punto(ix, iy + 1), punto(ix + 1, iy + 1));
                if a | b | c | d == 0 {
                    continue;
                }
                let canal = |i: u32| {
                    let n = |p: u32| p >> i & 255;
                    let arriba = n(a) * (256 - tx) + n(b) * tx;
                    let abajo = n(c) * (256 - tx) + n(d) * tx;
                    (arriba * (256 - ty) + abajo * ty + 32768 >> 16) << i
                };
                let p = canal(0) | canal(8) | canal(16) | canal(24);
                sobre(&mut self.px[(fy * self.w + fx) as usize], if alfa == 255 { p } else { atenuar(p, alfa as u32) });
            }
        }
    }

    pub fn imagen_redonda(&mut self, img: &Imagen, x: i32, y: i32, radio: f32) {
        let r = Rect::new(x, y, img.w, img.h);
        let radio = radio.clamp(0., img.w.min(img.h) as f32 / 2.);
        let (hw, hh) = (r.w as f32 / 2., r.h as f32 / 2.);
        let (x0, y0, x1, y1) = self.limites(r);
        for fy in y0..y1 {
            for fx in x0..x1 {
                let cob = 0.5 - distancia(fx as f32 + 0.5, fy as f32 + 0.5, x as f32 + hw, y as f32 + hh, hw, hh, radio);
                if cob > 0. {
                    let s = img.px[((fy - y) * img.w + fx - x) as usize];
                    sobre(&mut self.px[(fy * self.w + fx) as usize], atenuar(s, (cob.min(1.) * 255.) as u32));
                }
            }
        }
    }

    pub fn trazo(&mut self, pts: &[(f32, f32)], grosor: f32, color: impl Fn(i32) -> Color, alfa: u8) {
        if pts.is_empty() || grosor <= 0. || pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
            return;
        }
        let m = grosor / 2. + 1.;
        let caja = |v: &[(f32, f32)]| {
            let (mut a, mut b) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
            for p in v {
                (a, b) = ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1)));
            }
            let (x, y) = ((a.0 - m).floor() as i32, (a.1 - m).floor() as i32);
            Rect::new(x, y, (b.0 + m).ceil() as i32 - x, (b.1 + m).ceil() as i32 - y)
        };
        let (x0, y0, x1, y1) = self.limites(caja(pts));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = (x1 - x0) as usize;
        let mut cob = vec![0u8; w * (y1 - y0) as usize];
        let uno = [pts[0], pts[0]];
        let tramos: &[(f32, f32)] = if pts.len() == 1 { &uno } else { pts };
        for t in tramos.windows(2) {
            let (a, b) = (t[0], t[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l2 = (dx * dx + dy * dy).max(1e-6);
            let (sx0, sy0, sx1, sy1) = self.limites(caja(t));
            for y in sy0..sy1 {
                for x in sx0..sx1 {
                    let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                    let f = ((px * dx + py * dy) / l2).clamp(0., 1.);
                    let d = (px - f * dx).hypot(py - f * dy);
                    let c = ((grosor / 2. + 0.5 - d).clamp(0., 1.) * grosor.min(1.) * 255.) as u8;
                    let hueco = &mut cob[(y - y0) as usize * w + (x - x0) as usize];
                    *hueco = c.max(*hueco);
                }
            }
        }
        for x in x0..x1 {
            let p = premul(color(x), alfa as u32);
            for y in y0..y1 {
                let c = cob[(y - y0) as usize * w + (x - x0) as usize];
                if c > 0 {
                    sobre(&mut self.px[(y * self.w + x) as usize], atenuar(p, c as u32));
                }
            }
        }
    }

    pub fn cinta(&mut self, pts: &[(f32, f32, f32, Color, f32)]) {
        for t in pts.windows(2) {
            let (a, b) = (t[0], t[1]);
            let m = a.2.max(b.2) / 2. + 1.;
            let (x, y) = ((a.0.min(b.0) - m).floor() as i32, (a.1.min(b.1) - m).floor() as i32);
            let (x0, y0, x1, y1) = self.limites(Rect::new(x, y, (a.0.max(b.0) + m).ceil() as i32 - x, (a.1.max(b.1) + m).ceil() as i32 - y));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l2 = (dx * dx + dy * dy).max(1e-6);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                    let f = ((px * dx + py * dy) / l2).clamp(0., 1.);
                    let d = (px - f * dx).hypot(py - f * dy);
                    let cob = ((a.2 + (b.2 - a.2) * f) / 2. + 0.5 - d).clamp(0., 1.);
                    let alfa = (cob * (a.4 + (b.4 - a.4) * f) * 255.) as u32;
                    let p = &mut self.px[(y * self.w + x) as usize];
                    if alfa > *p >> 24 {
                        *p = premul(a.3.mezcla(b.3, f), alfa);
                    }
                }
            }
        }
    }

    pub fn relleno(&mut self, pts: &[(f32, f32)], base: i32, color: impl Fn(i32) -> Color, alfa: u8) {
        for t in pts.windows(2) {
            let (a, b) = (t[0], t[1]);
            for x in (a.0.round() as i32).max(self.limites(self.recorte).0)..(b.0.round() as i32).min(self.recorte.der()) {
                let f = ((x as f32 + 0.5 - a.0) / (b.0 - a.0).max(0.001)).clamp(0., 1.);
                let arriba = a.1 + (b.1 - a.1) * f;
                let (_, y0, _, y1) = self.limites(Rect::new(x, arriba.floor() as i32, 1, base - arriba.floor() as i32));
                let c = color(x);
                for y in y0..y1 {
                    let cob = (y as f32 + 1. - arriba).clamp(0., 1.);
                    let baja = 1. - (y as f32 - arriba).max(0.) / (base as f32 - arriba).max(1.);
                    sobre(&mut self.px[(y * self.w + x) as usize], premul(c, (alfa as f32 * cob * baja) as u32));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn arco(&mut self, cx: f32, cy: f32, radio: f32, grosor: f32, desde: f32, vueltas: f32, c: Color, alfa: u8) {
        if radio <= 0. || grosor <= 0. || vueltas <= 0. {
            return;
        }
        let vueltas = vueltas.min(1.);
        let punta = |v: f32| {
            let (s, c) = (v * std::f32::consts::TAU).sin_cos();
            (cx + s * radio, cy - c * radio)
        };
        let (p0, p1) = (punta(desde), punta(desde + vueltas));
        let p = premul(c, alfa as u32);
        let m = radio + grosor / 2. + 1.;
        let caja = Rect::new((cx - m).floor() as i32, (cy - m).floor() as i32, (2. * m).ceil() as i32 + 1, (2. * m).ceil() as i32 + 1);
        let (x0, y0, x1, y1) = self.limites(caja);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let (dx, dy) = (px - cx, py - cy);
                let anillo = (dx.hypot(dy) - radio).abs();
                if anillo > grosor / 2. + 0.5 {
                    continue;
                }
                let v = (dx.atan2(-dy) / std::f32::consts::TAU - desde).rem_euclid(1.);
                let d = if v <= vueltas || vueltas >= 1. { anillo } else { (px - p0.0).hypot(py - p0.1).min((px - p1.0).hypot(py - p1.1)) };
                let cob = (grosor / 2. + 0.5 - d).clamp(0., 1.);
                if cob > 0. {
                    sobre(&mut self.px[(y * self.w + x) as usize], atenuar(p, (cob * 255.) as u32));
                }
            }
        }
    }

    pub fn mascara(&mut self, r: Rect, cobertura: impl Fn(i32, i32) -> u8, c: Color, alfa: u8) {
        let p = premul(c, alfa as u32);
        let (x0, y0, x1, y1) = self.limites(r);
        for y in y0..y1 {
            for x in x0..x1 {
                let a = cobertura(x - r.x, y - r.y);
                if a > 0 {
                    sobre(&mut self.px[(y * self.w + x) as usize], atenuar(p, a as u32));
                }
            }
        }
    }

    pub fn mascara_de(&mut self, r: Rect, cobertura: impl Fn(i32, i32) -> u8, color: impl Fn(i32, i32) -> Color, alfa: u8) {
        let (x0, y0, x1, y1) = self.limites(r);
        for y in y0..y1 {
            for x in x0..x1 {
                let a = cobertura(x - r.x, y - r.y);
                if a > 0 {
                    sobre(&mut self.px[(y * self.w + x) as usize], atenuar(premul(color(x - r.x, y - r.y), alfa as u32), a as u32));
                }
            }
        }
    }

    pub fn cuadro_sv(&mut self, r: Rect, tono: f32) {
        let (x0, y0, x1, y1) = self.limites(r);
        for y in y0..y1 {
            for x in x0..x1 {
                let c = Color::de_hsv(tono, (x - r.x) as f32 / (r.w - 1) as f32, 1. - (y - r.y) as f32 / (r.h - 1) as f32);
                self.px[(y * self.w + x) as usize] = premul(c, 255);
            }
        }
    }

    pub fn barra_tono(&mut self, r: Rect) {
        let (x0, y0, x1, y1) = self.limites(r);
        for x in x0..x1 {
            let p = premul(Color::de_hsv((x - r.x) as f32 / (r.w - 1) as f32 * 359.9, 1., 1.), 255);
            for y in y0..y1 {
                self.px[(y * self.w + x) as usize] = p;
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_fotos_giradas_se_ponen_derechas() {
        let i = Imagen { w: 3, h: 2, px: vec![1, 2, 3, 4, 5, 6] };
        let g = |n| { let r = i.clone().girada(n); (r.w, r.h, r.px) };
        assert_eq!(g(1), (3, 2, vec![1, 2, 3, 4, 5, 6]));
        assert_eq!(g(3), (3, 2, vec![6, 5, 4, 3, 2, 1]));
        assert_eq!(g(6), (2, 3, vec![4, 1, 5, 2, 6, 3]));
        assert_eq!(g(8), (2, 3, vec![3, 6, 2, 5, 1, 4]));
    }

    #[test]
    fn repintar_el_borde_da_lo_mismo_que_dibujarlo() {
        let (w, h, r) = (60, 40, Rect::new(0, 0, 60, 40));
        let color = |v: f32| crate::modelo::ColorBorde::Arcoiris.en(Color::BLANCO, Color::NEGRO, v);
        let base = vec![premul(Color(30, 60, 90), 200); 2400];
        let (mut a, mut b) = (base.clone(), base.clone());
        Lienzo::nuevo(w, h, &mut a).contorno_de(r, 9., 2., 180, |v| color((v * 512.).floor() / 512.));
        let v = Lienzo::nuevo(w, h, &mut b).puntos_del_contorno(r, 9., 2., 512);
        assert_eq!(b, base);
        v.iter().for_each(|p| b[p.sitio as usize] = p.con(premul(color(p.vuelta as f32 / 512.), 180)));
        assert_eq!(a, b);
    }

    #[test]
    fn la_vuelta_no_da_saltos() {
        let r = Rect::new(3, 5, 40, 20);
        let mut v = vec![];
        v.extend((0..40).map(|x| vuelta(r, 3 + x, 5)));
        v.extend((1..20).map(|y| vuelta(r, 42, 5 + y)));
        v.extend((0..39).rev().map(|x| vuelta(r, 3 + x, 24)));
        v.extend((1..19).rev().map(|y| vuelta(r, 3, 5 + y)));
        assert!(v.windows(2).all(|p| p[1] > p[0] && p[1] - p[0] < 0.03), "{v:?}");
        assert!(v[0] < 0.01 && v[v.len() - 1] > 0.98 && v[v.len() - 1] < 1.);
    }

    #[test]
    fn degradado_en_cada_direccion() {
        let pinta = |h: Hacia| {
            let mut px = vec![0; 30 * 20];
            Lienzo::nuevo(30, 20, &mut px).caja_degradada(Rect::new(0, 0, 30, 20), 0., Color::NEGRO, Color::BLANCO, h, 255);
            [px[0] & 255, px[29] & 255, px[570] & 255, px[599] & 255]
        };
        assert_eq!(pinta(Hacia::Abajo), [0, 0, 255, 255]);
        assert_eq!(pinta(Hacia::Derecha), [0, 255, 0, 255]);
        let d = pinta(Hacia::Diagonal);
        assert!(d[0] == 0 && d[3] == 255 && d[1].abs_diff(d[2]) <= 1 && d[1].abs_diff(127) <= 1, "{d:?}");
    }


    fn valido(p: u32) -> bool {
        let a = p >> 24;
        [p >> 16 & 255, p >> 8 & 255, p & 255].iter().all(|c| *c <= a)
    }

    #[test]
    fn todo_queda_premultiplicado_y_dentro() {
        let mut b = vec![0; 60 * 40];
        let mut l = Lienzo::nuevo(60, 40, &mut b);
        l.caja_degradada(Rect::new(-10, -5, 90, 60), 14., Color(255, 0, 10), Color(0, 200, 255), Hacia::Abajo, 150);
        l.caja(Rect::new(5, 5, 20, 20), 40., Color::BLANCO, 77);
        l.contorno(Rect::new(2, 2, 50, 30), 9., 2.5, Color(9, 250, 1), 200);
        l.imagen(&Imagen { w: 8, h: 8, px: vec![0x80808080; 64] }, 56, 36, 128);
        l.mascara(Rect::new(50, 30, 30, 30), |x, _| x as u8 * 8, Color::BLANCO, 255);
        assert!(b.iter().all(|p| valido(*p)));
    }

    #[test]
    fn trazos_arcos_y_rellenos() {
        let mut b = vec![0; 60 * 40];
        let mut l = Lienzo::nuevo(60, 40, &mut b);
        let pts = [(-20., 10.), (15., 30.), (30., -9.), (90., 60.)];
        l.relleno(&pts, 38, |_| Color(255, 90, 0), 200);
        l.trazo(&pts, 3.5, |x| Color(x as u8, 255, 9), 180);
        l.trazo(&[(5., 5.)], 4., |_| Color::BLANCO, 255);
        l.trazo(&[(f32::NAN, 5.)], 4., |_| Color::BLANCO, 255);
        l.arco(30., 20., 15., 4., 0.9, 0.35, Color(0, 255, 200), 220);
        l.arco(55., 35., 30., 4., 0., 2., Color(0, 255, 200), 220);
        let img = Imagen { w: 30, h: 20, px: vec![0x80402010; 600] }.cuadrada(7);
        assert_eq!((img.px.len(), img.px[24]), (49, 0x80402010));
        l.imagen_redonda(&img, 56, 36, 3.);
        assert!(b.iter().all(|p| valido(*p)));
    }

    #[test]
    fn el_arco_empieza_arriba_y_gira_a_la_derecha() {
        let mut b = vec![0; 1600];
        Lienzo::nuevo(40, 40, &mut b).arco(20., 20., 15., 4., 0., 0.25, Color::BLANCO, 255);
        assert_ne!(b[9 * 40 + 30], 0);
        assert_eq!(b[9 * 40 + 9], 0);
        assert_eq!(b[30 * 40 + 30], 0);
    }

    #[test]
    fn esquinas_transparentes_y_centro_lleno() {
        let mut b = vec![0; 100];
        Lienzo::nuevo(10, 10, &mut b).caja(Rect::new(0, 0, 10, 10), 5., Color::BLANCO, 255);
        assert_eq!(b[0], 0);
        assert_eq!(b[55], u32::MAX);
    }

    #[test]
    fn las_bandas_dan_lo_mismo_que_punto_a_punto() {
        for (r, radio) in [((3, 2, 40, 30), 9.5), ((-6, -4, 50, 20), 12.), ((5, 5, 21, 21), 40.), ((0, 0, 60, 40), 0.), ((55, 30, 20, 20), 6.)] {
            for alfa in [255, 90] {
                let r = Rect::new(r.0, r.1, r.2, r.3);
                let (mut a, mut b) = (vec![0xFF336699; 2400], vec![0xFF336699; 2400]);
                Lienzo::nuevo(60, 40, &mut a).caja(r, radio, Color(200, 30, 90), alfa);
                let p = premul(Color(200, 30, 90), alfa as u32);
                Lienzo::nuevo(60, 40, &mut b).forma(r, radio, |_, _| p);
                assert_eq!(a, b, "{r:?} {radio} {alfa}");
            }
        }
    }

    #[test]
    fn el_recorte_se_respeta() {
        let mut b = vec![0; 100];
        let mut l = Lienzo::nuevo(10, 10, &mut b);
        let antes = l.recortar(Rect::new(2, 2, 3, 3));
        l.caja(Rect::new(0, 0, 10, 10), 0., Color::BLANCO, 255);
        assert_eq!(antes, Rect::new(0, 0, 10, 10));
        assert_eq!(b.iter().filter(|p| **p != 0).count(), 9);
    }

    #[test]
    fn sin_sitio_no_dibuja_ni_falla() {
        for (w, h) in [(55, -10), (-10, 55), (-10, -10), (0, 40), (40, 0)] {
            // The same single pixel that `Bufer` hands out for an empty window.
            let mut b = vec![0u32; (w.max(1) * h.max(1)) as usize];
            let img = Imagen { w: 4, h: 4, px: vec![u32::MAX; 16] };
            let r = Rect::new(0, 0, w, h);
            let mut l = Lienzo::nuevo(w, h, &mut b);
            l.caja(r, h as f32 * 0.12, Color::BLANCO, 255);
            l.caja_degradada(r, 4., Color::NEGRO, Color::BLANCO, Hacia::Diagonal, 255);
            l.contorno(r, 4., 2., Color::BLANCO, 255);
            l.imagen(&img, 0, 0, 255);
            l.imagen_en(&img, 0., 0., w as f32, h as f32, 255);
            assert!(b.iter().all(|p| *p == 0));
        }
    }
}
