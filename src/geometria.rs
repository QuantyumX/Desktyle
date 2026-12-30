//! Pure geometry: container placement, snapping and the icon grid.

use crate::modelo::{Estilo, Parcela, Vista, ALTO_MIN, LADO_MIN};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn der(&self) -> i32 {
        self.x + self.w
    }
    pub fn aba(&self) -> i32 {
        self.y + self.h
    }
    pub fn pisa(&self, o: &Rect) -> bool {
        self.x < o.der() && o.x < self.der() && self.y < o.aba() && o.y < self.aba()
    }
    pub fn contiene(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.der() && y < self.aba()
    }
    pub fn dentro(&self, m: i32) -> Rect {
        Rect::new(self.x + m, self.y + m, self.w - 2 * m, self.h - 2 * m)
    }
}

pub fn en_hueco(a: Rect, w: i32, h: i32, (x, y): (i32, i32)) -> Rect {
    let eje = |libre: i32, v: i32| (libre.max(0) as f32 * v as f32 / 10000.).round() as i32;
    Rect::new(a.x + eje(a.w - w, x), a.y + eje(a.h - h, y), w, h)
}

pub fn del_hueco(a: Rect, r: Rect) -> (i32, i32) {
    let eje = |libre: i32, v: i32| if libre > 0 { (v as f32 * 10000. / libre as f32).round().clamp(0., 10000.) as i32 } else { 0 };
    (eje(a.w - r.w, r.x - a.x), eje(a.h - r.h, r.y - a.y))
}

pub fn pegar(r: Rect, a: Rect, otro: Option<Rect>, margen: i32, cerca: i32) -> (Rect, Option<i32>, Option<i32>) {
    let eje = |v: i32, largo: i32, a0: i32, a1: i32, o: Option<(i32, i32)>| {
        let centro = |i: i32, f: i32| ((i + f - largo) / 2, (i + f) / 2);
        let mut c = vec![(a0 + margen, a0 + margen), centro(a0, a1), (a1 - margen - largo, a1 - margen)];
        if let Some((i, f)) = o {
            c.extend([(i, i), centro(i, f), (f - largo, f)]);
        }
        let v = v.min(a1 - largo).max(a0);
        let mejor = c.into_iter().filter(|(p, _)| (p - v).abs() <= cerca && *p >= a0 && p + largo <= a1).min_by_key(|(p, _)| (p - v).abs());
        mejor.map_or((v, None), |(p, linea)| (p, Some(linea)))
    };
    let (x, vertical) = eje(r.x, r.w, a.x, a.der(), otro.map(|o| (o.x, o.der())));
    let (y, horizontal) = eje(r.y, r.h, a.y, a.aba(), otro.map(|o| (o.y, o.aba())));
    (Rect { x, y, ..r }, vertical, horizontal)
}

