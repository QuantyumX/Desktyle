//! Sorting rules: comma-separated categories (`@imagenes`), patterns (`*.pdf`) or words. `!` excludes.

use crate::idioma::t;
use crate::geometria::{reparto_inicial, Rect};
use crate::modelo::{Clase, FormaReloj, Parcela, TipoParcela, Widget};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Elemento {
    pub clave: String,
    pub ruta: String,
    pub nombre: String,
    pub archivo: String,
    pub carpeta: bool,
    pub juego: bool,
    pub modificado: u64,
}

impl Elemento {
    pub fn extension(&self) -> String {
        if self.carpeta || self.virtual_() {
            return String::new();
        }
        self.archivo.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
    }

    pub fn virtual_(&self) -> bool {
        self.ruta.starts_with("::{")
    }
}

pub const CATEGORIAS: &[(&str, &str, &[&str])] = &[
    ("juegos", "Juegos", &[]),
    ("programas", "Programas", &["lnk", "exe", "url", "appref-ms", "msi", "bat", "cmd", "ps1"]),
    ("carpetas", "Carpetas", &[]),
    ("documentos", "Documentos", &["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp", "epub", "tex"]),
    ("imagenes", "Imágenes", &["png", "jpg", "jpeg", "gif", "bmp", "webp", "svg", "heic", "avif", "tif", "tiff", "ico", "psd", "ai", "raw"]),
    ("multimedia", "Música y video", &["mp3", "wav", "flac", "ogg", "m4a", "aac", "mp4", "mkv", "avi", "mov", "webm", "wmv"]),
    ("comprimidos", "Comprimidos", &["zip", "rar", "7z", "tar", "gz", "xz", "bz2", "iso"]),
    ("codigo", "Código", &["rs", "py", "js", "ts", "jsx", "tsx", "html", "css", "json", "xml", "yml", "yaml", "toml", "c", "h", "cpp", "cs", "java", "go", "php", "sql", "sh", "ino", "ipynb", "dart", "kt"]),
    ("sistema", "Sistema", &[]),
];

pub fn normalizar(t: &str) -> String {
    t.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c => c,
        })
        .collect()
}

pub fn en_categoria(e: &Elemento, cat: &str) -> bool {
    match cat {
        "sistema" => e.virtual_(),
        "carpetas" => e.carpeta && !e.virtual_(),
        "juegos" => e.juego,
        _ => {
            let ext = e.extension();
            !ext.is_empty() && CATEGORIAS.iter().any(|(id, _, exts)| *id == cat && exts.contains(&ext.as_str()))
        }
    }
}

fn comodin(patron: &[char], texto: &[char]) -> bool {
    let (mut p, mut t) = (0, 0);
    let mut marca: Option<(usize, usize)> = None;
    while t < texto.len() {
        if p < patron.len() && patron[p] == '*' {
            marca = Some((p, t));
            p += 1;
        } else if p < patron.len() && (patron[p] == '?' || patron[p] == texto[t]) {
            p += 1;
            t += 1;
        } else if let Some((mp, mt)) = marca {
            p = mp + 1;
            t = mt + 1;
            marca = Some((mp, mt + 1));
        } else {
            return false;
        }
    }
    patron[p..].iter().all(|c| *c == '*')
}

fn termino(e: &Elemento, t: &str) -> bool {
    if let Some(cat) = t.strip_prefix('@') {
        return en_categoria(e, cat);
    }
    let nombre = normalizar(&e.archivo);
    if t.contains(['*', '?']) {
        comodin(&t.chars().collect::<Vec<_>>(), &nombre.chars().collect::<Vec<_>>())
    } else {
        nombre.contains(t) || normalizar(&e.nombre).contains(t)
    }
}

pub fn coincide(e: &Elemento, regla: &str) -> bool {
    let regla = normalizar(regla);
    let mut si = false;
    let mut hay_positivos = false;
    let mut hay_negativos = false;
    for t in regla.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if let Some(neg) = t.strip_prefix('!') {
            let neg = neg.trim();
            if neg.is_empty() {
                continue;
            }
            hay_negativos = true;
            if termino(e, neg) {
                return false;
            }
        } else {
            hay_positivos = true;
            si = si || termino(e, t);
        }
    }
    si || (hay_negativos && !hay_positivos)
}

