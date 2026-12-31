//! Windows 10 style taskbar. The original is only hidden, and a second process brings it back if this one crashes.

use super::movimiento;
use super::bandeja::{self, Bandeja};
use super::barra::{de_windows, marco_de, pantalla_llena};
use super::dock::{self, Programas};
use super::flotante::{self, Que};
use super::menu_barra::{Menu, Orden};
use super::texto::Tipo;
use super::util::*;
use super::volumen::{self, Orden as OrdenVolumen, Volumen};
use super::{animar, archivos, barra_windows, con, editar, modo, panel, tecla, App, M_AVISOS, M_SIN_GUARDA, M_VOLUMEN_BARRA};
use crate::color::Color;
use crate::geometria::{esc, Rect};
use crate::idioma::{t, tf};
use crate::lienzo::Lienzo;
use crate::modelo::*;
use crate::tareas::{colocar, conexion, Adaptador, Boton, Conexion, Cosa, Pide, Red};
use std::cell::RefCell;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Instant;
use windows::core::{implement, s, w, PCWSTR, Ref};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetBestInterface, GetIfTable2Ex, MibIfTableNormalWithoutStatistics, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::NL_NETWORK_CONNECTIVITY_HINT;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_SHIFT, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, ReleaseCapture, SetCapture, TrackMouseEvent, HKL, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaTareas");
const HSHELL_RUDEAPPACTIVATED: u32 = HSHELL_WINDOWACTIVATED | 0x8000;
const HSHELL_FLASH: u32 = HSHELL_REDRAW | 0x8000;
const T_RELOJ: usize = 1;
const T_LETRERO: usize = 2;
const T_FUERA: usize = 3;
/// Milliseconds over an icon before its previews open or replace the ones of another.
const CAMBIO: u32 = 500;
const T_ANIMA: usize = 4;
const T_ARRASTRE: usize = 5;
pub const SIGNOS: &str = "Segoe MDL2 Assets";
const MARCA: &str = "barra-escondida";

static SUELTA: AtomicBool = AtomicBool::new(false);
static VENTANA: AtomicIsize = AtomicIsize::new(0);
static AVISO_DEL_SHELL: AtomicU32 = AtomicU32::new(0);

pub fn ventana() -> Option<HWND> {
    let h = HWND(VENTANA.load(Ordering::Relaxed) as *mut _);
    (!h.is_invalid() && unsafe { IsWindow(Some(h)) }.as_bool()).then_some(h)
}

#[derive(Clone, PartialEq, Default)]
pub struct Estado {
    pub hora: String,
    pub fecha: String,
    pub red: Conexion,
    pub bateria: Option<(i32, bool)>,
    pub ahorro: bool,
    pub queda: Option<u32>,
    pub nivel: (f32, bool),
    pub idioma: Option<String>,
}

#[derive(Default)]
pub struct Tareas {
    hwnd: Option<HWND>,
    suya: isize,
    gancho: Option<HWINEVENTHOOK>,
    bandeja: Option<Bandeja>,
    volumen: Option<Volumen>,
    pub programas: Programas,
    pub avisos: Vec<bandeja::Icono>,
    pub estado: Estado,
    sitios: Vec<(Cosa, Rect)>,
    pub marco: Rect,
    pub escala: f32,
    visible: bool,
    px: i32,
    sobre: Option<Cosa>,
    pulsada: Option<Cosa>,
    desde: i32,
    movido: bool,
    pub bajada: Option<(isize, std::time::Instant)>,
    quieto: (i32, i32),
    llaman: Vec<isize>,
    botones: Vec<(Cosa, String, Boton)>,
    paso: Option<Instant>,
    tic: u32,
    alineacion: Option<u32>,
    pub fallo: Option<&'static str>,
    guarda: Option<Guarda>,
}

impl Tareas {
    pub fn puesta(&self) -> bool {
        self.hwnd.is_some()
    }

    pub fn usa(&self, ruta: &str, px: i32) -> bool {
        self.hwnd.is_some() && px == self.px && self.programas.piezas.iter().any(|p| p.ruta == ruta)
    }

    fn en(&self, x: i32, y: i32) -> Option<Cosa> {
        self.sitios.iter().find(|s| s.1.contiene(x, y)).map(|s| s.0)
    }

    fn pieza(&self, c: Cosa) -> Option<&dock::Pieza> {
        let Cosa::Programa(i) = c else { return None };
        self.programas.piezas.get(i)
    }

    fn claves(&self) -> Vec<String> {
        self.programas.piezas.iter().map(|p| crate::tareas::clave(&p.ruta, &p.quien.id)).collect()
    }

    fn agarrado(&self) -> bool {
        self.movido || matches!(self.pulsada, Some(Cosa::Programa(_)))
    }

    fn reordenar(&mut self, v: &[usize]) {
        let p = &mut self.programas.piezas;
        *p = v.iter().filter_map(|i| p.get(*i).cloned()).collect();
    }

    pub fn ventanas_de(&self, c: Cosa) -> Vec<isize> {
        self.pieza(c).map(|p| p.ventanas.clone()).unwrap_or_default()
    }

    pub fn ruta_de(&self, c: Cosa) -> Option<String> {
        self.pieza(c).map(|p| p.ruta.clone())
    }

    pub fn bajo_el_raton(&self) -> Option<Cosa> {
        self.sobre
    }

    pub fn lado_icono(&self) -> i32 {
        self.px
    }

    pub fn informe(&self) -> String {
        if self.hwnd.is_none() {
            return format!("no está{}", self.fallo.map(|f| format!("; {f}")).unwrap_or_default());
        }
        let suya = de_windows().map(|h| unsafe { IsWindowVisible(h) }.as_bool());
        let sin = self.avisos.iter().filter(|a| a.imagen.is_none()).count();
        format!("{:?}, escala {}, {}; {} programas; {} iconos junto al reloj, {}, {} a la vista, {sin} sin dibujo; la de Windows, a la vista: {suya:?}; {:?}, batería {:?}, volumen {:?}; red, {}", self.marco, self.escala, if self.visible { "se ve" } else { "escondida" }, self.programas.piezas.len(), self.avisos.len(), bandeja::informe(), self.fijos().count(), self.estado.red, self.estado.bateria, self.estado.nivel, informe_de_red())
    }

    pub fn sitio(&self, c: Cosa) -> Option<Rect> {
        self.sitios.iter().find(|s| s.0 == c).map(|s| Rect { x: s.1.x + self.marco.x, y: s.1.y + self.marco.y, ..s.1 })
    }

    pub fn guardados(&self) -> Vec<bandeja::Icono> {
        self.avisos.iter().filter(|i| !i.fijo).cloned().collect()
    }

    pub fn texto_oculto(&self, i: usize) -> Option<String> {
        self.guardados().get(i).map(|a| a.texto.clone())
    }

    fn fijos(&self) -> impl Iterator<Item = &bandeja::Icono> {
        self.avisos.iter().filter(|i| i.fijo)
    }
}

pub fn devolver(dir: &Path, de: Option<u32>) {
    let marca = dir.join(MARCA);
    let Ok(t) = std::fs::read_to_string(&marca) else { return };
    let mut n = t.lines().map(|l| l.trim().parse::<u32>().ok());
    let (quien, alineacion) = (n.next().flatten(), n.next().flatten());
    if de.is_some() && quien != de {
        return;
    }
    if let Some(b) = de_windows() {
        unsafe {
            let _ = ShowWindow(b, SW_SHOWNA);
        }
    }
    if let Some(a) = alineacion.filter(|a| *a != barra_windows::alineacion()) {
        barra_windows::poner_alineacion(a);
    }
    let _ = std::fs::remove_file(marca);
}

/// Doesn't wait for Explorer, so it works even if this process is about to end.
pub fn ensenar_la_de_windows() {
    SUELTA.store(true, Ordering::Relaxed);
    if let Some(b) = de_windows() {
        let _ = unsafe { ShowWindowAsync(b, SW_SHOWNA) };
    }
}

pub fn devolver_si_esta() {
    if de_windows().is_some_and(|b| !unsafe { IsWindowVisible(b) }.as_bool()) {
        ensenar_la_de_windows();
    }
}

