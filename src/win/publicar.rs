//! Release page, shown only if there is a `publicar` folder next to the program. Creates the key, signs the files and checks the release.

use super::actualizar::{bajar_archivo, mirar};
use super::descarga::Fallo;
use super::util::*;
use super::{archivos, firma, fondos};
use crate::actualizar::*;
use crate::idioma::{t, tf};
use crate::instalador;
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const EXTENSION: &str = "clave";

fn junto_al_programa(r: &str) -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(r))
}

pub fn carpeta() -> Option<PathBuf> {
    junto_al_programa("publicar").filter(|c| c.is_dir())
}

fn leer_linea(archivo: &str) -> Option<String> {
    let t = std::fs::read_to_string(carpeta()?.join(archivo)).ok()?;
    let t = t.trim().trim_start_matches('\u{feff}').to_string();
    (!t.is_empty()).then_some(t)
}

pub fn pagina() -> Option<String> {
    let p = leer_linea("pagina.txt").or_else(|| (!PAGINA.is_empty()).then(|| PAGINA.to_string()))?;
    if cfg!(feature = "wine") && p.starts_with("http://") {
        return Some(p);
    }
    repositorio(&p)
}

pub fn clave_publica() -> Option<String> {
    leer_linea("clave-publica.txt")
}

#[derive(Default)]
pub struct Situacion {
    pub pagina: Option<String>,
    pub con_clave: bool,
    pub completo: bool,
    pub preparada: bool,
}

pub fn situacion() -> Option<Situacion> {
    let c = carpeta()?;
    let pagina = pagina();
    let con_clave = firma::hay_guardada();
    let completo = !PUBLICA.is_empty() && clave_publica().as_deref() == Some(PUBLICA) && pagina.as_deref() == Some(PAGINA);
    let preparada = std::fs::read_to_string(c.join("para-subir").join(FICHA)).is_ok_and(|t| t.lines().nth(1) == Some(&format!("version {VERSION}")));
    Some(Situacion { pagina, con_clave, completo: completo || cfg!(feature = "wine"), preparada })
}

pub fn poner_pagina(p: &str) {
    let Some(c) = carpeta() else { return };
    match repositorio(p) {
        Some(r) => {
            let _ = std::fs::write(c.join("pagina.txt"), r);
        }
        None => aviso("Ese enlace no vale", "Pega la dirección de tu repositorio: https://github.com/tu-usuario/tu-repositorio"),
    }
}

fn apuntar_publica(privada: &[u8]) -> bool {
    carpeta().is_some_and(|c| std::fs::write(c.join("clave-publica.txt"), a_hex(firma::publica(privada))).is_ok())
}

pub fn crear_clave() {
    if firma::hay_guardada() {
        return;
    }
    let hecha = firma::crear().filter(|k| firma::correcta(k)).filter(|k| firma::guardar(k).is_some() && apuntar_publica(k));
    match hecha {
        Some(_) => aviso("Tu clave está lista", "No sale de este equipo. Guarda ya una copia en una memoria USB: sin ella no podrás publicar más versiones."),
        None => aviso("No se ha podido crear la clave", "Windows no ha dejado crearla o guardarla."),
    }
}

/// The copy is not encrypted, so it can't be saved in the program folder.
pub fn copiar_clave(h: HWND) {
    let Some(k) = firma::leer() else { return aviso("No se ha podido leer la clave", "Está cifrada con tu cuenta de Windows y solo se abre con ella.") };
    let Some(r) = archivos::guardar_como(h, "Guardar una copia de la clave", t("Clave privada de Desktyle"), "Clave de Desktyle", EXTENSION) else { return };
    let dentro = junto_al_programa("").is_some_and(|c| r.to_lowercase().starts_with(&c.to_string_lossy().to_lowercase()));
    if dentro {
        return aviso("Aquí no", "Guárdala fuera de la carpeta de Desktyle. Quien la tenga puede hacerse pasar por ti.");
    }
    match std::fs::write(&r, a_hex(&k)) {
        Ok(()) => aviso("Copia guardada", "Es solo para ti: no lo subas a internet ni se lo mandes a nadie."),
        Err(e) => aviso("No se ha podido guardar", &e.to_string()),
    }
}

