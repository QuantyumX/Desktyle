//! Reads what a scene has to draw, in order: images, effects and particles.

use super::escena::{capa, familia, json, medidas, numeros, sitio, valor, Capa, Paquete, Sitio};
use super::espacio::{matriz, Camara, Luces, Modelo, Mundo};
use super::particulas::{Ajuste, Grupo, Lugar};
use super::sombreador::{self, Combos};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct Archivos<'a> {
    pub paquete: Paquete<'a>,
    comunes: Option<PathBuf>,
    propiedades: BTreeMap<String, Vec<f32>>,
}

impl<'a> Archivos<'a> {
    pub fn abrir(b: &'a [u8], ruta: &Path) -> Option<Archivos<'a>> {
        let cerca = |p: &Path| [p.join("assets"), p.join("common/wallpaper_engine/assets")];
        let comunes = ruta.ancestors().skip(1).flat_map(cerca).find(|p| p.join("shaders").is_dir());
        let proyecto = ruta.parent().and_then(|d| json(&std::fs::read(d.join("project.json")).ok()?));
        let suyas = proyecto.as_ref().and_then(|p| p.get("general")?.get("properties")?.as_object());
        let propiedades = suyas.into_iter().flatten().map(|(k, v)| (k.to_lowercase(), sombreador::numeros(v))).filter(|p| !p.1.is_empty()).collect();
        Some(Archivos { paquete: Paquete::leer(b)?, comunes, propiedades })
    }

    pub fn hay_comunes(&self) -> bool {
        self.comunes.is_some()
    }

    pub fn leer(&self, nombre: &str) -> Option<Cow<'a, [u8]>> {
        if let Some(b) = self.paquete.archivo(nombre) {
            return Some(Cow::Borrowed(b));
        }
        let suelto = Path::new(nombre);
        if !suelto.components().all(|c| matches!(c, std::path::Component::Normal(_))) || nombre.contains(':') {
            return None;
        }
        let comunes = self.comunes.as_ref()?;
        if let Ok(b) = std::fs::read(comunes.join(suelto)) {
            return Some(Cow::Owned(b));
        }
        let efectos = std::fs::read_dir(comunes.join("effects")).ok()?;
        efectos.flatten().find_map(|e| std::fs::read(e.path().join(suelto)).ok()).map(Cow::Owned)
    }

