//! Dock window. Nothing is loaded while it is off.

use super::movimiento;
use super::menu::{self, item, Op};
use super::texto::Tipo;
use super::util::*;
use super::{ajustes, archivos, barra, con, editar, escritorio, ventanas, App};
use crate::dock::{agrupar, Medidas, Quien};
use crate::geometria::{esc, Rect};
use crate::lienzo::Lienzo;
use crate::modelo::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;
use windows::core::{implement, w, Ref, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
#[cfg(not(feature = "wine"))]
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_FileDescription, PKEY_Link_Arguments, PKEY_Link_TargetParsingPath};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CoTaskMemFree, IDataObject};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaDock");
const T_CUADRO: usize = 1;
const T_ESPERA: usize = 2;
const T_MOVIDA: usize = 3;
const T_NOMBRE: usize = 4;

const AIRE: i32 = 8;
const PUNTOS: i32 = 7;
const ASOMA: i32 = 2;

#[derive(Clone, PartialEq)]
pub struct Pieza {
    pub nombre: String,
    pub ruta: String,
    pub quien: Quien,
    pub fijada: bool,
    pub ventanas: Vec<isize>,
}

#[derive(Clone, Copy, PartialEq)]
struct Arrastre {
    de: usize,
    desde: (i32, i32),
    movido: bool,
}

#[derive(Default)]
pub struct Programas {
    pub piezas: Vec<Pieza>,
    otros: Vec<Quien>,
    fijados: HashMap<String, Quien>,
    fichas: HashMap<(String, String), (String, String)>,
    vistas: HashMap<isize, (u32, Quien)>,
}

#[derive(Default)]
pub struct Dock {
    hwnd: Option<HWND>,
    programas: Programas,
    marco: Rect,
    tira: Rect,
    escala: f32,
    visible: bool,
    raton: Option<(i32, i32)>,
    ultimo: Option<(i32, i32)>,
    px: i32,
    sobre: Option<usize>,
    nombrar: bool,
    fuerza: f32,
    fuera: f32,
    escondido: bool,
    quieto: bool,
    cuadro: Option<Instant>,
    arrastre: Option<Arrastre>,
    hueco: Option<usize>,
    gancho: Option<(HWINEVENTHOOK, isize)>,
}

impl Dock {
    pub fn puesto(&self) -> bool {
        self.hwnd.is_some_and(|h| unsafe { IsWindow(Some(h)) }.as_bool())
    }
}

pub fn hwnd(h: isize) -> HWND {
    HWND(h as *mut _)
}

unsafe fn texto(p: windows::core::Result<PWSTR>) -> String {
    let Ok(p) = p else { return String::new() };
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

fn conocer(ruta: &str) -> Option<(String, Quien)> {
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(ruta), None).ok()?;
        let nombre = texto(i.GetDisplayName(SIGDN_NORMALDISPLAY));
        let mut id = texto(i.GetString(&PKEY_AppUserModel_ID));
        let mut exe = texto(i.GetString(&PKEY_Link_TargetParsingPath));
        if let Some(r) = ruta.strip_prefix("shell:AppsFolder\\") {
            id = r.into();
        }
        if ruta.to_lowercase().ends_with(".exe") {
            exe = ruta.into();
        }
        // Its shortcut leads to a shell place, not to a file.
        if id.eq_ignore_ascii_case("Microsoft.Windows.Explorer") && !exe.to_lowercase().ends_with(".exe") {
            exe = format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()));
        }
        Some((nombre, Quien::de_acceso(&id, &exe, &texto(i.GetString(&PKEY_Link_Arguments)))))
    }
}

pub unsafe fn archivo_de(pid: u32) -> String {
    let mut exe = String::new();
    if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
        let (mut b, mut n) = ([0u16; 1024], 1024);
        if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() {
            exe = String::from_utf16_lossy(&b[..n as usize]);
        }
        let _ = CloseHandle(p);
    }
    exe
}

pub unsafe fn programa_de(h: HWND, pid: u32) -> Quien {
    let exe = archivo_de(pid);
    let id = || -> windows::core::Result<PWSTR> {
        let p: IPropertyStore = SHGetPropertyStoreForWindow(h)?;
        PropVariantToStringAlloc(&p.GetValue(&PKEY_AppUserModel_ID)?)
    };
    let id = Some(texto(id())).filter(|i| !i.is_empty()).unwrap_or_else(|| de_la_tienda(pid));
    Quien::nuevo(&id, &exe)
}

/// Wine lacks the function and stops the program.
#[cfg(feature = "wine")]
unsafe fn de_la_tienda(_: u32) -> String {
    String::new()
}

/// Store apps carry their name in the process, not in the window. Empty for the others.
#[cfg(not(feature = "wine"))]
unsafe fn de_la_tienda(pid: u32) -> String {
    let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let (mut b, mut n) = ([0u16; 256], 256);
    let bien = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))).is_ok();
    let _ = CloseHandle(p);
    if bien { String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1).min(b.len())]) } else { String::new() }
}

