//! Notifications and computer notices. The Windows pop-up is made transparent, and a second process restores it if this one crashes.

use super::movimiento;
use super::emergente::{estilo, fuerza_de_la_cruz, no_molestar, pantalla_de};
use super::menu::{self, item};
use super::tareas::SIGNOS;
use super::texto::{Texto, Tipo};
use super::util::*;
use super::{animar, aparatos, archivos, colocar, con, dock, panel, tareas, App, M_AVISO};
use crate::avisos::{self, Aviso, Cola, Dibujo, Energia, Registro, Repetidos};
use crate::geometria::{esquivar, en_hueco, esc, Rect};
use crate::idioma::{t, tf};
use crate::lienzo::{Imagen, Lienzo};
use crate::modelo::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::{s, w, HSTRING, PCWSTR};
use windows::Devices::Enumeration::*;
use windows::Foundation::TypedEventHandler;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Networking::WinSock::NL_NETWORK_CONNECTIVITY_HINT;
use windows::Win32::NetworkManagement::IpHelper::CancelMibChangeNotify2;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetVolumeInformationW};
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::IDLE_PRIORITY_CLASS;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{NotificationKinds, UserNotification};

pub const CLASE: PCWSTR = w!("ParcelaAviso");
const TRAS_RATON: u64 = 900;
const T_RED: usize = 30;
pub const DE_TECLA: usize = 1;
const DE_RED: usize = 2;

static LLEGAN: Mutex<Vec<Aviso>> = Mutex::new(vec![]);
static AJENAS: Mutex<Vec<String>> = Mutex::new(vec![]);
static REGISTRO: Mutex<Option<Registro>> = Mutex::new(None);
static ESCUCHA: AtomicU8 = AtomicU8::new(0);
static VISTAS: AtomicU32 = AtomicU32::new(0);
static FALLO: AtomicU32 = AtomicU32::new(0);
static ESCONDIDO: AtomicBool = AtomicBool::new(false);

fn mandar(ventana: isize, a: Aviso) {
    if let Ok(mut v) = LLEGAN.lock() {
        v.push(a);
    }
    unsafe {
        let _ = PostMessageW(Some(HWND(ventana as *mut _)), M_AVISO, WPARAM(0), LPARAM(0));
    }
}

fn ahora() -> u64 {
    unsafe { GetTickCount64() }
}

struct Escucha(Sender<u32>);

impl Escucha {
    fn nueva(ventana: isize) -> Option<Escucha> {
        let mut guarda = std::env::current_exe().ok().and_then(|exe| {
            std::process::Command::new(exe).args(["--cuidar-avisos", &std::process::id().to_string()]).creation_flags(IDLE_PRIORITY_CLASS.0).spawn().ok()
        })?;
        let (quita, llega) = channel();
        std::thread::spawn(move || {
            escuchar(ventana, llega);
            let _ = guarda.kill();
            let _ = guarda.wait();
        });
        Some(Escucha(quita))
    }

    fn terminar(self) {
        drop(self);
        devolver();
    }
}

pub fn cuidar(pid: u32) {
    tareas::esperar(pid);
    devolver();
}

fn la_suya() -> Option<HWND> {
    let mut antes = None;
    loop {
        let h = unsafe { FindWindowExW(None, antes, w!("Windows.UI.Core.CoreWindow"), None) }.ok().filter(|h| !h.is_invalid())?;
        if avisos::es_la_de_windows(&dock::titulo(h.0 as isize)) {
            return Some(h);
        }
        antes = Some(h);
    }
}

const TRANSPARENTE: isize = (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize;

fn esconder() {
    let Some(h) = la_suya() else { return ESCONDIDO.store(false, Ordering::Relaxed) };
    unsafe {
        let e = GetWindowLongPtrW(h, GWL_EXSTYLE);
        if e & TRANSPARENTE != TRANSPARENTE {
            SetWindowLongPtrW(h, GWL_EXSTYLE, e | TRANSPARENTE);
        }
        ESCONDIDO.store(SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).is_ok(), Ordering::Relaxed);
    }
}

fn devolver() {
    ESCONDIDO.store(false, Ordering::Relaxed);
    let Some(h) = la_suya() else { return };
    unsafe {
        let e = GetWindowLongPtrW(h, GWL_EXSTYLE);
        if e & TRANSPARENTE != 0 {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(h, GWL_EXSTYLE, e & !TRANSPARENTE);
        }
    }
}

fn esta_avisando() -> bool {
    la_suya().is_some_and(|h| unsafe {
        let mut tapada = 0u32;
        let r = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut tapada as *mut u32).cast(), 4);
        IsWindowVisible(h).as_bool() && r.is_ok() && tapada == 0
    })
}

