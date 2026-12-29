//! Icon packs: which image goes with each item.

use crate::color::Color;
use crate::lienzo::{Imagen, Lienzo};
use crate::geometria::Rect;
use crate::modelo::{FormaIcono, Iconos};
use crate::reglas::normalizar;

#[derive(Default, Debug)]
pub struct Pack(Vec<(Vec<String>, String)>);

fn palabras(t: &str) -> Vec<String> {
    normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(String::from).collect()
}

fn tambien(p: &str) -> &[&str] {
    match p {
        "carpeta" => &["folder"],
        "papelera" => &["recycle bin", "trash", "recyclebin"],
        "equipo" => &["computer", "this pc", "este equipo"],
        "archivo" => &["file", "default", "document"],
        "docx" | "doc" => &["word"],
        "xlsx" | "xls" => &["excel"],
        "pptx" | "ppt" => &["powerpoint"],
        "zip" | "rar" | "7z" => &["archive", "comprimido"],
        "jpg" | "jpeg" | "png" | "webp" => &["image", "imagen"],
        "mp4" | "mkv" | "avi" | "mov" => &["video"],
        "mp3" | "flac" | "wav" | "m4a" => &["music", "audio", "musica"],
        _ => &[],
    }
}

pub struct Cosa<'a> {
    pub nombre: &'a str,
    pub extension: &'a str,
    pub clase: &'a str,
}

impl Pack {
    pub fn nuevo(rutas: impl IntoIterator<Item = String>) -> Pack {
        let nombre = |r: &str| {
            let n = r.rsplit(['/', '\\']).next().unwrap_or(r);
            palabras(n.rsplit_once('.').map_or(n, |x| x.0))
        };
        Pack(rutas.into_iter().map(|r| (nombre(&r), r)).filter(|x| !x.0.is_empty()).collect())
    }

    pub fn cuantos(&self) -> usize {
        self.0.len()
    }

    fn igual(&self, t: &str) -> Option<&str> {
        let p = palabras(t);
        self.0.iter().find(|x| x.0 == p).map(|x| x.1.as_str())
    }

    fn igual_o_parecido(&self, t: &str) -> Option<&str> {
        self.igual(t).or_else(|| tambien(t).iter().find_map(|x| self.igual(x)))
    }

    pub fn para(&self, c: &Cosa) -> Option<&str> {
        let suyas = palabras(c.nombre);
        if let Some(r) = self.0.iter().find(|x| x.0 == suyas) {
            return Some(&r.1);
        }
        if matches!(c.extension, "lnk" | "exe" | "url" | "app") {
            let dentro = |x: &&(Vec<String>, String)| suyas.windows(x.0.len()).any(|v| v == x.0) && x.0.concat().chars().count() > 2;
            if let Some(r) = self.0.iter().filter(dentro).max_by_key(|x| x.0.concat().len()) {
                return Some(&r.1);
            }
            return None;
        }
        (!c.extension.is_empty()).then(|| self.igual_o_parecido(c.extension)).flatten().or_else(|| self.igual_o_parecido(c.clase))
    }
}

pub fn adorna(i: &Iconos) -> bool {
    i.activo && (i.forma != FormaIcono::Ninguna || i.tinte > 0)
}

pub fn adornar(img: Imagen, i: &Iconos, px: i32) -> Imagen {
    if !adorna(i) || img.w <= 0 || img.h <= 0 {
        return img;
    }
    let img = if i.tinte > 0 { tenir(img, i.tinte_color, i.tinte as f32 / 100.) } else { img };
    if i.forma == FormaIcono::Ninguna {
        return img;
    }
    let mut p = vec![0; (px * px) as usize];
    let mut l = Lienzo::nuevo(px, px, &mut p);
    let r = Rect::new(0, 0, px, px);
    let radio = match i.forma {
        FormaIcono::Circulo => px as f32 / 2.,
        FormaIcono::Redondeada => px as f32 * 0.27,
        _ => px as f32 * 0.06,
    };
    l.caja_degradada(r, radio, i.placa.mezcla(Color(255, 255, 255), 0.10), i.placa, crate::modelo::Hacia::Abajo, 255);
    let lado = px as f32 * i.dentro as f32 / 100.;
    let f = lado / img.w.max(img.h) as f32;
    let (w, h) = (img.w as f32 * f, img.h as f32 * f);
    l.imagen_en(&img, (px as f32 - w) / 2., (px as f32 - h) / 2., w, h, 255);
    Imagen { w: px, h: px, px: p }
}

fn tenir(mut img: Imagen, c: Color, cuanto: f32) -> Imagen {
    for p in &mut img.px {
        let a = *p >> 24;
        if a == 0 {
            continue;
        }
        let v = [*p >> 16 & 255, *p >> 8 & 255, *p & 255].map(|x| x as f32);
        let luz = (v[0] * 0.3 + v[1] * 0.59 + v[2] * 0.11) / a as f32;
        let de = |x: f32, t: u8| {
            let t = t as f32 / 255.;
            let y = if luz < 0.5 { t * luz * 2. } else { t + (1. - t) * (luz - 0.5) * 2. };
            (x + (y * a as f32 - x) * cuanto).clamp(0., a as f32) as u32
        };
        *p = a << 24 | de(v[0], c.0) << 16 | de(v[1], c.1) << 8 | de(v[2], c.2);
    }
    img
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn busca_el_icono() {
        let p = Pack::nuevo(["Chrome.png", "google chrome beta.ico", "folder.png", "pdf.png", "word.png", "Trash.ico", "a.png", "Mis Fotos.png"].map(|n| format!("C:\\pack\\{n}")));
        let q = |nombre, extension, clase| p.para(&Cosa { nombre, extension, clase }).map(|r| r.rsplit('\\').next().unwrap());
        assert_eq!(q("Google Chrome", "lnk", "archivo"), Some("Chrome.png"));
        assert_eq!(q("Google Chrome Beta", "lnk", "archivo"), Some("google chrome beta.ico"));
        assert_eq!(q("a b", "lnk", "archivo"), None, "una letra suelta no vale");
        assert_eq!(q("Otra cosa", "", "carpeta"), Some("folder.png"));
        assert_eq!(q("mis fotos", "", "carpeta"), Some("Mis Fotos.png"));
        assert_eq!(q("chrome cosas", "", "carpeta"), Some("folder.png"));
        assert_eq!(q("tesis", "pdf", "archivo"), Some("pdf.png"));
        assert_eq!(q("tesis", "docx", "archivo"), Some("word.png"));
        assert_eq!(q("Papelera de reciclaje", "", "papelera"), Some("Trash.ico"));
        assert_eq!(q("tesis", "txt", "archivo"), None);
    }

    #[test]
    fn adornos() {
        let img = || Imagen { w: 4, h: 4, px: vec![0xFF80_8080; 16] };
        let mut c = Iconos { activo: true, ..Default::default() };
        assert_eq!(adornar(img(), &c, 32).w, 4, "sin adornos no cambia");
        (c.tinte, c.tinte_color) = (100, Color(200, 0, 0));
        let p = adornar(img(), &c, 32).px[0];
        assert!(p >> 24 == 255 && (p >> 16 & 255) > 190 && (p & 255) < 8, "{p:x}");
        c.forma = FormaIcono::Circulo;
        let r = adornar(img(), &c, 32);
        assert_eq!((r.w, r.px[0], r.px[16 * 32 + 16] >> 24), (32, 0, 255));
    }
}
