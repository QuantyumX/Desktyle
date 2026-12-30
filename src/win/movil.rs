//! The phone panel beside the Start menu. The data comes from the card that Phone Link leaves for Windows' own menu.

use super::inicio::ALTO_PIE;
use super::texto::{Texto, Tipo};
use super::util::*;
use super::{archivos, iconos, movimiento, App, M_PROGRAMAS};
use crate::color::Color;
use crate::geometria::{esc, Rect};
use crate::idioma::{t, tf};
use crate::lienzo::{premul, Imagen, Lienzo};
use crate::modelo::*;
use crate::movil::{conocida, cuantos, es_suya, leer, Fila, Movil};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::channel;
use std::time::{Duration, SystemTime};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::FOLDERID_LocalAppData;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const ANCHO: i32 = 236;
const FOTO: (i32, i32) = (45, 80);
const FILA: i32 = 36;
const RECIENTE: i32 = 52;
const RUTA: &str = r"Packages\Microsoft.YourPhone_8wekyb3d8bbwe\LocalState\StartMenu\StartMenuCompanion.json";

#[derive(Debug)]
pub enum Telefono {
    /// Phone Link has never prepared the card: there is no phone linked.
    Sin,
    Con { m: Movil<Imagen>, abierto: bool },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Parte {
    Fila(usize),
    Abrir,
}

/// White or black signs take the colour of the text. The rest stay as they are.
fn de_un_tono(i: &Imagen) -> bool {
    i.px.iter().all(|p| {
        let v = [p >> 16 & 255, p >> 8 & 255, p & 255];
        v.iter().max().zip(v.iter().min()).is_some_and(|(a, b)| a - b < 12)
    })
}

static VISTO: AtomicU8 = AtomicU8::new(0);

pub fn informe() -> &'static str {
    ["sin mirar", "sin tarjeta de Enlace Móvil", "Enlace Móvil cerrado", "se ve"][VISTO.load(Ordering::Relaxed) as usize]
}

fn traer() -> Telefono {
    let tel = mirar();
    VISTO.store(match &tel { Telefono::Sin => 1, Telefono::Con { abierto, .. } => 2 + *abierto as u8 }, Ordering::Relaxed);
    tel
}

fn mirar() -> Telefono {
    let Some(ruta) = archivos::conocida(&FOLDERID_LocalAppData).map(|l| l.join(RUTA)) else { return Telefono::Sin };
    let texto = std::fs::read_to_string(&ruta).ok();
    let Some(m) = texto.and_then(|t| leer(&t)) else { return Telefono::Sin };
    // Once Phone Link is closed, its card keeps saying "connected". One older than the program is from another time.
    let escrita = std::fs::metadata(&ruta).and_then(|m| m.modified()).ok();
    let abierto = cfg!(feature = "wine") || programa_abierto(&["phoneexperiencehost.exe"]).and_then(empezo).zip(escrita).is_some_and(|(a, b)| b >= a);
    Telefono::Con { m: m.convertir(|b| iconos::de_memoria(&b, 160).ok()), abierto }
}

fn empezo(pid: u32) -> Option<SystemTime> {
    const DE_1601_A_1970: u64 = 11_644_473_600;
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        let r = GetProcessTimes(p, a, b, c, d);
        let _ = CloseHandle(p);
        r.ok()?;
        let n = (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64;
        Some(SystemTime::UNIX_EPOCH + Duration::from_nanos(n * 100).checked_sub(Duration::from_secs(DE_1601_A_1970))?)
    }
}

impl Telefono {
    fn filas(&self, avisos: bool) -> Vec<(usize, &Fila<Imagen>)> {
        let Telefono::Con { m, abierto } = self else { return vec![] };
        m.filas.iter().enumerate().filter(|(_, f)| !f.reciente() || avisos && *abierto).collect()
    }

    pub fn direccion(&self, p: Parte) -> &str {
        match (self, p) {
            (Telefono::Con { m, .. }, Parte::Fila(n)) => m.filas.get(n).map_or("", |f| &f.abre),
            _ => "ms-phone:",
        }
    }

    pub fn previo(&self, p: Parte) -> Option<&str> {
        match (self, p) {
            (Telefono::Con { m, .. }, Parte::Fila(n)) => m.filas.get(n).map(|f| &*f.previo),
            _ => None,
        }
    }
}

struct Plano {
    foto: Rect,
    nombre: Rect,
    estado: Rect,
    titulo: Option<Rect>,
    partes: Vec<(Parte, Rect)>,
}