/// Do not disturb has no public API. If this stops working, notices are shown.
fn en_silencio() -> bool {
    type Preguntar = unsafe extern "system" fn(*const u64, *const u8, *const u8, *mut u32, *mut u32, *mut u32) -> i32;
    const NO_MOLESTAR: u64 = 0x0D83_063E_A3BF_1C75;
    unsafe {
        let Some(f) = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| GetProcAddress(m, s!("NtQueryWnfStateData"))) else { return false };
        let (mut sello, mut v, mut n) = (0, 0u32, 4);
        let f = std::mem::transmute::<unsafe extern "system" fn() -> isize, Preguntar>(f);
        f(&NO_MOLESTAR, std::ptr::null(), std::ptr::null(), &mut sello, &mut v, &mut n) == 0 && n == 4 && matches!(v, 1 | 2)
    }
}

fn callada(app: &str) -> bool {
    if app.is_empty() {
        return false;
    }
    let clave = HSTRING::from(format!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\{app}"));
    [w!("ShowBanner"), w!("Enabled")].into_iter().any(|que| {
        let (mut v, mut n) = (1u32, 4u32);
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &clave, que, RRF_RT_REG_DWORD, None, Some((&mut v as *mut u32).cast()), Some(&mut n)) };
        r.is_ok() && v == 0
    })
}

fn leer(n: &UserNotification) -> Option<(String, Aviso)> {
    let info = n.AppInfo().ok();
    let app = info.as_ref().and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default();
    let de = info.and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default();
    let v = n.Notification().ok()?.Visual().ok()?.GetBinding(&HSTRING::from("ToastGeneric")).ok()?.GetTextElements().ok()?;
    let (titulo, texto) = avisos::partes(v.into_iter().filter_map(|x| x.Text().ok()).map(|x| x.to_string()).collect())?;
    let id = n.Id().ok()?;
    let ruta = if app.is_empty() { String::new() } else { format!("shell:AppsFolder\\{app}") };
    let dibujo = if ruta.is_empty() { Dibujo::Signo('\u{EA8F}') } else { Dibujo::De(ruta.clone()) };
    Some((app, Aviso { clave: format!("n{id}"), dibujo, de, titulo, texto, nivel: None, abre: ruta, id: Some(id) }))
}

fn cuando(n: &UserNotification) -> u64 {
    n.CreationTime().map_or_else(|_| ahora(), |t| t.UniversalTime as u64 / 10_000)
}

fn anotar(n: &UserNotification, app: &str, a: &Aviso, que: &'static str) {
    let ms = cuando(n) % 86_400_000;
    if let Ok(mut r) = REGISTRO.lock() {
        r.get_or_insert_default().anotar(ms, app, &a.texto, que);
    }
}

