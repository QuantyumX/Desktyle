//! Song and volume pop-ups.

use super::movimiento;
use super::musica::{Cancion, Pulsacion};
use super::texto::Texto;
use super::util::*;
use super::volumen::{self, Orden, Volumen};
use super::widgets::{self, Datos, Sobre};
use super::{ajustes, colocar, con, panel, App, M_VOLUMEN};
use crate::geometria::{en_hueco, esc, Rect};
use crate::lienzo::{pct, Imagen, Lienzo};
use crate::modelo::*;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: windows::core::PCWSTR = w!("ParcelaEmergente");
const FUNDIDO: f32 = 0.17;
const TRAS_RATON: Duration = Duration::from_millis(900);

#[derive(Default)]
struct Ventana {
    hwnd: Option<HWND>,
    marco: Rect,
    escala: f32,
    hasta: Option<Instant>,
    con_cancion: bool,
    con_volumen: bool,
    visto: f32,
    ultimo_cuadro: Option<Instant>,
    sobre: Option<Sobre>,
    arrastra: bool,
    cerrando: bool,
    /// If the mouse hasn't moved since it appeared, it doesn't count as hovering.
    raton: Option<(i32, i32)>,
}

#[derive(Default)]
pub struct Emergente {
    ventanas: [Ventana; 2],
    ultima: (String, String),
    empezado: bool,
    de_carpeta: bool,
    muestra: Option<Datos>,
    control: Option<Volumen>,
    nivel: (f32, bool),
    pub veces: (u32, u32),
}

impl Emergente {
    /// Where the panels on screen are.
    pub fn a_la_vista(&self) -> Vec<Rect> {
        self.ventanas.iter().filter(|v| v.hwnd.is_some() && v.marco.w > 0).map(|v| v.marco).collect()
    }
}

pub fn no_molestar() -> bool {
    let e = unsafe { SHQueryUserNotificationState() };
    e.is_ok_and(|e| [QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE].contains(&e) || [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN].contains(&e) && !delante_de_casa())
}

/// Windows also says "full screen" for our maximized settings window, and Start and Search cover the screen too.
fn delante_de_casa() -> bool {
    unsafe {
        let (f, mut pid) = (GetForegroundWindow(), 0);
        GetWindowThreadProcessId(f, Some(&mut pid));
        pid == std::process::id() || super::escritorio::clase(f) == "Windows.UI.Core.CoreWindow"
    }
}

pub fn en_juego() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|e| e == QUNS_RUNNING_D3D_FULL_SCREEN) && !delante_de_casa()
}

pub fn estilo(c: &Config) -> Estilo {
    let base = Estilo { titulo_visible: false, ..c.estilo.clone() };
    if c.emergente.como_parcelas {
        return Estilo { opacidad: base.opacidad.max(85), ..base };
    }
    let p = ajustes::paleta(&c.estilo);
    Estilo {
        fondo: p.fondo,
        degradado: false,
        borde_color: ColorBorde::Uno,
        opacidad: 97,
        redondeo: 14,
        borde: p.texto,
        borde_grosor: 1,
        borde_opacidad: 14,
        acento: p.acento,
        texto_color: p.texto,
        texto_sombra: false,
        ..base
    }
}

pub fn pantalla_de<'a>(m: &'a [Monitor], nombre: &str) -> Option<&'a Monitor> {
    m.iter().find(|m| m.nombre == nombre).or(m.iter().find(|m| m.principal)).or(m.first())
}

pub fn de_siempre(c: &crate::modelo::Emergente, a: Rect, w: i32, h: i32, escala: f32) -> Rect {
    let margen = esc(16, escala);
    let x = match c.lado {
        Alineacion::Izquierda => a.x + margen,
        Alineacion::Centro => a.x + (a.w - w) / 2,
        Alineacion::Derecha => a.der() - margen - w,
    };
    Rect::new(x, if c.abajo { a.aba() - margen - h } else { a.y + margen }, w, h)
}

pub fn fuerza_de_la_cruz(c: &crate::modelo::Emergente, encima: bool) -> u8 {
    match c.cruz {
        Cruz::Siempre => pct(c.cruz_fuerza),
        Cruz::AlPasar if encima => pct(c.cruz_fuerza.max(60)),
        _ => 0,
    }
}

