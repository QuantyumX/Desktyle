//! Translates Wallpaper Engine shaders to HLSL. The sources come from the scene or the user's own installation.

use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub type Combos = BTreeMap<String, i32>;

#[derive(Clone, Debug, PartialEq)]
pub struct Uniforme {
    pub nombre: String,
    pub ajuste: Option<String>,
    pub defecto: Vec<f32>,
    pub ancho: usize,
    pub filas: usize,
    pub fila: usize,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Textura {
    pub indice: usize,
    pub defecto: Option<String>,
    pub combo: Option<String>,
    pub modo: Option<String>,
}

#[derive(Debug, Default)]
pub struct Etapa {
    pub hlsl: String,
    pub uniformes: Vec<Uniforme>,
    pub filas: usize,
}

#[derive(Debug, Default)]
pub struct Traducido {
    pub vertices: Etapa,
    pub pixeles: Etapa,
    pub texturas: Vec<Textura>,
}

pub const MAX_TEXTURAS: usize = 8;
const MAX_TEXTO: usize = 1 << 20;

const CABECERA: &str = "\
#define vec2 float2
#define vec3 float3
#define vec4 float4
#define ivec2 int2
#define ivec3 int3
#define ivec4 int4
#define uvec4 uint4
#define mat2 float2x2
#define mat3 float3x3
#define mat4 float4x4
#define mat4x3 float4x3
#define lowp
#define mediump
#define highp
#define mix(a, b, c) lerp(a, b, c)
#define fract(x) frac(x)
#define mod(x, y) ((x) - (y) * floor((x) / (y)))
#define inversesqrt(x) rsqrt(x)
#define dFdx(x) ddx(x)
#define dFdy(x) ddy(x)
#define CAST2(x) ((float2)(x))
#define CAST3(x) ((float3)(x))
#define CAST4(x) ((float4)(x))
#define CAST3X3(x) ((float3x3)(x))
#define texSample2D(t, uv) t.Sample(t##_m, (uv))
#define texSample2DLod(t, uv, n) t.SampleLevel(t##_m, (uv), n)
#define texture2D(t, uv) t.Sample(t##_m, (uv))
#define texture2DLod(t, uv, n) t.SampleLevel(t##_m, (uv), n)
#define sample muestra_
#define main entrada_
";

fn fijos() -> Combos {
    [("HLSL", 1), ("SHADERVERSION", 40), ("FORMAT_RGBA8888", 0), ("FORMAT_ETC1_RGB8", 3), ("FORMAT_DXT5", 4), ("FORMAT_DXT3", 6), ("FORMAT_DXT1", 7), ("FORMAT_BC7", 12), ("FORMAT_RG88", 8), ("FORMAT_R8", 9), ("FORMAT_R16F", 13), ("FORMAT_RG1616F", 11)].into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

fn incluir(texto: &str, abrir: &dyn Fn(&str) -> Option<String>, vistos: &mut HashSet<String>, sale: &mut String) -> Option<()> {
    for l in texto.trim_start_matches('\u{feff}').lines() {
        let t = l.trim_start();
        if let Some(n) = t.strip_prefix("#include") {
            let n = n.split('"').nth(1)?.to_string();
            if vistos.insert(n.clone()) {
                incluir(&abrir(&n)?, abrir, vistos, sale)?;
            }
        } else if !t.starts_with("#require") {
            sale.push_str(l);
            sale.push('\n');
        }
        if sale.len() > MAX_TEXTO {
            return None;
        }
    }
    Some(())
}

fn nota(l: &str) -> Option<Value> {
    let c = &l[l.find("//")?..];
    let c = &c[c.find('{')?..];
    super::escena::json(c[..=c.rfind('}')?].as_bytes())
}

fn texto_de(v: &Value, k: &str) -> Option<String> {
    v.get(k)?.as_str().map(|s| s.to_string())
}

pub fn numeros(v: &Value) -> Vec<f32> {
    match v {
        Value::Number(n) => vec![n.as_f64().unwrap_or(0.) as f32],
        Value::Bool(b) => vec![*b as i32 as f32],
        Value::String(s) => s.split_whitespace().filter_map(|n| n.parse().ok()).filter(|n: &f32| n.is_finite()).collect(),
        Value::Object(o) => o.get("value").map(numeros).unwrap_or_default(),
        _ => vec![],
    }
}

fn declaracion(l: &str) -> Option<(&str, &str, &str, Option<&str>)> {
    let l = l.split("//").next()?.trim();
    let (clase, resto) = l.split_once(char::is_whitespace)?;
    if !matches!(clase, "uniform" | "varying" | "attribute" | "in" | "out") {
        return None;
    }
    let mut resto = resto.trim().strip_suffix(';')?.trim();
    for precision in ["lowp", "mediump", "highp"] {
        resto = resto.strip_prefix(precision).filter(|r| r.starts_with(char::is_whitespace)).map_or(resto, |r| r.trim_start());
    }
    let (tipo, nombre) = resto.split_once(char::is_whitespace)?;
    let nombre = nombre.trim();
    match nombre.split_once('[') {
        Some((n, r)) => Some((clase, tipo, n.trim(), Some(r.trim_end().strip_suffix(']')?.trim()))),
        None => Some((clase, tipo, nombre, None)),
    }
}

fn medida(tipo: &str) -> Option<(usize, usize)> {
    Some(match tipo {
        "float" | "int" | "bool" | "uint" => (1, 1),
        "vec2" | "float2" => (1, 2),
        "vec3" | "float3" => (1, 3),
        "vec4" | "float4" => (1, 4),
        "mat3" => (3, 3),
        "mat4" => (4, 4),
        "mat4x3" => (4, 3),
        _ => return None,
    })
}

struct Cuenta<'a> {
    piezas: Vec<&'a str>,
    i: usize,
    valores: &'a BTreeMap<String, String>,
    hondo: u32,
}

fn trocear(s: &str) -> Vec<&str> {
    let mut v = vec![];
    let mut s = s.trim_start();
    while let Some(c) = s.chars().next() {
        let n = if c.is_alphanumeric() || c == '_' {
            s.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).unwrap_or(s.len())
        } else if ["&&", "||", "==", "!=", "<=", ">=", "<<", ">>"].iter().any(|o| s.starts_with(o)) {
            2
        } else {
            c.len_utf8()
        };
        v.push(&s[..n]);
        s = s[n..].trim_start();
    }
    v
}

