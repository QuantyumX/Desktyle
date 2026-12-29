//! Wallpaper Engine scenes: reads `scene.pkg` and composes its image layers. Packages are untrusted, so every read is bounds-checked.

use serde_json::Value;
use std::collections::HashMap;

pub type Descodificar<'a> = &'a dyn Fn(&[u8]) -> Option<(usize, usize, Vec<u8>)>;

const MAX: usize = 8192 * 8192 * 4;
const MAX_CUADROS: usize = 600;

struct Lector<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Lector<'a> {
    fn trozo(&mut self, n: usize) -> Option<&'a [u8]> {
        let t = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(t)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.trozo(4)?.try_into().ok()?))
    }

    fn n(&mut self) -> Option<usize> {
        self.u32().map(|n| n as usize)
    }

    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }

    fn texto(&mut self) -> Option<String> {
        let n = self.n()?;
        Some(String::from_utf8_lossy(self.trozo(n)?).into_owned())
    }

    fn marca(&mut self) -> Option<&'a [u8]> {
        self.trozo(9).filter(|m| m[8] == 0).map(|m| &m[..8])
    }
}

pub struct Paquete<'a>(HashMap<String, &'a [u8]>);

impl<'a> Paquete<'a> {
    pub fn leer(b: &'a [u8]) -> Option<Paquete<'a>> {
        let mut l = Lector { b, i: 0 };
        if !l.texto()?.starts_with("PKGV") {
            return None;
        }
        let mut v = Vec::new();
        for _ in 0..l.n()? {
            v.push((l.texto()?, l.n()?, l.n()?));
        }
        let datos = b.get(l.i..)?;
        let uno = |(nombre, desde, n): (String, usize, usize)| Some((nombre.replace('\\', "/").to_lowercase(), datos.get(desde..desde.checked_add(n)?)?));
        Some(Paquete(v.into_iter().filter_map(uno).collect()))
    }

    pub fn archivo(&self, n: &str) -> Option<&'a [u8]> {
        self.0.get(&n.replace('\\', "/").to_lowercase()).copied()
    }

    pub fn json(&self, n: &str) -> Option<Value> {
        json(self.archivo(n)?)
    }

    pub fn escena(&self, nombre: &str) -> Option<Value> {
        self.json(&format!("{nombre}.json")).or_else(|| self.json("scene.json"))
    }
}

pub fn json(b: &[u8]) -> Option<Value> {
    let t = String::from_utf8_lossy(b);
    let t = t.trim_start_matches('\u{feff}');
    serde_json::from_str(t).or_else(|_| serde_json::from_slice(&limpiar(t.as_bytes()))).ok()
}

fn limpiar(b: &[u8]) -> Vec<u8> {
    let mut sale = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let desde = i;
        match (b[i], b.get(i + 1)) {
            (b'"', _) => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += 1 + (b[i] == b'\\') as usize;
                }
                i = (i + 1).min(b.len());
                sale.extend(&b[desde..i]);
            }
            (b'/', Some(b'/')) => i += b[i..].iter().position(|c| *c == b'\n').unwrap_or(b.len() - i),
            (b'/', Some(b'*')) => i += b[i..].windows(2).skip(2).position(|c| c == b"*/").map_or(b.len() - i, |n| n + 4),
            (c, _) => {
                if matches!(c, b'}' | b']') {
                    while sale.last().is_some_and(|c: &u8| c.is_ascii_whitespace()) {
                        sale.pop();
                    }
                    if sale.last() == Some(&b',') {
                        sale.pop();
                    }
                }
                sale.push(c);
                i += 1;
            }
        }
    }
    sale
}

pub struct Imagen {
    pub fila: usize,
    pub ancho: usize,
    pub alto: usize,
    pub px: Vec<u8>,
}

impl Imagen {
    fn color(&self, x: i64, y: i64, zona: &Zona) -> [f32; 4] {
        let x = (x.clamp(0, zona.w as i64 - 1) as usize + zona.x).min(self.fila - 1);
        let y = y.clamp(0, zona.h as i64 - 1) as usize + zona.y;
        self.px.get((y * self.fila + x) * 4..).and_then(|p| p.first_chunk::<4>()).map_or([0.; 4], |p| p.map(|c| c as f32))
    }
}

