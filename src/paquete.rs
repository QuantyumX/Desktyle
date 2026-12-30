//! Presets: a ZIP with `paquete.toml` and its files. Also reads Windows themes and WindowBlinds skins.

use crate::color::Color;
use crate::modelo::*;
use crate::{sonidos, zip};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const EXTENSION: &str = "desktyle";
const INDICE: &str = "paquete.toml";
const VALEN: [&str; 8] = ["cur", "ani", "ico", "png", "jpg", "jpeg", "bmp", "wav"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Paquete {
    pub nombre: String,
    pub autor: String,
    pub fecha: String,
    #[serde(skip)]
    pub suelto: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estilo: Option<Estilo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ventanas: Option<Ventanas>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursores: Option<Cursores>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iconos: Option<Iconos>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sonidos: Option<Sonidos>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tono: Option<Tono>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub barras: Option<Barras>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Tono {
    pub modo: Modo,
    pub realce: Realce,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Barras {
    pub tareas: Tareas,
    pub barra: Barra,
    pub inicio: Inicio,
    pub dock: Dock,
    pub emergente: Emergente,
}

impl Barras {
    fn de(c: &Config) -> Barras {
        Barras { tareas: c.tareas.clone(), barra: c.barra.clone(), inicio: c.inicio.clone(), dock: c.dock.clone(), emergente: c.emergente.clone() }
    }

    fn con_lo_de(self, otras: Barras) -> Barras {
        let (t, i, d, b) = (otras.tareas, otras.inicio, otras.dock, otras.barra.boton);
        let boton = BotonInicio { avanzado: b.avanzado, archivo: if self.barra.boton.archivo.is_empty() { b.archivo } else { self.barra.boton.archivo.clone() }, ..self.barra.boton.clone() };
        Barras {
            tareas: Tareas { fijados: t.fijados, orden: t.orden, estrenado: t.estrenado, como_windows: t.como_windows, ..self.tareas },
            barra: Barra { boton, ..self.barra },
            inicio: Inicio { fijadas: i.fijadas, usos: i.usos, ultimas: i.ultimas, estrenado: i.estrenado, atajo: i.atajo, ..self.inicio },
            dock: Dock { fijados: d.fijados, estrenado: d.estrenado, ..self.dock },
            emergente: Emergente {
                sitios: otras.emergente.sitios,
                avisos: Avisos { de_teclas: DeTeclas { sitio: otras.emergente.avisos.de_teclas.sitio, ..self.emergente.avisos.de_teclas }, sitio: otras.emergente.avisos.sitio, de_windows: otras.emergente.avisos.de_windows, ..self.emergente.avisos },
                ..self.emergente
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Partes {
    pub estilo: bool,
    pub ventanas: bool,
    pub cursores: bool,
    pub iconos: bool,
    pub sonidos: bool,
    pub barras: bool,
    pub fondo: bool,
}

impl Partes {
    pub const NINGUNA: Partes = Partes { estilo: false, ventanas: false, cursores: false, iconos: false, sonidos: false, barras: false, fondo: false };
}

impl Default for Partes {
    fn default() -> Self {
        Partes { estilo: true, ventanas: true, cursores: true, iconos: true, sonidos: true, barras: true, fondo: true }
    }
}

pub fn extension(n: &str) -> String {
    n.rsplit(['/', '\\']).next().and_then(|n| n.rsplit_once('.')).map(|x| x.1.to_lowercase()).unwrap_or_default()
}

pub fn se_puede_sacar(n: &str) -> bool {
    zip::nombre_seguro(n) && VALEN.contains(&extension(n).as_str())
}

pub fn empaquetar(nombre: &str, fecha: &str, c: &Config, p: Partes, leer: impl Fn(&str) -> Option<Vec<u8>>, listar: impl Fn(&str) -> Vec<String>) -> Vec<u8> {
    let mut archivos = vec![];
    let mut meter = |carpeta: &str, base: &str, ruta: &str| -> Option<String> {
        let n = format!("{carpeta}/{base}.{}", extension(ruta));
        archivos.push((n.clone(), leer(ruta).filter(|_| se_puede_sacar(&n))?));
        Some(n)
    };
    let mut q = Paquete { nombre: nombre.into(), fecha: fecha.into(), ..Default::default() };
    if p.estilo {
        q.estilo = Some(c.estilo.clone());
        q.tono = Some(Tono { modo: c.general.modo, realce: c.general.realce });
    }
    q.ventanas = p.ventanas.then(|| Ventanas { excepto: String::new(), ..c.ventanas.clone() });
    if p.barras {
        let mut x = Barras::de(c).con_lo_de(Barras::default());
        let b = &mut x.barra.boton;
        let suya = (b.icono == IconoInicio::Archivo).then(|| meter("inicio", "boton", &b.archivo)).flatten();
        if b.icono == IconoInicio::Archivo && suya.is_none() {
            b.icono = IconoInicio::Ventana;
        }
        b.archivo = suya.unwrap_or_default();
        q.barras = Some(x);
    }
    if p.cursores {
        let mut x = c.cursores.clone();
        x.propios = x.propios.iter().filter_map(|(k, r)| Some((k.clone(), meter("cursores", k, r)?))).collect();
        q.cursores = Some(x);
    }
    if p.sonidos {
        let mut x = c.sonidos.clone();
        x.eventos = x.eventos.iter().filter_map(|(k, r)| Some((k.clone(), if r.is_empty() { String::new() } else { meter("sonidos", k, r)? }))).collect();
        q.sonidos = Some(x);
    }
    if p.iconos {
        let mut x = c.iconos.clone();
        x.propios.clear();
        if !x.carpeta.is_empty() {
            for r in listar(&x.carpeta) {
                let n = r.rsplit(['/', '\\']).next().unwrap_or(&r);
                meter("iconos", n.rsplit_once('.').map_or(n, |n| n.0), &r);
            }
            x.carpeta = "iconos".into();
        }
        q.iconos = Some(x);
    }
    archivos.insert(0, (INDICE.into(), q.texto()));
    zip::escribir(&archivos)
}

fn leer_indice(b: &[u8]) -> Option<Paquete> {
    toml::from_str(std::str::from_utf8(b).ok()?.trim_start_matches('\u{feff}')).ok()
}

pub fn indice(b: &[u8]) -> Option<Paquete> {
    leer_indice(&zip::leer_los(b, |n| n == INDICE)?.first()?.1)
}

pub fn retocar(b: &[u8], f: impl FnOnce(&mut Paquete)) -> Option<Vec<u8>> {
    let mut todo = zip::leer(b)?;
    let i = todo.iter_mut().find(|x| x.0 == INDICE)?;
    let mut p = leer_indice(&i.1)?;
    f(&mut p);
    i.1 = p.texto();
    Some(zip::escribir(&todo))
}

pub fn desempaquetar(b: &[u8], dir: &str) -> Option<(Paquete, Vec<(String, Vec<u8>)>)> {
    let todo = zip::leer(b)?;
    let indice = todo.iter().find(|x| x.0 == INDICE)?;
    let mut p = leer_indice(&indice.1)?;
    let archivos: Vec<_> = todo.into_iter().filter(|x| se_puede_sacar(&x.0)).collect();
    let hay = |n: &str| archivos.iter().any(|x| x.0 == n);
    let aqui = |n: &str| format!("{dir}\\{}", n.replace('/', "\\"));
    if let Some(c) = &mut p.cursores {
        c.propios = c.propios.iter().filter(|x| hay(x.1)).map(|(k, n)| (k.clone(), aqui(n))).collect();
    }
    if let Some(s) = &mut p.sonidos {
        s.eventos = s.eventos.iter().filter(|x| x.1.is_empty() || hay(x.1)).map(|(k, n)| (k.clone(), if n.is_empty() { String::new() } else { aqui(n) })).collect();
    }
    if let Some(i) = &mut p.iconos {
        i.propios.clear();
        i.carpeta = if archivos.iter().any(|x| x.0.starts_with("iconos/")) { aqui("iconos") } else { String::new() };
    }
    if let Some(x) = p.barras.take() {
        let mut x = x.con_lo_de(Barras::default());
        let b = &mut x.barra.boton;
        b.archivo = if hay(&b.archivo) { aqui(&b.archivo) } else { String::new() };
        if b.icono == IconoInicio::Archivo && b.archivo.is_empty() {
            b.icono = IconoInicio::Ventana;
        }
        p.barras = Some(x);
    }
    Some((p, archivos))
}

impl Paquete {
    fn texto(&self) -> Vec<u8> {
        let indice = toml::to_string_pretty(self).unwrap_or_default();
        format!("# Preset de Desktyle. Es un ZIP: se puede abrir, cambiar y volver a cerrar.\n\n{indice}").into_bytes()
    }

    pub fn puesto(&self, c: &Config) -> bool {
        let sin_archivo = |mut b: Barras| {
            b.barra.boton.archivo.clear();
            b
        };
        let igual = |e: &Estilo| {
            let mut e = e.clone();
            if e.icono_de_windows {
                e.icono = c.estilo.icono;
            }
            if c.general.realce != Realce::Propio {
                e.acento = c.estilo.acento;
            }
            e == c.estilo
        };
        let algo = self.estilo.is_some() || self.ventanas.is_some() || self.barras.is_some();
        algo && self.estilo.as_ref().is_none_or(igual)
            && self.tono.as_ref().is_none_or(|t| (t.modo, t.realce) == (c.general.modo, c.general.realce))
            && self.ventanas.as_ref().is_none_or(|v| Ventanas { excepto: c.ventanas.excepto.clone(), ..v.clone() } == c.ventanas)
            && self.barras.as_ref().is_none_or(|b| sin_archivo(b.clone().con_lo_de(Barras::de(c))) == sin_archivo(Barras::de(c)))
    }

    pub fn aplicar(mut self, c: &mut Config, p: Partes) {
        if self.suelto {
            self.ventanas = self.ventanas.map(|v| Ventanas { vestido: v.vestido, ..c.ventanas.clone() });
            self.cursores = self.cursores.map(|x| Cursores { activo: true, propios: x.propios, ..c.cursores.clone() });
            self.sonidos = self.sonidos.map(|x| {
                let mut eventos = c.sonidos.eventos.clone();
                eventos.extend(x.eventos);
                Sonidos { activo: true, eventos }
            });
        }
        if let Some(e) = self.estilo.filter(|_| p.estilo) {
            c.estilo = e;
        }
        if let Some(t) = self.tono.filter(|_| p.estilo) {
            (c.general.modo, c.general.realce) = (t.modo, t.realce);
        }
        if let Some(b) = self.barras.filter(|_| p.barras) {
            let b = b.con_lo_de(Barras::de(c));
            (c.tareas, c.barra, c.inicio, c.dock, c.emergente) = (b.tareas, b.barra, b.inicio, b.dock, b.emergente);
        }
        if let Some(v) = self.ventanas.filter(|_| p.ventanas) {
            c.ventanas = Ventanas { excepto: std::mem::take(&mut c.ventanas.excepto), ..v };
        }
        if let Some(x) = self.cursores.filter(|_| p.cursores) {
            c.cursores = x;
        }
        if let Some(i) = self.iconos.filter(|_| p.iconos) {
            c.iconos = Iconos { propios: std::mem::take(&mut c.iconos.propios), ..i };
        }
        if let Some(s) = self.sonidos.filter(|_| p.sonidos) {
            c.sonidos = s;
        }
    }

    pub fn partes(&self) -> Partes {
        Partes { estilo: self.estilo.is_some(), ventanas: self.ventanas.is_some(), cursores: self.cursores.is_some(), iconos: self.iconos.is_some(), sonidos: self.sonidos.is_some(), barras: self.barras.is_some(), fondo: false }
    }
}

type Ini = BTreeMap<(String, String), String>;

pub fn ini(b: &[u8]) -> Ini {
    let t = match b {
        [0xFF, 0xFE, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => std::str::from_utf8(b).map_or_else(|_| b.iter().map(|c| *c as char).collect(), String::from),
    };
    let mut seccion = String::new();
    let mut v = Ini::new();
    for l in t.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.starts_with(';')) {
        if let Some(s) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            seccion = s.trim().to_lowercase();
        } else if let Some((k, x)) = l.split_once('=') {
            v.insert((seccion.clone(), k.trim().to_lowercase()), x.trim().trim_matches('"').to_string());
        }
    }
    v
}

const CURSORES: [(&str, &str); 14] = [
    ("arrow", "flecha"), ("ibeam", "texto"), ("wait", "espera"), ("crosshair", "cruz"), ("uparrow", "arriba"), ("sizenwse", "nwse"), ("sizenesw", "nesw"),
    ("sizewe", "lados"), ("sizens", "vertical"), ("sizeall", "todos"), ("no", "prohibido"), ("hand", "mano"), ("appstarting", "trabajando"), ("help", "ayuda"),
];

pub fn repartir_cursores(rutas: &[String]) -> BTreeMap<String, String> {
    const PISTAS: [(&str, &[&str]); 14] = [
        ("nwse", &["nwse", "dgn1", "diagonal1", "diagonalresize1"]),
        ("nesw", &["nesw", "dgn2", "diagonal2", "diagonalresize2"]),
        ("trabajando", &["appstarting", "working", "work", "background", "progress", "trabajando"]),
        ("espera", &["wait", "busy", "loading", "espera", "ocupado"]),
        ("prohibido", &["unavailable", "unavail", "forbidden", "sizeno", "no", "prohibido"]),
        ("ayuda", &["help", "question", "ayuda"]),
        ("mano", &["link", "hand", "mano", "enlace"]),
        ("texto", &["text", "ibeam", "beam", "texto"]),
        ("cruz", &["precision", "cross", "crosshair", "cruz"]),
        ("vertical", &["vertical", "vert", "sizens", "ns"]),
        ("lados", &["horizontal", "horz", "sizewe", "ew", "we"]),
        ("todos", &["move", "sizeall", "mover"]),
        ("arriba", &["alternate", "up", "uparrow", "alterno"]),
        ("flecha", &["normal", "arrow", "pointer", "default", "flecha"]),
    ];
    let mut v = BTreeMap::new();
    for r in rutas.iter().filter(|r| matches!(extension(r).as_str(), "cur" | "ani")) {
        let n = r.rsplit(['/', '\\']).next().unwrap_or(r).rsplit_once('.').map_or("", |n| n.0).to_lowercase();
        let junto: String = n.chars().filter(|c| c.is_alphanumeric()).collect();
        let palabras: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).collect();
        let es = |p: &&str| palabras.contains(p) || junto == **p || p.len() > 3 && junto.contains(*p);
        if let Some((cual, _)) = PISTAS.iter().find(|x| x.1.iter().any(|p| es(p))) {
            v.entry(cual.to_string()).or_insert_with(|| r.clone());
        }
    }
    v
}

pub fn de_tema(b: &[u8]) -> Paquete {
    let v = ini(b);
    let de = |s: &str, k: &str| v.get(&(s.to_lowercase(), k.to_string())).filter(|x| !x.is_empty()).cloned();
    let propios: BTreeMap<String, String> = CURSORES.iter().filter_map(|(w, n)| Some((n.to_string(), de("control panel\\cursors", w)?))).collect();
    let eventos: BTreeMap<String, String> = sonidos::EVENTOS.iter().filter_map(|(k, _, n)| Some((n.to_string(), de(&format!("appevents\\schemes\\apps\\{k}"), "defaultvalue")?))).collect();
    let color = de("visualstyles", "colorizationcolor").and_then(|x| u32::from_str_radix(x.trim_start_matches("0x").trim_start_matches("0X"), 16).ok());
    Paquete {
        suelto: true,
        nombre: de("theme", "displayname").filter(|n| !n.starts_with('@')).unwrap_or_default(),
        ventanas: color.map(|c| con_titulo(Color((c >> 16) as u8, (c >> 8) as u8, c as u8), None)),
        cursores: (!propios.is_empty()).then(|| Cursores { activo: true, propios, ..Default::default() }),
        sonidos: (!eventos.is_empty()).then_some(Sonidos { activo: true, eventos }),
        ..Default::default()
    }
}

pub fn con_titulo(titulo: Color, texto: Option<Color>) -> Ventanas {
    let gris = Color(110, 114, 124);
    let vestido = Vestido { activo: true, titulo, texto: texto.unwrap_or(titulo.contraste()), titulo_detras: titulo.mezcla(gris, 0.45), texto_detras: titulo.mezcla(gris, 0.45).contraste().mezcla(gris, 0.3), ..Default::default() };
    Ventanas { vestido, ..Default::default() }
}

pub struct Piel {
    pub nombre: String,
    pub titulo: Option<Color>,
    pub texto: Option<Color>,
    pub imagen: Option<(String, Vec<u8>)>,
}

pub fn de_piel(b: &[u8]) -> Option<Piel> {
    let todo = zip::leer(b)?;
    let uis: Vec<(&String, Ini)> = todo.iter().filter(|x| extension(&x.0) == "uis").map(|x| (&x.0, ini(&x.1))).collect();
    let (nombre, _) = uis.first()?;
    let nombre = nombre.rsplit('/').next().unwrap_or_default().trim_end_matches(".uis").to_string();
    let de = |k: &str| uis.iter().flat_map(|u| &u.1).find(|((_, c), x)| c == k && !x.is_empty()).map(|x| x.1.clone());
    let color = |k: &str| {
        let v: Vec<u8> = de(k)?.split_whitespace().map_while(|n| n.parse().ok()).collect();
        (v.len() == 3).then(|| Color(v[0], v[1], v[2]))
    };
    let base = |n: &str| n.replace('\\', "/").rsplit('/').next().unwrap_or_default().to_lowercase();
    let imagen = |n: &str| todo.iter().find(|x| base(&x.0) == base(n) && se_puede_sacar(&x.0)).cloned();
    let declarada = uis.iter().flat_map(|u| &u.1).filter(|((_, k), _)| k == "activetitle" || k == "top").find_map(|x| imagen(x.1));
    let parecida = || todo.iter().find(|x| se_puede_sacar(&x.0) && ["title", "caption", "top"].iter().any(|p| base(&x.0).contains(p))).cloned();
    Some(Piel { nombre, titulo: color("activetitle"), texto: color("titletext").or_else(|| color("activetext")), imagen: declarada.or_else(parecida) })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ejemplo() -> Config {
        let mut c = Config::default();
        c.ventanas.abrir.movimiento = Movimiento::Subir;
        c.ventanas.excepto = "mio".into();
        c.cursores.propios.insert("flecha".into(), "C:\\x\\a.cur".into());
        c.cursores.propios.insert("mano".into(), "C:\\x\\no-esta.ani".into());
        c.sonidos.eventos = BTreeMap::from([("abrir".into(), "C:\\x\\Pop.WAV".into()), ("cerrar".into(), String::new()), ("error".into(), "C:\\x\\malo.exe".into())]);
        c.iconos.carpeta = "C:\\pack".into();
        c.iconos.propios.insert("tesis.pdf".into(), "C:\\privado.png".into());
        c
    }

    #[test]
    fn exportar_e_importar() {
        let c = ejemplo();
        let leer = |r: &str| (!r.contains("no-esta")).then(|| r.as_bytes().to_vec());
        let b = empaquetar("Mío", "", &c, Partes { estilo: false, ..Default::default() }, leer, |_| vec!["C:\\pack\\Chrome.png".into(), "C:\\pack\\leeme.txt".into()]);
        let (p, archivos) = desempaquetar(&b, "D:\\p").unwrap();
        assert_eq!((p.nombre.as_str(), p.estilo.is_none(), p.partes().sonidos), ("Mío", true, true));
        let nombres: Vec<&str> = archivos.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(nombres, ["cursores/flecha.cur", "sonidos/abrir.wav", "iconos/Chrome.png"], "ni lo que falta ni lo que no vale");
        let mut otra = Config::default();
        otra.ventanas.excepto = "suyo".into();
        otra.iconos.propios.insert("a".into(), "b".into());
        let estilo = otra.estilo.clone();
        p.aplicar(&mut otra, Partes::default());
        assert_eq!(otra.estilo, estilo);
        assert_eq!((otra.ventanas.abrir.movimiento, otra.ventanas.excepto.as_str()), (Movimiento::Subir, "suyo"));
        assert_eq!(otra.cursores.propios, BTreeMap::from([("flecha".into(), "D:\\p\\cursores\\flecha.cur".into())]));
        assert_eq!(otra.sonidos.eventos, BTreeMap::from([("abrir".into(), "D:\\p\\sonidos\\abrir.wav".into()), ("cerrar".into(), String::new())]));
        assert_eq!((otra.iconos.carpeta.as_str(), otra.iconos.propios.len()), ("D:\\p\\iconos", 1));
        assert!(!String::from_utf8_lossy(&zip::leer(&b).unwrap()[0].1).contains("tesis"), "no salen nombres de archivos propios");
    }

    #[test]
    fn preset_completo() {
        let fijado = |n: &str| Fijado { nombre: n.into(), ..Default::default() };
        let mut c = ejemplo();
        c.estilo.redondeo = 3;
        (c.general.modo, c.tareas.activo, c.tareas.icono, c.dock.activo) = (Modo::Claro, true, 30, true);
        c.tareas.fijados.push(fijado("banco"));
        c.dock.fijados.push(fijado("banco"));
        c.inicio.usos.insert("banco".into(), 3);
        c.inicio.ultimas.insert("banco".into(), 3);
        c.inicio.atajo = "Ctrl+B".into();
        (c.barra.boton.icono, c.barra.boton.archivo, c.barra.boton.avanzado) = (IconoInicio::Archivo, "C:\\privado\\logo.png".into(), true);
        let b = empaquetar("Uno", "2026-12-28 18.05.00", &c, Partes::default(), |r| Some(r.as_bytes().to_vec()), |_| vec![]);
        let i = indice(&b).unwrap();
        let texto = String::from_utf8(i.texto()).unwrap();
        assert!(!["banco", "privado", "mio", "Ctrl+B"].iter().any(|n| texto.contains(n)), "nada personal: {texto}");
        assert!(i.puesto(&c), "recién guardado es el que está puesto");

        let mut otra = Config::default();
        otra.tareas.fijados.push(fijado("juego"));
        otra.inicio.atajo = "Ctrl+J".into();
        assert!(!i.puesto(&otra));
        let (p, archivos) = desempaquetar(&b, "D:\\p").unwrap();
        assert!(archivos.iter().any(|x| x.0 == "inicio/boton.png"));
        p.clone().aplicar(&mut otra, Partes::default());
        assert!(p.puesto(&otra));
        assert_eq!((otra.estilo.redondeo, otra.general.modo, otra.tareas.activo, otra.tareas.icono, otra.dock.activo), (3, Modo::Claro, true, 30, true));
        assert_eq!((otra.tareas.fijados.len(), otra.tareas.fijados[0].nombre.as_str(), otra.inicio.atajo.as_str(), otra.dock.fijados.len()), (1, "juego", "Ctrl+J", 0));
        assert_eq!((otra.barra.boton.archivo.as_str(), otra.barra.boton.avanzado), ("D:\\p\\inicio\\boton.png", false));

        let b = retocar(&b, |p| p.nombre = "Dos".into()).unwrap();
        let (q, de_dos) = desempaquetar(&b, "D:\\p").unwrap();
        assert_eq!((q.nombre.as_str(), q.fecha.as_str(), de_dos), ("Dos", "2026-12-28 18.05.00", archivos));
        assert_eq!(Paquete { nombre: "Uno".into(), ..q }, p);
    }

    #[test]
    fn un_paquete_no_apunta_fuera() {
        let malo = "[cursores.propios]\nflecha = \"C:/Windows/x.cur\"\n[sonidos.eventos]\nabrir = \"//servidor/x.wav\"\n[iconos]\ncarpeta = \"//servidor/x\"\n[barras.barra.boton]\nicono = \"archivo\"\navanzado = true\narchivo = \"//servidor/x.png\"\n[[barras.dock.fijados]]\nruta = \"//servidor/x.exe\"\n";
        let b = zip::escribir(&[(INDICE.into(), malo.into()), ("a.exe".into(), vec![1])]);
        let (p, archivos) = desempaquetar(&b, "D:\\p").unwrap();
        let x = p.barras.unwrap();
        assert_eq!((x.barra.boton.archivo.as_str(), x.barra.boton.icono, x.barra.boton.avanzado, x.dock.fijados.len()), ("", IconoInicio::Ventana, false, 0));
        assert!(archivos.is_empty() && p.cursores.unwrap().propios.is_empty() && p.sonidos.unwrap().eventos.is_empty() && p.iconos.unwrap().carpeta.is_empty());
        assert!(desempaquetar(&zip::escribir(&[]), "D:").is_none() && desempaquetar(b"nada", "D:").is_none());
    }

    #[test]
    fn tema_de_windows() {
        let t = "; hola\r\n[Theme]\r\nDisplayName=Mar\r\n[Control Panel\\Cursors]\r\nArrow=%SystemRoot%\\cursors\\a.cur\r\nHand=\r\n[AppEvents\\Schemes\\Apps\\.Default\\SystemExclamation]\r\nDefaultValue=%WinDir%\\media\\chord.wav\r\n[VisualStyles]\r\nColorizationColor=0XC40078D7\r\n";
        let u: Vec<u8> = [0xFF, 0xFE].into_iter().chain(t.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        for b in [t.as_bytes().to_vec(), u] {
            let p = de_tema(&b);
            assert_eq!(p.nombre, "Mar");
            let mut c = ejemplo();
            p.clone().aplicar(&mut c, Partes::default());
            assert_eq!((c.ventanas.abrir.movimiento, c.sonidos.eventos.len(), c.ventanas.vestido.activo), (Movimiento::Subir, 4, true), "lo demás se queda");
            assert_eq!(p.cursores.unwrap().propios, BTreeMap::from([("flecha".into(), "%SystemRoot%\\cursors\\a.cur".into())]));
            assert_eq!(p.sonidos.unwrap().eventos, BTreeMap::from([("advertencia".into(), "%WinDir%\\media\\chord.wav".into())]));
            assert_eq!(p.ventanas.unwrap().vestido.titulo, Color(0, 120, 215));
        }
        assert_eq!(de_tema(b"[Theme]").partes(), Partes::NINGUNA);
    }

    #[test]
    fn carpeta_de_cursores() {
        let n = ["Normal Select.cur", "Link Select.ani", "Busy.ani", "Working in Background.ani", "Diagonal Resize 1.cur", "Vertical Resize.cur", "Unavailable.cur", "Text Select.cur", "Leeme.txt", "Move.cur", "raro.cur"];
        let v = repartir_cursores(&n.map(|n| format!("C:\\c\\{n}")));
        let r = |k: &str| v.get(k).map(|r| r.rsplit('\\').next().unwrap());
        assert_eq!((r("flecha"), r("mano"), r("espera"), r("trabajando")), (Some(n[0]), Some(n[1]), Some(n[2]), Some(n[3])));
        assert_eq!((r("nwse"), r("vertical"), r("prohibido"), r("texto"), r("todos")), (Some(n[4]), Some(n[5]), Some(n[6]), Some(n[7]), Some(n[9])));
        assert_eq!(v.len(), 9);
        assert_eq!(repartir_cursores(&["C:/c/no.cur".into(), "C:/c/arrow.cur".into()]).len(), 2);
    }

    #[test]
    fn piel_de_windowblinds() {
        let uis = "[TitlebarSkin]\nActiveTitle=Mar\\arriba.bmp\n[Colours]\nTitleText=255 250 240\n";
        let b = zip::escribir(&[("Mar.uis".into(), uis.into()), ("Mar/Arriba.bmp".into(), vec![7])]);
        let p = de_piel(&b).unwrap();
        assert_eq!((p.nombre.as_str(), p.titulo, p.texto, p.imagen), ("Mar", None, Some(Color(255, 250, 240)), Some(("Mar/Arriba.bmp".into(), vec![7]))));
        assert!(de_piel(&zip::escribir(&[("a.txt".into(), vec![])])).is_none());
    }
}
