//! Installer and uninstaller. Per user, so neither needs administrator rights.

use super::ajustes::paleta;
use super::texto::{Texto, Tipo};
use super::ui::{Paleta, CUERPO, DETALLE};
use super::util::*;
use super::{archivos, arranque, cursores, escritorio, fondos, modo, renovar, sonidos, tareas};
use crate::actualizar::{para_ver, PAGINA, PROGRAMA};
use crate::geometria::{esc, Rect};
use crate::idioma::t;
use crate::instalador as paquete;
use crate::color::Color;
use crate::lienzo::Lienzo;
use crate::modelo::{Alineacion, Config, Estilo};
use std::cell::RefCell;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASE: PCWSTR = w!("DesktyleInstalar");
const CLAVE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Desktyle";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const PASOS: i32 = 6;

static PASO: AtomicI32 = AtomicI32::new(0);
static RESULTADO: Mutex<Option<Result<(), &'static str>>> = Mutex::new(None);

/// The folder picked in the installer.
static ELEGIDA: Mutex<Option<PathBuf>> = Mutex::new(None);

fn elegida() -> std::sync::MutexGuard<'static, Option<PathBuf>> {
    ELEGIDA.lock().unwrap_or_else(|e| e.into_inner())
}

/// The picked folder, else where it is installed, else the usual one.
pub fn carpeta() -> Option<PathBuf> {
    elegida().clone().or_else(registrada).or_else(de_siempre)
}

fn de_siempre() -> Option<PathBuf> {
    archivos::conocida(&FOLDERID_LocalAppData).map(|l| l.join("Programs").join("Desktyle"))
}

fn registrada() -> Option<PathBuf> {
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &ancho(CLAVE), w!("InstallLocation"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    r.is_ok().then(|| PathBuf::from(de_z(&b))).filter(|c| c.is_absolute() && c.join(PROGRAMA).is_file())
}

/// Always a folder of its own, and never the ones that hold the settings and the signing key.
fn destino(c: PathBuf) -> Option<PathBuf> {
    let suya = c.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Desktyle"));
    let c = if suya { c } else { c.join("Desktyle") };
    let igual = |o: &Path| c.to_string_lossy().eq_ignore_ascii_case(&o.to_string_lossy());
    let prohibida = [&FOLDERID_LocalAppData, &FOLDERID_RoamingAppData].into_iter().filter_map(|f| archivos::conocida(f)).any(|d| igual(&d.join("Desktyle")));
    if prohibida { de_siempre() } else { Some(c) }
}

/// Checked before closing or copying anything.
fn se_puede_escribir(c: &Path) -> bool {
    let nueva = !c.exists();
    let prueba = c.join(format!("prueba-{}.tmp", std::process::id()));
    let si = std::fs::create_dir_all(c).and_then(|_| std::fs::write(&prueba, b"x")).is_ok();
    let _ = std::fs::remove_file(prueba);
    if nueva {
        let _ = std::fs::remove_dir(c);
    }
    si
}

/// Only reads the end of the file.
pub fn soy_instalador() -> bool {
    let cola = || {
        let mut f = std::fs::File::open(std::env::current_exe().ok()?).ok()?;
        f.seek(SeekFrom::End(-(paquete::COLA as i64))).ok()?;
        let mut b = [0; paquete::COLA];
        f.read_exact(&mut b).ok()?;
        paquete::hay(&b)
    };
    cola().is_some()
}

fn instalada() -> bool {
    let mia = std::env::current_exe().ok();
    mia.as_deref().and_then(Path::parent).zip(carpeta()).is_some_and(|(a, b)| a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()))
}

/// After an update the list of installed programs has to show the new version.
pub fn al_dia() {
    if instalada() {
        if let Some(c) = carpeta() {
            barrer(&c);
            let _ = apuntar(&c);
        }
    }
}

