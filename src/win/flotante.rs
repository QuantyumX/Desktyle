//! Taskbar panels. Only the open one exists.

use super::aparatos::{self, Bluetooth, Redes, Sonido, Wifi};
use super::menu_barra::{Dibujo, Menu, Orden, Renglon};
use super::saltos::{self, Lista};
use super::tareas::{colores, signo_bateria, signo_red, signo_volumen, SIGNOS};
use super::texto::{Texto, Tipo};
use super::util::*;
use super::{animar, archivos, bandeja, con, dock, iconos, App};
use crate::lienzo::premul;
use crate::transicion::{suave, Mezcla, Paso, NORMAL};
use crate::tareas::Red;
use crate::color::Color;
use crate::fechas::*;
use crate::geometria::{esc, Rect};
use crate::idioma::{t, tf};
use crate::lienzo::{Imagen, Lienzo};
use crate::modelo::Alineacion;
use crate::tareas::Cosa;
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaFlotante");
const M_DATOS: u32 = WM_APP + 1;
const T_DATOS: usize = 1;
const T_FUERA: usize = 2;
const T_ENTRA: usize = 3;
const ENTRA: f32 = 0.15;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Que {
    Red,
    Bluetooth,
    Sonido,
    Bateria,
    Calendario,
    Ocultos,
    Menu,
}

enum Datos {
    Sonido(Sonido),
    Redes(Redes),
    Bluetooth(Bluetooth),
    Energia(Option<i32>, Option<usize>),
    Saltos(Option<Imagen>, Vec<Lista>),
}

static LLEGAN: Mutex<Vec<(isize, Datos)>> = Mutex::new(vec![]);

#[derive(Clone, PartialEq, Debug)]
enum Accion {
    Silencio,
    Volumen(Rect),
    VolumenDe(usize, Rect),
    SilencioDe(usize),
    Brillo(Rect),
    Energia(Rect),
    Salidas,
    Red(usize),
    Salida(usize),
    Mes(i32),
    Hoy,
    Dia(i32, i32, i32),
    Titulo,
    Ir(i32),
    Agenda,
    Aparato(usize),
    Enlazar(usize),
    PonerZona(bool),
    Wifi(usize),
    PonerWifi(bool),
    PonerBluetooth(bool),
    Aviso(usize),
    Pagina(&'static str),
    Orden(Orden),
}

pub struct Flotante {
    hwnd: HWND,
    que: Que,
    ancla: Option<Cosa>,
    menu: Option<Menu>,
    espera: Option<(u32, Option<Instant>)>,
    escala: f32,
    marco: Rect,
    zonas: Vec<(Rect, Accion)>,
    sobre: Option<Accion>,
    lleva: Option<Accion>,
    sonido: Option<Sonido>,
    redes: Option<Redes>,
    bluetooth: Option<Bluetooth>,
    brillo: Option<i32>,
    energia: Option<usize>,
    salidas: bool,
    red: Option<String>,
    entra: Paso,
    hoja: Option<((i32, Vista), Bufer)>,
    pasa: Option<(Bufer, i32, Paso)>,
    mes: i32,
    vista: Vista,
    dia: Option<(i32, i32, i32)>,
    baja: usize,
    caben: usize,
    teclado: bool,
}

impl Flotante {
    fn pasar_mes(&mut self, clave: (i32, Vista), buf: &mut Bufer, zona: Rect, (fondo, hueco): (u32, i32), animada: bool) -> bool {
        if !animada {
            (self.hoja, self.pasa) = (None, None);
            return false;
        }
        let nueva = buf.copia();
        if let Some((antes, vieja)) = self.hoja.take_if(|h| h.0 != clave) {
            let hacia = |antes: (i32, Vista)| if antes.1 != clave.1 { 0 } else { (clave.0 - antes.0).signum() };
            self.pasa = Some((vieja, hacia(antes), Paso::default()));
        }
        self.hoja = nueva.map(|b| (clave, b));
        let (Some((vieja, hacia, paso)), Some((_, nueva))) = (&mut self.pasa, &mut self.hoja) else { return false };
        let t = paso.avanza() / NORMAL;
        if t >= 1. || (vieja.w, vieja.h) != (buf.w, buf.h) {
            self.pasa = None;
            return false;
        }
        let w = buf.w as usize;
        let mut m = Mezcla { vieja: vieja.px(), nueva: nueva.px(), sale: buf.px(), w, fondo };
        match *hacia {
            0 => m.pagina(zona, (0, 0), t),
            n => m.hoja(zona, (0, n), hueco, t),
        }
        true
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Vista {
    Dias,
    Meses,
    Anos,
}

pub fn abierto(a: &App) -> bool {
    a.flotante.is_some()
}

pub fn cerrar_en(a: &mut App) {
    if let Some(f) = a.flotante.take() {
        unsafe {
            let _ = DestroyWindow(f.hwnd);
        }
    }
}

pub fn repintar(a: &mut App) {
    if a.flotante.is_some() {
        a.flotante_pintar();
    }
}

pub fn alternar(que: Que, ancla: Cosa) {
    let sigue = con(|a| {
        let igual = a.flotante.as_ref().is_some_and(|f| f.que == que);
        cerrar_en(a);
        !igual && a.tareas.sitio(ancla).is_some()
    });
    if sigue == Some(true) {
        abrir(que, Some(ancla), None);
    }
}

const PACIENCIA: Duration = Duration::from_millis(180);

pub fn abrir_menu(mut m: Menu) {
    let Some(p) = &m.pieza else { return abrir(Que::Menu, None, Some(m)) };
    let (ruta, mut quien, ventana) = (p.ruta.clone(), vec![p.quien.clone()], p.ventanas.first().copied());
    let px = esc(16, con(|a| a.tareas.escala).unwrap_or(1.));
    let (tx, rx) = channel();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Some(v) = ventana.map(dock::hwnd) {
            let mut pid = 0;
            GetWindowThreadProcessId(v, Some(&mut pid));
            quien.insert(0, dock::programa_de(v, pid));
        }
        let _ = tx.send((iconos::cargar(&ruta, px), saltos::de(&quien, px)));
        CoUninitialize();
    });
    let tarde = match rx.recv_timeout(PACIENCIA) {
        Ok((i, l)) => {
            (m.icono, m.listas) = (i, l);
            None
        }
        Err(_) => Some(rx),
    };
    abrir(Que::Menu, None, Some(m));
    let Some((rx, h)) = tarde.zip(con(|a| a.flotante.as_ref().map(|f| f.hwnd.0 as isize)).flatten()) else { return };
    std::thread::spawn(move || {
        if let Ok((i, l)) = rx.recv() {
            entregar(h, Datos::Saltos(i, l));
        }
    });
}

pub fn cerrar_menu(a: &mut App) {
    if a.flotante.as_ref().is_some_and(|f| f.que == Que::Menu) {
        cerrar_en(a);
    }
}

fn abrir(que: Que, ancla: Option<Cosa>, menu: Option<Menu>) {
    let ventana = con(|a| {
        cerrar_en(a);
        let e = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        let hwnd = unsafe { CreateWindowExW(e, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 10, 10, None, None, None, None) }.ok()?;
        a.flotante = Some(Flotante {
            hwnd,
            que,
            ancla,
            menu,
            espera: None,
            escala: a.tareas.escala,
            marco: Rect::default(),
            zonas: vec![],
            sobre: None,
            lleva: None,
            sonido: None,
            redes: None,
            bluetooth: None,
            brillo: None,
            energia: None,
            salidas: false,
            red: None,
            entra: Paso::default(),
            hoja: None,
            pasa: None,
            mes: 0,
            vista: Vista::Dias,
            dia: None,
            baja: 0,
            caben: 0,
            teclado: false,
        });
        let _ = unsafe { ShowWindow(hwnd, SW_SHOW) };
        a.flotante_pintar();
        preguntar(hwnd, que);
        if matches!(que, Que::Red | Que::Bluetooth) {
            unsafe { SetTimer(Some(hwnd), T_DATOS, 4000, None) };
        }
        Some(hwnd)
    })
    .flatten();
    if let Some(h) = ventana {
        unsafe {
            let _ = SetForegroundWindow(h);
            let _ = SetFocus(Some(h));
        }
    }
}

fn preguntar(h: HWND, que: Que) {
    hacer(h, que, || true);
}

fn hacer(h: HWND, que: Que, f: impl FnOnce() -> bool + Send + 'static) {
    if matches!(que, Que::Calendario | Que::Ocultos | Que::Menu) {
        return;
    }
    let v = h.0 as isize;
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        f();
        let d = match que {
            Que::Sonido => Datos::Sonido(aparatos::sonido()),
            Que::Red => Datos::Redes(aparatos::redes()),
            Que::Bluetooth => Datos::Bluetooth(aparatos::bluetooth()),
            _ => Datos::Energia(aparatos::brillo(), aparatos::energia(enchufado())),
        };
        entregar(v, d);
        CoUninitialize();
    });
}