pub fn adaptar(p: &Parcela, area: (i32, i32)) -> Rect {
    let eje = |pos: i32, lado: i32, antes: i32, ahora: i32| {
        let lado = lado.min(ahora);
        let pos = if antes <= 0 || antes == ahora {
            pos
        } else if pos + lado / 2 > antes / 2 {
            ahora - (antes - pos - lado) - lado
        } else {
            pos
        };
        (pos.clamp(0, (ahora - lado).max(0)), lado)
    };
    let (x, w) = eje(p.x, p.ancho, p.area[0], area.0);
    let (y, h) = eje(p.y, p.alto, p.area[1], area.1);
    Rect::new(x, y, w, h)
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bordes {
    pub izq: bool,
    pub arr: bool,
    pub der: bool,
    pub aba: bool,
}

impl Bordes {
    pub const TODOS: Bordes = Bordes { izq: true, arr: true, der: true, aba: true };
    pub fn alguno(&self) -> bool {
        self.izq || self.arr || self.der || self.aba
    }
}

pub fn borde_en(r: Rect, x: i32, y: i32, m: i32) -> Bordes {
    if !r.contiene(x, y) {
        return Bordes::default();
    }
    let en = |m: i32| Bordes { izq: x < r.x + m, der: x >= r.der() - m, arr: y < r.y + m, aba: y >= r.aba() - m };
    let e = en(m * 2);
    if (e.izq || e.der) && (e.arr || e.aba) { e } else { en(m) }
}

pub fn iman(r: Rect, otras: &[Rect], area: Rect, dist: i32, hueco: i32, b: Bordes) -> Rect {
    let (mut xi, mut xf) = (vec![area.x + hueco], vec![area.der() - hueco]);
    let (mut yi, mut yf) = (vec![area.y + hueco], vec![area.aba() - hueco]);
    let estira = b != Bordes::TODOS;
    for o in otras {
        // Edges snap at any distance. Spacing only between neighbors.
        xi.push(o.x);
        xf.push(o.der());
        yi.push(o.y);
        yf.push(o.aba());
        if r.y < o.aba() + dist * 4 && o.y < r.aba() + dist * 4 {
            xi.push(o.der() + hueco);
            xf.push(o.x - hueco);
        }
        if r.x < o.der() + dist * 4 && o.x < r.der() + dist * 4 {
            yi.push(o.aba() + hueco);
            yf.push(o.y - hueco);
        }
        if estira {
            xi.push(r.der() - o.w);
            xf.push(r.x + o.w);
            yi.push(r.aba() - o.h);
            yf.push(r.y + o.h);
        }
    }
    let eje = |ini: i32, fin: i32, gi: &[i32], gf: &[i32], mi: bool, mf: bool| -> (i32, i32) {
        let mejor = |v: i32, g: &[i32]| g.iter().map(|g| g - v).filter(|d| d.abs() <= dist).min_by_key(|d| d.abs());
        match (mi, mf) {
            (true, true) => {
                let d = mejor(ini, gi).or(mejor(fin, gf)).unwrap_or(0);
                (ini + d, fin + d)
            }
            (true, false) => (ini + mejor(ini, gi).unwrap_or(0), fin),
            (false, true) => (ini, fin + mejor(fin, gf).unwrap_or(0)),
            _ => (ini, fin),
        }
    };
    let (x0, x1) = eje(r.x, r.der(), &xi, &xf, b.izq, b.der);
    let (y0, y1) = eje(r.y, r.aba(), &yi, &yf, b.arr, b.aba);
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// Finds a free spot for a new container and shrinks it if needed.
pub fn hueco_libre(area: Rect, otras: &[Rect], tamano: (i32, i32), minimo: (i32, i32), m: i32, cerca: Option<(i32, i32)>) -> Rect {
    let choca = |r: &Rect, m: i32| otras.iter().any(|o| r.x < o.der() + m && o.x < r.der() + m && r.y < o.aba() + m && o.y < r.aba() + m);
    let (mut w, mut h) = (tamano.0.min(area.w - 2 * m), tamano.1.min(area.h - 2 * m));
    if let Some((x, y)) = cerca {
        let r = Rect::new(x, y, tamano.0, tamano.1);
        if !choca(&r, 0) {
            return r;
        }
    }
    loop {
        let mut xs = vec![area.der() - m - w, area.x + m];
        let mut ys = vec![area.y + m, area.aba() - m - h];
        for o in otras {
            xs.extend([o.x, o.der() - w, o.x - m - w, o.der() + m]);
            ys.extend([o.y, o.aba() - h, o.y - m - h, o.aba() + m]);
        }
        if let Some((x, y)) = cerca {
            (xs.push(x), ys.push(y));
        }
        xs.sort_by(|a, b| b.cmp(a));
        ys.sort();
        let cabe = |r: &Rect| r.x >= area.x + m && r.der() <= area.der() - m && r.y >= area.y + m && r.aba() <= area.aba() - m;
        let mut sitios = xs.iter().flat_map(|x| ys.iter().map(|y| Rect::new(*x, *y, w, h))).filter(|r| cabe(r) && !choca(r, m));
        let r = match cerca {
            Some((x, y)) => sitios.min_by_key(|r| (r.x - x).pow(2) as i64 + (r.y - y).pow(2) as i64),
            None => sitios.next(),
        };
        if let Some(r) = r {
            return r;
        }
        if (w, h) == minimo || w <= minimo.0 && h <= minimo.1 {
            return Rect::new(area.der() - m - w, area.y + m, w, h);
        }
        (w, h) = ((w * 9 / 10).max(minimo.0.min(w)), (h * 9 / 10).max(minimo.1.min(h)));
    }
}

fn igualar(v: &[i32]) -> Vec<i32> {
    let mut orden = v.to_vec();
    orden.sort_by(|a, b| b.cmp(a));
    let mut grupos: Vec<i32> = Vec::new();
    for x in orden {
        if grupos.last().is_none_or(|g| g - x > (g / 7).max(24)) {
            grupos.push(x);
        }
    }
    v.iter().map(|x| *grupos.iter().rev().find(|g| *g >= x).unwrap()).collect()
}

pub fn alinear(rs: &[Rect], area: (i32, i32), m: i32) -> Vec<Rect> {
    let tope = |lado: i32, total: i32| lado.min(total - 2 * m);
    let anchos = igualar(&rs.iter().map(|r| tope(r.w, area.0)).collect::<Vec<_>>());
    let altos = igualar(&rs.iter().map(|r| tope(r.h, area.1)).collect::<Vec<_>>());

    let mut orden: Vec<usize> = (0..rs.len()).collect();
    orden.sort_by_key(|i| (rs[*i].x, rs[*i].y));
    let mut columnas: Vec<Vec<usize>> = Vec::new();
    for i in orden {
        let r = rs[i];
        let suya = columnas.iter_mut().find(|c| {
            let o = rs[c[0]];
            (r.der().min(o.der()) - r.x.max(o.x)) * 2 >= r.w.min(o.w)
        });
        match suya {
            Some(c) => c.push(i),
            None => columnas.push(vec![i]),
        }
    }

    let cerca = m + 50;
    let mut sale = rs.to_vec();
    let mut tops: Vec<i32> = vec![m];
    let mut puestas: Vec<Rect> = Vec::new();
    let centro = |c: &Vec<usize>| rs[c[0]].x + rs[c[0]].w / 2;
    let (izq, mut der): (Vec<_>, Vec<_>) = columnas.into_iter().partition(|c| centro(c) < area.0 / 2);
    der.reverse();
    for (lado_der, lado) in [(true, der), (false, izq)] {
        let mut borde = 0;
        for mut c in lado {
            c.sort_by_key(|i| rs[*i].y);
            let w = c.iter().map(|i| anchos[*i]).max().unwrap();
            let suya = if lado_der { c.iter().map(|i| area.0 - rs[*i].der()).min() } else { c.iter().map(|i| rs[*i].x).min() }.unwrap();
            let d = if suya < borde + cerca { borde + m } else { suya };
            let d = d.min(area.0 - m - w).max(m);
            let mut y = 0;
            for i in c {
                let minimo = y + m;
                let quiere = if rs[i].y < y + cerca { minimo } else { rs[i].y };
                let y0 = tops.iter().copied().filter(|t| *t >= minimo && (t - quiere).abs() <= 40).min_by_key(|t| (t - quiere).abs()).unwrap_or(quiere);
                let w = if anchos[i] * 3 >= w * 2 { w } else { anchos[i] };
                let r = Rect::new(if lado_der { area.0 - d - w } else { d }, y0, w, altos[i]);
                tops.push(r.y);
                y = r.aba();
                sale[i] = r;
                puestas.push(r);
            }
            borde = d + w;
        }
    }

    let zona = Rect::new(0, 0, area.0, area.1);
    let mut firmes: Vec<Rect> = Vec::new();
    let mut fuera = Vec::new();
    for (i, r) in sale.iter().enumerate() {
        let pisa = firmes.iter().any(|o| r.x < o.der() && o.x < r.der() && r.y < o.aba() && o.y < r.aba());
        if pisa || r.x < 0 || r.y < 0 || r.der() > area.0 || r.aba() > area.1 {
            fuera.push(i);
        } else {
            firmes.push(*r);
        }
    }
    for i in fuera {
        sale[i] = hueco_libre(zona, &firmes, (sale[i].w, sale[i].h), (LADO_MIN, ALTO_MIN), m, None);
        firmes.push(sale[i]);
    }
    sale
}

pub fn estirar(r: Rect, b: Bordes, dx: i32, dy: i32, min: (i32, i32)) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (r.x, r.y, r.der(), r.aba());
    if b.izq {
        x0 = (x0 + dx).min(x1 - min.0);
    }
    if b.der {
        x1 = (x1 + dx).max(x0 + min.0);
    }
    if b.arr {
        y0 = (y0 + dy).min(y1 - min.1);
    }
    if b.aba {
        y1 = (y1 + dy).max(y0 + min.1);
    }
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cuadricula {
    pub zona: Rect,
    pub columnas: i32,
    pub celda: (i32, i32),
    pub paso: (i32, i32),
    pub extra: i32,
    pub libres: Vec<Rect>,
}

pub fn esc(v: i32, escala: f32) -> i32 {
    (v as f32 * escala).round() as i32
}

impl Cuadricula {
    pub fn nueva(e: &Estilo, marco: (i32, i32), escala: f32) -> Cuadricula {
        let s = |v| esc(v, escala);
        let titulo = s(e.alto_titulo());
        let m = s(8.max(e.redondeo / 3));
        let zona = Rect::new(m, titulo + s(6), (marco.0 - 2 * m).max(1), (marco.1 - titulo - s(6) - m).max(1));
        let hueco = s(e.separacion);
        let celda = match e.vista {
            Vista::Lista => (zona.w, s(e.icono.max(if e.nombres { e.texto_tamano + 6 } else { 0 }) + 8)),
            Vista::Cuadricula if e.nombres => {
                (s((e.icono + 28).max(e.texto_tamano * 6)), s(e.icono + 14) + s(Self::alto_nombre(e)))
            }
            Vista::Cuadricula => (s(e.icono + 12), s(e.icono + 12)),
        };
        let vertical = if e.vista == Vista::Lista { hueco / 4 } else { hueco };
        let paso = (celda.0 + hueco, celda.1 + vertical);
        let columnas = if e.vista == Vista::Lista { 1 } else { ((zona.w + hueco) / paso.0).max(1) };
        let extra = ((zona.w - (columnas * paso.0 - hueco)) / (columnas + 1)).max(0);
        Cuadricula { zona, columnas, celda, paso, extra, libres: Vec::new() }
    }

    pub fn alto_nombre(e: &Estilo) -> i32 {
        (e.texto_tamano as f32 * 1.36).ceil() as i32 * e.lineas
    }

    pub fn celda(&self, i: usize, desplazamiento: i32) -> Rect {
        if let Some(r) = self.libres.get(i) {
            return *r;
        }
        let (c, f) = (i as i32 % self.columnas, i as i32 / self.columnas);
        Rect::new(
            self.zona.x + self.extra + c * (self.paso.0 + self.extra),
            self.zona.y + f * self.paso.1 - desplazamiento,
            self.celda.0,
            self.celda.1,
        )
    }

    pub fn alto_total(&self, n: usize) -> i32 {
        let filas = (n as i32 + self.columnas - 1) / self.columnas;
        if filas == 0 { 0 } else { filas * self.paso.1 - (self.paso.1 - self.celda.1) }
    }

    pub fn max_desplazamiento(&self, n: usize) -> i32 {
        if !self.libres.is_empty() {
            return 0;
        }
        (self.alto_total(n) - self.zona.h).max(0)
    }

    pub fn en(&self, x: i32, y: i32, n: usize, desplazamiento: i32) -> Option<usize> {
        if !self.libres.is_empty() {
            return self.libres.iter().take(n).position(|r| r.contiene(x, y));
        }
        if !self.zona.contiene(x, y) {
            return None;
        }
        let f = (y - self.zona.y + desplazamiento) / self.paso.1;
        let i = (f * self.columnas) as usize;
        (i..(i + self.columnas as usize).min(n)).find(|i| self.celda(*i, desplazamiento).contiene(x, y))
    }

    pub fn insercion(&self, x: i32, y: i32, n: usize, desplazamiento: i32) -> usize {
        let f = ((y - self.zona.y + desplazamiento).max(0)) / self.paso.1;
        if self.columnas == 1 {
            let dentro = (y - self.zona.y + desplazamiento).max(0) - f * self.paso.1;
            return ((f + (dentro > self.celda.1 / 2) as i32) as usize).min(n);
        }
        let c = (0..self.columnas).find(|c| x < self.celda(*c as usize, 0).x + self.celda.0 / 2).unwrap_or(self.columnas);
        ((f * self.columnas + c) as usize).min(n)
    }
}

pub fn acomodar(sitios: &[[i32; 2]], de: [i32; 2], area: (i32, i32), celda: (i32, i32), hueco: i32) -> Vec<Rect> {
    let mut v: Vec<Rect> = Vec::new();
    for s in sitios {
        let eje = |p: i32, viejo: i32, nuevo: i32, c: i32| {
            let max = (nuevo - c).max(0);
            let antes = viejo - c;
            let p = if antes > 0 && viejo != nuevo { (p as i64 * max as i64 / antes as i64) as i32 } else { p };
            p.clamp(0, max)
        };
        let mut r = Rect::new(eje(s[0], de[0], area.0, celda.0), eje(s[1], de[1], area.1, celda.1), celda.0, celda.1);
        if v.iter().any(|o| o.pisa(&r)) {
            (r.x, r.y) = celdas_libres(area, celda, hueco, &v, (r.x + r.w / 2, r.y + r.h / 2), 1)[0];
        }
        v.push(r);
    }
    v
}

pub fn celdas_libres(area: (i32, i32), celda: (i32, i32), hueco: i32, ocupado: &[Rect], punto: (i32, i32), n: usize) -> Vec<(i32, i32)> {
    const MARGEN: i32 = 8;
    let paso = (celda.0 + hueco, celda.1 + hueco);
    let caben = |total: i32, c: i32, p: i32| ((total - 2 * MARGEN - c) / p + 1).max(1);
    let (cols, filas) = (caben(area.0, celda.0, paso.0), caben(area.1, celda.1, paso.1));
    let mut v: Vec<Rect> = (0..cols * filas).map(|i| Rect::new(MARGEN + i % cols * paso.0, MARGEN + i / cols * paso.1, celda.0, celda.1)).collect();
    let lejos = |r: &Rect| {
        let (dx, dy) = ((r.x + r.w / 2 - punto.0) as i64, (r.y + r.h / 2 - punto.1) as i64);
        dx * dx + dy * dy
    };
    v.sort_by_key(lejos);
    let (libres, llenas): (Vec<Rect>, Vec<Rect>) = v.into_iter().partition(|r| !ocupado.iter().any(|o| o.pisa(r)));
    let mut v: Vec<(i32, i32)> = libres.into_iter().chain(llenas).take(n).map(|r| (r.x, r.y)).collect();
    v.sort_by_key(|(x, y)| (*y, *x));
    v
}

pub fn reparto_inicial(n: usize, area: (i32, i32)) -> Vec<Rect> {
    let m = 16;
    let caben = |w: i32, h: i32| (((area.0 - m) / (w + m)).max(1), ((area.1 - m) / (h + m)).max(1));
    let tamanos = [(340, 230), (300, 210), (300, 170), (250, 170), (250, 140), (200, 120), (LADO_MIN, ALTO_MIN)];
    let (mut w, h) = tamanos.into_iter().find(|(w, h)| caben(*w, *h).0 * caben(*w, *h).1 >= n as i32).unwrap_or(tamanos[6]);
    w = w.min(area.0 - 2 * m).max(LADO_MIN);
    let filas = caben(w, h).1;
    let h = ((area.1 - m) / filas - m).max(ALTO_MIN);
    (0..n as i32)
        .map(|i| {
            let (c, f) = (i / filas, i % filas);
            Rect::new((area.0 - (c + 1) * (w + m)).max(m), m + f * (h + m), w, h)
        })
        .collect()
}

/// Moves `r` away from the edge it is next to until it covers none of the others.
pub fn esquivar(mut r: Rect, otros: &[Rect], area: Rect, hueco: i32) -> Rect {
    let abajo = r.y + r.h / 2 > area.y + area.h / 2;
    for _ in otros {
        let Some(o) = otros.iter().find(|o| o.pisa(&r)) else { break };
        r.y = if abajo { o.y - hueco - r.h } else { o.aba() + hueco };
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_aviso_esquiva_a_los_demas() {
        let area = Rect::new(0, 0, 1000, 800);
        let r = Rect::new(400, 740, 200, 50);
        assert_eq!(esquivar(r, &[], area, 10), r);
        assert_eq!(esquivar(r, &[Rect::new(0, 740, 100, 50)], area, 10), r);
        assert_eq!(esquivar(r, &[Rect::new(300, 700, 400, 90), Rect::new(400, 600, 100, 60)], area, 10).y, 540);
        assert_eq!(esquivar(Rect::new(400, 10, 200, 50), &[Rect::new(300, 10, 400, 90)], area, 10).y, 110);
    }

    #[test]
    fn el_sitio_de_un_emergente_se_guarda_y_se_recupera() {
        let a = Rect::new(-1920, 40, 1920, 1040);
        for (x, y) in [(-1920, 40), (-380, 1000), (-977, 333), (-1, 41)] {
            let r = Rect::new(x.min(a.der() - 380), y.min(a.aba() - 80), 380, 80);
            assert_eq!(en_hueco(a, 380, 80, del_hueco(a, r)), r);
        }
        let b = Rect::new(0, 0, 1280, 680);
        assert_eq!(en_hueco(b, 380, 80, (10000, 10000)), Rect::new(900, 600, 380, 80));
        assert_eq!(en_hueco(Rect::new(0, 0, 100, 50), 380, 80, (5000, 5000)), Rect::new(0, 0, 380, 80));
    }

    #[test]
    fn el_iman_pega_a_margenes_centro_y_al_otro() {
        let a = Rect::new(0, 0, 1000, 600);
        let r = |x, y| Rect::new(x, y, 200, 100);
        assert_eq!(pegar(r(12, 300), a, None, 16, 8), (r(16, 300), Some(16), None));
        assert_eq!(pegar(r(396, 253), a, None, 16, 8), (r(400, 250), Some(500), Some(300)));
        assert_eq!(pegar(r(5000, -50), a, None, 16, 8), (r(800, 0), None, None));
        let otro = Rect::new(100, 100, 300, 50);
        assert_eq!(pegar(r(203, 155), a, Some(otro), 16, 8), (r(200, 155), Some(400), None));
    }

    #[test]
    fn adaptar_conserva_el_borde_cercano() {
        let p = Parcela { x: 1500, y: 20, ancho: 400, alto: 300, area: [1920, 1040], ..Default::default() };
        assert_eq!(adaptar(&p, (1280, 680)), Rect::new(860, 20, 400, 300));
        assert_eq!(adaptar(&p, (1920, 1040)), Rect::new(1500, 20, 400, 300));
        assert_eq!(adaptar(&p, (300, 200)), Rect::new(0, 0, 300, 200));
    }

    #[test]
    fn iman_mueve_y_estira() {
        let area = Rect::new(0, 0, 1000, 800);
        let r = iman(Rect::new(5, 300, 200, 100), &[], area, 10, 8, Bordes::TODOS);
        assert_eq!(r, Rect::new(8, 300, 200, 100));
        let otra = Rect::new(300, 300, 100, 100);
        let r = iman(Rect::new(90, 295, 205, 100), &[otra], area, 10, 8, Bordes::TODOS);
        assert_eq!(r, Rect::new(87, 300, 205, 100));
        let r = iman(Rect::new(90, 295, 205, 100), &[otra], area, 10, 8, Bordes { der: true, ..Default::default() });
        assert_eq!(r, Rect::new(90, 295, 202, 100));
    }

    #[test]
    fn iman_a_distancia_y_por_tamano() {
        let area = Rect::new(0, 0, 1900, 1000);
        let lejos = Rect::new(1500, 200, 300, 260);
        let r = iman(Rect::new(100, 207, 250, 150), &[lejos], area, 10, 8, Bordes::TODOS);
        assert_eq!((r.y, r.h), (200, 150));
        let b = Bordes { der: true, aba: true, ..Default::default() };
        assert_eq!(iman(Rect::new(100, 600, 294, 253), &[lejos], area, 10, 8, b), Rect::new(100, 600, 300, 260));
    }

    #[test]
    fn alinear_forma_filas_y_columnas() {
        let v = [Rect::new(1560, 23, 330, 225), Rect::new(1548, 262, 340, 230), Rect::new(1195, 31, 335, 228), Rect::new(1210, 280, 318, 219), Rect::new(17, 25, 280, 130)];
        let r = alinear(&v, (1920, 1040), 10);
        assert!([r[0], r[2], r[4]].iter().all(|x| x.y == 10));
        assert_eq!((r[0].x, r[0].w, r[0].h), (r[1].x, r[1].w, r[1].h));
        assert_eq!((r[2].x, r[2].w), (r[3].x, r[3].w));
        assert_eq!((r[1].y, r[0].der(), r[4].x), (r[3].y, 1910, 10));
        assert_eq!(r[2].der() + 10, r[0].x);
        assert_eq!((r[4].w, r[4].h), (280, 130));
        assert_eq!(alinear(&r, (1920, 1040), 10), r);
    }

    #[test]
    fn alinear_nunca_pisa() {
        let mut s = 7u64;
        let mut azar = |a: i32, b: i32| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            a + ((s >> 33) as i32) % (b - a)
        };
        for _ in 0..400 {
            let v: Vec<Rect> = (0..azar(1, 7)).map(|_| Rect::new(azar(0, 1500), azar(0, 800), azar(110, 420), azar(70, 260))).collect();
            let r = alinear(&v, (1920, 1040), 10);
            for (i, a) in r.iter().enumerate() {
                assert!(a.x >= 0 && a.y >= 0 && a.der() <= 1920 && a.aba() <= 1040, "{v:?} {a:?}");
                for b in &r[..i] {
                    assert!(a.x >= b.der() || b.x >= a.der() || a.y >= b.aba() || b.y >= a.aba(), "{v:?} {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn hueco_libre_se_alinea() {
        let area = Rect::new(0, 0, 1000, 800);
        let r = hueco_libre(area, &[Rect::new(690, 33, 300, 400)], (200, 100), (110, 70), 10, None);
        assert_eq!(r, Rect::new(790, 443, 200, 100));
    }

    #[test]
    fn iconos_sueltos_en_su_hueco() {
        let (area, celda) = ((1000, 600), (80, 90));
        let a = celdas_libres(area, celda, 10, &[], (320, 160), 1);
        assert_eq!(a, [(278, 108)]);
        let parcela = Rect::new(250, 90, 300, 200);
        let v = celdas_libres(area, celda, 10, &[parcela, Rect::new(8, 8, 80, 90)], (320, 160), 12);
        let r: Vec<Rect> = v.iter().map(|(x, y)| Rect::new(*x, *y, 80, 90)).collect();
        for (i, a) in r.iter().enumerate() {
            assert!(a.x >= 0 && a.der() <= 1000 && a.aba() <= 600);
            for b in r[..i].iter().chain([&parcela, &Rect::new(8, 8, 80, 90)]) {
                assert!(a.der() <= b.x || b.der() <= a.x || a.aba() <= b.y || b.aba() <= a.y, "{a:?} {b:?}");
            }
        }
        let s = [[0, 0], [1840, 950], [1840, 850], [900, 400], [905, 405]];
        let v = acomodar(&s, [1920, 1040], (1200, 700), celda, 10);
        assert_eq!((v[0].x, v[0].y, v[1].der(), v[1].aba()), (0, 0, 1200, 700));
        for (i, a) in v.iter().enumerate() {
            assert!(a.der() <= 1200 && a.aba() <= 700 && !v[..i].iter().any(|b| b.pisa(a)), "{v:?}");
        }
        assert_eq!(acomodar(&s[..3], [1920, 1040], (1920, 1040), celda, 10).iter().map(|r| [r.x, r.y]).collect::<Vec<_>>(), s[..3]);
        assert_eq!(celdas_libres(area, celda, 10, &[Rect::new(0, 0, 1000, 600)], (10, 10), 2).len(), 2);
    }

    #[test]
    fn lo_nuevo_no_pisa_nada() {
        let area = Rect::new(0, 0, 1920, 1040);
        let minimo = (110, 70);
        let pisa = |a: &Rect, b: &Rect| a.x < b.der() && b.x < a.der() && a.y < b.aba() && b.y < a.aba();
        let mut v: Vec<Rect> = vec![];
        for i in 0..24 {
            let r = hueco_libre(area, &v, (380, 190), minimo, 10, None);
            assert!(v.iter().all(|o| !pisa(&r, o)), "{i} {r:?}");
            v.push(r);
        }
        assert_eq!((v[0].w, v[0].h), (380, 190));
        let otra = Rect::new(500, 300, 400, 300);
        let r = hueco_libre(area, &[otra], (300, 200), minimo, 10, Some((600, 350)));
        assert!(!pisa(&r, &otra) && (r.w, r.h) == (300, 200) && (r.x - 600).abs() < 450, "{r:?}");
        assert_eq!(hueco_libre(area, &[otra], (300, 200), minimo, 10, Some((100, 50))), Rect::new(100, 50, 300, 200));
    }

    #[test]
    fn estirar_respeta_minimo() {
        let b = Bordes { izq: true, ..Default::default() };
        assert_eq!(estirar(Rect::new(0, 0, 200, 100), b, 500, 0, (110, 70)), Rect::new(90, 0, 110, 100));
    }

    #[test]
    fn cuadricula_encuentra_cada_celda() {
        let mut e = Estilo::default();
        for vista in [Vista::Cuadricula, Vista::Lista] {
            for escala in [1.0, 1.25, 1.5, 2.0] {
                e.vista = vista;
                let g = Cuadricula::nueva(&e, (esc(340, escala), esc(240, escala)), escala);
                for i in 0..g.columnas as usize * 2 {
                    let c = g.celda(i, 0);
                    assert!(c.x >= g.zona.x && c.der() <= g.zona.der() + 1, "{c:?} {g:?}");
                    if g.zona.contiene(c.x + 1, c.y + 1) {
                        assert_eq!(g.en(c.x + 1, c.y + 1, 99, 0), Some(i));
                        assert_eq!(g.insercion(c.x + 1, c.y + 1, 99, 0), i);
                    }
                }
                assert_eq!(g.en(g.zona.x + 5, g.zona.y + 5, 0, 0), None);
                assert_eq!(g.max_desplazamiento(1), 0);
                assert!(g.max_desplazamiento(100) > 0);
            }
        }
    }

    #[test]
    fn reparto_inicial_cabe_y_no_se_solapa() {
        for (n, area) in [(1, (1920, 1040)), (8, (1920, 1040)), (8, (1366, 728)), (8, (1280, 680)), (8, (1066, 580)), (8, (1097, 577)), (8, (800, 560))] {
            let r = reparto_inicial(n, area);
            for (i, a) in r.iter().enumerate() {
                assert!(a.x >= 0 && a.y >= 0 && a.der() <= area.0 && a.aba() <= area.1, "{a:?}");
                for b in &r[..i] {
                    assert!(a.x >= b.der() || b.x >= a.der() || a.y >= b.aba() || b.y >= a.aba(), "{area:?} {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn hueco_sin_pisar_a_nadie() {
        let area = Rect::new(0, 0, 1000, 600);
        let a = hueco_libre(area, &[], (200, 100), (110, 70), 10, None);
        assert_eq!(a, Rect::new(790, 10, 200, 100));
        let b = hueco_libre(area, &[a], (200, 100), (110, 70), 10, None);
        assert_eq!((b.x, b.y), (790, 120));
        assert_eq!(hueco_libre(area, &[area], (200, 100), (110, 70), 10, None), Rect::new(880, 10, 110, 70));
        assert_eq!(hueco_libre(area, &[], (5000, 5000), (110, 70), 10, None), Rect::new(10, 10, 980, 580));
    }
}