pub fn muestra(txt: &mut Texto, cfg: &Config, k: f32, volumen: bool, d: &mut Datos) -> Imagen {
    let (e, c) = (estilo(cfg), &cfg.emergente);
    let z = widgets::Emergente::nuevo(!volumen, volumen, k, c);
    let mut img = Imagen { w: z.w, h: z.h, px: vec![0; (z.w * z.h) as usize] };
    let mut l = Lienzo::nuevo(z.w, z.h, &mut img.px);
    panel::marco(&mut l, Rect::new(0, 0, z.w, z.h), &e, k, false);
    widgets::emergente(&mut l, txt, &e, &z, k, d, Fuente::Aplicaciones, (0.6, false), None, fuerza_de_la_cruz(c, true));
    img
}

impl App {
    pub fn emergente_al_dia(&mut self) {
        let del_widget = |p: &Parcela| p.widget.as_ref().is_some_and(|w| w.clase == Clase::Musica);
        let quiere = self.cfg.emergente.volumen || self.barra_usa(crate::barra::Pieza::Musica) || self.cfg.puestas().any(del_widget);
        let e = &mut self.emergente;
        if quiere && e.control.is_none() {
            e.control = Some(Volumen::nuevo(self.hwnd, M_VOLUMEN));
        } else if !quiere {
            e.control = None;
        }
        if !self.cfg.emergente.musica {
            (e.empezado, e.ultima) = Default::default();
        }
    }

    pub fn emergente_cancion(&mut self, de_carpeta: bool) {
        if !self.cfg.emergente.musica {
            return;
        }
        let c = if de_carpeta { &self.datos.local } else { &self.datos.cancion };
        let primera = !de_carpeta && !std::mem::replace(&mut self.emergente.empezado, true);
        let Some(c) = c.as_ref().filter(|c| c.sonando && !c.titulo.is_empty()) else { return };
        let cual = (c.titulo.clone(), c.artista.clone());
        if cual == self.emergente.ultima {
            return;
        }
        self.emergente.ultima = cual;
        if !primera {
            self.emergente.de_carpeta = de_carpeta;
            self.emerger(true, false);
        }
    }

    pub fn emergente_volumen(&mut self, wp: WPARAM, lp: LPARAM) {
        let (nivel, silencio, lectura) = volumen::leer(wp, lp);
        let antes = std::mem::replace(&mut self.emergente.nivel, (nivel, silencio));
        if self.datos.nivel != (nivel, silencio) {
            self.datos.nivel = (nivel, silencio);
            self.pintar_widgets(&[Clase::Musica], false);
        }
        if !lectura && antes != (nivel, silencio) && self.cfg.emergente.volumen {
            self.emerger(false, true);
        }
    }

    pub fn emergente_prueba(&mut self) {
        self.emergente.de_carpeta = self.datos.es_carpeta(Fuente::Ambas);
        if self.emergente_suena().is_none() {
            self.emergente.muestra = Some(Datos::ejemplo());
        }
        self.emerger(true, true);
    }

    pub fn emergente_de_barra(&mut self) {
        self.emergente.de_carpeta = self.datos.es_carpeta(Fuente::Ambas);
        self.emerger(true, self.emergente.control.is_some());
    }

    /// Turning the wheel over the song.
    pub fn volumen_rueda(&mut self, sube: bool) {
        self.volumen_poner((self.emergente.nivel.0 + if sube { 0.02 } else { -0.02 }).clamp(0., 1.));
        if self.cfg.emergente.volumen {
            self.emerger(false, true);
        }
    }

    pub fn volumen_poner(&mut self, n: f32) {
        if self.emergente.control.is_some() {
            self.emergente.poner_volumen(n);
            self.volumen_visto();
        }
    }

    pub fn volumen_silencio(&mut self) {
        let e = &mut self.emergente;
        if let Some(c) = &e.control {
            e.nivel.1 = !e.nivel.1;
            c.mandar(Orden::Silencio(e.nivel.1));
            self.volumen_visto();
        }
    }

    fn volumen_visto(&mut self) {
        self.datos.nivel = self.emergente.nivel;
        self.pintar_widgets(&[Clase::Musica], false);
    }

    fn emergente_suena(&self) -> Option<&Cancion> {
        let c = if self.emergente.de_carpeta { &self.datos.local } else { &self.datos.cancion };
        c.as_ref().filter(|c| !c.titulo.is_empty())
    }

