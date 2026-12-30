//! Taskbar widgets: a window placed over a free gap. Nothing runs inside Explorer.

use super::movimiento;
use super::escritorio;
use super::menu::{self, Op};
use super::musica::Pulsacion;
use super::util::*;
use super::widgets::{self, EnBarra};
use super::{ajustes, animar, archivos, con, dock, editar, modo, panel, App, M_BARRA};
use crate::barra::{acercar, cruza, hueco, llevar, ordenar, repartir, Pieza};
use crate::idioma::t;
use crate::geometria::{esc, Rect};
use crate::lienzo::Lienzo;
use crate::modelo::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaBarra");
const MUSICA_MIN: i32 = 150;
const T_ANIMA: usize = 1;
const T_AGARRE: usize = 2;

const SUYA: PCWSTR = if cfg!(feature = "wine") { w!("BarraDePrueba") } else { w!("Shell_TrayWnd") };

pub fn de_windows() -> Option<HWND> {
    let mut h = None;
    loop {
        let x = unsafe { FindWindowExW(None, h, SUYA, PCWSTR::null()) }.ok()?;
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(x, Some(&mut pid)) };
        if pid != std::process::id() {
            return Some(x);
        }
        h = Some(x);
    }
}

fn la_de_abajo() -> Option<HWND> {
    super::tareas::ventana().or_else(de_windows)
}

pub fn clasica(barra: HWND) -> bool {
    dibujo(barra).is_none()
}

fn dibujo(barra: HWND) -> Option<HWND> {
    unsafe { FindWindowExW(Some(barra), None, w!("Windows.UI.Composition.DesktopWindowContentBridge"), PCWSTR::null()) }.ok()
}

pub fn raices(barra: HWND) -> impl Iterator<Item = HWND> {
    dibujo(barra).into_iter().chain([barra])
}

pub fn marco_de(h: HWND) -> Rect {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(h, &mut r);
    }
    de_rect(r)
}

/// Finds the taskbar buttons on its own thread, because Explorer may be slow to answer.
static FALLO: Mutex<String> = Mutex::new(String::new());

struct Medidor {
    vivo: Arc<AtomicBool>,
    medidas: Receiver<Vec<Rect>>,
}

impl Medidor {
    fn nuevo(ventana: HWND) -> Medidor {
        let vivo = Arc::new(AtomicBool::new(true));
        let (tx, medidas) = channel();
        let (sigue, ventana) = (vivo.clone(), ventana.0 as isize);
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: Option<IUIAutomation> = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
            let mut antes = None;
            while sigue.load(Ordering::Relaxed) {
                if let Some(b) = de_windows() {
                    let mut v = vec![];
                    let mut fallo = "sin accesibilidad".to_string();
                    for (i, r) in raices(b).enumerate() {
                        let Some(u) = &uia else { break };
                        match botones(u, r, marco_de(b).w / 2) {
                            Ok(x) if !x.is_empty() => {
                                v = x;
                                fallo.clear();
                                break;
                            }
                            Ok(_) => fallo = format!("nada en {i}"),
                            Err(e) => fallo = format!("{:X} en {i}", e.code().0),
                        }
                    }
                    if let Ok(mut f) = FALLO.lock() {
                        *f = fallo;
                    }
                    if cfg!(feature = "wine") {
                        v = hijas(b);
                    }
                    if !v.is_empty() {
                        v.extend(ventanas(b));
                        v.extend(super::boton::apartado());
                    }
                    if antes.as_ref() != Some(&v) {
                        antes = Some(v.clone());
                        if tx.send(v).is_err() {
                            break;
                        }
                        let _ = PostMessageW(Some(HWND(ventana as *mut _)), M_BARRA, WPARAM(0), LPARAM(0));
                    }
                }
                std::thread::sleep(Duration::from_millis(1500));
            }
            drop(uia);
            CoUninitialize();
        });
        Medidor { vivo, medidas }
    }
}

impl Drop for Medidor {
    fn drop(&mut self) {
        self.vivo.store(false, Ordering::Relaxed);
    }
}

