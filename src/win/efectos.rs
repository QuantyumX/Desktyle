//! Animations and colors for other programs' windows, applied from outside.

use super::util::*;
use super::{barra, con, dock, escritorio, App};
use crate::efectos::{entrar, salir};
use crate::geometria::{esc, Rect};
use crate::modelo::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaEfecto");
const DE_WINDOWS: u32 = 0xFFFF_FFFF;

static TOCADAS: Mutex<Vec<isize>> = Mutex::new(vec![]);
static SIN_LA_SUYA: AtomicBool = AtomicBool::new(false);

struct Viva {
    h: isize,
    desde: Instant,
    efecto: Efecto,
    casa: (i32, i32),
    puesta: [(i32, i32); 2],
    quieta: bool,
    escala: f32,
}

struct Copia {
    ventana: HWND,
    miniatura: isize,
    desde: Instant,
    efecto: Efecto,
    de: Rect,
    a: Rect,
    escala: f32,
}

#[derive(Default)]
pub struct Efectos {
    ganchos: Vec<HWINEVENTHOOK>,
    vivas: Vec<Viva>,
    copias: Vec<Copia>,
    conocidas: HashSet<isize>,
    vestidas: HashMap<isize, Fondo>,
    propias: HashSet<isize>,
    pub veces: (u32, u32, u32),
}

#[derive(Clone, Copy)]
struct Fondo {
    antes: u32,
    ahora: u32,
}

const CON_MATERIAL: u32 = 2;

fn material_de(h: isize) -> u32 {
    let mut v = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(HWND(h as *mut _), DWMWA_SYSTEMBACKDROP_TYPE, (&mut v as *mut u32).cast(), 4);
    }
    v
}

/// Store apps draw translucent frames. Changing their color would make them see-through.
fn de_la_tienda(h: HWND) -> bool {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        dock::programa_de(h, pid).exe.to_lowercase().contains("\\windowsapps\\")
    }
}

fn desvestir(h: isize, f: Fondo) {
    for (que, v) in [(DWMWA_CAPTION_COLOR, DE_WINDOWS), (DWMWA_TEXT_COLOR, DE_WINDOWS), (DWMWA_WINDOW_CORNER_PREFERENCE, 0)] {
        poner_dato(h, que, v);
    }
    if f.antes != f.ahora && material_de(h) == f.ahora {
        poner_dato(h, DWMWA_SYSTEMBACKDROP_TYPE, f.antes);
    }
}

fn poner_dato(h: isize, que: DWMWINDOWATTRIBUTE, v: u32) {
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(h as *mut _), que, (&v as *const u32).cast(), 4);
    }
}

fn normal(h: HWND) -> bool {
    unsafe {
        let (s, e) = (GetWindowLongW(h, GWL_STYLE) as u32, GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let suelta = GetWindow(h, GW_OWNER).map_or(true, |o| o.is_invalid());
        IsWindowVisible(h).as_bool()
            && s & WS_CHILD.0 == 0
            && s & WS_CAPTION.0 == WS_CAPTION.0
            && e & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0
            && suelta
            && !escritorio::es_escritorio(h)
            && !escritorio::invisible(h)
    }
}

fn exceptuada(lista: &str, h: HWND) -> bool {
    if lista.trim().is_empty() {
        return false;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    let exe = unsafe { dock::programa_de(h, pid) }.exe;
    let nombre = exe.rsplit('\\').next().unwrap_or_default().trim_end_matches(".exe");
    lista.split(',').map(|x| x.trim().to_lowercase()).any(|x| !x.is_empty() && x.trim_end_matches(".exe") == nombre)
}

fn anima(e: &Efecto) -> bool {
    e.movimiento != Movimiento::Ninguno
}

unsafe fn transparentar(h: HWND) -> bool {
    let e = GetWindowLongW(h, GWL_EXSTYLE);
    if e as u32 & WS_EX_LAYERED.0 != 0 {
        return false;
    }
    TOCADAS.lock().unwrap_or_else(|x| x.into_inner()).push(h.0 as isize);
    SetWindowLongW(h, GWL_EXSTYLE, e | WS_EX_LAYERED.0 as i32);
    true
}

unsafe fn opaca(h: HWND) {
    let mut v = TOCADAS.lock().unwrap_or_else(|x| x.into_inner());
    let antes = v.len();
    v.retain(|x| *x != h.0 as isize);
    if v.len() != antes && IsWindow(Some(h)).as_bool() {
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) & !(WS_EX_LAYERED.0 as i32));
    }
}