fn apuntar(c: &Path) -> Option<()> {
    let exe = c.join(PROGRAMA).to_string_lossy().into_owned();
    let dir = c.to_string_lossy();
    let web = format!("https://github.com/{PAGINA}");
    let quitar = format!("\"{exe}\" --desinstalar");
    let textos = [("DisplayName", "Desktyle"), ("DisplayVersion", VERSION), ("Publisher", "QuantyumX"), ("DisplayIcon", &exe), ("InstallLocation", &dir), ("UninstallString", &quitar), ("URLInfoAbout", &web)];
    let peso = [PROGRAMA].iter().chain(&paquete::JUNTO).filter_map(|n| std::fs::metadata(c.join(n)).ok()).map(|m| m.len() / 1024).sum::<u64>() as u32;
    unsafe {
        let mut k = HKEY::default();
        RegCreateKeyW(HKEY_CURRENT_USER, &ancho(CLAVE), &mut k).ok().ok()?;
        for (n, v) in textos {
            let v = z(v);
            let _ = RegSetValueExW(k, &ancho(n), None, REG_SZ, Some(std::slice::from_raw_parts(v.as_ptr().cast(), v.len() * 2)));
        }
        for (n, v) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", peso)] {
            let _ = RegSetValueExW(k, &ancho(n), None, REG_DWORD, Some(&v.to_le_bytes()));
        }
        let _ = RegCloseKey(k);
    }
    Some(())
}

fn enlaces() -> [Option<PathBuf>; 2] {
    [archivos::conocida(&FOLDERID_Programs), Some(archivos::escritorio())].map(|c| c.map(|c| c.join("Desktyle.lnk")))
}

fn enlazar(donde: &Path, exe: &Path) -> windows::core::Result<()> {
    unsafe {
        let e: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL)?;
        e.SetPath(&ancho(&exe.to_string_lossy()))?;
        e.SetWorkingDirectory(&ancho(&exe.parent().unwrap_or(exe).to_string_lossy()))?;
        e.cast::<IPersistFile>()?.Save(&ancho(&donde.to_string_lossy()), true)
    }
}

fn viejo(r: &Path) -> bool {
    r.extension().is_some_and(|e| e == "viejo")
}

fn barrer(c: &Path) {
    for d in [c.to_path_buf(), c.join("modulos")] {
        for r in std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|r| viejo(r)) {
            let _ = std::fs::remove_file(r);
        }
    }
}

/// A file in use can't be overwritten, but it can be renamed.
fn apartar(r: &Path) -> std::io::Result<Option<PathBuf>> {
    if !r.exists() {
        return Ok(None);
    }
    let libre = (0..1000).map(|n| r.with_extension(format!("{n}.viejo"))).find(|x| !x.exists()).ok_or(std::io::ErrorKind::AlreadyExists)?;
    std::fs::rename(r, &libre)?;
    Ok(Some(libre))
}

/// Writes them all, or leaves everything as it was.
fn escribir(c: &Path, v: &[(&str, &[u8])]) -> std::io::Result<()> {
    let mut hechos: Vec<(PathBuf, Option<PathBuf>)> = vec![];
    let mut uno = |n: &str, b: &[u8]| {
        let r = c.join(n.replace('/', "\\"));
        std::fs::create_dir_all(r.parent().unwrap_or(c))?;
        let antes = apartar(&r)?;
        hechos.push((r.clone(), antes));
        std::fs::write(&r, b)
    };
    let r = v.iter().try_for_each(|(n, b)| uno(n, b));
    if r.is_err() {
        for (r, antes) in hechos.iter().rev() {
            let _ = std::fs::remove_file(r);
            if let Some(a) = antes {
                let _ = std::fs::rename(a, r);
            }
        }
    }
    r
}

/// Closes Desktyle, wherever it runs from. It puts everything back in place on its way out.
fn cerrar(solo_de: Option<&Path>) -> bool {
    for _ in 0..3 {
        let Ok(h) = (unsafe { FindWindowW(super::CLASE, PCWSTR::null()) }) else { return true };
        if solo_de.is_some_and(|c| !renovar::ruta_de(h).to_lowercase().starts_with(&format!("{}\\", c.to_string_lossy().to_lowercase()))) {
            return true;
        }
        if !renovar::relevar(h, true) {
            return false;
        }
    }
    unsafe { FindWindowW(super::CLASE, PCWSTR::null()) }.is_err()
}

fn paso(n: i32) {
    PASO.store(n, Ordering::Relaxed);
}