fn escuchar(ventana: isize, llega: Receiver<u32>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let l = UserNotificationListener::Current();
    let _ = l.as_ref().ok().and_then(|l| l.RequestAccessAsync().ok()?.join().ok());
    let mut vistas: Option<HashSet<u32>> = None;
    let mut suya_hasta = 0;
    let mut repetidos = Repetidos::default();
    loop {
        let mira = || -> windows::core::Result<Vec<UserNotification>> {
            let l = l.as_ref().map_err(|e| e.clone())?;
            if l.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
                return Err(E_ACCESSDENIED.into());
            }
            Ok(l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?.into_iter().collect())
        };
        let (como, espera) = match mira() {
            Ok(v) => {
                let ids: HashSet<u32> = v.iter().filter_map(|n| n.Id().ok()).collect();
                if vistas.is_none() {
                    v.iter().filter_map(|n| Some((n, leer(n)?))).for_each(|(n, (app, a))| anotar(n, &app, &a, "de antes"));
                }
                let antes = vistas.replace(ids.clone()).unwrap_or(ids);
                let nuevas: Vec<_> = v.iter().filter(|n| n.Id().is_ok_and(|i| !antes.contains(&i))).filter_map(|n| Some((n, leer(n)?))).collect();
                VISTAS.fetch_add(nuevas.len() as u32, Ordering::Relaxed);
                let silencio = !nuevas.is_empty() && en_silencio();
                for (n, (app, a)) in nuevas {
                    if AJENAS.lock().is_ok_and(|v| v.contains(&app)) {
                        anotar(n, &app, &a, "de Windows");
                        suya_hasta = ahora() + 3000;
                    } else if repetidos.es(cuando(n), &app, &a) {
                        anotar(n, &app, &a, "repetida");
                    } else if !silencio && !callada(&app) {
                        anotar(n, &app, &a, "de Desktyle");
                        mandar(ventana, a);
                    } else {
                        anotar(n, &app, &a, "callada");
                    }
                }
                if ahora() < suya_hasta || suya_hasta > 0 && esta_avisando() {
                    devolver();
                } else {
                    suya_hasta = 0;
                    esconder();
                }
                (1, 600)
            }
            Err(e) => {
                devolver();
                FALLO.store(e.code().0 as u32, Ordering::Relaxed);
                (if e.code() == E_ACCESSDENIED { 2 } else { 3 }, 4000)
            }
        };
        ESCUCHA.store(como, Ordering::Relaxed);
        match llega.recv_timeout(Duration::from_millis(espera)) {
            Ok(id) => {
                let _ = l.as_ref().map(|l| l.RemoveNotification(id));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    devolver();
    ESCUCHA.store(0, Ordering::Relaxed);
}

pub fn sin_permiso() -> bool {
    ESCUCHA.load(Ordering::Relaxed) == 2
}

pub fn informe() -> String {
    let como = match ESCUCHA.load(Ordering::Relaxed) {
        0 => return "apagadas".into(),
        1 => "bien".to_string(),
        2 => "sin permiso".to_string(),
        _ => format!("error {:08X}", FALLO.load(Ordering::Relaxed)),
    };
    format!("{como}, {} nuevas, la de Windows {}", VISTAS.load(Ordering::Relaxed), if ESCONDIDO.load(Ordering::Relaxed) { "escondida" } else { "sin esconder" }) + &REGISTRO.lock().ok().and_then(|r| Some(r.as_ref()?.informe())).unwrap_or_default()
}

struct VeRed(HANDLE);

impl VeRed {
    fn nueva(ventana: isize) -> Option<VeRed> {
        type Aviso = unsafe extern "system" fn(*const core::ffi::c_void, NL_NETWORK_CONNECTIVITY_HINT);
        type Avisar = unsafe extern "system" fn(Aviso, *const core::ffi::c_void, bool, *mut HANDLE) -> u32;
        unsafe extern "system" fn cambia(v: *const core::ffi::c_void, _: NL_NETWORK_CONNECTIVITY_HINT) {
            let _ = PostMessageW(Some(HWND(v as *mut _)), M_AVISO, WPARAM(DE_RED), LPARAM(0));
        }
        unsafe {
            let f = GetModuleHandleW(w!("iphlpapi.dll")).ok().and_then(|m| GetProcAddress(m, s!("NotifyNetworkConnectivityHintChange")))?;
            let mut h = HANDLE::default();
            let r = std::mem::transmute::<unsafe extern "system" fn() -> isize, Avisar>(f)(cambia, ventana as *const _, false, &mut h);
            (r == 0).then_some(VeRed(h))
        }
    }
}

impl Drop for VeRed {
    fn drop(&mut self) {
        unsafe {
            let _ = CancelMibChangeNotify2(self.0);
        }
    }
}

struct VeBluetooth(DeviceWatcher);

impl VeBluetooth {
    fn nuevo(ventana: isize) -> windows::core::Result<VeBluetooth> {
        let nada: windows_collections::IIterable<HSTRING> = Vec::<HSTRING>::new().into();
        let v = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(&HSTRING::from(aparatos::filtro(true)), &nada, DeviceInformationKind::AssociationEndpoint)?;
        let nombres: Arc<Mutex<HashMap<String, String>>> = Default::default();
        let listo = Arc::new(AtomicBool::new(false));
        let (n, l) = (nombres.clone(), listo.clone());
        v.Added(&TypedEventHandler::new(move |_, d: windows::core::Ref<DeviceInformation>| {
            let Some(d) = d.as_ref() else { return Ok(()) };
            let nombre = d.Name()?.to_string();
            if nombre.is_empty() {
                return Ok(());
            }
            if let Ok(mut n) = n.lock() {
                n.insert(d.Id()?.to_string(), nombre.clone());
            }
            if l.load(Ordering::Relaxed) {
                std::thread::spawn(move || unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                    for espera in [0, 2500] {
                        std::thread::sleep(Duration::from_millis(espera));
                        mandar(ventana, de_aparato(&nombre, true));
                    }
                });
            }
            Ok(())
        }))?;
        let l = listo.clone();
        v.Removed(&TypedEventHandler::new(move |_, d: windows::core::Ref<DeviceInformationUpdate>| {
            let Some(d) = d.as_ref() else { return Ok(()) };
            let quien = nombres.lock().ok().and_then(|mut n| {
                let x = n.remove(&d.Id().ok()?.to_string())?;
                (!n.values().any(|y| *y == x)).then_some(x)
            });
            if let Some(q) = quien.filter(|_| l.load(Ordering::Relaxed)) {
                mandar(ventana, de_aparato(&q, false));
            }
            Ok(())
        }))?;
        v.EnumerationCompleted(&TypedEventHandler::new(move |_, _| {
            listo.store(true, Ordering::Relaxed);
            Ok(())
        }))?;
        v.Start()?;
        Ok(VeBluetooth(v))
    }
}

impl Drop for VeBluetooth {
    fn drop(&mut self) {
        let _ = self.0.Stop();
    }
}

fn de_aparato(nombre: &str, conectado: bool) -> Aviso {
    let a = aparatos::con_bateria(false).into_iter().find(|a| a.nombre == nombre);
    let signo = a.as_ref().map_or('\u{E702}', |a| a.forma.signo());
    let texto = match a.and_then(|a| a.bateria).filter(|_| conectado) {
        Some(b) => tf("Conectado, batería al {} %", &[&b]),
        None => t(if conectado { "Conectado" } else { "Desconectado" }).into(),
    };
    Aviso::del_equipo(&format!("b{nombre}"), signo, nombre.into(), texto, "ms-settings:bluetooth")
}

fn de_unidad(letra: char, puesta: bool) -> Aviso {
    let raiz = format!("{letra}:\\");
    let clave = format!("u{letra}");
    if !puesta {
        return Aviso::del_equipo(&clave, '\u{E88E}', tf("Unidad {}", &[&format!("{letra}:")]), t("Desconectada").into(), "");
    }
    let r = HSTRING::from(&raiz);
    let (mut n, mut libre, mut todo) = ([0u16; 64], 0u64, 0u64);
    unsafe {
        let _ = GetVolumeInformationW(&r, Some(&mut n), None, None, None, None);
        let _ = GetDiskFreeSpaceExW(&r, None, Some(&mut todo), Some(&mut libre));
    }
    let nombre = String::from_utf16_lossy(&n).trim_end_matches('\0').trim().to_string();
    let titulo = if nombre.is_empty() { tf("Unidad {}", &[&format!("{letra}:")]) } else { format!("{nombre} ({letra}:)") };
    let texto = if todo > 0 { tf("{} libres de {}", &[&crate::equipo::tamano(libre), &crate::equipo::tamano(todo)]) } else { t("Conectada").into() };
    Aviso::del_equipo(&clave, '\u{E88E}', titulo, texto, &raiz)
}

fn bateria() -> Option<(i32, bool)> {
    let mut e = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut e).ok()? };
    (e.BatteryFlag & 128 == 0 && e.BatteryLifePercent <= 100).then_some((e.BatteryLifePercent as i32, e.ACLineStatus == 1))
}