/// Priority: placed by hand, extension rules, other rules, the default container, the first one.
pub fn repartir(elementos: &[Elemento], parcelas: &[Parcela]) -> Vec<Vec<usize>> {
    use std::collections::HashMap;
    let mut fijos: HashMap<&str, (usize, usize)> = HashMap::new();
    for (i, p) in parcelas.iter().enumerate().filter(|(_, p)| matches!(p.tipo, TipoParcela::Iconos | TipoParcela::Sueltos)) {
        for (pos, k) in p.elementos.iter().enumerate() {
            fijos.entry(k).or_insert((i, pos));
        }
    }
    let de_iconos = |p: &&(usize, &Parcela)| p.1.tipo == TipoParcela::Iconos;
    let lista: Vec<(usize, &Parcela)> = parcelas.iter().enumerate().collect();
    let resto = lista
        .iter()
        .filter(de_iconos)
        .find(|(_, p)| p.recibe_resto)
        .or_else(|| lista.iter().find(de_iconos))
        .map(|(i, _)| *i);

    let mut salida: Vec<Vec<(usize, usize)>> = vec![Vec::new(); parcelas.len()];
    for (n, e) in elementos.iter().enumerate() {
        let destino = fijos.get(e.clave.as_str()).copied().or_else(|| {
            lista
                .iter()
                .filter(de_iconos)
                .find(|(_, p)| pide_extension(e, &p.regla) && coincide(e, &p.regla))
                .or_else(|| lista.iter().filter(de_iconos).find(|(_, p)| coincide(e, &p.regla)))
                .map(|(i, _)| *i)
                .or(resto)
                .map(|i| (i, usize::MAX))
        });
        if let Some((i, pos)) = destino {
            salida[i].push((pos, n));
        }
    }
    salida
        .into_iter()
        .zip(parcelas)
        .map(|(mut v, p)| {
            let manual = p.orden == crate::modelo::Orden::Manual;
            v.sort_by(|a, b| {
                let c = if manual { a.0.cmp(&b.0) } else { std::cmp::Ordering::Equal };
                c.then_with(|| comparar(&elementos[a.1], &elementos[b.1], p.orden))
            });
            v.into_iter().map(|(_, n)| n).collect()
        })
        .collect()
}

fn clave_natural(t: &str) -> String {
    let mut s = String::new();
    let mut n = String::new();
    for c in normalizar(t).chars().chain(['\0']) {
        if c.is_ascii_digit() {
            n.push(c);
            continue;
        }
        if !n.is_empty() {
            s.push_str(&format!("{:0>20}", n.trim_start_matches('0')));
            n.clear();
        }
        s.push(c);
    }
    s
}

pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    clave_natural(a).cmp(&clave_natural(b))
}

pub fn comparar(a: &Elemento, b: &Elemento, orden: crate::modelo::Orden) -> std::cmp::Ordering {
    use crate::modelo::Orden::*;
    let base = || {
        (!a.virtual_(), !a.carpeta, clave_natural(&a.nombre)).cmp(&(!b.virtual_(), !b.carpeta, clave_natural(&b.nombre)))
    };
    match orden {
        Manual | Nombre => base(),
        Tipo => a.extension().cmp(&b.extension()).then_with(base),
        Reciente => b.modificado.cmp(&a.modificado).then_with(base),
    }
}

pub fn con_termino(regla: &str, termino: &str, poner: bool) -> String {
    let mut v: Vec<&str> = regla.split(',').map(str::trim).filter(|t| !t.is_empty() && *t != termino).collect();
    if poner {
        v.push(termino);
    }
    v.join(", ")
}

pub const TIPOS: &[(&str, &[&str])] = &[
    ("Word (.docx, .doc)", &["docx", "doc", "docm", "dotx"]),
    ("Excel (.xlsx, .xls)", &["xlsx", "xls", "xlsm", "xltx"]),
    ("PowerPoint (.pptx, .ppt)", &["pptx", "ppt", "ppsx", "pptm"]),
    ("Access (.accdb)", &["accdb", "mdb"]),
    ("PDF", &["pdf"]),
    ("TXT", &["txt"]),
    ("CSV", &["csv"]),
    ("JPG", &["jpg", "jpeg"]),
    ("PNG", &["png"]),
    ("MP3", &["mp3"]),
    ("MP4", &["mp4"]),
    ("ZIP", &["zip"]),
    ("RAR", &["rar"]),
    ("EXE", &["exe"]),
    ("Accesos directos (.lnk)", &["lnk"]),
];

fn solo_extension(t: &str) -> Option<&str> {
    t.strip_prefix("*.").filter(|e| es_extension(e))
}

fn es_extension(e: &str) -> bool {
    !e.is_empty() && e.chars().count() <= 20 && e.chars().all(|c| c.is_alphanumeric() || "_-+".contains(c))
}