/// The second process: waits for the first one to end and restores Windows.
pub fn cuidar(dir: &Path, pid: u32) {
    esperar(pid);
    let suya = std::fs::read_to_string(dir.join(MARCA)).is_ok_and(|t| t.lines().next().is_some_and(|l| l.trim() == pid.to_string()));
    if !suya {
        return;
    }
    ensenar_la_de_windows();
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        match de_windows() {
            Some(b) if !unsafe { IsWindowVisible(b) }.as_bool() => ensenar_la_de_windows(),
            _ => break,
        }
    }
    devolver(dir, Some(pid));
    let iconos = dir.join("iconos-ocultos");
    if iconos.exists() {
        super::escritorio::mostrar_iconos(true);
        let _ = std::fs::remove_file(iconos);
    }
    super::cursores::quitar(dir);
    super::sonidos::quitar(dir);
}

/// An intermediate process, so ending Desktyle's process tree doesn't end the guard too.
pub fn soltar_guarda(pid: u32) -> i32 {
    let abrir = || {
        let exe = std::env::current_exe().ok()?;
        std::process::Command::new(exe).args(["--cuidar-barra", &pid.to_string()]).creation_flags(ABOVE_NORMAL_PRIORITY_CLASS.0).spawn().ok()
    };
    abrir().map_or(0, |h| h.id() as i32)
}

/// If the guard is closed, the Windows taskbar comes back until a new one starts.
struct Guarda {
    proceso: HANDLE,
    en_paz: Arc<AtomicBool>,
}

impl Guarda {
    fn nueva(ventana: HWND) -> Option<Guarda> {
        let exe = std::env::current_exe().ok()?;
        let fin = std::process::Command::new(exe).args(["--soltar-guarda", &std::process::id().to_string()]).status().ok()?;
        let pid = fin.code().filter(|p| *p != 0)? as u32;
        let permisos = PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
        let proceso = unsafe { OpenProcess(permisos, false, pid) }.ok()?;
        let en_paz = Arc::new(AtomicBool::new(false));
        let (suya, paz, ventana) = (proceso.0 as isize, en_paz.clone(), ventana.0 as isize);
        SUELTA.store(false, Ordering::Relaxed);
        let vigila = std::thread::Builder::new().stack_size(64 << 10).spawn(move || unsafe {
            let suya = HANDLE(suya as *mut _);
            WaitForSingleObject(suya, INFINITE);
            let _ = CloseHandle(suya);
            if !paz.load(Ordering::Relaxed) {
                ensenar_la_de_windows();
                std::thread::sleep(std::time::Duration::from_millis(1500));
                if !paz.load(Ordering::Relaxed) {
                    let _ = PostMessageW(Some(HWND(ventana as *mut _)), M_SIN_GUARDA, WPARAM(0), LPARAM(0));
                }
            }
        });
        if vigila.is_err() {
            unsafe {
                let _ = TerminateProcess(proceso, 0);
                let _ = CloseHandle(proceso);
            }
            return None;
        }
        Some(Guarda { proceso, en_paz })
    }

    fn despedir(self) {
        self.en_paz.store(true, Ordering::Relaxed);
        let _ = unsafe { TerminateProcess(self.proceso, 0) };
    }
}

pub fn esperar(pid: u32) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return };
        let _ = windows::Win32::System::ProcessStatus::EmptyWorkingSet(GetCurrentProcess());
        WaitForSingleObject(p, INFINITE);
        let _ = CloseHandle(p);
    }
}

unsafe extern "system" fn al_salir(_: HWINEVENTHOOK, _: u32, h: HWND, objeto: i32, _: i32, _: u32, _: u32) {
    if objeto == 0 && !SUELTA.load(Ordering::Relaxed) && con(|a| a.tareas.suya == h.0 as isize && a.tareas.hwnd.is_some() || a.sin_barra.suya == h.0 as isize && a.sin_barra.puesta()) == Some(true) {
        let _ = ShowWindowAsync(h, SW_HIDE);
    }
}

fn adaptadores() -> Vec<(Adaptador, String)> {
    let mut tabla: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2Ex(MibIfTableNormalWithoutStatistics, &mut tabla) != NO_ERROR || tabla.is_null() {
            return Vec::new();
        }
        let filas = std::slice::from_raw_parts((*tabla).Table.as_ptr(), (*tabla).NumEntries as usize);
        let v = filas
            .iter()
            .filter(|f| f.OperStatus == IfOperStatusUp && f.InterfaceAndOperStatusFlags._bitfield & 2 == 0 && f.Type != 24)
            .map(|f| (Adaptador { indice: f.InterfaceIndex, wifi: f.Type == 71, fisico: f.InterfaceAndOperStatusFlags._bitfield & 1 != 0 }, de_z(&f.Description)))
            .collect();
        FreeMibTable(tabla as *const _);
        v
    }
}

fn nivel_de_red() -> i32 {
    type Preguntar = unsafe extern "system" fn(*mut NL_NETWORK_CONNECTIVITY_HINT) -> u32;
    unsafe {
        let Some(f) = GetModuleHandleW(w!("iphlpapi.dll")).ok().and_then(|m| GetProcAddress(m, s!("GetNetworkConnectivityHint"))) else { return 0 };
        let mut n = NL_NETWORK_CONNECTIVITY_HINT::default();
        if std::mem::transmute::<unsafe extern "system" fn() -> isize, Preguntar>(f)(&mut n) == 0 { n.ConnectivityLevel.0 } else { 0 }
    }
}

fn mejor_salida() -> Option<u32> {
    let mut i = 0;
    (unsafe { GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut i) } == 0).then_some(i)
}

pub fn red() -> Conexion {
    if cfg!(feature = "wine") {
        let t = std::fs::read_to_string("Z:\\tmp\\red.txt").unwrap_or_else(|_| "wifi 3".into());
        let (por, n) = t.trim().split_once(' ').unwrap_or(("", "1"));
        let a = Adaptador { indice: 1, wifi: por == "wifi", fisico: !por.is_empty() };
        return conexion(&[a], Some(1), n.parse().unwrap_or(0));
    }
    let v: Vec<_> = adaptadores().into_iter().map(|(a, _)| a).collect();
    conexion(&v, mejor_salida(), nivel_de_red())
}

fn informe_de_red() -> String {
    let mejor = mejor_salida();
    let v: Vec<_> = adaptadores()
        .into_iter()
        .map(|(a, n)| format!("{n} ({}{}{})", if a.wifi { "Wi-Fi" } else { "otro" }, if a.fisico { "" } else { ", virtual" }, if Some(a.indice) == mejor { ", el que usa" } else { "" }))
        .collect();
    format!("nivel {}: {}", nivel_de_red(), v.join("; "))
}

pub fn hora(segundos: bool) -> (String, String) {
    unsafe {
        let (mut h, mut f) = ([0u16; 64], [0u16; 64]);
        GetTimeFormatEx(PCWSTR::null(), if segundos { TIME_FORMAT_FLAGS(0) } else { TIME_NOSECONDS }, None, PCWSTR::null(), Some(&mut h));
        GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, None, PCWSTR::null(), Some(&mut f), PCWSTR::null());
        (de_z(&h), de_z(&f))
    }
}

pub fn signo_bateria((carga, enchufada): (i32, bool)) -> char {
    let n = (carga + 5) / 10;
    let c = match (enchufada, n) {
        (false, 10..) => 0xE83F,
        (false, n) => 0xE850 + n.max(0) as u32,
        (true, 10..) => 0xEA93,
        (true, 9) => 0xE83E,
        (true, n) => 0xE85A + n.max(0) as u32,
    };
    char::from_u32(c).unwrap_or(' ')
}

pub fn signo_volumen((n, silencio): (f32, bool)) -> char {
    match (n * 100.).round() as i32 {
        _ if silencio => '\u{E74F}',
        0 => '\u{E992}',
        1..=33 => '\u{E993}',
        34..=66 => '\u{E994}',
        _ => '\u{E995}',
    }
}