pub fn abiertas() -> Vec<isize> {
    unsafe extern "system" fn una(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<isize>);
        let e = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let suelta = GetWindow(h, GW_OWNER).map_or(true, |o| o.is_invalid());
        let normal = (suelta && e & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0) || e & WS_EX_APPWINDOW.0 != 0;
        if IsWindowVisible(h).as_bool() && normal && GetWindowTextLengthW(h) > 0 && !escritorio::es_escritorio(h) && !escritorio::invisible(h) {
            v.push(h.0 as isize);
        }
        true.into()
    }
    let mut v: Vec<isize> = vec![];
    unsafe {
        let _ = EnumWindows(Some(una), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

pub fn titulo(h: isize) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd(h), &mut b) } as usize;
    let s = String::from_utf16_lossy(&b[..n]);
    let corto: String = s.chars().take(60).collect();
    if corto.len() < s.len() { format!("{corto}…") } else { corto }.replace('&', "&&")
}

pub fn de_la_barra() -> Vec<Fijado> {
    let Some(d) = std::env::var_os("APPDATA").map(|d| Path::new(&d).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar")) else { return vec![] };
    let mut v: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|r| r.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))).collect();
    v.sort();
    v.into_iter().map(|r| fijar(&r.to_string_lossy())).collect()
}

pub fn nombre_de(ruta: &str) -> Option<String> {
    conocer(ruta).map(|x| x.0).filter(|n| !n.is_empty())
}

pub fn fijar(ruta: &str) -> Fijado {
    let nombre = nombre_de(ruta).unwrap_or_else(|| Path::new(ruta).file_stem().map_or(ruta.into(), |n| n.to_string_lossy().into_owned()));
    Fijado { nombre: nombre.trim_end_matches(".lnk").into(), ruta: ruta.into() }
}

pub fn estilo(c: &Config) -> Estilo {
    let base = Estilo { titulo_visible: false, texto_sombra: false, ..c.estilo.clone() };
    if c.dock.como_parcelas {
        return Estilo { acento: base.acento.toque(), ..base };
    }
    let p = ajustes::paleta(&c.estilo);
    Estilo { fondo: p.fondo, degradado: false, borde_color: ColorBorde::Uno, opacidad: 78, redondeo: 18, borde: p.texto, borde_grosor: 1, borde_opacidad: 16, acento: c.estilo.acento.azul().unwrap_or(p.acento), texto_color: p.texto, fuente: "Segoe UI".into(), ..base }
}

fn girar(o: Orilla, w: i32, h: i32, a: f32, d: f32, la: f32, ld: f32) -> (f32, f32, f32, f32) {
    match o {
        Orilla::Abajo => (a, h as f32 - d - ld, la, ld),
        Orilla::Arriba => (a, d, la, ld),
        Orilla::Izquierda => (d, a, ld, la),
        Orilla::Derecha => (w as f32 - d - ld, a, ld, la),
    }
}

fn entero((x, y, w, h): (f32, f32, f32, f32)) -> Rect {
    let (a, b) = (x.round() as i32, y.round() as i32);
    Rect::new(a, b, (x + w).round() as i32 - a, (y + h).round() as i32 - b)
}

fn de_pie(o: Orilla) -> bool {
    matches!(o, Orilla::Izquierda | Orilla::Derecha)
}

impl Programas {
    /// Who each icon is, to see why a window doesn't join its pinned one.
    pub fn informe(&self) -> String {
        let uno = |p: &Pieza| {
            let falta = if p.fijada && p.ruta.contains(":\\") && !Path::new(&p.ruta).exists() { ", ya no existe" } else { "" };
            let suyas: Vec<String> = p.ventanas.iter().filter_map(|h| self.vistas.get(h)).map(|v| format!("[{} | {}]", v.1.id, v.1.exe)).collect();
            format!("  {}{}: {} | {} | {}{falta} <- {}\r\n", if p.fijada { "fijado " } else { "" }, p.nombre, p.quien.id, p.quien.exe, p.quien.con, suyas.join(" "))
        };
        self.piezas.iter().map(uno).collect()
    }