/// Only whole rows are shown, so nothing is cut at the bottom.
fn plano(tel: &Telefono, w: i32, h: i32, k: f32, avisos: bool) -> Plano {
    let s = |v| esc(v, k);
    let (m, pie) = (s(12), h - s(ALTO_PIE));
    let foto = Rect::new((w - s(FOTO.0)) / 2, s(22), s(FOTO.0), s(FOTO.1));
    let nombre = Rect::new(m, foto.aba() + s(10), w - 2 * m, s(22));
    let estado = Rect::new(m, nombre.aba() + s(2), w - 2 * m, s(26));
    let mut p = Plano { foto, nombre, estado, titulo: None, partes: vec![(Parte::Abrir, Rect::new(m, pie + (s(ALTO_PIE) - s(36)) / 2, w - 2 * m, s(36)))] };
    let mut y = estado.aba() + s(12);
    for (n, f) in tel.filas(avisos) {
        let alto = s(if f.reciente() { RECIENTE } else { FILA });
        let titulo = if f.reciente() && p.titulo.is_none() { s(38) } else { 0 };
        if y + titulo + alto > pie - s(4) {
            break;
        }
        if titulo > 0 {
            p.titulo = Some(Rect::new(m + s(8), y + s(6), w - 2 * m, s(30)));
        }
        y += titulo;
        p.partes.push((Parte::Fila(n), Rect::new(m, y, w - 2 * m, alto)));
        y += alto;
    }
    p
}

pub fn en(tel: &Telefono, r: Rect, k: f32, avisos: bool, x: i32, y: i32) -> Option<Parte> {
    plano(tel, r.w, r.h, k, avisos).partes.into_iter().find(|p| p.1.contiene(x - r.x, y - r.y)).map(|p| p.0)
}

/// Fits a picture in a box, whatever its size.
fn poner(l: &mut Lienzo, i: &Imagen, z: Rect, c: Color, alfa: u8) {
    let k = (z.w as f32 / i.w as f32).min(z.h as f32 / i.h as f32);
    let (w, h) = (i.w as f32 * k, i.h as f32 * k);
    let (x, y) = (z.x as f32 + (z.w as f32 - w) / 2., z.y as f32 + (z.h as f32 - h) / 2.);
    if de_un_tono(i) {
        let i = Imagen { px: i.px.iter().map(|p| premul(c, p >> 24)).collect(), ..*i };
        l.imagen_en(&i, x, y, w, h, alfa);
    } else {
        l.imagen_en(i, x, y, w, h, alfa);
    }
}

fn redondeada(l: &mut Lienzo, i: &Imagen, z: Rect, radio: f32) {
    let mut f = Imagen { w: z.w, h: z.h, px: vec![0; (z.w * z.h).max(0) as usize] };
    let k = (z.w as f32 / i.w as f32).max(z.h as f32 / i.h as f32) * 1.02;
    let (w, h) = (i.w as f32 * k, i.h as f32 * k);
    Lienzo::nuevo(z.w, z.h, &mut f.px).imagen_en(i, (z.w as f32 - w) / 2., (z.h as f32 - h) / 2., w, h, 255);
    l.imagen_redonda(&f, z.x, z.y, radio);
}