impl Cuenta<'_> {
    fn mira(&self) -> &str {
        self.piezas.get(self.i).copied().unwrap_or("")
    }

    fn come(&mut self, s: &str) -> bool {
        let si = self.mira() == s;
        self.i += si as usize;
        si
    }

    fn valor(&mut self) -> i64 {
        self.hondo += 1;
        if self.hondo > 64 {
            return 0;
        }
        let r = self.uno();
        self.hondo -= 1;
        r
    }

    fn uno(&mut self) -> i64 {
        if self.come("!") {
            return (self.valor() == 0) as i64;
        }
        if self.come("-") {
            return -self.valor();
        }
        if self.come("(") {
            let r = self.nivel(0);
            self.come(")");
            return r;
        }
        let p = self.piezas.get(self.i).copied().unwrap_or("0");
        self.i += 1;
        if p == "defined" {
            let con = self.come("(");
            let hay = self.valores.contains_key(self.mira());
            self.i += 1;
            if con {
                self.come(")");
            }
            return hay as i64;
        }
        if p.starts_with(|c: char| c.is_ascii_digit()) {
            return p.trim_end_matches(['u', 'U', 'l', 'L', 'f']).parse::<f64>().unwrap_or(0.) as i64;
        }
        let Some(v) = self.valores.get(p) else { return 0 };
        let mut c = Cuenta { piezas: trocear(v), i: 0, valores: self.valores, hondo: self.hondo + 8 };
        if c.piezas.is_empty() { 0 } else { c.nivel(0) }
    }

    fn nivel(&mut self, n: usize) -> i64 {
        const NIVELES: [&[&str]; 6] = [&["||"], &["&&"], &["==", "!="], &["<=", ">=", "<", ">"], &["+", "-"], &["*", "/", "%"]];
        if n == NIVELES.len() || self.hondo > 64 {
            return self.valor();
        }
        let mut a = self.nivel(n + 1);
        while let Some(o) = NIVELES[n].iter().find(|o| self.mira() == **o) {
            self.i += 1;
            let b = self.nivel(n + 1);
            a = match *o {
                "||" => (a != 0 || b != 0) as i64,
                "&&" => (a != 0 && b != 0) as i64,
                "==" => (a == b) as i64,
                "!=" => (a != b) as i64,
                "<=" => (a <= b) as i64,
                ">=" => (a >= b) as i64,
                "<" => (a < b) as i64,
                ">" => (a > b) as i64,
                "+" => a.wrapping_add(b),
                "-" => a.wrapping_sub(b),
                "*" => a.wrapping_mul(b),
                "/" => a.checked_div(b).unwrap_or(0),
                _ => a.checked_rem(b).unwrap_or(0),
            };
        }
        a
    }
}

