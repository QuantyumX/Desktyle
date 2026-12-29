//! Start button icon: a click-through window placed over the button. Nothing runs inside Explorer.

use super::barra::{a_la_vista, clasica, de_windows, marco_de, raices, tras_la_barra};
use super::util::*;
use super::{iconos, modo, App};
use crate::boton::{dibujar, distintos, pintar, placa, tapa, vale};
use crate::color::Color;
use crate::geometria::{esc, Rect};
use crate::lienzo::{Imagen, Lienzo};
use crate::modelo::{BotonInicio, IconoInicio};
use std::cell::{Cell, RefCell};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, BSTR, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaBoton");

const SUYO: PCWSTR = if cfg!(feature = "wine") { w!("BUTTON") } else { w!("Start") };

type Pedido = (BotonInicio, Color);

static APARTADO: Mutex<Option<Rect>> = Mutex::new(None);

pub fn apartado() -> Option<Rect> {
    APARTADO.lock().map_or(None, |a| *a)
}

fn apartar(r: Option<Rect>) {
    if let Ok(mut a) = APARTADO.lock() {
        *a = r;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Papel {
    Icono,
    Tapa,
    Propio,
}

thread_local! {
    static VENTANA: Cell<isize> = const { Cell::new(0) };
    static PAPELES: RefCell<Vec<(isize, Papel)>> = const { RefCell::new(vec![]) };
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Modo {
    Pasa,
    Coge,
    Encima,
}

pub struct Boton {
    pedido: Pedido,
    manda: Sender<Pedido>,
    estado: Arc<Mutex<String>>,
}

impl App {
    pub fn boton_al_dia(&mut self) {
        let b = &self.cfg.barra.boton;
        if !b.activo || super::tareas::ventana().is_some() {
            self.boton = None;
            return;
        }
        let pedido = (b.clone(), if b.del_tema { self.cfg.estilo.acento.toque() } else { b.color });
        match &mut self.boton {
            Some(b) if b.pedido == pedido => {}
            Some(b) => {
                let _ = b.manda.send(pedido.clone());
                b.pedido = pedido;
            }
            None => {
                let (manda, recibe) = channel();
                let estado = Arc::new(Mutex::new("buscando el botón".to_string()));
                let (suyo, primero, ventana) = (estado.clone(), pedido.clone(), self.hwnd.0 as isize);
                std::thread::spawn(move || unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    VENTANA.set(ventana);
                    bucle(primero, recibe, suyo);
                    apartar(None);
                    CoUninitialize();
                });
                self.boton = Some(Boton { pedido, manda, estado });
            }
        }
    }

    pub fn boton_informe(&self) -> String {
        self.boton.as_ref().and_then(|b| b.estado.lock().ok().map(|e| e.clone())).unwrap_or_else(|| "el de Windows".into())
    }
}

struct Buscador {
    uia: Option<IUIAutomation>,
    suyo: Option<IUIAutomationElement>,
    buscado: Option<Instant>,
    visto: Option<(Rect, Instant)>,
    tiempo: Option<IUIAutomationElement>,
    mirado_tiempo: Option<Instant>,
}

impl Buscador {
    unsafe fn sitio(&mut self, barra: HWND) -> Option<Rect> {
        let ahora = Instant::now();
        if let Some(r) = self.mirar(barra) {
            self.visto = Some((r, ahora));
        }
        self.visto.filter(|v| ahora - v.1 < Duration::from_secs(4)).map(|v| v.0)
    }

    unsafe fn elemento(&self, barra: HWND, nombre: &str) -> Option<IUIAutomationElement> {
        let busca = |u: &IUIAutomation, raiz: HWND| -> windows::core::Result<IUIAutomationElement> {
            let c = u.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(nombre)))?;
            u.ElementFromHandle(raiz)?.FindFirst(TreeScope_Descendants, &c)
        };
        let u = self.uia.as_ref()?;
        raices(barra).find_map(|r| busca(u, r).ok())
    }

    unsafe fn tiempo(&mut self, barra: HWND) -> Option<Rect> {
        if clasica(barra) || !super::barra_windows::tiempo() {
            self.tiempo = None;
            return None;
        }
        let r = |e: &Option<IUIAutomationElement>| e.as_ref().and_then(|e| e.CurrentBoundingRectangle().ok()).map(de_rect).filter(|r| r.w > 8);
        let ya = r(&self.tiempo);
        if ya.is_none() && self.mirado_tiempo.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            self.mirado_tiempo = Some(Instant::now());
            self.tiempo = self.elemento(barra, "WidgetsButton");
            return r(&self.tiempo);
        }
        ya
    }

    unsafe fn mirar(&mut self, barra: HWND) -> Option<Rect> {
        let b = marco_de(barra);
        let dentro = |r: &Rect| r.w > 8 && r.h > 8 && r.w < b.w / 2 && r.pisa(&b);
        if let Some(r) = clasico(barra).map(marco_de).filter(dentro) {
            return Some(r);
        }
        if let Some(r) = self.suyo.as_ref().and_then(|e| e.CurrentBoundingRectangle().ok()).map(de_rect).filter(dentro) {
            return Some(r);
        }
        self.suyo = None;
        if self.buscado.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) {
            return None;
        }
        self.buscado = Some(Instant::now());
        self.suyo = self.elemento(barra, "StartButton");
        self.suyo.as_ref().and_then(|e| e.CurrentBoundingRectangle().ok()).map(de_rect).filter(dentro)
    }
}

