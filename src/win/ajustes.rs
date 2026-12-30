//! Settings window. Changes apply instantly.

use super::fondos::Fondos;
use super::iconos::Iconos;
use super::ui::{Entrada, Memoria, Paleta, Ui, COLUMNA, CONTROL, CUERPO, DETALLE};
use super::texto::Tipo;
use super::util::*;
use super::widgets::{self, Datos, EstadoCorreo};
use super::menu::item;
use super::{archivos, con, editar, editor, escritorio, iconos, menu, modo, panel, App};
use crate::actualizar::{pagina_de_cambios, PAGINA};
use crate::lienzo::premul;
use crate::transicion::{self, Mezcla, Paso};
use crate::ayuda::{self, Escena};
use crate::color::Color;
use crate::comentarios::{Comentario, Estado as Envio};
use crate::correo::Fallo;
use crate::cursores::Cual;
use crate::explicado;
use crate::geometria::{esc, Rect};
use crate::lienzo::{Imagen, Lienzo};
use crate::modelo::*;
use super::paquetes::Preset;
use crate::paquete::Partes;
use crate::sonido::{self, Cuadro};
use crate::idioma::{self, t, tf};
use crate::{atajos, reglas, temas};
use std::cell::Cell;
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: windows::core::PCWSTR = w!("ParcelaAjustes");
const LATERAL: i32 = 216;
const FRANJA: i32 = 40;
const BOTON: i32 = 46;
const PAGINA_MAX: i32 = 960;

#[derive(Clone, Copy, PartialEq)]
enum Seccion {
    Modulos,
    Parcelas,
    Widgets,
    Apariencia,
    Comportamiento,
    Escenas,
    Copias,
    Fondos,
    Emergentes,
    Tareas,
    Barra,
    Inicio,
    Dock,
    Cursores,
    Ventanas,
    Iconos,
    Sonidos,
    Paquetes,
    Publicar,
    Ayuda,
    Configuracion,
    Comentarios,
}