unsafe fn botones(u: &IUIAutomation, raiz: HWND, tope: i32) -> windows::core::Result<Vec<Rect>> {
    let pide = u.CreateCacheRequest()?;
    pide.AddProperty(UIA_BoundingRectanglePropertyId)?;
    pide.AddProperty(UIA_ControlTypePropertyId)?;
    pide.SetAutomationElementMode(AutomationElementMode_None)?;
    let todos = u.ElementFromHandle(raiz)?.FindAllBuildCache(TreeScope_Descendants, &u.ControlViewCondition()?, &pide)?;
    let mut v = vec![];
    for i in 0..todos.Length()? {
        let e = todos.GetElement(i)?;
        let (Ok(tipo), Ok(r)) = (e.CachedControlType(), e.CachedBoundingRectangle()) else { continue };
        let r = de_rect(r);
        if ![UIA_PaneControlTypeId, UIA_GroupControlTypeId, UIA_WindowControlTypeId, UIA_ToolBarControlTypeId, UIA_ListControlTypeId, UIA_CustomControlTypeId].contains(&tipo) && r.w < tope {
            v.push(r);
        }
    }
    Ok(v)
}

unsafe fn hijas(barra: HWND) -> Vec<Rect> {
    let (mut v, mut h) = (vec![], None);
    while let Ok(x) = FindWindowExW(Some(barra), h, w!("BUTTON"), PCWSTR::null()) {
        v.push(marco_de(x));
        h = Some(x);
    }
    v
}

unsafe fn ventanas(barra: HWND) -> Vec<Rect> {
    [w!("Start"), w!("TrayNotifyWnd")]
        .iter()
        .filter_map(|c| FindWindowExW(Some(barra), None, *c, PCWSTR::null()).ok())
        .filter(|h| IsWindowVisible(*h).as_bool())
        .map(marco_de)
        .collect()
}

#[derive(Default)]
pub struct Barra {
    hwnd: Option<HWND>,
    medidor: Option<Medidor>,
    ocupados: Option<Vec<Rect>>,
    marco: Rect,
    escala: f32,
    piezas: Vec<(Pieza, Rect)>,
    visible: bool,
    raton: Option<(i32, i32)>,
    pulsada: Option<(Pieza, i32)>,
    movida: bool,
    /// Held long enough to be about to move.
    agarrada: bool,
    /// From the mouse to the edge of the pressed one.
    agarre: i32,
    /// Where each one is drawn, on the screen. It glides towards its place in `piezas`.
    vistas: Vec<(Pieza, f32)>,
    pintado: Rect,
    paso: Option<Instant>,
    padre: Option<HWND>,
    rechaza: Option<HWND>,
    muestra: Vec<(usize, u32)>,
    dudas: Option<u8>,
    pintada: Option<Instant>,
}

fn pantalla_de(h: HWND) -> Rect {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut i);
    }
    de_rect(i.rcMonitor)
}

pub fn llena(h: HWND) -> bool {
    cubre(marco_de(h), pantalla_de(h))
}

fn cubre(r: Rect, p: Rect) -> bool {
    r.x <= p.x && r.y <= p.y && r.der() >= p.der() && r.aba() >= p.aba()
}

pub fn pantalla_llena(barra: HWND) -> bool {
    quien_llena(barra).is_some()
}