#[derive(Clone, Copy)]
pub struct Zona {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

pub struct Cuadro {
    pub imagen: usize,
    pub segundos: f32,
    pub zona: Zona,
}

pub struct Textura<'a> {
    pub formato: u32,
    pub marcas: u32,
    pub ancho: usize,
    pub alto: usize,
    imagenes: Vec<(&'a [u8], usize, usize, Option<usize>)>,
    con_formato: bool,
    pub cuadros: Vec<Cuadro>,
}

impl<'a> Textura<'a> {
    pub fn leer(b: &'a [u8]) -> Option<Textura<'a>> {
        let mut l = Lector { b, i: 0 };
        if !l.marca()?.starts_with(b"TEXV") || !l.marca()?.starts_with(b"TEXI") {
            return None;
        }
        let (formato, marcas, _tw, _th, ancho, alto, _) = (l.u32()?, l.u32()?, l.n()?, l.n()?, l.n()?, l.n()?, l.u32()?);
        let version = match l.marca()? {
            b"TEXB0001" => 1,
            b"TEXB0002" => 2,
            b"TEXB0003" => 3,
            b"TEXB0004" => 4,
            _ => return None,
        };
        let cuantas = l.n()?;
        let con_formato = version >= 3 && l.u32()? != u32::MAX;
        if version == 4 && l.u32()? == 1 {
            return None;
        }
        let mut imagenes = Vec::new();
        for _ in 0..cuantas {
            for nivel in 0..l.n()? {
                let (w, h) = (l.n()?, l.n()?);
                let comprimida = if version > 1 { (l.u32()? == 1, l.n()?) } else { (false, 0) };
                let n = l.n()?;
                let datos = l.trozo(n)?;
                if nivel == 0 {
                    imagenes.push((datos, w, h, comprimida.0.then_some(comprimida.1)));
                }
            }
        }
        let cuadros = Self::cuadros(&mut l).unwrap_or_default();
        (!imagenes.is_empty() && ancho > 0 && alto > 0).then_some(Textura { formato, marcas, ancho, alto, imagenes, con_formato, cuadros })
    }

    fn cuadros(l: &mut Lector) -> Option<Vec<Cuadro>> {
        let marca = l.marca()?;
        let enteros = marca == b"TEXS0001";
        if !marca.starts_with(b"TEXS") {
            return None;
        }
        let n = l.n()?.min(MAX_CUADROS);
        if marca == b"TEXS0003" {
            l.trozo(8)?;
        }
        (0..n)
            .map(|_| {
                let (imagen, segundos) = (l.n()?, l.f32()?);
                let mut v = [0f32; 6];
                for x in &mut v {
                    *x = if enteros { l.u32()? as f32 } else { l.f32()? };
                }
                let [x, y, w, _, _, h] = v;
                let zona = Zona { x: x.max(0.) as usize, y: y.max(0.) as usize, w: w as usize, h: h as usize };
                (zona.w > 0 && zona.h > 0).then_some(Cuadro { imagen, segundos, zona })
            })
            .collect()
    }

    pub fn imagen(&self, i: usize, descodificar: Descodificar) -> Option<Imagen> {
        let (datos, w, h, comprimida) = *self.imagenes.get(i)?;
        let abierta;
        let datos = match comprimida {
            Some(n) if n <= MAX => {
                abierta = lz4_flex::block::decompress(datos, n).ok()?;
                &abierta[..]
            }
            Some(_) => return None,
            None => datos,
        };
        if self.con_formato {
            let (fila, h, px) = descodificar(datos)?;
            return Some(Imagen { fila, ancho: self.ancho.min(fila), alto: self.alto.min(h), px });
        }
        let total = w.checked_mul(h)?.checked_mul(4).filter(|n| *n > 0 && *n <= MAX)?;
        let px = match self.formato {
            0 => datos.get(..total)?.to_vec(),
            4 | 6 | 7 => bloques(self.formato, datos, w, h)?,
            8 => datos.get(..total / 2)?.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
            9 => datos.get(..total / 4)?.iter().flat_map(|c| [*c, *c, *c, 255]).collect(),
            _ => return None,
        };
        Some(Imagen { fila: w, ancho: self.ancho.min(w), alto: self.alto.min(h), px })
    }
}

fn bloques(formato: u32, datos: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    let largo = if formato == 7 { 8 } else { 16 };
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    let datos = datos.get(..bw * bh * largo)?;
    let mut px = vec![0u8; w * h * 4];
    for (i, b) in datos.chunks_exact(largo).enumerate() {
        let c = &b[largo - 8..];
        let (c0, c1) = (u16::from_le_bytes([c[0], c[1]]), u16::from_le_bytes([c[2], c[3]]));
        let abrir = |c: u16| [(c >> 11 & 31) as u32 * 255 / 31, (c >> 5 & 63) as u32 * 255 / 63, (c & 31) as u32 * 255 / 31];
        let (a, z) = (abrir(c0), abrir(c1));
        let mezcla = |p: u32, q: u32| [0, 1, 2].map(|k| (a[k] * p + z[k] * q) / (p + q));
        let cuatro = formato != 7 || c0 > c1;
        let colores = if cuatro { [a, z, mezcla(2, 1), mezcla(1, 2)] } else { [a, z, mezcla(1, 1), [0; 3]] };
        let quien = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
        let alfas = u64::from_le_bytes(b[..8].try_into().ok()?);
        for k in 0..16 {
            let (x, y) = (i % bw * 4 + k % 4, i / bw * 4 + k / 4);
            if x >= w || y >= h {
                continue;
            }
            let n = (quien >> (2 * k) & 3) as usize;
            let alfa = match formato {
                7 => if cuatro || n < 3 { 255 } else { 0 },
                6 => (alfas >> (4 * k) & 15) as u32 * 17,
                _ => {
                    let (a0, a1) = (b[0] as u32, b[1] as u32);
                    match (alfas >> (16 + 3 * k) & 7) as u32 {
                        0 => a0,
                        1 => a1,
                        n if a0 > a1 => (a0 * (8 - n) + a1 * (n - 1)) / 7,
                        6 => 0,
                        7 => 255,
                        n => (a0 * (6 - n) + a1 * (n - 1)) / 5,
                    }
                }
            };
            let [r, g, bl] = colores[n];
            px[(y * w + x) * 4..][..4].copy_from_slice(&[r as u8, g as u8, bl as u8, alfa as u8]);
        }
    }
    Some(px)
}

/// BC4 compression for effect masks: half a byte per pixel.
pub fn comprimir(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut sale = Vec::with_capacity(w.div_ceil(4) * h.div_ceil(4) * 8);
    for y in (0..h).step_by(4) {
        for x in (0..w).step_by(4) {
            let b: [u8; 16] = std::array::from_fn(|i| px[(y + i / 4).min(h - 1) * w + (x + i % 4).min(w - 1)]);
            let (a, z) = b.iter().fold((0, 255), |(a, z), v| (a.max(*v), z.min(*v)));
            let mut quien = 0u64;
            if a > z {
                for (i, v) in b.iter().enumerate() {
                    let n = ((a - v) as u32 * 14 + (a - z) as u32) / (2 * (a - z) as u32);
                    quien |= [0u64, 2, 3, 4, 5, 6, 7, 1][n as usize] << (3 * i);
                }
            }
            sale.extend([a, z]);
            sale.extend(&quien.to_le_bytes()[..6]);
        }
    }
    sale
}

pub fn valor<'v>(o: &'v Value, k: &str) -> Option<&'v Value> {
    let v = o.get(k)?;
    v.get("value").or(Some(v)).filter(|v| !v.is_null())
}