    pub fn texto(&self, nombre: &str) -> Option<String> {
        self.leer(nombre).map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    pub fn json(&self, nombre: &str) -> Option<Value> {
        json(&self.leer(nombre)?)
    }

    fn material(&self, nombre: &str) -> Option<Value> {
        let mut v = self.json(nombre)?;
        for p in v.get_mut("passes").and_then(|p| p.as_array_mut()).into_iter().flatten().filter(|p| p.is_object()) {
            let pide = p.get("usershadervalues").and_then(|u| u.as_object()).cloned().unwrap_or_default();
            if !p.get("constantshadervalues").is_some_and(|c| c.is_object()) {
                p["constantshadervalues"] = Value::Object(Default::default());
            }
            for (k, cual) in pide {
                if let (Some(n), Some(cual)) = (self.propiedades.get(&k.to_lowercase()), cual.as_str()) {
                    p["constantshadervalues"][cual] = n.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" ").into();
                }
            }
        }
        Some(v)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pase {
    pub sombreador: String,
    pub combos: Combos,
    pub ajustes: BTreeMap<String, Vec<f32>>,
    pub texturas: BTreeMap<usize, String>,
    pub enlaces: BTreeMap<usize, String>,
    pub destino: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Orden {
    Dibujar(Box<Pase>),
    Copiar { de: String, a: String },
    Cambiar { de: String, a: String },
}

pub const ANTES: &str = "previous";
pub const ESCENA: &str = "_rt_FullFrameBuffer";
pub const REFLEJO: &str = "_rt_Reflection";

pub fn ajena(nombre: &str) -> Option<i64> {
    nombre.strip_prefix("_rt_imageLayerComposite_")?.split('_').next()?.parse().ok()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hueco {
    pub nombre: String,
    pub tam: Tam,
    pub formato: String,
    pub repite: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tam {
    Entre(f32),
    Hasta(f32),
    Fijo(u32, u32),
}

impl Tam {
    pub fn de(self, (w, h): (u32, u32)) -> (u32, u32) {
        let entre = |k: f32| (((w as f32 / k) as u32).max(1), ((h as f32 / k) as u32).max(1));
        match self {
            Tam::Entre(k) => entre(k),
            Tam::Hasta(n) => entre((w.max(h) as f32 / n).max(1.)),
            Tam::Fijo(w, h) => (w, h),
        }
    }
}

#[derive(Debug, Default)]
pub struct Efecto {
    pub lienzos: Vec<Hueco>,
    pub ordenes: Vec<Orden>,
}

pub struct Imagen<'a> {
    pub capa: Capa<'a>,
    pub copia: bool,
    pub entera: bool,
    pub propio: Option<Pase>,
    pub efectos: Vec<Efecto>,
    pub id: i64,
    pub oculta: bool,
    pub mezcla: i32,
}

impl Imagen<'_> {
    pub fn usa(&self) -> impl Iterator<Item = i64> + '_ {
        let suyos = self.efectos.iter().flat_map(|e| &e.ordenes).filter_map(|o| if let Orden::Dibujar(p) = o { Some(&**p) } else { None });
        suyos.chain(&self.propio).flat_map(|p| p.enlaces.values()).filter_map(|n| ajena(n))
    }
}

pub enum Objeto<'a> {
    Imagen(Box<Imagen<'a>>),
    Particulas(Rc<Grupo>, Lugar, Ajuste),
    Modelo(Modelo),
    Brillo { textura: String, en: [f32; 3], medida: f32, con_la_camara: bool },
}

pub struct Plano<'a> {
    pub ancho: usize,
    pub alto: usize,
    pub fondo: [f32; 3],
    pub objetos: Vec<Objeto<'a>>,
    pub resplandor: Option<(f32, f32)>,
    pub sonidos: Vec<(String, f32)>,
    pub mundo: Option<Mundo>,
}

impl Pase {
    pub fn poner(&mut self, v: &Value, a: &Archivos) {
        if let Some(s) = v.get("shader").and_then(|s| s.as_str()) {
            self.sombreador = s.to_string();
        }
        for (k, n) in v.get("combos").and_then(|c| c.as_object()).into_iter().flatten() {
            self.combos.insert(k.to_uppercase(), sombreador::numeros(n).first().copied().unwrap_or(0.) as i32);
        }
        for (k, n) in v.get("constantshadervalues").and_then(|c| c.as_object()).into_iter().flatten() {
            self.ajustes.insert(k.clone(), sombreador::numeros(n));
        }
        for (k, n) in v.get("usershadervalues").and_then(|c| c.as_object()).into_iter().flatten() {
            if let (Some(n), Some(cual)) = (a.propiedades.get(&k.to_lowercase()), n.as_str()) {
                self.ajustes.insert(cual.to_string(), n.clone());
            }
        }
        for (i, t) in v.get("textures").and_then(|t| t.as_array()).into_iter().flatten().enumerate().take(sombreador::MAX_TEXTURAS) {
            let Some(t) = t.as_str().filter(|t| !t.is_empty()) else { continue };
            if ajena(t).is_some() || t == ESCENA || t == REFLEJO {
                self.enlaces.insert(i, t.to_string());
            } else if !t.starts_with("_rt_") {
                self.texturas.insert(i, t.to_string());
            }
        }
    }
}

fn efecto(a: &Archivos, e: &Value) -> Option<Efecto> {
    if !valor(e, "visible").and_then(|v| v.as_bool()).unwrap_or(true) {
        return None;
    }
    let plano = a.json(e.get("file")?.as_str()?)?;
    let texto = |v: &Value, k: &str| v.get(k).and_then(|t| t.as_str()).map(|t| t.to_string());
    let mut sale = Efecto::default();
    let cambios = || e.get("passes").and_then(|p| p.as_array()).into_iter().flatten();
    let mut todo = Pase::default();
    cambios().for_each(|c| todo.poner(c, a));
    let toca = |v: &Value| {
        let pide = v.get("conditions").and_then(|c| c.as_array()).into_iter().flatten().filter_map(|c| c.as_object()).flatten();
        pide.into_iter().all(|(k, n)| todo.combos.get(&k.to_uppercase()).copied().unwrap_or(0) as i64 == n.as_i64().unwrap_or(0))
    };
    for f in plano.get("fbos").and_then(|f| f.as_array()).into_iter().flatten().filter(|f| toca(f)) {
        let n = |k: &str| f.get(k).and_then(|n| n.as_f64()).filter(|n| *n >= 1.).map(|n| n.min(4096.));
        let tam = match (n("width"), n("height"), n("fit")) {
            (Some(w), Some(h), _) => Tam::Fijo(w as u32, h as u32),
            (_, _, Some(n)) => Tam::Hasta(n as f32),
            _ => Tam::Entre(numeros(f, "scale", [1.])[0].clamp(0.25, 64.)),
        };
        sale.lienzos.push(Hueco { nombre: texto(f, "name")?, tam, formato: texto(f, "format").unwrap_or_default(), repite: texto(f, "uvs").as_deref() == Some("repeat") });
    }
    let mut cambios = cambios();
    for p in plano.get("passes")?.as_array()? {
        if let Some(orden) = texto(p, "command") {
            let (de, a) = (texto(p, "source")?, texto(p, "target")?);
            sale.ordenes.push(match orden.as_str() {
                "copy" => Orden::Copiar { de, a },
                "swap" => Orden::Cambiar { de, a },
                _ => return None,
            });
            continue;
        }
        let cambio = cambios.next();
        if !toca(p) {
            continue;
        }
        let material = a.json(p.get("material")?.as_str()?)?;
        let mut pase = Pase::default();
        pase.poner(material.get("passes")?.get(0)?, a);
        if let Some(c) = cambio {
            pase.poner(c, a);
        }
        for b in p.get("bind").and_then(|b| b.as_array()).into_iter().flatten().filter(|b| toca(b)) {
            let i = b.get("index")?.as_u64()? as usize;
            if i < sombreador::MAX_TEXTURAS {
                pase.texturas.remove(&i);
                pase.enlaces.insert(i, texto(b, "name")?);
            }
        }
        if !pase.enlaces.contains_key(&0) {
            pase.texturas.remove(&0);
            pase.enlaces.insert(0, ANTES.into());
        }
        pase.destino = texto(p, "target");
        sale.ordenes.push(Orden::Dibujar(Box::new(pase)));
    }
    Some(sale)
}

impl<'a> Plano<'a> {
    pub fn leer(a: &Archivos<'a>, nombre: &str) -> Option<Plano<'a>> {
        let e = a.paquete.escena(nombre)?;
        let g = e.get("general")?;
        let vista = g.get("orthogonalprojection").filter(|v| !v.is_null());
        let objetos = e.get("objects")?.as_array()?;
        let familia = familia(objetos);
        let (mut lista, mut sonidos) = (vec![], vec![]);
        for o in objetos {
            if let Some(s) = o.get("sound").and_then(|s| s.get(0)).and_then(|s| s.as_str()) {
                if sitio(o, &familia).is_some() && !valor(o, "startsilent").and_then(|v| v.as_bool()).unwrap_or(false) {
                    sonidos.push((s.to_string(), numeros(o, "volume", [1.])[0].clamp(0., 1.)));
                }
                continue;
            }
            if let Some(grupo) = o.get("particle").and_then(|p| p.as_str()) {
                let Some(Sitio { en, escala, giro }) = sitio(o, &familia) else { continue };
                let z = if vista.is_none() { matriz(o, &familia).map_or(0., |m| m[11]) } else { 0. };
                if let Some(g) = Grupo::leer(grupo, &|n| a.material(n)) {
                    lista.push(Objeto::Particulas(g, Lugar::nuevo([en[0], en[1], z], giro, escala), Ajuste::leer(o)));
                }
                continue;
            }
            if let Some(archivo) = o.get("model").and_then(|m| m.as_str()) {
                let si = |k: &str| valor(o, k).and_then(|v| v.as_bool()).unwrap_or(false);
                lista.extend(matriz(o, &familia).map(|matriz| Objeto::Modelo(Modelo { archivo: archivo.into(), piel: numeros(o, "skin", [0.])[0].max(0.) as usize, matriz, refleja: si("reflected") })));
                continue;
            }
            if let (Some(s), true) = (o.get("sprite").and_then(|s| s.as_str()), vista.is_none()) {
                let textura = a.json(s).and_then(|m| Some(m.get("passes")?.get(0)?.get("textures")?.get(0)?.as_str()?.to_string()));
                if let (Some(textura), Some(m)) = (textura, matriz(o, &familia)) {
                    lista.push(Objeto::Brillo { textura, en: [m[3], m[7], m[11]], medida: numeros(o, "scale", [1.; 3])[0], con_la_camara: valor(o, "camerarelative").and_then(|v| v.as_bool()).unwrap_or(false) });
                }
                continue;
            }
            lista.extend(imagen(a, o, &familia, false).filter(|i| vista.is_some() || i.entera).map(|i| Objeto::Imagen(Box::new(i))));
        }
        let mut vistas: Vec<i64> = lista.iter().filter_map(|o| if let Objeto::Imagen(i) = o { Some(i.id) } else { None }).collect();
        let mut faltan: Vec<i64> = lista.iter().flat_map(|o| if let Objeto::Imagen(i) = o { i.usa().collect() } else { vec![] }).collect();
        while let Some(id) = faltan.pop() {
            if vistas.contains(&id) {
                continue;
            }
            vistas.push(id);
            if let Some(i) = familia.get(&id).and_then(|o| imagen(a, o, &familia, true)) {
                faltan.extend(i.usa());
                lista.insert(0, Objeto::Imagen(Box::new(i)));
            }
        }
        let (ancho, alto) = vista.map_or(Some((1920, 1080)), |vista| medidas(vista, lista.iter().filter_map(|o| if let Objeto::Imagen(i) = o { Some(i.capa.medida) } else { None })))?;
        for o in &mut lista {
            if let Objeto::Imagen(i) = o {
                i.capa.centro.1 = alto as f32 - i.capa.centro.1;
            }
        }
        let resplandor = valor(g, "bloom").and_then(|b| b.as_bool()).unwrap_or(false).then(|| (numeros(g, "bloomstrength", [2.])[0].clamp(0., 10.), numeros(g, "bloomthreshold", [0.65])[0].clamp(0., 1.)));
        let mundo = match vista {
            None => Some(Camara::leer(&e, &|n| a.json(n))),
            Some(_) => lista.iter().any(|o| matches!(o, Objeto::Modelo(_))).then(|| Camara::plana(ancho as f32, alto as f32)),
        };
        let mundo = mundo.map(|camara| Mundo { camara, luces: Luces::leer(&e, &familia) });
        let mut p = Plano { ancho, alto, fondo: numeros(g, "clearcolor", [0.; 3]), objetos: lista, resplandor, sonidos, mundo };
        p.medir(ancho, alto);
        Some(p)
    }

    pub fn sin_medida(&self) -> bool {
        self.en_3d() || self.objetos.iter().all(|o| matches!(o, Objeto::Imagen(i) if i.entera))
    }

    pub fn en_3d(&self) -> bool {
        self.mundo.as_ref().is_some_and(|m| !m.camara.es_plana())
    }

    pub fn medir(&mut self, ancho: usize, alto: usize) {
        (self.ancho, self.alto) = (ancho, alto);
        for o in &mut self.objetos {
            if let Objeto::Imagen(i) = o {
                if i.entera {
                    (i.capa.centro, i.capa.medida) = ((ancho as f32 / 2., alto as f32 / 2.), (ancho as f32, alto as f32));
                }
            }
        }
    }

    pub fn tiene_efectos(&self) -> bool {
        self.objetos.iter().any(|o| match o {
            Objeto::Imagen(i) => !i.efectos.is_empty() || i.propio.is_some() || i.mezcla != 0,
            _ => true,
        }) || self.resplandor.is_some()
    }
}

fn imagen<'a>(a: &Archivos<'a>, o: &Value, familia: &std::collections::HashMap<i64, &Value>, oculta: bool) -> Option<Imagen<'a>> {
    let modelo = o.get("image").and_then(|i| i.as_str())?;
    let efectos: Vec<Efecto> = o.get("effects").and_then(|e| e.as_array()).into_iter().flatten().filter_map(|e| efecto(a, e)).collect();
    let entera = modelo.ends_with("util/fullscreenlayer.json") || modelo.ends_with("util/projectlayer.json");
    let suya = a.json(modelo).filter(|_| !entera).filter(|m| m.get("fullscreen").and_then(|f| f.as_bool()).unwrap_or(false));
    if let Some(m) = suya {
        let mut capa = hueco(o, familia, true)?;
        capa.pase = a.json(m.get("material")?.as_str()?)?.get("passes")?.get(0)?.clone();
        let mut propio = Pase::default();
        propio.poner(&capa.pase, a);
        return Some(Imagen { capa, copia: false, entera: true, propio: Some(propio), efectos, id: o.get("id").and_then(|i| i.as_i64()).unwrap_or(-1), oculta, mezcla: 0 });
    }
    let copia = entera || modelo.contains("util/composelayer");
    if copia && efectos.is_empty() && !oculta {
        return None;
    }
    let mut suelto = Value::Null;
    if oculta {
        suelto = o.clone();
        let m = suelto.as_object_mut()?;
        m.remove("visible");
        m.remove("parent");
    }
    let o = if oculta { &suelto } else { o };
    let capa = if copia { hueco(o, familia, entera) } else { capa(&a.paquete, o, familia) }?;
    let mut propio = Pase::default();
    propio.poner(&capa.pase, a);
    let normal = propio.sombreador.is_empty() || propio.sombreador.starts_with("genericimage");
    let id = o.get("id").and_then(|i| i.as_i64()).unwrap_or(-1);
    let mezcla = numeros(o, "colorBlendMode", [0.])[0] as i32;
    Some(Imagen { capa, copia, entera, propio: (!normal).then_some(propio), efectos, id, oculta, mezcla })
}