    fn emerger(&mut self, cancion: bool, volumen: bool) {
        if colocar::abierto() {
            return;
        }
        if no_molestar() {
            self.emergente.veces.1 += 1;
            return;
        }
        if self.cfg.emergente.sitios.is_some() {
            if cancion {
                self.emergente.ventanas[0].con_volumen = false;
                self.abrir_emergente(0, true, false);
            }
            if volumen {
                self.abrir_emergente(1, false, true);
            }
        } else {
            self.cerrar_emergente(1);
            self.abrir_emergente(0, cancion, volumen);
        }
    }

    fn abrir_emergente(&mut self, i: usize, cancion: bool, volumen: bool) {
        let v = &mut self.emergente.ventanas[i];
        if v.hwnd.is_none() {
            let estilo = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            v.hwnd = unsafe { CreateWindowExW(estilo, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).ok() };
            (v.visto, v.ultimo_cuadro) = (0., None);
            let r = cursor();
            v.raton = Some((r.x, r.y));
            self.emergente.veces.0 += 1;
        }
        let v = &mut self.emergente.ventanas[i];
        v.cerrando = false;
        v.con_cancion |= cancion;
        v.con_volumen |= volumen;
        let hasta = Instant::now() + Duration::from_millis(self.cfg.emergente.segundos as u64 * 1000);
        v.hasta = Some(v.hasta.map_or(hasta, |h| h.max(hasta)));
        self.emergente_cuadro(i);
    }

    fn emergente_cuadro(&mut self, i: usize) {
        let e = &mut self.emergente;
        let v = &mut e.ventanas[i];
        let Some(h) = v.hwnd else { return };
        let ahora = Instant::now();
        let c = &self.cfg.emergente;
        let suyo = c.sitios.as_ref().map(|s| if i == 0 { &s.cancion } else { &s.volumen });
        let Some(m) = pantalla_de(&self.monitores, suyo.map_or("", |s| &s.pantalla)) else { return };
        let raton = cursor();
        if v.raton.is_some_and(|r| r != (raton.x, raton.y)) {
            v.raton = None;
        }
        let encima = !v.cerrando && (v.arrastra || v.raton.is_none() && v.visto > 0. && v.marco.contiene(raton.x, raton.y));
        if encima {
            v.hasta = v.hasta.max(Some(ahora + TRAS_RATON));
        }
        let queda = v.hasta.is_some_and(|x| x > ahora);
        let paso = v.ultimo_cuadro.map_or(0.016, |t| (ahora - t).as_secs_f32().min(0.05)) / FUNDIDO;
        v.ultimo_cuadro = Some(ahora);
        let paso = if super::animar::activas() { paso } else { 1. };
        v.visto = (v.visto + if queda { paso } else { -paso }).clamp(0., 1.);
        if !queda && v.visto <= 0. {
            return self.cerrar_emergente(i);
        }

        v.escala = m.escala * c.tamano as f32 / 100.;
        let sitio = widgets::Emergente::nuevo(v.con_cancion, v.con_volumen, v.escala, c);
        let (w, alto) = (sitio.w, sitio.h);
        let quieto = match suyo {
            Some(s) => en_hueco(m.area, w, alto, (s.x, s.y)),
            None => de_siempre(c, m.area, w, alto, v.escala),
        };
        let desliz = ((1. - v.visto).powi(2) * esc(14, v.escala) as f32) as i32;
        let abajo = quieto.y + alto / 2 > m.area.y + m.area.h / 2;
        let (x, y) = (quieto.x, quieto.y + if abajo { desliz } else { -desliz });
        v.marco = Rect::new(x, y, w, alto);
        v.sobre = encima.then(|| sitio.en(raton.x - x, raton.y - y)).flatten();

        let Some(mut buf) = Bufer::nuevo(w, alto) else { return };
        let dc = buf.dc;
        let fuente = if e.de_carpeta && e.muestra.is_none() { Fuente::Carpeta } else { Fuente::Aplicaciones };
        let datos = e.muestra.as_mut().unwrap_or(&mut self.datos);
        let estilo = estilo(&self.cfg);
        let mut l = Lienzo::nuevo(w, alto, buf.px());
        movimiento::marco(&mut l, Rect::new(0, 0, w, alto), &estilo, v.escala, false);
        widgets::emergente(&mut l, &mut self.texto, &estilo, &sitio, v.escala, datos, fuente, e.nivel, v.sobre, fuerza_de_la_cruz(c, encima));
        let cinta = movimiento::borde(&mut buf, Rect::new(0, 0, w, alto), &estilo, v.escala, 100);
        unsafe {
            poner_capa(h, v.marco, (0, 0), dc, (v.visto * 255.) as u8);
            let quieto = queda && v.visto >= 1.;
            if quieto {
                super::reloj::quitar(h, 1);
                SetTimer(Some(h), 1, 200, None);
            } else {
                let _ = KillTimer(Some(h), 1);
                super::reloj::poner(h, 1);
            }
        }
        movimiento::seguir(h, cinta, buf, v.marco, (v.visto * 255.) as u8);
        let nombre = self.emergente.ventanas[i].sobre.and_then(Sobre::nombre);
        self.letrero_sobre(h, nombre);
    }

