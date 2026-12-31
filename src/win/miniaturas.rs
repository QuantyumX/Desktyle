//! Window previews over the taskbar, drawn by DWM.

use super::dock;
use super::tareas::colores;
use super::texto::Tipo;
use super::util::*;
use super::{con, App};
use crate::geometria::{esc, Rect};
use crate::idioma::t;
use crate::lienzo::Lienzo;
use crate::modelo::Alineacion;
use crate::tareas::{ancho_de_cada, encajar, Cosa};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaMiniaturas");
const T_FUERA: usize = 1;
const T_VISTAZO: usize = 2;

struct Una {
    ventana: isize,
    copia: Option<isize>,
    zona: Rect,
    caja: Rect,
}

pub struct Miniaturas {
    hwnd: HWND,
    ancla: Cosa,
    todas: Vec<Una>,
    sobre: Option<usize>,
    en_aspa: bool,
    lado_aspa: i32,
    vistazo: Option<(HWND, isize)>,
}

impl Miniaturas {
    fn sin_vistazo(&mut self) {
        if let Some((h, c)) = self.vistazo.take() {
            unsafe {
                let _ = DwmUnregisterThumbnail(c);
                let _ = DestroyWindow(h);
            }
        }
    }
}

impl Una {
    fn soltar(&self) {
        if let Some(c) = self.copia {
            unsafe {
                let _ = DwmUnregisterThumbnail(c);
            }
        }
    }
}

impl App {
    pub fn miniaturas_quitar(&mut self) {
        if let Some(mut m) = self.miniaturas.take() {
            m.sin_vistazo();
            m.todas.iter().for_each(Una::soltar);
            unsafe {
                let _ = DestroyWindow(m.hwnd);
            }
        }
    }