pub fn signo_red(r: Red) -> char {
    match r {
        Red::Nada => '\u{F384}',
        Red::Cable => '\u{E839}',
        Red::Wifi => '\u{E701}',
    }
}

pub fn animaciones_de_windows() -> bool {
    let mut si = windows::core::BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&mut si as *mut windows::core::BOOL).cast()), Default::default()) };
    si.as_bool()
}

pub fn colores(c: &Config) -> (Color, i32, Color) {
    let k = &c.tareas;
    if k.como_parcelas {
        return (c.estilo.fondo, k.opacidad, c.estilo.texto_color);
    }
    let fondo = match (k.color_propio, modo::barra_clara()) {
        (true, _) => k.color,
        (_, true) => Color(238, 238, 238),
        _ => Color(16, 16, 16),
    };
    (fondo, k.opacidad, crate::tareas::letras(Letras::Auto, fondo, false).0)
}

/// For the examples in the settings, which are not over the wallpaper.
pub fn muestra(c: &Config) -> Estilo {
    let (_, opacidad, texto_color) = colores(c);
    Estilo { opacidad: opacidad.max(crate::modelo::Tareas::SOLIDA), texto_color, texto_sombra: false, ..aspecto(c) }
}

pub fn aspecto(c: &Config) -> Estilo {
    let (fondo, opacidad, suyo) = colores(c);
    let (texto_color, texto_sombra) = match (c.tareas.como_parcelas, c.tareas.transparente()) {
        (true, transparente) => (suyo, transparente),
        (_, transparente) => crate::tareas::letras(c.tareas.letras, fondo, transparente),
    };
    let e = Estilo { fondo, opacidad, texto_color, texto_sombra, redondeo: 0, titulo_visible: false, ..c.estilo.clone() };
    if !c.tareas.como_parcelas || e.borde_color == ColorBorde::Uno {
        return Estilo { borde_grosor: 0, degradado: e.degradado && c.tareas.como_parcelas, ..e };
    }
    e
}

#[derive(Default)]
pub struct SinBarra {
    suya: isize,
    gancho: Option<HWINEVENTHOOK>,
    guarda: Option<Guarda>,
}

impl SinBarra {
    pub fn puesta(&self) -> bool {
        self.guarda.is_some()
    }
}

/// Without the guard, the Windows taskbar is not hidden.
fn abrir_guarda(dir: &Path, ventana: HWND) -> Option<Guarda> {
    let (marca, yo) = (dir.join(MARCA), std::process::id());
    let guarda = || {
        if !std::fs::read_to_string(&marca).is_ok_and(|t| t.starts_with(&format!("{yo}\n"))) {
            std::fs::write(&marca, format!("{yo}\n{}\n", barra_windows::alineacion())).ok()?;
        }
        Guarda::nueva(ventana)
    };
    let g = guarda();
    if g.is_none() {
        let _ = std::fs::remove_file(&marca);
    }
    g
}

fn esconder(vista: &mut isize, gancho: &mut Option<HWINEVENTHOOK>) {
    let Some(suya) = de_windows().filter(|_| !SUELTA.load(Ordering::Relaxed)) else { return };
    unsafe {
        if *vista != suya.0 as isize {
            *vista = suya.0 as isize;
            if let Some(g) = gancho.take() {
                let _ = UnhookWinEvent(g);
            }
            let mut pid = 0;
            let hilo = GetWindowThreadProcessId(suya, Some(&mut pid));
            let g = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(al_salir), pid, hilo, WINEVENT_OUTOFCONTEXT);
            *gancho = (!g.is_invalid()).then_some(g);
        }
        if IsWindowVisible(suya).as_bool() {
            let _ = ShowWindowAsync(suya, SW_HIDE);
        }
    }
}

impl App {
    fn sin_barra_al_dia(&mut self) -> bool {
        if !self.cfg.sin_barra() || !self.dock.puesto() {
            self.sin_barra_quitar();
            return false;
        }
        if !self.sin_barra.puesta() {
            if de_windows().is_none() {
                return false;
            }
            self.tareas_quitar();
            devolver(&self.dir, None);
            self.sin_barra.guarda = abrir_guarda(&self.dir, self.hwnd);
            if !self.sin_barra.puesta() {
                return false;
            }
        }
        let s = &mut self.sin_barra;
        esconder(&mut s.suya, &mut s.gancho);
        true
    }

    pub fn sin_barra_quitar(&mut self) {
        let s = std::mem::take(&mut self.sin_barra);
        if let Some(g) = s.gancho {
            let _ = unsafe { UnhookWinEvent(g) };
        }
        if let Some(g) = s.guarda {
            devolver(&self.dir, None);
            g.despedir();
        }
    }

    pub fn otra_guarda(&mut self) {
        if self.sin_barra.puesta() {
            self.sin_barra.guarda = abrir_guarda(&self.dir, self.hwnd);
            if !self.sin_barra.puesta() {
                self.sin_barra_quitar();
                devolver(&self.dir, None);
            }
        } else if self.tareas.hwnd.is_some() {
            self.tareas.guarda = abrir_guarda(&self.dir, self.hwnd);
            if self.tareas.guarda.is_none() {
                return self.tareas_quitar();
            }
        }
        self.tareas_al_dia();
    }

    pub fn tareas_al_dia(&mut self) {
        if self.sin_barra_al_dia() {
            return;
        }
        if !self.cfg.tareas.activo {
            self.tareas_quitar();
            self.tareas.fallo = None;
            return;
        }
        if self.tareas.hwnd.is_none() && !self.tareas_poner() {
            return;
        }
        if !self.cfg.tareas.estrenado {
            self.cfg.tareas.estrenado = true;
            if self.cfg.tareas.fijados.is_empty() {
                self.cfg.tareas.fijados = dock::de_la_barra();
            }
            self.guardar_pronto();
        }
        self.tareas_esconder_la_otra();
        self.tareas_alinear();
        self.tareas_estado(true);
        self.tareas_mirar();
    }