pub fn extensiones_escritas(t: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for e in t.split([',', ';', ' ']).map(|e| e.trim().trim_start_matches('*').trim_start_matches('.').to_lowercase()) {
        if es_extension(&e) && !v.contains(&e) {
            v.push(e);
        }
    }
    v
}

pub fn con_extensiones(regla: &str, exts: &[impl AsRef<str>], poner: bool) -> String {
    exts.iter().fold(regla.to_string(), |r, e| con_termino(&r, &format!("*.{}", e.as_ref()), poner))
}

pub fn partes(regla: &str) -> (Vec<String>, Vec<String>, String) {
    let (mut cats, mut exts, mut libre) = (vec![], vec![], vec![]);
    for t in regla.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if t.starts_with('@') {
            cats.push(t.to_string());
        } else if let Some(e) = solo_extension(t) {
            exts.push(e.to_lowercase());
        } else {
            libre.push(t);
        }
    }
    (cats, exts, libre.join(", "))
}

pub fn unir(cats: &[String], exts: &[String], libre: &str) -> String {
    let exts = exts.iter().map(|e| format!("*.{e}"));
    let v: Vec<String> = cats.iter().cloned().chain(exts).chain(Some(libre.trim().to_string()).filter(|l| !l.is_empty())).collect();
    v.join(", ")
}

fn pide_extension(e: &Elemento, regla: &str) -> bool {
    let ext = e.extension();
    !ext.is_empty() && regla.split(',').filter_map(|t| solo_extension(t.trim())).any(|x| x.to_lowercase() == ext)
}