unsafe fn clasico(barra: HWND) -> Option<HWND> {
    if !cfg!(feature = "wine") && !clasica(barra) {
        return None;
    }
    FindWindowExW(Some(barra), None, SUYO, PCWSTR::null()).ok().filter(|h| IsWindowVisible(*h).as_bool())
}

/// Placed inside the taskbar, so it rises with it when Start or search opens.
unsafe fn sitio_dentro(barra: HWND) -> Option<HWND> {
    if clasica(barra) { clasico(barra) } else { Some(barra) }
}

unsafe fn capa(modo: Modo, padre: Option<HWND>, barra: HWND, papel: Papel) -> Option<HWND> {
    let pasa = if papel == Papel::Icono && modo != Modo::Coge { WS_EX_TRANSPARENT } else { WINDOW_EX_STYLE(0) };
    let e = WS_EX_LAYERED | WS_EX_NOACTIVATE | pasa;
    let h = match padre.filter(|_| modo != Modo::Encima) {
        Some(p) => {
            let quieta = if p != barra && papel == Papel::Icono { WS_DISABLED } else { WINDOW_STYLE(0) };
            CreateWindowExW(e | WS_EX_NOPARENTNOTIFY, CLASE, w!("Desktyle"), WS_CHILD | quieta, 0, 0, 10, 10, Some(p), None, None, None).ok()?
        }
        None => CreateWindowExW(e | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).ok()?,
    };
    PAPELES.with_borrow_mut(|v| v.push((h.0 as isize, papel)));
    Some(h)
}

/// Windows 11 may put its own layer on top when it redraws the taskbar.
pub unsafe fn sobre_el_dibujo(h: HWND) {
    let mut otra = GetWindow(h, GW_HWNDPREV);
    while let Ok(o) = otra {
        if super::escritorio::clase(o) == "Windows.UI.Composition.DesktopWindowContentBridge" {
            let _ = SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            return;
        }
        otra = GetWindow(o, GW_HWNDPREV);
    }
}

unsafe fn deja_pasar(h: HWND, boton: Rect) -> bool {
    let p = POINT { x: boton.x + boton.w / 2, y: boton.y + boton.h / 2 };
    let con = WindowFromPoint(p);
    let _ = ShowWindow(h, SW_HIDE);
    let sin = WindowFromPoint(p);
    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    con == sin
}

unsafe fn alrededor(r: Rect) -> Option<Vec<u32>> {
    let mut b = Bufer::nuevo(r.w + 2, r.h + 2)?;
    let pantalla = GetDC(None);
    let ok = BitBlt(b.dc, 0, 0, r.w + 2, r.h + 2, Some(pantalla), r.x - 1, r.y - 1, SRCCOPY).is_ok();
    ReleaseDC(None, pantalla);
    ok.then(|| b.px().to_vec())
}

pub fn icono((b, color): &Pedido, px: i32) -> Option<Imagen> {
    if b.icono == IconoInicio::Archivo {
        let mut i = Some(&b.archivo).filter(|r| vale(r)).and_then(|r| iconos::elegida(r, px))?;
        if b.pintar && crate::boton::se_puede_pintar(&b.archivo) {
            pintar(&mut i, *color);
        }
        return Some(i);
    }
    let mut i = Imagen { w: px, h: px, px: vec![0; (px * px) as usize] };
    let base = if modo::barra_clara() { Color(27, 27, 27) } else { Color(255, 255, 255) };
    dibujar(&mut Lienzo::nuevo(px, px, &mut i.px), Rect::new(0, 0, px, px), b.icono, *color, base);
    Some(i)
}