const BRILLO: windows::core::GUID = windows::core::GUID::from_u128(0x8ffee2c6_2d01_46be_adb9_398addc5b4ff);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Parte {
    Cuerpo(usize),
    Cerrar(usize),
}

struct Fila {
    r: Rect,
    icono: Rect,
    de: Rect,
    titulo: Rect,
    texto: Rect,
    barra: Rect,
    cerrar: Rect,
}

/// The two windows: every notice, and the one for Caps and Num Lock.
const GENERAL: usize = 0;
const TECLAS: usize = 1;

#[derive(Default)]
struct Ventana {
    cola: Cola,
    hwnd: Option<HWND>,
    marco: Rect,
    zonas: Vec<(Parte, Rect)>,
    sobre: Option<Parte>,
    raton: Option<(i32, i32)>,
    sujeto: bool,
}

#[derive(Default)]
pub struct Avisos {
    ventanas: [Ventana; 2],
    escucha: Option<Escucha>,
    red: Option<VeRed>,
    con_red: Option<bool>,
    bluetooth: Option<VeBluetooth>,
    energia: Option<(i32, bool)>,
    brillo: Option<HPOWERNOTIFY>,
    brillo_visto: bool,
}

impl Avisos {
    pub fn rutas(&self) -> impl Iterator<Item = &str> {
        self.ventanas.iter().flat_map(|v| v.cola.vista()).filter_map(|a| if let Dibujo::De(r) = &a.dibujo { Some(r.as_str()) } else { None })
    }
}

const DE_LA_TECLA: &str = "tecla";

fn medir(v: &[&Aviso], txt: &mut Texto, e: &Estilo, k: f32, c: &Emergente) -> (i32, i32, Vec<Fila>) {
    let s = |v| esc(v, k);
    let (m, ic) = (s(14), s(36));
    let w = s(if v.iter().all(|a| a.clave == DE_LA_TECLA) { 296 } else { 360 });
    let aspa = if c.cruz == Cruz::Nunca { 0 } else { s(c.cruz_tamano + 11) };
    let tx = m + ic + s(12);
    let tw = w - tx - m - if aspa > 0 { aspa + s(4) } else { 0 };
    let mut y = 0;
    let filas = v
        .iter()
        .map(|a| {
            let tipo = de_texto(e, k);
            let (h1, h2) = (if a.de.is_empty() { 0 } else { s(17) }, s(20));
            let h3 = if a.texto.is_empty() { 0 } else { txt.alto(&a.texto, &tipo, tw).min(tipo.px * 9 / 2) };
            let h4 = if a.nivel.is_some() { s(14) } else { 0 };
            let dentro = (h1 + h2 + h3 + h4).max(ic);
            let h = dentro + 2 * s(12);
            let ty = y + s(12) + (dentro - h1 - h2 - h3 - h4) / 2;
            let derecha = !c.cruz_izquierda;
            let dx = if derecha { 0 } else { aspa };
            let f = Fila {
                r: Rect::new(0, y, w, h),
                icono: Rect::new(m + dx, y + s(12), ic, ic),
                de: Rect::new(tx + dx, ty, tw, h1),
                titulo: Rect::new(tx + dx, ty + h1, tw, h2),
                texto: Rect::new(tx + dx, ty + h1 + h2, tw, h3),
                barra: Rect::new(tx + dx, ty + h1 + h2 + h3 + s(6), tw, s(6)),
                cerrar: Rect::new(if derecha { w - s(6) - aspa } else { s(6) }, y + s(6), aspa, aspa),
            };
            y += h;
            f
        })
        .collect();
    (w, y, filas)
}