    fn tareas_poner(&mut self) -> bool {
        if !self.cfg.tareas.como_windows {
            let t = &mut self.cfg.tareas;
            (t.buscar, t.vista, t.como_windows) = (barra_windows::buscador() != 0, barra_windows::vista_de_tareas(), true);
            self.guardar_pronto();
        }
        let Some(suya) = de_windows() else { return false };
        let r = marco_de(suya);
        if r.h < 20 || r.w < 4 * r.h {
            self.tareas.fallo = Some("Solo con la barra de Windows a la vista y en horizontal.");
            return false;
        }
        devolver(&self.dir, None);
        let guarda = abrir_guarda(&self.dir, self.hwnd);
        if guarda.is_none() {
            self.tareas.fallo = Some("No se ha podido preparar la vuelta de la barra de Windows, así que no se esconde.");
            return false;
        }
        let e = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let Ok(h) = (unsafe { CreateWindowExW(e, CLASE, w!("Desktyle"), WS_POPUP, r.x, r.y, r.w, r.h, None, None, None, None) }) else {
            devolver(&self.dir, None);
            guarda.into_iter().for_each(Guarda::despedir);
            return false;
        };
        let escala = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(suya) }.max(96) as f32 / 96.;
        self.tareas = Tareas { hwnd: Some(h), marco: r, escala, guarda, ..Default::default() };
        VENTANA.store(h.0 as isize, Ordering::Relaxed);
        super::arranque::barra_puesta(suya);
        unsafe {
            AVISO_DEL_SHELL.store(RegisterWindowMessageW(w!("SHELLHOOK")), Ordering::Relaxed);
            let _ = RegisterShellHookWindow(h);
            let d: IDropTarget = Destino { rutas: RefCell::new(vec![]) }.into();
            let _ = RegisterDragDrop(h, &d);
            SetTimer(Some(h), T_RELOJ, 1000, None);
        }
        self.tareas.bandeja = Some(Bandeja::nueva(self.hwnd, M_AVISOS, esc(16, escala), r));
        self.tareas.volumen = Some(Volumen::nuevo(self.hwnd, M_VOLUMEN_BARRA));
        true
    }

    pub fn tareas_quitar(&mut self) {
        let Some(h) = self.tareas.hwnd else { return };
        VENTANA.store(0, Ordering::Relaxed);
        self.miniaturas_quitar();
        self.letrero_sobre(h, None);
        flotante::cerrar_en(self);
        let mut t = std::mem::take(&mut self.tareas);
        unsafe {
            if let Some(g) = t.gancho {
                let _ = UnhookWinEvent(g);
            }
            let _ = DeregisterShellHookWindow(h);
            let _ = RevokeDragDrop(h);
        }
        devolver(&self.dir, None);
        if let Some(g) = t.guarda.take() {
            g.despedir();
        }
        drop(t);
        unsafe {
            let _ = DestroyWindow(h);
        }
        self.podar_iconos();
    }

    fn tareas_esconder_la_otra(&mut self) {
        let k = &mut self.tareas;
        esconder(&mut k.suya, &mut k.gancho);
    }

    /// Start opens left or center depending on a Windows setting. Restored on exit.
    fn tareas_alinear(&mut self) {
        let k = &self.cfg.tareas;
        let quiere = (k.centrados && !k.inicio_aparte) as u32;
        if self.tareas.alineacion != Some(quiere) {
            self.tareas.alineacion = Some(quiere);
            if barra_windows::alineacion() != quiere {
                std::thread::spawn(move || barra_windows::poner_alineacion(quiere));
            }
        }
    }

    fn tareas_estado(&mut self, todo: bool) -> bool {
        let k = &mut self.tareas;
        let antes = k.estado.clone();
        (k.estado.hora, k.estado.fecha) = hora(self.cfg.tareas.segundos);
        k.estado.idioma = if self.cfg.tareas.idioma { idioma_puesto() } else { None };
        if todo {
            k.estado.red = red();
            let mut b = SYSTEM_POWER_STATUS::default();
            let hay = unsafe { GetSystemPowerStatus(&mut b) }.is_ok() && b.BatteryFlag & 128 == 0 && b.BatteryLifePercent <= 100;
            k.estado.bateria = hay.then_some((b.BatteryLifePercent as i32, b.ACLineStatus == 1));
            if cfg!(feature = "wine") {
                k.estado.bateria = Some((72, false));
            }
            k.estado.ahorro = b.SystemStatusFlag == 1;
            k.estado.queda = (hay && b.BatteryLifeTime != u32::MAX).then_some(b.BatteryLifeTime);
        }
        k.estado != antes
    }

    fn tareas_tic(&mut self) {
        self.tareas.tic = self.tareas.tic.wrapping_add(1);
        let todo = self.tareas.tic % 5 == 0;
        let red = self.tareas.estado.red;
        let mut cambia = self.tareas_estado(todo);
        if red != self.tareas.estado.red && self.tareas.sobre == Some(Cosa::Red) && self.tareas.hwnd.is_some_and(|h| self.letrero.a_la_vista(h)) {
            self.tareas_letrero(true);
        }
        if todo {
            self.tareas_esconder_la_otra();
            let n = bandeja::iconos().len();
            cambia |= n != self.tareas.avisos.len();
            if !self.tareas.agarrado() {
                let antes = self.tareas.programas.piezas.clone();
                self.tareas_programas();
                cambia |= antes != self.tareas.programas.piezas;
            }
        }
        if cambia {
            self.tareas_situar();
            self.miniaturas_al_dia();
            flotante::repintar(self);
        }
    }

    fn tareas_programas(&mut self) {
        let c = &self.cfg.tareas;
        self.tareas.programas.mirar(&c.fijados, true);
        if !c.orden.is_empty() {
            let v = crate::tareas::ordenados(&self.tareas.claves(), &c.orden);
            self.tareas.reordenar(&v);
        }
        if c.nombres {
            let v = std::mem::take(&mut self.tareas.programas.piezas);
            for p in v {
                if p.ventanas.len() < 2 {
                    self.tareas.programas.piezas.push(p);
                    continue;
                }
                let mut suyas = p.ventanas.clone();
                suyas.sort();
                self.tareas.programas.piezas.extend(suyas.into_iter().map(|h| dock::Pieza { ventanas: vec![h], ..p.clone() }));
            }
        }
    }

    pub fn tareas_mirar(&mut self) {
        if self.tareas.hwnd.is_none() || self.tareas.agarrado() {
            return;
        }
        self.tareas_programas();
        self.tareas_situar();
        self.miniaturas_al_dia();
    }

    pub fn tareas_volumen(&mut self, wp: WPARAM, lp: LPARAM) {
        let (n, silencio, _) = volumen::leer(wp, lp);
        self.tareas.estado.nivel = (n, silencio);
        self.tareas_pintar();
        flotante::repintar(self);
    }

    pub fn tareas_nivel(&mut self, n: f32) {
        self.tareas.estado.nivel.0 = n;
        if let Some(v) = &self.tareas.volumen {
            v.mandar(OrdenVolumen::Nivel(n));
            if self.tareas.estado.nivel.1 && n > 0. {
                v.mandar(OrdenVolumen::Silencio(false));
            }
        }
    }

    pub fn tareas_silencio(&mut self) {
        let si = !self.tareas.estado.nivel.1;
        self.tareas.estado.nivel.1 = si;
        self.tareas.volumen.iter().for_each(|v| v.mandar(OrdenVolumen::Silencio(si)));
    }

    pub fn tareas_ocupado(&self) -> Option<Vec<Rect>> {
        let k = &self.tareas;
        k.hwnd?;
        Some(k.sitios.iter().map(|s| Rect { x: s.1.x + k.marco.x, y: s.1.y + k.marco.y, ..s.1 }).collect())
    }

    pub fn tareas_situar(&mut self) {
        let Some(h) = self.tareas.hwnd else { return };
        if let Some(r) = de_windows().map(marco_de).filter(|r| r.h >= 20 && r.w > 4 * r.h) {
            self.tareas.marco = r;
        }
        self.tareas.avisos = bandeja::iconos();
        let c = &self.cfg.tareas;
        let k = &self.tareas;
        let s = |v| esc(v, k.escala);
        let tipo = Tipo { familia: "Segoe UI", px: s(12), negrita: false, color: Color::BLANCO, alfa: 255, alin: Alineacion::Centro, varias: false, sombra: false };
        let e = &k.estado;
        let reloj = self.texto.medir(&e.hora, &tipo).max(self.texto.medir(&e.fecha, &tipo)) + s(16);
        let fijos = k.fijos().count();
        let pide = Pide {
            ancho: k.marco.w,
            alto: k.marco.h,
            escala: k.escala,
            programas: k.programas.piezas.len(),
            nombres: if c.nombres { k.programas.piezas.iter().map(|p| !p.ventanas.is_empty()).collect() } else { vec![] },
            buscar: c.buscar,
            vista: c.vista,
            idioma: e.idioma.is_some(),
            avisos: fijos,
            flecha: fijos < k.avisos.len(),
            bluetooth: c.bluetooth,
            bateria: e.bateria.is_some(),
            centro: c.centro,
            escritorio: c.escritorio,
            reloj,
            centrados: c.centrados,
            inicio_aparte: c.inicio_aparte,
            boton: c.entre,
        };
        let sitios = colocar(&pide);
        let k = &mut self.tareas;
        let cambia = k.sitios != sitios;
        k.sitios = sitios;
        k.px = esc(c.icono, k.escala);
        for (i, a) in k.fijos().enumerate() {
            if let Some(r) = k.sitio(Cosa::Aviso(i)) {
                bandeja::situar(a, r);
            }
        }
        if let Some(r) = k.sitio(Cosa::Flecha) {
            k.guardados().iter().for_each(|a| bandeja::situar(a, r));
        }
        k.visible = !pantalla_llena(h);
        if k.visible {
            self.tareas_pintar();
        } else {
            self.miniaturas_quitar();
            unsafe {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
        if cambia && self.cfg.barra.activa {
            self.barra_situar();
        }
    }

    fn tareas_animar(&mut self) {
        let Some(h) = self.tareas.hwnd else { return };
        let k = &mut self.tareas;
        let delante = unsafe { GetForegroundWindow() }.0 as isize;
        let quieto = !self.cfg.tareas.animada || !animar::activas();
        let dt = match k.paso {
            _ if quieto => f32::INFINITY,
            Some(t) => t.elapsed().as_secs_f32().min(0.05),
            None => 0.016,
        };
        let si = |b: bool| if b { 1. } else { 0. };
        let mut antes = std::mem::take(&mut k.botones);
        let primera = antes.is_empty();
        let mut sigue = false;
        let mut botones = Vec::with_capacity(k.sitios.len());
        for (c, r) in &k.sitios {
            let p = k.pieza(*c);
            let clave = p.map(|p| format!("{}|{}|{}", p.ruta, p.nombre, if self.cfg.tareas.nombres { p.ventanas.first().copied().unwrap_or(0) } else { 0 })).unwrap_or_default();
            let encima = k.sobre == Some(*c);
            let activo = p.is_some_and(|p| p.ventanas.contains(&delante));
            let abierto = p.is_some_and(|p| !p.ventanas.is_empty());
            let meta = Boton {
                luz: si(encima),
                activo: si(activo),
                hundido: si(k.pulsada == Some(*c) && !k.movido),
                linea: if !abierto { 0. } else if activo || encima { 1. } else { 0.83 },
                entra: 1.,
                x: r.x as f32,
            };
            let era = antes.iter().position(|a| a.1 == clave && (p.is_some() || a.0 == *c)).map(|i| antes.swap_remove(i).2);
            let mut b = match era {
                Some(b) if p.is_some() => b,
                Some(b) => Boton { x: meta.x, ..b },
                None if primera || p.is_none() => meta,
                None => Boton { x: meta.x, ..Default::default() },
            };
            sigue |= b.paso(&meta, dt);
            botones.push((*c, clave, b));
        }
        k.botones = botones;
        k.paso = sigue.then(Instant::now);
        if sigue {
            super::reloj::poner(h, T_ANIMA);
        } else {
            super::reloj::quitar(h, T_ANIMA);
        }
    }

    pub fn tareas_pintar(&mut self) {
        if self.tareas.visible {
            self.tareas_animar();
        }
        let k = &self.tareas;
        let Some(h) = k.hwnd.filter(|_| k.visible) else { return };
        let Some(mut buf) = Bufer::nuevo(k.marco.w, k.marco.h) else { return };
        let dc = buf.dc;
        let mut l = Lienzo::nuevo(k.marco.w, k.marco.h, buf.px());
        let e = aspecto(&self.cfg);
        let color = e.texto_color;
        let azul = e.acento.azul().map(|a| if color.0 > 128 { Color::WINDOWS_CLARO } else { a });
        let acento = azul.unwrap_or(e.acento);
        let s = |v| esc(v, k.escala);
        let todo = Rect::new(0, 0, k.marco.w, k.marco.h);
        panel::cuerpo(&mut l, todo, &e, k.escala, false);
        let linea = if self.cfg.tareas.linea_propia { self.cfg.tareas.linea } else { acento };
        let signo = Tipo { familia: SIGNOS, px: s(16), negrita: false, color, alfa: 255, alin: Alineacion::Centro, varias: false, sombra: e.texto_sombra };
        let letra = Tipo { familia: "Segoe UI", px: s(12), ..signo };
        for ((c, r), (_, _, b)) in k.sitios.iter().zip(&k.botones) {
            let r = Rect { x: b.x.round() as i32, ..*r };
            let varias = self.cfg.tareas.apilados && k.pieza(*c).is_some_and(|p| p.ventanas.len() > 1);
            let hoja = if varias { s(4).max(3) } else { 0 };
            let hueco = if varias { s(1).max(1) } else { 0 };
            let cuerpo = Rect { w: r.w - hoja - hueco, ..r };
            let detras = Rect::new(r.der() - hoja, r.y, hoja, r.h);
            let brillo = (32. * b.luz + 34. * b.activo) * (1. - 0.45 * b.hundido) + 8. * b.hundido;
            l.caja(cuerpo, 0., color, brillo as u8);
            if varias {
                l.caja(detras, 0., color, (16. + brillo * 0.6) as u8);
            }
            let titulo = self.cfg.tareas.nombres && r.w > s(56) && k.pieza(*c).is_some_and(|p| !p.ventanas.is_empty());
            let centrado = |lado: i32| Rect::new(if titulo { r.x + s(8) } else { r.x + (r.w - lado) / 2 }, r.y + (r.h - lado) / 2, lado, lado);
            let mut poner = |l: &mut Lienzo, c: char| self.texto.dibujar(l, &c.to_string(), r, &signo);
            match c {
                Cosa::Inicio => {
                    let b_luz = (b.luz + b.activo).min(1.);
                    let b = &self.cfg.barra.boton;
                    let suyo = if b.activo { b.clone() } else { BotonInicio::default() };
                    let q = match azul {
                        _ if !suyo.del_tema => suyo.color,
                        Some(a) => color.mezcla(a, b_luz),
                        None => acento,
                    };
                    if let Some(img) = super::boton::icono(&(suyo.clone(), q), s(suyo.tamano)) {
                        let z = centrado(s(suyo.tamano));
                        l.imagen_en(&img, z.x as f32, z.y as f32, z.w as f32, z.h as f32, 255);
                    }
                }
                Cosa::Programa(i) => {
                    let Some(p) = k.programas.piezas.get(*i) else { continue };
                    let llama = p.ventanas.iter().any(|v| k.llaman.contains(v));
                    if llama {
                        l.caja(cuerpo, 0., Color(230, 120, 30), 110);
                    }
                    let z = centrado(k.px.min(r.w - s(4)));
                    let encoge = z.w as f32 * 0.06 * b.hundido;
                    let baja = s(10) as f32 * (1. - b.entra);
                    let alfa = (255. * b.entra) as u8;
                    match self.iconos.pedir(&p.ruta, k.px, 0) {
                        Some(img) => {
                            let f = (z.w as f32 - 2. * encoge) / img.w.max(img.h).max(1) as f32;
                            let (w, h) = (img.w as f32 * f, img.h as f32 * f);
                            l.imagen_en(&img, z.x as f32 + (z.w as f32 - w) / 2., z.y as f32 + (z.h as f32 - h) / 2. + baja, w, h, alfa);
                        }
                        None => l.caja(z, s(4) as f32, color, 24),
                    }
                    if titulo {
                        let x = z.der() + s(8);
                        let izquierda = Tipo { alin: Alineacion::Izquierda, ..letra };
                        self.texto.dibujar(&mut l, &dock::titulo(p.ventanas[0]).replace("&&", "&"), Rect::new(x, r.y, r.der() - s(6) - x, r.h), &izquierda);
                    }
                    if b.linea > 0. {
                        let g = s(2).max(1);
                        let largo = r.w as f32 * b.linea;
                        let izq = r.x as f32 + (r.w as f32 - largo) / 2.;
                        let (desde, hasta) = (izq.round() as i32, (izq + largo).round() as i32);
                        l.caja(Rect::new(desde, r.aba() - g, hasta.min(cuerpo.der()) - desde, g), 0., linea, 255);
                        if hasta > detras.x && varias {
                            l.caja(Rect::new(detras.x, r.aba() - g, hasta - detras.x, g), 0., linea, 150);
                        }
                    }
                }
                Cosa::Aviso(i) => {
                    if let Some(img) = k.fijos().nth(*i).and_then(|a| a.imagen.as_ref()) {
                        l.imagen(img, r.x + (r.w - img.w) / 2, r.y + (r.h - img.h) / 2, 255);
                    }
                }
                Cosa::Buscar => poner(&mut l, '\u{E721}'),
                Cosa::Vista => poner(&mut l, '\u{E7C4}'),
                Cosa::Idioma => self.texto.dibujar(&mut l, k.estado.idioma.as_deref().unwrap_or_default(), r, &letra),
                Cosa::Flecha => poner(&mut l, '\u{E70E}'),
                Cosa::Red => {
                    poner(&mut l, signo_red(k.estado.red.por));
                    if k.estado.red.sin_internet {
                        let aviso = Tipo { px: s(9), color: Color(255, 200, 40), ..signo.clone() };
                        let z = Rect::new(r.x + r.w / 2 + s(1), r.y + r.h / 2, s(10), s(10));
                        self.texto.dibujar(&mut l, "\u{E7BA}", z, &aviso);
                    }
                }
                Cosa::Bluetooth => poner(&mut l, '\u{E702}'),
                Cosa::Sonido => poner(&mut l, signo_volumen(k.estado.nivel)),
                Cosa::Bateria => poner(&mut l, signo_bateria(k.estado.bateria.unwrap_or_default())),
                Cosa::Centro => poner(&mut l, '\u{E91C}'),
                Cosa::Escritorio => l.caja(Rect::new(r.x, r.y + r.h / 5, 1, r.h * 3 / 5), 0., color, 70),
                Cosa::Reloj => {
                    let m = r.h / 2;
                    let alto = s(17);
                    self.texto.dibujar(&mut l, &k.estado.hora, Rect::new(r.x, m - alto, r.w, alto), &letra);
                    self.texto.dibujar(&mut l, &k.estado.fecha, Rect::new(r.x, m, r.w, alto), &letra);
                }
            }
        }
        let g = esc(e.borde_grosor, k.escala);
        let cinta = movimiento::borde_entero(&mut buf, Rect::new(-g, 0, todo.w + 2 * g, todo.h + g), &e, k.escala);
        unsafe {
            poner_capa(h, k.marco, (0, 0), dc, 255);
        }
        movimiento::seguir(h, cinta, buf, k.marco, 255);
    }

    fn tareas_nombre(&self) -> Option<(String, Rect)> {
        let k = &self.tareas;
        let c = k.sobre?;
        let e = &k.estado;
        let n = match c {
            Cosa::Inicio => t("Inicio").into(),
            Cosa::Buscar => t("Buscar").into(),
            Cosa::Vista => t("Vista de tareas").into(),
            Cosa::Idioma => idiomas().into_iter().find(|i| i.2)?.0,
            Cosa::Programa(i) => {
                let p = k.programas.piezas.get(i)?;
                match p.ventanas.len() {
                    1 => dock::titulo(p.ventanas[0]).replace("&&", "&"),
                    0 => p.nombre.clone(),
                    n => format!("{} ({n})", p.nombre),
                }
            }
            Cosa::Aviso(i) => k.fijos().nth(i)?.texto.clone(),
            Cosa::Flecha => t("Iconos ocultos").into(),
            Cosa::Red => t(e.red.nombre()).into(),
            Cosa::Bluetooth => "Bluetooth".into(),
            Cosa::Sonido if e.nivel.1 => t("Sin sonido").into(),
            Cosa::Sonido => tf("Volumen: {} %", &[&((e.nivel.0 * 100.).round() as i32)]),
            Cosa::Bateria => {
                let (n, enchufada) = e.bateria?;
                tf(if enchufada { "Batería: {} %, enchufada" } else { "Batería: {} %" }, &[&n])
            }
            Cosa::Reloj => super::flotante::fecha_larga(),
            Cosa::Centro => t("Notificaciones").into(),
            Cosa::Escritorio => t("Mostrar el escritorio").into(),
        };
        Some((n, k.sitio(c)?)).filter(|x| !x.0.trim().is_empty())
    }

    fn tareas_letrero(&mut self, si: bool) {
        let con_miniaturas = match self.tareas.sobre {
            Some(c) if si && !flotante::abierto(self) => self.miniaturas_poner(c),
            _ => {
                self.miniaturas_quitar();
                false
            }
        };
        let nombre = if si && !con_miniaturas && !flotante::abierto(self) { self.tareas_nombre() } else { None };
        let (Some((texto, r)), Some(h)) = (nombre, self.tareas.hwnd) else {
            if let Some(h) = self.tareas.hwnd {
                self.letrero_sobre(h, None);
            }
            return;
        };
        let (fondo, _, color) = colores(&self.cfg);
        let m = self.tareas.marco;
        self.letrero_ya(h, &texto, Rect { y: m.y, h: m.h, ..r }, (fondo, color));
    }

    fn tareas_espera(&self) -> u32 {
        let con_miniaturas = self.cfg.tareas.miniaturas && self.tareas.sobre.is_some_and(|c| !self.tareas.ventanas_de(c).is_empty());
        if con_miniaturas { CAMBIO } else { super::letrero::ESPERA }
    }

    fn tareas_llevar(&mut self, a: usize, x: i32) {
        let k = &mut self.tareas;
        if !k.movido && (x - k.desde).abs() < esc(4, k.escala) {
            return;
        }
        let sitios: Vec<Rect> = k.sitios.iter().filter(|s| matches!(s.0, Cosa::Programa(_))).map(|s| s.1).collect();
        let Some(v) = crate::tareas::llevar(&k.claves(), &sitios, a, x) else { return };
        k.reordenar(&v);
        k.pulsada = v.iter().position(|i| *i == a).map(Cosa::Programa);
        k.sobre = k.pulsada;
        if !std::mem::replace(&mut k.movido, true) {
            self.tareas_letrero(false);
        }
        self.tareas_situar();
    }

    fn tareas_raton(&mut self, xy: Option<(i32, i32)>) {
        if let (Some(Cosa::Programa(a)), Some((x, _))) = (self.tareas.pulsada, xy) {
            self.tareas_llevar(a, x);
        }
        let sobre = match self.tareas.pulsada {
            Some(p) if self.tareas.movido => Some(p),
            _ => xy.and_then(|(x, y)| self.tareas.en(x, y)),
        };
        if let Some(Cosa::Aviso(i)) = sobre {
            if let Some(a) = self.tareas.fijos().nth(i) {
                bandeja::raton(a, WM_MOUSEMOVE);
            }
        }
        let abierta = self.miniaturas_de();
        if self.tareas.sobre == sobre {
            // On the way to the open previews the mouse may cross another icon. It counts only when it stops there.
            if let (Some(h), Some((x, y)), true) = (self.tareas.hwnd, xy, abierta.is_some() && sobre.is_some() && abierta != sobre) {
                let (a, b) = self.tareas.quieto;
                if (x - a).abs().max((y - b).abs()) > esc(4, self.tareas.escala) {
                    self.tareas.quieto = (x, y);
                    unsafe { SetTimer(Some(h), T_LETRERO, CAMBIO, None) };
                }
            }
            return;
        }
        self.tareas.sobre = sobre;
        self.tareas.quieto = xy.unwrap_or_default();
        if self.tareas.movido {
            self.tareas_pintar();
            return;
        }
        if let (None, true, Some(h)) = (sobre, self.miniaturas.is_some(), self.tareas.hwnd) {
            unsafe {
                let _ = KillTimer(Some(h), T_LETRERO);
                SetTimer(Some(h), T_FUERA, 250, None);
            }
            self.tareas_pintar();
            return;
        }
        let espera = if abierta.is_some() { CAMBIO } else { self.tareas_espera() };
        if abierta.is_none() {
            self.tareas_letrero(false);
        }
        if let Some(h) = self.tareas.hwnd {
            unsafe {
                if abierta.is_some() && abierta == sobre {
                    let _ = KillTimer(Some(h), T_LETRERO);
                } else {
                    SetTimer(Some(h), T_LETRERO, espera, None);
                }
            }
        }
        self.tareas_pintar();
    }
}

fn pulsar(c: Cosa, mayus: bool, control: bool) {
    let que = match c {
        Cosa::Inicio => {
            if con(|a| a.cfg.inicio_propio()) == Some(true) {
                super::inicio::alternar();
            } else {
                unsafe { tecla::de_windows(false) };
            }
            return;
        }
        Cosa::Programa(i) => {
            if let Some((r, v)) = con(|a| a.tareas.programas.piezas.get(i).map(|p| (p.ruta.clone(), p.ventanas.clone()))).flatten() {
                match (mayus, control) {
                    (true, true) => archivos::abrir_como_administrador(&r),
                    (true, false) => archivos::abrir(&r),
                    (false, false) if v.len() > 1 => {
                        let f = unsafe { GetForegroundWindow() }.0 as isize;
                        let bajada = con(|a| a.tareas.bajada.take()).flatten().filter(|(b, _)| v.contains(b) && unsafe { IsIconic(dock::hwnd(*b)) }.as_bool());
                        // On minimize, Windows may activate another window of the same program.
                        let vuelve = bajada.filter(|(_, t)| !v.contains(&f) || t.elapsed().as_secs() < 5);
                        if let Some((b, _)) = vuelve {
                            dock::alternar(b, false);
                        } else if v.contains(&f) {
                            con(|a| a.tareas.bajada = Some((f, std::time::Instant::now())));
                            dock::alternar(f, true);
                        } else {
                            dock::alternar(v[0], false);
                        }
                    }
                    _ => dock::usar(&r, &v, false),
                }
            }
            return;
        }
        Cosa::Buscar => return unsafe { tecla::con_windows(Some(b'S')) },
        Cosa::Vista => return unsafe { tecla::con_windows(Some(9)) },
        Cosa::Idioma => {
            let delante = unsafe { GetForegroundWindow() }.0 as isize;
            if let Some(r) = con(|a| a.tareas.sitio(c)).flatten() {
                flotante::abrir_menu(Menu::de_idiomas(r, idiomas(), delante));
            }
            return;
        }
        Cosa::Centro => return unsafe { tecla::con_windows(Some(b'N')) },
        Cosa::Escritorio => return unsafe { tecla::con_windows(Some(b'D')) },
        Cosa::Aviso(_) => return,
        Cosa::Flecha => Que::Ocultos,
        Cosa::Red => Que::Red,
        Cosa::Bluetooth => Que::Bluetooth,
        Cosa::Sonido => Que::Sonido,
        Cosa::Bateria => Que::Bateria,
        Cosa::Reloj => Que::Calendario,
    };
    flotante::alternar(que, c);
}

fn menu_de(c: Option<Cosa>, mayus: bool) {
    let sitio = con(|a| a.tareas.sitio(c?)).flatten().unwrap_or(Rect::new(cursor().x, cursor().y, 0, 0));
    let pagina = |x, p| Some((' ', x, Orden::Pagina(p)));
    let programa = |x, p, con| Some((' ', x, Orden::Herramienta(p, con)));
    let (buscar, vista, transparente) = con(|a| (a.cfg.tareas.buscar, a.cfg.tareas.vista, a.cfg.tareas.transparente())).unwrap_or_default();
    let marca = |si| if si { '\u{E73E}' } else { ' ' };
    let de_la_barra = [
        Some((marca(buscar), "Mostrar el botón Buscar", Orden::Buscar)),
        Some((marca(vista), "Mostrar el botón Vista de tareas", Orden::Vista)),
        Some((marca(transparente), "Barra transparente", Orden::Transparente)),
        None,
        Some((' ', "Ventanas en cascada", Orden::Cascada)),
        Some((' ', "Mostrar ventanas apiladas", Orden::Apiladas)),
        Some((' ', "Mostrar ventanas en paralelo", Orden::Paralelo)),
        Some((' ', "Mostrar el escritorio", Orden::Escritorio)),
        None,
        Some((' ', "Administrador de tareas", Orden::Tareas)),
        None,
        Some(('\u{E713}', "Configuración de la barra de tareas", Orden::Ajustes)),
        Some((' ', "Volver a la barra de Windows", Orden::Volver)),
    ];
    let v = match c {
        Some(Cosa::Inicio) => return unsafe { tecla::de_windows(true) },
        Some(Cosa::Programa(i)) => {
            let Some(p) = con(|a| a.tareas.programas.piezas.get(i).cloned()).flatten() else { return };
            match p.ventanas[..] {
                [una] if mayus => dock::menu_de_ventana(una),
                [_, _, ..] if mayus => flotante::abrir_menu(Menu::de_ventanas(sitio, p.ventanas)),
                _ => flotante::abrir_menu(Menu::de_pieza(sitio, p)),
            }
            return;
        }
        Some(Cosa::Red) => vec![pagina("Solucionar problemas", "ms-settings:troubleshoot"), pagina("Abrir Configuración de red e Internet", "ms-settings:network")],
        Some(Cosa::Bluetooth) => vec![
            pagina("Agregar un dispositivo Bluetooth", "ms-settings:connecteddevices"),
            pagina("Mostrar dispositivos Bluetooth", "ms-settings:bluetooth"),
            None,
            programa("Enviar un archivo", "fsquirt.exe", "-send"),
            programa("Recibir un archivo", "fsquirt.exe", "-receive"),
            None,
            pagina("Abrir configuración de Bluetooth", "ms-settings:bluetooth"),
        ],
        Some(Cosa::Sonido) => vec![
            pagina("Abrir configuración de sonido", "ms-settings:sound"),
            pagina("Abrir el mezclador de volumen", "ms-settings:apps-volume"),
            None,
            programa("Sonidos", "control.exe", "mmsys.cpl,,2"),
            pagina("Solucionar problemas de sonido", "ms-settings:troubleshoot"),
        ],
        Some(Cosa::Bateria) => vec![
            pagina("Ajustar brillo de la pantalla", "ms-settings:display"),
            programa("Opciones de energía", "control.exe", "powercfg.cpl"),
            programa("Centro de movilidad de Windows", "mblctr.exe", ""),
        ],
        Some(Cosa::Idioma) => vec![pagina("Preferencias de idioma", "ms-settings:regionlanguage")],
        Some(Cosa::Centro) => vec![pagina("Asistente de concentración", "ms-settings:quiethours"), pagina("Configuración de notificaciones", "ms-settings:notifications")],
        Some(Cosa::Flecha) => vec![pagina("Personalizar los iconos de notificación", "ms-settings:taskbar")],
        Some(Cosa::Escritorio) => vec![Some((' ', "Mostrar el escritorio", Orden::Escritorio))],
        Some(Cosa::Reloj) => {
            let mut v = vec![pagina("Ajustar fecha y hora", "ms-settings:dateandtime"), pagina("Personalizar los iconos de notificación", "ms-settings:taskbar"), None];
            v.extend(de_la_barra);
            v
        }
        _ => de_la_barra.to_vec(),
    };
    flotante::abrir_menu(Menu::de_ordenes(sitio, &v));
}

fn idioma_puesto() -> Option<String> {
    if unsafe { GetKeyboardLayoutList(None) } < if cfg!(feature = "wine") { 1 } else { 2 } {
        return None;
    }
    let n = nombre_de_idioma(puesto());
    Some(n.chars().take(3).collect::<String>().to_uppercase()).filter(|n| !n.is_empty())
}

fn puesto() -> isize {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) }.0 as isize
}