fn entregar(h: isize, d: Datos) {
    LLEGAN.lock().unwrap_or_else(|e| e.into_inner()).push((h, d));
    let _ = unsafe { PostMessageW(Some(HWND(h as *mut _)), M_DATOS, WPARAM(0), LPARAM(0)) };
}

fn enchufado() -> bool {
    let mut b = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut b) }.is_ok() && b.ACLineStatus != 0
}

pub fn fecha_larga() -> String {
    crate::fechas::fecha_larga(&super::ahora().0)
}

struct Hoja<'a> {
    l: Lienzo<'a>,
    t: &'a mut Texto,
    s: f32,
    w: i32,
    y: i32,
    color: Color,
    acento: Color,
    sobre: Option<Accion>,
    zonas: Vec<(Rect, Accion)>,
}

const LADO: i32 = 14;

impl Hoja<'_> {
    fn s(&self, v: i32) -> i32 {
        esc(v, self.s)
    }

    fn texto(&mut self, x: &str, r: Rect, px: i32, alfa: u8, negrita: bool, alin: Alineacion) {
        self.t.dibujar(&mut self.l, x, r, &Tipo { familia: "Segoe UI", px: esc(px, self.s), negrita, color: self.color, alfa, alin, varias: false, sombra: false });
    }

    fn signo(&mut self, c: char, r: Rect, px: i32, color: Color) {
        self.t.dibujar(&mut self.l, &c.to_string(), r, &Tipo { familia: SIGNOS, px: esc(px, self.s), negrita: false, color, alfa: 255, alin: Alineacion::Centro, varias: false, sombra: false });
    }

    fn zona(&mut self, r: Rect, a: Accion) {
        if self.sobre.as_ref() == Some(&a) {
            self.l.caja(r, 0., self.color, 24);
        }
        self.zonas.push((r, a));
    }

    fn parrafo(&mut self, x: &str) {
        let tipo = Tipo { familia: "Segoe UI", px: self.s(13), negrita: false, color: self.color, alfa: 190, alin: Alineacion::Izquierda, varias: true, sombra: false };
        let w = self.w - 2 * self.s(LADO);
        let h = self.t.alto(x, &tipo, w);
        let r = Rect::new(self.s(LADO), self.y, w, h);
        self.t.dibujar(&mut self.l, x, r, &tipo);
        self.y += h + self.s(8);
    }

    fn fila(&mut self, signo: Option<char>, x: &str, debajo: &str, realce: bool, a: Option<Accion>) {
        let alto = self.s(if debajo.is_empty() { 40 } else { 52 });
        let r = Rect::new(0, self.y, self.w, alto);
        if realce {
            self.l.caja(r, 0., self.acento, 70);
        }
        if let Some(a) = a {
            self.zona(r, a);
        }
        let m = self.s(LADO);
        let mut x0 = m;
        if let Some(c) = signo {
            let color = self.color;
            self.signo(c, Rect::new(m, r.y, self.s(24), alto), 18, color);
            x0 += self.s(36);
        }
        let w = self.w - x0 - m;
        if debajo.is_empty() {
            self.texto(x, Rect::new(x0, r.y, w, alto), 14, 255, false, Alineacion::Izquierda);
        } else {
            self.texto(x, Rect::new(x0, r.y + self.s(6), w, self.s(21)), 14, 255, false, Alineacion::Izquierda);
            self.texto(debajo, Rect::new(x0, r.y + self.s(27), w, self.s(18)), 12, 170, false, Alineacion::Izquierda);
        }
        self.y += alto;
    }

    fn deslizador(&mut self, signo: char, v: f32, al_signo: Option<Accion>, a: impl Fn(Rect) -> Accion) {
        let alto = self.s(48);
        let (m, lado) = (self.s(LADO), self.s(32));
        let c = Rect::new(m - self.s(4), self.y + (alto - lado) / 2, lado, lado);
        if let Some(a) = al_signo {
            self.zona(c, a);
        }
        let color = self.color;
        self.signo(signo, c, 18, color);
        let (x, num) = (c.der() + self.s(10), self.s(40));
        let riel = Rect::new(x, self.y, self.w - x - num - m, alto);
        let (g, cy) = (self.s(2).max(1), self.y + alto / 2);
        let hasta = (riel.w as f32 * v.clamp(0., 1.)) as i32;
        self.l.caja(Rect::new(riel.x, cy - g / 2, riel.w, g), 0., color, 90);
        self.l.caja(Rect::new(riel.x, cy - g / 2, hasta, g), 0., self.acento, 255);
        let (pw, ph) = (self.s(8), self.s(24));
        self.l.caja(Rect::new(riel.x + hasta - pw / 2, cy - ph / 2, pw, ph), pw as f32 / 2., self.acento, 255);
        self.zonas.push((Rect { x: riel.x - pw, w: riel.w + 2 * pw, ..riel }, a(riel)));
        let n = ((v * 100.).round() as i32).to_string();
        self.texto(&n, Rect::new(riel.der(), self.y, num, alto), 16, 255, false, Alineacion::Derecha);
        self.y += alto;
    }

    fn paradas(&mut self, n: usize, a: impl Fn(Rect) -> Accion) {
        let (m, alto) = (self.s(LADO), self.s(34));
        let (pw, ph) = (self.s(8), self.s(24));
        let riel = Rect::new(m + pw / 2, self.y, self.w - 2 * m - pw, alto);
        let (g, cy) = (self.s(2).max(1), self.y + alto / 2);
        let hasta = riel.w * n.min(2) as i32 / 2;
        self.l.caja(Rect::new(riel.x, cy - g / 2, riel.w, g), 0., self.color, 90);
        self.l.caja(Rect::new(riel.x, cy - g / 2, hasta, g), 0., self.acento, 255);
        self.l.caja(Rect::new(riel.x + hasta - pw / 2, cy - ph / 2, pw, ph), pw as f32 / 2., self.acento, 255);
        self.zonas.push((Rect { x: riel.x - pw, w: riel.w + 2 * pw, ..riel }, a(riel)));
        self.y += alto;
    }

    fn red(&mut self, x: &Wifi, como: &str, abierta: bool, i: usize) {
        let (m, fila) = (self.s(LADO), self.s(56));
        let alto = fila + if abierta { self.s(48) } else { 0 };
        let todo = Rect::new(0, self.y, self.w, alto);
        if abierta {
            self.l.caja(todo, 0., self.acento, 90);
        }
        let r = Rect { h: fila, ..todo };
        self.zona(r, Accion::Red(i));
        let color = self.color;
        self.signo(signo_wifi(x.fuerza), Rect::new(m, r.y, self.s(28), fila), 22, color);
        if x.con_clave {
            self.signo('\u{E72E}', Rect::new(m + self.s(18), r.y + fila / 2, self.s(12), self.s(12)), 9, color);
        }
        let x0 = m + self.s(42);
        let w = self.w - x0 - m;
        self.texto(&x.nombre, Rect::new(x0, r.y + self.s(7), w, self.s(22)), 15, 255, false, Alineacion::Izquierda);
        self.texto(como, Rect::new(x0, r.y + self.s(29), w, self.s(18)), 12, 180, false, Alineacion::Izquierda);
        self.y += fila;
        if abierta {
            self.y += self.s(2);
            self.boton(t(if x.conectada { "Desconectar" } else { "Conectar" }), Accion::Wifi(i));
            self.y = todo.aba();
        }
    }

    fn vivo(&self) -> Color {
        self.acento.mezcla(self.color, 0.45)
    }

    fn ajustes(&mut self, x: &str, debajo: &str, a: Accion) {
        let m = self.s(LADO);
        self.y += self.s(6);
        let alto = self.s(if debajo.is_empty() { 34 } else { 54 });
        let r = Rect::new(0, self.y, self.w, alto);
        let encima = self.sobre.as_ref() == Some(&a);
        self.zonas.push((r, a));
        let tipo = Tipo { familia: "Segoe UI", px: self.s(15), negrita: false, color: if encima { self.color.mezcla(self.acento, 0.35) } else { self.vivo() }, alfa: 255, alin: Alineacion::Izquierda, varias: false, sombra: false };
        let z = Rect::new(m, r.y + self.s(4), self.w - 2 * m, self.s(24));
        self.t.dibujar(&mut self.l, x, z, &tipo);
        if !debajo.is_empty() {
            self.texto(debajo, Rect::new(m, r.y + self.s(29), self.w - 2 * m, self.s(18)), 12, 170, false, Alineacion::Izquierda);
        }
        self.y += alto;
    }

    fn boton(&mut self, x: &str, a: Accion) {
        let (m, w, h) = (self.s(LADO), self.s(150), self.s(32));
        let r = Rect::new(self.w - m - w, self.y, w, h);
        self.l.caja(r, 0., self.color, 48);
        if self.sobre.as_ref() == Some(&a) {
            self.l.contorno(r, 0., self.s(2) as f32, self.color, 120);
        }
        self.zonas.push((r, a));
        self.texto(x, r, 14, 255, false, Alineacion::Centro);
        self.y += h + self.s(12);
    }

    fn cuadros(&mut self, v: Vec<(char, &str, bool, Accion)>) {
        let (m, g) = (self.s(LADO), self.s(4));
        let w = (self.w - 2 * m - 2 * g) / 3;
        let y = self.y;
        for (i, (c, x, si, a)) in v.into_iter().enumerate() {
            self.y = y;
            self.cuadro(Rect::new(m + i as i32 * (w + g), y + self.s(8), w, self.s(84)), c, x, si, a);
        }
    }

    fn cuadro(&mut self, r: Rect, signo: char, x: &str, si: bool, a: Accion) {
        self.l.caja(r, 0., if si { self.acento } else { self.color }, if si { 255 } else { 28 });
        self.zona(r, a);
        let color = if si { self.acento.contraste() } else { self.color };
        self.signo(signo, Rect::new(r.x + self.s(8), r.y + self.s(6), self.s(20), self.s(22)), 16, color);
        let px = self.s(12);
        let tipo = Tipo { familia: "Segoe UI", px, negrita: false, color, alfa: 255, alin: Alineacion::Izquierda, varias: true, sombra: false };
        let ancho = r.w - self.s(12);
        let h = self.t.alto(x, &tipo, ancho).min(r.h - self.s(30));
        let abajo = Rect::new(r.x + self.s(8), r.aba() - h - self.s(5), ancho, h);
        self.t.dibujar(&mut self.l, x, abajo, &tipo);
        self.y = r.aba() + self.s(12);
    }
}