fn de_texto(e: &Estilo, k: f32) -> Tipo<'_> {
    Tipo { familia: &e.fuente, px: esc(13, k), negrita: false, color: e.texto_color, alfa: 215, alin: Alineacion::Izquierda, varias: true, sombra: false }
}

#[allow(clippy::too_many_arguments)]
fn dibujar(l: &mut Lienzo, v: &[&Aviso], filas: &[Fila], txt: &mut Texto, icono: &mut dyn FnMut(&str, i32) -> Option<Rc<Imagen>>, e: &Estilo, k: f32, c: &Emergente, sobre: Option<Parte>, encima: bool) {
    let s = |v| esc(v, k);
    let (color, tipo) = (e.texto_color, de_texto(e, k));
    let una = Tipo { varias: false, ..tipo };
    for (i, (a, f)) in v.iter().zip(filas).enumerate() {
        if i > 0 {
            l.caja(Rect::new(s(14), f.r.y, f.r.w - s(28), s(1).max(1)), 0., color, 26);
        }
        if sobre == Some(Parte::Cuerpo(i)) && !a.abre.is_empty() {
            l.caja(f.r.dentro(s(4)), s(10) as f32, color, 16);
        }
        let img = match &a.dibujo {
            Dibujo::De(r) => icono(r, f.icono.w),
            Dibujo::Signo(_) => None,
        };
        match (&a.dibujo, img) {
            (_, Some(img)) => l.imagen(&img, f.icono.x + (f.icono.w - img.w) / 2, f.icono.y + (f.icono.h - img.h) / 2, 255),
            (d, _) => {
                l.caja(f.icono, s(10) as f32, e.acento, 40);
                if let Dibujo::Signo(g) = d {
                    txt.dibujar(l, &g.to_string(), f.icono, &Tipo { familia: SIGNOS, px: s(18), color: e.acento, alfa: 255, alin: Alineacion::Centro, ..una });
                }
            }
        }
        txt.dibujar(l, &a.de, f.de, &Tipo { px: s(12), alfa: 170, ..una });
        txt.dibujar(l, &a.titulo, f.titulo, &Tipo { px: s(14), negrita: true, alfa: 255, ..una });
        txt.dibujar(l, &a.texto, f.texto, &tipo);
        if let Some(n) = a.nivel {
            let radio = f.barra.h as f32 / 2.;
            l.caja(f.barra, radio, color, 45);
            l.caja(Rect { w: ((f.barra.w as f32 * n) as i32).max(f.barra.h), ..f.barra }, radio, e.acento, 255);
        }
        let en_ella = sobre == Some(Parte::Cerrar(i));
        let cruz = fuerza_de_la_cruz(c, encima);
        if f.cerrar.w > 0 && (cruz > 0 || en_ella) {
            if en_ella {
                l.caja(f.cerrar, f.cerrar.w as f32 / 2., color, 30);
            }
            let (x, y) = (f.cerrar.x as f32 + f.cerrar.w as f32 / 2., f.cerrar.y as f32 + f.cerrar.h as f32 / 2.);
            let lado = s(c.cruz_tamano) as f32;
            for d in [-1., 1.] {
                let h = lado / 2. * 0.86;
                l.trazo(&[(x - h, y - h * d), (x + h, y + h * d)], (lado * 0.14).max(1.2), |_| color, if en_ella { 255 } else { cruz });
            }
        }
    }
}

pub fn ejemplo() -> Aviso {
    Aviso { de: "Desktyle".into(), ..Aviso::del_equipo("prueba", '\u{EA8F}', t("Así se ven los avisos").into(), t("Con el ratón encima se quedan.").into(), "") }
}

pub fn ejemplo_de_teclas() -> Aviso {
    Aviso::del_equipo(DE_LA_TECLA, '\u{E8E9}', t("Mayúsculas activadas").into(), String::new(), "")
}

pub fn ejemplos() -> [Aviso; 7] {
    let e = |g, titulo: String, texto: String| Aviso::del_equipo("", g, titulo, texto, "");
    [
        Aviso { de: "WhatsApp".into(), ..e('\u{E8BD}', t("Una amiga").into(), t("¿Quedamos el sábado?").into()) },
        ejemplo_de_teclas(),
        Aviso { nivel: Some(0.7), ..e('\u{E706}', tf("Brillo al {} %", &[&70]), String::new()) },
        e('\u{E85F}', t("Cargador conectado").into(), tf("Batería al {} %", &[&54])),
        e('\u{E88E}', "USB (E:)".into(), tf("{} libres de {}", &[&"12 GB", &"32 GB"])),
        e('\u{E701}', t("Hay internet").into(), t("Conectado por Wi-Fi").into()),
        e('\u{E7F6}', t("Auriculares").into(), tf("Conectado, batería al {} %", &[&80])),
    ]
}