type Modulo = (Seccion, &'static str, Escena);

const MODULOS: [Modulo; 12] = [
    (Seccion::Parcelas, "Contenedores", Escena::Parcelas),
    (Seccion::Widgets, "Widgets", Escena::Widgets),
    (Seccion::Fondos, "Fondos", Escena::Fondos),
    (Seccion::Iconos, "Iconos", Escena::Iconos),
    (Seccion::Tareas, "Barra de Windows 10", Escena::Tareas),
    (Seccion::Barra, "Barra de tareas", Escena::Barra),
    (Seccion::Inicio, "Menú de inicio", Escena::Inicio),
    (Seccion::Dock, "Dock", Escena::Dock),
    (Seccion::Emergentes, "Emergentes", Escena::Emergentes),
    (Seccion::Ventanas, "Ventanas", Escena::Efectos),
    (Seccion::Cursores, "Cursores", Escena::Cursores),
    (Seccion::Sonidos, "Sonidos", Escena::Sonidos),
];

const GENERALES: [(Seccion, &str); 6] = [
    (Seccion::Apariencia, "Aspecto general"),
    (Seccion::Comportamiento, "Comportamiento"),
    (Seccion::Escenas, "Escenas"),
    (Seccion::Paquetes, "Presets"),
    (Seccion::Copias, "Copias"),
    (Seccion::Publicar, "Publicar"),
];

fn es_modulo(s: Seccion) -> bool {
    MODULOS.iter().any(|m| m.0 == s)
}

fn encendido(c: &Config, s: Seccion) -> bool {
    match s {
        Seccion::Parcelas => c.modulos.contenedores,
        Seccion::Widgets => c.modulos.widgets && c.parcelas.iter().any(|p| p.widget.is_some()),
        Seccion::Fondos => c.fondo.activo,
        Seccion::Iconos => c.iconos.activo,
        Seccion::Tareas => c.tareas.activo,
        Seccion::Barra => c.barra.activa || c.barra.boton.activo,
        Seccion::Inicio => c.inicio.activo,
        Seccion::Dock => c.dock.activo,
        Seccion::Emergentes => c.emergente.musica || c.emergente.volumen || c.emergente.avisos.algo(),
        Seccion::Ventanas => c.efectos().algo(),
        Seccion::Cursores => c.cursores.algo(),
        Seccion::Sonidos => c.sonidos.activo,
        _ => true,
    }
}

fn encender(c: &mut Config, s: Seccion, si: bool) -> bool {
    match s {
        Seccion::Parcelas => {
            c.modulos.contenedores = si;
            return si && !c.parcelas.iter().any(|p| p.widget.is_none());
        }
        Seccion::Widgets => {
            c.modulos.widgets = si;
            return si && !c.parcelas.iter().any(|p| p.widget.is_some());
        }
        Seccion::Fondos => {
            c.fondo.activo = si;
            return si && c.fondo.archivo.is_empty();
        }
        Seccion::Iconos => {
            c.iconos.activo = si;
            return si;
        }
        Seccion::Tareas => c.tareas.activo = si,
        Seccion::Barra => {
            c.barra.activa = si;
            c.barra.boton.activo &= si;
        }
        Seccion::Inicio => c.usar_inicio(si),
        Seccion::Dock => c.dock.activo = si,
        Seccion::Emergentes => {
            (c.emergente.musica, c.emergente.volumen) = (si, si);
            if !si {
                c.emergente.avisos.apagar();
            }
        }
        Seccion::Ventanas => {
            c.modulos.ventanas = si;
            return si && !c.ventanas.algo();
        }
        Seccion::Cursores => c.cursores.usar(si),
        Seccion::Sonidos => c.sonidos.activo = si,
        _ => {}
    }
    false
}

pub struct Ajustes {
    hwnd: HWND,
    seccion: Seccion,
    /// Card order is only updated on entering the page, so cards don't jump under the mouse.
    orden: Vec<Seccion>,
    elegida: Option<u32>,
    memoria: Memoria,
    desplazado: i32,
    alto: i32,
    copias: Vec<String>,
    presets: Option<Vec<Preset>>,
    partes: Partes,
    nombrar: Option<String>,
    con_fondos: bool,
    publicar: Option<super::publicar::Situacion>,
    anadiendo: bool,
    ejemplo: Datos,
    inicio: Instant,
    vivas: Vec<Viva>,
    ultimo: Option<Bufer>,
    visto: Option<Visto>,
    cambia: Option<Cambia>,
    rueda: Option<(f32, f32, Instant)>,
}

#[derive(Clone, Copy, PartialEq)]
struct Visto {
    oscuro: bool,
    seccion: Seccion,
    acento: Color,
    idioma: Idioma,
    elegida: Option<u32>,
    anadiendo: bool,
    alto: i32,
    desplazado: i32,
    lados: (i32, i32),
}

struct Cambia {
    vieja: Bufer,
    nueva: Option<Bufer>,
    sale: Bufer,
    como: Como,
    paso: Paso,
}

enum Como {
    Circulo(i32, i32),
    Pagina(i32, i32),
    Fundido,
    Hoja(Rect, i32),
    Mover(Vec<(Rect, Rect)>),
    Desplegar { pulsada: i32, fila: Option<i32>, alto: i32 },
}

impl Cambia {
    fn nueva(h: HWND, w: i32, alto: i32, como: Como) -> Option<Cambia> {
        let (vieja, sale) = (Bufer::nuevo(w, alto)?, Bufer::nuevo(w, alto)?);
        unsafe {
            let dc = GetDC(Some(h));
            let ok = BitBlt(vieja.dc, 0, 0, w, alto, Some(dc), 0, 0, SRCCOPY);
            ReleaseDC(Some(h), dc);
            ok.ok()?;
        }
        Some(Cambia { vieja, nueva: None, sale, como, paso: Paso::default() })
    }

    fn mezclar(&mut self, zona: Rect, fondo: Color) -> bool {
        let dura = match self.como {
            Como::Circulo(..) => transicion::CIRCULO,
            Como::Hoja(..) | Como::Mover(_) => transicion::LARGO,
            _ => transicion::NORMAL,
        };
        let t = self.paso.avanza() / dura;
        let Some(nueva) = self.nueva.as_mut().filter(|n| t < 1. && (self.vieja.w, self.vieja.h) == (n.w, n.h)) else { return false };
        let w = nueva.w as usize;
        let (vieja, nueva) = (self.vieja.px(), nueva.px());
        vieja.iter_mut().for_each(|p| *p |= 0xFF000000);
        let fondo = premul(fondo, 255);
        if let Como::Desplegar { pulsada, fila, alto } = &mut self.como {
            if fila.is_none() {
                let sin_barra = Rect { w: zona.w - 16, ..zona };
                match transicion::donde_se_abre(vieja, nueva, w, sin_barra, *pulsada, *alto) {
                    Some(y) => *fila = Some(y),
                    None => self.como = Como::Fundido,
                }
            }
        }
        let sale = self.sale.px();
        if let Como::Circulo(x, y) = self.como {
            sale.copy_from_slice(nueva);
            transicion::circulo(vieja, sale, w, (x, y), t);
            return true;
        }
        let mut m = Mezcla { vieja, nueva, sale, w, fondo };
        match &self.como {
            Como::Pagina(x, y) => m.pagina(zona, (*x, *y), t),
            Como::Hoja(r, hacia) => m.hoja(*r, (*hacia, 0), zona.x / 16, t),
            Como::Mover(v) => m.mover(zona, v, t),
            Como::Desplegar { fila: Some(y), alto, .. } => m.desplegar(zona, *y, *alto, t),
            _ => m.fundir(t),
        }
        true
    }
}

struct Viva {
    tarjeta: Rect,
    dibujo: Rect,
    muestra: Muestra,
}

const CUADRO_MS: u32 = 50;
const T_CUADRO: usize = 2;

fn seccion_de(a: &App, id: u32) -> Seccion {
    if a.cfg.parcela(id).is_some_and(|p| p.widget.is_some()) { Seccion::Widgets } else { Seccion::Parcelas }
}

type CampoColor = fn(&mut Estilo) -> &mut Color;

enum Accion {
    Dibujar,
    CarpetaViva,
    NuevoWidget(Clase),
    ColorOnda(u32, bool, Rect),
    CarpetaMusica,
    CorreoCuenta(Rect),
    CorreoServidor(Rect),
    CorreoClave(Rect),
    CorreoPagina,
    CorreoOlvidar,
    Alinear,
    ProbarEmergente,
    PermisoDeAvisos,
    ColocarEmergentes,
    BuscarVersion,
    VerCambios,
    EscribirComentario(Rect),
    EnviarComentario,
    PaginaDeDescargas(Rect),
    Publicar(fn(HWND)),
    AbrirInicio,
    MenuALaIzquierda,
    AjustesDeLaBarra,
    TraerFijados,
    ProbarEfecto(Efecto),
    Excepto(Rect),
    PackDeIconos,
    IconoDeInicio,
    CursoresDeCarpeta,
    CursorPropio(&'static str),
    JuegoDeSonidos(&'static str),
    Sonido(&'static str),
    GuardarPreset(Partes, Option<String>),
    PonerPreset(String),
    MenuPreset(String, Partes),
    NombrarPreset(String, String, Rect),
    Importar,
    ColorSuelto(u8, Rect),
    ElegirFondo,
    Bloqueo(super::bloqueo::Pide),
    CarpetaDeFondos,
    ElegirCarpeta(u32),
    Eliminar(u32),
    Nombre(u32, Rect),
    Regla(u32, Rect),
    Extension(u32, Rect),
    CodigoColor(Option<u32>, CampoColor, Rect),
    Fuente(Option<u32>),
    EscenaDe(u32),
    EscenaNueva(Rect),
    EscenaNombre(String, Rect),
    Atajo(usize, Rect),
    Copiar,
    Restaurar(String),
    AbrirArchivo,
    AlAzar(Option<u32>),
    DelFondo(Option<u32>),
}

fn estilo_mut(c: &mut Config, de: Option<u32>) -> Option<&mut Estilo> {
    let Some(id) = de else { return Some(&mut c.estilo) };
    let general = c.estilo.clone();
    let p = c.parcela_mut(id)?;
    if p.estilo.is_none() {
        p.estilo = Some(p.estilo(&general).into_owned());
    }
    p.estilo.as_mut()
}

fn estilo_de(c: &Config, de: Option<u32>) -> Option<Estilo> {
    match de {
        None => Some(c.estilo.clone()),
        Some(id) => Some(c.parcela(id)?.estilo(&c.estilo).into_owned()),
    }
}

pub fn abrir(id: Option<u32>) {
    super::medir_iconos();
    let ya = con(|a| {
        let s = id.map(|id| seccion_de(a, id));
        let aj = a.ajustes.as_mut()?;
        if let Some(s) = s {
            (aj.elegida, aj.seccion, aj.desplazado) = (id, s, 0);
        }
        Some(aj.hwnd)
    })
    .flatten();
    let hwnd = match ya {
        Some(h) => h,
        None => unsafe {
            let Some(m) = con(|a| a.monitores[0].clone()) else { return };
            let s = |v| esc(v, m.escala);
            let (an, al) = (s(960).min(m.area.w), s(740).min(m.area.h));
            let Ok(h) = CreateWindowExW(
                Default::default(),
                CLASE,
                &ancho(t("Desktyle · Personalizar")),
                WS_OVERLAPPEDWINDOW,
                m.area.x + (m.area.w - an) / 2,
                m.area.y + (m.area.h - al) / 2,
                an,
                al,
                None,
                None,
                None,
                None,
            ) else {
                return;
            };
            modo::barra(h);
            con(|a| {
                if a.familias.is_empty() {
                    let hay = super::texto::familias();
                    a.familias = FUENTES.iter().filter(|f| hay.contains(**f)).map(|f| f.to_string()).collect();
                }
                let copias = a.copias();
                a.ajustes = Some(Ajustes {
                    hwnd: h,
                    seccion: id.map_or(Seccion::Modulos, |id| seccion_de(a, id)),
                    orden: vec![],
                    elegida: id.or(a.cfg.parcelas.iter().find(|p| !p.suelta()).map(|p| p.id)),
                    memoria: Memoria::default(),
                    desplazado: 0,
                    alto: 0,
                    copias,
                    presets: None,
                    partes: Partes::default(),
                    nombrar: None,
                    con_fondos: super::fondos::instalado(),
                    publicar: super::publicar::situacion(),
                    anadiendo: false,
                    ejemplo: Datos::ejemplo(),
                    inicio: Instant::now(),
                    vivas: vec![],
                    ultimo: None,
                    visto: None,
                    cambia: None,
                    rueda: None,
                });
            });
            h
        },
    };
    con(|a| a.icono_al_dia());
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);
    }
    con(|a| a.poner_altura(super::Altura::Fondo));
    repintar();
}

const FUENTES: &[&str] = &[
    "Segoe UI", "Segoe UI Variable Text", "Segoe UI Light", "Segoe Print", "Segoe Script", "Aptos", "Arial", "Bahnschrift", "Calibri", "Cambria",
    "Candara", "Cascadia Code", "Century Gothic", "Comic Sans MS", "Consolas", "Constantia", "Corbel", "Franklin Gothic Medium", "Gabriola",
    "Garamond", "Georgia", "Impact", "Ink Free", "Lucida Console", "Lucida Handwriting", "Palatino Linotype", "Rockwell", "Sitka Text", "Tahoma",
    "Times New Roman", "Trebuchet MS", "Verdana",
];

pub fn cambiar_modo(a: &App) {
    if let Some(j) = &a.ajustes {
        modo::barra(j.hwnd);
        unsafe {
            let _ = SetWindowTextW(j.hwnd, &ancho(t("Desktyle · Personalizar")));
        }
    }
}

pub fn repintar() {
    if let Some(Some(h)) = con(|a| a.ajustes.as_ref().map(|j| j.hwnd)) {
        unsafe {
            let _ = InvalidateRect(Some(h), None, false);
        }
    }
}

pub fn abrir_tareas() {
    abrir_en(Seccion::Tareas);
}

pub fn abrir_barra() {
    abrir_en(Seccion::Barra);
}

pub fn abrir_inicio() {
    abrir_en(Seccion::Inicio);
}

pub fn abrir_dock() {
    abrir_en(Seccion::Dock);
}

fn abrir_en(s: Seccion) {
    abrir(None);
    con(|a| {
        if let Some(j) = &mut a.ajustes {
            (j.seccion, j.desplazado) = (s, 0);
        }
    });
    repintar();
}

pub fn seleccionar(id: u32) {
    con(|a| {
        let s = seccion_de(a, id);
        if let Some(j) = &mut a.ajustes {
            (j.elegida, j.seccion, j.desplazado) = (Some(id), s, 0);
        }
    });
    repintar();
}

impl Ajustes {
    pub fn ventana(&self) -> HWND {
        self.hwnd
    }
}

pub fn paleta(e: &Estilo) -> Paleta {
    let (h, s, v) = e.acento.hsv();
    if !modo::oscuro() {
        return Paleta {
            fondo: Color(246, 247, 250),
            lateral: Color(234, 236, 242),
            tarjeta: Color(255, 255, 255),
            control: Color(222, 226, 235),
            texto: Color(28, 31, 40),
            tenue: Color(88, 94, 110),
            acento: Color::de_hsv(h, if s < 0.1 { s } else { s.max(0.55) }, v.min(0.8)),
        };
    }
    Paleta {
        fondo: Color(24, 26, 33),
        lateral: Color(17, 18, 24),
        tarjeta: Color(32, 35, 44),
        control: Color(45, 49, 61),
        texto: Color(234, 236, 243),
        tenue: Color(160, 166, 182),
        acento: Color::de_hsv(h, s.min(0.8), v.max(0.75)),
    }
}

fn cuadro(h: HWND, e: Entrada, dc: Option<HDC>) {
    let mut acciones = Vec::new();
    let mut r = RECT::default();
    let escala = unsafe {
        let _ = GetClientRect(h, &mut r);
        GetDpiForWindow(h).max(96) as f32 / 96.
    };
    if r.right <= 0 || r.bottom <= 0 {
        return;
    }
    let buf = con(|a| {
        let mut buf = Bufer::nuevo(r.right, r.bottom)?;
        a.texto.guardar();
        let mut j = a.ajustes.take()?;
        let antes = a.cfg.clone();
        let mut animada = false;
        j.memoria.nombre = None;
        j.memoria.sigue = false;
        let (piezas, hoja) = (std::mem::take(&mut j.memoria.piezas), j.memoria.hoja.take());
        if e.pulsa {
            j.memoria.pulsada = None;
        }
        if let Some((va, meta, antes)) = j.rueda.filter(|r| r.0.round() as i32 == j.desplazado) {
            let ahora = Instant::now();
            let dt = (ahora - antes).as_secs_f32().min(1. / 30.);
            let va = va + (meta - va) * (1. - (-dt / 0.045).exp());
            let va = if (meta - va).abs() < 0.6 { meta } else { va };
            j.desplazado = va.round() as i32;
            j.rueda = (va != meta).then_some((va, meta, ahora));
        } else {
            j.rueda = None;
        }
        let dibujada;
        {
            let ventana = Rect::new(0, 0, r.right, r.bottom);
            let p = paleta(&a.cfg.estilo);
            let situacion = if j.seccion == Seccion::Configuracion { super::actualizar::situacion(a) } else { Default::default() };
            let mut ui = Ui {
                l: Lienzo::nuevo(r.right, r.bottom, buf.px()),
                t: &mut a.texto,
                m: &mut j.memoria,
                e,
                s: escala,
                p,
                x: 0,
                w: 0,
                y: 0,
                sal: 0,
                ventana,
                portada: true,
            };
            let alto = (r.bottom as f32 / escala) as i32;
            let ancho = (r.right as f32 / escala) as i32;
            ui.l.caja(ventana, 0., p.fondo, 255);
            let hay = |s| (j.con_fondos || s != Seccion::Fondos) && (j.publicar.is_some() || s != Seccion::Publicar);
            lateral(&mut ui, &mut j.seccion, &mut j.desplazado, &hay, alto);

            botones_de_ventana(&mut ui, h, ancho);
            let en_modulo = es_modulo(j.seccion);
            let cima = if en_modulo { FRANJA + 40 } else { FRANJA };
            let mut volver = false;
            if en_modulo {
                let hay = ancho - LATERAL - 56;
                let x = LATERAL + 28 + (hay - hay.clamp(260, PAGINA_MAX)).max(0) / 2;
                let w = ui.ancho_texto(t("‹  Todos los módulos"), CUERPO) + 28;
                ui.sal = 990;
                volver = ui.boton_en(x, FRANJA - 2, w, "‹  Todos los módulos", false);
            }
            let zona = ui.r(LATERAL, cima, ancho - LATERAL, alto - cima);
            ui.l.recorte = zona;
            ui.ventana = zona;
            let hay = ancho - LATERAL - 56;
            ui.w = hay.clamp(260, PAGINA_MAX);
            ui.x = LATERAL + 28 + (hay - ui.w).max(0) / 2;
            ui.y = cima - 8 - j.desplazado;
            ui.sal = j.seccion as u64 + 1;
            if j.seccion != Seccion::Modulos {
                j.orden.clear();
            }
            if j.seccion != Seccion::Paquetes {
                j.presets = None;
            }
            dibujada = j.seccion;
            if j.visto.is_some_and(|v| v.seccion != dibujada) {
                ui.m.quieta();
            }
            match j.seccion {
                Seccion::Modulos => {
                    let (s, viva) = modulos(&mut ui, &mut a.cfg, &mut j.orden, j.con_fondos, j.inicio.elapsed().as_secs_f32());
                    animada = viva;
                    if let Some(s) = s {
                        (j.seccion, j.desplazado, j.anadiendo) = (s, 0, false);
                    }
                }
                Seccion::Parcelas => {
                    let datos = Previas { reales: &mut a.datos, ejemplo: &mut j.ejemplo, t: 0. };
                    parcelas(&mut ui, &mut a.cfg, &mut j.elegida, datos, &mut acciones)
                }
                Seccion::Widgets => {
                    j.ejemplo.ahora = super::ahora().0;
                    let datos = Previas { reales: &mut a.datos, ejemplo: &mut j.ejemplo, t: j.inicio.elapsed().as_secs_f32() };
                    animada = pagina_widgets(&mut ui, &mut a.cfg, &mut j.elegida, &mut j.anadiendo, datos, &mut acciones);
                }
                Seccion::Apariencia => apariencia(&mut ui, &mut a.cfg, &mut acciones),
                Seccion::Comportamiento => comportamiento(&mut ui, &mut a.cfg, &a.atajos_ok, &mut acciones),
                Seccion::Fondos => {
                    if a.fondos.biblioteca.is_none() {
                        a.fondos.buscar(&a.cfg.general.carpetas_de_fondos);
                    }
                    pagina_fondos(&mut ui, &mut a.cfg, &mut a.fondos, &mut a.iconos, a.hwnd, &mut acciones)
                }
                Seccion::Emergentes => emergentes(&mut ui, &mut a.cfg, &mut j.ejemplo, &mut acciones),
                Seccion::Tareas => {
                    let si = a.cfg.general.animaciones;
                    tareas(&mut ui, &mut a.cfg, si, a.tareas.fallo, &mut acciones)
                },
                Seccion::Barra => {
                    barra(&mut ui, &mut a.cfg, &mut j.ejemplo, &mut acciones);
                }
                Seccion::Ventanas => ventanas(&mut ui, &mut a.cfg.modulos.ventanas, &mut a.cfg.ventanas, &mut acciones),
                Seccion::Dock => dock(&mut ui, &mut a.cfg, &mut acciones),
                Seccion::Cursores => animada = cursores(&mut ui, &mut a.cfg.cursores, j.inicio.elapsed().as_secs_f32(), &mut acciones),
                Seccion::Inicio => menu_de_inicio(&mut ui, &mut a.cfg, a.atajos_ok[3], &mut acciones),
                Seccion::Ayuda => {
                    j.ejemplo.ahora = super::ahora().0;
                    let datos = Previas { reales: &mut a.datos, ejemplo: &mut j.ejemplo, t: j.inicio.elapsed().as_secs_f32() };
                    if let Some(s) = pagina_ayuda(&mut ui, &a.cfg.estilo, datos, j.con_fondos, &mut j.vivas) {
                        (j.seccion, j.desplazado, j.anadiendo) = (s, 0, false);
                    }
                    animada = true;
                }
                Seccion::Configuracion => configuracion(&mut ui, &mut a.cfg, situacion, &mut acciones),
                Seccion::Comentarios => comentarios(&mut ui, &a.comentario, &mut acciones),
                Seccion::Publicar => {
                    if let Some(s) = &j.publicar {
                        publicar(&mut ui, s, &mut acciones)
                    }
                }
                Seccion::Escenas => escenas(&mut ui, &mut a.cfg, &mut acciones),
                Seccion::Iconos => iconos_propios(&mut ui, &mut a.cfg.iconos, a.iconos.del_pack(), &mut acciones),
                Seccion::Sonidos => sonidos(&mut ui, &mut a.cfg.sonidos, &mut acciones),
                Seccion::Paquetes => {
                    let lista = j.presets.get_or_insert_with(|| super::paquetes::lista(&a.dir));
                    presets(&mut ui, lista, &a.cfg, &mut j.partes, &mut j.nombrar, &mut acciones)
                }
                Seccion::Copias => copias(&mut ui, &j.copias, &mut acciones),
            }
            if j.seccion != Seccion::Comentarios && a.comentario.estado == Envio::Enviado {
                a.comentario.estado = Envio::Nada;
            }
            if volver {
                (j.seccion, j.desplazado, j.anadiendo, animada) = (Seccion::Modulos, 0, false, true);
            }
            j.alto = ui.y + j.desplazado + 20;
            let max = (j.alto - alto).max(0);
            if max > 0 {
                let via = alto - cima;
                let largo = (via * via / (j.alto - cima)).max(30);
                let y = cima + (via - largo) * j.desplazado.min(max) / max;
                let b = ui.r(ancho - 8, y, 4, largo);
                ui.l.caja(b, 2. * escala, p.tenue, 110);
            }
        }
        if e.suelta {
            j.memoria.activo = None;
        }
        j.ultimo = None;
        let zona = Rect::new(esc(LATERAL, escala), 0, r.right - esc(LATERAL, escala), r.bottom);
        let ahora = Visto {
            oscuro: modo::oscuro(),
            seccion: dibujada,
            acento: a.cfg.estilo.acento,
            idioma: a.cfg.general.idioma,
            elegida: j.elegida,
            anadiendo: j.anadiendo,
            alto: esc(j.alto, escala),
            desplazado: j.desplazado,
            lados: (r.right, r.bottom),
        };
        let antes_de = j.visto.replace(ahora).filter(|v| v.lados == ahora.lados && super::animar::activas());
        if let Some(como) = antes_de.and_then(|v| que_cambia(&v, &ahora, h, escala, (&piezas, hoja), &j.memoria, e.abajo)) {
            j.cambia = Cambia::nueva(h, r.right, r.bottom, como);
        }
        let fondo = paleta(&a.cfg.estilo).fondo;
        let mut buf = Some(buf);
        if let Some(c) = &mut j.cambia {
            c.nueva = buf.take();
            if !c.mezclar(zona, fondo) {
                buf = j.cambia.take().and_then(|c| c.nueva);
            }
        }
        if matches!(j.seccion, Seccion::Widgets | Seccion::Ayuda) || matches!(j.seccion, Seccion::Modulos | Seccion::Cursores) && animada {
            unsafe { SetTimer(Some(h), 1, if animada { CUADRO_MS } else { 1000 }, None) };
        }
        if j.cambia.is_some() || j.memoria.sigue || j.rueda.is_some() {
            super::reloj::poner(h, T_CUADRO);
        } else {
            super::reloj::quitar(h, T_CUADRO);
        }
        if let Some(b) = buf.as_ref().or(j.cambia.as_ref().map(|c| &c.sale)) {
            ensenar(h, b, dc);
        }
        let nombre = j.memoria.nombre;
        a.ajustes = Some(j);
        a.cambio(antes);
        a.letrero_sobre(h, nombre);
        buf
    })
    .flatten();
    if let Some(b) = buf {
        con(|a| {
            if let Some(j) = a.ajustes.as_mut().filter(|j| j.seccion == Seccion::Ayuda && j.cambia.is_none()) {
                j.ultimo = Some(b);
            }
        });
    }
    for x in acciones {
        ejecutar(h, x);
    }
}

fn que_cambia(v: &Visto, n: &Visto, h: HWND, escala: f32, (piezas, hoja): (&[(u64, Rect)], Option<(Rect, i32)>), m: &Memoria, abajo: bool) -> Option<Como> {
    if v == n && hoja == m.hoja && piezas == m.piezas {
        return None;
    }
    let paso = esc(24, escala);
    if v.oscuro != n.oscuro {
        let mut c = cursor();
        let _ = unsafe { ScreenToClient(h, &mut c) };
        let dentro = (0..n.lados.0).contains(&c.x) && (0..n.lados.1).contains(&c.y);
        return Some(if dentro { Como::Circulo(c.x, c.y) } else { Como::Circulo(n.lados.0 / 2, n.lados.1 / 2) });
    }
    if v.seccion != n.seccion {
        return Some(if es_modulo(n.seccion) { Como::Pagina(paso, 0) } else if es_modulo(v.seccion) { Como::Pagina(-paso, 0) } else { Como::Pagina(0, paso) });
    }
    if v.desplazado != n.desplazado {
        return None;
    }
    if let (Some(a), Some(b)) = (hoja, m.hoja) {
        if a.0 == b.0 && a.1 != b.1 {
            return Some(Como::Hoja(a.0, (b.1 - a.1).signum()));
        }
    }
    let van: Vec<(Rect, Rect)> = piezas.iter().filter_map(|(id, de)| Some((*de, m.piezas.iter().find(|p| p.0 == *id)?.1))).collect();
    if van.iter().any(|(de, a)| de != a) {
        return Some(Como::Mover(van));
    }
    if v.acento != n.acento {
        return (!abajo).then_some(Como::Fundido);
    }
    if v.idioma != n.idioma {
        return Some(Como::Fundido);
    }
    if (v.elegida, v.anadiendo) != (n.elegida, n.anadiendo) {
        return Some(Como::Pagina(0, 0));
    }
    let pulsada = m.pulsada.filter(|_| v.alto != n.alto && !abajo)?;
    Some(Como::Desplegar { pulsada, fila: None, alto: n.alto - v.alto })
}

fn ensenar(h: HWND, b: &Bufer, dc: Option<HDC>) {
    unsafe {
        let suyo = dc.unwrap_or_else(|| GetDC(Some(h)));
        let _ = BitBlt(suyo, 0, 0, b.w, b.h, Some(b.dc), 0, 0, SRCCOPY);
        if dc.is_none() {
            ReleaseDC(Some(h), suyo);
        }
    }
}

fn seguir_cambio(h: HWND) -> bool {
    con(|a| {
        let fondo = paleta(&a.cfg.estilo).fondo;
        let j = a.ajustes.as_mut().filter(|j| !j.memoria.sigue && j.rueda.is_none())?;
        let c = j.cambia.as_mut()?;
        let (w, alto) = (c.sale.w, c.sale.h);
        let x = esc(LATERAL, unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.);
        c.mezclar(Rect::new(x, 0, w - x, alto), fondo).then(|| ensenar(h, &c.sale, None))
    })
    .flatten()
    .is_some()
}

fn mover_ayuda(h: HWND) -> bool {
    let mut r = RECT::default();
    let mut c = cursor();
    let escala = unsafe {
        let _ = GetClientRect(h, &mut r);
        let _ = ScreenToClient(h, &mut c);
        GetDpiForWindow(h).max(96) as f32 / 96.
    };
    con(|a| {
        let j = a.ajustes.as_mut()?;
        let b = j.ultimo.as_mut().filter(|b| j.seccion == Seccion::Ayuda && (b.w, b.h) == (r.right, r.bottom))?;
        let p = paleta(&a.cfg.estilo);
        let (x, y) = (esc(LATERAL, escala), esc(FRANJA, escala));
        let zona = Rect::new(x, y, r.right - x, r.bottom - y);
        let e = Entrada { x: c.x, y: c.y, ..Default::default() };
        let mut ui = Ui { l: Lienzo::nuevo(r.right, r.bottom, b.px()), t: &mut a.texto, m: &mut j.memoria, e, s: escala, p, x: 0, w: 0, y: 0, sal: 0, ventana: zona, portada: false };
        ui.l.recorte = zona;
        let mut d = Previas { reales: &mut a.datos, ejemplo: &mut j.ejemplo, t: j.inicio.elapsed().as_secs_f32() };
        for v in &j.vivas {
            let antes = ui.l.recortar(v.dibujo);
            ui.l.caja(v.dibujo, 0., p.fondo, 255);
            fondo_tarjeta(&mut ui, v.tarjeta);
            muestra(&mut ui, v.dibujo, &v.muestra, &a.cfg.estilo, &mut d);
            ui.l.recorte = antes;
        }
        unsafe {
            let dc = GetDC(Some(h));
            let _ = BitBlt(dc, zona.x, zona.y, zona.w, zona.h, Some(b.dc), zona.x, zona.y, SRCCOPY);
            ReleaseDC(Some(h), dc);
            SetTimer(Some(h), 1, CUADRO_MS, None);
        }
        Some(())
    })
    .flatten()
    .is_some()
}

fn sitios_de_botones(ancho: i32, s: f32) -> [(u32, Rect); 3] {
    let w = esc(BOTON, s);
    [HTMINBUTTON, HTMAXBUTTON, HTCLOSE].map(|que| {
        let i = match que {
            HTMINBUTTON => 3,
            HTMAXBUTTON => 2,
            _ => 1,
        };
        (que, Rect::new(ancho - i * w, 0, w, esc(FRANJA - 6, s)))
    })
}

fn botones_de_ventana(ui: &mut Ui, h: HWND, ancho: i32) {
    let ancho = ui.r(0, 0, ancho, 1).w.max(ui.ventana.w);
    for (que, r) in sitios_de_botones(ancho, ui.s) {
        let encima = ui.raton_en(r);
        match que {
            HTMINBUTTON => ui.nombrar(r, "Minimizar"),
            HTCLOSE => ui.nombrar(r, "Cerrar"),
            _ => {}
        }
        let mut c = ui.p.tenue;
        if encima {
            let (fondo, alfa) = if que == HTCLOSE { (Color(0xD1, 0x34, 0x38), 255) } else { (ui.p.texto, if PULSADO.get() == que { 40 } else { 24 }) };
            c = if que == HTCLOSE { Color::BLANCO } else { ui.p.texto };
            let m = esc(4, ui.s);
            ui.l.caja(Rect::new(r.x + m, r.y + m, r.w - 2 * m, r.h - 2 * m), 6. * ui.s, fondo, alfa);
        }
        let lado = esc(10, ui.s);
        let d = Rect::new(r.x + (r.w - lado) / 2, r.y + (r.h - lado) / 2, lado, lado);
        let grosor = ui.s.round().max(1.);
        match que {
            HTMINBUTTON => ui.l.caja(Rect::new(d.x, d.y + lado / 2, lado, grosor as i32), 0., c, 255),
            HTMAXBUTTON if unsafe { IsZoomed(h) }.as_bool() => {
                let (m, g) = (esc(2, ui.s), grosor as i32);
                ui.l.contorno(Rect::new(d.x, d.y + m, lado - m, lado - m), 1.5 * ui.s, grosor, c, 255);
                ui.l.caja(Rect::new(d.x + m, d.y, lado - m, g), 0., c, 255);
                ui.l.caja(Rect::new(d.x + lado - g, d.y, g, lado - m), 0., c, 255);
            }
            HTMAXBUTTON => ui.l.contorno(d, 1.5 * ui.s, grosor, c, 255),
            _ => {
                let (x, y, k) = (d.x as f32, d.y as f32, lado as f32);
                for l in [[(x, y), (x + k, y + k)], [(x + k, y), (x, y + k)]] {
                    ui.l.trazo(&l, 1.2 * ui.s, |_| c, 255);
                }
            }
        }
    }
}

unsafe fn borde(h: HWND) -> i32 {
    let ppp = GetDpiForWindow(h).max(96);
    GetSystemMetricsForDpi(SM_CYSIZEFRAME, ppp) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, ppp)
}

unsafe fn que_hay(h: HWND, lp: LPARAM) -> u32 {
    let (x, y) = punto(lp);
    let mut p = POINT { x, y };
    let _ = ScreenToClient(h, &mut p);
    let mut r = RECT::default();
    let _ = GetClientRect(h, &mut r);
    let s = GetDpiForWindow(h).max(96) as f32 / 96.;
    let b = borde(h);
    if !IsZoomed(h).as_bool() && p.y < b / 2 {
        return match p.x {
            x if x < b => HTTOPLEFT,
            x if x >= r.right - b => HTTOPRIGHT,
            _ => HTTOP,
        };
    }
    if let Some((que, _)) = sitios_de_botones(r.right, s).iter().find(|(_, c)| c.contiene(p.x, p.y)) {
        return *que;
    }
    let alto = if p.x < esc(LATERAL, s) { 74 } else { FRANJA };
    if p.y < esc(alto, s) { HTCAPTION } else { HTCLIENT }
}

unsafe fn barra_escondida() -> bool {
    use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 & ABS_AUTOHIDE != 0
}

fn fondo_tarjeta(ui: &mut Ui, r: Rect) {
    let c = if ui.raton_en(r) { ui.p.control } else { ui.p.tarjeta };
    ui.l.caja(r, 10. * ui.s, c, 255);
}

fn lateral(ui: &mut Ui, sec: &mut Seccion, desplazado: &mut i32, hay: &dyn Fn(Seccion) -> bool, alto: i32) {
    let r = ui.r(0, 0, LATERAL, alto);
    ui.l.caja(r, 0., ui.p.lateral, 255);
    let beta = crate::actualizar::es_beta();
    let r = ui.r(16, 21, LATERAL - 32, 0);
    crate::logo::entero(&mut ui.l, r.x, r.y, r.w, beta, ui.p.texto, ui.p.acento);
    let mut filas: Vec<Option<(Seccion, &str)>> = vec![Some((Seccion::Modulos, "Módulos")), None];
    filas.extend(GENERALES.into_iter().filter(|s| hay(s.0)).map(Some));
    let cuantas = filas.len().max(16) as i32;
    let paso = ((alto - 96 - 82) / cuantas).clamp(20, 38);
    let fila = (paso - 4).min(34);
    let mut y = 78;
    for f in filas {
        let Some((s, t)) = f else {
            let r = ui.r(24, y + paso / 4, LATERAL - 48, 1);
            ui.l.caja(r, 0., ui.p.texto, 26);
            y += paso / 2;
            continue;
        };
        let r = ui.r(12, y, LATERAL - 24, fila);
        if ui.zona(t, r) && *sec != s {
            (*sec, *desplazado) = (s, 0);
            ui.m.color_abierto = None;
        }
        let puesta = *sec == s || s == Seccion::Modulos && es_modulo(*sec);
        if puesta || ui.raton_en(r) {
            ui.l.caja(r, 8. * ui.s, if puesta { ui.p.acento } else { ui.p.texto }, if puesta { 46 } else { 14 });
        }
        let d = ui.r(28, y, LATERAL - 44, fila);
        ui.escribir(idioma::t(t), d, CUERPO, if puesta { ui.p.texto } else { ui.p.tenue }, puesta, Alineacion::Izquierda);
        y += paso;
    }
    let (y, medio) = (alto - 92, LATERAL / 2);
    let raya = ui.r(medio, y + 7, 1, 20);
    ui.l.caja(raya, 0., ui.p.texto, 60);
    for (s, nombre, x) in [(Seccion::Ayuda, "Ayuda", 12), (Seccion::Configuracion, "Configuración", medio + 6)] {
        let w = medio - 18;
        let sitio = ui.r(x, y, w, 34);
        if ui.zona(nombre, sitio) {
            (*sec, *desplazado) = (s, 0);
            ui.m.color_abierto = None;
        }
        let (puesta, encima) = (*sec == s, ui.raton_en(sitio));
        if puesta || encima {
            ui.l.caja(sitio, 8. * ui.s, if puesta { ui.p.acento } else { ui.p.texto }, if puesta { 46 } else { 14 });
        }
        ui.nombrar(sitio, nombre);
        let c = if puesta || encima { ui.p.texto } else { ui.p.tenue };
        let r = ui.r(x + w / 2 - 10, y + 7, 20, 20);
        if s == Seccion::Ayuda {
            ui.l.contorno(r, r.w as f32 / 2., 1.6 * ui.s, c, 255);
            ui.escribir("?", r, CUERPO, c, true, Alineacion::Centro);
        } else {
            ui.engranaje(r, c);
        }
    }
    let boton = ui.r(16, alto - 50, LATERAL - 32, 32);
    if ui.boton_en(16, alto - 50, LATERAL - 32, "Feedback", false) {
        (*sec, *desplazado) = (Seccion::Comentarios, 0);
        ui.m.color_abierto = None;
    }
    if *sec == Seccion::Comentarios {
        ui.l.contorno(boton, 8. * ui.s, 1.5 * ui.s, ui.p.acento, 255);
    }
}

fn modulos(ui: &mut Ui, cfg: &mut Config, orden: &mut Vec<Seccion>, con_fondos: bool, t: f32) -> (Option<Seccion>, bool) {
    let (mut ir, mut viva) = (None, false);
    ui.titulo("Módulos");
    let caben = ((ui.w + 14) / 214).clamp(1, 4);
    let ancho = (ui.w - 14 * (caben - 1)) / caben;
    let (dibujo, alto) = (ancho * 7 / 16, ancho * 7 / 16 + 44);
    let antes = cfg.modulos.encendidos_primero;
    ui.opciones("orden", &mut cfg.modulos.encendidos_primero, &[(false, "Normal"), (true, "Activos primero")]);
    if orden.is_empty() || antes != cfg.modulos.encendidos_primero {
        *orden = MODULOS.iter().map(|m| m.0).collect();
        if cfg.modulos.encendidos_primero {
            orden.sort_by_key(|s| !encendido(cfg, *s));
        }
    }
    let y0 = ui.y + 8;
    let suyos: Vec<Modulo> = orden.iter().filter_map(|s| MODULOS.into_iter().find(|m| m.0 == *s)).filter(|m| con_fondos || m.0 != Seccion::Fondos).collect();
    for (i, (s, nombre, escena)) in suyos.iter().enumerate() {
        let (x, y) = (ui.x + i as i32 % caben * (ancho + 14), y0 + i as i32 / caben * (alto + 14));
        let caja = ui.r(x, y, ancho, alto);
        let boton = ui.r(x + ancho - 50, y + dibujo + 8, 44, 28);
        ui.m.piezas.push((*s as u64, caja));
        let si = encendido(cfg, *s);
        let encima = ui.raton_en(caja);
        if ui.zona(&format!("{nombre} si"), boton) {
            if encender(cfg, *s, !si) {
                ir = Some(*s);
            }
        } else if !ui.raton_en(boton) && ui.zona(nombre, caja) {
            ir = Some(*s);
        }
        if caja.aba() < ui.ventana.y || caja.y > ui.ventana.aba() {
            continue;
        }
        let radio = 10. * ui.s;
        ui.l.caja(caja, radio, ui.p.tarjeta, 255);
        let r = ui.r(x + 6, y + 6, ancho - 12, dibujo - 6);
        let (radio_r, acento) = (7. * ui.s, ui.p.acento);
        if encima {
            ayuda::dibujar(&mut ui.l, r, radio_r, acento, *escena, t);
        } else {
            ui.vista(super::ui::huella(1, nombre), r, |l, r| ayuda::dibujar(l, r, radio_r, acento, *escena, 2.4));
        }
        viva |= encima;
        if !si {
            ui.l.caja(r, 7. * ui.s, ui.p.tarjeta, if encima { 60 } else { 130 });
        }
        let r = ui.r(x + 12, y + dibujo + 10, ancho - 66, 24);
        ui.escribir(idioma::t(nombre), r, CUERPO, ui.p.texto, true, Alineacion::Izquierda);
        let b = ui.r(x + ancho - 48, y + dibujo + 12, 36, 20);
        ui.llave(super::ui::huella(ui.sal ^ 0x11A7, nombre), b, si);
        if si || encima {
            ui.l.contorno(caja, radio, if si { 1.6 } else { 1. } * ui.s, ui.p.acento, if si { 220 } else { 120 });
        }
    }
    ui.y = y0 + (suyos.len() as i32 + caben - 1) / caben * (alto + 14);
    (ir, viva)
}

fn parcelas(ui: &mut Ui, cfg: &mut Config, elegida: &mut Option<u32>, mut d: Previas, ac: &mut Vec<Accion>) {
    ui.titulo("Contenedores");
    ui.interruptor("Usar los contenedores", "Al apagarlos no se borra ninguno, y vuelven los iconos de Windows.", &mut cfg.modulos.contenedores);
    if !cfg.modulos.contenedores {
        return;
    }
    match ui.botones(&[("Dibujar uno nuevo", true), ("Añadir carpeta en vivo", false)]) {
        Some(0) => ac.push(Accion::Dibujar),
        Some(_) => ac.push(Accion::CarpetaViva),
        None => {}
    }
    let suyas: Vec<&Parcela> = cfg.parcelas.iter().filter(|p| p.widget.is_none() && !p.suelta()).collect();
    if suyas.is_empty() {
        ui.nota("Todavía no hay contenedores. Dibuja el primero sobre el escritorio.");
        return;
    }
    if !suyas.iter().any(|p| Some(p.id) == *elegida) {
        *elegida = Some(suyas[0].id);
    }
    ui.titulo("Tus contenedores");
    let v: Vec<(&str, bool, Parcela)> = suyas.iter().map(|p| (rotulo(p), Some(p.id) == *elegida, (*p).clone())).collect();
    let general = cfg.estilo.clone();
    let sal = ui.sal;
    ui.sal = sal ^ 7 << 40;
    if let Some(i) = previas(ui, 5, 84, &v, &general, &mut d) {
        *elegida = Some(v[i].2.id);
        ui.m.color_abierto = None;
    }
    ui.sal = sal;
    let sueltos = cfg.sueltos();
    if sueltos > 0 {
        ui.nota(&tf("Iconos sueltos en el escritorio, fuera de los contenedores: {}.", &[&sueltos]));
        if ui.botones(&[("Devolverlos todos a los contenedores", false)]).is_some() {
            cfg.parcelas.retain(|p| !p.suelta());
        }
    }
    if let Some(id) = *elegida {
        cabecera(ui, cfg, id, ac);
        detalle(ui, cfg, id, (false, EstadoCorreo::SinCuenta), ac);
    }
}

fn cabecera(ui: &mut Ui, cfg: &Config, id: u32, ac: &mut Vec<Accion>) {
    let Some(p) = cfg.parcela(id) else { return };
    let (y, w) = (ui.y + 8, ui.w.min(COLUMNA + 8 + CONTROL));
    let r = ui.r(ui.x, y, w, 50);
    ui.l.caja(r, 10. * ui.s, ui.p.tarjeta, 255);
    let r = ui.r(ui.x + 16, y + 6, w - 150, 20);
    ui.escribir(&tf("Personalizando «{}»", &[&rotulo(p)]), r, CUERPO, ui.p.texto, true, Alineacion::Izquierda);
    let r = ui.r(ui.x + 16, y + 26, w - 150, 18);
    ui.escribir(t(if p.estilo.is_some() { "Tiene su propio aspecto." } else { "Sigue el aspecto general." }), r, DETALLE, ui.p.tenue, false, Alineacion::Izquierda);
    ui.sal ^= (id as u64) << 8;
    if ui.boton_en(ui.x + w - 109, y + 9, 100, "Eliminar", false) {
        ac.push(Accion::Eliminar(id));
    }
    ui.sal ^= (id as u64) << 8;
    ui.y = y + 54;
}

fn rotulo(p: &Parcela) -> &str {
    if p.nombre.is_empty() { t("(sin nombre)") } else { &p.nombre }
}

struct Previas<'a> {
    reales: &'a mut Datos,
    ejemplo: &'a mut Datos,
    t: f32,
}

impl Previas<'_> {
    fn de(&mut self, w: &Widget) -> &mut Datos {
        let hay = match w.clase {
            Clase::Musica => self.reales.cancion_de(w.fuente).is_some_and(|c| c.sonando),
            Clase::Monitor | Clase::Diagnostico => self.reales.historial.ultima().is_some(),
            Clase::Correo => !self.reales.correo.mensajes.is_empty(),
            Clase::Baterias => self.reales.pilas.as_ref().is_some_and(|v| !v.is_empty()),
            Clase::Reloj | Clase::Calendario => false,
        };
        if hay { self.reales } else { self.ejemplo }
    }

    fn cuadro(&self) -> Cuadro {
        if self.reales.cuadro.nivel > 0. { self.reales.cuadro.clone() } else { sonido::muestra(self.t) }
    }
}

