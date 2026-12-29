//! 3D scenes: models, camera and lights. Row-major matrices, column vectors.

use super::escena::{numeros, valor, Familia};
use serde_json::Value;

pub type V3 = [f32; 3];
pub type M4 = [f32; 16];

pub const IGUAL: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
pub const LUCES: usize = 4;
const FUNDIDO: f32 = 1.;

pub fn mult(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|i| (0..4).map(|k| a[i / 4 * 4 + k] * b[k * 4 + i % 4]).sum())
}

fn resta(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn punto(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cruz(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unidad(v: V3, si_no: V3) -> V3 {
    let n = punto(v, v).sqrt();
    if n > 1e-6 { v.map(|c| c / n) } else { si_no }
}

fn colocar(en: V3, giros: V3, escala: V3) -> M4 {
    let [(sx, cx), (sy, cy), (sz, cz)] = giros.map(|g| g.sin_cos());
    let r = [cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx, sz * cy, sz * sy * sx + cz * cx, sz * sy * cx - cz * sx, -sy, cy * sx, cy * cx];
    let fila = |i: usize| [r[i * 3] * escala[0], r[i * 3 + 1] * escala[1], r[i * 3 + 2] * escala[2], en[i]];
    let [a, b, c] = [fila(0), fila(1), fila(2)];
    [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3], c[0], c[1], c[2], c[3], 0., 0., 0., 1.]
}

pub fn matriz(o: &Value, por_id: &Familia) -> Option<M4> {
    let (mut m, mut quien) = (IGUAL, o);
    for _ in 0..16 {
        if !valor(quien, "visible").and_then(|v| v.as_bool()).unwrap_or(true) {
            return None;
        }
        m = mult(&colocar(numeros(quien, "origin", [0.; 3]), numeros(quien, "angles", [0.; 3]), numeros(quien, "scale", [1.; 3])), &m);
        match quien.get("parent").and_then(|v| v.as_i64()).and_then(|i| por_id.get(&i)) {
            Some(p) => quien = p,
            None => break,
        }
    }
    m.iter().all(|v| v.is_finite()).then_some(m)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Clave {
    cuando: f32,
    ojo: V3,
    centro: V3,
    arriba: V3,
    zoom: f32,
}

impl Clave {
    fn leer(v: &Value) -> Clave {
        Clave {
            cuando: numeros(v, "timestamp", [0.])[0].max(0.),
            ojo: numeros(v, "eye", [0., 0., 1.]),
            centro: numeros(v, "center", [0.; 3]),
            arriba: numeros(v, "up", [0., 1., 0.]),
            zoom: numeros(v, "zoom", [1.])[0].clamp(0.05, 20.),
        }
    }

    fn entre(&self, b: &Clave, k: f32) -> Clave {
        let e = |a: V3, b: V3| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
        Clave { cuando: 0., ojo: e(self.ojo, b.ojo), centro: e(self.centro, b.centro), arriba: e(self.arriba, b.arriba), zoom: self.zoom + (b.zoom - self.zoom) * k }
    }
}

#[derive(Debug)]
struct Camino {
    dura: f32,
    claves: Vec<Clave>,
}

#[derive(Debug)]
pub struct Camara {
    quieta: Clave,
    caminos: Vec<Camino>,
    abarca: f32,
    cerca: f32,
    lejos: f32,
    funde: bool,
    plana: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vista {
    pub vp: M4,
    pub ojo: V3,
    pub derecha: V3,
    pub arriba: V3,
    pub apagada: f32,
}

impl Vista {
    pub fn ver(&self, p: V3) -> [f32; 3] {
        let f = |i: usize| self.vp[i] * p[0] + self.vp[i + 1] * p[1] + self.vp[i + 2] * p[2] + self.vp[i + 3];
        let w = f(12);
        if w < 1e-4 { [0., 0., 2.] } else { [f(0) / w, f(4) / w, f(8) / w] }
    }

    pub fn de_cara(&self, centro: V3, x: f32, y: f32) -> V3 {
        std::array::from_fn(|i| centro[i] + self.derecha[i] * x + self.arriba[i] * y)
    }

    pub fn espejo(&self) -> Vista {
        let mut vp = self.vp;
        for i in 0..4 {
            vp[i * 4 + 1] = -vp[i * 4 + 1];
        }
        (4..8).for_each(|i| vp[i] = -vp[i]);
        Vista { vp, ojo: [self.ojo[0], -self.ojo[1], self.ojo[2]], ..*self }
    }
}

impl Camara {
    pub fn leer(e: &Value, abrir: &dyn Fn(&str) -> Option<Value>) -> Camara {
        let nada = Value::Null;
        let (c, g) = (e.get("camera").unwrap_or(&nada), e.get("general").unwrap_or(&nada));
        let mut caminos = vec![];
        for n in c.get("paths").and_then(|p| p.as_array()).into_iter().flatten().filter_map(|n| n.as_str()) {
            let Some(t) = abrir(n) else { continue };
            for p in t.get("paths").and_then(|p| p.as_array()).into_iter().flatten() {
                let mut claves: Vec<Clave> = p.get("transforms").and_then(|t| t.as_array()).into_iter().flatten().map(Clave::leer).collect();
                claves.sort_by(|a, b| a.cuando.total_cmp(&b.cuando));
                let Some(ultima) = claves.last().map(|c| c.cuando) else { continue };
                let dura = if ultima > 0. { ultima } else { numeros(p, "duration", [1.])[0].clamp(1., 3600.) };
                caminos.push(Camino { dura, claves });
            }
        }
        let cerca = numeros(g, "nearz", [0.01])[0].clamp(0.001, 100.);
        Camara {
            quieta: Clave::leer(c),
            funde: caminos.len() > 1 && valor(g, "camerafade").and_then(|v| v.as_bool()).unwrap_or(true),
            caminos,
            abarca: numeros(g, "fov", [50.])[0].clamp(1., 170.).to_radians(),
            cerca,
            lejos: numeros(g, "farz", [10000.])[0].clamp(cerca * 2., 1e6),
            plana: None,
        }
    }

    pub fn plana(ancho: f32, alto: f32) -> Camara {
        Camara { quieta: Clave::leer(&Value::Null), caminos: vec![], abarca: 1., cerca: 0., lejos: 1., funde: false, plana: Some((ancho, alto)) }
    }

    pub fn es_plana(&self) -> bool {
        self.plana.is_some()
    }

    pub fn en(&self, tiempo: f32, proporcion: f32) -> Vista {
        if let Some((w, h)) = self.plana {
            const HONDO: f32 = 2000.;
            let vp = [2. / w, 0., 0., -1., 0., 2. / h, 0., -1., 0., 0., -0.5 / HONDO, 0.5, 0., 0., 0., 1.];
            return Vista { vp, ojo: [w / 2., h / 2., HONDO], derecha: [1., 0., 0.], arriba: [0., 1., 0.], apagada: 0. };
        }
        let (c, apagada) = self.donde(tiempo);
        let z = unidad(resta(c.ojo, c.centro), [0., 0., 1.]);
        let x = unidad(cruz(c.arriba, z), unidad(cruz([0., 0., 1.], z), [1., 0., 0.]));
        let y = cruz(z, x);
        let ver = [x[0], x[1], x[2], -punto(x, c.ojo), y[0], y[1], y[2], -punto(y, c.ojo), z[0], z[1], z[2], -punto(z, c.ojo), 0., 0., 0., 1.];
        let f = c.zoom / (self.abarca / 2.).tan();
        let k = self.lejos / (self.cerca - self.lejos);
        let p = [f / proporcion.max(0.01), 0., 0., 0., 0., f, 0., 0., 0., 0., k, k * self.cerca, 0., 0., -1., 0.];
        Vista { vp: mult(&p, &ver), ojo: c.ojo, derecha: x, arriba: y, apagada }
    }

    fn donde(&self, tiempo: f32) -> (Clave, f32) {
        let total: f32 = self.caminos.iter().map(|c| c.dura).sum();
        if total <= 0. {
            return (self.quieta, 0.);
        }
        let mut t = tiempo % total;
        let c = self.caminos.iter().find(|c| {
            let este = t < c.dura;
            t -= if este { 0. } else { c.dura };
            este
        });
        let Some(c) = c else { return (self.quieta, 0.) };
        let i = c.claves.iter().rposition(|k| k.cuando <= t).unwrap_or(0);
        let (a, b) = (&c.claves[i], &c.claves[(i + 1).min(c.claves.len() - 1)]);
        let k = if b.cuando > a.cuando { ((t - a.cuando) / (b.cuando - a.cuando)).clamp(0., 1.) } else { 0. };
        let apagada = if self.funde { 1. - (t.min(c.dura - t) / FUNDIDO).clamp(0., 1.) } else { 0. };
        (a.entre(b, k), apagada)
    }
}

#[derive(Debug, Default)]
pub struct Luces {
    pub puntos: Vec<(V3, [f32; 4])>,
    pub ambiente: V3,
    pub cielo: V3,
}

impl Luces {
    pub fn leer(e: &Value, por_id: &Familia) -> Luces {
        let g = e.get("general").unwrap_or(&Value::Null);
        let mut l = Luces { puntos: vec![], ambiente: numeros(g, "ambientcolor", [0.3; 3]), cielo: numeros(g, "skylightcolor", [0.3; 3]) };
        for o in e.get("objects").and_then(|o| o.as_array()).into_iter().flatten() {
            if l.puntos.len() == LUCES || !o.get("light").and_then(|l| l.as_str()).is_some_and(|l| l.ends_with("point")) {
                continue;
            }
            let Some(m) = matriz(o, por_id) else { continue };
            let cuanta = numeros(o, "intensity", [1.])[0];
            let [r, g, b] = numeros(o, "color", [1.; 3]).map(|c| c * cuanta);
            l.puntos.push(([m[3], m[7], m[11]], [r, g, b, numeros(o, "radius", [1.])[0].max(0.001)]));
        }
        l
    }
}

pub struct Mundo {
    pub camara: Camara,
    pub luces: Luces,
}

#[derive(Debug, PartialEq)]
pub struct Modelo {
    pub archivo: String,
    pub piel: usize,
    pub matriz: M4,
    pub refleja: bool,
}

pub const NORMAL: u32 = 2;
pub const TANGENTE: u32 = 4;
pub const PUNTO: u32 = 8;
pub const DOBLE: u32 = 0x20;

#[derive(Debug, PartialEq)]
pub struct Malla<'a> {
    pub materiales: Vec<String>,
    pub forma: u32,
    pub vertices: &'a [u8],
    pub indices: &'a [u8],
}

pub fn paso(forma: u32) -> Option<usize> {
    let suma = [(1, 12), (NORMAL, 12), (TANGENTE, 16), (PUNTO, 8), (DOBLE, 16)].iter().filter(|(b, _)| forma & b != 0).map(|x| x.1).sum();
    (forma & 1 != 0 && forma & !(1 | NORMAL | TANGENTE | PUNTO | DOBLE) == 0).then_some(suma)
}

pub fn desde(forma: u32, parte: u32) -> usize {
    paso((forma & (parte - 1)) | 1).unwrap_or(0)
}

pub fn mallas(b: &[u8]) -> Option<Vec<Malla<'_>>> {
    let version: u32 = std::str::from_utf8(b.get(..8)?.strip_prefix(b"MDLV")?).ok()?.parse().ok()?;
    let mut i = 9;
    fn n(b: &[u8], i: &mut usize) -> Option<usize> {
        let v = u32::from_le_bytes(b.get(*i..*i + 4)?.try_into().ok()?);
        *i += 4;
        Some(v as usize)
    }
    fn trozo<'a>(b: &'a [u8], i: &mut usize) -> Option<&'a [u8]> {
        let l = n(b, i)?;
        let t = b.get(*i..i.checked_add(l)?)?;
        *i += l;
        Some(t)
    }
    let (forma, pieles, piezas) = (n(b, &mut i)? as u32, n(b, &mut i)?, n(b, &mut i)?);
    if !(1..=64).contains(&pieles) || piezas > 1024 {
        return None;
    }
    let mut v = vec![];
    for k in 0..piezas {
        if k > 0 && version > 14 {
            const NOMBRE: &[u8] = b"materials/";
            i += b.get(i..)?.windows(NOMBRE.len()).position(|w| w == NOMBRE)?;
        }
        let mut materiales = vec![];
        for _ in 0..pieles {
            let l = b.get(i..)?.iter().take(1024).position(|c| *c == 0)?;
            materiales.push(String::from_utf8_lossy(&b[i..i + l]).into_owned());
            i += l + 1;
        }
        n(b, &mut i)?;
        let mut suya = forma;
        if version >= 17 {
            i += 24;
            suya = n(b, &mut i)? as u32;
        }
        let m = Malla { materiales, forma: suya, vertices: trozo(b, &mut i)?, indices: trozo(b, &mut i)? };
        let p = paso(suya)?;
        if m.vertices.is_empty() || m.vertices.len() % p != 0 || m.indices.len() < 6 || m.indices.len() % 2 != 0 {
            return None;
        }
        v.push(m);
    }
    Some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn cerca(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
    }

    #[test]
    fn la_camara_mira_donde_dice() {
        let e = json!({"camera": {"eye": "0 1 5", "center": "0 1 0", "up": "0 1 0"}, "general": {"fov": 90, "nearz": 1, "farz": 100}});
        let v = Camara::leer(&e, &|_| None).en(3., 2.);
        assert!(cerca(&v.ver([0., 1., 4.]), &[0., 0., 0.]));
        assert!(cerca(&v.ver([0., 1., -95.]), &[0., 0., 1.]));
        assert!(cerca(&v.ver([10., 6., 0.])[..2], &[1., 1.]));
        assert!(v.ver([0., 1., 9.])[2] > 1.);
        assert!(cerca(&v.de_cara([1., 1., 1.], 2., 3.), &[3., 4., 1.]));
        let (r, d) = (v.espejo().ver([1., 0.5, 0.]), v.ver([1., -0.5, 0.]));
        assert!(cerca(&r, &[d[0], -d[1], d[2]]));
        let p = Camara::plana(200., 100.).en(0., 2.);
        assert!(cerca(&p.ver([200., 100., 0.])[..2], &[1., 1.]) && cerca(&p.ver([0., 0., 0.])[..2], &[-1., -1.]));
    }

    #[test]
    fn la_camara_sigue_sus_caminos() {
        let e = json!({"camera": {"paths": ["a.json"]}, "general": {}});
        let clave = |t: f32, x: &str| json!({"timestamp": t, "eye": x, "center": "0 0 -9", "up": "0 1 0"});
        let a = json!({"paths": [{"duration": 300, "transforms": [clave(10., "10 0 0"), clave(0., "0 0 0")]}, {"duration": 4, "transforms": [clave(0., "0 7 0")]}, {"transforms": []}]});
        let c = Camara::leer(&e, &|n| (n == "a.json").then(|| a.clone()));
        assert!(cerca(&c.en(5., 1.).ojo, &[5., 0., 0.]) && c.en(5., 1.).apagada == 0.);
        assert!(cerca(&c.en(12., 1.).ojo, &[0., 7., 0.]));
        assert!((c.en(14.5, 1.).apagada - 0.5).abs() < 0.01);
        assert!(cerca(&c.en(14. + 5., 1.).ojo, &[5., 0., 0.]));
    }

    #[test]
    fn coloca_con_sus_padres() {
        let o = [json!({"id": 1, "origin": "10 0 0", "angles": "0 1.5707963 0", "scale": "2 2 2"}), json!({"id": 2, "parent": 1, "origin": "1 0 0"}), json!({"id": 3, "parent": 4}), json!({"id": 4, "visible": false})];
        let f = super::super::escena::familia(&o);
        let m = matriz(&o[1], &f).unwrap();
        assert!(cerca(&[m[3], m[7], m[11]], &[10., 0., -2.]));
        assert!(matriz(&o[2], &f).is_none());
    }

    pub fn modelo(version: u32, forma: u32, piezas: usize, cola: usize) -> Vec<u8> {
        let mut b = format!("MDLV{version:04}\0").into_bytes();
        let n = |b: &mut Vec<u8>, v: usize| b.extend((v as u32).to_le_bytes());
        n(&mut b, forma as usize);
        n(&mut b, 1);
        n(&mut b, piezas);
        for k in 0..piezas {
            b.extend(format!("materials/{k}.json\0").bytes());
            n(&mut b, 0);
            if version >= 17 {
                b.extend([0; 24]);
                n(&mut b, forma as usize);
            }
            let v = 3 * paso(forma).unwrap();
            n(&mut b, v);
            b.extend(vec![k as u8; v]);
            n(&mut b, 6);
            b.extend([0, 0, 1, 0, 2, 0]);
            b.extend(vec![0; cola]);
        }
        b
    }

    #[test]
    fn lee_los_modelos() {
        assert_eq!([0x9, 0xB, 0xF, 0x27].map(paso), [Some(20), Some(32), Some(48), Some(56)]);
        assert_eq!((paso(0x109), paso(8), desde(0x27, DOBLE), desde(0x9, PUNTO), desde(0xF, TANGENTE)), (None, None, 40, 12, 24));
        for (version, cola) in [(4, 0), (14, 0), (23, 6), (26, 15)] {
            let b = modelo(version, 0xB, 3, cola);
            let m = mallas(&b).unwrap();
            assert_eq!((m.len(), m[2].materiales[0].as_str(), m[1].vertices[0], m[1].indices.len()), (3, "materials/2.json", 1, 6));
            for n in 0..b.len() {
                let _ = mallas(&b[..n]);
            }
        }
        assert!(mallas(b"MDLV00x1\0").is_none() && mallas(b"").is_none());
    }
}