pub fn muestra(txt: &mut Texto, cfg: &Config, k: f32, a: &Aviso) -> Imagen {
    let e = estilo(cfg);
    let v = [a];
    let (w, h, filas) = medir(&v, txt, &e, k, &cfg.emergente);
    let mut img = Imagen { w, h, px: vec![0; (w * h) as usize] };
    let mut l = Lienzo::nuevo(w, h, &mut img.px);
    panel::marco(&mut l, Rect::new(0, 0, w, h), &e, k, false);
    dibujar(&mut l, &v, &filas, txt, &mut |_, _| None, &e, k, &cfg.emergente, None, true);
    img
}

pub fn de_siempre(c: &crate::modelo::Avisos, teclas: bool, a: Rect, w: i32, h: i32, k: f32) -> Rect {
    let (abajo, lado) = if teclas { (c.de_teclas.abajo, c.de_teclas.lado) } else { (c.abajo, c.lado) };
    let como = Emergente { abajo, lado, ..Default::default() };
    super::emergente::de_siempre(&como, a, w, h, k)
}

impl App {
    pub fn avisos_al_dia(&mut self) {
        let c = &self.cfg.emergente.avisos;
        let (a, ventana) = (&mut self.avisos, self.hwnd.0 as isize);
        if let Ok(mut v) = AJENAS.lock() {
            v.clone_from(&c.de_windows);
        }
        if c.notificaciones && a.escucha.is_none() {
            a.escucha = Escucha::nueva(ventana);
        } else if !c.notificaciones {
            a.escucha.take().into_iter().for_each(Escucha::terminar);
        }
        if c.internet && a.red.is_none() {
            a.red = VeRed::nueva(ventana);
            a.con_red = a.red.as_ref().map(|_| hay_internet());
        } else if !c.internet {
            (a.red, a.con_red) = (None, None);
        }
        if c.bluetooth && a.bluetooth.is_none() {
            a.bluetooth = VeBluetooth::nuevo(ventana).ok();
        } else if !c.bluetooth {
            a.bluetooth = None;
        }
        a.energia = if c.energia { a.energia.or_else(bateria) } else { None };
        if c.brillo && a.brillo.is_none() {
            a.brillo_visto = false;
            a.brillo = unsafe { RegisterPowerSettingNotification(HANDLE(self.hwnd.0), &BRILLO, DEVICE_NOTIFY_WINDOW_HANDLE) }.ok();
        } else if !c.brillo {
            if let Some(b) = a.brillo.take() {
                unsafe {
                    let _ = UnregisterPowerSettingNotification(b);
                }
            }
        }
    }

    pub fn avisos_quitar(&mut self) {
        self.avisos.escucha.take().into_iter().for_each(Escucha::terminar);
        (self.avisos.red, self.avisos.bluetooth) = (None, None);
    }

    pub fn avisos_llegan(&mut self, que: usize, dato: isize) {
        match que {
            DE_TECLA => {
                let (numeros, puesta) = (dato >> 1 != 0, dato & 1 != 0);
                let titulo = t(match (numeros, puesta) {
                    (false, true) => "Mayúsculas activadas",
                    (false, false) => "Mayúsculas desactivadas",
                    (true, true) => "Teclado numérico activado",
                    (true, false) => "Teclado numérico desactivado",
                });
                let signo = if numeros { '\u{E8EF}' } else { '\u{E8E9}' };
                self.avisar(Aviso::del_equipo(DE_LA_TECLA, signo, titulo.into(), String::new(), ""));
            }
            DE_RED => unsafe {
                SetTimer(Some(self.hwnd), T_RED, 2500, None);
            },
            _ => {
                let v = LLEGAN.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
                v.into_iter().for_each(|a| self.avisar(a));
            }
        }
    }

    pub fn avisos_reloj(&mut self, id: usize) -> bool {
        if id == T_RED && self.avisos.con_red.is_some() {
            let hay = hay_internet();
            if self.avisos.con_red.replace(hay) != Some(hay) {
                let r = tareas::red();
                let titulo = t(if hay { "Hay internet" } else { "Sin internet" });
                self.avisar(Aviso::del_equipo("red", tareas::signo_red(r.por), titulo.into(), t(r.nombre()).into(), "ms-settings:network-status"));
            }
        }
        id == T_RED
    }

    pub unsafe fn avisos_energia(&mut self, wp: WPARAM, lp: LPARAM) {
        if wp.0 as u32 == PBT_POWERSETTINGCHANGE && lp.0 != 0 {
            let p = &*(lp.0 as *const POWERBROADCAST_SETTING);
            if p.PowerSetting == BRILLO && p.DataLength >= 4 {
                let v = p.Data.as_ptr().cast::<u32>().read_unaligned().min(100);
                if std::mem::replace(&mut self.avisos.brillo_visto, true) {
                    let a = Aviso::del_equipo("brillo", '\u{E706}', tf("Brillo al {} %", &[&v]), String::new(), "");
                    self.avisar(Aviso { nivel: Some(v as f32 / 100.), ..a });
                }
            }
        }
        let (Some(antes), Some(ahora)) = (self.avisos.energia, bateria()) else { return };
        self.avisos.energia = Some(ahora);
        let Some(que) = avisos::energia(antes, ahora) else { return };
        let titulo = t(match que {
            Energia::Enchufado => "Cargador conectado",
            Energia::Desenchufado => "Cargador desconectado",
            Energia::Baja => "Queda poca batería",
        });
        self.avisar(Aviso::del_equipo("energia", tareas::signo_bateria(ahora), titulo.into(), tf("Batería al {} %", &[&ahora.0]), "ms-settings:powersleep"));
    }