    fn cerrar_emergente(&mut self, i: usize) {
        let e = &mut self.emergente;
        let v = std::mem::take(&mut e.ventanas[i]);
        if e.ventanas.iter().all(|v| v.hwnd.is_none()) {
            e.muestra = None;
        }
        if let Some(h) = v.hwnd {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }

    pub fn cerrar_emergentes(&mut self) {
        (0..2).for_each(|i| self.cerrar_emergente(i));
    }

    fn emergente_nivel(&mut self, i: usize, x: i32) {
        let e = &mut self.emergente;
        let v = &e.ventanas[i];
        let b = widgets::Emergente::nuevo(v.con_cancion, v.con_volumen, v.escala, &self.cfg.emergente).barra;
        let n = ((x - b.x) as f32 / b.w.max(1) as f32).clamp(0., 1.);
        e.poner_volumen(n);
    }

    fn emergente_pulsado(&mut self, i: usize, x: i32, y: i32) {
        let e = &mut self.emergente;
        let v = &mut e.ventanas[i];
        match widgets::Emergente::nuevo(v.con_cancion, v.con_volumen, v.escala, &self.cfg.emergente).en(x, y) {
            Some(Sobre::Boton(p)) => self.emergente_musica(p),
            Some(Sobre::Altavoz) => {
                e.nivel.1 = !e.nivel.1;
                e.control.iter().for_each(|c| c.mandar(Orden::Silencio(e.nivel.1)));
            }
            Some(Sobre::Barra) => {
                v.arrastra = true;
                unsafe { SetCapture(v.hwnd.unwrap_or_default()) };
                self.emergente_nivel(i, x);
            }
            Some(Sobre::Cerrar) | None => {
                (v.hasta, v.cerrando) = (None, true);
            }
        }
        self.emergente_cuadro(i);
    }

    fn emergente_musica(&mut self, p: Pulsacion) {
        if self.emergente.muestra.is_some() {
            return;
        }
        if self.emergente.de_carpeta {
            self.local.iter().for_each(|l| l.pulsar(p));
        } else {
            self.musica.iter().for_each(|m| m.pulsar(p));
        }
    }
}

impl Emergente {
    fn rueda(&mut self, sube: bool) {
        self.poner_volumen((self.nivel.0 + if sube { 0.02 } else { -0.02 }).clamp(0., 1.));
    }

    fn poner_volumen(&mut self, n: f32) {
        if self.nivel.1 {
            self.control.iter().for_each(|c| c.mandar(Orden::Silencio(false)));
        }
        self.nivel = (n, false);
        self.control.iter().for_each(|c| c.mandar(Orden::Nivel(n)));
    }
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    let con_esta = |f: &dyn Fn(&mut App, usize)| {
        con(|a| {
            if let Some(i) = a.emergente.ventanas.iter().position(|v| v.hwnd == Some(h)) {
                f(a, i);
            }
        });
    };
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER => {
            super::reloj::visto(h, 1);
            con_esta(&|a, i| a.emergente_cuadro(i));
        }
        WM_LBUTTONDOWN => {
            con_esta(&|a, i| a.emergente_pulsado(i, x, y));
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => con_esta(&|a, i| a.emergente.ventanas[i].arrastra = false),
        WM_MOUSEMOVE => con_esta(&|a, i| {
            if a.emergente.ventanas[i].arrastra {
                a.emergente_nivel(i, x);
            }
            a.emergente_cuadro(i);
        }),
        WM_MOUSEWHEEL => con_esta(&|a, i| {
            if a.emergente.ventanas[i].con_volumen {
                a.emergente.rueda((wp.0 >> 16) as i16 > 0);
                a.emergente_cuadro(i);
            }
        }),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