fn elegir(texto: &str, combos: &Combos) -> Option<String> {
    let mut valores: BTreeMap<String, String> = combos.iter().map(|(k, v)| (k.clone(), v.to_string())).collect();
    let mut sale = String::new();
    let mut pila: Vec<(bool, bool, bool)> = vec![];
    for l in texto.lines() {
        let t = l.trim_start();
        let vale = pila.iter().all(|p| p.0);
        if let Some(d) = t.strip_prefix('#') {
            let d = d.trim_start();
            let (orden, resto) = d.split_at(d.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(d.len()));
            let resto = resto.split("//").next().unwrap_or("").trim();
            let cuenta = |v: &BTreeMap<String, String>| {
                let mut c = Cuenta { piezas: trocear(resto), i: 0, valores: v, hondo: 0 };
                c.nivel(0) != 0
            };
            match orden {
                "if" | "ifdef" | "ifndef" => {
                    let si = vale
                        && match orden {
                            "if" => cuenta(&valores),
                            _ => valores.contains_key(resto) == (orden == "ifdef"),
                        };
                    pila.push((si, si, vale));
                }
                "elif" => {
                    let u = pila.last_mut()?;
                    let si = u.2 && !u.1 && cuenta(&valores);
                    *u = (si, u.1 || si, u.2);
                }
                "else" => {
                    let u = pila.last_mut()?;
                    *u = (u.2 && !u.1, true, u.2);
                }
                "endif" => {
                    pila.pop()?;
                }
                _ if !vale => {}
                "define" => {
                    let n = resto.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(resto.len());
                    let (nombre, v) = resto.split_at(n);
                    if !v.starts_with('(') {
                        valores.insert(nombre.to_string(), v.trim().to_string());
                    }
                    sale.push_str(l);
                    sale.push('\n');
                }
                "undef" => {
                    valores.remove(resto);
                    sale.push_str(l);
                    sale.push('\n');
                }
                _ => {}
            }
        } else if vale {
            sale.push_str(l);
            sale.push('\n');
        }
    }
    pila.is_empty().then_some(sale)
}

struct Variable {
    tipo: String,
    nombre: String,
    veces: Option<usize>,
}

impl Variable {
    fn declarar(&self) -> String {
        self.veces.map_or(format!("{} {}", self.tipo, self.nombre), |n| format!("{} {}[{n}]", self.tipo, self.nombre))
    }
}

struct Suelto {
    cuerpo: String,
    uniformes: Vec<Uniforme>,
    filas: usize,
    declaradas: String,
    entran: Vec<Variable>,
    cruzan: Vec<Variable>,
    texturas: Vec<usize>,
}

fn es_variable(l: &str) -> bool {
    let l = l.trim_start();
    let l = l.strip_prefix("const ").unwrap_or(l).trim_start();
    let Some((tipo, resto)) = l.split_once(char::is_whitespace) else { return false };
    let de_datos = medida(tipo).is_some() || matches!(tipo, "bool" | "uint" | "lowp" | "mediump" | "highp");
    de_datos && resto.contains(';') && !resto.split('=').next().unwrap_or("").contains(['(', '{'])
}