    pub unsafe fn avisos_aparato(&mut self, wp: WPARAM, lp: LPARAM) {
        const LLEGA: usize = 0x8000;
        const SE_VA: usize = 0x8004;
        if !self.cfg.emergente.avisos.unidades || !matches!(wp.0, LLEGA | SE_VA) || lp.0 == 0 {
            return;
        }
        let d = std::slice::from_raw_parts(lp.0 as *const u32, 3);
        if d[1] != 2 || d[0] < 18 {
            return;
        }
        let d = std::slice::from_raw_parts(lp.0 as *const u32, 4);
        let de_red = *(lp.0 as *const u16).add(8) & 2 != 0;
        let ventana = self.hwnd.0 as isize;
        for u in avisos::unidades(d[3]).into_iter().filter(|_| !de_red) {
            std::thread::spawn(move || mandar(ventana, de_unidad(u, wp.0 == LLEGA)));
        }
    }

    pub fn avisar(&mut self, a: Aviso) {
        if colocar::abierto() || no_molestar() {
            return;
        }
        let (c, i) = (&self.cfg.emergente, if a.clave == DE_LA_TECLA { TECLAS } else { GENERAL });
        let segundos = if i == TECLAS { c.avisos.de_teclas.segundos } else { c.segundos };
        self.avisos.ventanas[i].cola.meter(a, ahora() + segundos.max(1) as u64 * 1000);
        self.avisos_pintar(i);
    }

    pub fn avisos_prueba(&mut self) {
        let c = &self.cfg.emergente.avisos;
        let (teclas, otros) = (c.teclas, c.otros());
        if c.notificaciones && ESCUCHA.load(Ordering::Relaxed) == 1 {
            self.globo("Así se ven los avisos", t("Con el ratón encima se quedan."));
        } else if otros {
            self.avisar(ejemplo());
        }
        if teclas {
            self.avisar(ejemplo_de_teclas());
        }
    }

    pub fn avisos_repintar(&mut self) {
        (0..2).filter(|i| self.avisos.ventanas[*i].hwnd.is_some()).collect::<Vec<_>>().into_iter().for_each(|i| self.avisos_pintar(i));
    }

    fn avisos_pintar(&mut self, i: usize) {
        let mut otros = self.emergente.a_la_vista();
        otros.extend(self.avisos.ventanas.iter().take(i).filter(|v| v.hwnd.is_some()).map(|v| v.marco));
        let a = &mut self.avisos.ventanas[i];
        if a.cola.vacia() {
            return self.avisos_cerrar(i);
        }
        let c = &self.cfg.emergente;
        let (sitio, tamano) = if i == TECLAS { (c.avisos.de_teclas.sitio.as_ref(), c.avisos.de_teclas.tamano) } else { (c.avisos.sitio.as_ref(), c.tamano) };
        let Some(m) = pantalla_de(&self.monitores, sitio.map_or("", |s| &s.pantalla)) else { return };
        let (e, k) = (estilo(&self.cfg), m.escala * tamano as f32 / 100.);
        let v: Vec<&Aviso> = a.cola.vista().collect();
        let (w, h, filas) = medir(&v, &mut self.texto, &e, k, c);
        let marco = match sitio {
            Some(s) => en_hueco(m.area, w, h, (s.x, s.y)),
            None => de_siempre(&c.avisos, i == TECLAS, m.area, w, h, k),
        };
        let nueva = a.hwnd.is_none();
        let marco = match (i, nueva) {
            (TECLAS, true) => esquivar(marco, &otros, m.area, esc(8, k)),
            (TECLAS, false) => esquivar(Rect { y: a.marco.y, ..marco }, &otros, m.area, esc(8, k)),
            _ => marco,
        };
        if nueva {
            let x = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            a.hwnd = unsafe { CreateWindowExW(x, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).ok() };
            let r = cursor();
            (a.raton, a.sobre) = (Some((r.x, r.y)), None);
        }
        let Some(ventana) = a.hwnd else { return };
        let Some(mut buf) = Bufer::nuevo(w, h) else { return };
        let dc = buf.dc;
        let mut l = Lienzo::nuevo(w, h, buf.px());
        movimiento::marco(&mut l, Rect::new(0, 0, w, h), &e, k, false);
        dibujar(&mut l, &v, &filas, &mut self.texto, &mut |r, px| self.iconos.pedir(r, px, 0), &e, k, c, a.sobre, a.sobre.is_some());
        let cinta = movimiento::borde(&mut buf, Rect::new(0, 0, w, h), &e, k, 100);
        a.marco = marco;
        a.zonas = filas.iter().enumerate().map(|(i, f)| (Parte::Cerrar(i), f.cerrar)).chain(filas.iter().enumerate().map(|(i, f)| (Parte::Cuerpo(i), f.r))).collect();
        unsafe {
            if nueva {
                let abajo = marco.y + h / 2 > m.area.y + m.area.h / 2;
                animar::aparecer(ventana, marco, esc(if abajo { 12 } else { -12 }, k), crate::transicion::RAPIDO);
            }
            poner_capa_quieta(ventana, marco, (0, 0), dc, 255);
            if nueva {
                let _ = ShowWindow(ventana, SW_SHOWNOACTIVATE);
                SetTimer(Some(ventana), 1, 200, None);
            }
        }
        movimiento::seguir(ventana, cinta, buf, marco, 255);
    }