fn poner(escritorio: bool) -> Result<(), &'static str> {
    const MAL: &str = "Windows no ha dejado copiar los archivos. No se ha cambiado nada.";
    paso(1);
    let todo = std::env::current_exe().and_then(std::fs::read).map_err(|_| MAL)?;
    let (programa, junto) = paquete::abrir(&todo).ok_or("El instalador está incompleto. Descárgalo otra vez.")?;
    let c = carpeta().ok_or(MAL)?;
    if !se_puede_escribir(&c) {
        return Err("Windows no deja escribir en esa carpeta. Elige otra.");
    }
    let antes = registrada().filter(|a| !a.to_string_lossy().eq_ignore_ascii_case(&c.to_string_lossy()));
    paso(2);
    if !cerrar(None) {
        return Err("Desktyle está abierto y no se ha podido cerrar. Ciérralo y prueba otra vez.");
    }
    fondos::cerrar();
    std::thread::sleep(Duration::from_millis(300));
    paso(3);
    let v: Vec<(&str, &[u8])> = junto.iter().map(|(n, b)| (n.as_str(), b.as_slice())).chain([(PROGRAMA, programa)]).collect();
    escribir(&c, &v).map_err(|_| MAL)?;
    paso(4);
    barrer(&c);
    let exe = c.join(PROGRAMA);
    let [menu, mesa] = enlaces();
    if let Some(m) = menu {
        let _ = enlazar(&m, &exe);
    }
    if let Some(m) = mesa {
        if escritorio {
            let _ = enlazar(&m, &exe);
        } else if apunta_a(&m, &c) || antes.as_ref().is_some_and(|a| apunta_a(&m, a)) {
            let _ = std::fs::remove_file(m);
        }
    }
    paso(5);
    let _ = apuntar(&c);
    if let Some(a) = antes.filter(|_| exe.is_file()) {
        borrar_programa(&a);
    }
    paso(PASOS);
    if exe.is_file() { Ok(()) } else { Err("El antivirus ha quitado Desktyle justo al instalarlo.") }
}

fn quitar(ajustes: bool) -> Result<(), &'static str> {
    let c = carpeta().filter(|_| instalada()).ok_or("Esta copia de Desktyle no está instalada. Para quitarla, borra su carpeta.")?;
    paso(1);
    let otra = unsafe { FindWindowW(super::CLASE, PCWSTR::null()) }.is_ok_and(|h| !renovar::ruta_de(h).to_lowercase().starts_with(&format!("{}\\", c.to_string_lossy().to_lowercase())));
    if !cerrar(Some(&c)) {
        return Err("Desktyle está abierto y no se ha podido cerrar. Ciérralo y prueba otra vez.");
    }
    paso(2);
    let datos = archivos::datos();
    if !otra {
        restaurar(&datos);
        fondos::cerrar();
        std::thread::sleep(Duration::from_millis(500));
    }
    paso(3);
    if !otra {
        arranque::poner(false, "");
    }
    for e in enlaces().into_iter().flatten().filter(|e| apunta_a(e, &c)) {
        let _ = std::fs::remove_file(e);
    }
    unsafe {
        let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &ancho(CLAVE));
    }
    paso(4);
    borrar_programa(&c);
    paso(5);
    if let Some(l) = archivos::conocida(&FOLDERID_LocalAppData).filter(|_| !otra) {
        // Only the cache of web wallpapers: the key that signs releases lives in the same folder.
        let _ = std::fs::remove_dir_all(l.join("Desktyle").join("web"));
        let _ = std::fs::remove_dir(l.join("Desktyle"));
    }
    if ajustes && !otra && datos.file_name().is_some_and(|n| n == "Desktyle") {
        let _ = std::fs::remove_dir_all(datos);
    }
    paso(PASOS);
    Ok(())
}

pub fn restaurar(datos: &Path) {
    tareas::devolver(datos, None);
    escritorio::mostrar_iconos(true);
    cursores::quitar(datos);
    sonidos::quitar(datos);
    let _ = std::fs::remove_file(datos.join("iconos-ocultos"));
    let _ = std::fs::remove_file(datos.join(super::opciones::ARCHIVO));
}