const FILA: i32 = 32;
const LINEA: i32 = 9;

impl Hoja<'_> {
    fn menu(&mut self, m: &Menu, tope: i32) {
        let (margen, x0, lado) = (self.s(12), self.s(40), self.s(16));
        self.y = self.s(4);
        for r in m.renglones(((tope - 2 * self.s(8)) / self.s(FILA)).max(1) as usize) {
            let z = Rect::new(0, self.y, self.w, self.s(if matches!(r, Renglon::Linea) { LINEA } else { FILA }));
            self.y = z.aba();
            let (d, x, o) = match r {
                Renglon::Linea => {
                    self.l.caja(Rect::new(margen, z.y + z.h / 2, z.w - 2 * margen, 1), 0., self.color, 50);
                    continue;
                }
                Renglon::Grupo(x) => {
                    self.texto(&x, Rect::new(margen, z.y, z.w - 2 * margen, z.h), 12, 160, false, Alineacion::Izquierda);
                    continue;
                }
                Renglon::Orden(d, x, o) => (d, x, o),
            };
            self.zona(z, Accion::Orden(o));
            let img = match d {
                Dibujo::Signo(c) => {
                    let color = self.color;
                    self.signo(c, Rect::new(margen, z.y, lado, z.h), if c == '\u{E8BB}' { 12 } else { 16 }, color);
                    None
                }
                Dibujo::Programa => m.icono.as_ref(),
                Dibujo::Salto(i, j) => m.salto(i, j).and_then(|s| s.icono.as_ref()),
                Dibujo::Nada => None,
            };
            if let Some(i) = img {
                self.l.imagen(i, margen + (lado - i.w) / 2, z.y + (z.h - i.h) / 2, 255);
            }
            self.texto(&x, Rect::new(x0, z.y, z.w - x0 - margen, z.h), 12, 255, false, Alineacion::Izquierda);
        }
        self.y += self.s(4);
    }
}

const POR_FILA: i32 = 4;

impl Hoja<'_> {
    fn calendario(&mut self, hoy: (i32, i32, i32), pasa: i32, vista: Vista, dia: Option<(i32, i32, i32)>) {
        let (m, x0, w) = (self.s(LADO), self.s(8), self.w);
        let (ano, mes) = sumar_meses(hoy.0, hoy.1, pasa);
        let decena = ano.div_euclid(10) * 10;
        let (y, lado) = (self.y + self.s(8), self.s(32));
        let nombre = match vista {
            Vista::Dias => format!("{} {ano}", t(MESES[(mes - 1) as usize])),
            Vista::Meses => ano.to_string(),
            Vista::Anos => format!("{decena}-{}", decena + 9),
        };
        let ancho = self.t.medir(&nombre, &Tipo { familia: "Segoe UI", px: self.s(15), negrita: false, color: self.color, alfa: 255, alin: Alineacion::Izquierda, varias: false, sombra: false });
        self.zona(Rect::new(m - self.s(6), y, ancho + self.s(12), lado), Accion::Titulo);
        self.texto(&nombre, Rect::new(m, y, w, lado), 15, 255, false, Alineacion::Izquierda);
        let salto = salto_de(vista);
        for (i, (c, n)) in [('\u{E70E}', -salto), ('\u{E70D}', salto)].into_iter().enumerate() {
            let r = Rect::new(w - m - (2 - i as i32) * (lado + self.s(6)), y, lado, lado);
            self.zona(r, Accion::Mes(n));
            let color = self.color;
            self.signo(c, r, 14, color);
        }
        self.y = y + lado + self.s(4);
        let arriba = self.y;
        let (cabeza, ch) = (self.s(28), self.s(40));
        let todo = cabeza + 6 * ch;
        if vista == Vista::Dias {
            let cw = (w - 2 * x0) / 7;
            for (i, d) in iniciales().into_iter().enumerate() {
                self.texto(d, Rect::new(x0 + i as i32 * cw, self.y, cw, cabeza), 12, 190, true, Alineacion::Centro);
            }
            let primero = dias_desde_1970(ano, mes, 1) - dia_semana(ano, mes, 1);
            for n in 0..42 {
                let f = fecha_de_dias(primero + n);
                let r = Rect::new(x0 + n % 7 * cw, arriba + cabeza + n / 7 * ch, cw, ch);
                self.casilla(r, &f.2.to_string(), f.1 == mes, f == hoy, dia == Some(f), Accion::Dia(f.0, f.1, f.2));
            }
        } else {
            let (cw, ch) = ((w - 2 * x0) / POR_FILA, todo / 4);
            for n in 0..16 {
                let r = Rect::new(x0 + n % POR_FILA * cw, arriba + n / POR_FILA * ch, cw, ch);
                if vista == Vista::Meses {
                    let (a, q) = (ano + n / 12, n % 12 + 1);
                    let x: String = t(MESES[(q - 1) as usize]).chars().take(3).collect();
                    self.casilla(r, &x, a == ano, (a, q) == (hoy.0, hoy.1), (a, q) == (ano, mes), Accion::Ir((a - hoy.0) * 12 + q - hoy.1));
                } else {
                    let a = decena - 2 + n;
                    self.casilla(r, &a.to_string(), (decena..decena + 10).contains(&a), a == hoy.0, a == ano, Accion::Ir((a - hoy.0) * 12 + mes - hoy.1));
                }
            }
        }
        self.y = arriba + todo + self.s(8);
        self.l.caja(Rect::new(0, self.y, w, 1), 0., self.color, 30);
        self.y += self.s(6);
        let e = dia.unwrap_or(hoy);
        let faltan = dias_desde_1970(e.0, e.1, e.2) - dias_desde_1970(hoy.0, hoy.1, hoy.2);
        let cuando = match faltan {
            0 => t("Hoy").to_string(),
            1 => t("Mañana").to_string(),
            -1 => t("Ayer").to_string(),
            n if n > 0 => tf("Dentro de {} días", &[&n]),
            n => tf("Hace {} días", &[&-n]),
        };
        let mut larga = crate::fechas::fecha_larga(&Ahora { ano: e.0, mes: e.1, dia: e.2, ..Default::default() });
        if e.0 != hoy.0 {
            larga = format!("{larga}, {}", e.0);
        }
        self.fila(None, &larga, &cuando, false, hay_agenda().then_some(Accion::Agenda));
    }

    fn casilla(&mut self, r: Rect, x: &str, suyo: bool, hoy: bool, elegido: bool, a: Accion) {
        let r = r.dentro(1);
        let (color, g) = (self.color, self.s(2));
        if hoy {
            self.l.caja(r, 0., self.acento, 255);
            let tipo = Tipo { familia: "Segoe UI", px: self.s(14), negrita: true, color: self.acento.contraste(), alfa: 255, alin: Alineacion::Centro, varias: false, sombra: false };
            self.t.dibujar(&mut self.l, x, r, &tipo);
        } else {
            self.texto(x, r, 14, if suyo { 240 } else { 110 }, false, Alineacion::Centro);
        }
        let encima = self.sobre.as_ref() == Some(&a);
        if elegido {
            if hoy {
                self.l.contorno(r.dentro(g), 0., (g / 2).max(1) as f32, self.acento.contraste(), 255);
            } else {
                let vivo = self.vivo();
                self.l.contorno(r, 0., g as f32, vivo, 255);
            }
        } else if encima {
            self.l.contorno(r, 0., g as f32, color, 110);
        }
        self.zonas.push((r, a));
    }

    fn raya(&mut self, desde: i32, baja: usize, caben: usize, hay: usize) {
        if caben >= hay {
            return;
        }
        let (alto, g) = (self.y - desde, self.s(3).max(2));
        let largo = (alto * caben as i32 / hay as i32).max(self.s(20));
        let y = desde + (alto - largo) * baja as i32 / (hay - caben).max(1) as i32;
        self.l.caja(Rect::new(self.w - g - 1, y, g, largo), 0., self.color, 120);
    }
}