pub fn numeros<const N: usize>(o: &Value, k: &str, si_no: [f32; N]) -> [f32; N] {
    let Some(v) = valor(o, k) else { return si_no };
    if let Some(n) = v.as_f64() {
        return [n as f32; N];
    }
    let v: Vec<f32> = v.as_str().unwrap_or("").split_whitespace().filter_map(|n| n.parse().ok()).filter(|n: &f32| n.is_finite()).collect();
    v.get(..N).and_then(|v| v.try_into().ok()).unwrap_or(si_no)
}

pub struct Capa<'a> {
    pub textura: Option<Textura<'a>>,
    abierta: Option<(usize, Imagen)>,
    pub centro: (f32, f32),
    pub medida: (f32, f32),
    pub giro: f32,
    pub tinte: [f32; 4],
    pub suma: bool,
    pub pase: Value,
}

pub struct Escena<'a> {
    pub ancho: usize,
    pub alto: usize,
    fondo: [f32; 3],
    capas: Vec<Capa<'a>>,
}

impl<'a> Escena<'a> {
    pub fn leer(b: &'a [u8], nombre: &str) -> Option<Escena<'a>> {
        let p = Paquete::leer(b)?;
        let e = p.escena(nombre)?;
        let g = e.get("general")?;
        let vista = g.get("orthogonalprojection").filter(|v| !v.is_null())?;
        let objetos = e.get("objects")?.as_array()?;
        let familia = familia(objetos);
        let mut capas: Vec<Capa> = objetos.iter().filter_map(|o| capa(&p, o, &familia)).collect();
        let (ancho, alto) = medidas(vista, capas.iter().map(|c| c.medida))?;
        capas.iter_mut().for_each(|c| c.centro.1 = alto as f32 - c.centro.1);
        capas.iter().any(|c| c.textura.is_some()).then(|| Escena { ancho, alto, fondo: numeros(g, "clearcolor", [0.; 3]), capas })
    }

    pub fn tiempos(&self) -> Vec<f32> {
        let v = self.capas.iter().filter_map(|c| c.textura.as_ref()).map(|t| &t.cuadros).max_by_key(|c| c.len());
        v.filter(|c| c.len() > 1).map_or(vec![0.], |c| c.iter().map(|c| c.segundos).collect())
    }

    pub fn componer(&mut self, n: usize, descodificar: Descodificar) -> Option<Vec<u32>> {
        let (w, h) = (self.ancho, self.alto);
        let mut lienzo = vec![[self.fondo[0] * 255., self.fondo[1] * 255., self.fondo[2] * 255.]; w * h];
        let mut algo = false;
        for c in &mut self.capas {
            algo |= c.pintar(&mut lienzo, (w, h), n, descodificar);
        }
        let byte = |v: f32| v.round().clamp(0., 255.) as u32;
        algo.then(|| lienzo.iter().map(|c| 0xFF00_0000 | byte(c[0]) << 16 | byte(c[1]) << 8 | byte(c[2])).collect())
    }
}

pub fn medidas(vista: &Value, capas: impl Iterator<Item = (f32, f32)>) -> Option<(usize, usize)> {
    let lado = |k: &str| vista.get(k).and_then(|v| v.as_f64()).filter(|v| (1. ..=8192.).contains(v)).map(|v| v as usize);
    if let (Some(w), Some(h)) = (lado("width"), lado("height")) {
        return Some((w, h));
    }
    let (w, h) = capas.max_by(|a, b| (a.0 * a.1).total_cmp(&(b.0 * b.1)))?;
    Some(((w as usize).clamp(1, 8192), (h as usize).clamp(1, 8192)))
}

pub type Familia<'v> = HashMap<i64, &'v Value>;

pub fn familia(objetos: &[Value]) -> Familia<'_> {
    objetos.iter().filter_map(|o| Some((o.get("id")?.as_i64()?, o))).collect()
}