fn apunta_a(enlace: &Path, c: &Path) -> bool {
    let r: windows::core::Result<String> = (|| unsafe {
        let e: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL)?;
        e.cast::<IPersistFile>()?.Load(&ancho(&enlace.to_string_lossy()), STGM_READ)?;
        let mut b = [0u16; 1024];
        e.GetPath(&mut b, std::ptr::null_mut(), 0)?;
        Ok(de_z(&b))
    })();
    r.is_ok_and(|r| r.to_lowercase().starts_with(&c.to_string_lossy().to_lowercase()))
}

/// Deletes only what Desktyle put there. Folders go away if nothing else is left inside.
fn borrar_programa(c: &Path) {
    barrer(c);
    let nombres: Vec<&str> = [PROGRAMA].into_iter().chain(paquete::JUNTO).chain(["fondos.exe", "listo", "pendiente", "diagnostico.txt", "fondos.txt"]).collect();
    for d in ["anterior", "actualizacion", ""] {
        let d = if d.is_empty() { c.to_path_buf() } else { c.join(d) };
        for n in &nombres {
            let r = d.join(n.replace('/', "\\"));
            for x in [r.with_extension("fallida"), r] {
                if x.is_file() && std::fs::remove_file(&x).is_err() {
                    // This very program is running, so it leaves the folder and Windows clears it with the temporary files.
                    let _ = std::fs::rename(&x, std::env::temp_dir().join(format!("Desktyle-{}.tmp", std::process::id())));
                }
            }
        }
        let _ = std::fs::remove_dir(d.join("modulos"));
        let _ = std::fs::remove_dir(&d);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Que {
    Llave(usize),
    Hacer,
    Salir,
    Cerrar,
    Cambiar,
}

#[derive(Clone, Copy, PartialEq)]
enum Estado {
    Listo,
    Haciendo,
    Mal(&'static str),
    Quitado,
}

struct Ventana {
    quita: bool,
    habia: bool,
    estado: Estado,
    llaves: Vec<(&'static str, bool)>,
    zonas: Vec<(Que, Rect)>,
    sobre: Option<Que>,
    texto: Texto,
    escala: f32,
    /// Progress as drawn, which goes after the real one.
    lleva: f32,
    escena: f32,
}

thread_local!(static V: RefCell<Option<Ventana>> = const { RefCell::new(None) });

fn con<R>(f: impl FnOnce(&mut Ventana) -> R) -> Option<R> {
    V.with(|v| v.try_borrow_mut().ok()?.as_mut().map(f))
}

const ANCHO: i32 = 480;
const ALTO_ESCENA: i32 = 196;

/// A small desktop that builds itself while it installs, and empties while it uninstalls. `n` goes from 0 to 1.
fn escena(l: &mut Lienzo, k: f32, w: i32, p: &Paleta, n: f32) {
    let s = |v: f32| (v * k).round() as i32;
    let caben = l.recortar(Rect::new(0, 0, w, s(ALTO_ESCENA as f32)));
    l.paisaje(Rect::new(0, 0, w, s(ALTO_ESCENA as f32 + 20.)), 14. * k, p.acento);
    l.caja(Rect::new(0, 0, w, s(ALTO_ESCENA as f32 + 20.)), 14. * k, p.lateral, 70);
    const PIEZAS: [(f32, f32, f32, f32); 6] = [(0., 172., 480., 24.), (44., 24., 104., 62.), (44., 94., 104., 62.), (280., 24., 156., 62.), (280., 94., 74., 62.), (362., 94., 74., 62.)];
    const TONOS: [Color; 4] = [Color(96, 165, 250), Color(167, 139, 250), Color(251, 146, 60), Color(244, 114, 182)];
    for (i, (x, y, pw, ph)) in PIEZAS.into_iter().enumerate() {
        let t = crate::transicion::suave((n * PIEZAS.len() as f32 - i as f32).clamp(0., 1.));
        if t <= 0. {
            continue;
        }
        let y = y + (1. - t) * 14.;
        let a = |v: f32| (v * t) as u8;
        let r = Rect::new(s(x), s(y), s(pw), s(ph));
        let en = |dx: f32, dy: f32, w: f32, h: f32| Rect::new(s(x + dx), s(y + dy), s(w), s(h));
        if i == 0 {
            l.caja(r, 0., p.lateral, a(235.));
            for (n, c) in [p.texto, TONOS[0], TONOS[1], TONOS[2], p.acento].into_iter().enumerate() {
                l.caja(en(196. + n as f32 * 18., 6., 12., 12.), 3. * k, c, a(255.));
            }
            l.caja(en(434., 7., 26., 3.), 1.5 * k, p.texto, a(200.));
            l.caja(en(440., 13., 20., 3.), 1.5 * k, p.texto, a(120.));
            continue;
        }
        l.caja(r, 8. * k, p.fondo, a(225.));
        l.contorno(r, 8. * k, k.max(1.), p.texto, a(36.));
        match i {
            1 => {
                let (cx, cy) = ((x + 31.) * k, (y + 31.) * k);
                l.arco(cx, cy, 20. * k, 2. * k, 0., 1., p.texto, a(150.));
                l.trazo(&[(cx, cy), (cx, cy - 13. * k)], 2. * k, |_| p.texto, a(255.));
                l.trazo(&[(cx, cy), (cx + 9. * k, cy + 5. * k)], 2. * k, |_| p.acento, a(255.));
                l.caja(en(60., 22., 34., 6.), 3. * k, p.texto, a(220.));
                l.caja(en(60., 34., 26., 4.), 2. * k, p.texto, a(110.));
            }
            2 => {
                for (n, h) in [14., 26., 36., 22., 40., 30., 18., 34., 24., 12.].into_iter().enumerate() {
                    let c = p.acento.mezcla(TONOS[0], n as f32 / 9.);
                    l.caja(en(10. + n as f32 * 8.7, 52. - h * t, 5., h * t), 2. * k, c, a(255.));
                }
            }
            _ => {
                l.caja(en(9., 9., 30., 4.), 2. * k, p.texto, a(170.));
                for n in 0..if i == 3 { 4 } else { 2 } {
                    let c = if i == 3 { TONOS[n] } else { [Color(251, 191, 36), p.acento][(n + i) % 2] };
                    l.caja(en(9. + n as f32 * 36., 24., 22., 22.), 6. * k, c, a(255.));
                    l.caja(en(11. + n as f32 * 36., 51., 18., 3.), 1.5 * k, p.texto, a(110.));
                }
            }
        }
    }
    l.recorte = caben;
}

impl Ventana {
    fn pintar(&mut self, h: HWND) {
        let e = self.escala;
        let s = |v| esc(v, e);
        let p: Paleta = paleta(&Estilo::default());
        let (w, aire) = (s(ANCHO), s(28));
        let util = w - 2 * aire;
        let tipo = |px: i32, negrita: bool, color, alin| Tipo { familia: "Segoe UI", px: s(px), negrita, color, alfa: 255, alin, varias: true, sombra: false };
        let izq = Alineacion::Izquierda;
        let carpeta = carpeta().map_or(String::new(), |c| c.to_string_lossy().into_owned());
        let nota = match (self.estado, self.quita) {
            (Estado::Mal(m), _) => t(m).to_string(),
            (Estado::Quitado, _) => t("Desktyle ya no está en este equipo. Todo ha vuelto a como lo tiene Windows.").into(),
            (Estado::Haciendo, false) => t("Instalando…").into(),
            (Estado::Haciendo, true) => t("Desinstalando…").into(),
            (_, true) => t("Se quita el programa y vuelven la barra, los iconos, los cursores y los sonidos de Windows. Tus archivos no se tocan.").into(),
            (_, false) if self.habia => t("Ya lo tienes en este equipo. Se cambia por esta versión y conserva tus ajustes.").into(),
            _ => String::new(),
        };
        let hacer = self.estado == Estado::Listo;
        let marca = s(190);
        let alto_marca = crate::logo::alto_entero(marca, crate::actualizar::es_beta());
        let y_marca = s(ALTO_ESCENA) + s(24);
        let y_nota = y_marca + alto_marca + s(16);
        let fila = s(40);
        let alto_nota = if nota.is_empty() { 0 } else { self.texto.alto(&nota, &tipo(CUERPO, false, p.tenue, izq), util) + s(6) };
        let y_llaves = y_nota + alto_nota + s(if hacer { 4 } else { 12 });
        let con_ruta = !self.quita && matches!(self.estado, Estado::Listo | Estado::Mal(_));
        let y_ruta = y_llaves + if hacer { fila * self.llaves.len() as i32 + s(8) } else { 0 };
        let y_botones = y_ruta + if con_ruta { s(38 + 14) } else { s(8) };
        let alto = if self.estado == Estado::Haciendo { y_llaves + s(6) + aire } else { y_botones + s(42) + s(26) };
        let Some(mut buf) = Bufer::nuevo(w, alto) else { return };
        let dc = buf.dc;
        let mut l = Lienzo::nuevo(w, alto, buf.px());
        let todo = Rect::new(0, 0, w, alto);
        l.caja(todo, 14. * e, p.fondo, 255);
        escena(&mut l, e, w, &p, self.escena);
        l.contorno(todo, 14. * e, e.max(1.), p.texto, 40);
        crate::logo::entero(&mut l, aire, y_marca, marca, crate::actualizar::es_beta(), p.texto, p.acento);
        let version = Rect::new(aire, y_marca, util, alto_marca);
        self.texto.dibujar(&mut l, &para_ver(VERSION), version, &tipo(DETALLE, false, p.tenue, Alineacion::Derecha));
        self.texto.dibujar(&mut l, &nota, Rect::new(aire, y_nota, util, alto_nota), &tipo(CUERPO, false, p.tenue, izq));
        self.zonas.clear();
        if self.estado == Estado::Haciendo {
            let r = Rect::new(aire, y_llaves, util, s(6));
            l.caja(r, r.h as f32 / 2., p.control, 255);
            l.caja(Rect { w: ((r.w as f32 * self.lleva) as i32).max(r.h), ..r }, r.h as f32 / 2., p.acento, 255);
        }
        if hacer {
            for (i, (nombre, si)) in self.llaves.iter().enumerate() {
                let r = Rect::new(aire, y_llaves + i as i32 * fila, util, fila);
                self.texto.dibujar(&mut l, t(nombre), r, &Tipo { varias: false, ..tipo(CUERPO, false, p.texto, izq) });
                let b = Rect::new(r.der() - s(42), r.y + (r.h - s(22)) / 2, s(42), s(22));
                let c = if *si { p.acento } else { p.control.mezcla(p.texto, if self.sobre == Some(Que::Llave(i)) { 0.24 } else { 0.12 }) };
                l.caja(b, b.h as f32 / 2., c, 255);
                l.circulo(if *si { b.der() - b.h / 2 } else { b.x + b.h / 2 }, b.y + b.h / 2, b.h / 2 - s(3), if *si { c.contraste() } else { crate::color::Color::BLANCO }, 255);
                self.zonas.push((Que::Llave(i), r));
            }
        }
        let botones: &[(Que, &str)] = match (self.estado, self.quita) {
            (Estado::Haciendo, _) => &[],
            (Estado::Listo, true) => &[(Que::Hacer, "Desinstalar"), (Que::Salir, "Cancelar")],
            (Estado::Listo, false) => &[(Que::Hacer, if self.habia { "Actualizar" } else { "Instalar" })],
            (Estado::Mal(_), _) => &[(Que::Hacer, "Reintentar"), (Que::Salir, "Cerrar")],
            (Estado::Quitado, _) => &[(Que::Salir, "Cerrar")],
        };
        let mut x = aire + util;
        for (q, nombre) in botones.iter().rev() {
            let principal = *q == Que::Hacer;
            let fondo = if principal { p.acento } else { p.control };
            let fondo = if self.sobre == Some(*q) { fondo.mezcla(p.texto, 0.12) } else { fondo };
            let ty = Tipo { varias: false, ..tipo(CUERPO, principal, if principal { fondo.contraste() } else { p.texto }, Alineacion::Centro) };
            // The main button takes the room left.
            let ancho = if principal { x - aire } else { self.texto.medir(t(nombre), &ty) + s(40) };
            let r = Rect::new(x - ancho, y_botones, ancho, s(42));
            l.caja(r, 10. * e, fondo, 255);
            self.texto.dibujar(&mut l, t(nombre), r, &ty);
            self.zonas.push((*q, r));
            x = r.x - s(8);
        }
        if con_ruta {
            let ty = Tipo { varias: false, ..tipo(CUERPO, false, p.texto, Alineacion::Centro) };
            let r = Rect::new(aire, y_ruta, util, s(38));
            l.caja(r, 8. * e, p.lateral, 255);
            l.contorno(r, 8. * e, e.max(1.), p.texto, 36);
            let ancho = self.texto.medir(t("Cambiar"), &ty) + s(28);
            let b = Rect::new(r.der() - ancho - s(4), r.y + s(4), ancho, r.h - s(8));
            l.caja(b, 6. * e, if self.sobre == Some(Que::Cambiar) { p.control.mezcla(p.texto, 0.12) } else { p.control }, 255);
            self.texto.dibujar(&mut l, t("Cambiar"), b, &ty);
            let donde = Rect::new(r.x + s(12), r.y, b.x - r.x - s(20), r.h);
            self.texto.dibujar(&mut l, &carpeta, donde, &Tipo { varias: false, ..tipo(DETALLE, false, p.tenue, izq) });
            self.zonas.push((Que::Cambiar, b));
        }
        if self.estado != Estado::Haciendo {
            let c = Rect::new(w - s(40), s(10), s(30), s(30));
            let encima = self.sobre == Some(Que::Cerrar);
            l.caja(c, 15. * e, p.lateral, if encima { 230 } else { 130 });
            let (cx, cy, d) = (c.x as f32 + c.w as f32 / 2., c.y as f32 + c.h as f32 / 2., 5. * e);
            for m in [-1., 1.] {
                l.trazo(&[(cx - d, cy - d * m), (cx + d, cy + d * m)], 1.6 * e, |_| p.texto, if encima { 255 } else { 210 });
            }
            self.zonas.push((Que::Cerrar, c));
        }
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let nueva = r.right == r.left;
            let a = super::monitores()[0].area;
            let punto = if nueva { POINT { x: a.x + (a.w - w) / 2, y: a.y + (a.h - alto) / 2 } } else { POINT { x: r.left, y: r.top } };
            let mezcla = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = UpdateLayeredWindow(h, None, Some(&punto), Some(&SIZE { cx: w, cy: alto }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&mezcla), ULW_ALPHA);
        }
    }

    /// One frame: the drawing catches up with the real progress.
    fn seguir(&mut self) {
        let real = PASO.load(Ordering::Relaxed) as f32 / PASOS as f32;
        let cuanto = if super::tareas::animaciones_de_windows() { 0.06 } else { 1. };
        self.lleva += (real - self.lleva) * cuanto;
        self.escena += (if self.quita { 1. - real } else { real } - self.escena) * cuanto;
    }

    fn en(&self, x: i32, y: i32) -> Option<Que> {
        self.zonas.iter().find(|z| z.1.contiene(x, y)).map(|z| z.0)
    }

    fn pulsar(&mut self, h: HWND, q: Que) {
        match q {
            Que::Llave(i) => self.llaves[i].1 = !self.llaves[i].1,
            Que::Hacer if self.estado != Estado::Haciendo => {
                self.estado = Estado::Haciendo;
                (self.lleva, self.escena) = (0., if self.quita { 1. } else { 0. });
                paso(0);
                unsafe {
                    SetTimer(Some(h), 1, 15, None);
                }
                let (quita, primera) = (self.quita, self.llaves[0].1);
                std::thread::spawn(move || unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    let r = if quita { quitar(primera) } else { poner(primera) };
                    *RESULTADO.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
                });
            }
            Que::Hacer | Que::Cambiar => return,
            Que::Salir | Que::Cerrar => unsafe {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            },
        }
        self.pintar(h);
    }

    fn acabar(&mut self, h: HWND) {
        let Some(r) = RESULTADO.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        self.escena = if self.quita && r.is_ok() { 0. } else { 1. };
        unsafe {
            let _ = KillTimer(Some(h), 1);
        }
        self.estado = match r {
            Err(m) => Estado::Mal(m),
            Ok(()) if self.quita => Estado::Quitado,
            Ok(()) => {
                let si = if self.llaves[1].1 { "si" } else { "no" };
                let abierta = carpeta().is_some_and(|c| std::process::Command::new(c.join(PROGRAMA)).args(["--instalada", si]).current_dir(&c).spawn().is_ok());
                if abierta {
                    unsafe { PostQuitMessage(0) };
                    return;
                }
                Estado::Mal("Está instalado, pero Windows no ha dejado abrirlo. Búscalo en el menú Inicio.")
            }
        };
        self.pintar(h);
    }
}

unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = punto(lp);
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCHITTEST => {
            let mut p = POINT { x, y };
            let _ = ScreenToClient(h, &mut p);
            let boton = con(|v| v.en(p.x, p.y)).flatten().is_some();
            return LRESULT(if boton { HTCLIENT } else { HTCAPTION } as isize);
        }
        WM_NCRBUTTONUP | WM_NCLBUTTONDBLCLK => {}
        WM_NCMOUSEMOVE | WM_MOUSEMOVE => {
            con(|v| {
                let ahora = if m == WM_MOUSEMOVE { v.en(x, y) } else { None };
                if std::mem::replace(&mut v.sobre, ahora) != ahora {
                    v.pintar(h);
                }
            });
        }
        WM_SETCURSOR => {
            let mano = lp.0 as u32 & 0xFFFF == HTCLIENT;
            SetCursor(LoadCursorW(None, if mano { IDC_HAND } else { IDC_ARROW }).ok());
            return LRESULT(1);
        }
        WM_LBUTTONUP => {
            match con(|v| v.en(x, y)).flatten() {
                // The dialog runs its own loop, so the window can't be borrowed.
                Some(Que::Cambiar) => {
                    if let Some(c) = archivos::elegir_carpeta(h).and_then(|c| destino(c.into())) {
                        *elegida() = Some(c);
                        con(|v| {
                            v.estado = Estado::Listo;
                            v.pintar(h);
                        });
                    }
                }
                Some(q) => {
                    con(|v| v.pulsar(h, q));
                }
                None => {}
            }
        }
        WM_KEYDOWN if wp.0 as u16 == VK_RETURN.0 => {
            con(|v| v.pulsar(h, if v.estado == Estado::Quitado { Que::Salir } else { Que::Hacer }));
        }
        WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        WM_TIMER => {
            con(|v| {
                if v.estado == Estado::Haciendo {
                    v.seguir();
                    v.pintar(h);
                    // The last frames are always seen, however fast it was.
                    let mal = RESULTADO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|r| r.is_err());
                    if mal == Some(true) || mal.is_some() && v.lleva > 0.985 {
                        v.acabar(h);
                    }
                }
            });
        }
        WM_CLOSE => {
            if con(|v| v.estado == Estado::Haciendo) != Some(true) {
                PostQuitMessage(0);
            }
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

pub fn ventana(quita: bool) {
    unsafe {
        let _ = OleInitialize(None);
        if let Ok(otra) = FindWindowW(CLASE, PCWSTR::null()) {
            let _ = SetForegroundWindow(otra);
            return;
        }
        crate::idioma::poner(!super::windows_en_espanol());
        modo::aplicar(crate::modelo::Modo::Oscuro);
        super::registrar_clase(CLASE, Some(proceso), Default::default());
        let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, CLASE, &ancho(t(if quita { "Desinstalar Desktyle" } else { "Instalar Desktyle" })), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, 0, 0, 0, 0, None, None, None, None) else { return };
        let suyos = std::fs::read_to_string(archivos::datos().join("desktyle.toml")).ok().and_then(|t| Config::leer(&t).ok());
        let habia = carpeta().is_some_and(|c| c.join(PROGRAMA).is_file());
        let mesa = !habia || enlaces()[1].as_ref().is_some_and(|m| m.is_file());
        let llaves = if quita { vec![("Borrar también mis ajustes", false)] } else { vec![("Acceso directo en el escritorio", mesa), ("Iniciar con Windows", suyos.is_none_or(|c| c.general.iniciar_con_windows))] };
        let escala = super::monitores()[0].escala;
        let mut v = Ventana { quita, habia, estado: Estado::Listo, llaves, zonas: vec![], sobre: None, texto: Texto::nuevo(), escala, lleva: 0., escena: 1. };
        v.pintar(h);
        V.set(Some(v));
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        let _ = DestroyWindow(h);
    }
}
