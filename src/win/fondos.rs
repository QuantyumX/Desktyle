//! Starts and stops the wallpaper module.

use super::archivos;
use crate::biblioteca::{self, Fuente};
use crate::modelo::{Encaje, Fondo};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn programa() -> Option<PathBuf> {
    let p = std::env::current_exe().ok()?.parent()?.join("modulos").join("fondos.exe");
    p.is_file().then_some(p)
}

fn barrer() {
    let carpeta = programa().and_then(|p| std::fs::read_dir(p.parent()?).ok());
    for a in carpeta.into_iter().flatten().flatten().map(|a| a.path()).filter(|p| p.extension().is_some_and(|e| e == "viejo")) {
        let _ = std::fs::remove_file(a);
    }
}

pub fn contenido() -> Option<Vec<u8>> {
    std::fs::read(programa()?).ok()
}

pub fn huella() -> Option<String> {
    Some(crate::actualizar::a_hex(&super::firma::huella(&contenido()?)?))
}

/// The path never changes, because antivirus exclusions depend on it.
pub fn cambiar(nuevo: &[u8]) {
    if let (Some(p), Some(viejo)) = (programa(), contenido()) {
        if std::fs::write(&p, nuevo).is_err() {
            let _ = std::fs::write(&p, viejo);
        }
    }
}

pub fn instalado() -> bool {
    programa().is_some()
}

#[derive(Default)]
pub struct Fondos {
    puesto: Option<Fondo>,
    turno: usize,
    sin_grafica: bool,
    quieta: Option<String>,
    pub aviso: Option<&'static str>,
    pub biblioteca: Option<Vec<Fuente>>,
    pub el_de_alli: Option<String>,
    pub abierto: bool,
}

impl Fondos {
    pub fn aplicar(&mut self, f: &Fondo, ventana: HWND, mensaje: u32) {
        let quiero = (f.activo && !f.archivo.is_empty()).then(|| f.clone());
        if self.puesto == quiero {
            return;
        }
        barrer();
        self.turno += 1;
        self.aviso = None;
        self.puesto = quiero;
        let Some(f) = &self.puesto else { return cerrar() };
        let Some(exe) = programa() else {
            self.aviso = Some("Falta el archivo modulos\\fondos.exe, que va junto a Desktyle.exe.");
            return cerrar();
        };
        let encaje = match f.encaje {
            Encaje::Rellenar => "rellenar",
            Encaje::Ajustar => "ajustar",
            Encaje::Estirar => "estirar",
        };
        let si = |b: bool| if b { "1" } else { "0" };
        let hijo = std::process::Command::new(exe)
            .args(["--padre", &std::process::id().to_string(), "--archivo", &f.archivo, "--encaje", encaje])
            .args(["--fps", &f.fps.to_string(), "--volumen", &f.volumen.to_string()])
            .args(["--pausa-tapado", si(f.pausa_tapado), "--pausa-bateria", si(f.pausa_bateria), "--sin-grafica", si(self.sin_grafica)])
            .args(["--sin-efectos", si(!f.efectos || self.quieta.as_ref() == Some(&f.archivo))])
            .creation_flags(windows::Win32::System::Threading::BELOW_NORMAL_PRIORITY_CLASS.0)
            .spawn();
        let Ok(mut hijo) = hijo else {
            self.aviso = Some("Windows no ha dejado abrir el módulo de fondos.");
            return;
        };
        let (v, turno) = (ventana.0 as isize, self.turno);
        std::thread::spawn(move || {
            let codigo = hijo.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
            unsafe {
                let _ = PostMessageW(Some(HWND(v as *mut _)), mensaje, WPARAM(turno), LPARAM(codigo as isize));
            }
        });
    }

    pub fn terminado(&mut self, turno: usize, codigo: i32, ventana: HWND, mensaje: u32) -> bool {
        if turno != self.turno || codigo == 0 {
            return false;
        }
        cerrar();
        let escena = self.puesto.as_ref().filter(|f| f.efectos && crate::biblioteca::es_escena(&f.archivo) && self.quieta.as_ref() != Some(&f.archivo));
        if let Some(f) = escena.filter(|_| codigo != 2).cloned() {
            self.quieta = Some(f.archivo.clone());
            self.puesto = None;
            self.aplicar(&f, ventana, mensaje);
            return true;
        }
        if codigo == 5 && !self.sin_grafica {
            if let Some(f) = self.puesto.take() {
                self.sin_grafica = true;
                self.aplicar(&f, ventana, mensaje);
                return true;
            }
        }
        self.aviso = Some(match codigo {
            2 => "No encuentro el archivo. Puede que se haya movido o borrado.",
            3 => "No se puede enseñar este archivo. Prueba con un vídeo MP4 (H.264).",
            5 => "El vídeo se queda parado en este equipo. Prueba con otro archivo.",
            6 => "Este fondo es una página y necesita WebView2, de Microsoft.",
            7 => "Falta el archivo modulos\\WebView2Loader.dll, que va junto a fondos.exe.",
            8 => "La página de este fondo se ha cerrado. Vuelve a elegirla.",
            4 => "La tarjeta gráfica no ha respondido. Prueba a actualizar su controlador.",
            _ => "El módulo de fondos se ha cerrado por un error.",
        });
        true
    }