const MAX_CARPETA: u64 = 1 << 30;

pub fn abrir(ruta: &std::path::Path) -> Option<Vec<u8>> {
    if ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("pkg")) {
        return std::fs::read(ruta).ok();
    }
    let dir = ruta.parent()?;
    let (mut lista, mut quedan, mut total) = (vec![], vec![(dir.to_path_buf(), 0)], 0);
    while let Some((d, hondo)) = quedan.pop() {
        for e in std::fs::read_dir(d).ok()?.flatten() {
            let (Ok(tipo), r) = (e.file_type(), e.path()) else { continue };
            if tipo.is_dir() && hondo < 8 {
                quedan.push((r, hondo + 1));
                continue;
            }
            let ext = r.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !tipo.is_file() || !matches!(ext.as_str(), "json" | "tex" | "mdl" | "vert" | "frag" | "geom" | "h" | "mp3" | "ogg" | "wav" | "flac") {
                continue;
            }
            total += e.metadata().ok()?.len();
            if total > MAX_CARPETA || lista.len() > 20_000 {
                return None;
            }
            lista.push((r.strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/"), r));
        }
    }
    let n = |v: &mut Vec<u8>, n: usize| v.extend((n as u32).to_le_bytes());
    let texto = |v: &mut Vec<u8>, t: &str| {
        n(v, t.len());
        v.extend(t.bytes());
    };
    let (mut sale, mut datos) = (vec![], Vec::with_capacity(total as usize));
    texto(&mut sale, "PKGV0001");
    n(&mut sale, lista.len());
    for (nombre, r) in &lista {
        let b = std::fs::read(r).ok()?;
        texto(&mut sale, nombre);
        n(&mut sale, datos.len());
        n(&mut sale, b.len());
        datos.extend(b);
    }
    sale.append(&mut datos);
    Some(sale)
}

pub struct Sitio {
    pub en: [f32; 2],
    pub escala: [f32; 3],
    pub giro: f32,
}

pub fn sitio(o: &Value, por_id: &Familia) -> Option<Sitio> {
    let [mut x, mut y, _] = numeros(o, "origin", [0.; 3]);
    let [mut ex, mut ey, ez] = numeros(o, "scale", [1.; 3]);
    let mut giro = numeros(o, "angles", [0.; 3])[2];
    let mut quien = o;
    for _ in 0..16 {
        if !valor(quien, "visible").and_then(|v| v.as_bool()).unwrap_or(true) {
            return None;
        }
        let Some(padre) = quien.get("parent").and_then(|v| v.as_i64()).and_then(|i| por_id.get(&i)) else { break };
        let ([px, py, _], [sx, sy, _], g) = (numeros(padre, "origin", [0.; 3]), numeros(padre, "scale", [1.; 3]), numeros(padre, "angles", [0.; 3])[2]);
        (x, y) = (x * sx, y * sy);
        (x, y) = (px + x * g.cos() - y * g.sin(), py + x * g.sin() + y * g.cos());
        (ex, ey, giro) = (ex * sx, ey * sy, giro + g);
        quien = padre;
    }
    Some(Sitio { en: [x, y], escala: [ex, ey, ez], giro })
}

pub fn capa<'a>(p: &Paquete<'a>, o: &Value, por_id: &Familia) -> Option<Capa<'a>> {
    let modelo = o.get("image")?.as_str()?;
    let liso = modelo.ends_with("util/solidlayer.json");
    let (mut textura, mut suma, mut brillo, mut como) = (None, false, 1., Value::Null);
    let mut suya = [0f32; 2];
    if !liso {
        let modelo = p.json(modelo)?;
        suya = [numeros(&modelo, "width", [0.])[0], numeros(&modelo, "height", [0.])[0]];
        let material = p.json(modelo.get("material")?.as_str()?)?;
        let pase = material.get("passes")?.get(0)?;
        let t = pase.get("textures")?.get(0)?.as_str()?;
        textura = Some(Textura::leer(p.archivo(&format!("materials/{t}.tex"))?)?);
        suma = pase.get("blending").and_then(|b| b.as_str()) == Some("additive");
        let ajustes = pase.get("constantshadervalues").and_then(|v| v.as_object());
        brillo = ajustes.into_iter().flatten().find(|(k, _)| k.to_lowercase().ends_with("brightness")).and_then(|(_, v)| v.as_f64()).unwrap_or(1.) as f32;
        como = pase.clone();
    }
    let Sitio { en: [x, y], escala: [ex, ey, _], giro } = sitio(o, por_id)?;
    let propia = textura.as_ref().map_or([0.; 2], |t| t.cuadros.first().map_or([t.ancho as f32, t.alto as f32], |c| [c.zona.w as f32, c.zona.h as f32]));
    let [w, h] = numeros(o, "size", if suya[0] >= 1. && suya[1] >= 1. { suya } else { propia });
    let [r, g, b] = numeros(o, "color", [1.; 3]);
    let brillo = brillo * numeros(o, "brightness", [1.])[0];
    let alfa = numeros(o, "alpha", [1.])[0].clamp(0., 1.);
    let medida = (w * ex, h * ey);
    let lado = o.get("alignment").and_then(|v| v.as_str()).unwrap_or("center");
    let hacia = |a: &str, b: &str| lado.contains(a) as i32 as f32 - lado.contains(b) as i32 as f32;
    let (ax, ay) = (hacia("left", "right") * medida.0 / 2., hacia("bottom", "top") * medida.1 / 2.);
    let centro = (x + ax * giro.cos() - ay * giro.sin(), y + ax * giro.sin() + ay * giro.cos());
    let bien = alfa > 0. && medida.0.abs() >= 1. && medida.1.abs() >= 1.;
    bien.then_some(Capa { textura, abierta: None, centro, medida, giro, tinte: [r * brillo, g * brillo, b * brillo, alfa], suma, pase: como })
}