    pub fn miniaturas_poner(&mut self, ancla: Cosa) -> bool {
        let ventanas = self.tareas.ventanas_de(ancla);
        let Some(sitio) = self.tareas.sitio(ancla).filter(|_| self.cfg.tareas.miniaturas && !ventanas.is_empty()) else {
            self.miniaturas_quitar();
            return false;
        };
        if self.miniaturas.as_ref().is_some_and(|m| m.ancla == ancla && m.todas.iter().map(|u| u.ventana).eq(ventanas.iter().copied())) {
            return true;
        }
        let (barra, escala) = (self.tareas.marco, self.tareas.escala);
        let s = |v| esc(v, escala);
        let Some(cada) = ancho_de_cada(ventanas.len() as i32, barra.w - s(16), s(216), s(110)) else {
            self.miniaturas_quitar();
            return false;
        };
        let h = match self.miniaturas.take() {
            Some(mut m) => {
                m.sin_vistazo();
                m.todas.iter().for_each(Una::soltar);
                m.hwnd
            }
            None => {
                let e = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
                match unsafe { CreateWindowExW(e, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 10, 10, None, None, None, None) } {
                    Ok(h) => h,
                    Err(_) => return false,
                }
            }
        };
        let (titulo, m) = (s(30), s(8));
        let alto = titulo + (cada - 2 * m) * 10 / 16 + m;
        let todas: Vec<Una> = ventanas
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let caja = Rect::new(i as i32 * cada, 0, cada, alto);
                let zona = Rect::new(caja.x + m, titulo, cada - 2 * m, alto - titulo - m);
                let (copia, zona) = unsafe { copiar(h, dock::hwnd(*v), zona) };
                Una { ventana: *v, copia, zona, caja }
            })
            .collect();
        let w = cada * todas.len() as i32;
        let x = (sitio.x + (sitio.w - w) / 2).clamp(barra.x, (barra.der() - w).max(barra.x));
        let y = if barra.y >= alto { barra.y - alto } else { barra.aba() };
        self.miniaturas = Some(Miniaturas { hwnd: h, ancla, todas, sobre: None, en_aspa: false, lado_aspa: s(30), vistazo: None });
        unsafe {
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, w, alto, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(h), None, false);
        }
        true
    }

    pub fn miniaturas_de(&self) -> Option<Cosa> {
        self.miniaturas.as_ref().map(|m| m.ancla)
    }

    /// Over another icon they stay, and its own wait decides.
    pub fn miniaturas_mirar(&mut self) {
        let Some(m) = &self.miniaturas else { return };
        let p = cursor();
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(m.hwnd, &mut r);
        }
        if !de_rect(r).contiene(p.x, p.y) && self.tareas.bajo_el_raton().is_none() {
            self.miniaturas_quitar();
        }
    }

    pub fn miniaturas_al_dia(&mut self) {
        if let Some(a) = self.miniaturas.as_ref().map(|m| m.ancla) {
            self.miniaturas_poner(a);
        }
    }

    fn miniaturas_pintar(&mut self, dc: HDC) {
        let Some(m) = &self.miniaturas else { return };
        let Some(ultima) = m.todas.last() else { return };
        let (w, h) = (ultima.caja.der(), ultima.caja.h);
        let Some(mut buf) = Bufer::nuevo(w, h) else { return };
        let suyo = buf.dc;
        let (fondo, _, color) = colores(&self.cfg);
        let escala = self.tareas.escala;
        let s = |v| esc(v, escala);
        let mut l = Lienzo::nuevo(w, h, buf.px());
        l.caja(Rect::new(0, 0, w, h), 0., fondo, 255);
        let icono = self.tareas.ruta_de(m.ancla).and_then(|r| self.iconos.pedir(&r, self.tareas.lado_icono(), 0));
        let letra = Tipo { familia: "Segoe UI", px: s(12), negrita: false, color, alfa: 255, alin: Alineacion::Izquierda, varias: false, sombra: false };
        for (i, u) in m.todas.iter().enumerate() {
            let encima = m.sobre == Some(i);
            if encima {
                l.caja(u.caja, 0., color, 34);
            }
            let lado = s(16);
            let mut x = u.caja.x + s(8);
            if let Some(img) = &icono {
                l.imagen_en(img, x as f32, (m.lado_aspa - lado) as f32 / 2., lado as f32, lado as f32, 255);
                x += lado + s(6);
                if u.copia.is_none() {
                    let g = img.w.min(u.zona.w);
                    l.imagen_en(img, (u.zona.x + (u.zona.w - g) / 2) as f32, (u.zona.y + (u.zona.h - g) / 2) as f32, g as f32, g as f32, 255);
                }
            }
            let hasta = u.caja.der() - if encima { m.lado_aspa } else { s(8) };
            self.texto.dibujar(&mut l, &dock::titulo(u.ventana).replace("&&", "&"), Rect::new(x, 0, hasta - x, m.lado_aspa), &letra);
            if encima {
                let r = Rect::new(u.caja.der() - m.lado_aspa, 0, m.lado_aspa, m.lado_aspa);
                if m.en_aspa {
                    l.caja(r, 0., crate::color::Color(232, 17, 35), 255);
                }
                let (cx, cy, d) = (r.x as f32 + r.w as f32 / 2., r.h as f32 / 2., s(5) as f32);
                let c = if m.en_aspa { crate::color::Color::BLANCO } else { color };
                for q in [1., -1.] {
                    l.trazo(&[(cx - d, cy - d * q), (cx + d, cy + d * q)], 1.3 * escala, |_| c, 255);
                }
            }
        }
        l.contorno(Rect::new(0, 0, w, h), 0., 1., color, 50);
        unsafe {
            let _ = BitBlt(dc, 0, 0, w, h, Some(suyo), 0, 0, SRCCOPY);
        }
    }

    fn miniaturas_en(&self, x: i32, y: i32) -> (Option<usize>, bool) {
        let Some(m) = &self.miniaturas else { return (None, false) };
        let i = m.todas.iter().position(|u| u.caja.contiene(x, y));
        (i, i.is_some_and(|i| y < m.lado_aspa && x >= m.todas[i].caja.der() - m.lado_aspa))
    }

    fn miniaturas_raton(&mut self, xy: Option<(i32, i32)>) {
        let nuevo = xy.map_or((None, false), |(x, y)| self.miniaturas_en(x, y));
        let Some(m) = &mut self.miniaturas else { return };
        if (m.sobre, m.en_aspa) != nuevo {
            if m.sobre != nuevo.0 {
                m.sin_vistazo();
                unsafe { SetTimer(Some(m.hwnd), T_VISTAZO, 450, None) };
            }
            (m.sobre, m.en_aspa) = nuevo;
            unsafe {
                let _ = InvalidateRect(Some(m.hwnd), None, false);
            }
        }
        let (h, nombre) = (m.hwnd, m.en_aspa.then(|| t("Cerrar")));
        self.letrero_sobre(h, nombre);
    }
}