/// Changed for this session only.
fn animacion_de_windows(si: bool) {
    let mut a = ANIMATIONINFO { cbSize: size_of::<ANIMATIONINFO>() as u32, iMinAnimate: 0 };
    let n = a.cbSize;
    unsafe {
        if si {
            if SIN_LA_SUYA.swap(false, Ordering::Relaxed) {
                a.iMinAnimate = 1;
                let _ = SystemParametersInfoW(SPI_SETANIMATION, n, Some((&mut a as *mut ANIMATIONINFO).cast()), Default::default());
            }
        } else if !SIN_LA_SUYA.load(Ordering::Relaxed) {
            let _ = SystemParametersInfoW(SPI_GETANIMATION, n, Some((&mut a as *mut ANIMATIONINFO).cast()), Default::default());
            if a.iMinAnimate != 0 {
                a.iMinAnimate = 0;
                let _ = SystemParametersInfoW(SPI_SETANIMATION, n, Some((&mut a as *mut ANIMATIONINFO).cast()), Default::default());
                SIN_LA_SUYA.store(true, Ordering::Relaxed);
            }
        }
    }
}

pub fn devolver() {
    let v = std::mem::take(&mut *TOCADAS.lock().unwrap_or_else(|x| x.into_inner()));
    for h in v {
        unsafe {
            let h = HWND(h as *mut _);
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) & !(WS_EX_LAYERED.0 as i32));
        }
    }
    animacion_de_windows(true);
}

fn todas() -> Vec<isize> {
    dock::abiertas().into_iter().filter(|h| normal(HWND(*h as *mut _))).collect()
}