fn estampar(px: &mut [u32], (w, a): (i32, i32), img: &Imagen, lado: i32) {
    let k = lado.min(w) as f32 / img.w.max(img.h).max(1) as f32;
    let (iw, ia) = (img.w as f32 * k, img.h as f32 * k);
    let mut l = Lienzo::nuevo(w, a, px);
    if img.w == lado && img.h == lado && lado <= w {
        l.imagen(img, (w - lado) / 2, (a - lado) / 2, 255);
    } else {
        l.imagen_en(img, (w as f32 - iw) / 2., (a as f32 - ia) / 2., iw, ia, 255);
    }
}

unsafe fn poner(h: HWND, r: Rect, padre: Option<HWND>, fondo: &[u32], img: Option<&Imagen>, px: i32, brillo: bool) -> Vec<(usize, u32)> {
    let Some(mut buf) = Bufer::nuevo(r.w, r.h) else { return vec![] };
    let lisa = placa(fondo, r.w, r.h);
    buf.px().copy_from_slice(&lisa);
    if brillo {
        Lienzo::nuevo(r.w, r.h, buf.px()).caja(Rect::new(0, 0, r.w, r.h), r.h as f32 * 0.12, Color(255, 255, 255), 22);
    }
    if let Some(img) = img {
        estampar(buf.px(), (r.w, r.h), img, px);
    }
    let v = match img {
        Some(_) => buf.px().iter().zip(&lisa).enumerate().filter(|(_, (a, b))| distintos(**a, **b)).map(|(i, (a, _))| (i, *a)).collect(),
        None => (0..lisa.len()).map(|i| (i, fondo[(i / r.w as usize + 1) * (r.w as usize + 2) + i % r.w as usize + 1])).filter(|(i, a)| distintos(*a, lisa[*i])).map(|(i, _)| (i, lisa[i])).collect(),
    };
    subir(h, r, padre, buf.dc);
    v
}

unsafe fn poner_propio(h: HWND, r: Rect, padre: Option<HWND>, img: &Imagen, px: i32, brillo: bool) {
    let Some(mut buf) = Bufer::nuevo(r.w, r.h) else { return };
    buf.px().fill(0x0100_0000);
    if brillo {
        let c = if modo::barra_clara() { Color(0, 0, 0) } else { Color(255, 255, 255) };
        Lienzo::nuevo(r.w, r.h, buf.px()).caja(Rect::new(0, 0, r.w, r.h), r.h as f32 * 0.12, c, 24);
    }
    estampar(buf.px(), (r.w, r.h), img, px);
    subir(h, r, padre, buf.dc);
}

unsafe fn subir(h: HWND, r: Rect, padre: Option<HWND>, dc: HDC) {
    let o = padre.map_or((0, 0), |p| (marco_de(p).x, marco_de(p).y));
    poner_capa(h, r, o, dc, 255);
}

pub unsafe fn se_nota(r: Rect, dibujo: &[(usize, u32)]) -> bool {
    let Some(p) = alrededor(r) else { return true };
    let en = |i: usize| p[(i / r.w as usize + 1) * (r.w as usize + 2) + i % r.w as usize + 1];
    dibujo.iter().filter(|(i, c)| distintos(en(*i), *c)).count() * 3 <= dibujo.len()
}

#[derive(Clone, Copy)]
struct Puesta {
    h: HWND,
    padre: Option<HWND>,
    papel: Papel,
}

impl Drop for Capas {
    fn drop(&mut self) {
        self.soltar();
    }
}

#[derive(Default)]
struct Capas {
    sobre: Option<Puesta>,
    propia: Option<Puesta>,
}

impl Capas {
    fn soltar(&mut self) {
        for c in [self.sobre.take(), self.propia.take()].into_iter().flatten() {
            PAPELES.with_borrow_mut(|v| v.retain(|p| p.0 != c.h.0 as isize));
            unsafe {
                let _ = DestroyWindow(c.h);
            }
        }
    }

    fn todas(&self) -> impl Iterator<Item = Puesta> {
        [self.sobre, self.propia].into_iter().flatten()
    }

    fn esconder(&self) {
        for c in self.todas() {
            unsafe {
                let _ = ShowWindow(c.h, SW_HIDE);
            }
        }
    }
}

fn sitio_propio(barra: Rect, tiempo: Option<Rect>, escala: f32) -> Rect {
    let (m, w) = (esc(4, escala), esc(44, escala));
    let x = tiempo.filter(|t| t.x < barra.x + barra.w / 4).map_or(barra.x + 2 * m, |t| t.der() + m);
    Rect::new(x, barra.y + m, w, barra.h - 2 * m)
}