impl Capa<'_> {
    pub fn vacia(centro: (f32, f32), medida: (f32, f32), giro: f32, alfa: f32) -> Self {
        Capa { textura: None, abierta: None, centro, medida, giro, tinte: [1., 1., 1., alfa], suma: false, pase: Value::Null }
    }

    fn pintar(&mut self, lienzo: &mut [[f32; 3]], (w, h): (usize, usize), n: usize, descodificar: Descodificar) -> bool {
        let mut zona = Zona { x: 0, y: 0, w: 1, h: 1 };
        if let Some(t) = &self.textura {
            let cuadro = (!t.cuadros.is_empty()).then(|| &t.cuadros[n % t.cuadros.len()]);
            let i = cuadro.map_or(0, |c| c.imagen);
            if self.abierta.as_ref().is_none_or(|a| a.0 != i) {
                self.abierta = None;
                let Some(imagen) = t.imagen(i, descodificar) else { return false };
                self.abierta = Some((i, imagen));
            }
            let Some((_, img)) = &self.abierta else { return false };
            zona = cuadro.map_or(Zona { x: 0, y: 0, w: img.ancho, h: img.alto }, |c| c.zona);
        }
        let img = self.abierta.as_ref().map(|a| &a.1);
        let (sen, cos) = self.giro.sin_cos();
        let (mw, mh) = ((self.medida.0 * cos).abs() + (self.medida.1 * sen).abs(), (self.medida.0 * sen).abs() + (self.medida.1 * cos).abs());
        let tramo = |c: f32, m: f32, tope: usize| ((c - m / 2.).floor().clamp(0., tope as f32) as usize, (c + m / 2.).ceil().clamp(0., tope as f32) as usize);
        let ((x0, x1), (y0, y1)) = (tramo(self.centro.0, mw, w), tramo(self.centro.1, mh, h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f32 + 0.5 - self.centro.0, y as f32 + 0.5 - self.centro.1);
                let (u, v) = ((dx * cos - dy * sen) / self.medida.0 + 0.5, (dx * sen + dy * cos) / self.medida.1 + 0.5);
                if !(0. ..=1.).contains(&u) || !(0. ..=1.).contains(&v) {
                    continue;
                }
                let c = img.map_or([255.; 4], |i| muestra(i, &zona, u * zona.w as f32 - 0.5, v * zona.h as f32 - 0.5));
                let a = c[3] / 255. * self.tinte[3];
                for (k, d) in lienzo[y * w + x].iter_mut().enumerate() {
                    *d = *d * if self.suma { 1. } else { 1. - a } + c[k] * self.tinte[k] * a;
                }
            }
        }
        true
    }
}

