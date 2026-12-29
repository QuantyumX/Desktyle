//! Finds wallpapers from Wallpaper Engine, Lively Wallpaper and extra folders. Only reads their files.

use std::path::{Path, PathBuf};

const JUEGO: &str = "431960";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo {
    Video,
    Escena,
    Web,
    Otro,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Proyecto {
    pub titulo: String,
    pub tipo: Tipo,
    pub archivo: String,
    pub vista: String,
    pub de: String,
}

pub fn es_escena(ruta: &str) -> bool {
    let r = ruta.to_lowercase();
    r.ends_with(".pkg") || r.ends_with(".json") && !r.ends_with("project.json")
}

pub fn proyecto(texto: &str) -> Option<Proyecto> {
    let v: serde_json::Value = serde_json::from_str(texto.trim_start_matches('\u{feff}')).ok()?;
    let t = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().trim().to_string();
    let tipo = match t("type").to_lowercase().as_str() {
        "video" => Tipo::Video,
        "scene" => Tipo::Escena,
        "web" => Tipo::Web,
        "" if t("file").to_lowercase().ends_with(".json") => Tipo::Escena,
        _ => Tipo::Otro,
    };
    Some(Proyecto { titulo: t("title"), tipo, archivo: t("file"), vista: t("preview"), de: t("dependency") })
}

pub fn puestos(config: &str) -> Vec<String> {
    fn buscar(v: &serde_json::Value, salida: &mut Vec<String>) {
        let Some(o) = v.as_object() else { return };
        for (k, v) in o {
            if k.eq_ignore_ascii_case("selectedwallpapers") {
                let archivos = v.as_object().into_iter().flatten().filter_map(|(_, m)| m.get("file")?.as_str());
                salida.extend(archivos.filter(|f| !f.is_empty()).map(|f| f.replace('/', "\\")));
            } else {
                buscar(v, salida);
            }
        }
    }
    let mut salida = Vec::new();
    if let Ok(v) = serde_json::from_str(config.trim_start_matches('\u{feff}')) {
        buscar(&v, &mut salida);
    }
    salida
}

pub fn vista_de(archivo: &Path) -> Option<String> {
    let dir = archivo.parent()?;
    let p = proyecto(&String::from_utf8_lossy(&std::fs::read(dir.join("project.json")).ok()?))?;
    dentro(dir, &p.vista)
}

fn dentro(dir: &Path, n: &str) -> Option<String> {
    let ok = !n.is_empty() && !n.contains("..") && !n.contains(':') && !n.starts_with(['/', '\\']);
    Some(dir.join(n)).filter(|r| ok && r.is_file()).map(|r| r.to_string_lossy().replace('/', std::path::MAIN_SEPARATOR_STR))
}

pub fn carpetas_de_steam(vdf: &str) -> Vec<String> {
    let mut v = Vec::new();
    for l in vdf.lines() {
        let trozos: Vec<&str> = l.trim().split('"').collect();
        if let ["", clave, _, valor, ..] = trozos[..] {
            if clave.eq_ignore_ascii_case("path") {
                v.push(valor.replace("\\\\", "\\"));
            }
        }
    }
    v
}

#[derive(Clone, PartialEq, Debug)]
pub struct Fondo {
    pub titulo: String,
    pub ruta: String,
    pub vista: String,
    pub tipo: Tipo,
}

#[derive(Clone, Default, Debug)]
pub struct Biblioteca {
    pub fondos: Vec<Fondo>,
    pub otros: usize,
}

#[derive(Clone, Debug)]
pub struct Fuente {
    pub nombre: String,
    pub carpeta: Option<String>,
    pub b: Biblioteca,
}

pub fn raices(steam: &Path) -> Vec<PathBuf> {
    let mut raices = vec![steam.to_path_buf()];
    if let Ok(t) = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
        for c in carpetas_de_steam(&t).into_iter().map(PathBuf::from) {
            let igual = |a: &Path, b: &Path| a.to_string_lossy().replace('/', "\\").eq_ignore_ascii_case(&b.to_string_lossy().replace('/', "\\"));
            if !raices.iter().any(|r| igual(r, &c)) {
                raices.push(c);
            }
        }
    }
    raices
}

pub fn buscar(steam: &Path) -> Biblioteca {
    let mut b = Biblioteca::default();
    for r in raices(steam) {
        let r = r.join("steamapps");
        for dir in [r.join("workshop/content").join(JUEGO), r.join("common/wallpaper_engine/projects/myprojects"), r.join("common/wallpaper_engine/projects/defaultprojects")] {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                anadir(&mut b, &e.path());
            }
        }
    }
    b.fondos.sort_by(|a, b| crate::reglas::natural(&a.titulo, &b.titulo));
    b
}

