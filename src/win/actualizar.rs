//! Updates: checks, downloads, verifies and installs new versions.

use super::ajustes::{self, paleta};
use super::descarga::{bajar, Fallo};
use super::texto::Tipo;
use super::ui::{Paleta, CUERPO, TITULO};
use super::util::*;
use super::{con, emergente, firma, fondos, publicar, renovar, App, M_ACTUALIZAR, M_FONDO, T_ACTUALIZAR, T_MODULO};
use crate::actualizar::*;
use crate::color::Color;
use crate::geometria::{esc, Rect};
use crate::idioma::{t, tf};
use crate::lienzo::Lienzo;
use crate::modelo::*;
use std::sync::mpsc::{channel, Receiver};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: windows::core::PCWSTR = w!("ParcelaAviso");
const PRIMERA: u32 = if cfg!(feature = "wine") { 4_000 } else { 60_000 };
const CADA: u32 = 12 * 3600 * 1000;
const LUEGO: u32 = 10 * 60 * 1000;
const UN_DIA: i64 = 24 * 3600;
pub const YO: &str = env!("CARGO_PKG_VERSION");

pub enum Noticia {
    Mirado(Result<Ficha, Fallo>),
    Avance(i32),
    Bajado(Result<Vec<u8>, Fallo>),
    Modulo(Vec<u8>),
}