fn nombre_de_idioma(teclado: isize) -> String {
    let mut b = [0u16; 128];
    unsafe { GetLocaleInfoW(teclado as u32 & 0xFFFF, LOCALE_SNATIVELANGUAGENAME, Some(&mut b)) };
    de_z(&b)
}

fn idiomas() -> Vec<(String, isize, bool)> {
    let mut v = vec![HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut v)) } as usize;
    let este = puesto();
    v.iter().take(n).map(|k| {
        let mut b = [0u16; 128];
        unsafe { GetLocaleInfoW(k.0 as usize as u32 & 0xFFFF, LOCALE_SNATIVEDISPLAYNAME, Some(&mut b)) };
        (de_z(&b), k.0 as isize, k.0 as isize == este)
    }).collect()
}

pub fn dejar_aviso(i: &bandeja::Icono, fijo: bool) {
    bandeja::dejar(i, fijo);
    con(|a| {
        a.tareas_situar();
        flotante::repintar(a);
    });
}

#[implement(IDropTarget)]
struct Destino {
    rutas: RefCell<Vec<String>>,
}

impl Destino {
    fn efecto(&self, permitidos: DROPEFFECT) -> DROPEFFECT {
        let programas = |r: &String| [".exe", ".lnk"].iter().any(|f| r.to_lowercase().ends_with(f));
        let v = self.rutas.borrow();
        if v.is_empty() || !v.iter().all(programas) {
            return DROPEFFECT_NONE;
        }
        [DROPEFFECT_LINK, DROPEFFECT_COPY].into_iter().find(|e| permitidos.contains(*e)).unwrap_or(DROPEFFECT_NONE)
    }