    pub fn mirar(&mut self, de: &[Fijado], abiertos: bool) {
        let v = abiertas();
        self.vistas.retain(|h, _| v.contains(h));
        let mut quien = vec![];
        for h in v {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(hwnd(h), Some(&mut pid)) };
            if self.vistas.get(&h).is_none_or(|x| x.0 != pid) {
                self.vistas.insert(h, (pid, unsafe { programa_de(hwnd(h), pid) }));
            }
            quien.push((h, self.vistas[&h].1.clone()));
        }
        self.fijados.retain(|r, _| de.iter().any(|f| f.ruta == *r));
        let fijados: Vec<Quien> = de.iter().map(|f| self.fijados.entry(f.ruta.clone()).or_insert_with(|| conocer(&f.ruta).map(|x| x.1).unwrap_or_default()).clone()).collect();
        let (suyas, mut otros) = agrupar(&fijados, &quien, &self.otros);
        if !abiertos {
            otros.clear();
        }
        self.piezas = de.iter().zip(fijados).zip(suyas).map(|((f, quien), ventanas)| Pieza { nombre: f.nombre.clone(), ruta: f.ruta.clone(), quien, fijada: true, ventanas }).collect();
        for (q, ventanas) in &otros {
            let ficha = self.fichas.entry((q.id.clone(), q.exe.clone())).or_insert_with(|| {
                let app = format!("shell:AppsFolder\\{}", q.id);
                if let Some((n, _)) = (!q.id.is_empty()).then(|| conocer(&app)).flatten() {
                    return (n, app);
                }
                let de_archivo = || unsafe {
                    let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(&q.exe), None).ok()?;
                    Some(texto(i.GetString(&PKEY_FileDescription))).filter(|s| !s.trim().is_empty())
                };
                let nombre = de_archivo().unwrap_or_else(|| q.exe.rsplit('\\').next().unwrap_or_default().trim_end_matches(".exe").into());
                (nombre, q.exe.clone())
            });
            let nombre = if ficha.0.is_empty() { titulo(ventanas[0]) } else { ficha.0.clone() };
            self.piezas.push(Pieza { nombre, ruta: ficha.1.clone(), quien: q.clone(), fijada: false, ventanas: ventanas.clone() });
        }
        self.otros = otros.into_iter().map(|o| o.0).collect();
        let quedan = &self.otros;
        self.fichas.retain(|k, _| quedan.iter().any(|q| q.id == k.0 && q.exe == k.1));
    }
}

impl Dock {
    fn raya(&self) -> Option<usize> {
        let n = self.programas.piezas.iter().filter(|p| p.fijada).count();
        (n > 0 && n < self.programas.piezas.len()).then_some(n)
    }

    fn medidas(&self, c: &crate::modelo::Dock, largo: i32) -> Medidas {
        let k = self.escala;
        let de = |icono: f32| Medidas { icono, grande: icono * c.aumento as f32 / 100., entre: c.entre as f32 * k, raya: 12. * k };
        let mut m = de(c.icono as f32 * k);
        let n = self.programas.piezas.len();
        let sitio = largo as f32 - 4. * AIRE as f32 * k;
        let total = m.total(n, self.raya());
        if total > sitio && n > 0 {
            let fijo = total - n as f32 * m.icono;
            m = de(((sitio - fijo) / n as f32).max(12.));
        }
        m
    }

    fn largo(&self, o: Orilla) -> i32 {
        if de_pie(o) { self.marco.h } else { self.marco.w }
    }

    fn a_lo_largo(&self, o: Orilla) -> Option<f32> {
        let (x, y) = self.raton.or(self.ultimo)?;
        Some(if de_pie(o) { y } else { x } as f32 - self.largo(o) as f32 / 2.)
    }

    fn sitios(&self, c: &crate::modelo::Dock) -> (Medidas, Vec<(f32, f32)>) {
        let m = self.medidas(c, self.largo(c.orilla));
        let v = m.colocar(self.programas.piezas.len(), self.raya(), self.a_lo_largo(c.orilla), self.fuerza);
        (m, v)
    }

    fn en(&self, c: &crate::modelo::Dock) -> Option<usize> {
        let r = self.a_lo_largo(c.orilla)?;
        let medio = c.entre as f32 * self.escala / 2.;
        self.sitios(c).1.iter().position(|(x, l)| (x - medio..x + l + medio).contains(&r))
    }

    fn animar(&mut self) {
        if let Some(h) = self.hwnd {
            super::reloj::poner(h, T_CUADRO);
        }
    }

    pub fn usa(&self, ruta: &str, px: i32) -> bool {
        px == self.px && self.programas.piezas.iter().any(|p| p.ruta == ruta)
    }
}

impl App {
    pub fn dock_al_dia(&mut self) {
        self.dock_poner();
        let quiere = self.cfg.sin_barra() && self.dock.puesto();
        if quiere != self.sin_barra.puesta() {
            self.tareas_al_dia();
            self.tareas_pintar();
            self.dock_situar();
        }
    }

    fn dock_poner(&mut self) {
        if !self.cfg.dock.activo {
            if let Some(h) = self.dock.hwnd {
                self.dock_escuchar(None);
                self.dock = Default::default();
                unsafe {
                    let _ = RevokeDragDrop(h);
                    let _ = DestroyWindow(h);
                }
                self.podar_iconos();
            }
            return;
        }
        if self.dock.hwnd.is_none() {
            let e = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            self.dock.hwnd = unsafe { CreateWindowExW(e, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).ok() };
            let Some(h) = self.dock.hwnd else { return };
            let d: IDropTarget = Destino { rutas: RefCell::new(vec![]) }.into();
            unsafe {
                let _ = RegisterDragDrop(h, &d);
            }
        }
        if !self.cfg.dock.estrenado {
            self.dock_estrenar();
        }
        self.dock_mirar();
        self.dock_situar();
    }

