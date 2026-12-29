//! Particle simulation: snow, rain, embers, fog.

use super::escena::{numeros, valor};
use super::espacio::Vista;
use serde_json::Value;
use std::f32::consts::TAU;
use std::rc::Rc;

pub type V3 = [f32; 3];

const TOPE: usize = 4000;
const TOPE_FOCOS: usize = 64;

fn suma(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn por(a: V3, n: f32) -> V3 {
    a.map(|v| v * n)
}

fn cada(a: V3, b: V3) -> V3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

fn largo(a: V3) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn entre(a: f32, b: f32, n: f32) -> f32 {
    a + (b - a) * n
}

fn entre3(a: V3, b: V3, n: f32) -> V3 {
    [entre(a[0], b[0], n), entre(a[1], b[1], n), entre(a[2], b[2], n)]
}

struct Azar(u32);

impl Azar {
    fn uno(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.
    }

    fn signo(&mut self) -> f32 {
        self.uno() * 2. - 1.
    }

    fn tres(&mut self) -> V3 {
        [self.uno(), self.uno(), self.uno()]
    }
}

fn ruido(x: f32, y: f32, z: f32) -> f32 {
    let punto = |x: i32, y: i32, z: i32| {
        let mut n = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ (z as u32).wrapping_mul(0xCB1A_B31F);
        n = (n ^ n >> 13).wrapping_mul(0x5BD1_E995);
        ((n ^ n >> 15) & 0xFFFF) as f32 / 32767.5 - 1.
    };
    let parte = |v: f32| {
        let f = v - v.floor();
        (v.floor() as i32, f * f * (3. - 2. * f))
    };
    let ((x, fx), (y, fy), (z, fz)) = (parte(x), parte(y), parte(z));
    let fila = |y: i32, z: i32| entre(punto(x, y, z), punto(x.wrapping_add(1), y, z), fx);
    let cara = |z: i32| entre(fila(y, z), fila(y.wrapping_add(1), z), fy);
    entre(cara(z), cara(z.wrapping_add(1)), fz)
}

fn remolino(x: f32, y: f32, z: f32) -> V3 {
    const P: f32 = 0.05;
    let v = [ruido(x, y + P, z) - ruido(x, y - P, z), ruido(x - P, y, z) - ruido(x + P, y, z), ruido(x + 31.7, y, z) * P];
    por(v, 1. / largo(v).max(1e-4))
}

struct Emisor {
    caja: bool,
    origen: V3,
    cerca: V3,
    lejos: V3,
    hacia: V3,
    signo: V3,
    ritmo: f32,
    golpe: f32,
    veloz: (f32, f32),
    dura: f32,
    sonido: Option<Sonido>,
}

struct Sonido {
    desde: usize,
    hasta: usize,
    limites: [f32; 2],
    exponente: f32,
}

type Tramo = (f32, f32, f32);

enum Inicial {
    Vida(Tramo),
    Medida(Tramo),
    Alfa(Tramo),
    Velocidad((V3, V3)),
    Color(V3, V3),
    Giro((V3, V3)),
    VueltaPorSegundo((V3, V3)),
    Soplo { veloz: (f32, f32), escala: f32, tiempo: f32, desvio: f32, fase: (f32, f32), hacia: V3 },
    Tono { desde: V3, hasta: V3, pasos: f32 },
    Colores(Vec<V3>),
    Descolocar { cuanto: f32, escala: f32, tiempo: f32 },
    Fila { puntos: [usize; 2], cuantas: f32, vuelve: bool, arco: f32 },
    Corro { punto: usize, cuantas: f32, eje: V3 },
}

struct Cambio {
    desde: f32,
    hasta: f32,
    a: V3,
    b: V3,
}

struct Vaiven {
    frecuencia: (f32, f32),
    escala: (f32, f32),
    fase: (f32, f32),
    mascara: V3,
}

enum Operador {
    Mover { gravedad: V3, freno: f32 },
    Girar { fuerza: V3, freno: f32 },
    Asomar(f32, f32),
    Medida(Cambio),
    Alfa(Cambio),
    Color(Cambio),
    VaivenAlfa(Vaiven),
    VaivenMedida(Vaiven),
    VaivenSitio(Vaiven),
    Aire { veloz: (f32, f32), escala: f32, tiempo: f32, fase: (f32, f32), mascara: V3 },
    Atraer { punto: usize, origen: V3, fuerza: f32, alcance: f32 },
    Remolino { punto: usize, origen: V3, eje: V3, veloz: (f32, f32), lejos: (f32, f32) },
    Frenar { punto: usize, cuanto: (f32, f32), lejos: (f32, f32) },
    Limitar(f32),
}

#[derive(Clone, Copy, PartialEq)]
enum Forma {
    Cuadro,
    Estela(f32, f32, f32),
    Cinta(f32),
    Soga,
}

#[derive(Clone, Copy, PartialEq)]
enum Cuadros {
    Seguidos,
    UnoAlAzar,
}

#[derive(Clone, Copy, PartialEq)]
enum Cuando {
    Siempre,
    AlNacer,
    AlMorir,
    Mientras,
}

struct Hijo {
    grupo: Rc<Grupo>,
    cuando: Cuando,
    origen: V3,
    escala: V3,
    probable: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mezcla {
    Normal,
    Suma,
}

pub struct Grupo {
    pub textura: String,
    pub mezcla: Mezcla,
    pub brillo: f32,
    entre: Option<[V3; 2]>,
    pub deforma: Option<(String, f32)>,
    emisores: Vec<Emisor>,
    iniciales: Vec<Inicial>,
    operadores: Vec<Operador>,
    forma: Forma,
    cuadros: Cuadros,
    vueltas: f32,
    tope: usize,
    previo: f32,
    fundir: bool,
    perspectiva: bool,
    puntos: Vec<(V3, u32)>,
    hijos: Vec<Hijo>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ajuste {
    alfa: f32,
    cuantas: f32,
    vida: f32,
    ritmo: f32,
    medida: f32,
    velocidad: f32,
    color: Option<V3>,
    puntos: [Option<V3>; 8],
}

impl Ajuste {
    pub fn leer(o: &Value) -> Ajuste {
        let nada = Value::Null;
        let v = o.get("instanceoverride").unwrap_or(&nada);
        let n = |k: &str| numeros(v, k, [1.])[0].clamp(0., 100.);
        let color = |k: &str, d: f32| valor(v, k).map(|_| por(numeros(v, k, [d; 3]), 1. / d));
        Ajuste { alfa: n("alpha"), cuantas: n("count"), vida: n("lifetime"), ritmo: n("rate"), medida: n("size"), velocidad: n("speed"), color: color("colorn", 1.).or_else(|| color("color", 255.)), puntos: std::array::from_fn(|i| valor(v, &format!("controlpoint{i}")).map(|_| numeros(v, &format!("controlpoint{i}"), [0.; 3]))) }
    }
}

fn lista<'v>(v: &'v Value, k: &str) -> impl Iterator<Item = (&'v str, &'v Value)> {
    v.get(k).and_then(|l| l.as_array()).into_iter().flatten().filter_map(|o| Some((o.get("name")?.as_str()?, o)))
}

fn uno(o: &Value, k: &str, si_no: f32) -> f32 {
    numeros(o, k, [si_no])[0]
}

fn par(o: &Value, a: &str, b: &str, si_no: (f32, f32)) -> (f32, f32) {
    (uno(o, a, si_no.0), uno(o, b, si_no.1))
}

fn cambio(o: &Value) -> Cambio {
    Cambio { desde: uno(o, "starttime", 0.), hasta: uno(o, "endtime", 1.), a: numeros(o, "startvalue", [1.; 3]), b: numeros(o, "endvalue", [0.; 3]) }
}

fn vaiven(o: &Value, frecuencia: f32, escala: (f32, f32)) -> Vaiven {
    Vaiven {
        frecuencia: par(o, "frequencymin", "frequencymax", (0., frecuencia)),
        escala: par(o, "scalemin", "scalemax", escala),
        fase: par(o, "phasemin", "phasemax", (0., TAU)),
        mascara: numeros(o, "mask", [1., 1., 0.]),
    }
}

impl Grupo {
    pub fn leer(nombre: &str, abrir: &dyn Fn(&str) -> Option<Value>) -> Option<Rc<Grupo>> {
        Self::leer_hasta(nombre, abrir, 0)
    }

    fn leer_hasta(nombre: &str, abrir: &dyn Fn(&str) -> Option<Value>, hondo: u32) -> Option<Rc<Grupo>> {
        if hondo > 4 {
            return None;
        }
        let g = abrir(nombre)?;
        let material = abrir(g.get("material")?.as_str()?)?;
        let pase = material.get("passes")?.get(0)?;
        let textura = pase.get("textures")?.get(0)?.as_str()?.to_string();
        let ajustes = pase.get("constantshadervalues").and_then(|v| v.as_object());
        let brillo = ajustes.into_iter().flatten().find(|(k, _)| k.ends_with("overbright")).and_then(|(_, v)| v.as_f64()).unwrap_or(1.) as f32;
        let color = |k: &str| pase.get("constantshadervalues").filter(|a| a.get(k).is_some()).map(|a| numeros(a, k, [1.; 3]));
        let opcion = |n: &str| pase.get("combos").and_then(|c| c.as_object()).into_iter().flatten().any(|(k, v)| k.eq_ignore_ascii_case(n) && v.as_i64().unwrap_or(0) != 0);
        let normal = pase.get("textures").and_then(|t| t.get(1)).and_then(|t| t.as_str()).filter(|_| opcion("REFRACT"));
        let cuanto = || pase.get("constantshadervalues").and_then(|v| v.as_object()).into_iter().flatten().find(|(k, _)| k.replace('_', "").ends_with("refractamount")).and_then(|(_, v)| v.as_f64()).unwrap_or(0.05) as f32;
        let deforma = normal.map(|n| (n.to_string(), cuanto()));
        let punto = |o: &Value, k: &str, si_no: f32| uno(o, k, si_no).clamp(0., 7.) as usize;
        let emisores = lista(&g, "emitter")
            .filter_map(|(n, o)| {
                let caja = n == "boxrandom";
                if !caja && n != "sphererandom" {
                    return None;
                }
                let suena = uno(o, "audioprocessingmode", 0.) > 0.;
                Some(Emisor {
                    caja,
                    origen: numeros(o, "origin", [0.; 3]),
                    cerca: numeros(o, "distancemin", [0.; 3]),
                    lejos: numeros(o, "distancemax", if caja { [256., 256., 0.] } else { [256.; 3] }),
                    hacia: numeros(o, "directions", [1., 1., 0.]),
                    signo: numeros(o, "sign", [0.; 3]),
                    ritmo: uno(o, "rate", 5.).clamp(0., 10_000.),
                    golpe: uno(o, "instantaneous", 0.).clamp(0., TOPE as f32),
                    veloz: par(o, "speedmin", "speedmax", (0., 0.)),
                    dura: uno(o, "duration", 0.),
                    sonido: suena.then(|| Sonido {
                        desde: uno(o, "audioprocessingfrequencystart", 0.).clamp(0., 15.) as usize,
                        hasta: uno(o, "audioprocessingfrequencyend", 15.).clamp(0., 15.) as usize,
                        limites: numeros(o, "audioprocessingbounds", [0.8, 1.]),
                        exponente: uno(o, "audioprocessingexponent", 1.),
                    }),
                })
            })
            .collect();
        let iniciales = lista(&g, "initializer")
            .filter_map(|(n, o)| {
                let tres = |a: V3, b: V3| (numeros(o, "min", a), numeros(o, "max", b));
                let azar = |a: f32, b: f32| (uno(o, "min", a), uno(o, "max", b), uno(o, "exponent", 1.));
                Some(match n {
                    "lifetimerandom" => Inicial::Vida(azar(0., 1.)),
                    "sizerandom" => Inicial::Medida(azar(0., 20.)),
                    "alpharandom" => Inicial::Alfa(azar(0.05, 1.)),
                    "velocityrandom" => Inicial::Velocidad(tres([-32., -32., 0.], [32., 32., 0.])),
                    "colorrandom" => {
                        let (a, b) = tres([0.; 3], [255.; 3]);
                        Inicial::Color(por(a, 1. / 255.), por(b, 1. / 255.))
                    }
                    "rotationrandom" => Inicial::Giro(tres([0.; 3], [0., 0., TAU])),
                    "angularvelocityrandom" => Inicial::VueltaPorSegundo(tres([0., 0., -5.], [0., 0., 5.])),
                    "turbulentvelocityrandom" => Inicial::Soplo {
                        veloz: par(o, "speedmin", "speedmax", (100., 250.)),
                        escala: uno(o, "scale", 1.),
                        tiempo: uno(o, "timescale", 1.),
                        desvio: uno(o, "offset", 0.),
                        fase: par(o, "phasemin", "phasemax", (0., 0.1)),
                        hacia: numeros(o, "forward", [0., 1., 0.]),
                    },
                    "hsvcolorrandom" => Inicial::Tono {
                        desde: ["huemin", "saturationmin", "valuemin"].map(|k| uno(o, k, if k == "huemin" { 0. } else { 1. })),
                        hasta: ["huemax", "saturationmax", "valuemax"].map(|k| uno(o, k, 1.)),
                        pasos: uno(o, "huesteps", 0.).max(0.).floor(),
                    },
                    "colorlist" => {
                        let l = o.get("colors").and_then(|c| c.as_array())?;
                        let l: Vec<V3> = l.iter().take(256).map(|c| numeros(&serde_json::json!({ "c": c }), "c", [1.; 3])).collect();
                        if l.is_empty() {
                            return None;
                        }
                        Inicial::Colores(l)
                    }
                    "positionoffsetrandom" => Inicial::Descolocar { cuanto: uno(o, "distance", 100.), escala: uno(o, "scale", 1.), tiempo: uno(o, "timescale", 1.) },
                    "mapsequencebetweencontrolpoints" => Inicial::Fila {
                        puntos: [punto(o, "controlpointstart", 0.), punto(o, "controlpointend", 1.)],
                        cuantas: uno(o, "count", 10.).clamp(2., TOPE as f32),
                        vuelve: o.get("limitbehavior").and_then(|l| l.as_str()) == Some("mirror"),
                        arco: if uno(o, "flags", 0.) as u32 & 8 != 0 { uno(o, "arcamount", 0.3) } else { 0. },
                    },
                    "mapsequencearoundcontrolpoint" => Inicial::Corro { punto: punto(o, "controlpoint", 0.), cuantas: uno(o, "count", 10.).clamp(1., TOPE as f32), eje: numeros(o, "axis", [0., 0., 1.]) },
                    _ => return None,
                })
            })
            .collect();
        let operadores = lista(&g, "operator")
            .filter_map(|(n, o)| {
                Some(match n {
                    "movement" => Operador::Mover { gravedad: numeros(o, "gravity", [0.; 3]), freno: uno(o, "drag", 0.) },
                    "angularmovement" => Operador::Girar { fuerza: numeros(o, "force", [0.; 3]), freno: uno(o, "drag", 0.) },
                    "alphafade" => Operador::Asomar(uno(o, "fadeintime", 0.5), uno(o, "fadeouttime", 0.5)),
                    "sizechange" => Operador::Medida(cambio(o)),
                    "alphachange" => Operador::Alfa(cambio(o)),
                    "colorchange" => Operador::Color(cambio(o)),
                    "oscillatealpha" => Operador::VaivenAlfa(vaiven(o, 10., (0., 1.))),
                    "oscillatesize" => Operador::VaivenMedida(vaiven(o, 10., (0.8, 1.2))),
                    "oscillateposition" => Operador::VaivenSitio(vaiven(o, 5., (0., 10.))),
                    "turbulence" => Operador::Aire {
                        veloz: par(o, "speedmin", "speedmax", (500., 1000.)),
                        escala: uno(o, "scale", 0.005),
                        tiempo: uno(o, "timescale", 1.),
                        fase: par(o, "phasemin", "phasemax", (0., 0.)),
                        mascara: numeros(o, "mask", [1., 1., 0.]),
                    },
                    "controlpointattract" => Operador::Atraer {
                        punto: punto(o, "controlpoint", 0.),
                        origen: numeros(o, "origin", [0.; 3]),
                        fuerza: uno(o, "scale", 512.),
                        alcance: uno(o, "threshold", 512.),
                    },
                    "vortex" | "vortex_v2" => Operador::Remolino {
                        punto: punto(o, "controlpoint", 0.),
                        origen: numeros(o, "offset", [0.; 3]),
                        eje: numeros(o, "axis", [0., 0., 1.]),
                        veloz: par(o, "speedinner", "speedouter", (2500., 0.)),
                        lejos: par(o, "distanceinner", "distanceouter", (500., 650.)),
                    },
                    "reducemovementnearcontrolpoint" => Operador::Frenar {
                        punto: punto(o, "controlpoint", 0.),
                        cuanto: par(o, "reductioninner", "reductionouter", (100., 0.)),
                        lejos: par(o, "distanceinner", "distanceouter", (0., 500.)),
                    },
                    "capvelocity" => Operador::Limitar(uno(o, "maxspeed", 1000.).max(0.)),
                    _ => return None,
                })
            })
            .collect();
        let dibujo = lista(&g, "renderer").next();
        let forma = dibujo.map_or(Forma::Cuadro, |(n, o)| match n {
            "spritetrail" => Forma::Estela(uno(o, "length", 0.05), uno(o, "minlength", 0.), uno(o, "maxlength", 10.)),
            "ropetrail" => Forma::Cinta(uno(o, "length", 0.05).clamp(0.02, 5.)),
            "rope" => Forma::Soga,
            _ => Forma::Cuadro,
        });
        let marcas = uno(&g, "flags", 0.) as u32;
        let hijos = lista(&g, "children")
            .filter_map(|(n, o)| {
                Some(Hijo {
                    grupo: Self::leer_hasta(n, abrir, hondo + 1)?,
                    cuando: match o.get("type").and_then(|t| t.as_str()).unwrap_or("static") {
                        "eventspawn" => Cuando::AlNacer,
                        "eventdeath" => Cuando::AlMorir,
                        "eventfollow" => Cuando::Mientras,
                        _ => Cuando::Siempre,
                    },
                    origen: numeros(o, "origin", [0.; 3]),
                    escala: numeros(o, "scale", [1.; 3]).map(|v| if v.abs() < 1e-4 { 1. } else { v }),
                    probable: uno(o, "probability", 1.),
                })
            })
            .collect();
        Some(Rc::new(Grupo {
            textura,
            mezcla: if pase.get("blending").and_then(|b| b.as_str()) == Some("additive") { Mezcla::Suma } else { Mezcla::Normal },
            brillo,
            entre: color("color1").zip(color("color2")).map(|(a, b)| [a, b]),
            deforma,
            emisores,
            iniciales,
            operadores,
            forma,
            cuadros: if g.get("animationmode").and_then(|m| m.as_str()) == Some("randomframe") { Cuadros::UnoAlAzar } else { Cuadros::Seguidos },
            vueltas: uno(&g, "sequencemultiplier", 1.),
            tope: uno(&g, "maxcount", 100.).clamp(0., TOPE as f32) as usize,
            previo: uno(&g, "starttime", 0.).clamp(0., 30.),
            fundir: marcas & 2 == 0,
            perspectiva: marcas & 4 != 0,
            puntos: g.get("controlpoint").and_then(|p| p.as_array()).into_iter().flatten().map(|p| (numeros(p, "offset", [0.; 3]), uno(p, "flags", 0.) as u32)).collect(),
            hijos,
        }))
    }

    fn pintar(&self, color: V3, alfa: f32) -> [f32; 4] {
        let (c, alfa) = match self.entre {
            Some([a, b]) => (std::array::from_fn(|i| a[i] + (b[i] - a[i]) * color[0]), alfa / 2.),
            None => (color, alfa),
        };
        [c[0] * self.brillo, c[1] * self.brillo, c[2] * self.brillo, alfa]
    }

    pub fn deformados(&self) -> Vec<(&str, f32)> {
        let suyo = self.deforma.iter().map(|(n, k)| (n.as_str(), *k));
        suyo.chain(self.hijos.iter().flat_map(|h| h.grupo.deformados())).collect()
    }

    pub fn texturas<'a>(&'a self, v: &mut Vec<&'a str>) {
        v.push(&self.textura);
        self.hijos.iter().for_each(|h| h.grupo.texturas(v));
    }
}

struct Particula {
    sitio: V3,
    velocidad: V3,
    giro: V3,
    vuelta: V3,
    color: V3,
    alfa: f32,
    medida: f32,
    vida: f32,
    edad: f32,
    azar: V3,
    rastro: Vec<V3>,
    orden: (u32, u32),
}

struct Foco {
    sitio: V3,
    edad: f32,
    hasta: f32,
    resto: Vec<f32>,
    orden: (u32, u32),
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertice {
    pub sitio: [f32; 2],
    pub uv: [f32; 4],
    pub color: [f32; 4],
    pub mezcla: f32,
    pub hondo: f32,
}

impl Vertice {
    pub fn en([x, y, hondo]: V3, uv: [f32; 4], color: [f32; 4], mezcla: f32) -> Vertice {
        Vertice { sitio: [x, y], uv, color, mezcla, hondo }
    }
}

#[derive(Clone, Debug)]
pub struct Hoja {
    pub cuadros: Vec<[f32; 4]>,
    pub razon: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Lugar {
    x: [f32; 2],
    y: [f32; 2],
    en: V3,
    z: f32,
}

impl Lugar {
    pub fn nuevo(en: V3, giro: f32, escala: V3) -> Lugar {
        let (s, c) = giro.sin_cos();
        Lugar { x: [c * escala[0], s * escala[0]], y: [-s * escala[1], c * escala[1]], en, z: escala[2] }
    }

    fn dentro(&self, o: V3, e: V3) -> Lugar {
        Lugar { x: self.x.map(|v| v * e[0]), y: self.y.map(|v| v * e[1]), en: self.punto(o), z: self.z * e[2] }
    }

    fn vector(&self, v: V3) -> V3 {
        [self.x[0] * v[0] + self.y[0] * v[1], self.x[1] * v[0] + self.y[1] * v[1], self.z * v[2]]
    }

    fn punto(&self, v: V3) -> V3 {
        suma(self.en, self.vector(v))
    }

    fn deshacer(&self, p: V3) -> V3 {
        let d = self.x[0] * self.y[1] - self.x[1] * self.y[0];
        let (x, y) = (p[0] - self.en[0], p[1] - self.en[1]);
        if d.abs() < 1e-9 { [0.; 3] } else { [(x * self.y[1] - y * self.y[0]) / d, (y * self.x[0] - x * self.x[1]) / d, 0.] }
    }
}

pub struct Ahora<'a> {
    pub paso: f32,
    pub raton: Option<[f32; 2]>,
    pub sonido: &'a [f32; 16],
}

pub struct Nube {
    pub grupo: Rc<Grupo>,
    lugar: Lugar,
    ajuste: Ajuste,
    azar: Azar,
    tiempo: f32,
    particulas: Vec<Particula>,
    focos: Vec<Foco>,
    abiertos: u32,
    pub hijos: Vec<Nube>,
}

impl Nube {
    pub fn nueva(grupo: Rc<Grupo>, lugar: Lugar, ajuste: Ajuste, semilla: u32) -> Nube {
        let mut n = Self::vacia(grupo, lugar, ajuste, semilla);
        n.focos.push(Foco { sitio: [0.; 3], edad: 0., hasta: f32::INFINITY, resto: vec![], orden: (0, 0) });
        n
    }

    fn vacia(grupo: Rc<Grupo>, lugar: Lugar, ajuste: Ajuste, semilla: u32) -> Nube {
        let hijos = grupo.hijos.iter().enumerate().map(|(i, h)| {
            let (g, l, s) = (h.grupo.clone(), lugar.dentro(h.origen, h.escala), semilla.wrapping_mul(31).wrapping_add(i as u32 + 7));
            if h.cuando == Cuando::Siempre { Nube::nueva(g, l, ajuste, s) } else { Nube::vacia(g, l, ajuste, s) }
        });
        Nube { hijos: hijos.collect(), azar: Azar(semilla.wrapping_mul(0x9E37_79B9) | 1), tiempo: 0., particulas: vec![], focos: vec![], abiertos: 0, grupo, lugar, ajuste }
    }

    pub fn calentar(&mut self) {
        let ahora = Ahora { paso: 1. / 20., raton: None, sonido: &[0.; 16] };
        for h in &mut self.hijos {
            h.calentar();
        }
        for _ in 0..(self.grupo.previo * 20.) as u32 {
            self.propia(&ahora);
        }
    }

    pub fn escucha(&self) -> bool {
        self.grupo.emisores.iter().any(|e| e.sonido.is_some()) || self.hijos.iter().any(|h| h.escucha())
    }

    pub fn mover(&mut self, a: &Ahora) {
        self.propia(a);
        self.hijos.iter_mut().for_each(|h| h.mover(a));
    }

    fn propia(&mut self, a: &Ahora) {
        self.tiempo += a.paso;
        self.envejecer(a.paso);
        self.emitir(a);
        self.empujar(a);
    }

    fn envejecer(&mut self, paso: f32) {
        let mut i = 0;
        while i < self.particulas.len() {
            let p = &mut self.particulas[i];
            p.edad += paso;
            if p.edad < p.vida {
                i += 1;
                continue;
            }
            let muerta = self.particulas.swap_remove(i);
            self.avisar(Cuando::AlMorir, muerta.sitio, 0.);
        }
    }

    fn avisar(&mut self, cuando: Cuando, sitio: V3, vida: f32) {
        for (h, n) in self.grupo.hijos.iter().zip(&mut self.hijos) {
            let toca = h.cuando == cuando || (h.cuando == Cuando::Mientras && cuando == Cuando::AlNacer);
            if toca && n.focos.len() < TOPE_FOCOS && self.azar.uno() < h.probable {
                let hasta = if h.cuando == Cuando::Mientras { vida } else { n.grupo.emisores.iter().map(|e| e.dura).fold(0., f32::max) };
                n.abiertos = n.abiertos.wrapping_add(1);
                n.focos.push(Foco { sitio: [sitio[0] / h.escala[0], sitio[1] / h.escala[1], sitio[2] / h.escala[2]], edad: 0., hasta, resto: vec![], orden: (n.abiertos, 0) });
            }
        }
    }

    fn emitir(&mut self, a: &Ahora) {
        let g = self.grupo.clone();
        let tope = ((g.tope as f32 * self.ajuste.cuantas).ceil() as usize).min(TOPE);
        let mut focos = std::mem::take(&mut self.focos);
        for f in &mut focos {
            let primera = f.resto.is_empty();
            if primera {
                f.resto = g.emisores.iter().map(|e| e.golpe).collect();
            }
            for (e, resto) in g.emisores.iter().zip(&mut f.resto) {
                if f.edad <= f.hasta && (e.dura <= 0. || f.edad <= e.dura) {
                    let fuerza = e.sonido.as_ref().map_or(1., |s| s.fuerza(a.sonido));
                    *resto += e.ritmo * self.ajuste.ritmo * fuerza * a.paso;
                }
                while *resto >= 1. {
                    *resto -= 1.;
                    if self.particulas.len() >= tope {
                        *resto = resto.fract();
                        break;
                    }
                    self.nacer(e, f.sitio, f.orden, a);
                    f.orden.1 = f.orden.1.wrapping_add(1);
                }
            }
            f.edad += a.paso;
        }
        focos.retain(|f| f.edad <= f.hasta);
        self.focos = focos;
    }

    fn punto(&self, i: usize, raton: Option<V3>) -> Option<V3> {
        let (d, marcas) = self.grupo.puntos.get(i).copied().unwrap_or(([0.; 3], 0));
        if marcas & 1 != 0 {
            return raton.map(|r| suma(r, d));
        }
        Some(match self.ajuste.puntos[i & 7] {
            Some(p) if marcas & 2 != 0 => self.lugar.deshacer(p),
            Some(p) => p,
            None => d,
        })
    }

    fn puntos(&self, a: &Ahora) -> [Option<V3>; 8] {
        let raton = a.raton.map(|r| self.lugar.deshacer([r[0], r[1], 0.]));
        std::array::from_fn(|i| self.punto(i, raton))
    }

    fn nacer(&mut self, e: &Emisor, foco: V3, orden: (u32, u32), ahora: &Ahora) {
        let puntos = if self.grupo.iniciales.iter().any(|i| matches!(i, Inicial::Fila { .. } | Inicial::Corro { .. })) { self.puntos(ahora) } else { [None; 8] };
        let z = &mut self.azar;
        let mut hacia = [z.signo(), z.signo(), z.signo()];
        let desde = if e.caja {
            [0, 1, 2].map(|i| hacia[i].signum() * entre(e.cerca[i], e.lejos[i], hacia[i].abs()))
        } else {
            while largo(hacia) > 1. || largo(hacia) < 1e-3 {
                hacia = [z.signo(), z.signo(), z.signo()];
            }
            hacia = por(hacia, 1. / largo(hacia));
            por(hacia, entre(e.cerca[0], e.lejos[0], z.uno().sqrt()))
        };
        let lado = |v: V3| [0, 1, 2].map(|i| if e.signo[i] == 0. { v[i] } else { v[i].abs() * e.signo[i].signum() });
        let hacia = lado(cada(hacia, e.hacia));
        let mut p = Particula {
            sitio: suma(suma(foco, e.origen), lado(cada(desde, e.hacia))),
            velocidad: por(hacia, entre(e.veloz.0, e.veloz.1, z.uno())),
            giro: [0.; 3],
            vuelta: [0.; 3],
            color: [1.; 3],
            alfa: 1.,
            medida: 20.,
            vida: 1.,
            edad: 0.,
            azar: z.tres(),
            rastro: vec![],
            orden,
        };
        let azar = |z: &mut Azar, (a, b, x): Tramo| entre(a, b, z.uno().powf(x));
        for i in &self.grupo.iniciales {
            match *i {
                Inicial::Tono { desde, hasta, pasos } => {
                    let n = z.tres();
                    let tono = if pasos > 0. { (n[0] * pasos).floor() / pasos } else { n[0] };
                    p.color = de_tono(entre(desde[0], hasta[0], tono), entre(desde[1], hasta[1], n[1]), entre(desde[2], hasta[2], n[2]));
                }
                Inicial::Colores(ref l) => p.color = l[((z.uno() * l.len() as f32) as usize).min(l.len() - 1)],
                Inicial::Descolocar { cuanto, escala, tiempo } => {
                    let [x, y, _] = por(p.sitio, escala * 0.01);
                    let t = self.tiempo * tiempo;
                    p.sitio = suma(p.sitio, por([ruido(x, y, t), ruido(x + 57.3, y, t), 0.], cuanto));
                }
                Inicial::Fila { puntos: [a, b], cuantas, vuelve, arco } => {
                    let (Some(a), Some(b)) = (puntos[a], puntos[b]) else { continue };
                    let (n, c) = (orden.1, cuantas as u32 - 1);
                    let i = if vuelve { c - (n % (2 * c)).abs_diff(c) } else { n % (c + 1) } as f32 / c as f32;
                    let d = suma(b, por(a, -1.));
                    let alto = arco * (1. - (2. * i - 1.).powi(2));
                    p.sitio = suma(p.sitio, suma(entre3(a, b, i), [-d[1] * alto, d[0] * alto, 0.]));
                }
                Inicial::Corro { punto, cuantas, eje } => {
                    let Some(c) = puntos[punto] else { continue };
                    p.sitio = suma(c, girar(suma(p.sitio, por(c, -1.)), eje, orden.1 as f32 / cuantas * TAU));
                }
                Inicial::Vida(t) => p.vida = azar(z, t),
                Inicial::Medida(t) => p.medida = azar(z, t),
                Inicial::Alfa(t) => p.alfa = azar(z, t),
                Inicial::Color(a, b) => p.color = entre3(a, b, z.uno()),
                Inicial::Velocidad(t) => p.velocidad = suma(p.velocidad, al_azar(z, t)),
                Inicial::Giro(t) => p.giro = suma(p.giro, al_azar(z, t)),
                Inicial::VueltaPorSegundo(t) => p.vuelta = suma(p.vuelta, al_azar(z, t)),
                Inicial::Soplo { veloz, escala, tiempo, desvio, fase, hacia } => {
                    let t = self.tiempo * tiempo + entre(fase.0, fase.1, z.uno()) * 10.;
                    let angulo = desvio + ruido(t, 0.5, 9.1) * escala * std::f32::consts::PI;
                    let (s, c) = angulo.sin_cos();
                    let v = [hacia[0] * c - hacia[1] * s, hacia[0] * s + hacia[1] * c, hacia[2]];
                    p.velocidad = suma(p.velocidad, por(v, entre(veloz.0, veloz.1, z.uno())));
                }
            }
        }
        let a = &self.ajuste;
        p.vida *= a.vida;
        p.velocidad = por(p.velocidad, a.velocidad);
        p.medida *= a.medida * if matches!(self.grupo.forma, Forma::Cinta(_) | Forma::Soga) { 1. } else { 0.5 };
        p.alfa *= a.alfa;
        p.color = a.color.unwrap_or(p.color);
        let (sitio, vida) = (p.sitio, p.vida);
        self.particulas.push(p);
        self.avisar(Cuando::AlNacer, sitio, vida);
    }

    fn empujar(&mut self, a: &Ahora) {
        let (t, dt) = (self.tiempo, a.paso);
        let puntos = self.puntos(a);
        for p in &mut self.particulas {
            for o in &self.grupo.operadores {
                match o {
                    Operador::Mover { gravedad, freno } => {
                        p.velocidad = por(suma(p.velocidad, por(*gravedad, dt * self.ajuste.velocidad)), (-freno * dt).exp());
                        p.sitio = suma(p.sitio, por(p.velocidad, dt));
                    }
                    Operador::Girar { fuerza, freno } => {
                        p.vuelta = por(suma(p.vuelta, por(*fuerza, dt)), (-freno * dt).exp());
                        p.giro = suma(p.giro, por(p.vuelta, dt));
                    }
                    Operador::VaivenSitio(v) => {
                        let (w, fase) = v.onda(p.azar);
                        let s = entre(v.escala.0, v.escala.1, p.azar[2]);
                        let paso = s * ((w * p.edad + fase).cos() - (w * (p.edad - dt) + fase).cos());
                        p.sitio = suma(p.sitio, por(v.mascara, paso));
                    }
                    Operador::Aire { veloz, escala, tiempo, fase, mascara } => {
                        let f = entre(fase.0, fase.1, p.azar[0]);
                        let e = escala * 2.;
                        let v = remolino(p.sitio[0] * e, p.sitio[1] * e, p.sitio[2] * e + t * tiempo * 0.1 + f);
                        p.velocidad = suma(p.velocidad, por(cada(v, *mascara), entre(veloz.0, veloz.1, p.azar[1]) * dt * self.ajuste.velocidad));
                    }
                    Operador::Atraer { punto, origen, fuerza, alcance } => {
                        let Some(c) = puntos[*punto] else { continue };
                        let hacia = suma(suma(c, *origen), por(p.sitio, -1.));
                        let lejos = largo(hacia);
                        if lejos < *alcance && lejos > 1e-3 {
                            p.velocidad = suma(p.velocidad, por(hacia, fuerza * dt / lejos));
                        }
                    }
                    Operador::Remolino { punto, origen, eje, veloz, lejos } => {
                        let Some(c) = puntos[*punto] else { continue };
                        let d = suma(p.sitio, por(suma(c, *origen), -1.));
                        let lado = cruz(*eje, d);
                        let n = largo(lado);
                        if n > 1e-3 {
                            let v = entre(veloz.0, veloz.1, tramo(n, *lejos));
                            p.velocidad = suma(p.velocidad, por(lado, v * dt * self.ajuste.velocidad / n));
                        }
                    }
                    Operador::Frenar { punto, cuanto, lejos } => {
                        let Some(c) = puntos[*punto] else { continue };
                        let n = tramo(largo(suma(p.sitio, por(c, -1.))), *lejos);
                        p.velocidad = por(p.velocidad, (-entre(cuanto.0, cuanto.1, n).max(0.) * dt).exp());
                    }
                    Operador::Limitar(tope) => {
                        let n = largo(p.velocidad);
                        if n > *tope {
                            p.velocidad = por(p.velocidad, tope / n);
                        }
                    }
                    _ => {}
                }
            }
            if matches!(self.grupo.forma, Forma::Cinta(_)) {
                p.rastro.push(p.sitio);
            }
        }
        if let Forma::Cinta(dura) = self.grupo.forma {
            let n = ((dura / dt.max(1e-3)) as usize).clamp(2, 40);
            for p in &mut self.particulas {
                let sobra = p.rastro.len().saturating_sub(n);
                p.rastro.drain(..sobra);
            }
        }
    }

    pub fn vertices(&self, hoja: &Hoja, escena: (f32, f32), vista: Option<&Vista>, v: &mut Vec<Vertice>) {
        let g = &*self.grupo;
        let lejos = escena.1 / 2. / (25f32.to_radians()).tan();
        let ver = |p: V3| {
            if let Some(o) = vista {
                return o.ver(p);
            }
            let k = if g.perspectiva { lejos / (lejos - p[2]).max(1.) } else { 1. };
            [(p[0] / escena.0 * 2. - 1.) * k, (p[1] / escena.1 * 2. - 1.) * k, 0.]
        };
        let mut nudos = vec![];
        for p in &self.particulas {
            let vida = (p.edad / p.vida.max(1e-3)).clamp(0., 1.);
            let (mut alfa, mut medida, mut color) = (p.alfa, p.medida, p.color);
            for o in &g.operadores {
                match o {
                    Operador::Asomar(entra, sale) => {
                        if vida < *entra {
                            alfa *= vida / entra;
                        } else if vida > *sale {
                            alfa *= (1. - vida) / (1. - sale).max(1e-3);
                        }
                    }
                    Operador::Medida(c) => medida *= c.en(vida)[0],
                    Operador::Alfa(c) => alfa *= c.en(vida)[0],
                    Operador::Color(c) => color = cada(color, c.en(vida)),
                    Operador::VaivenAlfa(o) => alfa *= o.valor(p),
                    Operador::VaivenMedida(o) => medida *= o.valor(p),
                    _ => {}
                }
            }
            let centro = self.lugar.punto(p.sitio);
            if g.perspectiva && vista.is_none() {
                alfa *= ((lejos - centro[2]) / (lejos * 0.25)).clamp(0., 1.);
            }
            if g.forma == Forma::Soga {
                nudos.push((p.orden, p.sitio, medida, g.pintar(color, alfa.clamp(0., 1.))));
                continue;
            }
            if alfa <= 0.002 || medida <= 0. {
                continue;
            }
            let (uv, mezcla) = self.cuadro(hoja, vida, p.azar[0]);
            let color = g.pintar(color, alfa.min(1.));
            if let Forma::Cinta(_) = g.forma {
                self.cinta(p, medida, uv, color, &ver, v);
                continue;
            }
            let (derecha, arriba) = self.ejes(p, medida, hoja.razon);
            for (x, y) in [(-0.5, 0.5), (0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)] {
                let d = suma(por(derecha, x), por(arriba, y));
                let punto = vista.map_or_else(|| suma(centro, d), |o| o.de_cara(centro, d[0], d[1]));
                let en = |c: [f32; 4]| [c[0] + c[2] * (x + 0.5), c[1] + c[3] * (0.5 - y)];
                let ([u, w], [u2, w2]) = (en(uv[0]), en(uv[1]));
                v.push(Vertice::en(ver(punto), [u, w, u2, w2], color, mezcla));
            }
        }
        nudos.sort_unstable_by_key(|n| n.0);
        for soga in nudos.chunk_by(|a, b| a.0 .0 == b.0 .0) {
            self.soga(soga, hoja.cuadros[0], &ver, v);
        }
    }

    fn soga(&self, nudos: &[Nudo], [u0, v0, uw, vh]: [f32; 4], ver: &dyn Fn(V3) -> [f32; 3], v: &mut Vec<Vertice>) {
        let n = nudos.len();
        let borde = |i: usize| {
            let (a, b) = (nudos[i.saturating_sub(1)].1, nudos[(i + 1).min(n - 1)].1);
            let d = [b[0] - a[0], b[1] - a[1], 0.];
            let lado = por([d[1], -d[0], 0.], nudos[i].2 / 2. / largo(d).max(1e-3));
            [1., -1.].map(|s| self.lugar.punto(suma(nudos[i].1, por(lado, s))))
        };
        for i in 1..n {
            let (a, b) = (borde(i - 1), borde(i));
            let alto = |i: usize| v0 + vh * (1. - i as f32 / (n - 1) as f32);
            for (punto, x, i) in [(b[1], 0., i), (b[0], 1., i), (a[0], 1., i - 1), (a[1], 0., i - 1)] {
                let (x, y) = (u0 + uw * x, alto(i));
                v.push(Vertice::en(ver(punto), [x, y, x, y], nudos[i].3, 0.));
            }
        }
    }

    fn ejes(&self, p: &Particula, medida: f32, razon: f32) -> (V3, V3) {
        if let Forma::Estela(por_velocidad, menos, mas) = self.grupo.forma {
            let v = [p.velocidad[0], p.velocidad[1], 0.];
            let n = largo(v);
            if n > 1e-3 {
                let (u, largo) = (por(v, 1. / n), (n * por_velocidad).min(mas).max(menos));
                return (self.lugar.vector([u[1] * medida, -u[0] * medida, 0.]), self.lugar.vector(por(u, medida * razon * largo)));
            }
        }
        let [(sx, cx), (sy, cy), (sz, cz)] = p.giro.map(|g| g.sin_cos());
        let derecha = [cz * cy - sz * sx * sy, sz * cy + cz * sx * sy, 0.];
        let arriba = [-sz * cx, cz * cx, 0.];
        (self.lugar.vector(por(derecha, medida)), self.lugar.vector(por(arriba, medida * razon)))
    }

    fn cuadro(&self, h: &Hoja, vida: f32, azar: f32) -> ([[f32; 4]; 2], f32) {
        let n = h.cuadros.len();
        if n < 2 {
            return ([h.cuadros.first().copied().unwrap_or([0., 0., 1., 1.]); 2], 0.);
        }
        let i = if self.grupo.cuadros == Cuadros::UnoAlAzar { (azar * n as f32).floor() } else { (vida * self.grupo.vueltas).fract() * n as f32 };
        let a = (i as usize).min(n - 1);
        ([h.cuadros[a], h.cuadros[(a + 1).min(n - 1)]], if self.grupo.fundir { i.fract() } else { 0. })
    }

    fn cinta(&self, p: &Particula, medida: f32, uv: [[f32; 4]; 2], color: [f32; 4], ver: &dyn Fn(V3) -> [f32; 3], v: &mut Vec<Vertice>) {
        let n = p.rastro.len();
        if n < 2 {
            return;
        }
        let bordes: Vec<[V3; 2]> = (0..n)
            .map(|i| {
                let (a, b) = (p.rastro[i.saturating_sub(1)], p.rastro[(i + 1).min(n - 1)]);
                let d = suma(b, por(a, -1.));
                let l = largo([d[0], d[1], 0.]).max(1e-3);
                let lado = por([d[1] / l, -d[0] / l, 0.], medida / 2.);
                [1., -1.].map(|s| self.lugar.punto(suma(p.rastro[i], por(lado, s))))
            })
            .collect();
        for (i, par) in bordes.windows(2).enumerate() {
            let alto = |i: usize| uv[0][1] + uv[0][3] * (1. - i as f32 / (n - 1) as f32);
            for (punto, x, y) in [(par[1][1], 0., alto(i + 1)), (par[1][0], 1., alto(i + 1)), (par[0][0], 1., alto(i)), (par[0][1], 0., alto(i))] {
                let u = uv[0][0] + uv[0][2] * x;
                v.push(Vertice::en(ver(punto), [u, y, u, y], color, 0.));
            }
        }
    }

    #[cfg(test)]
    fn cuantas(&self) -> usize {
        self.particulas.len()
    }
}

type Nudo = ((u32, u32), V3, f32, [f32; 4]);

fn cruz(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn girar(v: V3, eje: V3, angulo: f32) -> V3 {
    let e = por(eje, 1. / largo(eje).max(1e-6));
    let (s, c) = angulo.sin_cos();
    let punto = e[0] * v[0] + e[1] * v[1] + e[2] * v[2];
    suma(suma(por(v, c), por(cruz(e, v), s)), por(e, punto * (1. - c)))
}

fn tramo(n: f32, (a, b): (f32, f32)) -> f32 {
    ((n - a) / (b - a).max(1e-3)).clamp(0., 1.)
}

fn de_tono(h: f32, s: f32, v: f32) -> V3 {
    [5., 3., 1.].map(|n| {
        let k = (n + h * 6.).rem_euclid(6.);
        v - v * s * k.min(4. - k).clamp(0., 1.)
    })
}

fn al_azar(z: &mut Azar, (a, b): (V3, V3)) -> V3 {
    let n = z.tres();
    [0, 1, 2].map(|i| entre(a[i], b[i], n[i]))
}

impl Sonido {
    fn fuerza(&self, s: &[f32; 16]) -> f32 {
        let tramo = &s[self.desde.min(self.hasta)..=self.hasta.max(self.desde)];
        let m = tramo.iter().sum::<f32>() / tramo.len() as f32;
        let [a, b] = self.limites;
        ((m - a) / (b - a).max(1e-3)).clamp(0., 1.).powf(self.exponente)
    }
}

impl Cambio {
    fn en(&self, vida: f32) -> V3 {
        entre3(self.a, self.b, ((vida - self.desde) / (self.hasta - self.desde).max(1e-3)).clamp(0., 1.))
    }
}

impl Vaiven {
    fn onda(&self, azar: V3) -> (f32, f32) {
        (TAU * entre(self.frecuencia.0, self.frecuencia.1, azar[0]), entre(self.fase.0, self.fase.1, azar[1]))
    }

    fn valor(&self, p: &Particula) -> f32 {
        let (w, fase) = self.onda(p.azar);
        entre(self.escala.0, self.escala.1, (w * p.edad + fase).cos() * 0.5 + 0.5)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn grupo(cambios: Value) -> Rc<Grupo> {
        let abrir = move |n: &str| {
            let mut g = json!({"material": "m", "maxcount": 50, "emitter": [{"name": "boxrandom", "distancemax": "10 10 0", "rate": 10}],
                "initializer": [{"name": "lifetimerandom", "min": 2, "max": 2}, {"name": "sizerandom", "min": 8, "max": 8}, {"name": "velocityrandom", "min": "0 -10 0", "max": "0 -10 0"}],
                "operator": [{"name": "movement", "gravity": "0 0 0"}, {"name": "alphafade", "fadeintime": 0.5, "fadeouttime": 0.5}], "renderer": [{"name": "sprite"}]});
            if n == "g" {
                g.as_object_mut().unwrap().extend(cambios.as_object().unwrap().clone());
            }
            Some(if n == "m" { json!({"passes": [{"blending": "additive", "textures": ["t"]}]}) } else { g })
        };
        Grupo::leer("g", &abrir).unwrap()
    }

    fn nube(cambios: Value, ajuste: Value) -> Nube {
        Nube::nueva(grupo(cambios), Lugar::nuevo([50., 50., 0.], 0., [1.; 3]), Ajuste::leer(&json!({"instanceoverride": ajuste})), 5)
    }

    fn pasar(n: &mut Nube, segundos: f32) {
        for _ in 0..(segundos * 20.) as u32 {
            n.mover(&Ahora { paso: 0.05, raton: None, sonido: &[0.; 16] });
        }
    }

    const ENTERA: fn() -> Hoja = || Hoja { cuadros: vec![[0., 0., 1., 1.]], razon: 1. };

    #[test]
    fn nacen_se_mueven_y_mueren() {
        let mut n = nube(json!({}), json!({"rate": 2, "speed": 3}));
        pasar(&mut n, 1.);
        assert!((18..=21).contains(&n.cuantas()), "{}", n.cuantas());
        pasar(&mut n, 9.);
        assert!((37..=42).contains(&n.cuantas()), "{}", n.cuantas());
        assert!(n.particulas.iter().all(|p| p.velocidad[1] == -30. && p.sitio[1] < 10.));
        let mut v = vec![];
        n.vertices(&ENTERA(), (100., 100.), None, &mut v);
        assert!(v.len() % 4 == 0 && v.len() > 100);
        assert!((v[1].sitio[0] - v[0].sitio[0] - 0.08).abs() < 1e-4 && v[0].uv[..2] == [0., 0.]);
    }

    #[test]
    fn respeta_el_tope_y_el_golpe_inicial() {
        let mut n = nube(json!({"emitter": [{"name": "sphererandom", "rate": 0, "instantaneous": 200}]}), json!({"count": 0.5}));
        pasar(&mut n, 0.1);
        assert_eq!(n.cuantas(), 25);
        pasar(&mut n, 3.);
        assert_eq!(n.cuantas(), 0);
    }

    #[test]
    fn los_hijos_salen_de_cada_particula() {
        let hijo = json!([{"name": "h", "type": "eventspawn", "scale": "2 2 1"}]);
        let mut n = nube(json!({"children": hijo, "emitter": [{"name": "boxrandom", "origin": "40 0 0", "distancemax": 0, "rate": 0, "instantaneous": 1}]}), json!({}));
        pasar(&mut n, 0.1);
        assert_eq!((n.cuantas(), n.hijos[0].cuantas(), n.hijos[0].focos.len()), (1, 0, 0));
        let siempre = json!([{"name": "h"}]);
        let mut n = nube(json!({"children": siempre}), json!({}));
        pasar(&mut n, 1.);
        assert!(n.hijos[0].cuantas() > 5);
        let mismo = json!([{"name": "g"}]);
        assert!(grupo(json!({"children": mismo})).hijos.len() == 1);
    }

    #[test]
    fn cintas_y_estelas() {
        let mut n = nube(json!({"renderer": [{"name": "ropetrail", "length": 0.5}]}), json!({}));
        pasar(&mut n, 2.);
        assert!(n.particulas.iter().all(|p| p.rastro.len() <= 10));
        let mut v = vec![];
        n.vertices(&ENTERA(), (100., 100.), None, &mut v);
        assert!(!v.is_empty() && v.len() % 4 == 0 && v.iter().all(|v| v.sitio[0].is_finite()));
        let mut n = nube(json!({"renderer": [{"name": "spritetrail", "length": 0.2}]}), json!({}));
        pasar(&mut n, 1.);
        let mut v = vec![];
        n.vertices(&ENTERA(), (100., 100.), None, &mut v);
        assert!(((v[0].sitio[1] - v[3].sitio[1]).abs() - 0.16).abs() < 1e-3, "{v:?}");
    }

    #[test]
    fn sogas_entre_dos_puntos() {
        let fila = json!([{"name": "lifetimerandom", "min": 9, "max": 9}, {"name": "sizerandom", "min": 2, "max": 2}, {"name": "mapsequencebetweencontrolpoints", "count": 5}]);
        let mut n = nube(
            json!({"renderer": [{"name": "rope"}], "initializer": fila, "emitter": [{"name": "boxrandom", "distancemax": 0, "rate": 0, "instantaneous": 5}], "controlpoint": [{}, {"offset": "9 9 0", "flags": 2}]}),
            json!({"controlpoint1": "90 50 0"}),
        );
        pasar(&mut n, 0.1);
        assert_eq!(n.particulas.iter().map(|p| p.sitio[0]).collect::<Vec<_>>(), [0., 10., 20., 30., 40.]);
        let mut v = vec![];
        n.vertices(&ENTERA(), (100., 100.), None, &mut v);
        assert_eq!(v.len(), 16);
        assert!((v[0].sitio[1] - v[1].sitio[1]).abs() > 0.03 && v[14].uv[1] > v[12].uv[1]);
        assert_eq!((de_tono(0., 1., 1.), de_tono(1. / 3., 1., 1.), de_tono(0.5, 0., 0.5)), ([1., 0., 0.], [0., 1., 0.], [0.5; 3]));
        assert!(largo(suma(girar([1., 0., 0.], [0., 0., 2.], TAU / 4.), [0., -1., 0.])) < 1e-5);
    }

    #[test]
    fn todos_los_operadores_dan_numeros() {
        let o: Vec<_> = ["movement", "angularmovement", "alphafade", "sizechange", "alphachange", "colorchange", "oscillatealpha", "oscillatesize", "oscillateposition", "turbulence", "controlpointattract", "vortex", "vortex_v2", "reducemovementnearcontrolpoint", "capvelocity", "loquesea"].iter().map(|n| json!({"name": n, "force": "0 0 1"})).collect();
        let i: Vec<_> = ["lifetimerandom", "sizerandom", "alpharandom", "velocityrandom", "colorrandom", "rotationrandom", "angularvelocityrandom", "turbulentvelocityrandom", "hsvcolorrandom", "positionoffsetrandom", "mapsequencebetweencontrolpoints", "mapsequencearoundcontrolpoint"].iter().map(|n| json!({"name": n})).collect();
        let mut n = nube(json!({"operator": o, "initializer": i, "flags": 4, "starttime": 3, "emitter": [{"name": "sphererandom", "rate": 50}]}), json!({"colorn": "1 0 0"}));
        n.calentar();
        let mut v = vec![];
        n.vertices(&Hoja { cuadros: vec![[0., 0., 0.5, 1.], [0.5, 0., 0.5, 1.]], razon: 2. }, (100., 100.), None, &mut v);
        assert!(!v.is_empty() && v.iter().all(|v| v.sitio.iter().chain(&v.uv).chain(&v.color).all(|n| n.is_finite())));
        assert!(ruido(1.3, -2.7, 0.1).abs() <= 1.);
    }
}