    fn seguir(&self, pt: Option<&POINTL>) {
        con(|a| {
            let Some(h) = a.tareas.hwnd else { return };
            let m = a.tareas.marco;
            let sobre = pt.and_then(|p| a.tareas.en(p.x - m.x, p.y - m.y));
            if a.tareas.sobre != sobre {
                a.tareas.sobre = sobre;
                unsafe { SetTimer(Some(h), T_ARRASTRE, 600, None) };
                a.tareas_pintar();
            }
        });
    }
}

impl IDropTarget_Impl for Destino_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        *self.rutas.borrow_mut() = d.as_ref().map(archivos::rutas_de).unwrap_or_default();
        self.seguir(Some(pt));
        unsafe { *e = self.efecto(*e) };
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        self.seguir(Some(pt));
        unsafe { *e = self.efecto(*e) };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.rutas.borrow_mut().clear();
        self.seguir(None);
        Ok(())
    }

    fn Drop(&self, _: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        let vale = self.efecto(unsafe { *e });
        unsafe { *e = vale };
        self.seguir(None);
        let rutas = std::mem::take(&mut *self.rutas.borrow_mut());
        if vale != DROPEFFECT_NONE {
            let nuevos: Vec<Fijado> = rutas.iter().map(|r| dock::fijar(r)).collect();
            editar(|c| {
                let v = &mut c.tareas.fijados;
                let nuevos: Vec<Fijado> = nuevos.into_iter().filter(|n| !v.iter().any(|f| f.ruta == n.ruta)).collect();
                v.extend(nuevos);
            });
        }
        Ok(())
    }
}