fn salto_de(v: Vista) -> i32 {
    match v {
        Vista::Dias => 1,
        Vista::Meses => 12,
        Vista::Anos => 120,
    }
}

fn hay_agenda() -> bool {
    use windows::Win32::System::Registry::*;
    static HAY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAY.get_or_init(|| unsafe { RegGetValueW(HKEY_CLASSES_ROOT, w!("outlookcal"), w!("URL Protocol"), RRF_RT_ANY, None, None, None) }.is_ok())
}

fn signo_wifi(f: u32) -> char {
    match f {
        0..=25 => '\u{E872}',
        26..=50 => '\u{E873}',
        51..=75 => '\u{E874}',
        _ => '\u{E701}',
    }
}

impl App {
    fn flotante_pintar(&mut self) {
        let Some(f) = &self.flotante else { return };
        let Some(ancla) = f.menu.as_ref().map(|m| m.sitio).or_else(|| self.tareas.sitio(f.ancla?)) else { return };
        let escala = f.escala;
        let (h, que, s) = (f.hwnd, f.que, move |v: i32| esc(v, escala));
        let ocultos = if que == Que::Ocultos { self.tareas.guardados() } else { vec![] };
        let cols = (ocultos.len() as i32).clamp(1, 5);
        let w = match que {
            Que::Ocultos => cols * s(40),
            Que::Menu => s(256),
            _ => s(360),
        };
        let tope = if que == Que::Menu { self.monitores[0].area.h - self.tareas.marco.h - s(16) } else { s(620).min(self.monitores[0].area.h - s(16)) };
        let Some(mut buf) = Bufer::nuevo(w, tope) else { return };
        let dc = buf.dc;
        let (fondo, _, color) = colores(&self.cfg);
        let mut l = Lienzo::nuevo(w, tope, buf.px());
        l.caja(Rect::new(0, 0, w, tope), 0., fondo, 252);
        let mut p = Hoja { l, t: &mut self.texto, s: f.escala, w, y: 0, color, acento: self.cfg.estilo.acento.toque(), sobre: f.sobre.clone(), zonas: vec![] };
        let e = &self.tareas.estado;
        let (mut baja, mut caben, mut hay) = (0, 0, 0);
        let mut mes = None;
        match que {
            Que::Sonido => {
                p.y = p.s(6);
                let v = f.sonido.clone().unwrap_or_default();
                let puesta = v.salidas.iter().find(|x| x.puesta).map_or(t("Altavoces").to_string(), |x| x.nombre.clone());
                let mas = v.salidas.len() > 1 || !v.programas.is_empty();
                let y = p.y;
                p.fila(None, &puesta, "", false, mas.then_some(Accion::Salidas));
                if mas {
                    let r = Rect::new(w - p.s(44), y, p.s(30), p.s(40));
                    p.signo(if f.salidas { '\u{E70D}' } else { '\u{E70E}' }, r, 12, color);
                }
                if f.salidas && v.salidas.len() > 1 {
                    for (i, x) in v.salidas.iter().enumerate() {
                        p.fila(Some('\u{E7F5}'), &x.nombre, "", x.puesta, Some(Accion::Salida(i)));
                    }
                }
                p.deslizador(signo_volumen(e.nivel), e.nivel.0, Some(Accion::Silencio), Accion::Volumen);
                if f.salidas && !v.programas.is_empty() {
                    p.y += p.s(4);
                    let r = Rect::new(p.s(LADO), p.y, w, p.s(26));
                    p.texto(t("Programas"), r, 12, 170, true, Alineacion::Izquierda);
                    p.y += p.s(26);
                    for (i, x) in v.programas.iter().take(6).enumerate() {
                        let r = Rect::new(p.s(LADO), p.y, w - 2 * p.s(LADO), p.s(18));
                        p.texto(&x.nombre, r, 13, 235, false, Alineacion::Izquierda);
                        p.y += p.s(12);
                        p.deslizador(signo_volumen((x.nivel, x.silencio)), x.nivel, Some(Accion::SilencioDe(i)), |r| Accion::VolumenDe(i, r));
                    }
                }
                p.y += p.s(6);
                if f.salidas {
                    p.ajustes(t("Configuración de sonido"), "", Accion::Pagina("ms-settings:sound"));
                    p.y += p.s(6);
                }
            }
            Que::Bateria => {
                p.y = p.s(16);
                let (n, enchufada) = e.bateria.unwrap_or_default();
                let (m, alto) = (p.s(LADO), p.s(48));
                p.signo(signo_bateria((n, enchufada)), Rect::new(m, p.y, p.s(52), alto), 44, color);
                p.texto(&format!("{n}%"), Rect::new(m + p.s(64), p.y, p.s(110), alto), 34, 255, false, Alineacion::Izquierda);
                let como = match e.queda {
                    _ if enchufada && n >= 100 => t("Carga completa").to_string(),
                    _ if enchufada => t("Cargando").to_string(),
                    Some(q) => tf("Quedan {} h {} min", &[&(q / 3600), &(q / 60 % 60)]),
                    None => t("Usando la batería").to_string(),
                };
                p.texto(&como, Rect::new(m + p.s(174), p.y, w - 2 * m - p.s(174), alto), 14, 220, false, Alineacion::Derecha);
                p.y += alto + p.s(14);
                if let Some(q) = f.energia {
                    let modo = t(["Mayor duración de la batería", "Equilibrado", "Mejor rendimiento"][q.min(2)]);
                    let de = tf(if enchufada { "Modo de energía (con corriente): {}" } else { "Modo de energía (con batería): {}" }, &[&modo]);
                    p.texto(&de, Rect::new(m, p.y, w - 2 * m, p.s(20)), 13, 235, false, Alineacion::Izquierda);
                    p.y += p.s(18);
                    p.paradas(q, Accion::Energia);
                    let r = Rect::new(m, p.y, w - 2 * m, p.s(18));
                    p.texto(t("Dura más"), r, 12, 170, false, Alineacion::Izquierda);
                    p.texto(t("Rinde más"), r, 12, 170, false, Alineacion::Derecha);
                    p.y += p.s(28);
                }
                if let Some(b) = f.brillo {
                    p.texto(t("Brillo de la pantalla"), Rect::new(m, p.y, w, p.s(20)), 13, 235, false, Alineacion::Izquierda);
                    p.y += p.s(16);
                    p.deslizador('\u{E706}', b as f32 / 100., None, Accion::Brillo);
                }
                p.ajustes(t("Configuración de batería"), "", Accion::Pagina("ms-settings:batterysaver"));
                p.cuadros(vec![('\u{E863}', t("Ahorro de batería"), e.ahorro, Accion::Pagina("ms-settings:batterysaver"))]);
            }
            Que::Red => {
                p.y = p.s(6);
                let lista = f.redes.as_ref().map_or(&[][..], |r| &r.lista);
                if e.red.por == Red::Cable || !lista.iter().any(|x| x.conectada) {
                    p.fila(Some(signo_red(e.red.por)), t(e.red.nombre()), "", false, None);
                }
                match &f.redes {
                    None => p.parrafo(t("Buscando redes…")),
                    Some(r) => {
                        let queda = tope - p.y - p.s(if r.sin_permiso { 280 } else { 210 });
                        caben = ((queda - p.s(76)) / p.s(56)).max(1) as usize;
                        hay = lista.len();
                        baja = f.baja.min(hay.saturating_sub(caben));
                        let desde = p.y;
                        for (i, x) in lista.iter().enumerate().skip(baja).take(caben) {
                            let como = match x {
                                Wifi { conectada: true, .. } if e.red.sin_internet => "Sin internet",
                                Wifi { conectada: true, con_clave: true, .. } => "Conectado, protegida",
                                Wifi { conectada: true, .. } => "Conectado, abierta",
                                Wifi { con_clave: true, .. } => "Protegida",
                                _ => "Abierta",
                            };
                            let abierta = f.red.as_ref().map_or(x.conectada, |n| *n == x.nombre);
                            p.red(x, t(como), abierta, i);
                        }
                        p.raya(desde, baja, caben, hay);
                        if r.sin_permiso {
                            p.y += p.s(6);
                            p.parrafo(t("Para ver las redes, permite la ubicación a las aplicaciones de escritorio."));
                            p.ajustes(t("Abrir ese permiso"), "", Accion::Pagina("ms-settings:privacy-location"));
                        }
                    }
                }
                let x = p.y + p.s(4);
                p.l.caja(Rect::new(0, x, w, 1), 0., color, 30);
                p.y = x;
                p.ajustes(t("Configuración de red e Internet"), t("Cambia la configuración o crea una conexión nueva."), Accion::Pagina("ms-settings:network"));
                let mut v = vec![];
                if let Some(si) = f.redes.as_ref().and_then(|r| r.wifi) {
                    v.push(('\u{E701}', "Wi-Fi", si, Accion::PonerWifi(!si)));
                }
                v.push(('\u{E709}', t("Modo avión"), false, Accion::Pagina("ms-settings:network-airplanemode")));
                let zona = f.redes.as_ref().and_then(|r| r.zona);
                v.push(('\u{E704}', t("Zona con cobertura inalámbrica móvil"), zona == Some(true), zona.map_or(Accion::Pagina("ms-settings:network-mobilehotspot"), |si| Accion::PonerZona(!si))));
                p.cuadros(v);
            }
            Que::Bluetooth => {
                p.y = p.s(6);
                match &f.bluetooth {
                    None => p.parrafo(t("Buscando aparatos…")),
                    Some(Bluetooth { encendido: None, .. }) => p.parrafo(t("Este equipo no tiene Bluetooth o está apagado.")),
                    Some(b) => {
                        (caben, hay) = (8, b.aparatos.len());
                        baja = f.baja.min(hay.saturating_sub(caben));
                        let desde = p.y;
                        for (i, a) in b.aparatos.iter().enumerate().skip(baja).take(caben) {
                            let como = match a.bateria {
                                Some(n) => tf("Conectado, batería al {} %", &[&n]),
                                None => t(if a.conectado { "Conectado" } else { "Enlazado" }).to_string(),
                            };
                            p.fila(Some(a.forma.signo()), &a.nombre, &como, a.conectado, Some(Accion::Aparato(i)));
                            if f.red.as_ref() == Some(&a.nombre) {
                                p.y += p.s(4);
                                p.boton(t(if a.conectado { "Desconectar" } else { "Conectar" }), Accion::Enlazar(i));
                            }
                        }
                        p.raya(desde, baja, caben, hay);
                        if b.aparatos.is_empty() {
                            p.parrafo(t("No hay ningún aparato enlazado."));
                        }
                        let si = b.encendido == Some(true);
                        p.ajustes(t("Añadir o conectar un aparato"), "", Accion::Pagina("ms-settings:bluetooth"));
                        p.cuadros(vec![('\u{E702}', "Bluetooth", si, Accion::PonerBluetooth(!si))]);
                    }
                }
            }
            Que::Calendario => {
                let a = super::ahora().0;
                let m = p.s(LADO);
                let grande = Tipo { familia: if cfg!(feature = "wine") { "Segoe UI" } else { "Segoe UI Light" }, px: p.s(46), negrita: false, color, alfa: 255, alin: Alineacion::Izquierda, varias: false, sombra: false };
                let (z, z2) = (Rect::new(m, p.s(2), w - m, p.s(64)), Rect::new(m, p.s(64), w - 2 * m, p.s(22)));
                p.t.dibujar(&mut p.l, &super::tareas::hora(true).0, z, &grande);
                let tipo = Tipo { familia: "Segoe UI", px: p.s(15), color: p.vivo(), ..grande };
                p.t.dibujar(&mut p.l, &crate::fechas::fecha_larga(&a), z2, &tipo);
                p.zonas.push((Rect::new(0, p.s(62), w - m, p.s(26)), Accion::Hoy));
                p.y = p.s(100);
                p.l.caja(Rect::new(0, p.y, w, 1), 0., color, 30);
                p.calendario((a.ano, a.mes, a.dia), f.mes, f.vista, f.dia);
                mes = Some((f.mes, f.vista));
                p.ajustes(t("Configuración de fecha y hora"), "", Accion::Pagina("ms-settings:dateandtime"));
                p.y += p.s(6);
            }
            Que::Menu => p.menu(f.menu.as_ref().unwrap(), tope),
            Que::Ocultos => {
                let lado = p.s(40);
                for (i, a) in ocultos.iter().enumerate() {
                    let r = Rect::new(i as i32 % cols * lado, i as i32 / cols * lado, lado, lado);
                    p.zona(r, Accion::Aviso(i));
                    if let Some(img) = &a.imagen {
                        p.l.imagen(img, r.x + (lado - img.w) / 2, r.y + (lado - img.h) / 2, 255);
                    }
                    p.y = r.aba();
                }
                p.y = p.y.max(lado);
            }
        }
        let alto = p.y.min(tope);
        p.l.contorno(Rect::new(0, 0, w, alto), 0., 1., color, 50);
        let zonas = std::mem::take(&mut p.zonas);
        if let Some(z) = zonas.iter().find(|z| f.teclado && que != Que::Menu && f.sobre.as_ref() == Some(&z.1)) {
            p.l.contorno(z.0.dentro(1), 0., s(2) as f32, color, 255);
        }
        drop(p);
        let animada = self.cfg.tareas.animada && animar::activas();
        let mut sigue = false;
        if let (Some(clave), Some(f)) = (mes, &mut self.flotante) {
            sigue = f.pasar_mes(clave, &mut buf, Rect::new(1, s(144), w - 2, s(268)), (premul(fondo, 252), s(16)), animada);
        }
        let barra = self.tareas.marco;
        let x = if matches!(que, Que::Ocultos | Que::Menu) { (ancla.x + (ancla.w - w) / 2).min(barra.der() - w).max(barra.x) } else { barra.der() - w };
        let y = if barra.y >= alto { barra.y - alto } else { barra.aba() };
        let marco = Rect::new(x, y, w, alto);
        if let Some(f) = &mut self.flotante {
            (f.marco, f.zonas, f.baja, f.caben) = (marco, zonas, baja, caben.min(hay));
        }
        let mut asoma = marco;
        if let Some(f) = self.flotante.as_mut().filter(|f| animada && y < barra.y && !f.entra.terminado(ENTRA)) {
            let va = f.entra.avanza() / ENTRA;
            asoma.h = ((alto as f32 * suave(va)) as i32).clamp(1, alto);
            asoma.y = barra.y - asoma.h;
            sigue |= va < 1.;
        }
        if sigue {
            super::reloj::poner(h, T_ENTRA);
        } else {
            super::reloj::quitar(h, T_ENTRA);
        }
        unsafe { poner_capa(h, asoma, (0, 0), dc, 255) };
    }