fn hueco<'a>(o: &Value, familia: &std::collections::HashMap<i64, &Value>, entera: bool) -> Option<Capa<'a>> {
    let s = sitio(o, familia)?;
    let [w, h] = if entera { [0.; 2] } else { numeros(o, "size", [0.; 2]) };
    let alfa = numeros(o, "alpha", [1.])[0].clamp(0., 1.);
    Some(Capa::vacia((s.en[0], s.en[1]), (w * s.escala[0], h * s.escala[1]), s.giro, alfa))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn paquete(archivos: &[(&str, &str)]) -> Vec<u8> {
        let texto = |n: &str| [&(n.len() as u32).to_le_bytes(), n.as_bytes()].concat();
        let mut b = texto("PKGV0016");
        b.extend((archivos.len() as u32).to_le_bytes());
        let mut desde = 0u32;
        for (n, d) in archivos {
            b.extend(texto(n));
            b.extend(desde.to_le_bytes());
            b.extend((d.len() as u32).to_le_bytes());
            desde += d.len() as u32;
        }
        archivos.iter().for_each(|a| b.extend(a.1.as_bytes()));
        b
    }

    const ESCENA: &str = r#"{"general":{"clearcolor":"0 0 1","bloom":true,"bloomthreshold":null,"orthogonalprojection":{"width":40,"height":20}},"objects":[
        {"id":1,"image":"models/util/fullscreenlayer.json","effects":[
            {"file":"e.json","passes":[{"textures":[null,"m","_rt_x"],"combos":{"modo":3}},{"constantshadervalues":{"rate":{"user":"u","value":"0.5 1"}}}]},
            {"file":"e.json","visible":false},{"file":"nohay.json"}]},
        {"id":2,"image":"models/util/composelayer.json","size":"9 9"},
        {"id":3,"particle":"p.json","origin":"1 2 3","visible":{"value":true}},
        {"id":6,"sound":["a.mp3"],"volume":0.5},{"id":4,"particle":"p.json","parent":5},{"id":5,"visible":false}]}"#;

    #[test]
    fn lee_los_efectos_en_orden() {
        let b = paquete(&[
            ("scene.json", ESCENA),
            ("e.json", r#"{"fbos":[{"name":"L","scale":2}],"passes":[{"material":"a.json","target":"L","bind":[{"name":"previous","index":0}]},{"command":"copy","source":"L","target":"M"},{"material":"a.json"}]}"#),
            ("a.json", r#"{"passes":[{"shader":"effects/a","textures":["x",null,"y"],"constantshadervalues":{"rate":1}}]}"#),
            ("p.json", r#"{"material":"a.json"}"#),
        ]);
        let a = Archivos::abrir(&b, Path::new("/no/hay/scene.pkg")).unwrap();
        assert!(a.leer("../../etc/passwd").is_none() && !a.hay_comunes());
        let p = Plano::leer(&a, "scene").unwrap();
        assert!(p.tiene_efectos());
        assert_eq!((p.resplandor, &p.sonidos[..]), (Some((2., 0.65)), &[("a.mp3".to_string(), 0.5)][..]));
        let [Objeto::Imagen(i), Objeto::Particulas(..)] = &p.objetos[..] else { panic!("{}", p.objetos.len()) };
        assert_eq!((i.copia, i.capa.medida, i.capa.centro, i.efectos.len()), (true, (40., 20.), (20., 10.), 1));
        let [Orden::Dibujar(uno), Orden::Copiar { de, a }, Orden::Dibujar(dos)] = &i.efectos[0].ordenes[..] else { panic!() };
        assert_eq!((de.as_str(), a.as_str(), uno.destino.as_deref(), &dos.destino), ("L", "M", Some("L"), &None));
        assert_eq!((uno.combos["MODO"], &uno.texturas[&1], uno.texturas[&2].as_str(), uno.texturas.get(&0)), (3, &"m".to_string(), "y", None));
        assert_eq!((dos.ajustes["rate"].as_slice(), dos.enlaces[&0].as_str()), (&[0.5, 1.][..], ANTES));
    }

    #[test]
    fn lienzos_condiciones_y_capas_que_usan_otras() {
        let escena = r#"{"general":{"orthogonalprojection":{"width":40,"height":20}},"objects":[
            {"id":7,"image":"models/util/solidlayer.json","size":"8 8","colorBlendMode":2,"effects":[{"file":"e.json","passes":[{"combos":{"luz":1}},{"textures":[null,"_rt_imageLayerComposite_9_a"]}]}]},
            {"id":9,"image":"models/util/solidlayer.json","size":"4 4","visible":false}]}"#;
        let b = paquete(&[
            ("scene.json", escena),
            ("e.json", r#"{//"preview":"x",
                "fbos":[{"name":"A","fit":4,"format":"r16f"},{"name":"B","width":3,"height":2,"uvs":"repeat"},{"name":"C","conditions":[{"SOMBRA":1}]},],
                "passes":[{"material":"a.json","target":"A","conditions":[{"LUZ":1}]},{"material":"a.json"},{"material":"a.json","conditions":[{"LUZ":0}]},{"command":"swap","source":"A","target":"B"}]}"#),
            ("a.json", r#"{"passes":[{"shader":"effects/a"}]}"#),
        ]);
        let a = Archivos::abrir(&b, Path::new("/no/hay/scene.pkg")).unwrap();
        let p = Plano::leer(&a, "scene").unwrap();
        let [Objeto::Imagen(oculta), Objeto::Imagen(i)] = &p.objetos[..] else { panic!("{}", p.objetos.len()) };
        assert_eq!((oculta.id, oculta.oculta, i.id, i.oculta, i.mezcla, i.usa().collect::<Vec<_>>()), (9, true, 7, false, 2, vec![9]));
        let e = &i.efectos[0];
        assert_eq!(e.lienzos.iter().map(|l| (l.nombre.as_str(), l.tam.de((16, 8)), l.repite)).collect::<Vec<_>>(), [("A", (4, 2), false), ("B", (3, 2), true)]);
        assert!(matches!(&e.ordenes[..], [Orden::Dibujar(_), Orden::Dibujar(_), Orden::Cambiar { .. }]), "{:?}", e.ordenes);
    }

    #[test]
    fn no_se_cae_con_escenas_rotas() {
        for n in 0..ESCENA.len() {
            let mut t = ESCENA.to_string();
            t.replace_range(n..n + 1, "7");
            let b = paquete(&[("scene.json", &t), ("p.json", "{}"), ("e.json", r#"{"passes":[{}]}"#)]);
            let _ = Plano::leer(&Archivos::abrir(&b, Path::new("x")).unwrap(), "scene");
        }
    }
}