fn separar(texto: &str, valores: &Combos) -> Option<Suelto> {
    let mut s = Suelto { cuerpo: String::new(), uniformes: vec![], filas: 0, declaradas: String::new(), entran: vec![], cruzan: vec![], texturas: vec![] };
    let mut bufer = String::new();
    let mut dentro = 0;
    for l in texto.lines() {
        let Some((clase, tipo, nombre, veces)) = declaracion(l) else {
            if dentro == 0 && es_variable(l) {
                s.cuerpo.push_str("static ");
            }
            let limpia = l.split("//").next().unwrap_or(l);
            dentro += limpia.matches(['{', '(']).count() as i32 - limpia.matches(['}', ')']).count() as i32;
            s.cuerpo.push_str(l);
            s.cuerpo.push('\n');
            continue;
        };
        let cuantas = match veces {
            Some(v) => Some(v.parse::<usize>().ok().or_else(|| valores.get(v).map(|v| *v as usize)).filter(|n| (1..=256).contains(n))?),
            None => None,
        };
        if clase != "uniform" {
            let v = Variable { tipo: tipo.into(), nombre: nombre.into(), veces: cuantas };
            let lista = if clase == "attribute" { &mut s.entran } else { &mut s.cruzan };
            if !lista.iter().any(|x| x.nombre == v.nombre) {
                lista.push(v);
            }
            continue;
        }
        if tipo.starts_with("sampler2D") {
            let i: usize = nombre.strip_prefix("g_Texture")?.parse().ok().filter(|i| *i < MAX_TEXTURAS)?;
            if !s.texturas.contains(&i) {
                s.texturas.push(i);
                s.declaradas += &format!("Texture2D {nombre} : register(t{i});\nSamplerState {nombre}_m : register(s{i});\n");
            }
            continue;
        }
        if s.uniformes.iter().any(|u| u.nombre == nombre) {
            continue;
        }
        let (filas, ancho) = medida(tipo)?;
        let filas = filas * cuantas.unwrap_or(1);
        let n = nota(l);
        s.uniformes.push(Uniforme {
            nombre: nombre.into(),
            ajuste: n.as_ref().and_then(|n| texto_de(n, "material")),
            defecto: n.as_ref().and_then(|n| n.get("default")).map(numeros).unwrap_or_default(),
            ancho,
            filas,
            fila: s.filas,
        });
        let v = Variable { tipo: tipo.into(), nombre: nombre.into(), veces: cuantas };
        bufer += &format!("  {} : packoffset(c{});\n", v.declarar(), s.filas);
        s.filas += filas;
    }
    if !bufer.is_empty() {
        s.declaradas += &format!("cbuffer Datos : register(b0) {{\n{bufer}}}\n");
    }
    Some(s)
}

fn ajustar(de: &str, n: usize, m: usize) -> String {
    if n >= m {
        return if m == 4 || n == m { de.into() } else { format!("{de}.{}", &"xyzw"[..m]) };
    }
    format!("float{m}({de}{})", ", 0".repeat(m - n))
}

pub fn trozo(texto: &str, combos: &Combos, abrir: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let mut entero = String::new();
    incluir(texto, abrir, &mut HashSet::new(), &mut entero)?;
    let mut todos = fijos();
    todos.extend(combos.clone());
    let defines: String = todos.iter().map(|(k, v)| format!("#define {k} {v}\n")).collect();
    Some(format!("{CABECERA}{defines}{}", elegir(&entero, &todos)?))
}