    fn flotante_en(&self, x: i32, y: i32) -> Option<Accion> {
        self.flotante.as_ref()?.zonas.iter().rev().find(|z| z.0.contiene(x, y)).map(|z| z.1.clone())
    }

    fn flotante_deslizar(&mut self, x: i32, fin: bool) {
        let Some(f) = &mut self.flotante else { return };
        let v = |r: &Rect| ((x - r.x) as f32 / r.w.max(1) as f32).clamp(0., 1.);
        match f.lleva.clone() {
            Some(Accion::Volumen(r)) => self.tareas_nivel(v(&r)),
            Some(Accion::VolumenDe(i, r)) => {
                let Some(p) = f.sonido.as_mut().and_then(|s| s.programas.get_mut(i)) else { return };
                (p.nivel, p.silencio) = (v(&r), false);
                if fin {
                    let (p, h) = (p.clone(), f.hwnd);
                    hacer(h, Que::Sonido, move || {
                        aparatos::nivel_de(&p, p.nivel, false);
                        true
                    });
                }
            }
            Some(Accion::Brillo(r)) => {
                let n = (v(&r) * 100.).round() as i32;
                if f.brillo != Some(n) {
                    f.brillo = Some(n);
                    std::thread::spawn(move || aparatos::poner_brillo(n));
                }
            }
            Some(Accion::Energia(r)) => {
                let n = (v(&r) * 2.).round() as usize;
                f.energia = Some(n);
                if fin {
                    let h = f.hwnd;
                    hacer(h, Que::Bateria, move || aparatos::poner_energia(n, enchufado()));
                }
            }
            _ => return,
        }
        self.flotante_pintar();
    }