impl App {
    pub fn efectos_al_dia(&mut self) {
        let c = &self.cfg.efectos();
        let (entra, sale) = (anima(&c.abrir) || c.vestido.activo, anima(&c.minimizar));
        let vuelve = anima(&c.restaurar);
        let e = &mut self.efectos;
        for g in e.ganchos.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(g);
            }
        }
        let mut oir = |a, b| {
            let g = unsafe { SetWinEventHook(a, b, None, Some(al_ocurrir), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
            if !g.is_invalid() {
                e.ganchos.push(g);
            }
        };
        if entra {
            oir(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW);
            oir(EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED);
        }
        if sale || vuelve {
            oir(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND);
        }
        e.conocidas = if entra { todas().into_iter().collect() } else { Default::default() };
        animacion_de_windows(!sale);
        self.vestir_todas();
    }

    pub fn vestir_todas(&mut self) {
        if !self.cfg.efectos().vestido.activo {
            std::mem::take(&mut self.efectos.vestidas).into_iter().for_each(|(h, f)| desvestir(h, f));
            self.efectos.propias.clear();
            return;
        }
        let viva = |h: &isize| unsafe { IsWindow(Some(HWND(*h as *mut _))) }.as_bool();
        self.efectos.vestidas.retain(|h, _| viva(h));
        self.efectos.propias.retain(viva);
        todas().into_iter().for_each(|h| self.vestir(h));
    }

    fn vestir(&mut self, h: isize) {
        let v = &self.cfg.efectos();
        if !v.vestido.activo || exceptuada(&v.excepto, HWND(h as *mut _)) {
            return;
        }
        if self.efectos.propias.contains(&h) {
            return;
        }
        let (previo, tiene) = (self.efectos.vestidas.get(&h).copied(), material_de(h));
        let suyo = tiene >= CON_MATERIAL && previo.is_none_or(|f| f.ahora != tiene);
        if suyo || previo.is_none() && de_la_tienda(HWND(h as *mut _)) {
            if self.efectos.vestidas.remove(&h).is_some() {
                desvestir(h, Fondo { antes: tiene, ahora: tiene });
            }
            self.efectos.propias.insert(h);
            return;
        }
        let antes = previo.map_or(tiene, |f| f.antes);
        let v = &v.vestido;
        let detras = v.distinguir && unsafe { GetForegroundWindow() }.0 as isize != h;
        let (titulo, texto) = if detras { (v.titulo_detras, v.texto_detras) } else { (v.titulo, v.texto) };
        let n = |c: crate::color::Color| c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16;
        let (fondo, material) = match v.material {
            Material::Color => (n(titulo), antes),
            Material::Mica => (DE_WINDOWS, DWMSBT_MAINWINDOW.0 as u32),
            Material::Acrilico => (DE_WINDOWS, DWMSBT_TRANSIENTWINDOW.0 as u32),
        };
        let esquinas = match v.esquinas {
            Esquinas::Windows => DWMWCP_DEFAULT,
            Esquinas::Rectas => DWMWCP_DONOTROUND,
            Esquinas::Pequenas => DWMWCP_ROUNDSMALL,
            Esquinas::Redondas => DWMWCP_ROUND,
        };
        poner_dato(h, DWMWA_CAPTION_COLOR, fondo);
        poner_dato(h, DWMWA_TEXT_COLOR, n(texto));
        poner_dato(h, DWMWA_WINDOW_CORNER_PREFERENCE, esquinas.0 as u32);
        if material != tiene {
            poner_dato(h, DWMWA_SYSTEMBACKDROP_TYPE, material);
        }
        self.efectos.vestidas.insert(h, Fondo { antes, ahora: material });
    }

    pub fn vestidas_informe(&self) -> String {
        let nombre = |h: &isize| {
            let mut pid = 0;
            let exe = unsafe {
                GetWindowThreadProcessId(HWND(*h as *mut _), Some(&mut pid));
                dock::programa_de(HWND(*h as *mut _), pid).exe
            };
            format!("{} ({})", exe.rsplit('\\').next().unwrap_or_default(), material_de(*h))
        };
        let lista = |v: Vec<String>| if v.is_empty() { "ninguna".to_string() } else { v.join(", ") };
        let e = &self.efectos;
        format!("{}; con el suyo: {}", lista(e.vestidas.keys().map(nombre).collect()), lista(e.propias.iter().map(nombre).collect()))
    }

    pub fn vestir_foco(&mut self) {
        let v = &self.cfg.efectos().vestido;
        if v.activo && v.distinguir {
            self.vestir_todas();
        }
    }

    fn aparece(&mut self, h: HWND, vuelve: bool) {
        let n = h.0 as isize;
        let nueva = self.efectos.conocidas.insert(n) || vuelve;
        if self.efectos.conocidas.len() > 400 {
            self.efectos.conocidas.retain(|h| unsafe { IsWindow(Some(HWND(*h as *mut _))) }.as_bool());
        }
        self.vestir(n);
        let c = &self.cfg.efectos();
        let e = if vuelve { c.restaurar.clone() } else { c.abrir.clone() };
        if nueva && anima(&e) && !exceptuada(&c.excepto, h) {
            self.efectos.veces.0 += 1;
            self.animar_ventana(h, e);
        }
    }

    pub fn animar_ventana(&mut self, h: HWND, efecto: Efecto) {
        let r = barra::marco_de(h);
        let n = h.0 as isize;
        if r.w < 160 || r.h < 100 || barra::llena(h) || self.efectos.vivas.iter().any(|v| v.h == n) || !unsafe { transparentar(h) } {
            return;
        }
        let casa = (r.x, r.y);
        let quieta = unsafe { IsZoomed(h) }.as_bool();
        let escala = unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.;
        self.efectos.vivas.push(Viva { h: n, desde: Instant::now(), efecto, casa, puesta: [casa; 2], quieta, escala });
        self.efectos_cuadro();
    }

    pub fn efectos_cuadro(&mut self) {
        const COMO: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOSIZE.0 | SWP_NOZORDER.0 | SWP_NOACTIVATE.0 | SWP_NOOWNERZORDER.0 | SWP_ASYNCWINDOWPOS.0);
        self.efectos.vivas.retain_mut(|v| unsafe {
            let h = HWND(v.h as *mut _);
            if !IsWindow(Some(h)).as_bool() {
                opaca(h);
                return false;
            }
            let t = v.desde.elapsed().as_secs_f32() * 1000. / v.efecto.ms as f32;
            let m = entrar(&v.efecto, t);
            let r = barra::marco_de(h);
            v.quieta |= !v.puesta.contains(&(r.x, r.y)) || IsZoomed(h).as_bool() || IsIconic(h).as_bool();
            if !v.quieta {
                let fin = t >= 1.;
                let d = |x: f32| if fin { 0 } else { (x * v.escala).round() as i32 };
                let a = (v.casa.0 + d(m.dx), v.casa.1 + d(m.dy));
                if a != v.puesta[1] {
                    let _ = SetWindowPos(h, None, a.0, a.1, 0, 0, COMO);
                    v.puesta = [v.puesta[1], a];
                }
            }
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), (m.alfa * 255.) as u8, LWA_ALPHA);
            if t >= 1. {
                opaca(h);
            }
            t < 1.
        });
        self.efectos.copias.retain_mut(|c| {
            let t = c.desde.elapsed().as_secs_f32() * 1000. / c.efecto.ms as f32;
            if t >= 1. {
                c.quitar();
                return false;
            }
            c.dibujar(t);
            true
        });
        if !self.efectos.vivas.is_empty() || !self.efectos.copias.is_empty() {
            self.temporizador(super::T_EFECTO, 10);
        }
    }

    fn se_minimiza(&mut self, h: HWND) {
        let c = &self.cfg.efectos();
        if !anima(&c.minimizar) || exceptuada(&c.excepto, h) {
            return;
        }
        let efecto = c.minimizar.clone();
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if unsafe { GetWindowPlacement(h, &mut p) }.is_err() {
            return;
        }
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            let _ = GetMonitorInfoW(MonitorFromRect(&p.rcNormalPosition, MONITOR_DEFAULTTONEAREST), &mut i);
        }
        let (toda, util) = (de_rect(i.rcMonitor), de_rect(i.rcWork));
        let de = if p.flags.contains(WPF_RESTORETOMAXIMIZED) {
            util
        } else {
            let r = de_rect(p.rcNormalPosition);
            Rect { x: r.x + util.x - toda.x, y: r.y + util.y - toda.y, ..r }
        };
        if de.w < 160 || de.h < 100 {
            return;
        }
        let escala = unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.;
        let s = |v| esc(v, escala);
        let a = self.dock_icono_de(h.0 as isize).unwrap_or(Rect::new(toda.x + toda.w / 2 - s(24), toda.aba() - s(40), s(48), s(32)));
        self.efectos.veces.1 += 1;
        let dentro = |r: Rect| Rect { x: r.x - toda.x, y: r.y - toda.y, ..r };
        unsafe {
            let e = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
            let Ok(v) = CreateWindowExW(e, CLASE, w!("Desktyle"), WS_POPUP, toda.x, toda.y, toda.w, toda.h, None, None, None, None) else { return };
            let _ = SetLayeredWindowAttributes(v, COLORREF(0), 255, LWA_ALPHA);
            let Ok(miniatura) = DwmRegisterThumbnail(v, h) else {
                self.efectos.veces.2 += 1;
                let _ = DestroyWindow(v);
                return;
            };
            let c = Copia { ventana: v, miniatura, desde: Instant::now(), efecto, de: dentro(de), a: dentro(a), escala };
            c.dibujar(0.);
            let _ = ShowWindow(v, SW_SHOWNOACTIVATE);
            self.efectos.copias.push(c);
        }
        self.efectos_cuadro();
    }

    pub fn efectos_quitar(&mut self) {
        self.cfg.ventanas = Default::default();
        self.efectos_al_dia();
        for v in std::mem::take(&mut self.efectos.vivas).into_iter().filter(|v| !v.quieta) {
            unsafe {
                let _ = SetWindowPos(HWND(v.h as *mut _), None, v.casa.0, v.casa.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
        self.efectos.copias.drain(..).for_each(|c| c.quitar());
        devolver();
    }
}

impl Copia {
    fn dibujar(&self, t: f32) {
        let m = salir(&self.efecto, t);
        let f = |a: i32, b: i32| (a as f32 + (b - a) as f32 * m.encogida).round() as i32;
        let r = Rect::new(f(self.de.x, self.a.x), f(self.de.y, self.a.y), f(self.de.w, self.a.w), f(self.de.h, self.a.h));
        let (x, y) = (r.x + (m.dx * self.escala) as i32, r.y + (m.dy * self.escala) as i32);
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_VISIBLE,
            rcDestination: RECT { left: x, top: y, right: x + r.w.max(1), bottom: y + r.h.max(1) },
            opacity: (m.alfa * 255.) as u8,
            fVisible: true.into(),
            ..Default::default()
        };
        unsafe {
            let _ = DwmUpdateThumbnailProperties(self.miniatura, &p);
        }
    }

    fn quitar(&self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.miniatura);
            let _ = DestroyWindow(self.ventana);
        }
    }
}

unsafe extern "system" fn al_ocurrir(_: HWINEVENTHOOK, evento: u32, h: HWND, objeto: i32, hijo: i32, _: u32, _: u32) {
    if objeto != 0 || hijo != 0 || GetAncestor(h, GA_ROOT) != h {
        return;
    }
    match evento {
        EVENT_SYSTEM_MINIMIZESTART => {
            con(|a| a.se_minimiza(h));
        }
        _ if !normal(h) => {}
        EVENT_SYSTEM_MINIMIZEEND => {
            con(|a| a.aparece(h, true));
        }
        _ => {
            con(|a| a.aparece(h, false));
        }
    }
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, wp, lp)
}