pub fn iniciales(elementos: &[Elemento], area: (i32, i32)) -> Vec<Parcela> {
    let mut libres: Vec<&Elemento> = elementos.iter().collect();
    let mut ps = Vec::new();
    for (id, nombre, _) in CATEGORIAS.iter().filter(|c| c.0 != "sistema") {
        let (si, no): (Vec<_>, Vec<_>) = libres.iter().partition(|e| en_categoria(e, id));
        if si.len() >= 2 && ps.len() < 7 {
            libres = no;
            ps.push(Parcela { nombre: t(nombre).to_string(), regla: format!("@{id}"), ..Default::default() });
        }
    }
    ps.push(Parcela { nombre: t("Bandeja").into(), recibe_resto: true, ..Default::default() });
    let mut sitios = reparto_inicial(ps.len(), area);
    let (w, h) = Clase::Reloj.tamano();
    if sitios.iter().all(|r| r.x >= w + 32 || r.y >= h + 32) {
        let widget = Some(Widget { reloj: FormaReloj::Agujas, ..Default::default() });
        ps.push(Parcela { nombre: t(Clase::Reloj.nombre()).into(), widget, ..Parcela::de_widget(Clase::Reloj) });
        sitios.push(Rect::new(16, 16, w, h));
    }
    for (i, (p, r)) in ps.iter_mut().zip(sitios).enumerate() {
        p.id = i as u32 + 1;
        (p.x, p.y, p.ancho, p.alto) = (r.x, r.y, r.w, r.h);
        p.area = [area.0, area.1];
    }
    ps
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::Orden;

    fn el(n: &str) -> Elemento {
        Elemento { clave: n.into(), ruta: format!("C:\\{n}"), nombre: n.into(), archivo: n.into(), ..Default::default() }
    }

    #[test]
    fn terminos() {
        assert!(coincide(&el("Informe.PDF"), "@documentos"));
        assert!(coincide(&el("Informe.PDF"), "*.pdf"));
        assert!(coincide(&el("Factura luz.txt"), "factura"));
        assert!(coincide(&el("Canción.mp3"), "cancion*"));
        assert!(!coincide(&el("a.pdf"), "@documentos, !a.*"));
        assert!(coincide(&el("b.pdf"), "!a.*"));
        assert!(!coincide(&el("b.pdf"), ""));
        assert!(!coincide(&el("b.pdf"), " , !"));
        assert!(!coincide(&el("nada.pdf"), "@inventada"));
        assert!(coincide(&el("aXbXc"), "a*b?c"));
        assert!(!coincide(&el("abc"), "a*bd"));
    }

    #[test]
    fn una_carpeta_con_punto_no_es_documento() {
        let mut e = el("copia.pdf");
        e.carpeta = true;
        assert!(!coincide(&e, "@documentos"));
        assert!(coincide(&e, "@carpetas"));
    }

    fn par(regla: &str, resto: bool, elementos: &[&str]) -> Parcela {
        Parcela { regla: regla.into(), recibe_resto: resto, elementos: elementos.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn reparto_no_pierde_ni_duplica() {
        let els = [el("a.pdf"), el("b.png"), el("c.raro"), el("d.pdf")];
        let ps = [par("@documentos", false, &[]), par("@imagenes", false, &["d.pdf", "d.pdf"]), par("", true, &["d.pdf"])];
        let r = repartir(&els, &ps);
        assert_eq!(r, vec![vec![0], vec![3, 1], vec![2]]);
    }

    #[test]
    fn sin_resto_va_a_la_primera_de_iconos() {
        let mut portal = par("@documentos", true, &["a.pdf"]);
        portal.tipo = TipoParcela::Carpeta;
        let r = repartir(&[el("a.pdf")], &[portal.clone(), par("", false, &[])]);
        assert_eq!(r, vec![vec![], vec![0]]);
        assert_eq!(repartir(&[el("a.pdf")], &[portal]), vec![Vec::<usize>::new()]);
    }

    #[test]
    fn ordenes() {
        let els = [el("b.txt"), el("a.zip"), el("c.pdf")];
        let mut p = par("", true, &["c.pdf"]);
        assert_eq!(repartir(&els, &[p.clone()])[0], vec![2, 1, 0]);
        p.orden = Orden::Nombre;
        assert_eq!(repartir(&els, &[p.clone()])[0], vec![1, 0, 2]);
        p.orden = Orden::Tipo;
        assert_eq!(repartir(&els, &[p])[0], vec![2, 0, 1]);
    }

    #[test]
    fn orden_natural() {
        let mut v = [el("doc 10.pdf"), el("doc 2.pdf"), el("Doc 1.pdf"), el("árbol"), el("doc")];
        v.sort_by(|a, b| comparar(a, b, Orden::Nombre));
        assert_eq!(v.map(|e| e.nombre), ["árbol", "doc", "Doc 1.pdf", "doc 2.pdf", "doc 10.pdf"]);
    }

    #[test]
    fn edicion_de_reglas() {
        assert_eq!(con_termino("@documentos, *.log", "@imagenes", true), "@documentos, *.log, @imagenes");
        assert_eq!(con_termino("@documentos, *.log", "@documentos", false), "*.log");
        let r = "@a, x*,@b , !y, *.PDF, !*.tmp, *.a?";
        let (c, e, l) = partes(r);
        assert_eq!((c.join(" "), e.join(" "), l.as_str()), ("@a @b".into(), "pdf".to_string(), "x*, !y, !*.tmp, *.a?"));
        assert_eq!(unir(&c, &e, &l), "@a, @b, *.pdf, x*, !y, !*.tmp, *.a?");
        assert_eq!(unir(&[], &[], " "), "");
    }

    #[test]
    fn extensiones() {
        assert_eq!(extensiones_escritas(".PSD, *.dwg ino;;psd, a/b, *, tar.gz"), ["psd", "dwg", "ino"]);
        let r = con_extensiones("@juegos", TIPOS[0].1, true);
        assert!(coincide(&el("Carta.DOCX"), &r) && !coincide(&el("Carta.pdf"), &r));
        assert_eq!(con_extensiones(&r, TIPOS[0].1, false), "@juegos");
        let todas: Vec<_> = TIPOS.iter().flat_map(|t| t.1).collect();
        assert_eq!(todas.iter().collect::<std::collections::HashSet<_>>().len(), todas.len());
    }

    #[test]
    fn la_extension_gana_a_la_categoria() {
        let els = [el("a.docx"), el("b.pdf"), el("borrador.docx")];
        let ps = [par("@documentos", true, &[]), par("*.docx, !borrador", false, &[])];
        assert_eq!(repartir(&els, &ps), vec![vec![1, 2], vec![0]]);
    }

    #[test]
    fn primer_arranque() {
        let mut j = el("Hades.url");
        j.juego = true;
        let mut k = el("Celeste.lnk");
        k.juego = true;
        let els = [j, k, el("Word.lnk"), el("a.pdf"), el("b.pdf"), el("raro.xyz")];
        let ps = iniciales(&els, (1920, 1040));
        let nombres: Vec<_> = ps.iter().map(|p| p.nombre.as_str()).collect();
        assert_eq!(nombres, ["Juegos", "Documentos", "Bandeja", "Reloj"]);
        assert_eq!(repartir(&els, &ps).iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 2, 0]);
        assert_eq!(iniciales(&[], (1920, 1040)).len(), 2);
    }
}