unsafe fn bucle(mut pedido: Pedido, recibe: Receiver<Pedido>, estado: Arc<Mutex<String>>) {
    let mut capas = Capas::default();
    let (mut modo, mut para, mut porque) = (Modo::Pasa, None, "");
    let mut busca = Buscador { uia: CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok(), suyo: None, buscado: None, visto: None, tiempo: None, mirado_tiempo: None };
    let mut hecho: Option<(i32, bool, Option<Imagen>)> = None;
    let mut puesto: Option<(Rect, Vec<u32>, bool)> = None;
    let mut propio: Option<(Rect, bool)> = None;
    let mut mirado = Instant::now();
    let mut dibujo = vec![];
    let mut dudas = Some(0);
    loop {
        let fin = loop {
            match recibe.try_recv() {
                Ok(p) => (pedido, hecho, puesto, propio) = (p, None, None, None),
                Err(e) => break e == TryRecvError::Disconnected,
            }
        };
        if fin {
            break;
        }
        let mut espera = 250;
        let mut dice = "escondido".to_string();
        let suya = de_windows();
        let quiere = suya.and_then(|b| sitio_dentro(b));
        if para != quiere {
            (para, modo, porque) = (quiere, Modo::Pasa, "");
        }
        let dentro = quiere.filter(|_| modo != Modo::Encima);
        let se_ve = suya.is_some_and(a_la_vista);
        let barra = suya.filter(|_| se_ve || dentro.is_some());
        let avanzado = super::dentro::hecho();
        let quitado = pedido.0.izquierda && avanzado & super::dentro::SIN_BOTON != 0;
        let sobra = !pedido.0.izquierda && avanzado & super::dentro::CON_IMAGEN != 0;
        let sitio = match barra {
            _ if sobra => None,
            Some(b) if quitado => Some((b, Rect::default())),
            b => b.and_then(|b| Some((b, busca.sitio(b)?))),
        };
        if sobra {
            dice = "cambiado dentro de la barra".into();
        } else if barra.is_some() && sitio.is_none() {
            dice = "no se encuentra el botón".into();
        }
        let separado = quitado || pedido.0.izquierda && sitio.is_some_and(|(b, s)| s.x - marco_de(b).x > marco_de(b).w / 8);
        let papel = if separado { Papel::Tapa } else { Papel::Icono };
        let vale = |c: &Puesta| IsWindow(Some(c.h)).as_bool() && c.padre == dentro;
        if sobra || quitado && capas.sobre.is_some() || capas.todas().any(|c| !vale(&c)) || capas.sobre.is_some_and(|c| c.papel != papel) || capas.propia.is_some() != separado {
            capas.soltar();
        }
        if let (None, Some((b, _))) = (capas.sobre.or(capas.propia), sitio) {
            let nueva = |papel| capa(modo, dentro, b, papel).map(|h| Puesta { h, padre: dentro, papel });
            (capas.sobre, capas.propia) = (if quitado { None } else { nueva(papel) }, if separado { nueva(Papel::Propio) } else { None });
            (puesto, propio, dudas) = (None, None, Some(0));
            if capas.sobre.or(capas.propia).is_none() && modo != Modo::Encima {
                (modo, porque) = (Modo::Encima, ", porque no deja entrar");
            }
        }
        let mut hueco = None;
        if let (Some((barra, boton)), Some(alguna)) = (sitio, capas.sobre.or(capas.propia)) {
            let escala = GetDpiForWindow(barra).max(96) as f32 / 96.;
            let px = esc(pedido.0.tamano, escala);
            let claro = modo::barra_clara();
            if hecho.as_ref().is_none_or(|h| (h.0, h.1) != (px, claro)) {
                (hecho, puesto, propio) = (Some((px, claro, icono(&pedido, px))), None, None);
            }
            let r = if separado { Rect::new(boton.x, boton.y + esc(3, escala), boton.w, boton.h - 2 * esc(3, escala)) } else { tapa(boton, px, escala) };
            let izquierdo = capas.propia.map(|c| (c, sitio_propio(marco_de(barra), busca.tiempo(barra), escala)));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            if boton.contiene(p.x, p.y) || izquierdo.is_some_and(|(_, r)| r.contiene(p.x, p.y)) {
                espera = 33;
            } else if marco_de(barra).contiene(p.x, p.y) || dentro.is_none() {
                espera = 60;
            }
            if let Some((_, _, Some(img))) = &hecho {
                let brillo = papel == Papel::Icono && modo == Modo::Coge && r.contiene(p.x, p.y);
                if capas.sobre.is_some() && se_ve && (espera == 33 || mirado.elapsed() > Duration::from_secs(1) || puesto.as_ref().is_none_or(|p| p.0 != r)) {
                    mirado = Instant::now();
                    let liso = if claro { 0xFFEE_EEEE } else { 0xFF1C_1C1C };
                    let fondo = alrededor(r).unwrap_or_else(|| vec![liso; ((r.w + 2) * (r.h + 2)) as usize]);
                    let orilla = orilla(&fondo, r.w + 2, r.h + 2);
                    if puesto.as_ref().is_none_or(|p| p.0 != r || p.1 != orilla || p.2 != brillo) {
                        let v = poner(alguna.h, r, alguna.padre, &fondo, (papel == Papel::Icono).then_some(img), px, brillo);
                        if papel == Papel::Icono || puesto.is_none() {
                            dibujo = v;
                        }
                        puesto = Some((r, orilla, brillo));
                    }
                }
                if let Some((c, r)) = izquierdo {
                    hueco = Some(r);
                    let brillo = r.contiene(p.x, p.y);
                    if se_ve && propio != Some((r, brillo)) {
                        poner_propio(c.h, r, c.padre, img, px, brillo);
                        propio = Some((r, brillo));
                    }
                }
                for c in capas.todas() {
                    if c.padre.is_none() {
                        if se_ve {
                            tras_la_barra(c.h, barra);
                        }
                    } else if c.padre == Some(barra) {
                        sobre_el_dibujo(c.h);
                    }
                }
                if let Some(n) = dudas.filter(|_| dentro.is_some() && se_ve && !dibujo.is_empty()) {
                    std::thread::sleep(Duration::from_millis(60));
                    if !se_nota(r, &dibujo) {
                        dudas = Some(n + 1);
                        if n >= 6 {
                            (modo, porque) = (Modo::Encima, ", porque dentro no se veía");
                        }
                    } else {
                        dudas = None;
                        if modo == Modo::Pasa && papel == Papel::Icono && dentro == Some(barra) && !deja_pasar(alguna.h, boton) {
                            modo = Modo::Coge;
                            capas.soltar();
                        }
                    }
                }
                let donde = match modo {
                    Modo::Encima => "encima",
                    Modo::Pasa => "dentro",
                    Modo::Coge => "dentro y con los clics",
                };
                dice = format!("puesto {donde}{porque} en {},{} de {}x{}, sobre el botón de {},{} de {}x{}", r.x, r.y, r.w, r.h, boton.x, boton.y, boton.w, boton.h);
                if let Some(r) = hueco {
                    dice += &format!(", y a la izquierda en {},{} de {}x{}", r.x, r.y, r.w, r.h);
                }
            } else {
                dice = "no se puede leer la imagen".into();
                (puesto, propio) = (None, None);
                capas.esconder();
            }
        } else {
            (puesto, propio) = (None, None);
            capas.esconder();
        }
        apartar(hueco);
        if let Ok(mut e) = estado.lock() {
            *e = dice;
        }
        MsgWaitForMultipleObjects(None, false, espera, QS_ALLINPUT);
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&m);
        }
    }
}