/// `LivelyInfo.json`. Games, programs and online content are skipped.
fn de_lively(dir: &Path) -> Option<Option<Fondo>> {
    let t = std::fs::read(dir.join("LivelyInfo.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(String::from_utf8_lossy(&t).trim_start_matches('\u{feff}')).ok()?;
    let t = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().trim();
    let tipo = match v.get("Type") {
        Some(n) if n.is_u64() => n.as_u64().unwrap_or(99),
        _ => ["", "web", "webaudio", "", "", "", "", "video", "gif", "", "", "picture"].iter().position(|n| !n.is_empty() && *n == t("Type")).unwrap_or(99) as u64,
    };
    let tipo = match tipo {
        1 | 2 => Tipo::Web,
        7 | 8 | 11 => Tipo::Video,
        _ => return Some(None),
    };
    let fuera = v.get("IsAbsolutePath").and_then(|x| x.as_bool()) == Some(true);
    let ruta = if fuera { Some(t("FileName").to_string()).filter(|r| !r.starts_with(['\\', '/']) && Path::new(r).is_file()) } else { dentro(dir, t("FileName")) };
    let vale = |r: &String| if tipo == Tipo::Web { es_de(r, &PAGINAS) } else { es_de(r, &MEDIOS) };
    let Some(ruta) = ruta.filter(vale) else { return Some(None) };
    let titulo = if t("Title").is_empty() { nombre_de(Path::new(&ruta)) } else { t("Title").into() };
    let vista = dentro(dir, t("Thumbnail")).or_else(|| dentro(dir, t("Preview"))).unwrap_or_else(|| ruta.clone());
    Some(Some(Fondo { titulo, vista, ruta, tipo }))
}

const MEDIOS: [&str; 14] = ["mp4", "m4v", "mov", "wmv", "avi", "mkv", "webm", "gif", "jpg", "jpeg", "png", "bmp", "webp", "jfif"];
const PAGINAS: [&str; 2] = ["html", "htm"];

fn es_de(r: &str, v: &[&str]) -> bool {
    Path::new(r).extension().is_some_and(|e| v.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

fn nombre_de(r: &Path) -> String {
    r.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn carpeta(dir: &Path) -> Biblioteca {
    const TOPE: usize = 400;
    fn mirar(b: &mut Biblioteca, dir: &Path, hondo: usize, quedan: &mut usize) {
        if dir.join("project.json").is_file() {
            return anadir(b, dir);
        }
        match de_lively(dir) {
            Some(Some(f)) => return b.fondos.push(f),
            Some(None) => return b.otros += 1,
            None => {}
        }
        let mut dentro = vec![];
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if *quedan == 0 || b.fondos.len() >= TOPE {
                return;
            }
            *quedan -= 1;
            let (r, Ok(t)) = (e.path(), e.file_type()) else { continue };
            if t.is_dir() {
                dentro.push(r);
            } else if es_de(&r.to_string_lossy(), &MEDIOS) {
                let ruta = r.to_string_lossy().into_owned();
                b.fondos.push(Fondo { titulo: nombre_de(&r), vista: ruta.clone(), ruta, tipo: Tipo::Video });
            }
        }
        if hondo > 0 {
            dentro.iter().for_each(|d| mirar(b, d, hondo - 1, quedan));
        }
    }
    let mut b = Biblioteca::default();
    mirar(&mut b, dir, 4, &mut 6000);
    b.fondos.sort_by(|a, b| crate::reglas::natural(&a.titulo, &b.titulo));
    b
}

pub fn lively(datos: &[PathBuf]) -> Biblioteca {
    let mut sitios: Vec<PathBuf> = vec![];
    for d in datos {
        let elegida = std::fs::read(d.join("Settings.json")).ok().and_then(|t| {
            let v: serde_json::Value = serde_json::from_str(String::from_utf8_lossy(&t).trim_start_matches('\u{feff}')).ok()?;
            Some(PathBuf::from(v.get("WallpaperDir")?.as_str()?))
        });
        for r in elegida.into_iter().chain([d.join("Library")]) {
            if !sitios.contains(&r) && r.is_dir() {
                sitios.push(r);
            }
        }
    }
    let mut b = Biblioteca::default();
    for s in sitios.iter().flat_map(|s| [s.join("wallpapers"), s.join("SaveData").join("wptmp")]) {
        for e in std::fs::read_dir(s).into_iter().flatten().flatten() {
            match de_lively(&e.path()) {
                Some(Some(f)) => b.fondos.push(f),
                Some(None) => b.otros += 1,
                None => {}
            }
        }
    }
    b.fondos.sort_by(|a, b| crate::reglas::natural(&a.titulo, &b.titulo));
    b
}

fn anadir(b: &mut Biblioteca, dir: &Path) {
    let Some(p) = std::fs::read(dir.join("project.json")).ok().and_then(|t| proyecto(&String::from_utf8_lossy(&t))) else { return };
    match p.tipo {
        Tipo::Otro => match variante(dir, &p) {
            Some(f) => b.fondos.push(f),
            None => b.otros += 1,
        },
        Tipo::Video | Tipo::Escena | Tipo::Web => {
            let escena = p.tipo == Tipo::Escena;
            let paquete = escena.then(|| dentro(dir, &Path::new(&p.archivo).with_extension("pkg").to_string_lossy())).flatten();
            let suelto = || dentro(dir, &p.archivo).filter(|r| !escena || es_escena(r));
            if let Some(ruta) = paquete.or_else(suelto) {
                let titulo = if p.titulo.is_empty() { p.archivo.clone() } else { p.titulo.clone() };
                b.fondos.push(Fondo { titulo, vista: dentro(dir, &p.vista).unwrap_or_else(|| ruta.clone()), ruta, tipo: p.tipo });
            }
        }
    }
}

fn variante(dir: &Path, p: &Proyecto) -> Option<Fondo> {
    let de = Some(&p.de).filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))?;
    let otra = dir.parent()?.join(de);
    let q = proyecto(&String::from_utf8_lossy(&std::fs::read(otra.join("project.json")).ok()?))?;
    dentro(&otra, &q.archivo).filter(|_| q.tipo == Tipo::Web)?;
    let ruta = dentro(dir, "project.json")?;
    let titulo = if p.titulo.is_empty() { q.titulo } else { p.titulo.clone() };
    Some(Fondo { titulo, vista: dentro(dir, &p.vista).or_else(|| dentro(&otra, &q.vista)).unwrap_or_else(|| ruta.clone()), ruta, tipo: Tipo::Web })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_proyectos() {
        let p = proyecto("\u{feff}{\"type\":\"Video\",\"file\":\"a b.mp4\",\"title\":\" Lluvia \",\"preview\":\"preview.gif\",\"general\":{\"x\":1}}").unwrap();
        assert_eq!((p.tipo, p.archivo.as_str(), p.titulo.as_str()), (Tipo::Video, "a b.mp4", "Lluvia"));
        assert_eq!(proyecto("{\"type\":\"scene\",\"file\":\"scene.json\"}").unwrap().tipo, Tipo::Escena);
        assert_eq!(proyecto("{\"title\":3}").unwrap().tipo, Tipo::Otro);
        assert!(proyecto("nada").is_none());
    }

    #[test]
    fn lee_los_fondos_puestos() {
        let t = r#"{"?installdirectory":"C:/x","yo":{"general":{"wallpaperconfig":{"layout":0,"selectedwallpapers":{"Monitor0":{"file":"D:/w/431960/7/scene.pkg"},"Monitor1":{"file":""}}}}}}"#;
        assert_eq!(puestos(t), ["D:\\w\\431960\\7\\scene.pkg"]);
        assert!(puestos("{}").is_empty() && puestos("nada").is_empty());
    }

    #[test]
    fn lee_carpetas_de_steam() {
        let t = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Juegos\"\n\t}\n}";
        assert_eq!(carpetas_de_steam(t), ["C:\\Program Files (x86)\\Steam", "D:\\Juegos"]);
    }

    #[test]
    fn lee_lively_y_otras_carpetas() {
        let s = std::env::temp_dir().join(format!("parcela-lively-{}", std::process::id()));
        let w = s.join("Lively Wallpaper/Library/wallpapers");
        let poner = |r: PathBuf, t: &str| {
            std::fs::create_dir_all(r.parent().unwrap()).unwrap();
            std::fs::write(r, t).unwrap();
        };
        for (n, json, archivo) in [
            ("a", r#"{"Title":"Lluvia","Type":1,"FileName":"index.html","Thumbnail":"t.jpg","Preview":"p.gif","IsAbsolutePath":false}"#, "index.html"),
            ("b", r#"{"Title":"","Type":7,"FileName":"mar.mp4"}"#, "mar.mp4"),
            ("c", r#"{"Title":"Juego","Type":5,"FileName":"juego.exe"}"#, "juego.exe"),
            ("d", r#"{"Title":"Fuera","Type":"video","FileName":"..\\b\\mar.mp4"}"#, "x.txt"),
            ("e", r#"{"Title":"Falso","Type":7,"FileName":"malo.exe"}"#, "malo.exe"),
        ] {
            poner(w.join(n).join("LivelyInfo.json"), json);
            poner(w.join(n).join(archivo), "x");
        }
        poner(w.join("a/t.jpg"), "x");
        let b = lively(&[s.join("no está"), s.join("Lively Wallpaper")]);
        assert_eq!(b.fondos.iter().map(|f| (f.titulo.as_str(), f.tipo)).collect::<Vec<_>>(), [("Lluvia", Tipo::Web), ("mar", Tipo::Video)]);
        assert!(b.fondos[0].vista.ends_with("t.jpg") && b.otros == 3);

        poner(s.join("mios/uno.MP4"), "x");
        poner(s.join("mios/notas.txt"), "x");
        poner(s.join("mios/dentro/dos.png"), "x");
        poner(s.join("mios/we/project.json"), r#"{"type":"web","file":"i.html","title":"We"}"#);
        poner(s.join("mios/we/i.html"), "x");
        poner(s.join("mios/we/pieza.png"), "x");
        let c = carpeta(&s.join("mios"));
        let toda = carpeta(&s);
        std::fs::remove_dir_all(&s).unwrap();
        assert_eq!(c.fondos.iter().map(|f| f.titulo.as_str()).collect::<Vec<_>>(), ["dos", "uno", "We"]);
        assert_eq!(toda.fondos.len(), 5, "también si se elige la de arriba");
    }

    #[test]
    fn busca_solo_lo_que_puede_reproducir() {
        let s = std::env::temp_dir().join(format!("parcela-steam-{}", std::process::id()));
        let w = s.join("steamapps/workshop/content/431960");
        let poner = |n: &str, json: &str, archivos: &[&str]| {
            std::fs::create_dir_all(w.join(n)).unwrap();
            std::fs::write(w.join(n).join("project.json"), json).unwrap();
            archivos.iter().for_each(|a| std::fs::write(w.join(n).join(a), "x").unwrap());
        };
        poner("1", r#"{"type":"video","file":"v.mp4","title":"Zorro","preview":"preview.jpg"}"#, &["v.mp4", "preview.jpg"]);
        poner("2", r#"{"type":"video","file":"v.webm","title":"Agua","preview":"falta.jpg"}"#, &["v.webm"]);
        poner("3", r#"{"type":"scene","file":"scene.json","title":"Montaña"}"#, &["scene.pkg"]);
        poner("7", r#"{"type":"scene","file":"scene.json","title":"Sin paquete"}"#, &[]);
        poner("10", r#"{"file":"techno.json","title":"Techno"}"#, &["techno.json"]);
        poner("8", r#"{"title":"Variante","dependency":"4"}"#, &[]);
        poner("4", r#"{"type":"web","file":"index.html","title":"Página"}"#, &["index.html"]);
        poner("9", r#"{"title":"De un vídeo","dependency":"1"}"#, &[]);
        poner("5", r#"{"type":"video","file":"../1/v.mp4","title":"Fuera"}"#, &[]);
        poner("6", r#"{"type":"video","file":"borrado.mp4","title":"Sin archivo"}"#, &[]);
        let b = buscar(&s);
        std::fs::remove_dir_all(&s).unwrap();
        assert_eq!(b.fondos.iter().map(|f| f.titulo.as_str()).collect::<Vec<_>>(), ["Agua", "Montaña", "Página", "Techno", "Variante", "Zorro"]);
        assert_eq!(b.fondos.iter().map(|f| f.tipo).collect::<Vec<_>>(), [Tipo::Video, Tipo::Escena, Tipo::Web, Tipo::Escena, Tipo::Web, Tipo::Video]);
        assert!(b.fondos[1].ruta.ends_with("scene.pkg") && b.fondos[3].ruta.ends_with("techno.json") && b.fondos[4].ruta.ends_with("project.json"));
        assert_eq!(b.fondos[0].vista, b.fondos[0].ruta);
        assert_eq!(b.otros, 1);
    }
}