    fn flotante_pulsar(&mut self, a: Accion) -> Option<&'static str> {
        if a == Accion::Silencio {
            self.tareas_silencio();
            self.tareas_pintar();
            self.flotante_pintar();
            return None;
        }
        let f = self.flotante.as_mut()?;
        let h = f.hwnd;
        match a {
            Accion::Salidas => f.salidas = !f.salidas,
            Accion::Salida(i) => {
                let id = f.sonido.as_ref()?.salidas.get(i)?.id.clone();
                f.salidas = false;
                hacer(h, Que::Sonido, move || aparatos::poner_salida(&id));
            }
            Accion::SilencioDe(i) => {
                let p = f.sonido.as_mut()?.programas.get_mut(i)?;
                p.silencio = !p.silencio;
                let p = p.clone();
                hacer(h, Que::Sonido, move || {
                    aparatos::nivel_de(&p, p.nivel, p.silencio);
                    true
                });
            }
            Accion::Red(i) => {
                let r = f.redes.as_ref()?.lista.get(i)?;
                let abierta = f.red.as_ref().map_or(r.conectada, |n| *n == r.nombre);
                f.red = Some(if abierta { String::new() } else { r.nombre.clone() });
            }
            Accion::Mes(n) => f.mes += n,
            Accion::Hoy => (f.mes, f.dia, f.vista) = (0, None, Vista::Dias),
            Accion::Dia(a, m, d) => f.elegir_dia((a, m, d)),
            Accion::Titulo => f.vista = if f.vista == Vista::Dias { Vista::Meses } else { Vista::Anos },
            Accion::Ir(n) => (f.mes, f.vista) = (n, if f.vista == Vista::Anos { Vista::Meses } else { Vista::Dias }),
            Accion::Aparato(i) => {
                let n = &f.bluetooth.as_ref()?.aparatos.get(i)?.nombre;
                f.red = (f.red.as_ref() != Some(n)).then(|| n.clone());
            }
            Accion::Enlazar(i) => {
                let a = f.bluetooth.as_ref()?.aparatos.get(i)?.clone();
                f.red = None;
                hacer(h, Que::Bluetooth, move || {
                    let hecho = aparatos::enlazar(&a.nombre, !a.conectado);
                    if !hecho {
                        con_pagina("ms-settings:bluetooth");
                    }
                    hecho
                });
            }
            Accion::PonerZona(si) => {
                f.redes.as_mut()?.zona = Some(si);
                hacer(h, Que::Red, move || aparatos::poner_zona(si));
            }
            Accion::Wifi(i) => {
                let r = f.redes.as_ref()?.lista.get(i)?.clone();
                if r.conectada {
                    hacer(h, Que::Red, aparatos::desconectar);
                } else if let Some(p) = r.perfil {
                    hacer(h, Que::Red, move || aparatos::conectar(&p));
                } else {
                    return Some("ms-availablenetworks:");
                }
            }
            Accion::PonerWifi(si) => {
                f.redes.as_mut()?.wifi = Some(si);
                hacer(h, Que::Red, move || aparatos::poner_wifi(si));
            }
            Accion::PonerBluetooth(si) => {
                f.bluetooth.as_mut()?.encendido = Some(si);
                hacer(h, Que::Bluetooth, move || aparatos::poner_bluetooth(si));
            }
            Accion::Pagina(p) => return Some(p),
            _ => {}
        }
        self.flotante_pintar();
        None
    }

    fn flotante_datos(&mut self) {
        let Some(f) = &mut self.flotante else { return };
        let suyo = f.hwnd.0 as isize;
        let v = std::mem::take(&mut *LLEGAN.lock().unwrap_or_else(|e| e.into_inner()));
        for (h, d) in v {
            if h != suyo || f.lleva.is_some() {
                continue;
            }
            match d {
                Datos::Sonido(s) => f.sonido = Some(s),
                Datos::Redes(r) => f.redes = Some(r),
                Datos::Bluetooth(b) => f.bluetooth = Some(b),
                Datos::Energia(b, e) => (f.brillo, f.energia) = (b, e),
                Datos::Saltos(i, l) => {
                    if let Some(m) = &mut f.menu {
                        (m.icono, m.listas) = (i, l);
                    }
                }
            }
        }
        self.flotante_pintar();
    }
}

fn con_pagina(p: &str) {
    archivos::abrir(p);
}

impl Flotante {
    fn elegir_dia(&mut self, d: (i32, i32, i32)) {
        let hoy = super::ahora().0;
        self.dia = Some(d);
        self.mes = (d.0 - hoy.ano) * 12 + d.1 - hoy.mes;
        self.vista = Vista::Dias;
    }

    fn valor(&self, a: &Accion, nivel: f32) -> Option<(f32, f32, Rect)> {
        Some(match a {
            Accion::Volumen(r) => (nivel, 0.02, *r),
            Accion::VolumenDe(i, r) => (self.sonido.as_ref()?.programas.get(*i)?.nivel, 0.02, *r),
            Accion::Brillo(r) => (self.brillo? as f32 / 100., 0.05, *r),
            Accion::Energia(r) => (self.energia? as f32 / 2., 0.5, *r),
            _ => return None,
        })
    }

    fn paradas(&self) -> Vec<Accion> {
        self.zonas.iter().map(|z| z.1.clone()).filter(|a| !matches!(a, Accion::Dia(..) | Accion::Ir(_))).collect()
    }
}