pub fn dibujar(txt: &mut Texto, tel: Option<&Telefono>, (w, h): (i32, i32), e: &Estilo, k: f32, avisos: bool, sobre: Option<Parte>) -> Option<Bufer> {
    let mut buf = Bufer::nuevo(w, h)?;
    let mut l = Lienzo::nuevo(w, h, buf.px());
    movimiento::marco(&mut l, Rect::new(0, 0, w, h), e, k, false);
    let Some(tel) = tel else { return Some(buf) };
    let s = |v| esc(v, k);
    let c = e.texto_color;
    let tipo = Tipo { familia: &e.fuente, px: s(13), negrita: false, color: c, alfa: 255, alin: Alineacion::Izquierda, varias: false, sombra: false };
    let p = plano(tel, w, h, k, avisos);
    let centro = Tipo { alin: Alineacion::Centro, ..tipo };

    let (fotos, nombre): (&[Imagen], &str) = match tel {
        Telefono::Sin => (&[], t("Tu teléfono")),
        Telefono::Con { m, .. } => (&m.fotos, &m.nombre),
    };
    if let Some(i) = fotos.first() {
        redondeada(&mut l, i, p.foto.dentro(s(2)), s(5) as f32);
    } else {
        l.caja(p.foto, s(7) as f32, e.acento, 60);
    }
    match fotos.get(1) {
        Some(i) => l.imagen_en(i, p.foto.x as f32, p.foto.y as f32, p.foto.w as f32, p.foto.h as f32, 255),
        None => l.contorno(p.foto, s(7) as f32, 2. * k, c, 150),
    }
    txt.dibujar(&mut l, nombre, p.nombre, &Tipo { px: s(14), negrita: true, ..centro });
    match tel {
        Telefono::Con { m, abierto: true } => {
            let (lado, hueco) = (s(16), s(10));
            let pequena = Tipo { px: s(12), alfa: 210, ..tipo };
            let letras = if m.bateria.is_empty() { 0 } else { txt.medir(&m.bateria, &pequena) + s(2) };
            let n = m.estado.len() as i32;
            let mut x = p.estado.x + (p.estado.w - n * lado - (n - 1).max(0) * hueco - if letras > 0 { letras + s(5) } else { 0 }) / 2;
            for i in &m.estado {
                poner(&mut l, i, Rect::new(x, p.estado.y + (p.estado.h - lado) / 2, lado, lado), c, 230);
                x += lado + hueco;
            }
            txt.dibujar(&mut l, &m.bateria, Rect::new(x - hueco + s(5), p.estado.y, letras + s(4), p.estado.h), &pequena);
        }
        Telefono::Con { .. } => txt.dibujar(&mut l, t("Abre Enlace Móvil para verlo"), p.estado, &Tipo { px: s(12), alfa: 180, ..centro }),
        Telefono::Sin => {
            let z = Rect::new(p.estado.x + s(8), p.estado.y + s(4), p.estado.w - s(16), s(60));
            txt.dibujar(&mut l, t("Vincúlalo con Enlace Móvil para verlo aquí."), z, &Tipo { px: s(12), alfa: 180, varias: true, ..centro });
        }
    }
    if let Some(z) = p.titulo {
        txt.dibujar(&mut l, t("Recientes"), z, &Tipo { px: s(12), negrita: true, alfa: 170, ..tipo });
    }
    for (parte, z) in &p.partes {
        if sobre == Some(*parte) {
            l.caja(*z, s(8) as f32, c, 24);
        }
        let Parte::Fila(n) = parte else {
            l.caja(Rect::new(s(MARGEN_LINEA), h - s(ALTO_PIE), w - s(2 * MARGEN_LINEA), s(1).max(1)), 0., c, 26);
            txt.dibujar(&mut l, t("Abrir Enlace Móvil"), *z, &Tipo { px: s(12), alfa: 210, ..centro });
            continue;
        };
        let Telefono::Con { m, .. } = tel else { continue };
        let f = &m.filas[*n];
        let titulo = conocida(&f.abre).map_or(f.titulo.as_str(), t);
        if !f.reciente() {
            if let Some(i) = &f.icono {
                poner(&mut l, i, Rect::new(z.x + s(12), z.y + (z.h - s(16)) / 2, s(16), s(16)), c, 230);
            }
            txt.dibujar(&mut l, titulo, Rect::new(z.x + s(42), z.y, z.w - s(50), z.h), &tipo);
            continue;
        }
        let ic = Rect::new(z.x + s(8), z.y + (z.h - s(32)) / 2, s(32), s(32));
        if let Some(i) = &f.icono {
            redondeada(&mut l, i, ic, s(5) as f32);
        }
        let (x, ancho) = (ic.der() + s(10), z.der() - ic.der() - s(14));
        txt.dibujar(&mut l, titulo, Rect::new(x, z.y + s(7), ancho, s(20)), &tipo);
        let detalle = match cuantos(f) {
            Some(1) => t("1 aviso nuevo").to_string(),
            Some(n) => tf("{} avisos nuevos", &[&n]),
            None => f.detalle.clone(),
        };
        txt.dibujar(&mut l, &detalle, Rect::new(x, z.y + s(26), ancho, s(18)), &Tipo { px: s(12), alfa: 170, ..tipo });
    }
    Some(buf)
}

const MARGEN_LINEA: i32 = 12;

impl App {
    /// Read on opening, on another thread. The menu shows the last one until it arrives.
    pub fn movil_leer(&mut self) {
        let ventana = self.hwnd.0 as isize;
        let (tx, rx) = channel();
        self.inicio.movil_llega = Some(rx);
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if tx.send(traer()).is_ok() {
                let _ = PostMessageW(Some(HWND(ventana as *mut _)), M_PROGRAMAS, WPARAM(0), LPARAM(0));
            }
        });
    }
}

pub fn abrir(url: &str) {
    if es_suya(url) {
        super::inicio::ir(url);
    }
}