#[derive(Default, PartialEq)]
enum Estado {
    #[default]
    Quieto,
    Mirando,
    AlDia,
    Hay,
    Bajando(i32),
    Relevo,
    Error(&'static str),
}

#[derive(Default)]
pub struct Actualizar {
    estado: Estado,
    ficha: Option<Ficha>,
    noticias: Option<Receiver<Noticia>>,
    pedido: bool,
    hwnd: Option<HWND>,
    marco: Rect,
    sobre: Option<Que>,
    botones: Vec<(Que, Rect)>,
    modulo: Option<Vec<u8>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Que {
    Actualizar,
    MasTarde,
    Cambios,
}

fn origen() -> Option<(String, Vec<u8>)> {
    let (pagina, clave) = if PAGINA.is_empty() || PUBLICA.is_empty() { (publicar::pagina()?, publicar::clave_publica()?) } else { (PAGINA.to_string(), PUBLICA.to_string()) };
    Some((pagina, de_hex(&clave)?))
}

pub fn url(pagina: &str, archivo: &str) -> String {
    if cfg!(feature = "wine") && pagina.starts_with("http://") {
        return format!("{pagina}/{archivo}");
    }
    direccion(pagina, archivo)
}

pub fn mirar(pagina: &str, clave: &[u8]) -> Result<Ficha, Fallo> {
    let b = bajar(&url(pagina, FICHA), 256 << 10, |_| {})?;
    leer(&b, |datos, f| firma::vale(clave, datos, f)).ok_or(Fallo::NoEsta)
}

pub fn bajar_archivo(pagina: &str, a: &Archivo, avance: impl FnMut(usize)) -> Result<Vec<u8>, Fallo> {
    let b = bajar(&url(pagina, &a.nombre), a.largo, avance)?;
    let igual = b.len() == a.largo && firma::huella(&b).is_some_and(|h| a_hex(&h) == a.sha256);
    if igual { Ok(b) } else { Err(Fallo::NoEsta) }
}

fn hoy() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn situacion(a: &App) -> (String, bool) {
    let yo = para_ver(YO);
    if origen().is_none() {
        return (tf("Tienes la versión {}. Todavía no hay página de descargas.", &[&yo]), false);
    }
    let y = &a.actualizar;
    match &y.estado {
        Estado::Mirando => (t("Buscando…").into(), false),
        Estado::AlDia => (tf("Tienes la última versión, la {}.", &[&yo]), true),
        Estado::Hay => (tf("Hay una versión nueva, la {}. Tienes la {}.", &[&y.ficha.as_ref().map_or(String::new(), |f| para_ver(&f.version)), &yo]), true),
        Estado::Bajando(n) => (tf("Descargando… {} %", &[n]), false),
        Estado::Relevo => (t("Instalando…").into(), false),
        Estado::Error(e) => (t(e).into(), true),
        Estado::Quieto => (tf("Tienes la versión {}.", &[&yo]), true),
    }
}

impl App {
    pub fn actualizar_al_dia(&mut self, al_abrir: bool) {
        if self.cfg.actualizar.avisar && (al_abrir || self.actualizar.estado == Estado::Quieto) {
            self.temporizador(T_ACTUALIZAR, PRIMERA);
        } else if !self.cfg.actualizar.avisar {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), T_ACTUALIZAR);
            }
        }
    }

    fn en_un_hilo(&mut self, f: impl FnOnce(&dyn Fn(Noticia)) + Send + 'static) {
        let (tx, rx) = channel();
        self.actualizar.noticias = Some(rx);
        let v = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            f(&|n| {
                let _ = tx.send(n);
                unsafe {
                    let _ = PostMessageW(Some(HWND(v as *mut _)), M_ACTUALIZAR, WPARAM(0), LPARAM(0));
                }
            })
        });
    }

    fn actualizar_ocupado(&self) -> bool {
        matches!(self.actualizar.estado, Estado::Mirando | Estado::Bajando(_) | Estado::Relevo)
    }

    pub fn actualizar_buscar(&mut self, pedido: bool) {
        if !pedido {
            self.temporizador(T_ACTUALIZAR, CADA);
        }
        if self.actualizar_ocupado() {
            return;
        }
        if self.actualizar.hwnd.is_some() {
            return;
        }
        let Some((pagina, clave)) = origen() else { return };
        self.actualizar.estado = Estado::Mirando;
        self.actualizar.pedido = pedido;
        let con_modulo = fondos::instalado();
        self.en_un_hilo(move |avisar| {
            let r = mirar(&pagina, &clave);
            let modulo = r.as_ref().ok().filter(|f| con_modulo && f.version == YO).and_then(|f| f.archivo(MODULO)).cloned();
            avisar(Noticia::Mirado(r));
            if let Some(m) = modulo.filter(|m| fondos::huella().is_some_and(|h| h != m.sha256)) {
                if let Ok(b) = bajar_archivo(&pagina, &m, |_| {}) {
                    avisar(Noticia::Modulo(b));
                }
            }
        });
    }

    pub fn actualizar_noticias(&mut self) -> bool {
        let v: Vec<Noticia> = self.actualizar.noticias.iter().flat_map(|r| r.try_iter()).collect();
        let mut poner = false;
        for n in v {
            let y = &mut self.actualizar;
            match n {
                Noticia::Mirado(Ok(f)) if es_posterior(&f.version, YO) && f.archivo(PROGRAMA).is_some() => {
                    let c = &self.cfg.actualizar;
                    let toca = y.pedido || c.despues < hoy() && c.fallida != f.version;
                    (y.estado, y.ficha) = (Estado::Hay, Some(f));
                    if toca {
                        self.actualizar_avisar();
                    }
                }
                Noticia::Mirado(Ok(_)) => y.estado = Estado::AlDia,
                Noticia::Mirado(Err(e)) => {
                    y.estado = Estado::Error(match e {
                        Fallo::Red => "No se ha podido conectar. Se volverá a intentar.",
                        _ => "No hay ninguna versión que se pueda comprobar.",
                    })
                }
                Noticia::Avance(n) => {
                    y.estado = Estado::Bajando(n);
                    self.aviso_pintar();
                }
                Noticia::Bajado(Ok(b)) => {
                    let version = y.ficha.as_ref().map_or(String::new(), |f| f.version.clone());
                    if renovar::preparar(&version, PROGRAMA, &b).is_ok() {
                        y.estado = Estado::Relevo;
                        poner = true;
                    } else {
                        y.estado = Estado::Error("No se ha podido escribir en la carpeta. Sigues con tu versión.");
                    }
                    self.aviso_pintar();
                }
                Noticia::Bajado(Err(e)) => {
                    y.estado = Estado::Error(match e {
                        Fallo::Red => "La descarga se ha cortado. Sigues con tu versión.",
                        _ => "La descarga no es la original y no se ha instalado. Sigues con tu versión.",
                    });
                    self.aviso_pintar();
                }
                Noticia::Modulo(b) => {
                    y.modulo = Some(b);
                    self.fondos.aplicar(&Fondo { activo: false, ..self.cfg.fondo.clone() }, self.hwnd, M_FONDO);
                    self.temporizador(T_MODULO, 4000);
                }
            }
        }
        poner
    }

    pub fn actualizar_modulo(&mut self) {
        if let Some(b) = self.actualizar.modulo.take() {
            fondos::cambiar(&b);
        }
    }

    pub fn actualizar_fallida(&mut self) {
        self.actualizar.estado = Estado::Error("No se ha podido escribir en la carpeta. Sigues con tu versión.");
        self.aviso_pintar();
    }

    fn actualizar_avisar(&mut self) {
        if !self.actualizar.pedido && emergente::no_molestar() {
            return self.temporizador(T_ACTUALIZAR, LUEGO);
        }
        let y = &mut self.actualizar;
        if y.hwnd.is_none() {
            let estilo = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            y.hwnd = unsafe { CreateWindowExW(estilo, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).ok() };
            y.sobre = None;
        }
        self.aviso_pintar();
    }

    fn aviso_cerrar(&mut self) {
        if let Some(h) = self.actualizar.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }

    fn aviso_pintar(&mut self) {
        let (Some(h), Some(m)) = (self.actualizar.hwnd, emergente::pantalla_de(&self.monitores, "")) else { return };
        let (y, texto) = (&mut self.actualizar, &mut self.texto);
        let Some(f) = &y.ficha else { return };
        let (e, a) = (m.escala, m.area);
        let s = |v| esc(v, e);
        let p: Paleta = paleta(&self.cfg.estilo);
        let (w, aire) = (s(400), s(18));
        let ancho_util = w - 2 * aire;
        let tipo = |px: i32, negrita: bool, color: Color, alin: Alineacion, varias: bool| Tipo { familia: "Segoe UI", px: s(px), negrita, color, alfa: 255, alin, varias, sombra: false };
        let mut alto_de = |que: &str, px: i32| -> i32 {
            let fila = s(px * 4 / 3 + 2);
            que.lines().map(|l| ((texto.medir(l, &tipo(px, false, p.texto, Alineacion::Izquierda, false)) as f32 * 1.1 / ancho_util as f32).ceil() as i32).max(1) * fila).sum()
        };

        let titulo = tf("Desktyle {} ya está disponible", &[&para_ver(&f.version)]);
        let nota = match &y.estado {
            Estado::Bajando(n) => tf("Descargando… {} %", &[n]),
            Estado::Relevo => t("Instalando… Desktyle se cerrará y se volverá a abrir.").into(),
            Estado::Error(e) => t(e).to_string(),
            _ => tf("Tienes la {}. Se instala en segundos y conserva tu configuración.", &[&para_ver(YO)]),
        };
        let ofrece = y.estado == Estado::Hay;
        let alto_nota = alto_de(&nota, CUERPO);
        let y_nota = aire + s(28);
        let y_barra = y_nota + alto_nota + s(10);
        let y_botones = y_barra + s(4);
        let ocupado = matches!(y.estado, Estado::Bajando(_) | Estado::Relevo);
        let alto = if ocupado { y_barra + s(16) } else { y_botones + s(32) + aire };

        let Some(mut buf) = Bufer::nuevo(w, alto) else { return };
        let dc = buf.dc;
        let mut l = Lienzo::nuevo(w, alto, buf.px());
        let todo = Rect::new(0, 0, w, alto);
        l.caja(todo, 14. * e, p.fondo, 255);
        l.contorno(todo, 14. * e, e.max(1.), p.texto, 40);
        texto.dibujar(&mut l, &titulo, Rect::new(aire, aire - s(2), ancho_util, s(24)), &tipo(TITULO, true, p.texto, Alineacion::Izquierda, false));
        texto.dibujar(&mut l, &nota, Rect::new(aire, y_nota, ancho_util, alto_nota + s(4)), &tipo(CUERPO, false, p.tenue, Alineacion::Izquierda, true));
        y.botones.clear();
        if let Estado::Bajando(n) = y.estado {
            let r = Rect::new(aire, y_barra, ancho_util, s(5));
            l.caja(r, r.h as f32 / 2., p.control, 255);
            l.caja(Rect { w: (r.w * n / 100).max(r.h), ..r }, r.h as f32 / 2., p.acento, 255);
        } else if !ocupado {
            let que: &[(Que, &str)] = if ofrece {
                &[(Que::Actualizar, "Actualizar"), (Que::MasTarde, "Más tarde"), (Que::Cambios, "Ver cambios")]
            } else {
                &[(Que::Actualizar, "Reintentar"), (Que::MasTarde, "Cerrar")]
            };
            let mut x = aire;
            for (q, nombre) in que {
                let principal = *q == Que::Actualizar;
                let ancho = texto.medir(t(nombre), &tipo(CUERPO, principal, p.texto, Alineacion::Centro, false)) + s(30);
                let r = Rect::new(x, y_botones, ancho, s(32));
                if *q == Que::Cambios {
                    let color = p.acento.mezcla(p.texto, if y.sobre == Some(*q) { 0.45 } else { 0.15 });
                    let ancho = texto.medir(t(nombre), &tipo(CUERPO, false, color, Alineacion::Centro, false));
                    let r = Rect::new(w - aire - ancho, y_botones, ancho, s(32));
                    texto.dibujar(&mut l, t(nombre), r, &tipo(CUERPO, false, color, Alineacion::Centro, false));
                    l.caja(Rect::new(r.x, r.y + s(25), ancho, s(1).max(1)), 0., color, 200);
                    y.botones.push((*q, r));
                    continue;
                }
                let fondo = if principal { p.acento } else { p.control };
                let fondo = if y.sobre == Some(*q) { fondo.mezcla(p.texto, 0.12) } else { fondo };
                l.caja(r, 8. * e, fondo, 255);
                let color = if principal { fondo.contraste() } else { p.texto };
                texto.dibujar(&mut l, t(nombre), r, &tipo(CUERPO, principal, color, Alineacion::Centro, false));
                y.botones.push((*q, r));
                x += ancho + s(8);
            }
        }
        let punto = POINT { x: a.der() - w - s(16), y: a.aba() - alto - s(16) };
        y.marco = Rect::new(punto.x, punto.y, w, alto);
        unsafe {
            let mezcla = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = UpdateLayeredWindow(h, None, Some(&punto), Some(&SIZE { cx: w, cy: alto }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&mezcla), ULW_ALPHA);
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        }
    }

    fn aviso_raton(&mut self, x: i32, y: i32) {
        let sobre = self.actualizar.botones.iter().find(|b| b.1.contiene(x, y)).map(|b| b.0);
        if sobre != self.actualizar.sobre {
            self.actualizar.sobre = sobre;
            self.aviso_pintar();
        }
    }

    fn aviso_pulsado(&mut self, x: i32, y: i32) {
        match self.actualizar.botones.iter().find(|b| b.1.contiene(x, y)).map(|b| b.0) {
            Some(Que::Actualizar) => self.actualizar_bajar(),
            Some(Que::MasTarde) => {
                self.aviso_cerrar();
                self.cfg.actualizar.despues = hoy() + UN_DIA;
                self.guardar();
            }
            Some(Que::Cambios) => {
                if let (Some((pagina, _)), Some(f)) = (origen(), &self.actualizar.ficha) {
                    super::archivos::abrir_web(&pagina_de_cambios(&pagina, Some(&f.version)));
                }
            }
            None => {}
        }
    }

    fn actualizar_bajar(&mut self) {
        let programa = self.actualizar.ficha.as_ref().and_then(|f| f.archivo(PROGRAMA)).cloned();
        let (Some((pagina, _)), Some(a), false) = (origen(), programa, self.actualizar_ocupado()) else { return };
        self.actualizar.estado = Estado::Bajando(0);
        self.aviso_pintar();
        self.en_un_hilo(move |avisar| {
            let mut dicho = 0;
            let r = bajar_archivo(&pagina, &a, |n| {
                let v = (n * 100 / a.largo.max(1)) as i32;
                if v >= dicho + 4 {
                    dicho = v;
                    avisar(Noticia::Avance(v));
                }
            });
            avisar(Noticia::Bajado(r));
        });
    }
}

/// Runs without holding the app state, because the new copy asks this one to close.
pub fn noticias() {
    if con(|a| a.actualizar_noticias()) == Some(true) && !renovar::comprobar() {
        con(|a| a.actualizar_fallida());
    }
    ajustes::repintar();
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = punto(lp);
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            con(|a| a.aviso_raton(x, y));
            use windows::Win32::UI::Input::KeyboardAndMouse::*;
            let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
        }
        windows::Win32::UI::Controls::WM_MOUSELEAVE => {
            con(|a| a.aviso_raton(-1, -1));
        }
        WM_LBUTTONDOWN => {
            con(|a| a.aviso_pulsado(x, y));
            ajustes::repintar();
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