fn orilla(b: &[u32], w: i32, h: i32) -> Vec<u32> {
    (0..w * h).filter(|i| matches!(i / w, 0) || i / w == h - 1 || i % w == 0 || i % w == w - 1).map(|i| b[i as usize] & 0xFF_FFFF).collect()
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pasa = GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0;
    match m {
        WM_NCHITTEST if pasa => LRESULT(HTTRANSPARENT as isize),
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE if PAPELES.with_borrow(|v| v.contains(&(h.0 as isize, Papel::Propio))) => {
            let _ = PostMessageW(Some(HWND(VENTANA.get() as *mut _)), super::M_EN_INICIO, WPARAM(h.0 as usize), LPARAM(0));
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let papel = PAPELES.with_borrow(|v| v.iter().find(|p| p.0 == h.0 as isize).map(|p| p.1));
            match papel {
                Some(Papel::Propio) if m == WM_LBUTTONUP => {
                    let _ = PostMessageW(Some(HWND(VENTANA.get() as *mut _)), super::M_MENU, WPARAM(0), LPARAM(0));
                }
                Some(Papel::Icono | Papel::Propio) => super::tecla::de_windows(m == WM_RBUTTONUP),
                _ => {}
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_propio_va_a_la_esquina_o_tras_el_tiempo() {
        let barra = Rect::new(0, 1020, 1920, 60);
        assert_eq!(sitio_propio(barra, None, 1.25), Rect::new(10, 1025, 55, 50));
        assert_eq!(sitio_propio(barra, Some(Rect::new(8, 1020, 190, 60)), 1.25).x, 203);
        assert_eq!(sitio_propio(barra, Some(Rect::new(1500, 1020, 190, 60)), 1.25).x, 10);
    }
}