pub fn recuperar_clave(h: HWND) {
    let Some(r) = archivos::elegir_archivo(h, "Elige la copia de tu clave", "Clave de Desktyle", &format!("*.{EXTENSION}")) else { return };
    let k = std::fs::read_to_string(r).ok().and_then(|t| de_hex(&t)).filter(|k| firma::correcta(k));
    match k.filter(|k| firma::guardar(k).is_some() && apuntar_publica(k)) {
        Some(_) => aviso("Tu clave está lista", "Ya puedes publicar versiones desde este equipo."),
        None => aviso("Esa copia no vale", "No es una clave de Desktyle, o ya hay una en este equipo."),
    }
}

fn preparar_archivos() -> Option<PathBuf> {
    let c = carpeta()?;
    let privada = firma::leer()?;
    let programa = std::fs::read(junto_al_programa(PROGRAMA)?).ok()?;
    let una = |nombre: &str, b: &[u8]| Some(Archivo { nombre: nombre.into(), largo: b.len(), sha256: a_hex(&firma::huella(b)?) });
    let modulo = fondos::contenido()?;
    let junto = instalador::JUNTO.iter().map(|n| Some((n.to_string(), std::fs::read(junto_al_programa(n)?).ok()?))).collect::<Option<Vec<_>>>()?;
    let instalar = instalador::empaquetar(&programa, &junto);
    instalador::abrir(&instalar)?;
    let f = Ficha { version: VERSION.into(), archivos: vec![una(PROGRAMA, &programa)?, una(MODULO, &modulo)?, una(instalador::NOMBRE, &instalar)?] };
    let cuerpo = escribir(&f);
    let ficha = con_firma(&cuerpo, &firma::firmar(&privada, cuerpo.as_bytes())?);
    leer(ficha.as_bytes(), |d, s| firma::vale(firma::publica(&privada), d, s))?;
    let d = c.join("para-subir");
    std::fs::create_dir_all(&d).ok()?;
    std::fs::write(d.join(PROGRAMA), &programa).ok()?;
    std::fs::write(d.join(MODULO), &modulo).ok()?;
    std::fs::write(d.join(instalador::NOMBRE), instalar).ok()?;
    // Left by versions that were shared as a ZIP.
    for r in std::fs::read_dir(&d).ok()?.flatten().map(|e| e.path()) {
        let n = r.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if n.starts_with("Desktyle-") && n.ends_with(".zip") {
            let _ = std::fs::remove_file(r);
        }
    }
    std::fs::write(d.join(FICHA), ficha).ok()?;
    Some(d)
}

pub fn preparar() {
    match preparar_archivos() {
        Some(d) => archivos::abrir(&d.to_string_lossy()),
        None => aviso("No se ha podido preparar", "Falta la clave, algún archivo de Desktyle o permiso para escribir en la carpeta «publicar»."),
    }
}

pub fn abrir_github() {
    if let Some(p) = pagina() {
        archivos::abrir_web(&pagina_nueva(&p, VERSION));
    }
}

pub fn comprobar() {
    let (Some(p), Some(k)) = (pagina(), clave_publica().and_then(|k| de_hex(&k))) else { return };
    std::thread::spawn(move || {
        let texto = match mirar(&p, &k) {
            Err(Fallo::Red) => return aviso("No se ha podido conectar", "Prueba otra vez en un momento."),
            Err(_) => return aviso("Todavía no está bien", "version.txt falta o no está firmado con tu clave. Revisa que la versión esté publicada y no como borrador."),
            Ok(f) => {
                let faltan: Vec<&str> = f.archivos.iter().filter(|a| bajar_archivo(&p, a, |_| {}).is_err()).map(|a| a.nombre.as_str()).collect();
                if !faltan.is_empty() {
                    return aviso("Todavía no está bien", &tf("La versión {} está publicada, pero falta este archivo o no es el mismo: {}.", &[&f.version, &faltan.join(", ")]));
                }
                tf("La versión {} está bien publicada. El aviso llega en menos de un día.", &[&f.version])
            }
        };
        aviso("Todo en orden", &texto);
    });
}