impl App {
    fn miniaturas_vistazo(&mut self) {
        let Some(m) = self.miniaturas.as_mut().filter(|m| m.vistazo.is_none()) else { return };
        let Some(v) = m.sobre.and_then(|i| m.todas.get(i)).filter(|u| u.copia.is_some()).map(|u| dock::hwnd(u.ventana)) else { return };
        unsafe {
            if IsIconic(v).as_bool() || GetForegroundWindow() == v {
                return;
            }
            let (mut toda, mut vista) = (RECT::default(), RECT::default());
            if GetWindowRect(v, &mut toda).is_err() || DwmGetWindowAttribute(v, DWMWA_EXTENDED_FRAME_BOUNDS, &mut vista as *mut _ as *mut _, size_of::<RECT>() as u32).is_err() {
                return;
            }
            let r = de_rect(vista);
            let e = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT;
            let Ok(h) = CreateWindowExW(e, super::letrero::CLASE, w!("Desktyle"), WS_POPUP, r.x, r.y, r.w, r.h, None, None, None, None) else { return };
            let Ok(c) = DwmRegisterThumbnail(h, v) else {
                let _ = DestroyWindow(h);
                return;
            };
            let t = DwmQueryThumbnailSourceSize(c).unwrap_or_default();
            let (dx, dy) = if t.cx == toda.right - toda.left { (vista.left - toda.left, vista.top - toda.top) } else { (0, 0) };
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE,
                rcDestination: RECT { left: 0, top: 0, right: r.w, bottom: r.h },
                rcSource: RECT { left: dx, top: dy, right: dx + r.w, bottom: dy + r.h },
                fVisible: true.into(),
                ..Default::default()
            };
            if DwmUpdateThumbnailProperties(c, &p).is_err() {
                let _ = DwmUnregisterThumbnail(c);
                let _ = DestroyWindow(h);
                return;
            }
            let _ = SetWindowPos(h, Some(m.hwnd), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            m.vistazo = Some((h, c));
        }
    }
}

unsafe fn copiar(en: HWND, de: HWND, z: Rect) -> (Option<isize>, Rect) {
    let Ok(c) = DwmRegisterThumbnail(en, de) else { return (None, z) };
    let t = DwmQueryThumbnailSourceSize(c).unwrap_or_default();
    let r = encajar(z, t.cx, t.cy);
    let p = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE,
        rcDestination: RECT { left: r.x, top: r.y, right: r.der(), bottom: r.aba() },
        fVisible: true.into(),
        ..Default::default()
    };
    if DwmUpdateThumbnailProperties(c, &p).is_err() {
        let _ = DwmUnregisterThumbnail(c);
        return (None, z);
    }
    (Some(c), r)
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = punto(lp);
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            con(|a| a.miniaturas_pintar(dc));
            let _ = EndPaint(h, &p);
        }
        WM_MOUSEMOVE => {
            let mut s = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut s);
            con(|a| a.miniaturas_raton(Some((x, y))));
        }
        WM_MOUSELEAVE => {
            con(|a| a.miniaturas_raton(None));
            SetTimer(Some(h), T_FUERA, 250, None);
        }
        WM_TIMER if wp.0 == T_VISTAZO => {
            let _ = KillTimer(Some(h), T_VISTAZO);
            con(|a| a.miniaturas_vistazo());
        }
        WM_TIMER => {
            let _ = KillTimer(Some(h), T_FUERA);
            con(|a| a.miniaturas_mirar());
        }
        WM_RBUTTONUP => {
            let v = con(|a| {
                let v = a.miniaturas_en(x, y).0.and_then(|i| a.miniaturas.as_ref().map(|m| m.todas[i].ventana));
                a.miniaturas_quitar();
                v
            });
            if let Some(v) = v.flatten() {
                dock::menu_de_ventana(v);
            }
        }
        WM_LBUTTONUP | WM_MBUTTONUP => {
            let (cual, aspa) = con(|a| {
                let (i, aspa) = a.miniaturas_en(x, y);
                (i.and_then(|i| a.miniaturas.as_ref().map(|m| m.todas[i].ventana)), aspa)
            })
            .unwrap_or_default();
            let Some(v) = cual else { return LRESULT(0) };
            if aspa || m == WM_MBUTTONUP {
                dock::cerrar(&[v]);
            } else {
                con(|a| {
                    a.miniaturas_quitar();
                    a.tareas.bajada = None;
                });
                dock::traer_delante(v);
            }
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
