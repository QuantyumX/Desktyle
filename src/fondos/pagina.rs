//! Web wallpapers: what to open and with which settings.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const SITIO: &str = "fondo.example";
pub const SITIO_VARIANTE: &str = "variante.example";

#[derive(PartialEq, Debug, Default)]
pub struct Pagina {
    pub carpeta: PathBuf,
    pub variante: Option<PathBuf>,
    pub entrada: String,
    pub propiedades: Map<String, Value>,
}

fn proyecto(dir: &Path) -> Option<Value> {
    let t = std::fs::read(dir.join("project.json")).ok()?;
    serde_json::from_str(String::from_utf8_lossy(&t).trim_start_matches('\u{feff}')).ok()
}

fn propiedades(v: &Value) -> Map<String, Value> {
    v.pointer("/general/properties").and_then(Value::as_object).cloned().unwrap_or_default()
}

impl Pagina {
    pub fn abrir(archivo: &Path) -> Option<Pagina> {
        let dir = archivo.parent()?.to_path_buf();
        let suyo = proyecto(&dir);
        if !archivo.file_name()?.to_string_lossy().eq_ignore_ascii_case("project.json") {
            let entrada = archivo.file_name()?.to_string_lossy().into_owned();
            return Some(Pagina { propiedades: suyo.as_ref().map(propiedades).unwrap_or_default(), carpeta: dir, variante: None, entrada });
        }
        let suyo = suyo?;
        let de = suyo.get("dependency").and_then(Value::as_str).filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))?;
        let carpeta = dir.parent()?.join(de);
        let otro = proyecto(&carpeta)?;
        let entrada = otro.get("file").and_then(Value::as_str).filter(|f| !f.contains("..") && !f.contains(':'))?.to_string();
        let mut p = propiedades(&otro);
        for (k, v) in suyo.get("preset").and_then(Value::as_object).into_iter().flatten().filter(|(_, v)| !v.is_null()) {
            let v = match v.as_str() {
                Some(s) if !s.is_empty() && !s.contains("..") && dir.join(s).is_file() => json!(format!("__variante__/{s}")),
                _ => v.clone(),
            };
            match p.get_mut(k).and_then(Value::as_object_mut) {
                Some(o) => drop(o.insert("value".into(), v)),
                None => drop(p.insert(k.clone(), json!({ "value": v }))),
            }
        }
        Some(Pagina { carpeta, variante: Some(dir), entrada, propiedades: p })
    }

    pub fn direccion(&self) -> String {
        let mut u = format!("https://{SITIO}/");
        for b in self.entrada.replace('\\', "/").bytes() {
            if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
                u.push(b as char);
            } else {
                u += &format!("%{b:02X}");
            }
        }
        u
    }

    pub fn guion(&self, fps: u32, volumen: u32) -> String {
        let d = json!({ "fps": fps, "volumen": volumen, "propiedades": self.propiedades });
        let d = d.to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
        include_str!("pagina.js").replacen("= DATOS;", &format!("= {d};"), 1)
    }
}

pub fn medidas(bandas: &[f32]) -> String {
    let n = bandas.len().max(1);
    let v = |i: usize| {
        let x = i as f32 * (n - 1) as f32 / 63.;
        let (a, f) = (x as usize, x.fract());
        let en = |i: usize| bandas.get(i.min(n - 1)).copied().unwrap_or(0.);
        en(a) * (1. - f) + en(a + 1) * f
    };
    let una: Vec<String> = (0..64).map(|i| format!("{:.3}", v(i).clamp(0., 1.))).collect();
    let una = una.join(",");
    format!("{{\"sonido\":[{una},{una}]}}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta(nombre: &str, archivos: &[(&str, &str)]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("parcela-web-{}-{nombre}", std::process::id()));
        for (n, t) in archivos {
            let r = d.join(n);
            std::fs::create_dir_all(r.parent().unwrap()).unwrap();
            std::fs::write(r, t).unwrap();
        }
        d
    }

    #[test]
    fn pagina_y_variante() {
        let d = carpeta(
            "a",
            &[
                ("10/project.json", r#"{"type":"web","file":"mi página.html","general":{"properties":{"color":{"value":"1 0 0","type":"color"},"foto":{"value":""}}}}"#),
                ("10/mi página.html", ""),
                ("11/project.json", r#"{"dependency":"10","preset":{"color":"0 1 0","foto":"files/a.jpg","nada":null,"otro":3}}"#),
                ("11/files/a.jpg", ""),
                ("12/project.json", r#"{"dependency":"../10","preset":{}}"#),
            ],
        );
        let p = Pagina::abrir(&d.join("10/mi página.html")).unwrap();
        assert_eq!(p.direccion(), "https://fondo.example/mi%20p%C3%A1gina.html");
        assert_eq!(p.propiedades["color"]["value"], "1 0 0");
        let v = Pagina::abrir(&d.join("11/project.json")).unwrap();
        assert_eq!((v.carpeta, v.variante, v.entrada.as_str()), (d.join("10"), Some(d.join("11")), "mi página.html"));
        assert_eq!(v.propiedades["color"], json!({"value":"0 1 0","type":"color"}));
        assert_eq!(v.propiedades["foto"]["value"], "__variante__/files/a.jpg");
        assert_eq!(v.propiedades["otro"]["value"], 3);
        assert!(!v.propiedades.contains_key("nada"));
        assert_eq!(Pagina::abrir(&d.join("12/project.json")), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn el_guion_lleva_los_datos() {
        let mut p = Pagina::default();
        p.propiedades.insert("t".into(), json!({"value":"</script>"}));
        let g = p.guion(30, 0);
        assert!(g.contains(r#""fps":30"#) && !g.contains("DATOS;") && !g.contains("</script>"));
    }

    #[test]
    fn medidas_para_la_pagina() {
        let v: Value = serde_json::from_str(&medidas(&[0., 1.])).unwrap();
        let v = v["sonido"].as_array().unwrap();
        assert_eq!((v.len(), v[0].as_f64(), v[63].as_f64(), v[64].as_f64()), (128, Some(0.), Some(1.), Some(0.)));
        assert_eq!(medidas(&[]).matches("0.000").count(), 128);
    }
}