fn muestra(i: &Imagen, z: &Zona, x: f32, y: f32) -> [f32; 4] {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (x0, y0) = (x0 as i64, y0 as i64);
    if fx < 0.01 && fy < 0.01 {
        return i.color(x0, y0, z);
    }
    let pesos = [(0, 0, (1. - fx) * (1. - fy)), (1, 0, fx * (1. - fy)), (0, 1, (1. - fx) * fy), (1, 1, fx * fy)];
    let (mut c, mut a) = ([0.; 3], 0.);
    for (dx, dy, p) in pesos {
        let v = i.color(x0 + dx, y0 + dy, z);
        (0..3).for_each(|k| c[k] += v[k] * v[3] * p);
        a += v[3] * p;
    }
    if a > 0. { [c[0] / a, c[1] / a, c[2] / a, a] } else { [0.; 4] }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn texto(n: &str) -> Vec<u8> {
        [&(n.len() as u32).to_le_bytes(), n.as_bytes()].concat()
    }

    fn paquete(archivos: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut b = texto("PKGV0016");
        b.extend((archivos.len() as u32).to_le_bytes());
        let mut desde = 0u32;
        for (n, d) in archivos {
            b.extend(texto(n));
            b.extend(desde.to_le_bytes());
            b.extend((d.len() as u32).to_le_bytes());
            desde += d.len() as u32;
        }
        archivos.iter().for_each(|a| b.extend(&a.1));
        b
    }

    fn tex(w: usize, h: usize, comprimida: bool, px: &[[u8; 4]], cuadros: &[[f32; 4]]) -> Vec<u8> {
        let fila = px.len() / h;
        let datos = px.concat();
        let (n, datos) = (datos.len(), if comprimida { lz4_flex::block::compress(&datos) } else { datos });
        let mut b = b"TEXV0005\0TEXI0001\0".to_vec();
        let mut poner = |v: &[usize]| v.iter().for_each(|n| b.extend((*n as u32).to_le_bytes()));
        poner(&[0, 2, fila, h, w, h, 0]);
        b.extend(b"TEXB0003\0");
        let mut poner = |v: &[usize]| v.iter().for_each(|n| b.extend((*n as u32).to_le_bytes()));
        poner(&[1, u32::MAX as usize, 1, fila, h, comprimida as usize, n, datos.len()]);
        b.extend(datos);
        if !cuadros.is_empty() {
            b.extend(b"TEXS0003\0");
            for n in [cuadros.len() as u32, w as u32, h as u32] {
                b.extend(n.to_le_bytes());
            }
            for [x, y, w, h] in cuadros {
                b.extend(0u32.to_le_bytes());
                [0.05, *x, *y, *w, 0., 0., *h].iter().for_each(|v: &f32| b.extend(v.to_le_bytes()));
            }
        }
        b
    }

    fn escena(objetos: &str, texturas: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
        let mut v = vec![("scene.json", format!(r#"{{"general":{{"clearcolor":"0 0 0","orthogonalprojection":{{"width":4,"height":2}}}},"objects":[{objetos}]}}"#).into_bytes())];
        let nombres: Vec<_> = texturas.iter().map(|t| [format!("models/{}.json", t.0), format!("materials/{}.json", t.0), format!("materials/{}.tex", t.0)]).collect();
        for ((n, t), r) in texturas.into_iter().zip(&nombres) {
            v.push((&r[0], format!(r#"{{"material":"materials/{n}.json"}}"#).into_bytes()));
            v.push((&r[1], format!(r#"{{"passes":[{{"blending":"translucent","textures":["{n}"]}}]}}"#).into_bytes()));
            v.push((&r[2], t));
        }
        paquete(&v)
    }

    const ROJO: [u8; 4] = [255, 0, 0, 255];
    const AZUL: [u8; 4] = [0, 0, 255, 255];
    const NADA: [u8; 4] = [9, 9, 9, 0];
    const SIN: Descodificar = &|_| None;

    #[test]
    fn compone_las_capas_en_su_sitio() {
        let fondo = tex(4, 2, true, &[ROJO; 8], &[]);
        let encima = tex(2, 1, false, &[AZUL, NADA, ROJO, ROJO], &[]);
        let b = escena(
            r#"{"id":1,"image":"models/f.json","origin":"2 1 0","size":"4 2"},
               {"id":2,"image":"models/e.json","origin":"3 1.5 0","size":"2 1","visible":{"user":"x","value":true}},
               {"id":3,"image":"models/e.json","origin":"1 0.5 0","size":"2 1","visible":false},
               {"id":4,"image":"models/util/composelayer.json","origin":"0 0 0"},{"id":5,"particle":"nieve.json"}"#,
            vec![("f", fondo), ("e", encima)],
        );
        let mut e = Escena::leer(&b, "scene").unwrap();
        assert_eq!((e.ancho, e.alto, e.tiempos().len()), (4, 2, 1));
        let (r, a) = (0xFFFF_0000, 0xFF00_00FF);
        assert_eq!(e.componer(0, SIN).unwrap(), [r, r, a, r, r, r, r, r]);
    }

    #[test]
    fn mueve_las_hojas_de_fotogramas() {
        let hoja = tex(4, 2, true, &[ROJO, ROJO, AZUL, AZUL, ROJO, ROJO, AZUL, AZUL], &[[0., 0., 2., 2.], [2., 0., 2., 2.]]);
        let b = escena(r#"{"id":1,"image":"models/g.json","origin":"2 1 0","size":"4 2"}"#, vec![("g", hoja)]);
        let mut e = Escena::leer(&b, "gifscene").unwrap();
        assert_eq!(e.tiempos(), [0.05, 0.05]);
        assert_eq!(e.componer(0, SIN).unwrap(), [0xFFFF_0000; 8]);
        assert_eq!(e.componer(1, SIN).unwrap(), [0xFF00_00FF; 8]);
    }

    #[test]
    fn no_se_cae_con_paquetes_rotos() {
        let b = escena(r#"{"id":1,"parent":1,"image":"models/g.json","origin":"2 1 0","size":"4 2"}"#, vec![("g", tex(4, 2, true, &[ROJO; 8], &[[0., 0., 9e9, 2.]]))]);
        for n in 0..b.len() {
            if let Some(mut e) = Escena::leer(&b[..n], "scene") {
                let _ = e.componer(0, SIN);
            }
            let mut c = b.clone();
            c[n] = 0xFF;
            if let Some(mut e) = Escena::leer(&c, "scene").filter(|e| e.ancho * e.alto < 4096) {
                let _ = e.componer(0, SIN);
            }
        }
        assert!(Escena::leer(b"", "scene").is_none());
    }

    #[test]
    fn comprime_un_canal() {
        let px: Vec<u8> = (0..8 * 4).map(|i| if i % 8 < 4 { 200 } else { (i * 5) as u8 }).collect();
        let b = comprimir(&px, 8, 4);
        assert_eq!((b.len(), &b[..8]), (16, &[200, 200, 0, 0, 0, 0, 0, 0][..]));
        let p = bloques(4, &[&b[8..], &[0; 8]].concat(), 4, 4).unwrap();
        for i in 0..16 {
            assert!(p[i * 4 + 3].abs_diff(px[i / 4 * 8 + 4 + i % 4]) <= 10, "{i}");
        }
    }

    #[test]
    fn abre_bloques_dxt() {
        let color = [0x00, 0xF8, 0x1F, 0x00, 0x54, 0x55, 0x55, 0x55];
        let p = bloques(7, &color, 4, 4).unwrap();
        assert_eq!((&p[..4], &p[4..8]), (&[255, 0, 0, 255][..], &[0, 0, 255, 255][..]));
        let alfa = [200, 100, 0b001_000, 0, 0, 0, 0, 0];
        let p = bloques(4, &[&alfa[..], &color[..]].concat(), 4, 4).unwrap();
        assert_eq!((p[3], p[7], p[11]), (200, 100, 200));
        assert!(bloques(7, &color, 8, 4).is_none());
    }
}