fn quien_llena(barra: HWND) -> Option<HWND> {
    unsafe {
        let f = GetForegroundWindow();
        if f.is_invalid() || f == GetDesktopWindow() || escritorio::es_escritorio(f) || !cubre(marco_de(f), pantalla_de(barra)) {
            return None;
        }
        if matches!(escritorio::clase(f).as_str(), "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "Shell_TrayWnd" | "ForegroundStaging" | "ParcelaLlevar") {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(f, Some(&mut pid));
        let programa = dock::archivo_de(pid).to_lowercase();
        let suyo = ["searchhost.exe", "searchapp.exe", "searchui.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe", "textinputhost.exe"];
        (!suyo.iter().any(|n| programa.ends_with(n))).then_some(f)
    }
}

pub fn a_la_vista(barra: HWND) -> bool {
    let r = marco_de(barra);
    if !unsafe { IsWindowVisible(barra) }.as_bool() || r.h <= 0 || r.h > r.w || pantalla_llena(barra) {
        return false;
    }
    let p = pantalla_de(barra);
    r.aba().min(p.aba()) - r.y.max(p.y) >= r.h * 3 / 4
}

pub fn tras_la_barra(h: HWND, barra: HWND) {
    unsafe {
        let mut otra = GetWindow(barra, GW_HWNDPREV).ok();
        for _ in 0..200 {
            match otra {
                Some(o) if o == h => return,
                Some(o) => otra = GetWindow(o, GW_HWNDPREV).ok(),
                None => break,
            }
        }
        let tras = GetWindow(barra, GW_HWNDPREV).ok().unwrap_or(HWND_TOPMOST);
        let _ = SetWindowPos(h, Some(tras), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn aspecto(c: &Config) -> Estilo {
    let e = estilo(c);
    if c.barra.como_parcelas {
        return e;
    }
    if c.tareas.activo {
        return super::tareas::muestra(c);
    }
    let fondo = if modo::barra_clara() { crate::color::Color(238, 238, 238) } else { crate::color::Color(28, 28, 28) };
    Estilo { fondo, degradado: false, opacidad: 92, redondeo: 4, borde_grosor: 0, ..e }
}

fn estilo(c: &Config) -> Estilo {
    let base = Estilo { titulo_visible: false, texto_sombra: false, ..c.estilo.clone() };
    if c.barra.como_parcelas {
        return base;
    }
    if c.tareas.activo {
        let e = super::tareas::aspecto(c);
        return Estilo { texto_color: e.texto_color, texto_sombra: e.texto_sombra, fuente: "Segoe UI".into(), ..base };
    }
    let claro = modo::barra_clara();
    let texto = if claro { crate::color::Color(27, 27, 27) } else { crate::color::Color(255, 255, 255) };
    Estilo { texto_color: texto, fuente: "Segoe UI".into(), ..base }
}

impl App {
    pub fn barra_usa(&self, p: Pieza) -> bool {
        let b = &self.cfg.barra;
        b.activa
            && match p {
                Pieza::Musica => b.musica,
                Pieza::Equipo => b.equipo,
                Pieza::Red => b.red,
                Pieza::Correo => b.correo,
                Pieza::Pilas => b.pilas,
                Pieza::Inicio => self.cfg.inicio.activo && super::tareas::ventana().is_none() && super::boton::apartado().is_none(),
            }
    }

    pub fn barra_al_dia(&mut self) {
        if !self.cfg.barra.activa {
            if let Some(h) = std::mem::take(&mut self.barra).hwnd {
                super::reloj::quitar(h, T_ANIMA);
                unsafe {
                    let _ = DestroyWindow(h);
                }
            }
            return;
        }
        if super::tareas::ventana().is_some() {
            self.barra.medidor = None;
        } else if self.barra.medidor.is_none() {
            self.barra.medidor = Some(Medidor::nuevo(self.hwnd));
        }
        self.barra_situar();
    }

    /// Created inside the taskbar. A floating window would vanish when Start opens.
    fn barra_ventana(&mut self) {
        let b = &mut self.barra;
        let quiere = if super::tareas::ventana().is_some() { None } else { de_windows().filter(|h| Some(*h) != b.rechaza) };
        if b.hwnd.is_some_and(|h| !unsafe { IsWindow(Some(h)) }.as_bool() || b.padre != quiere) {
            if let Some(h) = b.hwnd.take() {
                super::reloj::quitar(h, T_ANIMA);
                b.paso = None;
                unsafe {
                    let _ = DestroyWindow(h);
                }
            }
        }
        if b.hwnd.is_some() {
            return;
        }
        let e = WS_EX_LAYERED | WS_EX_NOACTIVATE;
        let nueva = |padre: Option<HWND>| unsafe {
            let (e, s) = if padre.is_some() { (e | WS_EX_NOPARENTNOTIFY, WS_CHILD) } else { (e | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, WS_POPUP) };
            CreateWindowExW(e, CLASE, w!("Desktyle"), s, 0, 0, 10, 10, padre, None, None, None).ok()
        };
        b.padre = quiere;
        b.hwnd = nueva(quiere);
        if b.hwnd.is_none() && quiere.is_some() {
            (b.rechaza, b.padre, b.hwnd) = (quiere, None, nueva(None));
        }
        (b.dudas, b.muestra) = (b.padre.map(|_| 0), vec![]);
    }

    fn barra_comprobar(&mut self) {
        let b = &mut self.barra;
        let Some(n) = b.dudas.filter(|_| b.visible && !b.muestra.is_empty() && b.pintada.is_some_and(|t| t.elapsed() > Duration::from_millis(100))) else { return };
        if unsafe { super::boton::se_nota(b.marco, &b.muestra) } {
            b.dudas = None;
        } else {
            b.dudas = Some(n + 1);
            if n >= 6 {
                b.rechaza = b.padre;
            }
        }
        b.muestra.clear();
    }

    pub fn barra_medida(&mut self) {
        if let Some(v) = self.barra.medidor.as_ref().and_then(|m| m.medidas.try_iter().last()) {
            self.barra.ocupados = Some(v);
            self.barra_situar();
        }
    }

    pub fn barra_informe(&self) -> String {
        let b = &self.barra;
        if b.hwnd.is_none() {
            return "apagada".into();
        }
        let r = la_de_abajo().map(marco_de).unwrap_or_default();
        let mut v: Vec<(i32, i32)> = b.ocupados.iter().flatten().map(|r| (r.x, r.der())).collect();
        v.sort();
        v.dedup();
        let tramos: Vec<String> = v.iter().map(|(a, b)| format!("{a}-{b}")).collect();
        let sitio = if b.visible { format!("a la vista {} en {},{} de {}x{}", if b.padre.is_some() { "dentro" } else { "encima" }, b.marco.x, b.marco.y, b.marco.w, b.marco.h) } else {
            match la_de_abajo().and_then(quien_llena) {
                Some(h) => format!("escondida por una ventana de clase {}", escritorio::clase(h)),
                None => "escondida".into(),
            }
        };
        format!("{sitio}; la de Windows en {},{} de {}x{}, ocupado: {}", r.x, r.y, r.w, r.h, if tramos.is_empty() { format!("no se sabe ({})", FALLO.lock().map(|f| f.clone()).unwrap_or_default()) } else { tramos.join(" ") })
    }

    fn barra_piezas(&self, s: impl Fn(i32) -> i32) -> Vec<(Pieza, i32, i32)> {
        let ancho = self.cfg.barra.ancho.max(MUSICA_MIN);
        let suena = self.datos.cancion_de(Fuente::Ambas).is_some_and(|c| !c.titulo.is_empty());
        let pilas = self.datos.pilas.as_ref().map_or(0, |v| v.len().min(widgets::PILAS_EN_BARRA) as i32);
        let mut v: Vec<_> = [(Pieza::Inicio, 40, 40, true), (Pieza::Musica, ancho, MUSICA_MIN, suena), (Pieza::Equipo, 92, 92, true), (Pieza::Correo, 58, 58, true), (Pieza::Pilas, 12 + 56 * pilas, 12 + 56 * pilas, pilas > 0), (Pieza::Red, 92, 92, true)]
            .into_iter()
            .filter(|(p, _, _, hay)| *hay && self.barra_usa(*p))
            .map(|(p, a, m, _)| (p, s(a), s(m)))
            .collect();
        ordenar(&mut v, &self.cfg.barra.orden);
        v
    }

    /// Dragging changes the order, and past the ends, the side. In screen pixels.
    fn barra_llevar(&mut self, x: i32) {
        if self.cfg.general.bloquear {
            return;
        }
        let b = &mut self.barra;
        let Some((cual, desde)) = b.pulsada else { return };
        if !b.movida && (x - desde).abs() < esc(5, b.escala) {
            return;
        }
        if !std::mem::replace(&mut b.movida, true) {
            self.barra_pintar();
        }
        let b = &self.barra;
        let enfrente = match self.cfg.barra.lado {
            Alineacion::Derecha if x < b.marco.x => Some(Alineacion::Izquierda),
            Alineacion::Izquierda | Alineacion::Centro if x > b.marco.der() => Some(Alineacion::Derecha),
            _ => None,
        };
        // Only when all the pieces fit there.
        let otro_lado = enfrente.filter(|l| self.barra_sitio(*l).is_some_and(|(m, v, _)| v.len() == b.piezas.len() && cruza(x, b.marco, m)));
        if let Some(l) = otro_lado {
            self.cfg.barra.lado = l;
            self.barra_situar();
            // Its place among the others changes too, even if the mouse stops here.
            self.barra_llevar(x);
            self.guardar_pronto();
            return;
        }
        if let Some(v) = llevar(&b.piezas, cual, x - b.agarre - b.marco.x) {
            // The hidden ones keep their place after these.
            let resto: Vec<Pieza> = self.cfg.barra.orden.iter().filter(|p| !v.contains(p)).copied().collect();
            self.cfg.barra.orden = [v, resto].concat();
        } else {
            return;
        }
        self.barra_situar();
        self.guardar_pronto();
    }

    /// Whether it was moved, so it is not a click.
    fn barra_soltar(&mut self) -> bool {
        let b = &mut self.barra;
        let era = b.pulsada.take().is_some();
        let movida = std::mem::take(&mut b.movida);
        if era | std::mem::take(&mut b.agarrada) {
            self.barra_pintar();
        }
        movida
    }

    pub fn barra_situar(&mut self) {
        self.barra_comprobar();
        self.barra_ventana();
        let Some(h) = self.barra.hwnd else { return };
        let sitio = self.barra_sitio(self.cfg.barra.lado);
        self.barra.visible = sitio.is_some();
        if let Some((marco, piezas, escala)) = sitio {
            (self.barra.marco, self.barra.piezas, self.barra.escala) = (marco, piezas, escala);
            self.barra_pintar();
            if let (Some(h), Some(suya)) = (self.barra.hwnd, la_de_abajo()) {
                if self.barra.padre.is_some() {
                    unsafe { super::boton::sobre_el_dibujo(h) };
                } else {
                    tras_la_barra(h, suya);
                }
            }
        } else {
            self.barra.piezas.clear();
            self.barra.vistas.clear();
            self.barra.paso = None;
            super::reloj::quitar(h, T_ANIMA);
            unsafe {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
    }

    fn barra_sitio(&self, lado: Alineacion) -> Option<(Rect, Vec<(Pieza, Rect)>, f32)> {
        let suya = la_de_abajo()?;
        let r = marco_de(suya);
        let de_desktyle = self.tareas_ocupado();
        let ocupados = de_desktyle.as_ref().or(self.barra.ocupados.as_ref()).filter(|v| !v.is_empty())?;
        if !a_la_vista(suya) {
            return None;
        }
        let escala = unsafe { GetDpiForWindow(suya) }.max(96) as f32 / 96.;
        let s = |v| esc(v, escala);
        let quiere = self.barra_piezas(s);
        let entre = s(6);
        let total: i32 = quiere.iter().map(|p| p.1).sum::<i32>() + entre * (quiere.len() as i32 - 1);
        let derecha = lado == Alineacion::Derecha;
        let libre = hueco(r, ocupados, derecha, total, s(6))?;
        let sitios = repartir(&quiere, libre.w, entre);
        let ancho = sitios.last().map(|(_, x, w)| x + w)?;
        let alto = Some(r.h - 2 * s(4)).filter(|h| *h > 0)?;
        let x = if derecha { libre.der() - ancho } else { libre.x };
        let piezas = sitios.into_iter().map(|(p, x, w)| (p, Rect::new(x, 0, w, alto))).collect();
        Some((Rect::new(x, r.y + s(4), ancho, alto), piezas, escala))
    }

    pub fn barra_datos(&mut self, p: Pieza) {
        if !self.barra_usa(p) {
            return;
        }
        if matches!(p, Pieza::Musica | Pieza::Pilas) || self.barra.dudas.is_some() {
            self.barra_situar();
        } else {
            self.barra_pintar();
        }
    }

    /// The held one follows the mouse, without leaving the strip, and the rest glide to their places.
    fn barra_animar(&mut self, h: HWND) -> (Rect, Vec<(Pieza, Rect)>) {
        let b = &mut self.barra;
        let dt = match b.paso {
            _ if !animar::activas() => f32::INFINITY,
            Some(t) => t.elapsed().as_secs_f32().min(0.05),
            None => 0.016,
        };
        let llevada = b.pulsada.filter(|_| b.movida).map(|p| p.0);
        let mut sigue = llevada.is_some();
        let mut vistas = Vec::with_capacity(b.piezas.len());
        for (p, r) in &b.piezas {
            let meta = (b.marco.x + r.x) as f32;
            let hacia = |meta: f32| b.vistas.iter().find(|v| v.0 == *p).map_or(meta, |v| acercar(v.1, meta, dt));
            let x = if llevada == Some(*p) {
                let quiere = cursor().x - b.agarre;
                let cabe = quiere.clamp(b.marco.x, (b.marco.der() - r.w).max(b.marco.x));
                // At the edge it glides, so changing sides is not a jump.
                if cabe == quiere { cabe as f32 } else { hacia(cabe as f32) }
            } else {
                hacia(meta)
            };
            sigue |= x != meta;
            vistas.push((*p, x));
        }
        b.vistas = vistas;
        b.paso = sigue.then(Instant::now);
        if sigue {
            super::reloj::poner(h, T_ANIMA);
        } else {
            super::reloj::quitar(h, T_ANIMA);
        }
        let v: Vec<(Pieza, Rect)> = b.piezas.iter().zip(&b.vistas).map(|((p, r), (_, x))| (*p, Rect { x: x.round() as i32, ..*r })).collect();
        let (de, hasta) = (v.iter().map(|p| p.1.x).min().unwrap_or(b.marco.x), v.iter().map(|p| p.1.der()).max().unwrap_or(b.marco.der()));
        b.pintado = Rect { x: de, w: hasta - de, ..b.marco };
        (b.pintado, v.into_iter().map(|(p, r)| (p, Rect { x: r.x - de, ..r })).collect())
    }

    fn barra_pintar(&mut self) {
        let Some(h) = self.barra.hwnd.filter(|_| self.barra.visible) else { return };
        let (r, piezas) = self.barra_animar(h);
        let b = &self.barra;
        let Some(mut buf) = Bufer::nuevo(r.w, r.h) else { return };
        let dc = buf.dc;
        let e = estilo(&self.cfg);
        let mut l = Lienzo::nuevo(r.w, r.h, buf.px());
        if self.cfg.barra.como_parcelas {
            let marco = if b.dudas.is_some() { panel::marco } else { movimiento::marco };
            marco(&mut l, Rect::new(0, 0, r.w, r.h), &e, b.escala, false);
        }
        let (escala, vivo) = (b.escala, self.cfg.barra.como_parcelas && b.dudas.is_none());
        let agarrada = b.pulsada.filter(|_| b.agarrada || b.movida).map(|p| p.0);
        let sobre = if agarrada.is_some() { None } else { widgets_en(self) };
        let (suya, otras): (Vec<_>, Vec<_>) = piezas.into_iter().partition(|p| Some(p.0) == agarrada);
        widgets::barra(&mut l, &mut self.texto, &e, &otras, escala, &mut self.datos, sobre);
        if let [(p, z)] = suya[..] {
            // It goes over the others, so what is under it is not seen through.
            if !self.cfg.barra.como_parcelas {
                for y in z.y.max(0)..z.aba().min(r.h) {
                    l.px[(y * r.w + z.x) as usize..(y * r.w + z.der()) as usize].fill(0);
                }
            }
            widgets::barra(&mut l, &mut self.texto, &e, &suya, escala, &mut self.datos, Some(EnBarra::Pieza(p)));
        }
        let cinta = if vivo { movimiento::borde(&mut buf, Rect::new(0, 0, r.w, r.h), &e, escala, 100) } else { None };
        let o = self.barra.padre.map_or((0, 0), |p| (marco_de(p).x, marco_de(p).y));
        unsafe {
            if self.barra.paso.is_some() {
                self.barra.muestra.clear();
            } else if self.barra.dudas.is_some() {
                self.barra.pintada = Some(Instant::now());
                let px = buf.px();
                self.barra.muestra = (0..px.len()).filter(|i| px[*i] >> 24 == 255).map(|i| (i, px[i])).collect();
            }
            poner_capa(h, r, o, dc, 255);
        }
        movimiento::seguir_en(h, cinta, buf, r, o, 255);
    }

    fn barra_raton(&mut self, r: Option<(i32, i32)>) {
        let en = |r: Option<(i32, i32)>| r.and_then(|(x, y)| widgets::en_barra(&self.barra.piezas, self.barra.escala, x, y));
        let cambia = en(r) != en(self.barra.raton);
        self.barra.raton = r;
        if cambia {
            self.barra_pintar();
        }
        let nombre = match widgets_en(self).filter(|_| !self.barra.movida && !self.barra.agarrada) {
            Some(EnBarra::Boton(p)) => Some(p.nombre()),
            Some(EnBarra::Pieza(Pieza::Inicio)) => Some(t("Menú de inicio")),
            _ => None,
        };
        if let Some(h) = self.barra.hwnd {
            self.letrero_sobre(h, nombre);
        }
    }
}

fn widgets_en(a: &App) -> Option<EnBarra> {
    a.barra.raton.and_then(|(x, y)| widgets::en_barra(&a.barra.piezas, a.barra.escala, x, y))
}

fn pulsar(x: i32, y: i32) {
    match con(|a| widgets::en_barra(&a.barra.piezas, a.barra.escala, x, y)).flatten() {
        Some(EnBarra::Boton(p)) => {
            con(|a| a.musica_pulsar(Fuente::Ambas, p));
        }
        Some(EnBarra::Pieza(Pieza::Musica)) => {
            con(|a| a.emergente_de_barra());
        }
        Some(EnBarra::Pieza(Pieza::Correo)) => match super::pagina_de_correo(0) {
            Some(p) => archivos::abrir_web(&p),
            None => ajustes::abrir_barra(),
        },
        Some(EnBarra::Pieza(Pieza::Pilas)) => archivos::abrir("ms-settings:bluetooth"),
        Some(EnBarra::Pieza(Pieza::Inicio)) => super::inicio::alternar(),
        Some(EnBarra::Pieza(_)) => archivos::administrador_de_tareas(),
        None => {}
    }
}

fn abrir_menu(h: HWND) {
    let Some((lado, bloqueada)) = con(|a| (a.cfg.barra.lado, a.cfg.general.bloquear)) else { return };
    let mut v = vec![];
    if !bloqueada {
        let lados = [("A la izquierda", Alineacion::Izquierda), ("A la derecha", Alineacion::Derecha)];
        v.extend(lados.map(|(n, l)| Op::Marca(t(n).into(), (l == Alineacion::Derecha) == (lado == Alineacion::Derecha), Some(l))));
        v.push(Op::Linea);
    }
    v.push(Op::Item(t("Personalizar…").into(), None));
    match menu::mostrar(h, v) {
        Some(Some(l)) => editar(|c| c.barra.lado = l),
        Some(None) => ajustes::abrir_barra(),
        None => {}
    }
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut xy = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    if (WM_MOUSEFIRST..WM_MOUSEWHEEL).contains(&m) {
        // While they glide, the window doesn't start where it will end up.
        xy.0 += con(|a| a.barra.pintado.x - a.barra.marco.x).unwrap_or(0);
    }
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN => {
            SetCapture(h);
            con(|a| {
                let b = &mut a.barra;
                let pieza = b.piezas.iter().find(|p| p.1.contiene(xy.0, xy.1)).copied();
                if let Some((p, r)) = pieza {
                    b.agarre = xy.0 - r.x;
                    b.pulsada = Some((p, b.marco.x + xy.0));
                    if !a.cfg.general.bloquear {
                        SetTimer(Some(h), T_AGARRE, 200, None);
                    }
                }
                (b.movida, b.agarrada) = (false, false);
            });
        }
        WM_LBUTTONUP => {
            let movida = con(|a| a.barra_soltar());
            let _ = ReleaseCapture();
            if movida != Some(true) {
                pulsar(xy.0, xy.1);
            }
        }
        WM_CAPTURECHANGED => {
            con(|a| a.barra_soltar());
        }
        WM_TIMER if wp.0 == T_ANIMA => {
            super::reloj::visto(h, T_ANIMA);
            con(|a| a.barra_pintar());
        }
        WM_TIMER if wp.0 == T_AGARRE => {
            let _ = KillTimer(Some(h), T_AGARRE);
            con(|a| {
                if a.barra.pulsada.is_some() {
                    a.barra.agarrada = true;
                    a.barra_pintar();
                    a.letrero_sobre(h, None);
                }
            });
        }
        WM_MBUTTONUP => {
            con(|a| a.musica_pulsar(Fuente::Ambas, Pulsacion::Alternar));
        }
        WM_RBUTTONUP => abrir_menu(h),
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            con(|a| {
                a.barra_llevar(cursor().x);
                a.barra_raton(Some(xy));
            });
        }
        WM_MOUSELEAVE => {
            con(|a| a.barra_raton(None));
        }
        WM_MOUSEWHEEL => {
            con(|a| a.volumen_rueda((wp.0 >> 16) as i16 > 0));
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