impl App {
    fn flotante_empujar(&mut self, a: Accion, mas: bool) -> bool {
        let nivel = self.tareas.estado.nivel.0;
        let Some(f) = &mut self.flotante else { return false };
        let Some((v, paso, r)) = f.valor(&a, nivel) else { return false };
        let v = ((v / paso).round() * paso + if mas { paso } else { -paso }).clamp(0., 1.);
        f.lleva = Some(a);
        self.flotante_deslizar(r.x + (r.w as f32 * v).round() as i32, true);
        self.flotante.iter_mut().for_each(|f| f.lleva = None);
        self.tareas_pintar();
        true
    }

    fn flotante_tecla(&mut self, vk: VIRTUAL_KEY) -> bool {
        let apretada = |v: VIRTUAL_KEY| unsafe { GetKeyState(v.0 as i32) } < 0;
        let Some(f) = &mut self.flotante else { return false };
        if f.que == Que::Menu {
            match vk {
                VK_UP | VK_DOWN => mover(self, vk == VK_DOWN),
                VK_TAB => mover(self, !apretada(VK_SHIFT)),
                VK_HOME | VK_END => {
                    f.sobre = if vk == VK_HOME { f.zonas.first() } else { f.zonas.last() }.map(|z| z.1.clone());
                    self.flotante_pintar();
                }
                VK_RETURN | VK_SPACE => return true,
                _ => {}
            }
            return false;
        }
        let antes = f.sobre.clone().filter(|a| f.teclado && f.zonas.iter().any(|z| z.1 == *a));
        if vk == VK_TAB {
            let v = f.paradas();
            if v.is_empty() {
                return false;
            }
            let i = antes.and_then(|a| v.iter().position(|x| *x == a));
            let n = v.len();
            let i = match (i, apretada(VK_SHIFT)) {
                (Some(i), false) => (i + 1) % n,
                (Some(i), true) => (i + n - 1) % n,
                (None, false) => 0,
                (None, true) => n - 1,
            };
            (f.sobre, f.teclado) = (Some(v[i].clone()), true);
            self.flotante_pintar();
            return false;
        }
        if matches!(vk, VK_RETURN | VK_SPACE) && antes.is_some() {
            return true;
        }
        if f.que == Que::Calendario {
            self.calendario_tecla(vk, apretada(VK_CONTROL));
            return false;
        }
        if let (Some(a), VK_LEFT | VK_RIGHT) = (&antes, vk) {
            let a = a.clone();
            if self.flotante_empujar(a, vk == VK_RIGHT) {
                return false;
            }
        }
        if matches!(vk, VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT) {
            self.flotante_vecino(antes, vk);
        }
        false
    }

    fn flotante_vecino(&mut self, antes: Option<Accion>, vk: VIRTUAL_KEY) {
        let Some(f) = &mut self.flotante else { return };
        f.teclado = true;
        let Some(z) = antes.as_ref().and_then(|a| f.zonas.iter().find(|z| z.1 == *a)).map(|z| z.0) else {
            let fin = matches!(vk, VK_UP | VK_LEFT);
            f.sobre = if fin { f.zonas.last() } else { f.zonas.first() }.map(|z| z.1.clone());
            self.flotante_pintar();
            return;
        };
        let otra = |i: usize| match antes {
            Some(Accion::Red(_)) => Accion::Red(i),
            _ => Accion::Aparato(i),
        };
        let hay = match antes {
            Some(Accion::Red(_)) => f.redes.as_ref().map_or(0, |r| r.lista.len()),
            Some(Accion::Aparato(_)) => f.bluetooth.as_ref().map_or(0, |b| b.aparatos.len()),
            _ => 0,
        };
        if let Some(Accion::Red(i) | Accion::Aparato(i)) = antes {
            if vk == VK_DOWN && i + 1 >= f.baja + f.caben && i + 1 < hay {
                (f.baja, f.sobre) = (f.baja + 1, Some(otra(i + 1)));
                return self.flotante_pintar();
            }
            if vk == VK_UP && i == f.baja && i > 0 {
                (f.baja, f.sobre) = (f.baja - 1, Some(otra(i - 1)));
                return self.flotante_pintar();
            }
        }
        let c = |r: &Rect| (r.x + r.w / 2, r.y + r.h / 2);
        let (x, y) = c(&z);
        let mejor = f.zonas.iter().filter(|o| Some(&o.1) != antes.as_ref()).filter_map(|o| {
            let (ox, oy) = c(&o.0);
            let (va, lado) = match vk {
                VK_UP => (y - oy, (ox - x).abs()),
                VK_DOWN => (oy - y, (ox - x).abs()),
                VK_LEFT => (x - ox, 4 * (oy - y).abs()),
                _ => (ox - x, 4 * (oy - y).abs()),
            };
            let vale = va > 0 && (matches!(vk, VK_UP | VK_DOWN) || (oy - y).abs() < z.h.max(o.0.h) / 2);
            vale.then_some((va * 2 + lado / 2, o))
        });
        if let Some((_, o)) = mejor.min_by_key(|m| m.0) {
            f.sobre = Some(o.1.clone());
        }
        self.flotante_pintar();
    }

    fn calendario_tecla(&mut self, vk: VIRTUAL_KEY, control: bool) {
        let Some(f) = &mut self.flotante else { return };
        (f.teclado, f.sobre) = (false, None);
        let hoy = super::ahora().0;
        let paso = match vk {
            VK_LEFT => -1,
            VK_RIGHT => 1,
            VK_UP => if f.vista == Vista::Dias { -7 } else { -POR_FILA },
            VK_DOWN => if f.vista == Vista::Dias { 7 } else { POR_FILA },
            _ => 0,
        };
        match (vk, f.vista) {
            (VK_HOME, _) => (f.mes, f.dia, f.vista) = (0, None, Vista::Dias),
            (VK_PRIOR, v) => f.mes -= salto_de(v),
            (VK_NEXT, v) => f.mes += salto_de(v),
            (VK_UP, Vista::Dias) if control => f.vista = Vista::Meses,
            (VK_UP, _) if control => f.vista = Vista::Anos,
            (VK_DOWN, Vista::Anos) if control => f.vista = Vista::Meses,
            (VK_DOWN, _) if control => f.vista = Vista::Dias,
            (VK_RETURN | VK_SPACE, Vista::Anos) => f.vista = Vista::Meses,
            (VK_RETURN | VK_SPACE, _) => f.vista = Vista::Dias,
            (_, Vista::Dias) if paso != 0 => {
                let (a, m) = sumar_meses(hoy.ano, hoy.mes, f.mes);
                let e = f.dia.unwrap_or((hoy.ano, hoy.mes, hoy.dia));
                let d = if (e.0, e.1) == (a, m) { fecha_de_dias(dias_desde_1970(e.0, e.1, e.2) + paso) } else { (a, m, 1) };
                f.elegir_dia(d);
            }
            (_, Vista::Meses) => f.mes += paso,
            (_, Vista::Anos) => f.mes += 12 * paso,
            _ => return,
        }
        self.flotante_pintar();
    }

    fn flotante_rueda(&mut self, sube: bool) {
        let Some(f) = &mut self.flotante else { return };
        if let Some(a) = f.sobre.clone().filter(|_| f.que != Que::Calendario) {
            if self.flotante_empujar(a, sube) {
                return;
            }
        }
        let Some(f) = &mut self.flotante else { return };
        match f.que {
            Que::Calendario => f.mes += if sube { -1 } else { 1 } * salto_de(f.vista),
            Que::Red | Que::Bluetooth => f.baja = if sube { f.baja.saturating_sub(1) } else { f.baja + 1 },
            Que::Sonido => {
                let n = (self.tareas.estado.nivel.0 + if sube { 0.02 } else { -0.02 }).clamp(0., 1.);
                self.tareas_nivel(n);
                self.tareas_pintar();
            }
            _ => return,
        }
        self.flotante_pintar();
    }
}

fn activar(c: Accion) {
    if a_su_programa(Some(c.clone()), WM_LBUTTONDOWN) {
        a_su_programa(Some(c), WM_LBUTTONUP);
        return;
    }
    let c = Some(c);
    if !elegir(&c) {
        seguir(c.unwrap());
    }
}