    fn dock_estrenar(&mut self) {
        self.cfg.dock.estrenado = true;
        if self.cfg.dock.fijados.is_empty() {
            self.cfg.dock.fijados = de_la_barra();
        }
        self.guardar_pronto();
    }

    fn dock_mirar(&mut self) {
        if !self.dock.arrastre.is_some_and(|a| a.movido) {
            self.dock.programas.mirar(&self.cfg.dock.fijados, self.cfg.dock.abiertos);
        }
    }

    fn dock_situar(&mut self) {
        let Some(h) = self.dock.hwnd else { return };
        let m = self.monitores[0].clone();
        let c = &self.cfg.dock;
        let d = &mut self.dock;
        d.escala = m.escala;
        let s = |v| esc(v, m.escala);
        let pie = de_pie(c.orilla);
        let del_borde = if pie { m.area.h } else { m.area.w };
        let med = d.medidas(c, del_borde);
        let total = med.total(d.programas.piezas.len(), d.raya()).max(med.icono);
        let largo = ((total + 2. * med.margen()).ceil() as i32 + s(4 * AIRE)).max(s(if pie { 60 } else { 320 })).min(del_borde);
        let nombres = if !c.nombres { s(4) } else if pie { s(230) } else { s(44) };
        let hondo = s(c.margen + PUNTOS + 2 * AIRE) + med.grande.ceil() as i32 + nombres;
        let area = if self.sin_barra.puesta() { m.entera } else { m.area };
        let (a, ancho, alto) = (area, if pie { hondo } else { largo }, if pie { largo } else { hondo });
        let (x, y) = (a.x + (a.w - ancho) / 2, a.y + (a.h - alto) / 2);
        d.marco = match c.orilla {
            Orilla::Abajo => Rect::new(x, a.aba() - alto, ancho, alto),
            Orilla::Arriba => Rect::new(x, a.y, ancho, alto),
            Orilla::Izquierda => Rect::new(a.x, y, ancho, alto),
            Orilla::Derecha => Rect::new(a.der() - ancho, y, ancho, alto),
        };
        let grueso = med.icono + s(PUNTOS + 2 * AIRE) as f32;
        let r = entero(girar(c.orilla, ancho, alto, (largo as f32 - total) / 2. - s(AIRE) as f32, s(c.margen) as f32, total + s(2 * AIRE) as f32, grueso));
        d.tira = Rect::new(r.x + d.marco.x, r.y + d.marco.y, r.w, r.h);
        d.visible = !barra::pantalla_llena(h);
        self.dock_esconder();
        if self.dock.visible {
            self.dock_pintar();
        } else {
            unsafe {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
    }

    fn dock_esconder(&mut self) {
        let delante = ventanas::en_uso();
        self.dock_escuchar(delante.filter(|_| self.cfg.dock.esconder == Esconder::Tapado));
        let d = &mut self.dock;
        let quiere = match self.cfg.dock.esconder {
            Esconder::Nunca => false,
            Esconder::Siempre => true,
            Esconder::Tapado => delante.is_some_and(|h| barra::marco_de(h).pisa(&d.tira)),
        };
        let si = quiere && d.raton.is_none() && !d.quieto && d.hueco.is_none() && d.arrastre.is_none();
        if si != d.escondido {
            d.escondido = si;
            d.animar();
        }
    }

    fn dock_escuchar(&mut self, h: Option<HWND>) {
        let nueva = h.map_or(0, |h| h.0 as isize);
        if self.dock.gancho.map_or(0, |g| g.1) == nueva {
            return;
        }
        if let Some((g, _)) = self.dock.gancho.take() {
            unsafe {
                let _ = UnhookWinEvent(g);
            }
        }
        if let Some(h) = h {
            unsafe {
                let mut pid = 0;
                let hilo = GetWindowThreadProcessId(h, Some(&mut pid));
                let g = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(al_moverse), pid, hilo, WINEVENT_OUTOFCONTEXT);
                self.dock.gancho = (!g.is_invalid()).then_some((g, nueva));
            }
        }
    }

    fn dock_cuadro(&mut self) {
        let aumenta = self.cfg.dock.aumento > 100;
        let d = &mut self.dock;
        let Some(h) = d.hwnd else { return };
        super::reloj::visto(h, T_CUADRO);
        let ahora = Instant::now();
        let paso = d.cuadro.map_or(0.016, |t| (ahora - t).as_secs_f32().min(0.05));
        d.cuadro = Some(ahora);
        let meta = if d.raton.is_some() && aumenta && d.arrastre.is_none_or(|a| !a.movido) { 1. } else { 0. };
        let fuera = if d.escondido { 1. } else { 0. };
        d.fuerza += (meta - d.fuerza).clamp(-paso / 0.12, paso / 0.12);
        d.fuera += (fuera - d.fuera).clamp(-paso / 0.2, paso / 0.2);
        if d.fuerza == meta && d.fuera == fuera {
            d.cuadro = None;
            super::reloj::quitar(h, T_CUADRO);
        }
        self.dock_pintar();
    }

    fn dock_raton(&mut self, r: Option<(i32, i32)>) {
        let d = &mut self.dock;
        let Some(h) = d.hwnd else { return };
        if r.is_none() {
            d.ultimo = d.raton.take().or(d.ultimo);
            (d.sobre, d.nombrar) = (None, false);
            d.animar();
            unsafe {
                let _ = KillTimer(Some(h), T_NOMBRE);
            }
            unsafe { SetTimer(Some(h), T_ESPERA, 350, None) };
            self.dock_pintar();
            return;
        }
        if d.raton.is_none() {
            self.dock_mirar();
        }
        let d = &mut self.dock;
        d.raton = r;
        if d.escondido {
            d.escondido = false;
            d.animar();
        }
        let sobre = d.en(&self.cfg.dock);
        let cambia = std::mem::replace(&mut d.sobre, sobre) != sobre;
        if cambia {
            d.nombrar = false;
            unsafe { SetTimer(Some(h), T_NOMBRE, super::letrero::ESPERA, None) };
        }
        if self.cfg.dock.aumento > 100 && d.fuerza < 1. {
            d.animar();
        } else if cambia || self.cfg.dock.aumento > 100 {
            self.dock_pintar();
        }
    }

    pub fn dock_pintar(&mut self) {
        self.dock.px = self.dock.sitios(&self.cfg.dock).0.grande.round() as i32;
        let d = &self.dock;
        let Some(h) = d.hwnd.filter(|_| d.visible) else { return };
        let (c, r, k) = (&self.cfg.dock, d.marco, d.escala);
        let Some(mut buf) = Bufer::nuevo(r.w, r.h) else { return };
        let dc = buf.dc;
        let e = estilo(&self.cfg);
        let mut hueco = None;
        let mut l = Lienzo::nuevo(r.w, r.h, buf.px());
        let s = |v| esc(v, k);
        let (med, sitios) = d.sitios(c);
        let centro = d.largo(c.orilla) as f32 / 2.;
        let baja = d.fuera * d.fuera * (med.grande + s(c.margen + PUNTOS + 3 * AIRE) as f32);
        let en = |a: f32, hondo: f32, la: f32, ld: f32| girar(c.orilla, r.w, r.h, centro + a, hondo - baja, la, ld);
        let (ini, fin) = match (sitios.first(), sitios.last()) {
            (Some(a), Some(b)) => (a.0, b.0 + b.1),
            _ => (-med.icono / 2., med.icono / 2.),
        };
        let aire = s(AIRE) as f32;
        let suelo = s(c.margen) as f32;
        if d.fuera >= 1. {
            let z = girar(c.orilla, r.w, r.h, centro + ini - aire, 0., fin - ini + 2. * aire, s(ASOMA).max(1) as f32);
            l.caja(entero(z), 0., crate::color::Color(0, 0, 0), 1);
        } else {
            let caja = entero(en(ini - aire, suelo, fin - ini + 2. * aire, med.icono + 2. * aire + s(PUNTOS) as f32));
            movimiento::marco(&mut l, caja, &e, k, false);
            hueco = Some(caja);
            l.caja(entero(en(ini - aire, 0., fin - ini + 2. * aire, suelo)), 0., crate::color::Color(0, 0, 0), 1);
            let base = suelo + aire + s(PUNTOS) as f32;
            if let Some(i) = d.raya() {
                let x = sitios[i].0 - (med.entre + med.raya) / 2. - k / 2.;
                l.caja(entero(en(x, base + med.icono * 0.12, k.max(1.), med.icono * 0.76)), 0., e.texto_color, 60);
            }
            let delante = unsafe { GetForegroundWindow() }.0 as isize;
            for (i, (p, (x, lado))) in d.programas.piezas.iter().zip(&sitios).enumerate() {
                let z = en(*x, base, *lado, *lado);
                let llevado = d.arrastre.is_some_and(|a| a.movido && a.de == i);
                match self.iconos.pedir(&p.ruta, d.px, 0) {
                    Some(img) => {
                        let f = lado / img.w.max(img.h) as f32;
                        let (w, h) = (img.w as f32 * f, img.h as f32 * f);
                        l.imagen_en(&img, z.0 + (z.2 - w) / 2., z.1 + (z.3 - h) / 2., w, h, if llevado { 130 } else { 255 });
                    }
                    None => l.caja(entero(z), lado * 0.2, e.texto_color, 22),
                }
                if p.ventanas.is_empty() {
                    continue;
                }
                let activa = p.ventanas.contains(&delante);
                let n = if activa { 1 } else { p.ventanas.len().min(3) };
                let (g, a) = (4. * k, if activa { 14. * k } else { 4. * k });
                let todo = n as f32 * a + (n - 1) as f32 * 3. * k;
                for j in 0..n {
                    let x = x + (lado - todo) / 2. + j as f32 * (a + 3. * k);
                    l.caja(entero(en(x, suelo + 4. * k, a, g)), g / 2., if activa { e.acento } else { e.texto_color }, if activa { 255 } else { 170 });
                }
            }
            if let Some(i) = d.hueco {
                let x = sitios.get(i).map_or(fin + med.entre / 2., |p| p.0 - med.entre / 2.) - k;
                l.caja(entero(en(x, base, 2. * k, med.icono)), k, e.acento, 255);
            }
            let nombre = d.sobre.filter(|_| c.nombres && d.nombrar && d.hueco.is_none() && !d.quieto && d.arrastre.is_none_or(|a| !a.movido));
            if let Some((p, (x, lado))) = nombre.and_then(|i| Some((d.programas.piezas.get(i)?, sitios.get(i)?))) {
                let tipo = Tipo { familia: &e.fuente, px: s(13), negrita: false, color: e.texto_color, alfa: 255, alin: Alineacion::Centro, varias: false, sombra: false };
                let w = (self.texto.medir(&p.nombre, &tipo) + s(22)).min(if de_pie(c.orilla) { s(214) } else { r.w });
                let alto = s(28);
                let hondo = base + lado + s(8) as f32;
                let medio = x + lado / 2.;
                let z = if de_pie(c.orilla) { en(medio - alto as f32 / 2., hondo, alto as f32, w as f32) } else { en(medio - w as f32 / 2., hondo, w as f32, alto as f32) };
                let mut z = entero(z);
                z.x = z.x.clamp(0, (r.w - z.w).max(0));
                l.caja(z, s(8) as f32, e.fondo, 240);
                l.contorno(z, s(8) as f32, k, e.texto_color, 40);
                self.texto.dibujar(&mut l, &p.nombre, z, &tipo);
            }
        }
        let cinta = hueco.and_then(|c| movimiento::borde(&mut buf, c, &e, k, 100));
        unsafe {
            poner_capa(h, r, (0, 0), dc, 255);
        }
        movimiento::seguir(h, cinta, buf, r, 255);
    }

    fn dock_llevar(&mut self) {
        let c = &self.cfg.dock;
        let d = &mut self.dock;
        let (Some(a), Some((x, y))) = (d.arrastre, d.raton) else { return };
        if !a.movido {
            let lejos = esc(6, d.escala);
            if (x - a.desde.0).abs().max((y - a.desde.1).abs()) < lejos || !d.programas.piezas.get(a.de).is_some_and(|p| p.fijada) {
                return;
            }
            d.fuerza = 0.;
        }
        let n = d.programas.piezas.iter().filter(|p| p.fijada).count();
        let r = d.a_lo_largo(c.orilla).unwrap_or(0.);
        let hueco = d.medidas(c, d.largo(c.orilla)).hueco(d.programas.piezas.len(), d.raya(), n, r);
        let a_donde = if hueco > a.de { hueco - 1 } else { hueco };
        let p = d.programas.piezas.remove(a.de);
        d.programas.piezas.insert(a_donde, p);
        d.arrastre = Some(Arrastre { de: a_donde, movido: true, ..a });
        self.dock_pintar();
    }

    pub fn dock_icono_de(&self, h: isize) -> Option<Rect> {
        let (c, d) = (&self.cfg.dock, &self.dock);
        d.hwnd.filter(|_| d.visible)?;
        let i = d.programas.piezas.iter().position(|p| p.ventanas.contains(&h))?;
        let (x, l) = d.sitios(c).1[i];
        let base = esc(c.margen + AIRE + PUNTOS, d.escala) as f32;
        let r = entero(girar(c.orilla, d.marco.w, d.marco.h, d.largo(c.orilla) as f32 / 2. + x, base, l, l));
        Some(Rect { x: r.x + d.marco.x, y: r.y + d.marco.y, ..r })
    }

    fn dock_hueco(&self) -> usize {
        let (c, d) = (&self.cfg.dock, &self.dock);
        let n = d.programas.piezas.iter().filter(|p| p.fijada).count();
        d.medidas(c, d.largo(c.orilla)).hueco(d.programas.piezas.len(), d.raya(), n, d.a_lo_largo(c.orilla).unwrap_or(0.))
    }
}

pub fn traer() {
    let v = de_la_barra();
    editar(|c| {
        for f in v {
            if !c.dock.fijados.iter().any(|x| x.ruta == f.ruta || x.nombre == f.nombre) {
                c.dock.fijados.push(f);
            }
        }
    });
}

unsafe extern "system" fn al_moverse(_: HWINEVENTHOOK, _: u32, h: HWND, objeto: i32, _: i32, _: u32, _: u32) {
    if objeto == 0 {
        con(|a| {
            if a.dock.gancho.is_some_and(|g| g.1 == h.0 as isize) {
                a.dock.hwnd.iter().for_each(|d| {
                    SetTimer(Some(*d), T_MOVIDA, 120, None);
                });
            }
        });
    }
}

/// How the last window of an administrator program answered.
static MANDADA: Mutex<String> = Mutex::new(String::new());

pub fn informe_de_ordenes() -> String {
    MANDADA.lock().map(|m| m.clone()).ok().filter(|m| !m.is_empty()).unwrap_or_else(|| "sin usar".into())
}

/// Windows refuses the usual calls on programs run as administrator, like Task Manager, but takes the ones of the window menu.
unsafe fn mandar(h: isize, que: u32) {
    let v = hwnd(h);
    let bien = match que {
        SC_RESTORE => ShowWindowAsync(v, SW_RESTORE).as_bool(),
        SC_MINIMIZE => ShowWindowAsync(v, SW_MINIMIZE).as_bool(),
        _ => PostMessageW(Some(v), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok(),
    };
    if bien || !IsWindow(Some(v)).as_bool() {
        return;
    }
    let menu = SendMessageTimeoutW(v, WM_SYSCOMMAND, WPARAM(que as usize), LPARAM(0), SMTO_ABORTIFHUNG, 200, None).0 != 0;
    let falta = que == SC_RESTORE && IsIconic(v).as_bool();
    if falta {
        SwitchToThisWindow(v, true);
    }
    if let Ok(mut m) = MANDADA.lock() {
        *m = format!("orden {que:x} a {}: por el menú {menu}, por cambio de ventana {falta}, minimizada {}", escritorio::clase(v), IsIconic(v).as_bool());
    }
}

pub fn cerrar(v: &[isize]) {
    v.iter().for_each(|h| unsafe { mandar(*h, SC_CLOSE) });
}

pub fn alternar(h: isize, delante: bool) {
    unsafe {
        if delante {
            mandar(h, SC_MINIMIZE);
            return;
        }
        traer_delante(h);
    }
}

pub unsafe fn traer_delante(h: isize) {
    if IsIconic(hwnd(h)).as_bool() {
        mandar(h, SC_RESTORE);
    }
    let _ = SetForegroundWindow(hwnd(h));
}

fn pulsar(nueva: bool) {
    if let Some((ruta, v)) = con(|a| a.dock.sobre.and_then(|i| a.dock.programas.piezas.get(i)).map(|p| (p.ruta.clone(), p.ventanas.clone()))).flatten() {
        usar(&ruta, &v, nueva);
    }
}

pub fn menu_de_ventana(h: isize) {
    const WM_POPUPSYSTEMMENU: u32 = 0x313;
    let p = cursor();
    unsafe {
        let _ = SetForegroundWindow(hwnd(h));
        let _ = PostMessageW(Some(hwnd(h)), WM_POPUPSYSTEMMENU, WPARAM(0), LPARAM((p.x as u16 as isize) | (p.y as u16 as isize) << 16));
    }
}

pub fn usar(ruta: &str, v: &[isize], nueva: bool) {
    if v.is_empty() || nueva {
        return archivos::abrir(ruta);
    }
    let f = unsafe { GetForegroundWindow() }.0 as isize;
    match v.iter().position(|h| *h == f) {
        Some(_) if v.len() == 1 => alternar(f, true),
        Some(_) => alternar(v[v.len() - 1], false),
        None => alternar(v[0], false),
    }
}

#[derive(Clone, Copy)]
enum Orden {
    Ver(usize),
    Abrir,
    Fijar,
    Quitar,
    Mover(bool),
    Cerrar,
    Ajustes,
}

fn menu_de(dock: HWND) {
    let Some((i, p)) = con(|a| {
        a.dock.quieto = true;
        let i = a.dock.sobre;
        let p = i.and_then(|i| a.dock.programas.piezas.get(i)).map(|p| (p.nombre.clone(), p.ruta.clone(), p.fijada, p.ventanas.clone()));
        a.dock_pintar();
        (i, p)
    }) else {
        return;
    };
    let mut ops = vec![];
    if let Some((_, _, fijada, v)) = &p {
        if !v.is_empty() {
            ops.extend(v.iter().take(12).enumerate().map(|(n, h)| Op::Item(titulo(*h), Orden::Ver(n))));
            ops.push(Op::Linea);
        }
        ops.push(item(if v.is_empty() { "Abrir" } else { "Abrir otra ventana" }, Orden::Abrir));
        if *fijada {
            ops.extend([item("Mover antes", Orden::Mover(false)), item("Mover después", Orden::Mover(true)), item("Quitar del dock", Orden::Quitar)]);
        } else {
            ops.push(item("Fijar en el dock", Orden::Fijar));
        }
        if !v.is_empty() {
            ops.push(item(if v.len() > 1 { "Cerrar todas las ventanas" } else { "Cerrar la ventana" }, Orden::Cerrar));
        }
        ops.push(Op::Linea);
    }
    ops.push(item("Ajustes del dock…", Orden::Ajustes));
    let antes = unsafe { GetForegroundWindow() };
    let elegido = menu::mostrar(dock, ops);
    con(|a| {
        a.dock.quieto = false;
        a.dock.hwnd.iter().for_each(|h| {
            unsafe { SetTimer(Some(*h), T_ESPERA, 350, None) };
        });
        a.dock_pintar();
    });
    unsafe {
        if GetForegroundWindow() == dock && !antes.is_invalid() {
            let _ = SetForegroundWindow(antes);
        }
    }
    let Some(o) = elegido else { return };
    if let Orden::Ajustes = o {
        return ajustes::abrir_dock();
    }
    let (Some(i), Some((nombre, ruta, _, v))) = (i, p) else { return };
    match o {
        Orden::Ver(n) => unsafe { traer_delante(v[n]) },
        Orden::Abrir => archivos::abrir(&ruta),
        Orden::Fijar => editar(|c| c.dock.fijados.push(Fijado { nombre, ruta })),
        Orden::Quitar => editar(|c| c.dock.fijados.retain(|f| f.ruta != ruta)),
        Orden::Mover(despues) => editar(|c| {
            let f = &mut c.dock.fijados;
            let j = if despues { i + 1 } else { i.wrapping_sub(1) };
            if i < f.len() && j < f.len() {
                f.swap(i, j);
            }
        }),
        Orden::Cerrar => cerrar(&v),
        Orden::Ajustes => {}
    }
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = punto(lp);
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER => {
            if wp.0 != T_CUADRO {
                let _ = KillTimer(Some(h), wp.0);
            }
            con(|a| match wp.0 {
                T_CUADRO => a.dock_cuadro(),
                T_NOMBRE => {
                    a.dock.nombrar = true;
                    a.dock_pintar();
                }
                _ => a.dock_esconder(),
            });
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            con(|a| {
                a.dock_raton(Some(xy));
                a.dock_llevar();
            });
        }
        WM_MOUSELEAVE => {
            con(|a| a.dock_raton(None));
        }
        WM_LBUTTONDOWN => {
            SetCapture(h);
            con(|a| {
                a.dock_raton(Some(xy));
                a.dock.arrastre = a.dock.sobre.map(|de| Arrastre { de, desde: xy, movido: false });
            });
        }
        WM_LBUTTONUP => {
            let a = con(|a| a.dock.arrastre.take()).flatten();
            let _ = ReleaseCapture();
            let Some(a) = a else { return LRESULT(0) };
            if a.movido {
                let orden: Vec<String> = con(|a| a.dock.programas.piezas.iter().filter(|p| p.fijada).map(|p| p.ruta.clone()).collect()).unwrap_or_default();
                editar(|c| c.dock.fijados.sort_by_key(|f| orden.iter().position(|r| *r == f.ruta)));
                con(|a| a.dock_raton(Some(xy)));
            } else {
                pulsar(false);
            }
        }
        WM_CAPTURECHANGED => {
            con(|a| {
                if a.dock.arrastre.take().is_some_and(|x| x.movido) {
                    a.dock_mirar();
                    a.dock_pintar();
                }
            });
        }
        WM_MBUTTONUP => pulsar(true),
        WM_RBUTTONUP => menu_de(h),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

#[implement(IDropTarget)]
struct Destino {
    rutas: RefCell<Vec<String>>,
}

impl Destino {
    fn efecto(&self, permitidos: DROPEFFECT) -> DROPEFFECT {
        if self.rutas.borrow().is_empty() {
            return DROPEFFECT_NONE;
        }
        [DROPEFFECT_LINK, DROPEFFECT_COPY].into_iter().find(|e| permitidos.contains(*e)).unwrap_or(DROPEFFECT_NONE)
    }

    fn seguir(&self, pt: Option<&POINTL>) {
        con(|a| {
            let m = a.dock.marco;
            a.dock_raton(pt.map(|p| (p.x - m.x, p.y - m.y)));
            a.dock.hueco = pt.map(|_| a.dock_hueco()).filter(|_| !self.rutas.borrow().is_empty());
            a.dock_pintar();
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

    fn Drop(&self, _: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        self.seguir(Some(pt));
        unsafe { *e = self.efecto(*e) };
        let rutas = std::mem::take(&mut *self.rutas.borrow_mut());
        let hueco = con(|a| a.dock.hueco.take()).flatten().unwrap_or(0);
        self.seguir(None);
        let nuevos: Vec<Fijado> = rutas.iter().map(|r| fijar(r)).collect();
        editar(|c| {
            let v = &mut c.dock.fijados;
            let nuevos: Vec<Fijado> = nuevos.into_iter().filter(|n| !v.iter().any(|f| f.ruta == n.ruta)).collect();
            let i = hueco.min(v.len());
            v.splice(i..i, nuevos);
        });
        Ok(())
    }
}
