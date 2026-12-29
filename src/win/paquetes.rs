//! Presets: save, apply, export and import.

use super::util::*;
use super::{archivos, con, editar, iconos};
use crate::color::Color;
use crate::idioma::{t, tf};
use crate::modelo::{Config, Fondo};
use crate::paquete::{self, Paquete, Partes};
use std::path::{Path, PathBuf};
use windows::core::{s, w, HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{FILE_IN_CABINET_INFO_W, SPFILENOTIFY_FILEINCABINET};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

const COPIA: &str = "paquete.parcela";
const FONDO: &str = "fondo.toml";

fn carpeta() -> PathBuf {
    con(|a| a.dir.join("paquetes")).unwrap_or_default()
}

pub struct Preset {
    pub id: String,
    pub p: Paquete,
    pub fondo: Option<Fondo>,
    pub foto: String,
}

fn leer(dir: PathBuf) -> Option<Preset> {
    let mut p = paquete::indice(&std::fs::read(dir.join(COPIA)).ok()?)?;
    let id = dir.file_name()?.to_string_lossy().into_owned();
    if p.nombre.trim().is_empty() {
        p.nombre = id.clone();
    }
    let fondo: Option<Fondo> = std::fs::read_to_string(dir.join(FONDO)).ok().and_then(|t| toml::from_str(&t).ok());
    let foto = fondo.as_ref().filter(|f| f.activo && !f.archivo.is_empty()).map(|f| {
        let al_lado = |n: &str| Some(Path::new(&f.archivo).parent()?.join(n)).filter(|r| r.is_file());
        ["preview.jpg", "preview.png", "preview.gif"].iter().find_map(|n| al_lado(n)).map_or(f.archivo.clone(), |r| r.to_string_lossy().into_owned())
    });
    Some(Preset { id, p, fondo, foto: foto.unwrap_or_default() })
}

pub fn lista(dir: &Path) -> Vec<Preset> {
    let mut v: Vec<Preset> = std::fs::read_dir(dir.join("paquetes")).into_iter().flatten().flatten().filter_map(|e| leer(e.path())).collect();
    v.sort_by(|a, b| b.p.fecha.cmp(&a.p.fecha).then_with(|| a.p.nombre.to_lowercase().cmp(&b.p.nombre.to_lowercase())));
    v
}

fn limpio(n: &str) -> String {
    let n: String = n.chars().filter(|c| !c.is_control() && !"\\/:*?\"<>|".contains(*c)).take(60).collect();
    let n = n.trim().trim_matches('.').trim();
    if n.is_empty() { t("Mi preset").into() } else { n.into() }
}

fn dentro_de(d: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|r| r.is_file()).map(|r| r.to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn libre(base: &str, cogido: impl Fn(&str) -> bool) -> String {
    (1..).map(|n| if n == 1 { base.to_string() } else { format!("{base} {n}") }).find(|n| !cogido(n)).unwrap_or_default()
}

pub fn guardar(p: Partes, encima: Option<&str>) -> Option<String> {
    let c = con(|a| a.cfg.clone())?;
    let todos = carpeta();
    let (id, nombre) = match encima {
        Some(id) => (id.to_string(), leer(todos.join(id))?.p.nombre),
        None => {
            let hay = lista(todos.parent()?);
            let n = libre(t("Mi preset"), |n| todos.join(n).exists() || hay.iter().any(|x| x.p.nombre == n));
            (n.clone(), n)
        }
    };
    let b = paquete::empaquetar(&nombre, &super::fecha(true), &c, p, |r| std::fs::read(r).ok(), dentro_de);
    let dir = todos.join(&id);
    let hecho = sacar(&b, &dir).is_some() && {
        let _ = std::fs::remove_file(dir.join(FONDO));
        !p.fondo || toml::to_string(&c.fondo).is_ok_and(|t| std::fs::write(dir.join(FONDO), t).is_ok())
    };
    if !hecho {
        aviso("No se ha podido guardar", &dir.to_string_lossy());
        return None;
    }
    Some(id)
}

pub fn renombrar(id: &str, nombre: &str) {
    let r = carpeta().join(id).join(COPIA);
    let nombre: String = nombre.trim().chars().filter(|c| !c.is_control()).take(60).collect();
    if nombre.is_empty() {
        return;
    }
    if let Some(b) = std::fs::read(&r).ok().and_then(|b| paquete::retocar(&b, |p| p.nombre = nombre)) {
        let _ = std::fs::write(r, b);
    }
}

pub fn exportar(h: HWND, id: &str) {
    let dir = carpeta().join(id);
    let Some(p) = leer(dir.clone()) else { return };
    let Some(ruta) = archivos::guardar_como(h, "Exportar el preset", &limpio(&p.p.nombre), "Preset de Desktyle", paquete::EXTENSION) else { return };
    match std::fs::copy(dir.join(COPIA), &ruta) {
        Ok(_) => aviso("Preset exportado", &tf("Lo tienes en:\n{}", &[&ruta])),
        Err(e) => aviso("No se ha podido guardar", &e.to_string()),
    }
}

pub fn importar(h: HWND) {
    let tipos = "*.desktyle;*.parcela;*.zip;*.theme;*.themepack;*.deskthemepack;*.wba";
    let Some(r) = archivos::elegir_archivo(h, "Elige un preset o un tema", "Presets y temas", tipos) else { return };
    let puesto = match paquete::extension(&r).as_str() {
        "theme" => std::fs::read(&r).ok().map(|b| tema(&b, Path::new(&r))),
        "themepack" | "deskthemepack" => comprimido(&r),
        _ => std::fs::read(&r).ok().and_then(|b| traido(&b).or_else(|| piel(&b))),
    };
    terminar(puesto);
}

fn terminar(p: Option<Paquete>) {
    let que = p.as_ref().map(|p| p.partes()).unwrap_or(Partes::NINGUNA);
    let nombres = [(que.estilo, "Aspecto general"), (que.barras, "Barras y menús"), (que.ventanas, "Ventanas"), (que.cursores, "Cursores"), (que.iconos, "Iconos"), (que.sonidos, "Sonidos")];
    let v: Vec<&str> = nombres.iter().filter(|x| x.0).map(|x| t(x.1)).collect();
    let Some(p) = p.filter(|_| !v.is_empty()) else {
        return aviso("No se ha podido importar", "No lleva nada que Desktyle sepa usar.");
    };
    editar(|c: &mut Config| p.aplicar(c, Partes::default()));
    aviso("Preset puesto", &tf("Ha cambiado: {}.\n\nCon Ctrl + Z en Personalizar vuelve lo que tenías.", &[&v.join(", ")]));
}

fn traido(b: &[u8]) -> Option<Paquete> {
    let nombre = limpio(&paquete::indice(b)?.nombre);
    let b = paquete::retocar(b, |p| (p.nombre, p.fecha) = (nombre.clone(), super::fecha(true)))?;
    let todos = carpeta();
    sacar(&b, &todos.join(libre(&nombre, |n| todos.join(n).exists())))
}

fn sacar(b: &[u8], dir: &Path) -> Option<Paquete> {
    let (p, archivos) = paquete::desempaquetar(b, &dir.to_string_lossy())?;
    std::fs::create_dir_all(dir).ok()?;
    for (n, d) in archivos {
        let r = dir.join(n.replace('/', "\\"));
        std::fs::create_dir_all(r.parent()?).ok()?;
        std::fs::write(r, d).ok()?;
    }
    std::fs::write(dir.join(COPIA), b).ok()?;
    Some(p)
}

pub fn poner(id: &str) {
    let dir = carpeta().join(id);
    let fondo = leer(dir.clone()).and_then(|x| x.fondo).filter(|f| !f.activo || Path::new(&f.archivo).exists());
    let Some(p) = std::fs::read(dir.join(COPIA)).ok().and_then(|b| sacar(&b, &dir)) else {
        return aviso("Presets", "No lleva nada que Desktyle sepa usar.");
    };
    editar(|c: &mut Config| {
        p.aplicar(c, Partes::default());
        if let Some(f) = fondo {
            c.fondo = f;
        }
    });
}

pub fn quitar(h: HWND, nombre: &str) {
    archivos::operar(h, &[carpeta().join(nombre).to_string_lossy().into_owned()], archivos::Operacion::Reciclar);
}

fn tema(b: &[u8], archivo: &Path) -> Paquete {
    let mut p = paquete::de_tema(b);
    let dir = archivo.parent().unwrap_or(Path::new("")).to_path_buf();
    let ruta = |r: &String| -> Option<String> {
        let mut r = r.clone();
        while let Some((a, resto)) = r.split_once('%') {
            let (var, z) = resto.split_once('%')?;
            let v = if var.eq_ignore_ascii_case("ThemeDir") { format!("{}\\", dir.display()) } else { std::env::var(var).ok()? };
            r = format!("{a}{v}{z}");
        }
        let r = dir.join(r);
        (!r.to_string_lossy().starts_with("\\\\") && r.is_file()).then(|| r.to_string_lossy().into_owned())
    };
    if let Some(c) = &mut p.cursores {
        c.propios = c.propios.iter().filter_map(|(k, r)| Some((k.clone(), ruta(r)?))).collect();
    }
    if let Some(s) = &mut p.sonidos {
        s.eventos = s.eventos.iter().filter_map(|(k, r)| Some((k.clone(), ruta(r)?))).collect();
    }
    p.cursores = p.cursores.filter(|c| !c.propios.is_empty());
    p.sonidos = p.sonidos.filter(|s| !s.eventos.is_empty());
    p
}

fn comprimido(ruta: &str) -> Option<Paquete> {
    let nombre = limpio(&Path::new(ruta).file_stem()?.to_string_lossy());
    let dir = carpeta().join(nombre);
    std::fs::create_dir_all(&dir).ok()?;
    abrir_cab(ruta, &dir)?;
    let r = dentro_de(&dir.to_string_lossy()).into_iter().find(|r| paquete::extension(r) == "theme")?;
    Some(tema(&std::fs::read(&r).ok()?, Path::new(&r)))
}

/// The CAB library is loaded only when needed.
fn abrir_cab(cab: &str, dir: &Path) -> Option<()> {
    unsafe extern "system" fn uno(dir: *const core::ffi::c_void, aviso: u32, p1: usize, _: usize) -> u32 {
        const SACAR: u32 = 1;
        const SALTAR: u32 = 2;
        if aviso != SPFILENOTIFY_FILEINCABINET {
            return 0;
        }
        let i = &mut *(p1 as *mut FILE_IN_CABINET_INFO_W);
        let n = i.NameInCabinet.to_string().unwrap_or_default().replace('\\', "/");
        let vale = crate::zip::nombre_seguro(&n) && (paquete::se_puede_sacar(&n) || paquete::extension(&n) == "theme") && !matches!(paquete::extension(&n).as_str(), "jpg" | "jpeg" | "png" | "bmp");
        let r = (*(dir as *const PathBuf)).join(n.replace('/', "\\"));
        if !vale || r.as_os_str().len() > 255 || r.parent().is_none_or(|d| std::fs::create_dir_all(d).is_err()) {
            return SALTAR;
        }
        let mut destino = [0u16; 260];
        copiar_z(&mut destino, &r.to_string_lossy());
        i.FullTargetName = destino;
        SACAR
    }
    type Aviso = unsafe extern "system" fn(*const core::ffi::c_void, u32, usize, usize) -> u32;
    type Recorrer = unsafe extern "system" fn(PCWSTR, u32, Aviso, *const core::ffi::c_void) -> i32;
    unsafe {
        let m = LoadLibraryExW(w!("setupapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let f = GetProcAddress(m, s!("SetupIterateCabinetW")).map(|f| std::mem::transmute::<_, Recorrer>(f));
        let dir = dir.to_path_buf();
        let bien = f.is_some_and(|f| f(PCWSTR(HSTRING::from(cab).as_ptr()), 0, uno, (&dir as *const PathBuf).cast()) != 0);
        let _ = FreeLibrary(m);
        bien.then_some(())
    }
}

fn piel(b: &[u8]) -> Option<Paquete> {
    let p = paquete::de_piel(b)?;
    let de_imagen = || {
        let (n, d) = p.imagen.as_ref()?;
        let tmp = std::env::temp_dir().join(format!("parcela-piel.{}", paquete::extension(n)));
        std::fs::write(&tmp, d).ok()?;
        let img = iconos::imagen(&tmp.to_string_lossy(), 160);
        let _ = std::fs::remove_file(&tmp);
        let (mut s, mut n) = ([0u64; 3], 0);
        for p in img?.px.iter().filter(|p| **p >> 24 > 200 && **p & 0xFF_FFFF != 0xFF_00FF) {
            (0..3).for_each(|i| s[i] += (p >> (16 - 8 * i) & 255) as u64);
            n += 1;
        }
        (n > 0).then(|| Color((s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8))
    };
    let titulo = p.titulo.or_else(de_imagen)?;
    Some(Paquete { nombre: p.nombre.clone(), suelto: true, ventanas: Some(paquete::con_titulo(titulo, p.texto)), ..Default::default() })
}

pub fn cursores_de(h: HWND) {
    let Some(d) = archivos::elegir_carpeta(h) else { return };
    let v = paquete::repartir_cursores(&dentro_de(&d));
    if v.is_empty() {
        return aviso("Cursores", "No reconozco los nombres de los archivos. Elígelos uno a uno.");
    }
    editar(|c| {
        c.cursores.activo = true;
        c.cursores.propios = v;
    });
}