    pub fn avisos_cerrar_todos(&mut self) {
        (0..2).for_each(|i| self.avisos_cerrar(i));
    }

    fn avisos_cerrar(&mut self, i: usize) {
        let a = &mut self.avisos.ventanas[i];
        let Some(h) = a.hwnd.take() else { return };
        (a.sobre, a.zonas) = Default::default();
        a.cola = Cola::default();
        unsafe {
            let _ = KillTimer(Some(h), 1);
            let _ = DestroyWindow(h);
        }
        self.podar_iconos();
    }

    fn avisos_raton(&mut self, i: usize) {
        let a = &mut self.avisos.ventanas[i];
        let p = cursor();
        if a.raton.is_some_and(|r| r != (p.x, p.y)) {
            a.raton = None;
        }
        let dentro = a.raton.is_none() && a.marco.contiene(p.x, p.y);
        if dentro || a.sujeto {
            a.cola.alargar(ahora() + TRAS_RATON);
        }
        let sobre = if dentro { a.zonas.iter().find(|z| z.1.contiene(p.x - a.marco.x, p.y - a.marco.y)).map(|z| z.0) } else { None };
        let cambia = std::mem::replace(&mut a.sobre, sobre) != sobre;
        let tapado = i == TECLAS && self.emergente.a_la_vista().iter().any(|r| r.pisa(&a.marco));
        if a.cola.caducar(ahora()) || cambia || tapado {
            self.avisos_pintar(i);
        }
    }
}

fn hay_internet() -> bool {
    let r = tareas::red();
    r.por != crate::tareas::Red::Nada && !r.sin_internet
}

fn ir(a: &Aviso) {
    let id = a.abre.strip_prefix("shell:AppsFolder\\").map(str::to_lowercase);
    let abierta = id.and_then(|id| {
        dock::abiertas().into_iter().find(|h| unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(dock::hwnd(*h), Some(&mut pid));
            dock::programa_de(dock::hwnd(*h), pid).id == id
        })
    });
    match abierta {
        Some(h) => unsafe { dock::traer_delante(h) },
        None if !a.abre.is_empty() => archivos::abrir(&a.abre),
        None => {}
    }
}

fn pulsar(v: usize, p: Parte) {
    let (Parte::Cuerpo(i) | Parte::Cerrar(i)) = p;
    let quien = con(|a| {
        let x = a.avisos.ventanas[v].cola.sacar(i);
        a.avisos_pintar(v);
        if let (Parte::Cuerpo(_), Some(id), Some(e)) = (p, x.as_ref().and_then(|x| x.id), &a.avisos.escucha) {
            let _ = e.0.send(id);
        }
        x
    });
    if let (Parte::Cuerpo(_), Some(Some(x))) = (p, quien) {
        ir(&x);
    }
}

fn menu_de(h: HWND, i: usize) {
    let app = con(|a| {
        let x = a.avisos.ventanas[GENERAL].cola.vista().nth(i).filter(|x| x.id.is_some())?;
        x.abre.strip_prefix("shell:AppsFolder\\").map(str::to_string)
    });
    let Some(app) = app.flatten() else { return };
    con(|a| a.avisos.ventanas[GENERAL].sujeto = true);
    let elige = menu::mostrar(h, vec![item("Dejar los de esta app a Windows", ())]);
    con(|a| a.avisos.ventanas[GENERAL].sujeto = false);
    if elige.is_some() {
        super::editar(|c| c.emergente.avisos.de_windows.push(app));
        con(|a| {
            a.avisos.ventanas[GENERAL].cola.sacar(i);
            a.avisos_pintar(GENERAL);
        });
    }
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(v) = con(|a| a.avisos.ventanas.iter().position(|v| v.hwnd == Some(h))).flatten() else { return DefWindowProcW(h, m, wp, lp) };
    let en = || con(|a| a.avisos.ventanas[v].zonas.iter().find(|z| z.1.contiene(lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32)).map(|z| z.0)).flatten();
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER | WM_MOUSEMOVE => {
            con(|a| a.avisos_raton(v));
        }
        WM_LBUTTONUP => en().into_iter().for_each(|p| pulsar(v, p)),
        WM_RBUTTONUP => {
            if let (GENERAL, Some(Parte::Cuerpo(i))) = (v, en()) {
                menu_de(h, i);
            }
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