fn a_su_programa(c: Option<Cosa>, m: u32) -> bool {
    let Some(Cosa::Aviso(i)) = c else { return false };
    if let Some(a) = con(|a| a.tareas.fijos().nth(i).cloned()).flatten() {
        bandeja::raton(&a, m);
    }
    true
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = punto(lp);
    let en = || con(|a| a.tareas.en(xy.0, xy.1)).flatten();
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // Windows raises the taskbar when a menu opens, which would cover the widgets.
        WM_WINDOWPOSCHANGING => {
            let p = &mut *(lp.0 as *mut WINDOWPOS);
            if p.hwndInsertAfter == HWND_TOP {
                p.flags |= SWP_NOZORDER;
            }
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER if wp.0 == T_LETRERO => {
            let _ = KillTimer(Some(h), T_LETRERO);
            con(|a| a.tareas_letrero(true));
        }
        WM_TIMER if wp.0 == T_ANIMA => {
            super::reloj::visto(h, T_ANIMA);
            con(|a| a.tareas_pintar());
        }
        WM_TIMER if wp.0 == T_FUERA => {
            let _ = KillTimer(Some(h), T_FUERA);
            con(|a| a.miniaturas_mirar());
        }
        WM_TIMER if wp.0 == T_ARRASTRE => {
            let _ = KillTimer(Some(h), T_ARRASTRE);
            match con(|a| (a.tareas.sobre, a.tareas.sobre.map(|c| a.tareas.ventanas_de(c)).unwrap_or_default())) {
                Some((Some(Cosa::Programa(_)), v)) if !v.is_empty() => dock::traer_delante(v[0]),
                Some((Some(Cosa::Escritorio), _)) => tecla::con_windows(Some(b'D')),
                Some((Some(Cosa::Inicio), _)) if con(|a| a.cfg.inicio_propio()) == Some(true) => super::inicio::abrir_arrastrando(),
                _ => {}
            }
        }
        WM_TIMER => {
            con(|a| a.tareas_tic());
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            con(|a| a.tareas_raton(Some(xy)));
        }
        WM_MOUSELEAVE => {
            let _ = KillTimer(Some(h), T_LETRERO);
            con(|a| a.tareas_raton(None));
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let c = en();
            if a_su_programa(c, m) {
                SetCapture(h);
                con(|a| a.tareas.pulsada = c);
                return LRESULT(0);
            }
            let _ = KillTimer(Some(h), T_LETRERO);
            SetCapture(h);
            con(|a| {
                flotante::cerrar_menu(a);
                (a.tareas.pulsada, a.tareas.desde) = (c, xy.0);
                a.tareas.sobre = c;
                a.tareas_letrero(false);
                a.tareas_pintar();
            });
        }
        WM_LBUTTONUP => {
            let c = en();
            let llevado = con(|a| a.tareas.pulsada.filter(|p| matches!(p, Cosa::Aviso(_)) && Some(*p) != c)).flatten();
            if let Some(Cosa::Aviso(i)) = llevado {
                let i = con(|a| {
                    a.tareas.pulsada = None;
                    a.tareas.fijos().nth(i).cloned()
                });
                let _ = ReleaseCapture();
                if let (Some(i), Some(Cosa::Flecha)) = (i.flatten(), c) {
                    dejar_aviso(&i, false);
                }
                return LRESULT(0);
            }
            if a_su_programa(c, m) {
                con(|a| a.tareas.pulsada = None);
                let _ = ReleaseCapture();
                return LRESULT(0);
            }
            let (antes, movido) = con(|a| (a.tareas.pulsada.take(), std::mem::take(&mut a.tareas.movido))).unwrap_or_default();
            let _ = ReleaseCapture();
            if movido {
                let (mut orden, rutas) = con(|a| (a.tareas.claves(), a.tareas.programas.piezas.iter().map(|p| p.ruta.clone()).collect::<Vec<_>>())).unwrap_or_default();
                orden.dedup();
                editar(|c| {
                    c.tareas.fijados.sort_by_key(|f| rutas.iter().position(|r| *r == f.ruta));
                    c.tareas.orden = orden;
                });
            } else if let Some(c) = c.filter(|_| c == antes) {
                pulsar(c, wp.0 & MK_SHIFT.0 as usize != 0, wp.0 & MK_CONTROL.0 as usize != 0);
            }
            con(|a| a.tareas_pintar());
        }
        WM_CAPTURECHANGED => {
            con(|a| (a.tareas.pulsada, a.tareas.movido) = (None, false));
        }
        WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP => {
            let c = en();
            if m == WM_RBUTTONDOWN {
                con(flotante::cerrar_menu);
            }
            if a_su_programa(c, m) || matches!(m, WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
                return LRESULT(0);
            }
            let _ = KillTimer(Some(h), T_LETRERO);
            con(|a| a.tareas_letrero(false));
            if m == WM_RBUTTONUP {
                menu_de(c, wp.0 & MK_SHIFT.0 as usize != 0);
            } else if let Some(Cosa::Programa(i)) = c {
                if let Some(r) = con(|a| a.tareas.programas.piezas.get(i).map(|p| p.ruta.clone())).flatten() {
                    dock::usar(&r, &[], true);
                }
            }
        }
        WM_MOUSEWHEEL => {
            con(|a| {
                if a.tareas.sobre == Some(Cosa::Sonido) {
                    let n = (a.tareas.estado.nivel.0 + if (wp.0 >> 16) as i16 > 0 { 0.02 } else { -0.02 }).clamp(0., 1.);
                    a.tareas_nivel(n);
                    a.tareas_pintar();
                }
            });
        }
        _ if m != 0 && m == AVISO_DEL_SHELL.load(Ordering::Relaxed) => {
            let v = lp.0;
            con(|a| {
                let llaman = &mut a.tareas.llaman;
                match wp.0 as u32 {
                    HSHELL_FLASH => {
                        if !llaman.contains(&v) {
                            llaman.push(v);
                        }
                    }
                    HSHELL_WINDOWACTIVATED | HSHELL_RUDEAPPACTIVATED | HSHELL_WINDOWDESTROYED => llaman.retain(|x| *x != v),
                    HSHELL_WINDOWCREATED => {}
                    HSHELL_REDRAW if a.cfg.tareas.nombres => return a.tareas_pintar(),
                    HSHELL_LANGUAGE => {
                        if a.tareas_estado(false) {
                            a.tareas_situar();
                        }
                        return;
                    }
                    _ => return,
                }
                a.tareas_mirar();
            });
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