fn vista(ui: &mut Ui, r: Rect, p: &Parcela, general: &Estilo, d: &mut Previas) {
    let radio = 10. * ui.s;
    ui.l.paisaje(r, radio, ui.p.acento);
    if let Some(q) = &p.widget {
        let e = p.estilo(general);
        let m = r.dentro(esc(7, ui.s));
        let k = (m.w as f32 / p.ancho as f32).min(m.h as f32 / p.alto as f32);
        let (pw, ph) = ((p.ancho as f32 * k) as i32, (p.alto as f32 * k) as i32);
        let marco = Rect::new(m.x + (m.w - pw) / 2, m.y + (m.h - ph) / 2, pw, ph);
        panel::marco(&mut ui.l, marco, &e, k, false);
        let z = widgets::zona(&e, pw, ph, k);
        let z = Rect { x: z.x + marco.x, y: z.y + marco.y, ..z };
        let antes = ui.l.recortar(marco);
        widgets::dibujar(&mut ui.l, ui.t, q, &e, z, k, d.de(q), 0, None);
        if q.clase == Clase::Musica {
            widgets::onda(&mut ui.l, q, &e, z, k, &d.cuadro());
        }
        ui.l.recorte = antes;
    } else {
        let e = p.estilo(general);
        let m = r.dentro(esc(9, ui.s));
        let k = ui.s * 0.62;
        panel::marco(&mut ui.l, m, &e, k, false);
        let alto_t = esc(e.alto_titulo(), k);
        if e.titulo_visible {
            let largo = m.w * 4 / 10;
            let x = match e.titulo_alineacion {
                Alineacion::Izquierda => m.x + m.w / 10,
                Alineacion::Centro => m.x + (m.w - largo) / 2,
                Alineacion::Derecha => m.der() - m.w / 10 - largo,
            };
            ui.l.caja(Rect::new(x, m.y + alto_t / 2 - esc(2, ui.s), largo, esc(4, ui.s)), 2. * ui.s, e.titulo_color, 230);
        }
        for n in 0..4 {
            let lado = esc(15, ui.s);
            let q = Rect::new(m.x + m.w * (2 * n + 1) / 8 - lado / 2, m.y + alto_t + (m.h - alto_t - lado) / 2, lado, lado);
            ui.l.caja(q, 4. * ui.s, if n == 0 { e.acento } else { e.texto_color }, if n == 0 { 255 } else { 120 });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn previa(ui: &mut Ui, x: i32, y: i32, w: i32, h: i32, nombre: &str, puesta: bool, p: &Parcela, general: &Estilo, d: &mut Previas) -> bool {
    let r = ui.r(x, y, w, h);
    let clic = ui.zona(nombre, r);
    if r.aba() < ui.ventana.y || r.y > ui.ventana.aba() {
        return false;
    }
    vista(ui, r, p, general, d);
    if puesta || ui.raton_en(r) {
        ui.l.contorno(r, 10. * ui.s, if puesta { 3. } else { 1.5 } * ui.s, ui.p.acento, if puesta { 255 } else { 160 });
    }
    let t = ui.r(x, y + h + 3, w, 20);
    ui.escribir(nombre, t, DETALLE, if puesta { ui.p.texto } else { ui.p.tenue }, puesta, Alineacion::Centro);
    clic
}

fn previas(ui: &mut Ui, por_fila: i32, alto: i32, v: &[(&str, bool, Parcela)], general: &Estilo, d: &mut Previas) -> Option<usize> {
    let w = (ui.w - 12 * (por_fila - 1)) / por_fila;
    let (y0, sal) = (ui.y, ui.sal);
    let mut sale = None;
    for (i, (nombre, puesta, p)) in v.iter().enumerate() {
        let (c, f) = (i as i32 % por_fila, i as i32 / por_fila);
        ui.sal = sal ^ (i as u64 + 1) << 20;
        if previa(ui, ui.x + c * (w + 12), y0 + f * (alto + 32), w, alto, nombre, *puesta, p, general, d) {
            sale = Some(i);
        }
    }
    ui.sal = sal;
    ui.y = y0 + (v.len() as i32 + por_fila - 1) / por_fila * (alto + 32) + 4;
    sale
}

fn pagina_widgets(ui: &mut Ui, cfg: &mut Config, elegida: &mut Option<u32>, anadiendo: &mut bool, mut d: Previas, ac: &mut Vec<Accion>) -> bool {
    ui.titulo("Widgets");
    ui.interruptor("Usar los widgets", "Al apagarlos no se borra ninguno.", &mut cfg.modulos.widgets);
    if !cfg.modulos.widgets {
        return false;
    }
    let general = cfg.estilo.clone();
    let suyos: Vec<&Parcela> = cfg.parcelas.iter().filter(|p| p.widget.is_some()).collect();
    if !suyos.iter().any(|p| Some(p.id) == *elegida) {
        *elegida = suyos.first().map(|p| p.id);
    }
    let animada = elegida.and_then(|id| cfg.parcela(id)?.clase()) == Some(Clase::Musica);
    if !animada {
        d.t = 0.12;
    }
    let sal = ui.sal;
    if !suyos.is_empty() {
        ui.titulo(&tf("Tus widgets ({})", &[&suyos.len()]));
        let v: Vec<(&str, bool, Parcela)> = suyos.iter().map(|p| (rotulo(p), Some(p.id) == *elegida, (*p).clone())).collect();
        ui.sal = sal ^ 7 << 40;
        if let Some(i) = previas(ui, 4, 96, &v, &general, &mut d) {
            *elegida = Some(v[i].2.id);
            ui.m.color_abierto = None;
        }
        ui.sal = sal;
        if ui.botones(&[if *anadiendo { ("No añadir ahora", false) } else { ("Añadir otro widget", true) }]).is_some() {
            *anadiendo = !*anadiendo;
        }
    }
    if *anadiendo || suyos.is_empty() {
        ui.titulo("Añadir un widget");
        let n = Clase::TODAS.len() as i32;
        let (w, y0) = ((ui.w - 12 * (n - 1)) / n, ui.y);
        for (i, (c, n)) in Clase::TODAS.into_iter().enumerate() {
            let (ancho, alto) = c.tamano();
            let p = Parcela { ancho, alto, ..Parcela::de_widget(c) };
            let x = ui.x + i as i32 * (w + 12);
            ui.sal = sal ^ 11 << 40 ^ (i as u64) << 20;
            previa(ui, x, y0, w, 84, t(n), false, &p, &general, &mut d);
            let doble = ui.e.doble && ui.raton_en(ui.r(x, y0, w, 84));
            if ui.boton_en(x, y0 + 112, w, "Añadir", true) || doble {
                ac.push(Accion::NuevoWidget(c));
                *anadiendo = false;
            }
        }
        ui.sal = sal;
        ui.y = y0 + 156;
    }
    if let Some(id) = *elegida {
        cabecera(ui, cfg, id, ac);
    }
    let Some(p) = elegida.and_then(|id| cfg.parcela_mut(id)) else { return animada };
    let id = p.id;
    ui.sal = sal ^ (id as u64) << 8;
    if let Some(w) = &mut p.widget {
        let formas = w.formas();
        if !formas.is_empty() {
            ui.titulo("Forma");
            let v: Vec<(&str, bool, Parcela)> =
                formas.into_iter().map(|(n, f)| (t(n), f == *w, Parcela { widget: Some(f), ancho: p.ancho, alto: p.alto, estilo: p.estilo.clone(), ..Parcela::de_widget(w.clase) })).collect();
            if let Some(i) = previas(ui, 3, 124, &v, &general, &mut d) {
                *w = v[i].2.widget.clone().unwrap_or_default();
            }
        }
    }
    detalle(ui, cfg, id, (d.reales.denegado, d.reales.estado_correo), ac);
    animada
}

fn detalle(ui: &mut Ui, cfg: &mut Config, id: u32, estado: (bool, EstadoCorreo), ac: &mut Vec<Accion>) {
    ui.sal ^= (id as u64) << 8;
    let general = cfg.estilo.clone();
    let hay_escenas = !cfg.general.escenas.is_empty();
    let Some(indice) = cfg.parcelas.iter().position(|p| p.id == id) else { return };
    let total = cfg.parcelas.len();
    let g = &mut cfg.general;
    let p = &mut cfg.parcelas[indice];
    let sitio = (p.ancho, p.alto, p.plegada, p.abrir_al_pasar);
    if let Some(w) = &mut p.widget {
        widget(ui, id, w, g, estado, ac);
    }
    ui.titulo(if p.widget.is_some() { "En el escritorio" } else { "General" });
    if let Some(r) = ui.campo("Nombre", &p.nombre, "(sin nombre)") {
        ac.push(Accion::Nombre(id, r));
    }
    if hay_escenas {
        if ui.campo("Visible en", if p.escena.is_empty() { t("Todas las escenas") } else { &p.escena }, "").is_some() {
            ac.push(Accion::EscenaDe(id));
        }
    }
    if p.estilo.as_ref().unwrap_or(&general).titulo_visible && p.widget.as_ref().is_none_or(|w| w.titulo || p.estilo.is_some()) {
        ui.interruptor("Plegado", "", &mut p.plegada);
        if p.plegada {
            ui.interruptor("Abrir al pasar el ratón", "", &mut p.abrir_al_pasar);
        }
    }
    ui.deslizador("Ancho", &mut p.ancho, LADO_MIN, 900, " px");
    ui.deslizador("Alto", &mut p.alto, ALTO_MIN, 900, " px");
    if p.widget.is_none() {
        contenido(ui, p, ac);
    }

    let mut resto = p.recibe_resto;
    if p.tipo == TipoParcela::Iconos {
        ui.interruptor("Recibir todo lo demás", "", &mut resto);
        if !p.elementos.is_empty() {
            ui.nota(&tf("{} elementos están colocados a mano y no siguen las reglas.", &[&p.elementos.len()]));
            if ui.botones(&[("Volver a aplicar las reglas", false)]).is_some() {
                p.elementos.clear();
            }
        }
    }

    ui.titulo("Aspecto");
    if p.estilo.is_some() {
        if ui.botones(&[("Volver al aspecto general", false)]).is_some() {
            p.estilo = None;
        }
    }
    let visto = p.estilo(&general).into_owned();
    let mut e = visto.clone();
    color(ui, ac, &mut e, Some(id), "Color de realce", |e| &mut e.acento);
    galeria(ui, &mut e, Some(id), ac);
    estilo(ui, &mut e, Some(id), p.widget.is_none(), ac);
    match &mut p.widget {
        Some(w) if p.estilo.is_none() && e == (Estilo { titulo_visible: e.titulo_visible, ..visto.clone() }) => w.titulo = e.titulo_visible,
        _ if e != visto => p.estilo = Some(e),
        _ => {}
    }

    ui.titulo("Más");
    let mut mover = None;
    let es_widget = p.widget.is_some();
    let ultimos: &[(&str, bool)] = if es_widget { &[("Volver a los valores iniciales", false)] } else { &[("Subir prioridad", false), ("Bajar prioridad", false)] };
    match ui.botones(ultimos) {
        Some(0) if es_widget => {
            if let Some(w) = &mut p.widget {
                *w = Widget { clase: w.clase, titulo: w.titulo, ..Default::default() };
            }
        }
        Some(0) if indice > 0 => mover = Some(indice - 1),
        Some(1) if indice + 1 < total => mover = Some(indice + 1),
        _ => {}
    }
    if !es_widget {
        ui.nota("Si un archivo encaja en varios, va al primero de la lista.");
    }

    if sitio != (cfg.parcelas[indice].ancho, cfg.parcelas[indice].alto, cfg.parcelas[indice].plegada, cfg.parcelas[indice].abrir_al_pasar) {
        cfg.seguir_a(id);
    }
    if resto != cfg.parcelas[indice].recibe_resto {
        cfg.parcelas.iter_mut().for_each(|q| q.recibe_resto = resto && q.id == id);
    }
    if let Some(n) = mover {
        cfg.parcelas.swap(indice, n);
    }
}

fn contenido(ui: &mut Ui, p: &mut Parcela, ac: &mut Vec<Accion>) {
    let id = p.id;
    ui.segmentos("Orden", &mut p.orden, &[(Orden::Manual, "A mano"), (Orden::Nombre, "Nombre"), (Orden::Tipo, "Tipo"), (Orden::Reciente, "Reciente")]);
    if p.tipo == TipoParcela::Carpeta {
        ui.titulo("Carpeta en vivo");
        if ui.campo("Carpeta", &p.carpeta, "Elegir…").is_some() {
            ac.push(Accion::ElegirCarpeta(id));
        }
    } else {
        ui.titulo("Qué recoge solo");
    }
    let (cats, exts, libre) = reglas::partes(&p.regla);
    let fichas: Vec<(&str, bool)> = reglas::CATEGORIAS.iter().map(|(c, n, _)| (*n, cats.iter().any(|x| x[1..] == **c))).collect();
    if let Some(i) = ui.fichas(&fichas) {
        p.regla = reglas::con_termino(&p.regla, &format!("@{}", reglas::CATEGORIAS[i].0), !fichas[i].1);
    }
    p.por_tipo |= !exts.is_empty();
    if ui.interruptor("Elegir tipos de archivo", "Tienen preferencia sobre las categorías.", &mut p.por_tipo) && !p.por_tipo {
        p.regla = reglas::con_extensiones(&p.regla, &exts, false);
    }
    if p.por_tipo {
        tipos_de_archivo(ui, p, &exts, ac);
    }
    if let Some(r) = ui.campo("Palabras o patrones", &libre, "factura, informe*, !borrador") {
        ac.push(Accion::Regla(id, r));
    }
}

fn tipos_de_archivo(ui: &mut Ui, p: &mut Parcela, exts: &[String], ac: &mut Vec<Accion>) {
    ui.y += 4;
    let tiene = |v: &[&str]| v.iter().all(|e| exts.iter().any(|x| x == e));
    let fichas: Vec<(&str, bool)> = reglas::TIPOS.iter().map(|(n, v)| (*n, tiene(v))).collect();
    if let Some(i) = ui.fichas(&fichas) {
        p.regla = reglas::con_extensiones(&p.regla, reglas::TIPOS[i].1, !fichas[i].1);
    }
    let suyas: Vec<&String> = exts.iter().filter(|e| !reglas::TIPOS.iter().any(|(_, v)| tiene(v) && v.contains(&e.as_str()))).collect();
    if !suyas.is_empty() {
        let nombres: Vec<String> = suyas.iter().map(|e| format!(".{e}  ×")).collect();
        ui.etiqueta_sola("Añadidos por ti");
        if let Some(i) = ui.fichas(&nombres.iter().map(|n| (n.as_str(), true)).collect::<Vec<_>>()) {
            p.regla = reglas::con_extensiones(&p.regla, &[suyas[i]], false);
        }
    }
    if let Some(r) = ui.campo("Añadir otro tipo", "", "Su extensión, como psd o dwg") {
        ac.push(Accion::Extension(p.id, r));
    }
}

fn widget(ui: &mut Ui, id: u32, w: &mut Widget, g: &mut General, (denegado, correo): (bool, EstadoCorreo), ac: &mut Vec<Accion>) {
    match w.clase {
        Clase::Reloj => {
            ui.titulo("Qué enseña");
            ui.interruptor("Fecha", "", &mut w.fecha);
            if w.reloj != FormaReloj::Palabras {
                ui.interruptor("Segundos", "", &mut w.segundos);
            }
            if w.reloj == FormaReloj::Digital {
                ui.interruptor("Formato de 24 horas", "", &mut w.horas24);
            }
            if w.reloj == FormaReloj::Agujas {
                ui.interruptor("Números en la esfera", "", &mut w.numeros);
            }
            ui.interruptor("Hora en color", "", &mut w.hora_realce);
        }
        Clase::Calendario => {
            ui.titulo("Qué enseña");
            ui.interruptor("Empezar la semana en domingo", "", &mut w.desde_domingo);
            ui.interruptor("Números de semana", "", &mut w.semanas);
            ui.interruptor("Fin de semana en color", "", &mut w.finde_realce);
        }
        Clase::Musica => {
            ui.titulo("Qué música enseña");
            let mut aplicaciones = w.fuente != Fuente::Carpeta;
            let mut carpeta = w.fuente != Fuente::Aplicaciones;
            if ui.interruptor("La de cualquier aplicación", "Lo que suene en el equipo: Spotify, YouTube, Metrolist, VLC, el navegador… Los audios de chats no cuentan.", &mut aplicaciones) {
                carpeta |= !aplicaciones;
            }
            if ui.interruptor("La de mi carpeta de música", "", &mut carpeta) {
                aplicaciones |= !carpeta;
            }
            w.fuente = match (aplicaciones, carpeta) {
                (true, true) => Fuente::Ambas,
                (_, false) => Fuente::Aplicaciones,
                _ => Fuente::Carpeta,
            };
            if carpeta {
                if ui.campo("Carpeta", &g.musica_carpeta, "Tu carpeta Música").is_some() {
                    ac.push(Accion::CarpetaMusica);
                }
                ui.interruptor("Orden aleatorio", "", &mut g.musica_aleatoria);
            }

            ui.titulo("Qué se ve");
            ui.interruptor("Título, artista y portada", "", &mut w.cancion);
            ui.interruptor("Botones de reproducción", "", &mut w.controles);
            ui.interruptor("Volumen", "También cambia girando la rueda del ratón encima.", &mut w.volumen);

            ui.titulo("Cómo se mueve");
            ui.segmentos("Reacción", &mut w.reaccion, &[(Reaccion::Suave, "Suave"), (Reaccion::Normal, "Normal"), (Reaccion::Viva, "Muy viva")]);
            ui.deslizador("Altura", &mut w.sensibilidad, 30, 250, " %");
            ui.interruptor("Brillo con los golpes", "", &mut w.brillo);
            ui.interruptor("Más fluida", "", &mut w.fluida);
            ui.interruptor("Graves y agudos reales", "Tu antivirus puede avisar del micrófono, pero Desktyle no lo usa.", &mut g.graves_agudos);
            if g.graves_agudos && denegado {
                ui.nota("Tu antivirus lo ha bloqueado. Permítelo allí y vuelve a encender esta opción.");
            }

            ui.titulo("Dibujo");
            ui.deslizador("Grosor", &mut w.grosor, 40, 300, " %");
            if !matches!(w.onda, FormaOnda::Onda | FormaOnda::Lineas) {
                ui.deslizador("Separación", &mut w.hueco, 0, 80, " %");
                ui.interruptor("Marcas en lo más alto", "", &mut w.marcas);
            }
            let colores = [(ColorOnda::Degradado, "Degradado"), (ColorOnda::Realce, "Uno solo"), (ColorOnda::Arcoiris, "Arcoíris"), (ColorOnda::Propio, "A mi gusto")];
            ui.segmentos("Color", &mut w.onda_color, &colores);
            match w.onda_color {
                ColorOnda::Propio => {
                    for (i, (t, c)) in [("Primer color", &mut w.onda_a), ("Segundo color", &mut w.onda_b)].into_iter().enumerate() {
                        if let Some(r) = ui.color(t, c) {
                            ac.push(Accion::ColorOnda(id, i == 1, r));
                        }
                    }
                }
                _ => {}
            }
            if w.onda_color != ColorOnda::Realce {
                ui.interruptor("En movimiento", "", &mut w.onda_mueve);
            }
        }
        Clase::Monitor => {
            ui.titulo("Qué enseña");
            let medidas = [("CPU", &mut w.cpu), ("Memoria", &mut w.memoria), ("GPU", &mut w.gpu), ("Disco", &mut w.disco), ("Red", &mut w.red)];
            let fichas: Vec<(&str, bool)> = medidas.iter().map(|(n, v)| (*n, **v)).collect();
            if let Some(i) = ui.fichas(&fichas) {
                *medidas[i].1 = !fichas[i].1;
            }
            ui.interruptor("Cada medida de un color", "", &mut w.medidas_color);
        }
        Clase::Baterias => {
            ui.titulo("Qué enseña");
            ui.interruptor("También la de este equipo", "", &mut w.este_equipo);
            ui.nota("Una raya: el aparato no dice cuánta batería tiene.");
        }
        Clase::Correo => correo_(ui, &mut g.correo, correo, ac),
        Clase::Diagnostico => {
            ui.titulo("Qué enseña");
            ui.interruptor("Espacio en los discos", "", &mut w.discos);
            ui.interruptor("Batería, red y tiempo encendido", "", &mut w.detalles);
        }
    }
}

fn correo_(ui: &mut Ui, c: &mut CuentaCorreo, estado: EstadoCorreo, ac: &mut Vec<Accion>) {
    ui.titulo("Tu cuenta");
    if let Some(r) = ui.campo("Correo", &c.cuenta, "tu-nombre@gmail.com") {
        ac.push(Accion::CorreoCuenta(r));
    }
    if crate::correo::de_microsoft(&c.cuenta) {
        ui.nota("Hotmail y Outlook aún no funcionan. Usa Gmail, iCloud o Yahoo.");
        return;
    }
    let sabido = crate::correo::servidor(&c.cuenta);
    if !c.cuenta.is_empty() && sabido.is_none() {
        if let Some(r) = ui.campo("Servidor IMAP", &c.servidor, "imap.ejemplo.com") {
            ac.push(Accion::CorreoServidor(r));
        }
    }
    if c.cuenta.is_empty() {
        ui.nota("Escribe tu dirección para empezar.");
        return;
    }
    let puesta = !matches!(estado, EstadoCorreo::SinClave | EstadoCorreo::SinCuenta | EstadoCorreo::SinServidor);
    if let Some(r) = ui.campo("Clave de aplicación", if puesta { "••••••••••••••••" } else { "" }, "Pégala aquí") {
        ac.push(Accion::CorreoClave(r));
    }
    ui.nota(match estado {
        EstadoCorreo::Bien => "Conectado.",
        EstadoCorreo::Leyendo => "Conectando…",
        EstadoCorreo::Fallo(Fallo::Clave) => "El servidor no acepta la clave. Crea otra y pégala aquí. Tu contraseña normal no sirve.",
        EstadoCorreo::Fallo(_) => "No se puede conectar. Se vuelve a intentar solo",
        _ => "No es tu contraseña: es una clave solo para Desktyle, guardada por Windows. Puedes anularla cuando quieras.",
    });
    let gmail = sabido == Some("imap.gmail.com");
    if gmail && !puesta {
        ui.nota("Antes activa la verificación en dos pasos de Google.");
    }
    let botones = [("Olvidar la cuenta", false), ("Crear la clave en Google", !puesta)];
    match ui.botones(&botones[..1 + gmail as usize]) {
        Some(0) => ac.push(Accion::CorreoOlvidar),
        Some(_) => ac.push(Accion::CorreoPagina),
        None => {}
    }
    ui.titulo("Qué enseña");
    if gmail {
        ui.interruptor("Solo la pestaña Principal", "", &mut c.principal);
    }
    ui.deslizador("Mirar cada", &mut c.minutos, 1, 60, " min");
}

fn apariencia(ui: &mut Ui, cfg: &mut Config, ac: &mut Vec<Accion>) {
    ui.titulo("Aspecto general");
    let propias: Vec<&str> = cfg.parcelas.iter().filter(|p| p.estilo.is_some()).map(rotulo).collect();
    if !propias.is_empty() {
        ui.nota(&tf("Con aspecto propio, no cambian desde aquí: {}.", &[&propias.join(", ")]));
        if ui.botones(&[("Que todos sigan el general", false)]).is_some() {
            cfg.parcelas.iter_mut().for_each(|p| p.estilo = None);
        }
    }
    let (e, g) = (&mut cfg.estilo, &mut cfg.general);
    ui.segmentos("Color de realce", &mut g.realce, &[(Realce::Propio, "El mío"), (Realce::Fondo, "Del fondo"), (Realce::Windows, "De Windows")]);
    if g.realce == Realce::Propio {
        color(ui, ac, e, None, "Mi color", |e| &mut e.acento);
        if e.acento == Color::REALCE {
            ui.interruptor("Pulsar y seleccionar en azul de Windows", "", &mut g.toque_windows);
        }
    }
    ui.segmentos("Modo", &mut g.modo, &MODOS);
    let mut n = e.tamano();
    ui.segmentos("Tamaño general", &mut n, &[(Some(0), "Pequeño"), (Some(1), "Mediano"), (Some(2), "Grande")]);
    if let Some(i) = n.filter(|_| n != e.tamano()) {
        e.poner_tamano(i);
    }
    galeria(ui, e, None, ac);
    estilo(ui, e, None, true, ac);
    let inicial = Estilo { icono: e.icono, ..Default::default() };
    if *e != inicial || g.realce != Realce::Propio {
        ui.y += 12;
        if ui.botones(&[("Volver al aspecto inicial", false)]).is_some() {
            (*e, g.realce) = (inicial, Realce::Propio);
        }
    }
}

const POR_PAGINA: usize = 8;

fn galeria(ui: &mut Ui, e: &mut Estilo, de: Option<u32>, ac: &mut Vec<Accion>) {
    let y = ui.y;
    ui.titulo("Temas");
    let lista = temas::temas();
    let puesto = temas::es;
    let segunda = ui.m.mas_temas.unwrap_or_else(|| lista[POR_PAGINA..].iter().any(|(_, t)| puesto(e, t)));
    let boton = ui.r(ui.x + ui.w - 24, y + 16, 32, 32);
    if ui.zona("Más temas", boton) {
        ui.m.mas_temas = Some(!segunda);
    }
    ui.nombrar(boton, if segunda { "Atrás" } else { "Siguiente" });
    let c = if ui.raton_en(boton) { ui.p.acento } else { ui.p.texto };
    let (cx, cy, k) = (boton.x as f32 + boton.w as f32 / 2., boton.y as f32 + boton.h as f32 / 2., if segunda { -ui.s } else { ui.s });
    ui.l.trazo(&[(cx - 3.5 * k, cy - 7. * ui.s), (cx + 3.5 * k, cy), (cx - 3.5 * k, cy + 7. * ui.s)], 2. * ui.s, |_| c, 255);
    let lista = &lista[if segunda { POR_PAGINA..lista.len() } else { 0..POR_PAGINA }];
    let por_fila = 4;
    let w = (ui.w - 12 * (por_fila - 1)) / por_fila;
    let h = 92;
    let y0 = ui.y;
    for (i, (nombre, t)) in lista.iter().enumerate() {
        let (c, f) = (i as i32 % por_fila, i as i32 / por_fila);
        let (x, y) = (ui.x + c * (w + 12), y0 + f * (h + 30));
        let r = ui.r(x, y, w, h);
        if ui.zona(nombre, r) {
            temas::aplicar(e, t);
        }
        let (radio, acento) = (10. * ui.s, ui.p.acento);
        ui.vista(0, r, |l, r| l.paisaje(r, radio, acento));
        let m = ui.r(x + 14, y + 12, w - 28, h - 24);
        panel::marco(&mut ui.l, m, t, ui.s * 0.62, false);
        let alto_t = esc(t.alto_titulo(), ui.s * 0.62);
        let barra = Rect::new(m.x + m.w / 10, m.y + alto_t / 2 - esc(2, ui.s), m.w * 4 / 10, esc(4, ui.s));
        let barra = if t.titulo_alineacion == Alineacion::Centro { Rect { x: m.x + m.w * 3 / 10, ..barra } } else { barra };
        ui.l.caja(barra, 2. * ui.s, t.titulo_color, 230);
        for n in 0..4 {
            let lado = esc(15, ui.s);
            let q = Rect::new(m.x + m.w * (2 * n + 1) / 8 - lado / 2, m.y + alto_t + (m.h - alto_t - lado) / 2, lado, lado);
            ui.l.caja(q, 4. * ui.s, if n == 0 { t.acento } else { t.texto_color }, if n == 0 { 255 } else { 120 });
        }
        let puesto = puesto(e, t);
        if puesto || ui.raton_en(r) {
            ui.l.contorno(r, 10. * ui.s, 2. * ui.s, ui.p.acento, if puesto { 255 } else { 130 });
        }
        let r = ui.r(x, y + h + 2, w, 20);
        ui.escribir(idioma::t(nombre), r, DETALLE, if puesto { ui.p.texto } else { ui.p.tenue }, puesto, Alineacion::Centro);
    }
    let filas = (lista.len() as i32 + por_fila - 1) / por_fila;
    ui.m.hoja = Some((ui.r(ui.x - 2, y0 - 2, ui.w + 4, filas * (h + 30) + 2), segunda as i32));
    ui.y = y0 + filas * (h + 30) + 4;
    match ui.botones(&[("Sorpréndeme", false), ("A juego con mi fondo", false)]) {
        Some(0) => ac.push(Accion::AlAzar(de)),
        Some(_) => ac.push(Accion::DelFondo(de)),
        None => {}
    }
}

fn color(ui: &mut Ui, ac: &mut Vec<Accion>, e: &mut Estilo, de: Option<u32>, t: &str, f: CampoColor) {
    if let Some(r) = ui.color(t, f(e)) {
        ac.push(Accion::CodigoColor(de, f, r));
    }
}

fn el_borde(ui: &mut Ui, e: &mut Estilo, de: Option<u32>, ac: &mut Vec<Accion>) {
    ui.titulo("Borde");
    ui.deslizador("Grosor", &mut e.borde_grosor, 0, 6, "");
    if e.borde_grosor == 0 {
        return;
    }
    let formas = [(ColorBorde::Uno, t("Uno solo")), (ColorBorde::Degradado, t("Degradado")), (ColorBorde::Arcoiris, t("Arcoíris"))];
    let k = ui.s;
    let v = formas.map(|(c, n)| {
        let mut suyo = Estilo { redondeo: e.redondeo.min(20), titulo_visible: false, ..e.clone() };
        suyo.poner_borde(c);
        (n, e.borde_color == c, dibujo(esc(132, k), esc(44, k), |l, r| panel::marco(l, r, &suyo, k, false)))
    });
    if let Some(i) = una_de(ui, 3, 72, &v) {
        e.poner_borde(formas[i].0);
    }
    let c = e.borde_color;
    if c != ColorBorde::Arcoiris {
        color(ui, ac, e, de, "Color del borde", |e| &mut e.borde);
    }
    if c == ColorBorde::Degradado {
        color(ui, ac, e, de, "Segundo color", |e| &mut e.borde_final);
    }
    ui.deslizador("Opacidad del borde", &mut e.borde_opacidad, 0, 100, " %");
    if c != ColorBorde::Uno {
        ui.interruptor("En movimiento", "", &mut e.borde_mueve);
        if e.borde_mueve {
            ui.segmentos("Velocidad", &mut e.borde_ritmo, &[(Ritmo::Lento, "Lenta"), (Ritmo::Normal, "Normal"), (Ritmo::Rapido, "Rápida")]);
        }
    }
}

fn estilo(ui: &mut Ui, e: &mut Estilo, de: Option<u32>, iconos: bool, ac: &mut Vec<Accion>) {
    ui.titulo("Fondo");
    color(ui, ac, e, de, "Color", |e| &mut e.fondo);
    ui.interruptor("Degradado", "", &mut e.degradado);
    if e.degradado {
        color(ui, ac, e, de, "Color final", |e| &mut e.fondo_final);
        ui.segmentos("Dirección", &mut e.hacia, &[(Hacia::Abajo, "Hacia abajo"), (Hacia::Derecha, "De lado"), (Hacia::Diagonal, "En diagonal")]);
    }
    ui.deslizador("Opacidad", &mut e.opacidad, 0, 100, " %");
    ui.deslizador("Opacidad sin el ratón", &mut e.reposo, 10, 100, " %");
    ui.deslizador("Esquinas", &mut e.redondeo, 0, 40, "");
    el_borde(ui, e, de, ac);

    ui.titulo("Título");
    ui.interruptor("Mostrar título", "Sin él, el contenedor se mueve arrastrando una zona vacía.", &mut e.titulo_visible);
    if e.titulo_visible {
        color(ui, ac, e, de, "Color del título", |e| &mut e.titulo_color);
        ui.deslizador("Tamaño", &mut e.titulo_tamano, 8, 32, "");
        ui.segmentos("Alineación", &mut e.titulo_alineacion, &[(Alineacion::Izquierda, "Izquierda"), (Alineacion::Centro, "Centro"), (Alineacion::Derecha, "Derecha")]);
        ui.interruptor("Negrita", "", &mut e.titulo_negrita);
        color(ui, ac, e, de, "Fondo del título", |e| &mut e.titulo_fondo);
        ui.deslizador("Opacidad del título", &mut e.titulo_opacidad, 0, 100, " %");
    }

    if iconos {
        ui.titulo("Iconos");
        ui.opciones("ver como", &mut e.vista, &[(Vista::Cuadricula, "Cuadrícula"), (Vista::Lista, "Lista")]);
        ui.interruptor("Mismo tamaño que en Windows", "", &mut e.icono_de_windows);
        let antes = e.icono;
        ui.deslizador("Tamaño de icono", &mut e.icono, 16, 160, "");
        if e.icono != antes {
            e.icono_de_windows = false;
        }
        ui.deslizador("Separación", &mut e.separacion, 0, 40, "");
    }

    ui.titulo("Texto");
    if ui.campo("Fuente", &e.fuente, "").is_some() {
        ac.push(Accion::Fuente(de));
    }
    if iconos && e.vista == Vista::Cuadricula {
        ui.interruptor("Mostrar nombres", "", &mut e.nombres);
        if e.nombres {
            ui.segmentos("Líneas del nombre", &mut e.lineas, &[(1, "Una"), (2, "Dos")]);
        }
    }
    color(ui, ac, e, de, "Color del texto", |e| &mut e.texto_color);
    ui.deslizador("Tamaño del texto", &mut e.texto_tamano, 7, 24, "");
    ui.interruptor("Sombra", "", &mut e.texto_sombra);
}

fn comportamiento(ui: &mut Ui, cfg: &mut Config, ok: &[bool; 5], ac: &mut Vec<Accion>) {
    let m = &mut cfg.privado;
    let g = &mut cfg.general;
    ui.titulo("Comportamiento");
    ui.titulo("Escritorio");
    ui.interruptor("Ocultar los iconos de Windows", "Vuelven a aparecer al salir de Desktyle.", &mut g.ocultar_iconos);
    ui.interruptor("Abrir con un solo clic", "", &mut g.un_clic);
    ui.interruptor("Doble clic en el fondo para ocultar", "", &mut g.doble_clic_fondo);
    ui.interruptor("Iniciar con Windows", "", &mut g.iniciar_con_windows);
    ui.titulo("Colocación");
    ui.interruptor("Imán", "", &mut g.iman);
    ui.deslizador("Separación", &mut g.hueco, 0, 40, " px");
    if ui.botones(&[("Alinear todo", true)]).is_some() {
        ac.push(Accion::Alinear);
    }
    ui.interruptor("Bloquear posiciones", "", &mut g.bloquear);
    ui.titulo("Modo privado");
    ui.interruptor("Tapar lo que hay en los contenedores", "", &mut m.activo);
    ui.segmentos("Qué se tapa", &mut m.que, &[(Tapar::Todo, "Iconos y nombres"), (Tapar::Nombres, "Solo nombres"), (Tapar::Capturas, "Solo para los demás")]);
    if m.que == Tapar::Capturas {
        ui.nota("Tú las sigues viendo; al compartir pantalla o hacer capturas no salen. Pruébalo antes de fiarte.");
    } else {
        ui.interruptor("Destapar al pasar el ratón", "", &mut m.al_pasar);
    }
    ui.titulo("Atajos de teclado");
    for (i, t, v) in [(0, "Ocultar o mostrar", &g.atajo_ocultar), (1, "Traer al frente", &g.atajo_frente), (2, "Siguiente escena", &g.atajo_escena), (4, "Modo privado", &m.atajo)] {
        if let Some(r) = ui.campo(t, v, "Sin atajo") {
            ac.push(Accion::Atajo(i, r));
        }
        if !ok[i] {
            ui.nota("Otro programa usa este atajo. Prueba otro.");
        }
    }
    ui.nota("Escríbelos como «Ctrl+Alt+H». Vacío para no usar ninguno.");
}

fn eleccion(ui: &mut Ui, por_fila: i32, alto: i32, v: &[(&str, bool, Imagen)]) -> Option<usize> {
    rejilla(ui, por_fila, alto, v, 190)
}

fn una_de(ui: &mut Ui, por_fila: i32, alto: i32, v: &[(&str, bool, Imagen)]) -> Option<usize> {
    rejilla(ui, por_fila, alto, v, 255)
}

fn rejilla(ui: &mut Ui, por_fila: i32, alto: i32, v: &[(&str, bool, Imagen)], sin_poner: u8) -> Option<usize> {
    let w = (ui.w - 12 * (por_fila - 1)) / por_fila;
    let (y0, sal) = (ui.y, ui.sal);
    let mut sale = None;
    for (i, (nombre, puesta, img)) in v.iter().enumerate() {
        let (c, f) = (i as i32 % por_fila, i as i32 / por_fila);
        let (x, y) = (ui.x + c * (w + 12), y0 + f * (alto + 34));
        ui.sal = sal ^ (i as u64 + 1) << 20;
        let r = ui.r(x, y, w, alto);
        if ui.zona(nombre, r) {
            sale = Some(i);
        }
        if r.aba() < ui.ventana.y || r.y > ui.ventana.aba() {
            continue;
        }
        let radio = 10. * ui.s;
        ui.l.paisaje(r, radio, ui.p.acento);
        ui.l.imagen(img, r.x + (r.w - img.w) / 2, r.y + (r.h - img.h) / 2, if *puesta { 255 } else { sin_poner });
        if *puesta || ui.raton_en(r) {
            ui.l.contorno(r, radio, if *puesta { 3. } else { 1.5 } * ui.s, ui.p.acento, if *puesta { 255 } else { 160 });
        }
        if *puesta {
            let (cx, cy, k) = (r.der() as f32 - 14. * ui.s, r.y as f32 + 14. * ui.s, ui.s);
            ui.l.circulo(cx as i32, cy as i32, esc(9, k), ui.p.acento, 255);
            ui.l.trazo(&[(cx - 4. * k, cy), (cx - k, cy + 3. * k), (cx + 4. * k, cy - 3. * k)], 1.8 * k, |_| ui.p.acento.contraste(), 255);
        }
        let z = ui.r(x, y + alto + 4, w, 20);
        ui.escribir(nombre, z, DETALLE, if *puesta { ui.p.texto } else { ui.p.tenue }, *puesta, Alineacion::Centro);
    }
    ui.sal = sal;
    ui.y = y0 + (v.len() as i32 + por_fila - 1) / por_fila * (alto + 34) + 4;
    sale
}

fn dibujo(w: i32, h: i32, pinta: impl FnOnce(&mut Lienzo, Rect)) -> Imagen {
    let mut img = Imagen { w, h, px: vec![0; (w * h) as usize] };
    pinta(&mut Lienzo::nuevo(w, h, &mut img.px), Rect::new(0, 0, w, h));
    img
}

fn colores(ui: &mut Ui, cfg: &mut Config, suyos: &str, cual: fn(&mut Config) -> &mut bool, aspecto: fn(&Config) -> Estilo) {
    let (k, antes) = (ui.s, *cual(cfg));
    ui.titulo("Colores");
    let v = [(false, t(suyos)), (true, t("De mis contenedores"))].map(|(de, nombre)| {
        *cual(cfg) = de;
        let e = aspecto(cfg);
        let img = dibujo(esc(210, k), esc(46, k), |l, r| {
            panel::marco(l, r, &e, k, false);
            let s = |v| esc(v, k);
            for (i, c) in [e.acento, e.texto_color, e.texto_color].into_iter().enumerate() {
                l.caja(Rect::new(s(14 + 30 * i as i32), s(12), s(22), s(22)), 6. * k, c, if i == 0 { 255 } else { 110 });
            }
            l.caja(Rect::new(s(116), s(15), s(74), s(5)), 2.5 * k, e.texto_color, 230);
            l.caja(Rect::new(s(116), s(26), s(48), s(5)), 2.5 * k, e.texto_color, 120);
        });
        (nombre, de == antes, img)
    });
    *cual(cfg) = una_de(ui, 2, 72, &v).map_or(antes, |i| i == 1);
}

fn nombre_de_app(app: &str) -> Option<String> {
    thread_local!(static SABIDOS: std::cell::RefCell<std::collections::HashMap<String, Option<String>>> = Default::default());
    SABIDOS.with_borrow_mut(|v| v.entry(app.into()).or_insert_with(|| super::dock::nombre_de(&format!("shell:AppsFolder\\{app}"))).clone())
}

fn emergentes(ui: &mut Ui, cfg: &mut Config, ejemplo: &mut Datos, ac: &mut Vec<Accion>) {
    ui.titulo("Paneles emergentes");
    let por_fila = if ui.w < 520 { 2 } else { 3 };
    let k = ui.s * ((ui.w - 12 * (por_fila - 1)) / por_fila - 18) as f32 / 400.;
    let mut v = vec![
        (t("Canción"), cfg.emergente.musica, super::emergente::muestra(ui.t, cfg, k, false, ejemplo)),
        (t("Volumen"), cfg.emergente.volumen, super::emergente::muestra(ui.t, cfg, k, true, ejemplo)),
    ];
    let nombres = ["Notificaciones", "Mayúsculas y números", "Brillo", "Cargador y batería", "Memorias USB", "Internet", "Bluetooth"];
    let puestos = cfg.emergente.avisos.todos().map(|x| *x);
    for ((n, si), a) in nombres.into_iter().zip(puestos).zip(super::avisos::ejemplos()) {
        v.push((t(n), si, super::avisos::muestra(ui.t, cfg, k, &a)));
    }
    let e = &mut cfg.emergente;
    match eleccion(ui, por_fila, 92, &v) {
        Some(0) => e.musica = !e.musica,
        Some(1) => e.volumen = !e.volumen,
        Some(i) => {
            let todos = e.avisos.todos();
            *todos[i - 2] = !*todos[i - 2];
        }
        None => {}
    }
    if ui.botones(&[("Probar", true)]).is_some() {
        ac.push(Accion::ProbarEmergente);
    }
    let a = &mut e.avisos;
    if a.notificaciones {
        ui.titulo("Notificaciones");
        ui.nota("Con clic derecho en una, su app vuelve al aviso de Windows.");
        if super::avisos::sin_permiso() {
            ui.nota("Permite leer las notificaciones en Privacidad > Notificaciones.");
            if ui.botones(&[("Abrir Privacidad", true)]).is_some() {
                ac.push(Accion::PermisoDeAvisos);
            }
        }
        let mut fuera = None;
        for (i, app) in a.de_windows.iter().enumerate() {
            let (Some(nombre), mut suya) = (nombre_de_app(app), true) else { continue };
            if ui.interruptor(&tf("{}: con el aviso de Windows", &[&nombre]), "", &mut suya) {
                fuera = Some(i);
            }
        }
        if let Some(i) = fuera {
            a.de_windows.remove(i);
        }
    }
    if a.teclas {
        ui.titulo("Mayúsculas y números");
        ui.sal ^= 1 << 42;
        let k = &mut a.de_teclas;
        if k.sitio.is_none() {
            ui.segmentos("Borde de la pantalla", &mut k.abajo, &[(false, "Arriba"), (true, "Abajo")]);
            ui.segmentos("Lado", &mut k.lado, &[(Alineacion::Izquierda, "Izquierda"), (Alineacion::Centro, "Centro"), (Alineacion::Derecha, "Derecha")]);
        }
        ui.deslizador("Tamaño", &mut k.tamano, 70, 160, " %");
        ui.deslizador("Tiempo a la vista", &mut k.segundos, 1, 15, " s");
        ui.sal ^= 1 << 42;
    }
    if a.otros() && a.sitio.is_none() {
        ui.titulo("Sitio de los avisos");
        ui.sal ^= 1 << 41;
        ui.segmentos("Borde de la pantalla", &mut a.abajo, &[(false, "Arriba"), (true, "Abajo")]);
        ui.segmentos("Lado", &mut a.lado, &[(Alineacion::Izquierda, "Izquierda"), (Alineacion::Centro, "Centro"), (Alineacion::Derecha, "Derecha")]);
        ui.sal ^= 1 << 41;
    }
    ui.titulo("Sitio");
    if e.sitios.is_some() {
        match ui.botones(&[("Personalizar posición", true), ("Volver al borde de la pantalla", false)]) {
            Some(0) => ac.push(Accion::ColocarEmergentes),
            Some(_) => e.sin_sitios(),
            None => {}
        }
    } else {
        ui.segmentos("Borde de la pantalla", &mut e.abajo, &[(false, "Arriba"), (true, "Abajo")]);
        ui.segmentos("Lado", &mut e.lado, &[(Alineacion::Izquierda, "Izquierda"), (Alineacion::Centro, "Centro"), (Alineacion::Derecha, "Derecha")]);
        if ui.botones(&[("Personalizar posición", true)]).is_some() {
            ac.push(Accion::ColocarEmergentes);
        }
    }
    ui.titulo("X para cerrar");
    ui.opciones("se ve", &mut e.cruz, &[(Cruz::Siempre, "Siempre"), (Cruz::AlPasar, "Al pasar el ratón"), (Cruz::Nunca, "Nunca")]);
    if e.cruz != Cruz::Nunca {
        ui.segmentos("Lado de la X", &mut e.cruz_izquierda, &[(false, "Derecha"), (true, "Izquierda")]);
        ui.deslizador("Tamaño de la X", &mut e.cruz_tamano, 6, 18, " px");
        ui.deslizador("Cuánto se nota", &mut e.cruz_fuerza, 10, 100, " %");
    } else {
        ui.nota("Un clic en cualquier parte vacía del panel lo cierra.");
    }
    ui.titulo("Aspecto");
    ui.deslizador("Tamaño", &mut e.tamano, 70, 160, " %");
    ui.deslizador("Tiempo a la vista", &mut e.segundos, 1, 15, " s");
    colores(ui, cfg, "De esta ventana", |c| &mut c.emergente.como_parcelas, super::emergente::estilo);
}

fn barra_de_windows(ui: &mut Ui) {
    use super::barra_windows as suya;
    ui.titulo("La barra de Windows");
    if let Some(antes) = suya::centrada() {
        let mut v = antes;
        if ui.interruptor("Centrar los iconos", "", &mut v) {
            suya::centrar(v);
        }
    } else {
        ui.nota("Esta barra no deja centrar los iconos desde aquí.");
    }
    let mut formas = vec![(0, "Oculto"), (1, "Icono"), (2, "Cuadro")];
    if suya::admite_texto() {
        formas.push((3, "Con texto"));
    }
    let antes = suya::buscador();
    let mut v = antes;
    ui.segmentos("Buscador", &mut v, &formas);
    if v != antes {
        suya::poner_buscador(v);
    }
    let mut v = suya::vista_de_tareas();
    if ui.interruptor("Botón Vista de tareas", "", &mut v) {
        suya::poner_vista_de_tareas(v);
    }
    ui.nota("Ajustes de Windows: siguen aunque cierres Desktyle.");
}

fn boton_inicio(ui: &mut Ui, b: &mut BotonInicio, propia: bool, acento: Color, ac: &mut Vec<Accion>) {
    ui.titulo("Botón de Inicio");
    ui.interruptor("Cambiar el icono de Windows", "", &mut b.activo);
    if !b.activo {
        return;
    }
    let color = match acento.azul() {
        _ if !b.del_tema => b.color,
        Some(_) if propia => ui.p.texto,
        _ => acento.toque(),
    };
    let (por_fila, hueco, h) = (6, 10, 58);
    let w = (ui.w - hueco * (por_fila - 1)) / por_fila;
    let y0 = ui.y;
    for (i, (icono, nombre)) in crate::boton::ICONOS.into_iter().enumerate() {
        let (c, f) = (i as i32 % por_fila, i as i32 / por_fila);
        let (x, y) = (ui.x + c * (w + hueco), y0 + f * (h + 26));
        let r = ui.r(x, y, w, h);
        if ui.zona(nombre, r) {
            if icono == IconoInicio::Archivo {
                ac.push(Accion::IconoDeInicio);
            } else {
                b.icono = icono;
            }
        }
        let (puesto, radio) = (b.icono == icono, 10. * ui.s);
        ui.l.caja(r, radio, ui.p.control, 255);
        let lado = esc(26, ui.s);
        crate::boton::dibujar(&mut ui.l, Rect::new(r.x + (r.w - lado) / 2, r.y + (r.h - lado) / 2, lado, lado), icono, color, ui.p.texto);
        if puesto || ui.raton_en(r) {
            ui.l.contorno(r, radio, 2. * ui.s, ui.p.acento, if puesto { 255 } else { 130 });
        }
        let r = ui.r(x, y + h + 2, w, 20);
        ui.escribir(idioma::t(nombre), r, DETALLE, if puesto { ui.p.texto } else { ui.p.tenue }, puesto, Alineacion::Centro);
    }
    ui.y = y0 + 2 * (h + 26) + 6;
    let suyo = b.icono == IconoInicio::Archivo;
    if suyo {
        if ui.campo("Archivo", corto(&b.archivo), "Ninguno").is_some() {
            ac.push(Accion::IconoDeInicio);
        }
        ui.nota("PNG, ICO o JPG. Mejor un PNG cuadrado y transparente.");
        if crate::boton::se_puede_pintar(&b.archivo) {
            ui.interruptor("Pintarlo de un color", "", &mut b.pintar);
        }
    }
    if !suyo || (b.pintar && crate::boton::se_puede_pintar(&b.archivo)) {
        ui.segmentos("Color del icono", &mut b.del_tema, &[(true, "El del tema"), (false, "Otro")]);
        if !b.del_tema {
            if let Some(r) = ui.color("Color", &mut b.color) {
                ac.push(Accion::ColorSuelto(10, r));
            }
        }
    }
    if propia {
        return;
    }
    ui.deslizador("Tamaño", &mut b.tamano, 14, 30, " px");
    if ui.interruptor("Solo Inicio a la izquierda", "Abre el menú de Desktyle.", &mut b.izquierda) && b.izquierda {
        ac.push(Accion::MenuALaIzquierda);
    }
    if b.izquierda {
        ui.nota("Queda un hueco donde estaba el de Windows.");
        if super::barra_windows::tiempo() {
            ui.nota("Si el tiempo de Windows ocupa la esquina, apaga «Widgets» en la configuración de la barra.");
            if ui.botones(&[("Abrir la configuración de la barra", false)]).is_some() {
                ac.push(Accion::AjustesDeLaBarra);
            }
        }
    }
    if super::dentro::posible() {
        ui.interruptor("Modo avanzado (de prueba)", "Quita de verdad el icono de Windows y el hueco del centro.", &mut b.avanzado);
        if b.avanzado {
            ui.nota("Carga un módulo dentro del Explorador de Windows. Un antivirus puede avisar y una actualización puede desactivarlo. Si falla, se apaga solo.");
        }
        return;
    }
    ui.nota("Solo se ve en la barra principal y en horizontal.");
}

fn tareas(ui: &mut Ui, cfg: &mut Config, animaciones: bool, fallo: Option<&'static str>, ac: &mut Vec<Accion>) {
    let mut propio = cfg.inicio_propio();
    let k = &mut cfg.tareas;
    ui.titulo("Barra al estilo de Windows 10");
    ui.interruptor("Usar la barra de Desktyle", "Esconde la de Windows. Al apagarla o cerrar Desktyle, vuelve la tuya.", &mut k.activo);
    if !k.activo {
        return;
    }
    if let Some(f) = fallo {
        ui.nota(f);
    }
    ui.titulo("Fondo de la barra");
    let mut n = [Tareas::SOLIDA, 55, 0].into_iter().position(|v| v == k.opacidad);
    let antes = n;
    ui.opciones("fondo de la barra", &mut n, &[(Some(0), "Sólido"), (Some(1), "Translúcido"), (Some(2), "Transparente")]);
    if let Some(i) = n.filter(|_| n != antes) {
        k.opacidad = [Tareas::SOLIDA, 55, 0][i];
    }
    ui.deslizador("Opacidad", &mut k.opacidad, 0, 100, " %");
    colores(ui, cfg, "De esta barra", |c| &mut c.tareas.como_parcelas, super::tareas::muestra);
    let k = &mut cfg.tareas;
    if !k.como_parcelas {
        ui.segmentos("Color del fondo", &mut k.color_propio, &[(false, "El de Windows"), (true, "Otro")]);
        if k.color_propio {
            if let Some(r) = ui.color("Fondo", &mut k.color) {
                ac.push(Accion::ColorSuelto(30, r));
            }
        }
        ui.segmentos("Texto y símbolos", &mut k.letras, &[(Letras::Auto, "Automático"), (Letras::Claras, "Claros"), (Letras::Oscuras, "Oscuros")]);
    }
    ui.segmentos("Línea de los abiertos", &mut k.linea_propia, &[(false, "La del tema"), (true, "Otra")]);
    if k.linea_propia {
        if let Some(r) = ui.color("Línea", &mut k.linea) {
            ac.push(Accion::ColorSuelto(31, r));
        }
    }
    ui.titulo("Iconos");
    ui.segmentos("Programas", &mut k.centrados, &[(false, "A la izquierda"), (true, "En el centro")]);
    if k.centrados {
        ui.interruptor("Inicio en la esquina", "", &mut k.inicio_aparte);
    }
    ui.segmentos("Inicio abre", &mut propio, &[(false, "El de Windows"), (true, "El de Desktyle")]);
    ui.segmentos("Ventanas abiertas", &mut k.nombres, &[(false, "Solo el icono"), (true, "Con su título")]);
    ui.interruptor("Miniaturas de las ventanas", "", &mut k.miniaturas);
    if animaciones {
        ui.interruptor("Animaciones de los botones", "", &mut k.animada);
    }
    if !k.nombres {
        ui.interruptor("Botón apilado con varias ventanas", "", &mut k.apilados);
    }
    ui.deslizador("Tamaño de los iconos", &mut k.icono, 16, 40, " px");
    ui.deslizador("Espacio para cada icono", &mut k.entre, 36, 80, " px");
    ui.titulo("Botones");
    let (e, s) = (Estilo { borde_grosor: 0, redondeo: 4, ..super::tareas::muestra(cfg) }, ui.s);
    let k = &mut cfg.tareas;
    let piezas = [
        ("Botón Buscar", "\u{E721}", &mut k.buscar),
        ("Botón Vista de tareas", "\u{E7C4}", &mut k.vista),
        ("Segundos en el reloj", "10:24:36", &mut k.segundos),
        ("Bluetooth", "\u{E702}", &mut k.bluetooth),
        ("Idioma del teclado", t("ESP"), &mut k.idioma),
        ("Centro de notificaciones", "\u{E91C}", &mut k.centro),
        ("Enseñar el escritorio", "", &mut k.escritorio),
    ];
    let v: Vec<_> = piezas
        .iter()
        .map(|(n, signo, si)| {
            let glifo = signo.chars().count() == 1;
            let tipo = Tipo { familia: if glifo { super::tareas::SIGNOS } else { super::ui::LETRA }, px: esc(if glifo { 17 } else { 13 }, s), negrita: false, color: e.texto_color, alfa: 255, alin: Alineacion::Centro, varias: false, sombra: false };
            let img = dibujo(esc(96, s), esc(38, s), |l, r| {
                panel::marco(l, r, &e, s, false);
                ui.t.dibujar(l, signo, r, &tipo);
                if signo.is_empty() {
                    l.caja(Rect::new(r.der() - esc(10, s), r.h / 5, esc(1, s).max(1), r.h * 3 / 5), 0., e.texto_color, 150);
                }
            });
            (t(n), **si, img)
        })
        .collect();
    let por_fila = if ui.w < 600 { 3 } else { 4 };
    if let Some(i) = eleccion(ui, por_fila, 62, &v) {
        let si = piezas.into_iter().nth(i);
        si.into_iter().for_each(|p| *p.2 = !*p.2);
    }
    ui.nota("Por ahora la barra sale solo en la pantalla principal.");
    if propio != cfg.inicio_propio() {
        if propio && !cfg.inicio.activo {
            cfg.usar_inicio(true);
        }
        cfg.tareas.menu_propio = propio;
    }
}

fn barra(ui: &mut Ui, cfg: &mut Config, ejemplo: &mut Datos, ac: &mut Vec<Accion>) {
    use crate::barra::Pieza;
    let (propia, acento, k) = (cfg.tareas.activo, cfg.estilo.acento, ui.s);
    if !propia {
        barra_de_windows(ui);
    }
    boton_inicio(ui, &mut cfg.barra.boton, propia, acento, ac);
    ui.titulo("Información en la barra");
    ui.interruptor("Enseñar en la barra", "", &mut cfg.barra.activa);
    if !cfg.barra.activa {
        return;
    }
    ui.titulo("Qué enseña");
    let (e, b) = (Estilo { borde_grosor: 0, ..super::barra::aspecto(cfg) }, &mut cfg.barra);
    let piezas = [
        ("Lo que suena", Pieza::Musica, 180, &mut b.musica),
        ("CPU y memoria", Pieza::Equipo, 92, &mut b.equipo),
        ("Velocidad de la red", Pieza::Red, 92, &mut b.red),
        ("Correos sin leer", Pieza::Correo, 58, &mut b.correo),
        ("Batería de los aparatos Bluetooth", Pieza::Pilas, 180, &mut b.pilas),
    ];
    let v: Vec<_> = piezas
        .iter()
        .map(|(n, p, w, si)| {
            let img = dibujo(esc(w + 12, k), esc(44, k), |l, r| {
                panel::marco(l, r, &e, k, false);
                widgets::barra(l, ui.t, &e, &[(*p, Rect::new(esc(6, k), esc(2, k), esc(*w, k), esc(40, k)))], k, ejemplo, None);
            });
            (t(n), **si, img)
        })
        .collect();
    if let Some(i) = eleccion(ui, if ui.w < 600 { 2 } else { 3 }, 72, &v) {
        piezas.into_iter().nth(i).into_iter().for_each(|p| *p.3 = !*p.3);
    }
    if b.correo {
        ui.nota("Usa la cuenta del widget Correo.");
    }
    ui.titulo("Aspecto");
    ui.nota("Arrastra cada uno en la barra para cambiarlo de sitio.");
    ui.segmentos("Lado", &mut b.lado, &[(Alineacion::Izquierda, "Izquierda"), (Alineacion::Derecha, "Derecha")]);
    if b.musica {
        ui.deslizador("Ancho de la canción", &mut b.ancho, 150, 420, " px");
    }
    colores(ui, cfg, "De la barra", |c| &mut c.barra.como_parcelas, super::barra::aspecto);
}

fn menu_de_inicio(ui: &mut Ui, cfg: &mut Config, ok: bool, ac: &mut Vec<Accion>) {
    if let Some(mut v) = super::barra_windows::recomendado() {
        ui.titulo("El menú de Windows");
        if ui.interruptor("Mostrar «Recomendado»", "", &mut v) {
            super::barra_windows::poner_recomendado(v);
        }
        ui.nota("Ajuste de Windows: sigue aunque cierres Desktyle. Si no cambia nada, actualiza Windows.");
    }
    ui.titulo("El menú de Desktyle");
    let mut activo = cfg.inicio.activo;
    ui.interruptor("Usar el menú de Desktyle", "", &mut activo);
    if activo != cfg.inicio.activo {
        cfg.usar_inicio(activo);
    }
    if !activo {
        return;
    }
    let i = &mut cfg.inicio;
    if let Some(r) = ui.campo("Atajo", &i.atajo, "Sin atajo") {
        ac.push(Accion::Atajo(3, r));
    }
    if !ok {
        ui.nota("Otro programa usa este atajo. Prueba otro.");
    }
    if cfg.tareas.activo {
        ui.interruptor("Abrirlo con Inicio y la tecla Windows", "", &mut cfg.tareas.menu_propio);
    }
    if ui.botones(&[("Abrirlo ahora", true)]).is_some() {
        ac.push(Accion::AbrirInicio);
    }
    ui.interruptor("Botón en la barra de tareas", "Activa también la tira de Desktyle en la barra.", &mut cfg.barra.activa);
    ui.titulo("Contenido");
    ui.interruptor("Últimas usadas", "", &mut i.frecuentes);
    ui.interruptor("Buscar opciones de Windows", "", &mut i.opciones);
    ui.titulo("Teléfono");
    ui.interruptor("Enseñar el teléfono al lado", "Con los datos de Enlace Móvil.", &mut i.movil);
    if i.movil {
        ui.segmentos("Lado del teléfono", &mut i.movil_izquierda, &[(true, "Izquierda"), (false, "Derecha")]);
        ui.interruptor("Avisos recientes", "", &mut i.movil_avisos);
    }
    ui.titulo("Lado");
    let lados = [(Alineacion::Izquierda, t("Izquierda")), (Alineacion::Centro, t("Centro")), (Alineacion::Derecha, t("Derecha"))];
    let (k, p, ancho) = (ui.s, ui.p, (ui.w - 24) / 3);
    let v = lados.map(|(l, n)| {
        let img = dibujo(esc(ancho, k), esc(84, k), |lz, r| {
            let (w, h, barra) = (r.w * 3 / 10, r.h * 6 / 10, esc(9, k));
            let x = match l {
                Alineacion::Izquierda => esc(6, k),
                Alineacion::Centro => (r.w - w) / 2,
                Alineacion::Derecha => r.w - w - esc(6, k),
            };
            let antes = lz.recortar(Rect::new(0, r.h - barra, r.w, barra));
            lz.caja(r, 10. * k, Color(16, 18, 26), 235);
            lz.recorte = antes;
            lz.caja(Rect::new(x, r.h - barra - h - esc(4, k), w, h), 5. * k, p.acento, 255);
        });
        (n, i.lado == l, img)
    });
    if let Some(n) = una_de(ui, 3, 84, &v) {
        i.lado = lados[n].0;
    }
    ui.titulo("Medidas");
    ui.deslizador("Columnas", &mut i.columnas, 3, 10, "");
    ui.deslizador("Tamaño de los iconos", &mut i.icono, 24, 72, " px");
    ui.deslizador("Alto", &mut i.alto, 380, 1000, " px");
    colores(ui, cfg, "De esta ventana", |c| &mut c.inicio.como_parcelas, super::inicio::estilo);
}

fn dock(ui: &mut Ui, cfg: &mut Config, ac: &mut Vec<Accion>) {
    let d = &mut cfg.dock;
    ui.titulo("Dock");
    ui.interruptor("Usar el dock", "", &mut d.activo);
    if !d.activo {
        return;
    }
    ui.titulo("Contenido");
    ui.interruptor("Enseñar los programas abiertos", "", &mut d.abiertos);
    ui.interruptor("Nombres al pasar por encima", "", &mut d.nombres);
    if ui.botones(&[("Traer los de la barra de tareas", false)]).is_some() {
        ac.push(Accion::TraerFijados);
    }
    ui.titulo("Sitio");
    let orillas = [(Orilla::Abajo, t("Abajo")), (Orilla::Arriba, t("Arriba")), (Orilla::Izquierda, t("Izquierda")), (Orilla::Derecha, t("Derecha"))];
    let (k, p, por_fila) = (ui.s, ui.p, if ui.w < 520 { 2 } else { 4 });
    let ancho = (ui.w - 12 * (por_fila - 1)) / por_fila;
    let v = orillas.map(|(o, n)| {
        let img = dibujo(esc(ancho, k), esc(76, k), |l, r| {
            let (largo, fino, aire) = (esc(48, k), esc(12, k), esc(6, k));
            let (x, y) = ((r.w - largo) / 2, (r.h - largo) / 2);
            let z = match o {
                Orilla::Abajo => Rect::new(x, r.h - fino - aire, largo, fino),
                Orilla::Arriba => Rect::new(x, aire, largo, fino),
                Orilla::Izquierda => Rect::new(aire, y, fino, largo),
                Orilla::Derecha => Rect::new(r.w - fino - aire, y, fino, largo),
            };
            l.caja(z, 4. * k, p.fondo, 235);
            for i in 0..3 {
                let (lado, n) = (esc(6, k), esc(9 + 12 * i, k));
                let (x, y) = if z.w > z.h { (z.x + n, z.y + (fino - lado) / 2) } else { (z.x + (fino - lado) / 2, z.y + n) };
                l.caja(Rect::new(x, y, lado, lado), 2. * k, p.acento, 255);
            }
        });
        (n, d.orilla == o, img)
    });
    if let Some(i) = una_de(ui, por_fila, 76, &v) {
        d.orilla = orillas[i].0;
    }
    let mut fijo = d.esconder == Esconder::Nunca;
    if ui.interruptor("Siempre abierto", "", &mut fijo) {
        d.esconder = if fijo { Esconder::Nunca } else { Esconder::Tapado };
    }
    if !fijo {
        ui.segmentos("Esconderse", &mut d.esconder, &[(Esconder::Tapado, "Si estorba"), (Esconder::Siempre, "Siempre")]);
        ui.nota("«Si estorba» lo aparta cuando la ventana que usas llega hasta él.");
    }
    ui.interruptor("Ocultar la barra de tareas", "Vuelve sola al apagar el dock o al cerrar Desktyle.", &mut d.sin_barra);
    if d.sin_barra && d.fijados.is_empty() {
        ui.nota("Para esconderla, fija antes algún programa en el dock.");
    }
    ui.deslizador("Distancia al borde", &mut d.margen, 0, 80, " px");
    ui.titulo("Aspecto");
    ui.deslizador("Tamaño de los iconos", &mut d.icono, 20, 128, " px");
    ui.deslizador("Al pasar por encima", &mut d.aumento, 100, 250, " %");
    ui.deslizador("Espacio entre iconos", &mut d.entre, 0, 40, " px");
    colores(ui, cfg, "De esta ventana", |c| &mut c.dock.como_parcelas, super::dock::estilo);
}

fn rejilla_del_raton(ui: &mut Ui, por_fila: i32, flecha: &Imagen, t: f32, v: &[(&str, bool, EfectoClic, Estela)]) -> (Option<usize>, bool) {
    const ALTO: i32 = 84;
    let w = (ui.w - 12 * (por_fila - 1)) / por_fila;
    let (y0, sal, k, acento) = (ui.y, ui.sal, ui.s, ui.p.acento);
    let (mut sale, mut viva) = (None, false);
    for (i, (nombre, puesta, clic, estela)) in v.iter().enumerate() {
        let (x, y) = (ui.x + i as i32 % por_fila * (w + 12), y0 + i as i32 / por_fila * (ALTO + 34));
        ui.sal = sal ^ (i as u64 + 1) << 20;
        let r = ui.r(x, y, w, ALTO);
        if ui.zona(nombre, r) {
            sale = Some(i);
        }
        if r.aba() < ui.ventana.y || r.y > ui.ventana.aba() {
            continue;
        }
        let radio = 10. * k;
        let pinta = |l: &mut Lienzo, r: Rect, t: f32| {
            l.paisaje(r, radio, acento);
            let antes = l.recortar(r);
            let img = dibujo(r.w, r.h, |l, r| {
                let (x, y) = crate::estela::muestra(l, r, clic, estela, k, t);
                l.imagen(flecha, x as i32, y as i32, 255);
            });
            l.imagen(&img, r.x, r.y, 255);
            l.recorte = antes;
        };
        let encima = ui.raton_en(r);
        if encima {
            pinta(&mut ui.l, r, t);
            viva = true;
        } else {
            let id = super::ui::huella(2, &format!("{clic:?}{estela:?}{}", flecha.px.iter().fold(0u64, |a, p| a.wrapping_mul(31).wrapping_add(*p as u64))));
            ui.vista(id, r, |l, r| pinta(l, r, crate::estela::mejor_momento(clic)));
        }
        if *puesta || encima {
            ui.l.contorno(r, radio, if *puesta { 3. } else { 1.5 } * k, acento, if *puesta { 255 } else { 160 });
        }
        let z = ui.r(x, y + ALTO + 4, w, 20);
        ui.escribir(nombre, z, DETALLE, if *puesta { ui.p.texto } else { ui.p.tenue }, *puesta, Alineacion::Centro);
    }
    ui.sal = sal;
    ui.y = y0 + (v.len() as i32 + por_fila - 1) / por_fila * (ALTO + 34) + 4;
    (sale, viva)
}

fn tinta(ui: &mut Ui, v: &mut Tinta, base: u8, ac: &mut Vec<Accion>) {
    ui.segmentos("Colores", &mut v.colores, &[(Colorido::Uno, "Uno"), (Colorido::Dos, "Dos"), (Colorido::Varios, "Varios")]);
    let mut uno = |ui: &mut Ui, n: &str, c: &mut Color, i: u8| {
        if let Some(r) = ui.color(n, c) {
            ac.push(Accion::ColorSuelto(base + i, r));
        }
    };
    if v.colores != Colorido::Varios {
        uno(ui, "Color", &mut v.color, 0);
        if v.colores == Colorido::Dos {
            uno(ui, "Segundo color", &mut v.segundo, 1);
        }
        return;
    }
    ui.interruptor("Un tono encima", "", &mut v.con_tono);
    if v.con_tono {
        uno(ui, "Tono", &mut v.tono, 2);
        ui.deslizador("Cuánto", &mut v.cuanto, 5, 100, " %");
    }
}

fn nombre_del_efecto<T: PartialEq>(ui: &mut Ui, formas: &[(T, &str)], cual: T) {
    let nombre = formas.iter().find(|f| f.0 == cual).map_or("", |f| f.1);
    let r = ui.r(ui.x, ui.y + 6, ui.w, 24);
    ui.escribir(idioma::t(nombre), r, CUERPO, ui.p.texto, true, Alineacion::Izquierda);
    ui.y += 34;
}

fn color_principal(ui: &mut Ui, nombre: &str, v: &mut Tinta, base: u8, ac: &mut Vec<Accion>) {
    let varios = v.colores == Colorido::Varios;
    let (c, i) = if varios { (&mut v.tono, 2) } else { (&mut v.color, 0) };
    let antes = *c;
    let codigo = ui.color(nombre, c);
    if varios && (*c != antes || codigo.is_some()) {
        v.con_tono = true;
    }
    if let Some(r) = codigo {
        ac.push(Accion::ColorSuelto(base + i, r));
    }
}

fn efectos_del_raton(ui: &mut Ui, c: &mut Cursores, flecha: &Imagen, t: f32, ac: &mut Vec<Accion>) -> bool {
    let quieto = (EfectoClic::default(), Estela::default());

    ui.titulo("Efectos del ratón");
    let hechos = crate::estela::conjuntos();
    let v: Vec<_> = hechos
        .iter()
        .enumerate()
        .map(|(i, (n, clic, estela))| {
            let puesto = if i == 0 { !c.con_efectos() } else { (c.clic.forma, c.estela.forma) == (clic.forma, estela.forma) };
            let (clic, estela) = if puesto && i > 0 { (&c.clic, &c.estela) } else { (clic, estela) };
            (idioma::t(n), puesto, clic.clone(), estela.clone())
        })
        .collect();
    let (sale, mut viva) = rejilla_del_raton(ui, 3, flecha, t, &v);
    if let Some(i) = sale.filter(|i| !v[*i].1) {
        let (_, clic, estela) = hechos[i].clone();
        c.poner_clic(clic.forma);
        c.poner_estela(estela.forma);
        if i > 0 {
            (c.clic, c.estela) = (clic, estela);
        }
    }
    ui.sal = 400;
    if hechos.iter().skip(1).any(|h| (h.1.forma, h.2.forma) == (c.clic.forma, c.estela.forma)) {
        color_principal(ui, "Color al hacer clic", &mut c.clic.tinta, 20, ac);
        color_principal(ui, "Color al mover el ratón", &mut c.estela.tinta, 23, ac);
    }
    ui.sal = 0;

    ui.titulo("Al hacer clic");
    let formas = [
        (FormaClic::Ninguno, "Ninguno"),
        (FormaClic::Circulo, "Círculo"),
        (FormaClic::Anillo, "Anillo"),
        (FormaClic::Ondas, "Ondas"),
        (FormaClic::Rayos, "Rayos"),
        (FormaClic::Chispas, "Chispas"),
        (FormaClic::Confeti, "Confeti"),
        (FormaClic::Corazones, "Corazones"),
    ];
    let v = formas.map(|(f, n)| (idioma::t(n), f == c.clic.forma, c.clic_de(f), quieto.1.clone()));
    ui.sal = 401;
    let (sale, mueve) = rejilla_del_raton(ui, 4, flecha, t, &v);
    viva |= mueve;
    if let Some(i) = sale {
        c.poner_clic(formas[i].0);
    }
    let suya = if c.clic.forma != FormaClic::Ninguno { c.clic.forma } else { c.clics.last().map_or(FormaClic::Circulo, |e| e.forma) };
    let (mut nuevo, pedidos) = (c.clic_de(suya), ac.len());
    {
        let e = &mut nuevo;
        nombre_del_efecto(ui, &formas, suya);
        tinta(ui, &mut e.tinta, 20, ac);
        ui.interruptor("También con el botón derecho", "", &mut e.derecho);
        if e.derecho && e.tinta.colores != Colorido::Varios {
            if let Some(r) = ui.color("Color del botón derecho", &mut e.color_derecho) {
                ac.push(Accion::ColorSuelto(12, r));
            }
        }
        ui.deslizador("Tamaño", &mut e.tamano, 10, 120, " px");
        ui.deslizador("Duración", &mut e.ms, 150, 2000, " ms");
        ui.deslizador("Opacidad", &mut e.opacidad, 10, 100, " %");
    }
    if nuevo != c.clic_de(suya) || ac.len() > pedidos {
        c.poner_clic(suya);
        c.clic = nuevo;
    }

    ui.sal = 0;
    ui.titulo("Al mover el ratón");
    let formas = [
        (FormaEstela::Ninguna, "Ninguno"),
        (FormaEstela::Halo, "Halo"),
        (FormaEstela::Cinta, "Cinta"),
        (FormaEstela::Arcoiris, "Arcoíris"),
        (FormaEstela::Puntos, "Puntos"),
        (FormaEstela::Chispas, "Chispas"),
        (FormaEstela::Estrellas, "Estrellas"),
        (FormaEstela::Burbujas, "Burbujas"),
    ];
    let v = formas.map(|(f, n)| (idioma::t(n), f == c.estela.forma, quieto.0.clone(), c.estela_de(f)));
    ui.sal = 402;
    let (sale, mueve) = rejilla_del_raton(ui, 4, flecha, t, &v);
    viva |= mueve;
    if let Some(i) = sale {
        c.poner_estela(formas[i].0);
    }
    let suya = if c.estela.forma != FormaEstela::Ninguna { c.estela.forma } else { c.estelas.last().map_or(FormaEstela::Halo, |e| e.forma) };
    let (mut nuevo, pedidos) = (c.estela_de(suya), ac.len());
    {
        let e = &mut nuevo;
        nombre_del_efecto(ui, &formas, suya);
        tinta(ui, &mut e.tinta, 23, ac);
        if e.forma == FormaEstela::Halo {
            ui.deslizador("Tamaño", &mut e.tamano, 10, 80, " px");
        } else {
            ui.deslizador("Tamaño", &mut e.tamano, 2, 30, " px");
            ui.deslizador("Duración", &mut e.ms, 100, 2000, " ms");
        }
        ui.deslizador("Opacidad", &mut e.opacidad, 10, 100, " %");
    }
    if nuevo != c.estela_de(suya) || ac.len() > pedidos {
        c.poner_estela(suya);
        c.estela = nuevo;
    }
    ui.sal = 0;
    viva
}

fn cursores(ui: &mut Ui, c: &mut Cursores, t: f32, ac: &mut Vec<Accion>) -> bool {
    ui.titulo("Cursores");
    ui.interruptor("Usar los cursores de Desktyle", "Algunos programas y juegos tienen los suyos y no cambian.", &mut c.activo);
    if c.activo {
        puntero(ui, c, ac);
    }
    let flecha = crate::cursores::dibujar(Cual::Flecha, c, esc(22, ui.s), 0);
    let viva = efectos_del_raton(ui, c, &flecha, t, ac);
    if c.activo {
        archivos_del_puntero(ui, c, ac);
    }
    viva
}

fn puntero(ui: &mut Ui, c: &mut Cursores, ac: &mut Vec<Accion>) {
    ui.titulo("Forma");
    let (w, h, y) = ((ui.w - 24) / 3, 92, ui.y);
    for (i, (f, nombre)) in [(FormaCursor::Moderna, "Moderna"), (FormaCursor::Clasica, "Clásica"), (FormaCursor::Punto, "Punto")].into_iter().enumerate() {
        let x = ui.x + i as i32 * (w + 12);
        let r = ui.r(x, y, w, h);
        if ui.zona(nombre, r) {
            c.forma = f;
        }
        if r.aba() < ui.ventana.y || r.y > ui.ventana.aba() {
            continue;
        }
        ui.l.caja(r, 10. * ui.s, Color(226, 230, 238), 255);
        let antes = ui.l.recortar(Rect { x: r.x + r.w / 2, ..r });
        ui.l.caja(r, 10. * ui.s, Color(38, 42, 54), 255);
        ui.l.recorte = antes;
        let uno = Cursores { forma: f, ..c.clone() };
        let lado = esc(c.tamano.min(56), ui.s);
        for (n, q) in [Cual::Flecha, Cual::Mano, Cual::Texto, Cual::Espera].into_iter().enumerate() {
            let img = crate::cursores::dibujar(q, &uno, lado, 3);
            let cx = r.x + r.w * (2 * n as i32 + 1) / 8;
            ui.l.imagen(&img, cx - lado / 2, r.y + (r.h - lado) / 2, 255);
        }
        let puesta = c.forma == f;
        if puesta || ui.raton_en(r) {
            ui.l.contorno(r, 10. * ui.s, 2. * ui.s, ui.p.acento, if puesta { 255 } else { 130 });
        }
        let r = ui.r(x, y + h + 2, w, 20);
        ui.escribir(idioma::t(nombre), r, DETALLE, if puesta { ui.p.texto } else { ui.p.tenue }, puesta, Alineacion::Centro);
    }
    ui.y = y + h + 30;
    ui.titulo("Colores del puntero");
    for (n, (nombre, v)) in [("Relleno", &mut c.color), ("Borde", &mut c.borde), ("Al esperar", &mut c.acento)].into_iter().enumerate() {
        if let Some(r) = ui.color(nombre, v) {
            ac.push(Accion::ColorSuelto(n as u8, r));
        }
    }
    ui.titulo("Medidas");
    ui.deslizador("Tamaño", &mut c.tamano, 24, 96, " px");
    let mut g = c.grosor / 2;
    ui.deslizador("Grosor del borde", &mut g, 3, 10, "");
    if g != c.grosor / 2 {
        c.grosor = g * 2;
    }
    ui.interruptor("Sombra", "", &mut c.sombra);
}

fn archivos_del_puntero(ui: &mut Ui, c: &mut Cursores, ac: &mut Vec<Accion>) {
    ui.titulo("Archivos propios");
    ui.nota("Archivos .cur y .ani.");
    match ui.botones(&[("Traer una carpeta…", false), ("Quitarlos todos", false)]) {
        Some(0) => ac.push(Accion::CursoresDeCarpeta),
        Some(_) => c.propios.clear(),
        None => {}
    }
    const NOMBRES: [&str; 14] = ["Flecha", "Texto", "Ocupado", "Cruz", "Flecha arriba", "Diagonal 1", "Diagonal 2", "Horizontal", "Vertical", "Mover", "No disponible", "Enlace", "Trabajando", "Ayuda"];
    for ((_, _, n), nombre) in crate::cursores::TODOS.into_iter().zip(NOMBRES) {
        if ui.campo(nombre, c.propios.get(n).map_or("", |r| corto(r)), "El que dibuja Desktyle").is_some() {
            ac.push(Accion::CursorPropio(n));
        }
    }
}

fn ventanas(ui: &mut Ui, puestas: &mut bool, v: &mut Ventanas, ac: &mut Vec<Accion>) {
    ui.titulo("Ventanas");
    ui.interruptor("Usar los efectos en las ventanas", "", puestas);
    if !*puestas {
        return;
    }
    ui.titulo("Borde");
    ui.interruptor("Borde de color en la que usas", "Necesita Windows 11. Algunos programas no lo enseñan.", &mut v.borde);
    if v.borde {
        ui.interruptor("Que vaya cambiando de color", "", &mut v.borde_vivo);
        if !v.borde_vivo {
            if let Some(r) = ui.color("Color", &mut v.borde_color) {
                ac.push(Accion::ColorSuelto(3, r));
            }
        }
    }
    ui.titulo("Atención");
    ui.interruptor("Atenuar lo que queda detrás", "", &mut v.atenuar);
    if v.atenuar {
        ui.deslizador("Cuánto", &mut v.cuanto, 5, 90, " %");
    }
    ui.titulo("Movimiento");
    ui.interruptor("Transparente al moverla", "", &mut v.mover);
    if v.mover {
        ui.deslizador("Opacidad", &mut v.mover_opacidad, 20, 95, " %");
    }
    ui.titulo("Animaciones");
    for (i, (nombre, e, sale)) in [("Al abrir", &mut v.abrir, false), ("Al restaurar", &mut v.restaurar, false), ("Al minimizar", &mut v.minimizar, true)].into_iter().enumerate() {
        ui.sal = 300 + i as u64;
        efecto(ui, nombre, e, sale, ac);
    }
    ui.sal = 0;
    vestido(ui, &mut v.vestido, ac);
    ui.titulo("Excepciones");
    if let Some(r) = ui.campo("Programas que no se tocan", &v.excepto, "Por ejemplo: photoshop, steam") {
        ac.push(Accion::Excepto(r));
    }
    ui.nota("El nombre del archivo del programa, separados por comas.");
}

fn efecto(ui: &mut Ui, nombre: &str, e: &mut Efecto, sale: bool, ac: &mut Vec<Accion>) {
    let mut ops = vec![(Movimiento::Ninguno, "La de Windows"), (Movimiento::Fundir, "Fundir"), (Movimiento::Subir, "Subir"), (Movimiento::Bajar, "Bajar")];
    if sale {
        ops.push((Movimiento::Encoger, "Encoger"));
    } else {
        ops.extend([(Movimiento::Izquierda, "Izquierda"), (Movimiento::Derecha, "Derecha")]);
    }
    ui.etiqueta_sola(nombre);
    if let Some(i) = ui.fichas(&ops.iter().map(|(m, n)| (*n, *m == e.movimiento)).collect::<Vec<_>>()) {
        e.movimiento = ops[i].0;
    }
    if e.movimiento == Movimiento::Ninguno {
        return;
    }
    ui.deslizador("Duración", &mut e.ms, 60, 1200, "ms");
    if !matches!(e.movimiento, Movimiento::Fundir | Movimiento::Encoger) {
        ui.deslizador("Recorrido", &mut e.distancia, 5, 600, " px");
        if !sale {
            ui.segmentos("Ritmo", &mut e.curva, &[(Curva::Suave, "Suave"), (Curva::Lineal, "Constante"), (Curva::Elastica, "Elástico"), (Curva::Rebote, "Rebote")]);
        }
    }
    if !sale && ui.botones(&[("Probar en esta ventana", false)]).is_some() {
        ac.push(Accion::ProbarEfecto(e.clone()));
    }
}

fn vestido(ui: &mut Ui, v: &mut Vestido, ac: &mut Vec<Accion>) {
    ui.titulo("Marco de las ventanas");
    ui.interruptor("Vestir las ventanas", "Necesita Windows 11. En los navegadores y similares solo cambian las esquinas.", &mut v.activo);
    if !v.activo {
        return;
    }
    ui.segmentos("Título", &mut v.material, &[(Material::Color, "Color"), (Material::Mica, "Mica"), (Material::Acrilico, "Acrílico")]);
    ui.segmentos("Esquinas", &mut v.esquinas, &[(Esquinas::Windows, "De Windows"), (Esquinas::Rectas, "Rectas"), (Esquinas::Pequenas, "Pequeñas"), (Esquinas::Redondas, "Redondas")]);
    let liso = v.material == Material::Color;
    let mut colores = vec![];
    if liso {
        colores.push(("Color del título", &mut v.titulo, 4));
    }
    colores.push(("Color del texto", &mut v.texto, 5));
    for (n, c, i) in colores {
        if let Some(r) = ui.color(n, c) {
            ac.push(Accion::ColorSuelto(i, r));
        }
    }
    ui.interruptor("Otro color en las que no usas", "", &mut v.distinguir);
    if v.distinguir {
        let mut colores = vec![];
        if liso {
            colores.push(("Título de las de detrás", &mut v.titulo_detras, 6));
        }
        colores.push(("Texto de las de detrás", &mut v.texto_detras, 7));
        for (n, c, i) in colores {
            if let Some(r) = ui.color(n, c) {
                ac.push(Accion::ColorSuelto(i, r));
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Muestra {
    Dibujo(Escena),
    Widget(Clase),
}

type Tarjeta = (Seccion, &'static str, Muestra);

fn tarjetas() -> [(&'static str, Vec<Tarjeta>); 4] {
    use Muestra::{Dibujo, Widget};
    [
        ("Contenedores", vec![
            (Seccion::Parcelas, "Contenedores", Dibujo(Escena::Parcelas)),
            (Seccion::Parcelas, "Orden automático", Dibujo(Escena::Reglas)),
            (Seccion::Parcelas, "Carpeta en vivo", Dibujo(Escena::CarpetaViva)),
            (Seccion::Parcelas, "Pestañas", Dibujo(Escena::Pestanas)),
            (Seccion::Parcelas, "Buscar", Dibujo(Escena::Buscar)),
            (Seccion::Parcelas, "Elegir varios", Dibujo(Escena::Varios)),
            (Seccion::Comportamiento, "Alinear todo", Dibujo(Escena::Alinear)),
            (Seccion::Apariencia, "Aspecto", Dibujo(Escena::Aspecto)),
            (Seccion::Escenas, "Escenas", Dibujo(Escena::Escenas)),
            (Seccion::Comportamiento, "Modo privado", Dibujo(Escena::Privado)),
        ]),
        ("Widgets", vec![
            (Seccion::Widgets, "Reloj", Widget(Clase::Reloj)),
            (Seccion::Widgets, "Calendario", Widget(Clase::Calendario)),
            (Seccion::Widgets, "Música", Widget(Clase::Musica)),
            (Seccion::Widgets, "Monitoreo", Widget(Clase::Monitor)),
            (Seccion::Widgets, "Diagnóstico", Widget(Clase::Diagnostico)),
            (Seccion::Widgets, "Correo", Widget(Clase::Correo)),
            (Seccion::Widgets, "Baterías", Widget(Clase::Baterias)),
        ]),
        ("Tu Windows", vec![
            (Seccion::Fondos, "Fondos", Dibujo(Escena::Fondos)),
            (Seccion::Emergentes, "Emergentes", Dibujo(Escena::Emergentes)),
            (Seccion::Tareas, "Barra al estilo de Windows 10", Dibujo(Escena::Tareas)),
            (Seccion::Barra, "Barra de tareas", Dibujo(Escena::Barra)),
            (Seccion::Inicio, "Menú de inicio", Dibujo(Escena::Inicio)),
            (Seccion::Dock, "Dock", Dibujo(Escena::Dock)),
            (Seccion::Cursores, "Cursores", Dibujo(Escena::Cursores)),
            (Seccion::Ventanas, "Efectos en las ventanas", Dibujo(Escena::Efectos)),
            (Seccion::Ventanas, "Animaciones", Dibujo(Escena::Animaciones)),
            (Seccion::Ventanas, "Marco de las ventanas", Dibujo(Escena::Marco)),
            (Seccion::Iconos, "Iconos", Dibujo(Escena::Iconos)),
            (Seccion::Sonidos, "Sonidos", Dibujo(Escena::Sonidos)),
        ]),
        ("Guardar y ajustar", vec![
            (Seccion::Paquetes, "Presets", Dibujo(Escena::Paquetes)),
            (Seccion::Copias, "Copias", Dibujo(Escena::Copias)),
            (Seccion::Configuracion, "Configuración", Dibujo(Escena::Modo)),
        ]),
    ]
}

fn muestra(ui: &mut Ui, r: Rect, m: &Muestra, general: &Estilo, d: &mut Previas) {
    match m {
        Muestra::Dibujo(v) => ayuda::dibujar(&mut ui.l, r, 10. * ui.s, ui.p.acento, *v, d.t),
        Muestra::Widget(c) => {
            let (ancho, alto) = c.tamano();
            vista(ui, r, &Parcela { ancho, alto, ..Parcela::de_widget(*c) }, general, d);
        }
    }
}

struct Renglon {
    texto: &'static str,
    px: i32,
    negrita: bool,
    claro: bool,
    punto: bool,
    y: i32,
    w: i32,
    h: i32,
}

const SANGRIA: i32 = 14;

impl Renglon {
    fn dibujar(&self, ui: &mut Ui, x: i32, y: i32) {
        let c = if self.claro { ui.p.texto } else { ui.p.tenue };
        let mut x = x;
        if self.punto {
            let r = ui.r(x + 2, y + self.y + 6, 5, 5);
            ui.l.caja(r, r.h as f32 / 2., ui.p.acento, 255);
            x += SANGRIA;
        }
        let r = ui.r(x, y + self.y, self.w, self.h);
        ui.parrafo(self.texto, r, self.px, c, self.negrita, Alineacion::Izquierda, true);
    }
}

fn renglones(ui: &mut Ui, nombre: &'static str, w: i32) -> (Vec<Renglon>, i32) {
    let elegir = |d: explicado::Doble| if idioma::ingles() { d.1 } else { d.0 };
    let (mut v, mut y) = (Vec::new(), 0);
    let mut poner = |texto, px, negrita, claro, punto, detras| {
        let w = if punto { w - SANGRIA } else { w };
        let h = ui.alto_texto(texto, px, negrita, w);
        v.push(Renglon { texto, px, negrita, claro, punto, y, w, h });
        y += h + detras;
    };
    poner(t(nombre), CUERPO, true, true, false, 5);
    if let Some(e) = explicado::de(nombre) {
        poner(elegir(e.sirve), CUERPO, false, true, false, 11);
        poner(t("Cómo se usa"), DETALLE, true, true, false, 4);
        for (i, u) in e.usa.iter().enumerate() {
            poner(elegir(*u), DETALLE, false, false, true, if i + 1 < e.usa.len() { 4 } else { 11 });
        }
        if let Some(o) = e.ojo {
            poner(t("Ten en cuenta"), DETALLE, true, true, false, 4);
            poner(elegir(o), DETALLE, false, false, false, 11);
        }
    }
    (v, y)
}

fn pagina_ayuda(ui: &mut Ui, general: &Estilo, mut d: Previas, con_fondos: bool, vivas: &mut Vec<Viva>) -> Option<Seccion> {
    vivas.clear();
    const HUECO: i32 = 14;
    let mut ir = None;
    ui.titulo("Ayuda");
    ui.nota("Pulsa una función para ir a sus ajustes.");
    let por_fila = if ui.w < 520 { 1 } else { 2 };
    let w = (ui.w - HUECO * (por_fila - 1)) / por_fila;
    let alto = w * 3 / 8;
    for (grupo, v) in tarjetas() {
        ui.titulo(grupo);
        let v: Vec<Tarjeta> = v.into_iter().filter(|c| con_fondos || c.0 != Seccion::Fondos).collect();
        for fila in v.chunks(por_fila as usize) {
            let textos: Vec<_> = fila.iter().map(|c| renglones(ui, c.1, w - 28)).collect();
            let h = alto + 14 + textos.iter().map(|v| v.1).max().unwrap_or(0);
            for (i, ((seccion, nombre, muestra), (v, _))) in fila.iter().zip(&textos).enumerate() {
                let (x, y) = (ui.x + i as i32 * (w + HUECO), ui.y);
                let r = ui.r(x, y, w, h);
                if r.aba() < ui.ventana.y || r.y > ui.ventana.aba() {
                    continue;
                }
                if ui.zona(nombre, r) {
                    ir = Some(*seccion);
                }
                fondo_tarjeta(ui, r);
                let dibujo = ui.r(x, y, w, alto);
                self::muestra(ui, dibujo, muestra, general, &mut d);
                if matches!(muestra, Muestra::Dibujo(_) | Muestra::Widget(Clase::Musica)) {
                    vivas.push(Viva { tarjeta: r, dibujo, muestra: *muestra });
                }
                for q in v {
                    q.dibujar(ui, x + 14, y + alto + 12);
                }
            }
            ui.y += h + HUECO;
        }
    }
    ir
}

const MODOS: [(Modo, &str); 3] = [(Modo::Oscuro, "Oscuro"), (Modo::Claro, "Claro"), (Modo::Windows, "Automático")];

fn configuracion(ui: &mut Ui, cfg: &mut Config, (texto, se_puede): (String, bool), ac: &mut Vec<Accion>) {
    let g = &mut cfg.general;
    ui.titulo("Configuración");
    ui.interruptor("Animaciones", "", &mut g.animaciones);
    ui.segmentos("Modo de Desktyle", &mut g.modo, &MODOS);
    let (antes, mut suyo) = (modo::de_windows(), modo::de_windows());
    ui.segmentos("Modo de Windows", &mut suyo, &[(Some(true), "Oscuro"), (Some(false), "Claro")]);
    if let Some(oscuro) = suyo.filter(|_| suyo != antes) {
        modo::poner_en_windows(oscuro);
    }
    ui.segmentos("Idioma", &mut g.idioma, &[(Idioma::Windows, "Automático"), (Idioma::Espanol, "Español"), (Idioma::Ingles, "English")]);
    ui.titulo("Actualizaciones");
    ui.interruptor("Avisar cuando haya una versión nueva", "Solo avisa: no instala nada sin preguntarte.", &mut cfg.actualizar.avisar);
    ui.nota(&texto);
    if se_puede && ui.botones(&[("Buscar ahora", false)]).is_some() {
        ac.push(Accion::BuscarVersion);
    }
    if !PAGINA.is_empty() && ui.enlace("Ver cambios") {
        ac.push(Accion::VerCambios);
    }
}

fn comentarios(ui: &mut Ui, c: &Comentario, ac: &mut Vec<Accion>) {
    ui.titulo("Feedback");
    ui.nota("Sugerencias y errores: todo lo que cuentes ayuda a mejorar Desktyle.");
    ui.nota("Solo se envía lo que escribas y la versión del programa.");
    let r = ui.r(ui.x, ui.y, ui.w, 200);
    let clic = ui.zona("comentario", r);
    ui.l.caja(r, 8. * ui.s, ui.p.control, 255);
    if ui.raton_en(r) {
        ui.l.contorno(r, 8. * ui.s, ui.s.max(1.), ui.p.acento, 200);
    }
    let d = ui.r(ui.x + 12, ui.y + 10, ui.w - 24, 180);
    let (texto, color) = if c.texto.trim().is_empty() { (t("Escribe aquí"), ui.p.tenue) } else { (c.texto.as_str(), ui.p.texto) };
    let antes = ui.l.recortar(d);
    ui.parrafo(texto, d, CUERPO, color, false, Alineacion::Izquierda, true);
    ui.l.recorte = antes;
    ui.y += 212;
    let vacio = c.texto.trim().is_empty();
    if !crate::comentarios::hay_buzon() {
        ui.nota("Todavía no se puede enviar: falta conectar el buzón.");
    } else if c.estado == Envio::Enviando {
        ui.nota("Enviando…");
    } else {
        if ui.botones(&[("Enviar", true)]).is_some() {
            ac.push(if vacio { Accion::EscribirComentario(r) } else { Accion::EnviarComentario });
        }
        match c.estado {
            Envio::Enviado => ui.nota("Enviado. Gracias."),
            Envio::Fallo => ui.nota("No se ha podido enviar. Lo que has escrito sigue aquí."),
            _ => {}
        }
    }
    if clic && c.estado != Envio::Enviando {
        ac.push(Accion::EscribirComentario(r));
    }
}

fn enviar_comentario() {
    use crate::comentarios::{cuerpo, recibido, BUZON, PREGUNTA};
    let Some((v, datos)) = con(|a| {
        if a.comentario.estado == Envio::Enviando || a.comentario.texto.trim().is_empty() {
            return None;
        }
        a.comentario.estado = Envio::Enviando;
        Some((a.hwnd.0 as isize, cuerpo(PREGUNTA, &a.comentario.texto, super::actualizar::YO)))
    })
    .flatten() else {
        return;
    };
    repintar();
    std::thread::spawn(move || {
        let bien = super::descarga::mandar(BUZON, &datos).is_ok_and(|(codigo, pagina)| recibido(codigo, &pagina));
        unsafe {
            let _ = PostMessageW(Some(HWND(v as *mut _)), super::M_COMENTARIO, WPARAM(bien as usize), LPARAM(0));
        }
    });
}

pub fn comentario_enviado(bien: bool) {
    con(|a| {
        if bien {
            a.comentario = Comentario { estado: Envio::Enviado, ..Default::default() };
        } else {
            a.comentario.estado = Envio::Fallo;
        }
    });
    repintar();
}

fn publicar(ui: &mut Ui, s: &super::publicar::Situacion, ac: &mut Vec<Accion>) {
    ui.titulo("Publicar una versión");
    ui.nota("Solo tú ves esta página. Publica aquí las versiones nuevas.");
    let paso = |ui: &mut Ui, n: u64, hecho: bool, t: &str| {
        ui.sal = 700 + n;
        ui.titulo(&format!("{n}. {}{}", idioma::t(t), if hecho { idioma::t(" (hecho)") } else { "" }));
    };
    paso(ui, 1, s.pagina.is_some(), "Página de descargas");
    if let Some(r) = ui.campo("Tu repositorio", s.pagina.as_deref().unwrap_or(""), "Pega aquí el enlace de GitHub") {
        ac.push(Accion::PaginaDeDescargas(r));
    }
    paso(ui, 2, s.con_clave, "Tu clave");
    if s.con_clave {
        ui.nota("Está cifrada en este equipo. Firma cada versión para que nadie cuele una falsa.");
        if ui.botones(&[("Guardar una copia en un USB", false)]).is_some() {
            ac.push(Accion::Publicar(super::publicar::copiar_clave));
        }
    } else {
        ui.nota("Se crea una sola vez. Firma cada versión para que nadie cuele una falsa.");
        match ui.botones(&[("Crear mi clave", true), ("Ya tengo una copia", false)]) {
            Some(0) => ac.push(Accion::Publicar(|_| super::publicar::crear_clave())),
            Some(_) => ac.push(Accion::Publicar(super::publicar::recuperar_clave)),
            None => {}
        }
    }
    if s.pagina.is_none() || !s.con_clave {
        return;
    }
    if !s.completo {
        ui.nota("Falta una versión de Desktyle que lleve dentro tu página y tu clave pública.");
        return;
    }
    paso(ui, 3, s.preparada, "Preparar los archivos");
    if ui.botones(&[("Preparar", true)]).is_some() {
        ac.push(Accion::Publicar(|_| super::publicar::preparar()));
    }
    paso(ui, 4, false, "Subirlos a GitHub");
    ui.nota("Arrastra a la página los archivos de «para-subir», escribe qué ha cambiado y pulsa «Publish release».");
    if ui.botones(&[("Abrir GitHub", true)]).is_some() {
        ac.push(Accion::Publicar(|_| super::publicar::abrir_github()));
    }
    paso(ui, 5, false, "Comprobar");
    ui.nota("Descarga lo publicado y mira que esté completo y bien firmado.");
    if ui.botones(&[("Comprobar", true)]).is_some() {
        ac.push(Accion::Publicar(|_| super::publicar::comprobar()));
    }
}

fn escenas(ui: &mut Ui, cfg: &mut Config, ac: &mut Vec<Accion>) {
    ui.titulo("Escenas");
    if cfg.general.escenas.is_empty() {
        ui.nota("Cada escena enseña solo sus contenedores, como «Trabajo» o «Juegos».");
    }
    let mut quitar = None;
    for i in 0..cfg.general.escenas.len() {
        let e = cfg.general.escenas[i].clone();
        ui.sal = 100 + i as u64;
        let (x, y, w) = (ui.x, ui.y, ui.w);
        let r = ui.r(x, y, w, 46);
        ui.l.caja(r, 10. * ui.s, ui.p.tarjeta, 255);
        let n = cfg.parcelas.iter().filter(|p| p.escena == e).count();
        let r = ui.r(x + 14, y, w - 320, 46);
        ui.escribir(&tf("{}  ·  {} propias", &[&e, &n]), r, CUERPO, ui.p.texto, false, Alineacion::Izquierda);
        let activa = cfg.general.escena == e;
        if ui.boton_en(x + w - 298, y + 7, 94, if activa { "Activa" } else { "Activar" }, activa) {
            cfg.general.escena = e.clone();
        }
        if ui.boton_en(x + w - 198, y + 7, 94, "Renombrar", false) {
            ac.push(Accion::EscenaNombre(e.clone(), ui.r(x + 8, y + 8, w - 320, 30)));
        }
        if ui.boton_en(x + w - 98, y + 7, 90, "Quitar", false) {
            quitar = Some(e);
        }
        ui.y += 54;
    }
    if let Some(e) = quitar {
        cfg.quitar_escena(&e);
    }
    ui.sal = 4;
    let r = ui.r(ui.x, ui.y + 2, 240, 30);
    if ui.botones(&[("Nueva escena", true)]).is_some() {
        ac.push(Accion::EscenaNueva(r));
    }
    if !cfg.general.escenas.is_empty() {
        ui.titulo("Qué contenedores se ven");
        for p in cfg.parcelas.iter().filter(|p| !p.suelta()) {
            ui.sal = 500 + p.id as u64;
            if ui.campo(&p.nombre, if p.escena.is_empty() { t("Todas las escenas") } else { &p.escena }, "").is_some() {
                ac.push(Accion::EscenaDe(p.id));
            }
        }
    }
}

fn pagina_fondos(ui: &mut Ui, cfg: &mut Config, m: &mut Fondos, iconos: &mut Iconos, ventana: HWND, ac: &mut Vec<Accion>) {
    let (f, carpetas) = (&mut cfg.fondo, &mut cfg.general.carpetas_de_fondos);
    ui.titulo("Fondo animado");
    if !super::fondos::instalado() {
        ui.nota("Falta modulos\\fondos.exe. Sin él no hay fondos animados.");
        ac.extend(m.bloqueo.pagina(ui, ventana, iconos).map(Accion::Bloqueo));
        return;
    }
    ui.interruptor("Activado", "", &mut f.activo);
    if ui.campo("Archivo", f.archivo.rsplit('\\').next().unwrap_or(""), "Elegir un vídeo, GIF o imagen…").is_some() {
        ac.push(Accion::ElegirFondo);
    }
    if let Some(t) = m.aviso.filter(|_| f.activo) {
        ui.nota(t);
    }
    ui.segmentos("Encaje", &mut f.encaje, &[(Encaje::Rellenar, "Rellenar"), (Encaje::Ajustar, "Entero"), (Encaje::Estirar, "Estirar")]);
    ui.segmentos("Fluidez", &mut f.fps, &[(15, "Mínima"), (30, "30 por seg."), (0, "Original")]);
    ui.deslizador("Volumen", &mut f.volumen, 0, 100, " %");
    ui.interruptor("Pausar si no se ve", "", &mut f.pausa_tapado);
    ui.interruptor("Pausar con batería", "", &mut f.pausa_bateria);
    if crate::biblioteca::es_escena(&f.archivo) {
        ui.interruptor("Efectos de la escena", "", &mut f.efectos);
    }

    ac.extend(m.bloqueo.pagina(ui, ventana, iconos).map(Accion::Bloqueo));

    let y = ui.y;
    ui.titulo("Tus fondos");
    let mas = ui.r(ui.x + ui.w - 24, y + 16, 32, 32);
    if ui.zona("añadir", mas) {
        ac.push(Accion::CarpetaDeFondos);
    }
    ui.nombrar(mas, "Añadir una carpeta");
    aspa(ui, mas, 7., false);
    let fuentes = m.biblioteca.take().unwrap_or_default();
    if fuentes.is_empty() {
        ui.nota("No hay ninguno. Con + añades una carpeta con vídeos o imágenes.");
    }
    if m.abierto {
        ui.nota("Wallpaper Engine está abierto y gasta memoria aparte. Conviene cerrarlo.");
    }
    let botones = [("Buscar otra vez", false), ("Usar el que tengo puesto en Wallpaper Engine", false)];
    let otra_vez = match ui.botones(&botones[..1 + m.el_de_alli.is_some() as usize]) {
        Some(0) => true,
        Some(_) => {
            (f.archivo, f.activo) = (m.el_de_alli.clone().unwrap_or_default(), true);
            false
        }
        None => false,
    };
    let (mut quitar, sal) = (None, ui.sal);
    for (n, x) in fuentes.iter().enumerate() {
        ui.sal = 5000 + 10_000 * n as u64;
        let y = ui.y;
        ui.titulo(&x.nombre);
        if let Some(c) = &x.carpeta {
            let q = ui.r(ui.x + ui.w - 24, y + 16, 32, 32);
            if ui.zona("quitar", q) {
                quitar = Some(c.clone());
            }
            ui.nombrar(q, "Quitar de la lista");
            aspa(ui, q, 5., true);
            if x.b.fondos.is_empty() {
                ui.nota("Aquí no hay vídeos, imágenes ni fondos que se puedan enseñar.");
            }
        }
        rejilla_de_fondos(ui, &x.b.fondos, f, iconos);
        if x.b.otros > 0 {
            ui.nota(&tf("Sin contar {} que solo funcionan dentro de su programa.", &[&x.b.otros]));
        }
    }
    ui.sal = sal;
    if let Some(c) = &quitar {
        carpetas.retain(|x| x != c);
    }
    m.biblioteca = (!otra_vez && quitar.is_none()).then_some(fuentes);
    if m.biblioteca.is_none() {
        m.buscar(carpetas);
    }
}

fn aspa(ui: &mut Ui, r: Rect, largo: f32, girada: bool) {
    let c = if ui.raton_en(r) { ui.p.acento } else { ui.p.texto };
    let (x, y, k) = (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2., largo * ui.s);
    let puntos = if girada { [(-k, -k, k, k), (-k, k, k, -k)] } else { [(-k, 0., k, 0.), (0., -k, 0., k)] };
    for (a, b, d, e) in puntos {
        ui.l.trazo(&[(x + a, y + b), (x + d, y + e)], 2. * ui.s, |_| c, 255);
    }
}

fn rejilla_de_fondos(ui: &mut Ui, v: &[crate::biblioteca::Fondo], f: &mut Fondo, iconos: &mut Iconos) {
    const LADO: i32 = 128;
    let sal = ui.sal;
    let caben = ((ui.w + 12) / (LADO + 12)).max(1);
    let px = ui.r(0, 0, LADO, LADO).w;
    let (x0, y0) = (ui.x, ui.y);
    for (i, k) in v.iter().enumerate() {
        let (c, fila) = (i as i32 % caben, i as i32 / caben);
        let (x, y) = (x0 + c * (LADO + 12), y0 + fila * (LADO + 34));
        let r = ui.r(x, y, LADO, LADO);
        if r.aba() < 0 || r.y > ui.ventana.aba() {
            continue;
        }
        ui.sal = sal + 1 + i as u64;
        let radio = 10. * ui.s;
        ui.l.caja(r, radio, ui.p.tarjeta, 255);
        if let Some(img) = iconos.pedir(&k.vista, px, super::iconos::FOTO) {
            ui.l.imagen_redonda(&img, r.x + (r.w - img.w) / 2, r.y + (r.h - img.h) / 2, radio);
        }
        let puesto = f.activo && f.archivo == k.ruta;
        if puesto || ui.raton_en(r) {
            ui.l.contorno(r, radio, if puesto { 3. } else { 1.5 } * ui.s, ui.p.acento, 255);
        }
        if ui.zona("fondo", r) {
            (f.archivo, f.activo) = (k.ruta.clone(), true);
        }
        if k.tipo != crate::biblioteca::Tipo::Video {
            let e = ui.r(x + 6, y + LADO - 26, 54, 20);
            ui.l.caja(e, 6. * ui.s, Color(0, 0, 0), 170);
            ui.escribir(t(if k.tipo == crate::biblioteca::Tipo::Web { "Web" } else { "Escena" }), e, DETALLE, Color(255, 255, 255), false, Alineacion::Centro);
        }
        let t = ui.r(x, y + LADO + 2, LADO, 20);
        ui.escribir(&k.titulo, t, DETALLE, if puesto { ui.p.texto } else { ui.p.tenue }, puesto, Alineacion::Izquierda);
    }
    ui.sal = sal;
    ui.y = y0 + (v.len() as i32 + caben - 1) / caben * (LADO + 34);
}

fn copias(ui: &mut Ui, lista: &[String], ac: &mut Vec<Accion>) {
    ui.titulo("Copias de seguridad");
    ui.nota("Guardan la distribución, las reglas y el aspecto, no tus archivos.");
    match ui.botones(&[("Guardar copia ahora", true), ("Abrir el archivo de configuración", false)]) {
        Some(0) => ac.push(Accion::Copiar),
        Some(_) => ac.push(Accion::AbrirArchivo),
        None => {}
    }
    for (i, n) in lista.iter().take(40).enumerate() {
        ui.sal = 1000 + i as u64;
        let (x, y, w) = (ui.x, ui.y, ui.w);
        let r = ui.r(x, y, w, 46);
        ui.l.caja(r, 10. * ui.s, ui.p.tarjeta, 255);
        let r = ui.r(x + 14, y, w - 140, 46);
        ui.escribir(n, r, CUERPO, ui.p.texto, false, Alineacion::Izquierda);
        if ui.boton_en(x + w - 110, y + 7, 102, "Restaurar", false) {
            ac.push(Accion::Restaurar(n.clone()));
        }
        ui.y += 54;
    }
}

fn releer_publicar() {
    let s = super::publicar::situacion();
    con(|a| {
        if let Some(j) = a.ajustes.as_mut() {
            j.publicar = s;
        }
    });
    repintar();
}

fn releer_presets(nombrar: Option<String>) {
    con(|a| a.ajustes.iter_mut().for_each(|j| (j.presets, j.nombrar) = (None, nombrar.clone())));
    repintar();
}

fn corto(r: &str) -> &str {
    r.rsplit(['/', '\\']).next().unwrap_or(r)
}

fn iconos_propios(ui: &mut Ui, i: &mut crate::modelo::Iconos, del_pack: usize, ac: &mut Vec<Accion>) {
    ui.titulo("Iconos");
    ui.interruptor("Usar iconos propios", "", &mut i.activo);
    if !i.activo {
        return;
    }
    ui.titulo("Pack");
    if ui.campo("Carpeta", corto(&i.carpeta), "Ninguna").is_some() {
        ac.push(Accion::PackDeIconos);
    }
    if !i.carpeta.is_empty() {
        ui.nota(&tf("Imágenes en el pack: {}", &[&del_pack]));
        if ui.botones(&[("Quitar el pack", false)]).is_some() {
            i.carpeta.clear();
        }
    }
    ui.nota("Archivos .ico o .png. Se usan por su nombre: «Chrome», «pdf», «carpeta», «papelera».");
    if !i.propios.is_empty() && ui.botones(&[("Olvidar los elegidos uno a uno", false)]).is_some() {
        i.propios.clear();
    }
    ui.titulo("Forma");
    ui.opciones("placa", &mut i.forma, &[(FormaIcono::Ninguna, "Ninguna"), (FormaIcono::Circulo, "Círculo"), (FormaIcono::Redondeada, "Redondeada"), (FormaIcono::Cuadrada, "Cuadrada")]);
    if i.forma != FormaIcono::Ninguna {
        if let Some(r) = ui.color("Color de la placa", &mut i.placa) {
            ac.push(Accion::ColorSuelto(8, r));
        }
        ui.deslizador("Tamaño del dibujo", &mut i.dentro, 30, 100, " %");
    }
    ui.titulo("Color");
    ui.deslizador("Teñir", &mut i.tinte, 0, 100, " %");
    if i.tinte > 0 {
        if let Some(r) = ui.color("Color del tinte", &mut i.tinte_color) {
            ac.push(Accion::ColorSuelto(9, r));
        }
    }
    ui.nota("Las fotos y los vídeos se quedan con su miniatura.");
}

fn sonidos(ui: &mut Ui, s: &mut Sonidos, ac: &mut Vec<Accion>) {
    ui.titulo("Sonidos");
    ui.interruptor("Usar mis sonidos", "", &mut s.activo);
    if !s.activo {
        return;
    }
    ui.titulo("Ya hechos");
    if let Some(i) = ui.botones(&crate::sonidos::JUEGOS.map(|j| (j.1, false))) {
        ac.push(Accion::JuegoDeSonidos(crate::sonidos::JUEGOS[i].0));
    }
    ui.titulo("Uno a uno");
    for (_, nombre, n) in crate::sonidos::EVENTOS {
        let v = s.eventos.get(n).map(|r| if r.is_empty() { idioma::t("Sin sonido") } else { corto(r) }).unwrap_or_default();
        if ui.campo(nombre, v, "El de Windows").is_some() {
            ac.push(Accion::Sonido(n));
        }
    }
    ui.nota("Los archivos tienen que ser .wav.");
}

fn presets(ui: &mut Ui, lista: &[Preset], cfg: &Config, p: &mut Partes, nombrar: &mut Option<String>, ac: &mut Vec<Accion>) {
    ui.titulo("Presets");
    match ui.botones(&[("Guardar el actual", true), ("Importar…", false)]) {
        Some(0) => ac.push(Accion::GuardarPreset(*p, None)),
        Some(_) => ac.push(Accion::Importar),
        None => {}
    }
    let caben = ((ui.w + 14) / 214).clamp(1, 3);
    let ancho = (ui.w - 14 * (caben - 1)) / caben;
    let (dibujo, alto) = (ancho * 9 / 16, ancho * 9 / 16 + 56);
    let (y0, sal, radio) = (ui.y + 8, ui.sal, 10. * ui.s);
    let nuevo = nombrar.take();
    for (i, k) in lista.iter().enumerate() {
        let (x, y) = (ui.x + i as i32 % caben * (ancho + 14), y0 + i as i32 / caben * (alto + 14));
        let caja = ui.r(x, y, ancho, alto);
        let mas = ui.r(x + ancho - 38, y + dibujo + 14, 30, 30);
        let nombre = ui.r(x + 12, y + dibujo + 8, ancho - 56, 24);
        if nuevo.as_ref() == Some(&k.id) {
            ac.push(Accion::NombrarPreset(k.id.clone(), k.p.nombre.clone(), nombre));
        }
        ui.sal = sal ^ super::ui::huella(2000, &k.id);
        let menu = ui.zona("más", mas);
        if menu {
            ac.push(Accion::MenuPreset(k.id.clone(), *p));
        } else if !ui.raton_en(mas) && ui.zona("poner", caja) {
            ac.push(Accion::PonerPreset(k.id.clone()));
        }
        ui.nombrar(mas, "Más opciones");
        if caja.aba() < ui.ventana.y || caja.y > ui.ventana.aba() {
            continue;
        }
        let puesto = k.p.puesto(cfg) && k.fondo.as_ref().is_none_or(|f| *f == cfg.fondo);
        ui.l.caja(caja, radio, ui.p.tarjeta, 255);
        let r = ui.r(x + 6, y + 6, ancho - 12, dibujo - 6);
        let escala = ui.s;
        ui.vista(super::ui::huella(3, &format!("{}{}", k.id, k.p.fecha)), r, |l, r| {
            let mut px = vec![0; (r.w * r.h) as usize];
            escritorio(&mut Lienzo::nuevo(r.w, r.h, &mut px), Rect::new(0, 0, r.w, r.h), k, escala);
            l.imagen_redonda(&crate::lienzo::Imagen { w: r.w, h: r.h, px }, r.x, r.y, 7. * escala);
        });
        ui.escribir(&k.p.nombre, nombre, CUERPO, ui.p.texto, true, Alineacion::Izquierda);
        let mut cx = x + 12;
        if let Some(e) = &k.p.estilo {
            for c in [e.acento, e.fondo, e.titulo_color] {
                let q = ui.r(cx, y + dibujo + 36, 10, 10);
                ui.l.caja(q, q.w as f32 / 2., c, 255);
                ui.l.contorno(q, q.w as f32 / 2., ui.s.max(1.), ui.p.tenue, 110);
                cx += 14;
            }
            cx += 4;
        }
        let r = ui.r(cx, y + dibujo + 31, x + ancho - 44 - cx, 20);
        ui.escribir(&crate::fechas::fecha_corta(&k.p.fecha).unwrap_or_default(), r, DETALLE, ui.p.tenue, false, Alineacion::Izquierda);
        if ui.raton_en(mas) {
            ui.l.caja(mas, 8. * ui.s, ui.p.texto, 24);
        }
        for d in -1..=1 {
            ui.l.circulo(mas.x + mas.w / 2 + esc(6, ui.s) * d, mas.y + mas.h / 2, esc(2, ui.s).max(1), ui.p.texto, 255);
        }
        if puesto || ui.raton_en(caja) {
            ui.l.contorno(caja, radio, if puesto { 1.6 } else { 1. } * ui.s, ui.p.acento, if puesto { 220 } else { 120 });
        }
    }
    ui.sal = sal;
    ui.y = y0 + (lista.len() as i32 + caben - 1) / caben * (alto + 14);
    ui.titulo("Qué guarda");
    ui.interruptor("Aspecto general", "", &mut p.estilo);
    ui.interruptor("Barras y menús", "", &mut p.barras);
    ui.interruptor("Ventanas", "", &mut p.ventanas);
    ui.interruptor("Fondo", "", &mut p.fondo);
    ui.interruptor("Iconos", "", &mut p.iconos);
    ui.interruptor("Cursores", "", &mut p.cursores);
    ui.interruptor("Sonidos", "", &mut p.sonidos);
}

fn escritorio(l: &mut Lienzo, r: Rect, k: &Preset, s: f32) {
    let normal = Estilo::default();
    let e = k.p.estilo.as_ref().unwrap_or(&normal);
    match (!k.foto.is_empty()).then(|| super::iconos::imagen(&k.foto, r.w.max(r.h) as u32 * 2)).flatten() {
        Some(i) => {
            let f = (r.w as f32 / i.w as f32).max(r.h as f32 / i.h as f32);
            let (w, h) = (i.w as f32 * f, i.h as f32 * f);
            l.imagen_en(&i, r.x as f32 + (r.w as f32 - w) / 2., r.y as f32 + (r.h as f32 - h) / 2., w, h, 255);
        }
        None => l.paisaje(r, 0., e.acento),
    }
    let claro = k.p.tono.as_ref().is_some_and(|t| t.modo == crate::modelo::Modo::Claro);
    let suya = if claro { Color(243, 243, 243) } else { Color(32, 32, 32) };
    let m = Rect::new(r.x + r.w / 12, r.y + r.h / 9, r.w * 5 / 12, r.h * 11 / 20);
    if k.p.estilo.is_some() {
        let q = s * 0.62;
        panel::marco(l, m, e, q, false);
        let alto_t = esc(e.alto_titulo(), q);
        if e.titulo_visible {
            let largo = m.w * 4 / 10;
            let x = if e.titulo_alineacion == Alineacion::Centro { m.x + (m.w - largo) / 2 } else { m.x + m.w / 10 };
            l.caja(Rect::new(x, m.y + alto_t / 2 - esc(2, s), largo, esc(4, s)), 2. * s, e.titulo_color, 230);
        }
        for n in 0..3 {
            let lado = esc(13, s);
            let c = Rect::new(m.x + m.w * (2 * n + 1) / 6 - lado / 2, m.y + alto_t + (m.h - alto_t - lado) / 2, lado, lado);
            l.caja(c, 4. * s, if n == 0 { e.acento } else { e.texto_color }, if n == 0 { 255 } else { 120 });
        }
    }
    if let Some(v) = &k.p.ventanas {
        let w = Rect::new(r.x + r.w * 7 / 12, r.y + r.h / 5, r.w / 3, r.h * 9 / 20);
        let titulo = if v.vestido.activo { v.vestido.titulo } else { suya.mezcla(e.acento, 0.12) };
        l.caja(w, 5. * s, titulo, 255);
        let alto = esc(9, s);
        l.caja(Rect::new(w.x + 1, w.y + alto, w.w - 2, w.h - alto - 1), 3. * s, suya, 255);
        l.circulo(w.der() - esc(6, s), w.y + alto / 2, esc(2, s).max(1), titulo.contraste(), 200);
    }
    if let Some(b) = &k.p.barras {
        let (t, d) = (&b.tareas, &b.dock);
        if t.activo {
            let h = esc(12, s);
            let q = Rect::new(r.x, r.aba() - h, r.w, h);
            l.caja(q, 0., if t.como_parcelas { e.fondo } else { suya }, 235);
            let lado = esc(6, s);
            let x = if t.centrados { q.x + q.w / 2 - lado * 4 } else { q.x + lado };
            for n in 0..5 {
                l.caja(Rect::new(x + n * lado * 8 / 5, q.y + (h - lado) / 2, lado, lado), 1.5 * s, if n == 0 { e.acento } else { suya.contraste() }, if n == 0 { 255 } else { 130 });
            }
        }
        if d.activo {
            let (lado, h) = (esc(9, s), esc(14, s));
            let largo = lado * 13 / 2;
            let aparte = if t.activo { esc(15, s) } else { esc(4, s) };
            let de_pie = matches!(d.orilla, Orilla::Izquierda | Orilla::Derecha);
            let (cx, cy) = (r.x + (r.w - largo) / 2, r.y + (r.h - largo) / 2);
            let q = match d.orilla {
                Orilla::Abajo => Rect::new(cx, r.aba() - h - aparte, largo, h),
                Orilla::Arriba => Rect::new(cx, r.y + esc(4, s), largo, h),
                Orilla::Izquierda => Rect::new(r.x + esc(4, s), cy, h, largo),
                Orilla::Derecha => Rect::new(r.der() - h - esc(4, s), cy, h, largo),
            };
            l.caja(q, 4. * s, if d.como_parcelas { e.fondo } else { suya }, 220);
            for n in 0..4 {
                let (a, b) = (lado / 2 + n * lado * 3 / 2, (h - lado) / 2);
                let (x, y) = if de_pie { (q.x + b, q.y + a) } else { (q.x + a, q.y + b) };
                l.caja(Rect::new(x, y, lado, lado), 2.5 * s, if n == 0 { e.acento } else { suya.contraste() }, if n == 0 { 255 } else { 140 });
            }
        }
    }
}

fn azar() -> [f32; 4] {
    use std::hash::{BuildHasher, Hasher};
    let n = std::collections::hash_map::RandomState::new().build_hasher().finish();
    [0, 16, 32, 48].map(|d| (n >> d & 0xFFFF) as f32 / 65536.)
}

fn menu_de_preset(h: HWND, id: String, p: Partes) {
    #[derive(Clone, Copy)]
    enum Que {
        Poner,
        Nombre,
        Encima,
        Exportar,
        Quitar,
    }
    let ops = vec![
        item("Poner", Que::Poner), item("Cambiar nombre", Que::Nombre), item("Actualizar con lo de ahora", Que::Encima), item("Exportar…", Que::Exportar),
        menu::Op::Linea, item("Quitar", Que::Quitar),
    ];
    match menu::mostrar(h, ops) {
        Some(Que::Poner) => super::paquetes::poner(&id),
        Some(Que::Nombre) => {
            con(|a| a.ajustes.iter_mut().for_each(|j| j.nombrar = Some(id.clone())));
            repintar();
        }
        Some(Que::Encima) => {
            if preguntar("Presets", "¿Cambiar lo que guarda por lo que tienes puesto ahora?") {
                super::paquetes::guardar(p, Some(&id));
                releer_presets(None);
            }
        }
        Some(Que::Exportar) => super::paquetes::exportar(h, &id),
        Some(Que::Quitar) => {
            super::paquetes::quitar(h, &id);
            releer_presets(None);
        }
        None => {}
    }
}

fn ejecutar(h: HWND, a: Accion) {
    let en_pantalla = |r: Rect| unsafe {
        let mut p = POINT { x: r.x, y: r.y };
        let _ = ClientToScreen(h, &mut p);
        Rect { x: p.x, y: p.y, ..r }
    };
    let px = unsafe { GetDpiForWindow(h) as i32 * 14 / 96 };
    let escribir = |r: Rect, t: &str, f: Box<dyn FnOnce(String)>| editor::abrir(en_pantalla(r), t, px, f);
    let leer = |f: &dyn Fn(&App) -> Option<String>| con(|a| f(a)).flatten().unwrap_or_default();
    match a {
        Accion::Dibujar => super::dibujar_nueva(),
        Accion::CarpetaViva => super::carpeta_viva(),
        Accion::ElegirFondo => {
            if let Some(r) = archivos::elegir_fondo(h) {
                editar(|c| (c.fondo.archivo, c.fondo.activo) = (r, true));
            }
        }
        Accion::Bloqueo(p) => super::bloqueo::atender(h, p),
        Accion::CarpetaDeFondos => {
            if let Some(r) = archivos::elegir_carpeta(h) {
                editar(|c| {
                    let v = &mut c.general.carpetas_de_fondos;
                    if !v.iter().any(|x| x.eq_ignore_ascii_case(&r)) {
                        v.push(r);
                    }
                });
                con(|a| a.fondos.biblioteca = None);
                repintar();
            }
        }
        Accion::Alinear => super::alinear_todo(),
        Accion::EscribirComentario(r) => {
            let t = leer(&|a| Some(a.comentario.texto.clone()));
            editor::abrir_largo(en_pantalla(r), &t, px, crate::comentarios::MAXIMO, |n| {
                con(|a| {
                    if a.comentario.texto != n {
                        a.comentario = Comentario { texto: n, estado: Envio::Nada };
                    }
                });
                repintar();
            });
        }
        Accion::EnviarComentario => enviar_comentario(),
        Accion::ProbarEfecto(e) => {
            con(|a| a.animar_ventana(h, e));
        }
        Accion::IconoDeInicio => {
            if let Some(r) = archivos::elegir_archivo(h, "Elige una imagen", "PNG, ICO o JPG", "*.png;*.ico;*.jpg;*.jpeg") {
                if !crate::boton::vale(&r) || super::iconos::elegida(&r, 32).is_none() {
                    return aviso("Botón de Inicio", "No se puede usar ese archivo. Elige una imagen PNG, ICO o JPG.");
                }
                editar(|c| (c.barra.boton.archivo, c.barra.boton.icono) = (r, IconoInicio::Archivo));
            }
        }
        Accion::PackDeIconos => {
            if let Some(r) = archivos::elegir_carpeta(h) {
                editar(|c| (c.iconos.carpeta, c.iconos.activo) = (r, true));
            }
        }
        Accion::CursoresDeCarpeta => super::paquetes::cursores_de(h),
        Accion::CursorPropio(n) => {
            let puesto = con(|a| a.cfg.cursores.propios.contains_key(n)).unwrap_or(false);
            let mut ops = vec![item("Elegir un archivo…", true)];
            if puesto {
                ops.push(item("El que dibuja Desktyle", false));
            }
            match menu::mostrar(h, ops) {
                Some(true) => {
                    if let Some(r) = archivos::elegir_archivo(h, "Elige un cursor", "Cursores", "*.cur;*.ani") {
                        editar(|c| {
                            c.cursores.propios.insert(n.into(), r);
                        });
                    }
                }
                Some(false) => editar(|c| {
                    c.cursores.propios.remove(n);
                }),
                None => {}
            }
        }
        Accion::JuegoDeSonidos(j) => {
            if let Some(d) = con(|a| a.dir.clone()) {
                let v = super::sonidos::juego(&d, j);
                editar(|c| (c.sonidos.eventos, c.sonidos.activo) = (v, true));
                super::sonidos::probar(&d.join("sonidos").join(j).join("notificacion.wav").to_string_lossy());
            }
        }
        Accion::Sonido(n) => {
            let suyo = con(|a| a.cfg.sonidos.eventos.get(n).cloned()).flatten();
            let mut ops = vec![];
            if suyo.as_ref().is_some_and(|r| !r.is_empty()) {
                ops.push(item("Escucharlo", 0));
            }
            ops.extend([item("Elegir un archivo…", 1), item("Sin sonido", 2), item("El de Windows", 3)]);
            match menu::mostrar(h, ops) {
                Some(0) => super::sonidos::probar(&suyo.unwrap_or_default()),
                Some(1) => {
                    if let Some(r) = archivos::elegir_archivo(h, "Elige un sonido", "Sonidos", "*.wav") {
                        super::sonidos::probar(&r);
                        editar(|c| {
                            c.sonidos.eventos.insert(n.into(), r);
                        });
                    }
                }
                Some(2) => editar(|c| {
                    c.sonidos.eventos.insert(n.into(), String::new());
                }),
                Some(_) => editar(|c| {
                    c.sonidos.eventos.remove(n);
                }),
                None => {}
            }
        }
        Accion::GuardarPreset(p, encima) => {
            let id = super::paquetes::guardar(p, encima.as_deref());
            releer_presets(id.filter(|_| encima.is_none()));
        }
        Accion::PonerPreset(id) => super::paquetes::poner(&id),
        Accion::MenuPreset(id, p) => menu_de_preset(h, id, p),
        Accion::NombrarPreset(id, antes, r) => escribir(r, &antes, Box::new(move |n| {
            super::paquetes::renombrar(&id, &n);
            releer_presets(None);
        })),
        Accion::Importar => {
            super::paquetes::importar(h);
            releer_presets(None);
        }
        Accion::Excepto(r) => {
            let t = leer(&|a| Some(a.cfg.ventanas.excepto.clone()));
            escribir(r, &t, Box::new(|n| editar(|c| c.ventanas.excepto = n.trim().into())));
        }
        Accion::TraerFijados => super::dock::traer(),
        Accion::AbrirInicio => super::inicio::alternar(),
        Accion::MenuALaIzquierda => super::editar(|c| {
            c.usar_inicio(true);
            c.inicio.lado = Alineacion::Izquierda;
        }),
        Accion::AjustesDeLaBarra => archivos::abrir("ms-settings:taskbar"),
        Accion::PermisoDeAvisos => archivos::abrir("ms-settings:privacy-notifications"),
        Accion::ProbarEmergente => super::probar_emergente(),
        Accion::ColocarEmergentes => super::colocar_emergentes(),
        Accion::VerCambios => archivos::abrir_web(&pagina_de_cambios(PAGINA, None)),
        Accion::BuscarVersion => {
            con(|a| a.actualizar_buscar(true));
        }
        Accion::PaginaDeDescargas(r) => {
            let t = leer(&|a| a.ajustes.as_ref().and_then(|j| j.publicar.as_ref()?.pagina.clone()));
            escribir(r, &t, Box::new(|n| {
                if !n.trim().is_empty() {
                    super::publicar::poner_pagina(&n);
                }
                releer_publicar();
            }));
        }
        Accion::Publicar(f) => {
            f(h);
            releer_publicar();
        }
        Accion::CarpetaMusica => super::elegir_musica(),
        Accion::CorreoCuenta(r) => {
            let t = leer(&|a| Some(a.cfg.general.correo.cuenta.clone()));
            escribir(r, &t, Box::new(|n| {
                let n = n.trim().to_string();
                if con(|a| a.cfg.general.correo.cuenta != n).unwrap_or(false) {
                    super::clave_de_correo("");
                }
                editar(|c| c.general.correo.cuenta = n)
            }));
        }
        Accion::CorreoServidor(r) => {
            let t = leer(&|a| Some(a.cfg.general.correo.servidor.clone()));
            escribir(r, &t, Box::new(|n| editar(|c| c.general.correo.servidor = n.trim().into())));
        }
        Accion::CorreoClave(r) => editor::abrir_clave(en_pantalla(r), px, |n| {
            if !n.trim().is_empty() {
                super::clave_de_correo(&n);
            }
            repintar();
        }),
        Accion::CorreoPagina => archivos::abrir_web("https://myaccount.google.com/apppasswords"),
        Accion::CorreoOlvidar => {
            super::clave_de_correo("");
            editar(|c| c.general.correo = CuentaCorreo::default());
        }
        Accion::NuevoWidget(c) => super::nuevo_widget(c),
        Accion::ColorSuelto(n, r) => {
            fn color(c: &mut Config, n: u8) -> &mut Color {
                match n {
                    0 => &mut c.cursores.color,
                    1 => &mut c.cursores.borde,
                    12 => &mut c.cursores.clic.color_derecho,
                    20 => &mut c.cursores.clic.tinta.color,
                    21 => &mut c.cursores.clic.tinta.segundo,
                    22 => &mut c.cursores.clic.tinta.tono,
                    23 => &mut c.cursores.estela.tinta.color,
                    24 => &mut c.cursores.estela.tinta.segundo,
                    25 => &mut c.cursores.estela.tinta.tono,
                    3 => &mut c.ventanas.borde_color,
                    8 => &mut c.iconos.placa,
                    9 => &mut c.iconos.tinte_color,
                    10 => &mut c.barra.boton.color,
                    30 => &mut c.tareas.color,
                    31 => &mut c.tareas.linea,
                    4 => &mut c.ventanas.vestido.titulo,
                    5 => &mut c.ventanas.vestido.texto,
                    6 => &mut c.ventanas.vestido.titulo_detras,
                    7 => &mut c.ventanas.vestido.texto_detras,
                    _ => &mut c.cursores.acento,
                }
            }
            let t = con(|a| color(&mut a.cfg, n).hex()).unwrap_or_default();
            escribir(
                r,
                &t,
                Box::new(move |t| {
                    if let Some(v) = Color::leer(&t) {
                        editar(|c| *color(c, n) = v);
                    }
                }),
            );
        }
        Accion::ColorOnda(id, segundo, r) => {
            fn color(c: &mut Config, id: u32, segundo: bool) -> Option<&mut Color> {
                let w = c.parcela_mut(id)?.widget.as_mut()?;
                Some(if segundo { &mut w.onda_b } else { &mut w.onda_a })
            }
            let t = con(|a| color(&mut a.cfg, id, segundo).map(|c| c.hex())).flatten().unwrap_or_default();
            escribir(
                r,
                &t,
                Box::new(move |n| {
                    if let Some(nuevo) = Color::leer(&n) {
                        editar(|c| color(c, id, segundo).into_iter().for_each(|c| *c = nuevo));
                    }
                }),
            );
        }
        Accion::Eliminar(id) => super::eliminar(id),
        Accion::ElegirCarpeta(id) => {
            if let Some(r) = archivos::elegir_carpeta(h) {
                editar(|c| c.parcela_mut(id).into_iter().for_each(|p| p.carpeta = r.clone()));
            }
        }
        Accion::Nombre(id, r) => {
            let t = leer(&|a| Some(a.cfg.parcela(id)?.nombre.clone()));
            escribir(r, &t, Box::new(move |n| editar(|c| c.parcela_mut(id).into_iter().for_each(|p| p.nombre = n.trim().into()))));
        }
        Accion::Regla(id, r) => {
            let t = leer(&|a| Some(reglas::partes(&a.cfg.parcela(id)?.regla).2));
            escribir(
                r,
                &t,
                Box::new(move |n| {
                    editar(|c| {
                        if let Some(p) = c.parcela_mut(id) {
                            let (cats, exts, _) = reglas::partes(&p.regla);
                            p.regla = reglas::unir(&cats, &exts, &n);
                        }
                    })
                }),
            );
        }
        Accion::Extension(id, r) => escribir(
            r,
            "",
            Box::new(move |n| {
                let v = reglas::extensiones_escritas(&n);
                if !v.is_empty() {
                    editar(|c| c.parcela_mut(id).into_iter().for_each(|p| p.regla = reglas::con_extensiones(&p.regla, &v, true)));
                } else if !n.trim().is_empty() {
                    aviso("Tipo no válido", "Solo la extensión, como psd. Varias, con comas.");
                }
            }),
        ),
        Accion::CodigoColor(de, campo, r) => {
            let t = con(|a| estilo_de(&a.cfg, de).map(|mut e| campo(&mut e).hex())).flatten().unwrap_or_default();
            escribir(
                r,
                &t,
                Box::new(move |n| {
                    if let Some(nuevo) = Color::leer(&n) {
                        editar(|c| estilo_mut(c, de).into_iter().for_each(|e| *campo(e) = nuevo));
                    }
                }),
            );
        }
        Accion::Fuente(de) => {
            let Some((actual, familias)) = con(|a| (estilo_de(&a.cfg, de).map(|e| e.fuente).unwrap_or_default(), a.familias.clone())) else { return };
            let ops = familias.into_iter().map(|f| menu::Op::Marca(f.clone(), f == actual, f)).collect();
            if let Some(f) = menu::mostrar(h, ops) {
                editar(|c| estilo_mut(c, de).into_iter().for_each(|e| e.fuente = f.clone()));
            }
        }
        Accion::EscenaDe(id) => {
            let Some(ops) = con(|a| {
                let actual = a.cfg.parcela(id).map(|p| p.escena.clone()).unwrap_or_default();
                let mut v = vec![menu::Op::Marca(t("Todas las escenas").into(), actual.is_empty(), String::new()), menu::Op::Linea];
                v.extend(a.cfg.general.escenas.iter().map(|e| menu::Op::Marca(e.clone(), *e == actual, e.clone())));
                v
            }) else {
                return;
            };
            if let Some(e) = menu::mostrar(h, ops) {
                editar(|c| c.parcela_mut(id).into_iter().for_each(|p| p.escena = e.clone()));
            }
        }
        Accion::EscenaNueva(r) => escribir(
            r,
            "",
            Box::new(|n| {
                editar(|c| {
                    let n = n.trim().to_string();
                    if !n.is_empty() && !c.general.escenas.contains(&n) {
                        c.general.escenas.push(n);
                    }
                })
            }),
        ),
        Accion::EscenaNombre(vieja, r) => {
            let v = vieja.clone();
            escribir(
                r,
                &vieja,
                Box::new(move |n| {
                    editar(|c| {
                        let n = n.trim().to_string();
                        if n.is_empty() || c.general.escenas.contains(&n) {
                            return;
                        }
                        let todas = c.general.escenas.iter_mut().chain([&mut c.general.escena]).chain(c.parcelas.iter_mut().map(|p| &mut p.escena));
                        todas.filter(|e| **e == v).for_each(|e| *e = n.clone());
                    })
                }),
            );
        }
        Accion::Atajo(i, r) => {
            fn campo(c: &mut Config, i: usize) -> &mut String {
                let g = &mut c.general;
                match i {
                    0 => &mut g.atajo_ocultar,
                    1 => &mut g.atajo_frente,
                    3 => &mut c.inicio.atajo,
                    4 => &mut c.privado.atajo,
                    _ => &mut g.atajo_escena,
                }
            }
            let t = con(|a| campo(&mut a.cfg, i).clone()).unwrap_or_default();
            escribir(
                r,
                &t,
                Box::new(move |n| {
                    let n = n.trim().to_string();
                    if n.is_empty() || atajos::leer(&n).is_some() {
                        editar(|c| *campo(c, i) = n);
                    } else {
                        aviso("Atajo no válido", "Usa Ctrl, Alt, Mayús o Win y una tecla. Por ejemplo: Ctrl+Alt+H");
                    }
                }),
            );
        }
        Accion::Copiar => {
            if con(|a| a.crear_copia()) != Some(true) {
                aviso("Desktyle", "No se ha podido guardar la copia.");
            }
            releer_copias();
        }
        Accion::Restaurar(n) => {
            if preguntar("Restaurar copia", &tf("¿Volver a «{}»?\n\nPodrás deshacerlo con Ctrl + Z.", &[&n])) {
                if let Some(Err(e)) = con(|a| a.restaurar(&n)) {
                    aviso("No se ha podido restaurar", &e);
                }
                repintar();
            }
        }
        Accion::AbrirArchivo => {
            let ruta = con(|a| {
                a.guardar();
                a.archivo().to_string_lossy().into_owned()
            });
            if let Some(r) = ruta {
                let _ = std::process::Command::new("notepad.exe").arg(r).spawn();
            }
        }
        Accion::AlAzar(de) => {
            let [t, a, b, c] = azar();
            poner_tema(de, temas::generar(t * 360., 0.3 + 0.5 * a, [b, c, a]));
        }
        Accion::DelFondo(de) => {
            let Some(f) = con(|a| a.cfg.fondo.clone()) else { return };
            let img = super::fondos::a_la_vista(&f).iter().find_map(|r| iconos::imagen(r, 160));
            let px = img.map_or_else(|| vec![escritorio::color_liso(); 64], |i| i.px);
            let [a, b, c, _] = azar();
            poner_tema(de, temas::a_juego(temas::paleta(&px), [a, b, c]));
        }
    }
}

fn poner_tema(de: Option<u32>, t: Estilo) {
    editar(|c| estilo_mut(c, de).into_iter().for_each(|e| temas::aplicar(e, &t)));
}

fn releer_copias() {
    con(|a| {
        let v = a.copias();
        a.ajustes.iter_mut().for_each(|j| j.copias = v.clone());
    });
    repintar();
}

thread_local! {
    static ABAJO: Cell<bool> = const { Cell::new(false) };
    static MOVIDO: Cell<bool> = const { Cell::new(false) };
    static ENCIMA: Cell<u32> = const { Cell::new(0) };
    static PULSADO: Cell<u32> = const { Cell::new(0) };
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = punto(lp);
    let e = Entrada { x, y, abajo: ABAJO.get(), ..Default::default() };
    let neutro = Entrada { x, y, ..Default::default() };
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCCALCSIZE => {
            let r = lp.0 as *mut RECT;
            let arriba = (*r).top;
            let v = DefWindowProcW(h, m, wp, lp);
            (*r).top = arriba;
            if IsZoomed(h).as_bool() {
                (*r).top += borde(h);
                if barra_escondida() {
                    (*r).bottom -= 2;
                }
            }
            return v;
        }
        WM_NCHITTEST => {
            let v = DefWindowProcW(h, m, wp, lp);
            return if v.0 == HTCLIENT as isize { LRESULT(que_hay(h, lp) as isize) } else { v };
        }
        WM_NCACTIVATE => return DefWindowProcW(h, m, wp, LPARAM(-1)),
        WM_NCMOUSEMOVE => {
            let mut s = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut s);
            if ENCIMA.replace(wp.0 as u32) != wp.0 as u32 {
                let _ = InvalidateRect(Some(h), None, false);
            }
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_NCMOUSELEAVE => {
            ENCIMA.set(0);
            PULSADO.set(0);
            let _ = InvalidateRect(Some(h), None, false);
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if matches!(wp.0 as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE) => {
            PULSADO.set(wp.0 as u32);
            let _ = InvalidateRect(Some(h), None, false);
        }
        WM_NCLBUTTONUP if matches!(wp.0 as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE) => {
            if PULSADO.replace(0) == wp.0 as u32 {
                let orden = match wp.0 as u32 {
                    HTMINBUTTON => SC_MINIMIZE,
                    HTCLOSE => SC_CLOSE,
                    _ if IsZoomed(h).as_bool() => SC_RESTORE,
                    _ => SC_MAXIMIZE,
                };
                let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(orden as usize), lp);
            }
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut c = cursor();
            let _ = ScreenToClient(h, &mut c);
            cuadro(h, Entrada { x: c.x, y: c.y, ..Default::default() }, Some(dc));
            let _ = EndPaint(h, &ps);
        }
        WM_MOUSEMOVE => {
            MOVIDO.set(true);
            super::reloj::poner(h, T_CUADRO);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            ABAJO.set(true);
            SetCapture(h);
            cuadro(h, Entrada { pulsa: true, abajo: true, doble: m == WM_LBUTTONDBLCLK, ..neutro }, None);
        }
        WM_LBUTTONUP => {
            if MOVIDO.replace(false) {
                cuadro(h, e, None);
            }
            ABAJO.set(false);
            let _ = ReleaseCapture();
            cuadro(h, Entrada { suelta: true, ..neutro }, None);
            let _ = InvalidateRect(Some(h), None, false);
        }
        WM_TIMER if wp.0 == T_CUADRO => {
            super::reloj::visto(h, T_CUADRO);
            if MOVIDO.replace(false) || !seguir_cambio(h) {
                let mut c = cursor();
                let _ = ScreenToClient(h, &mut c);
                cuadro(h, Entrada { x: c.x, y: c.y, abajo: ABAJO.get(), ..Default::default() }, None);
            }
        }
        WM_TIMER => {
            let _ = KillTimer(Some(h), wp.0);
            if con(|a| a.ajustes.as_ref().is_some_and(|j| j.cambia.is_some())) == Some(true) {
                SetTimer(Some(h), wp.0, CUADRO_MS, None);
            } else if !mover_ayuda(h) {
                let _ = InvalidateRect(Some(h), None, false);
            }
        }
        WM_CAPTURECHANGED => ABAJO.set(false),
        WM_KEYDOWN if wp.0 == 'Z' as usize && GetKeyState(VK_CONTROL.0 as i32) < 0 => {
            con(|a| a.deshacer());
            repintar();
        }
        WM_MOUSEWHEEL => {
            let pasos = (wp.0 >> 16) as i16 as i32;
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let alto = r.bottom * 96 / GetDpiForWindow(h).max(96) as i32;
            con(|a| {
                if let Some(j) = &mut a.ajustes {
                    let tope = (j.alto - alto).max(0) as f32;
                    let (va, meta) = j.rueda.map_or((j.desplazado as f32, j.desplazado as f32), |r| (r.0, r.1));
                    let meta = (meta - pasos as f32 * 80. / 120.).clamp(0., tope);
                    if super::animar::activas() {
                        j.rueda = Some((va, meta, j.rueda.map_or_else(Instant::now, |r| r.2)));
                        super::reloj::poner(h, T_CUADRO);
                        return;
                    }
                    j.desplazado = meta.round() as i32;
                }
            });
            repintar();
        }
        WM_SIZE => {
            let _ = InvalidateRect(Some(h), None, false);
        }
        WM_GETMINMAXINFO => {
            let i = &mut *(lp.0 as *mut MINMAXINFO);
            let s = GetDpiForWindow(h).max(96) as i32;
            i.ptMinTrackSize = POINT { x: 720 * s / 96, y: 610 * s / 96 };
        }
        WM_DPICHANGED => {
            let r = de_rect(*(lp.0 as *const RECT));
            let _ = SetWindowPos(h, None, r.x, r.y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_DESTROY => {
            con(|a| {
                a.ajustes = None;
                a.fondos.biblioteca = None;
                a.familias = vec![];
                a.podar_iconos();
                a.texto.vaciar();
            });
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