pub fn traducir(vertices: &str, pixeles: &str, dados: &Combos, puestas: &[usize], abrir: &dyn Fn(&str) -> Option<String>) -> Option<Traducido> {
    let mut enteros = [String::new(), String::new()];
    for (t, e) in [vertices, pixeles].into_iter().zip(&mut enteros) {
        incluir(t, abrir, &mut HashSet::new(), e)?;
    }
    let mut combos = fijos();
    let mut texturas: Vec<Textura> = vec![];
    for l in enteros.iter().flat_map(|e| e.lines()) {
        if l.trim_start().starts_with("//") {
            if let Some(n) = l.contains("[COMBO]").then(|| nota(l)).flatten() {
                if let Some(c) = texto_de(&n, "combo") {
                    combos.insert(c.to_uppercase(), n.get("default").and_then(|d| numeros(d).first().copied()).unwrap_or(0.) as i32);
                }
            }
        } else if let Some(("uniform", "sampler2D", nombre, None)) = declaracion(l) {
            let Some(indice) = nombre.strip_prefix("g_Texture").and_then(|n| n.parse().ok()).filter(|i| *i < MAX_TEXTURAS) else { continue };
            let n = nota(l).unwrap_or(Value::Null);
            if !texturas.iter().any(|t| t.indice == indice) {
                texturas.push(Textura { indice, defecto: texto_de(&n, "default"), combo: texto_de(&n, "combo").map(|c| c.to_uppercase()), modo: texto_de(&n, "mode") });
            }
        }
    }
    for t in &texturas {
        if let Some(c) = &t.combo {
            combos.insert(c.clone(), puestas.contains(&t.indice) as i32);
        }
    }
    combos.extend(dados.iter().map(|(k, v)| (k.to_uppercase(), *v)));

    let mut etapas = vec![];
    for e in &enteros {
        etapas.push(separar(&elegir(e, &combos)?, &combos)?);
    }
    let (p, v) = (etapas.pop()?, etapas.pop()?);
    texturas.retain(|t| v.texturas.contains(&t.indice) || p.texturas.contains(&t.indice));

    let defines: String = combos.iter().map(|(k, v)| format!("#define {k} {v}\n")).collect();
    let mut paso = String::from("struct Paso {\n  float4 posicion_ : SV_Position;\n");
    let mut registro = 0;
    for c in &v.cruzan {
        medida(&c.tipo)?;
        paso += &format!("  {} : P{registro};\n", c.declarar());
        registro += c.veces.unwrap_or(1) * medida(&c.tipo)?.0;
    }
    paso += "};\n";
    let estaticas = |v: &[Variable]| v.iter().map(|v| format!("static {} = ({})0;\n", v.declarar(), v.veces.map_or(v.tipo.clone(), |n| format!("{}[{n}]", v.tipo)))).collect::<String>();
    let junta = |s: &Suelto, antes: String, despues: String| Etapa { hlsl: format!("{CABECERA}{defines}{}{paso}{antes}{}{despues}", s.declaradas, s.cuerpo), uniformes: s.uniformes.clone(), filas: s.filas };

    let mut entra = String::from("struct Entra {\n");
    let mut copia = String::new();
    for a in &v.entran {
        let sem = match a.nombre.as_str() {
            "a_Position" => "POSITION",
            "a_TexCoord" | "a_TexCoordVec4" => "TEXCOORD",
            "a_Normal" => "NORMAL",
            "a_Tangent4" => "TANGENT",
            _ => return None,
        };
        entra += &format!("  {} : {sem};\n", a.declarar());
        copia += &format!("  {0} = e.{0};\n", a.nombre);
    }
    let sale: String = v.cruzan.iter().map(|c| format!("  s.{0} = {0};\n", c.nombre)).collect();
    let vertices = junta(
        &v,
        format!("{entra}}};\nstatic float4 gl_Position = 0;\n{}{}", estaticas(&v.entran), estaticas(&v.cruzan)),
        format!("\n#undef main\nPaso principal(Entra e) {{\n{copia}  entrada_();\n  Paso s;\n  s.posicion_ = gl_Position;\n{sale}  return s;\n}}\n"),
    );
    let mut llega = String::new();
    for c in &p.cruzan {
        let Some(o) = v.cruzan.iter().find(|o| o.nombre == c.nombre) else { continue };
        let (n, m) = (medida(&o.tipo)?.1, medida(&c.tipo)?.1);
        match (o.veces, c.veces) {
            (None, None) => llega += &format!("  {} = {};\n", c.nombre, ajustar(&format!("e.{}", c.nombre), n, m)),
            (Some(a), Some(b)) => (0..a.min(b)).for_each(|i| llega += &format!("  {0}[{i}] = {1};\n", c.nombre, ajustar(&format!("e.{}[{i}]", c.nombre), n, m))),
            _ => return None,
        }
    }
    let pixeles = junta(
        &p,
        format!("static float4 gl_FragColor = 0;\nstatic float4 gl_FragCoord = 0;\n{}", estaticas(&p.cruzan)),
        format!("\n#undef main\nfloat4 principal(Paso e) : SV_Target {{\n  gl_FragCoord = e.posicion_;\n{llega}  entrada_();\n  return gl_FragColor;\n}}\n"),
    );
    Some(Traducido { vertices, pixeles, texturas })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const V: &str = r#"
#include "comun.h"
uniform mat4 g_ModelViewProjectionMatrix;
uniform float g_Fuerza; // {"material":"fuerza","label":"x","default":0.4,"range":[0.01, 1]}
attribute vec3 a_Position;
attribute vec2 a_TexCoord;
varying vec4 v_TexCoord;
#if MASK == 1
uniform vec4 g_Texture1Resolution;
#endif
varying vec2 v_Lista[3];
void main() {
	gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);
	v_TexCoord = a_TexCoord.xyxy * doble(g_Fuerza);
}
"#;
    const P: &str = r#"