fn seguir(c: Accion) {
    if c == Accion::Agenda {
        let d = con(|a| {
            let d = a.flotante.as_ref().and_then(|f| f.dia);
            cerrar_en(a);
            d
        });
        let hoy = super::ahora().0;
        let (a, m, d) = d.flatten().unwrap_or((hoy.ano, hoy.mes, hoy.dia));
        return archivos::abrir(&format!("outlookcal:open?launchdate={a}-{m:02}-{d:02}"));
    }
    if let Some(p) = con(|a| a.flotante_pulsar(c)).flatten() {
        con(cerrar_en);
        archivos::abrir(p);
    }
}

fn elegir(a: &Option<Accion>) -> bool {
    let Some(Accion::Orden(o)) = *a else { return false };
    let m = con(|a| {
        let m = a.flotante.as_mut().and_then(|f| f.menu.take());
        cerrar_en(a);
        m
    });
    if let Some(m) = m.flatten() {
        m.hacer(o);
    }
    true
}

fn mover(a: &mut App, baja: bool) {
    let Some(f) = a.flotante.as_mut().filter(|f| f.que == Que::Menu && !f.zonas.is_empty()) else { return };
    let n = f.zonas.len();
    let i = match f.zonas.iter().position(|z| f.sobre.as_ref() == Some(&z.1)) {
        Some(i) => (i + if baja { 1 } else { n - 1 }) % n,
        None if baja => 0,
        None => n - 1,
    };
    f.sobre = Some(f.zonas[i].1.clone());
    a.flotante_pintar();
}

unsafe fn sigue(f: &mut Flotante) -> bool {
    let Some((pid, desde)) = f.espera else { return false };
    let delante = GetForegroundWindow();
    let mut suyo = 0;
    GetWindowThreadProcessId(delante, Some(&mut suyo));
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if GetGUIThreadInfo(0, &mut g).is_ok() && (g.flags & (GUI_INMENUMODE | GUI_POPUPMENUMODE)).0 != 0 {
        return true;
    }
    let mut r = RECT::default();
    let _ = GetWindowRect(delante, &mut r);
    let estilo = GetWindowLongW(delante, GWL_STYLE) as u32;
    let visible = IsWindowVisible(delante).as_bool() && r.right > r.left && r.bottom > r.top;
    if suyo == pid && visible {
        return estilo & WS_CAPTION.0 != WS_CAPTION.0 && r.right - r.left < 700 && r.bottom - r.top < 900;
    }
    let Some(desde) = desde else { return suyo == pid };
    if desde.elapsed() < Duration::from_millis(600) {
        return true;
    }
    f.espera = Some((pid, None));
    let p = cursor();
    suyo == pid && f.marco.contiene(p.x, p.y)
}

fn a_su_programa(a: Option<Accion>, m: u32) -> bool {
    let Some(Accion::Aviso(i)) = a else { return false };
    if let Some(i) = con(|a| a.tareas.guardados().get(i).cloned()).flatten() {
        if m == WM_RBUTTONUP {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(dock::hwnd(i.ventana), Some(&mut pid)) };
            con(|a| a.flotante.iter_mut().for_each(|f| f.espera = Some((pid, Some(Instant::now())))));
        } else if m != WM_MOUSEMOVE {
            con(|a| a.flotante.iter_mut().for_each(|f| f.espera = None));
        }
        bandeja::raton(&i, m);
    }
    true
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = punto(lp);
    let en = || con(|a| a.flotante_en(x, y)).flatten();
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_ACTIVATE if wp.0 & 0xFFFF == WA_INACTIVE as usize => {
            SetTimer(Some(h), T_FUERA, 60, None);
        }
        WM_TIMER if wp.0 == T_FUERA => {
            let _ = KillTimer(Some(h), T_FUERA);
            if GetForegroundWindow() != h {
                con(|a| {
                    let Some(f) = a.flotante.as_mut().filter(|f| f.hwnd == h) else { return };
                    if sigue(f) {
                        SetTimer(Some(h), T_FUERA, 100, None);
                    } else {
                        cerrar_en(a);
                    }
                });
            }
        }
        WM_TIMER if wp.0 == T_ENTRA => {
            super::reloj::visto(h, T_ENTRA);
            con(repintar);
        }
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => {
            con(cerrar_en);
        }
        WM_KEYDOWN => {
            if con(|a| a.flotante_tecla(VIRTUAL_KEY(wp.0 as u16))) == Some(true) {
                if let Some(c) = con(|a| a.flotante.as_ref().and_then(|f| f.sobre.clone())).flatten() {
                    activar(c);
                }
            }
        }
        M_DATOS => {
            con(|a| a.flotante_datos());
        }
        WM_TIMER => {
            if let Some(q) = con(|a| a.flotante.as_ref().filter(|f| f.lleva.is_none()).map(|f| f.que)).flatten() {
                preguntar(h, q);
            }
        }
        WM_MOUSEMOVE => {
            let mut s = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut s);
            let c = en();
            a_su_programa(c.clone(), m);
            con(|a| {
                let Some(f) = &mut a.flotante else { return };
                if f.lleva.is_some() {
                    a.flotante_deslizar(x, false);
                } else if f.sobre != c && (c.is_some() || !f.teclado) {
                    (f.sobre, f.teclado) = (c.clone(), false);
                    a.flotante_pintar();
                }
                let nombre = match c {
                    Some(Accion::Silencio | Accion::SilencioDe(_)) => Some(t("Silenciar").to_string()),
                    Some(Accion::Mes(n)) => Some(t(match n {
                        -1 => "Mes anterior",
                        1 => "Mes siguiente",
                        n if n < 0 => "Anterior",
                        _ => "Siguiente",
                    }).to_string()),
                    Some(Accion::Aviso(i)) => a.tareas.texto_oculto(i),
                    _ => None,
                };
                a.letrero_sobre(h, nombre.as_deref());
            });
        }
        WM_MOUSELEAVE => {
            con(|a| {
                if let Some(f) = &mut a.flotante {
                    f.sobre = None;
                    a.flotante_pintar();
                }
                a.letrero_sobre(h, None);
            });
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let c = en();
            if a_su_programa(c.clone(), m) {
                SetCapture(h);
                con(|a| a.flotante.iter_mut().for_each(|f| f.lleva = c.clone()));
                return LRESULT(0);
            }
            if matches!(c, Some(Accion::Volumen(_) | Accion::VolumenDe(..) | Accion::Brillo(_) | Accion::Energia(_))) {
                SetCapture(h);
                con(|a| {
                    if let Some(f) = &mut a.flotante {
                        f.lleva = c;
                    }
                    a.flotante_deslizar(x, false);
                });
            }
        }
        WM_LBUTTONUP => {
            let c = en();
            if let Some(Accion::Aviso(i)) = con(|a| a.flotante.as_mut().and_then(|f| f.lleva.take_if(|l| matches!(l, Accion::Aviso(_))))).flatten() {
                let _ = ReleaseCapture();
                if c != Some(Accion::Aviso(i)) {
                    let p = cursor();
                    if let Some(i) = con(|a| a.tareas.guardados().get(i).cloned().filter(|_| a.tareas.marco.contiene(p.x, p.y))).flatten() {
                        super::tareas::dejar_aviso(&i, true);
                    }
                    return LRESULT(0);
                }
            }
            if a_su_programa(c.clone(), m) || elegir(&c) {
                return LRESULT(0);
            }
            let llevaba = con(|a| {
                let hay = a.flotante.as_ref().is_some_and(|f| f.lleva.is_some());
                if hay {
                    a.flotante_deslizar(x, true);
                    a.flotante.iter_mut().for_each(|f| f.lleva = None);
                }
                hay
            }) == Some(true);
            let _ = ReleaseCapture();
            if let Some(c) = c.filter(|_| !llevaba) {
                seguir(c);
            }
        }
        WM_CAPTURECHANGED => {
            con(|a| a.flotante.iter_mut().for_each(|f| f.lleva = None));
        }
        WM_RBUTTONDOWN | WM_RBUTTONUP => {
            let c = en();
            if !a_su_programa(c.clone(), m) && m == WM_RBUTTONUP {
                elegir(&c);
            }
        }
        WM_MOUSEWHEEL => {
            let sube = (wp.0 >> 16) as i16 > 0;
            con(|a| a.flotante_rueda(sube));
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