    pub fn buscar(&mut self, suyas: &[String]) {
        let steam = steam().map(|s| biblioteca::buscar(&s)).unwrap_or_default();
        let puestos = puestos_alli();
        self.el_de_alli = steam.fondos.iter().map(|f| &f.ruta).find(|r| puestos.iter().any(|p| misma_ruta(p, r))).cloned();
        self.abierto = wallpaper_engine_abierto();
        let de = |nombre: &str, b| Fuente { nombre: nombre.into(), carpeta: None, b };
        let mut v = vec![de("Wallpaper Engine", steam), de("Lively Wallpaper", biblioteca::lively(&datos_de_lively()))];
        v.retain(|f| !f.b.fondos.is_empty() || f.b.otros > 0);
        v.extend(suyas.iter().map(|r| Fuente {
            nombre: std::path::Path::new(r).file_name().map_or(r.clone(), |n| n.to_string_lossy().into_owned()),
            carpeta: Some(r.clone()),
            b: biblioteca::carpeta(std::path::Path::new(r)),
        }));
        self.biblioteca = Some(v);
    }
}

fn datos_de_lively() -> Vec<PathBuf> {
    const SUYA: &str = "Lively Wallpaper";
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return vec![] };
    let tienda = std::fs::read_dir(local.join("Packages")).into_iter().flatten().flatten();
    let tienda = tienda.filter(|e| e.file_name().to_string_lossy().to_lowercase().contains("livelywallpaper")).map(|e| e.path().join("LocalCache").join("Local").join(SUYA));
    [local.join(SUYA)].into_iter().chain(tienda).collect()
}

fn steam() -> Option<PathBuf> {
    archivos::registro_texto("Software\\Valve\\Steam", "SteamPath").map(PathBuf::from).filter(|p| p.is_dir())
}

fn misma_ruta(a: &str, b: &str) -> bool {
    a.replace('/', "\\").to_lowercase() == b.replace('/', "\\").to_lowercase()
}

fn puestos_alli() -> Vec<String> {
    let config = steam().and_then(|s| {
        let todas = biblioteca::raices(&s).into_iter().map(|r| r.join("steamapps/common/wallpaper_engine/config.json"));
        todas.filter_map(|c| std::fs::read(c).ok()).next()
    });
    biblioteca::puestos(&String::from_utf8_lossy(&config.unwrap_or_default()))
}

fn wallpaper_engine_abierto() -> bool {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let Ok(lista) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut sigue = Process32FirstW(lista, &mut p).is_ok();
        let mut esta = false;
        while sigue && !esta {
            esta = matches!(super::util::de_z(&p.szExeFile).to_lowercase().as_str(), "wallpaper32.exe" | "wallpaper64.exe");
            sigue = Process32NextW(lista, &mut p).is_ok();
        }
        let _ = CloseHandle(lista);
        esta
    }
}

pub fn a_la_vista(f: &Fondo) -> Vec<String> {
    let mut v = Vec::new();
    let mut anadir = |archivo: &str| {
        v.extend(biblioteca::vista_de(std::path::Path::new(archivo)));
        v.push(archivo.to_string());
    };
    if f.activo && !f.archivo.is_empty() && instalado() {
        anadir(&f.archivo);
    } else if wallpaper_engine_abierto() {
        puestos_alli().iter().for_each(|a| anadir(a));
    }
    v.extend(super::escritorio::fondos());
    v
}

pub fn cerrar() {
    unsafe {
        let mut h = None;
        while let Ok(v) = FindWindowExW(None, h, w!("ParcelaFondos"), PCWSTR::null()) {
            let _ = PostMessageW(Some(v), WM_CLOSE, WPARAM(0), LPARAM(0));
            h = Some(v);
        }
    }
}