// [COMBO] {"material":"modo","combo":"Modo","type":"options","default":2}
varying vec2 v_TexCoord;
varying vec2 v_NadieLaEscribe;
varying vec2 v_Lista[3];
uniform sampler2D g_Texture0; // {"hidden":true}
#if MODO != 2 || defined(NADA)
esto no compila
#elif MASK && !(MODO < 2)
uniform sampler2D g_Texture1; // {"combo":"MASK","mode":"opacitymask","default":"util/white"}
uniform vec3 g_Color; // {"material":"color","default":"1 0.5 0"}
#else
tampoco
#endif
void main() { gl_FragColor = texSample2D(g_Texture0, v_TexCoord) * g_Color.xyzz; }
"#;

    fn abrir(n: &str) -> Option<String> {
        (n == "comun.h").then(|| "float doble(float x) { return x * 2; }\n".into())
    }

    #[test]
    fn traduce_un_efecto() {
        let t = traducir(V, P, &Combos::new(), &[1], &abrir).unwrap();
        assert!(t.vertices.hlsl.contains("doble(float x)") && !t.vertices.hlsl.contains("#include"));
        assert!(!t.pixeles.hlsl.contains("no compila") && !t.pixeles.hlsl.contains("tampoco"));
        let v: Vec<_> = t.vertices.uniformes.iter().map(|u| (u.nombre.as_str(), u.fila, u.filas, u.ancho)).collect();
        assert_eq!(v, [("g_ModelViewProjectionMatrix", 0, 4, 4), ("g_Fuerza", 4, 1, 1), ("g_Texture1Resolution", 5, 1, 4)]);
        assert_eq!((t.vertices.uniformes[1].ajuste.as_deref(), &t.vertices.uniformes[1].defecto[..]), (Some("fuerza"), &[0.4][..]));
        assert_eq!(t.pixeles.uniformes[0].defecto, [1., 0.5, 0.]);
        assert_eq!(t.texturas[1], Textura { indice: 1, defecto: Some("util/white".into()), combo: Some("MASK".into()), modo: Some("opacitymask".into()) });
        assert!(t.pixeles.hlsl.contains("v_TexCoord = e.v_TexCoord.xy;") && t.pixeles.hlsl.contains("v_Lista[2] = e.v_Lista[2];"));
        assert!(!t.pixeles.hlsl.contains("e.v_NadieLaEscribe"));
    }

    #[test]
    fn no_estorba_la_precision() {
        assert_eq!(declaracion("uniform lowp vec3 g_Tint; // x"), Some(("uniform", "vec3", "g_Tint", None)));
        assert_eq!(declaracion("varying mediump vec4 v_A[2];"), Some(("varying", "vec4", "v_A", Some("2"))));
    }

    #[test]
    fn las_variables_sueltas_conservan_su_valor() {
        assert!(es_variable("const vec3 luz = vec3(-0.5, 0.5, 0.5);") && es_variable("float x; // y") && !es_variable("vec3 f(vec3 a) {") && !es_variable("return x;"));
        let v = "const vec3 luz = vec3(0, 1, 0);\nvoid main() {\n\tconst float a = 1.0;\n}";
        let t = separar(v, &Combos::new()).unwrap().cuerpo;
        assert!(t.contains("static const vec3 luz") && !t.contains("static \tconst"));
    }

    #[test]
    fn cuentas_de_las_condiciones() {
        let v: BTreeMap<String, String> = [("A", "2"), ("B", "A + 1"), ("C", "")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        let c = |s: &str| Cuenta { piezas: trocear(s), i: 0, valores: &v, hondo: 0 }.nivel(0);
        assert_eq!((c("A == 2 && B == 3"), c("!A || X"), c("defined(C) && !defined X"), c("(1 + A) * 2 >= 6")), (1, 0, 1, 1));
        let v: BTreeMap<String, String> = [("Z".to_string(), "Z + 1".to_string())].into();
        Cuenta { piezas: trocear("Z ((((( Z"), i: 0, valores: &v, hondo: 0 }.nivel(0);
    }

    #[test]
    fn no_se_cae_con_sombreadores_rotos() {
        for n in 0..V.len().min(P.len()) {
            if V.is_char_boundary(n) && P.is_char_boundary(n) {
                let _ = traducir(&V[..n], &P[n..], &Combos::new(), &[], &abrir);
                let _ = traducir(&V[n..], &P[..n], &Combos::new(), &[0, 1], &abrir);
            }
        }
        let bucle = |_: &str| Some("#include \"otro.h\"\n#include \"mas.h\"\n".to_string());
        assert!(traducir(V, P, &Combos::new(), &[1], &bucle).is_some());
        assert!(traducir("#include \"falta.h\"", P, &Combos::new(), &[1], &|_| None).is_none());
    }
}
