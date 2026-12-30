//! Start menu window.

use super::{movil, movimiento};
use super::menu::{self, item, Op};
use super::tareas::SIGNOS;
use super::texto::Tipo;
use super::util::*;
use super::{ajustes, archivos, con, App, M_PROGRAMAS};
use crate::color::Color;
use crate::geometria::{esc, Rect};
use crate::idioma::{t, tf};
use crate::inicio::{self, Programa};
use crate::lienzo::Lienzo;
use crate::modelo::*;
use crate::opciones;
use crate::reglas::Elemento;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use windows::core::{implement, w, Ref, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: PCWSTR = w!("ParcelaInicio");
const T_PARPADEO: usize = 1;
const T_SOLTAR: usize = 2;

const MARGEN: i32 = 20;
const ALTO_BUSCADOR: i32 = 44;
pub const ALTO_PIE: i32 = 56;
const ALTO_TITULO: i32 = 34;
const ALTO_CABECERA: i32 = 40;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cosa {
    Programa(usize),
    Opcion(usize),
    Carpeta(usize),
    Energia(Energia),
    Ajustes,
    Ficha(usize),
    Atras,
    Abrir,
    Movil(movil::Parte),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Energia {
    Bloquear,
    Suspender,
    Reiniciar,
    Apagar,
}

const ENERGIAS: [(Energia, &str); 4] =
    [(Energia::Bloquear, "Bloquear"), (Energia::Suspender, "Suspender"), (Energia::Reiniciar, "Reiniciar"), (Energia::Apagar, "Apagar")];

const CARPETAS: [(&str, &str); 4] =
    [("Documentos", "shell:Personal"), ("Descargas", "shell:Downloads"), ("Imágenes", "shell:My Pictures"), ("Configuración", "ms-settings:")];

const PAGINAS: [(&str, char, &str); 18] = [
    ("Red", '\u{E701}', "ms-settings:network-status"),
    ("Bluetooth", '\u{E702}', "ms-settings:bluetooth"),
    ("Pantalla", '\u{E7F4}', "ms-settings:display"),
    ("Sonido", '\u{E767}', "ms-settings:sound"),
    ("Personalización", '\u{E771}', "ms-settings:personalization"),
    ("Aplicaciones", '\u{E71D}', "ms-settings:appsfeatures"),
    ("Windows Update", '\u{E895}', "ms-settings:windowsupdate"),
    ("Almacenamiento", '\u{EDA2}', "ms-settings:storagesense"),
    ("Energía y suspensión", '\u{E83F}', "ms-settings:powersleep"),
    ("Notificaciones", '\u{EA8F}', "ms-settings:notifications"),
    ("Aplicaciones de inicio", '\u{E768}', "ms-settings:startupapps"),
    ("Impresoras", '\u{E749}', "ms-settings:printers"),
    ("Ratón", '\u{E962}', "ms-settings:mousetouchpad"),
    ("Escritura", '\u{E765}', "ms-settings:typing"),
    ("Fecha y hora", '\u{E775}', "ms-settings:dateandtime"),
    ("Tu cuenta", '\u{E77B}', "ms-settings:yourinfo"),
    ("Privacidad", '\u{E72E}', "ms-settings:privacy"),
    ("Acerca de este equipo", '\u{E946}', "ms-settings:about"),
];
const CONFIGURACION: usize = 3;
const MAXIMO: usize = 400;

#[derive(Default)]
struct Vista {
    cual: usize,
    dir: String,
    por: Vec<String>,
    fichas: Vec<Programa>,
    de: Vec<(bool, u64)>,
    llegan: Option<Receiver<std::io::Result<Vec<Elemento>>>>,
    falla: bool,
    elegidas: HashSet<usize>,
}

impl Vista {
    fn nombre(&self) -> String {
        let dentro = if self.por.is_empty() { None } else { Path::new(&self.dir).file_name().map(|n| n.to_string_lossy().into_owned()) };
        dentro.unwrap_or_else(|| t(CARPETAS[self.cual].0).into())
    }

    fn sitio(&self) -> String {
        if self.por.is_empty() { CARPETAS[self.cual].1.into() } else { self.dir.clone() }
    }
}

fn carpeta_del_pie(i: usize) -> Option<String> {
    let id = [&FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures].get(i).copied()?;
    archivos::conocida(id).map(|r| r.to_string_lossy().into_owned())
}

#[derive(Default)]
pub struct Inicio {
    vista: Option<Vista>,
    clic: Option<(std::time::Instant, (i32, i32), String)>,
    desde: Option<(usize, i32, i32)>,
    sujeto: bool,
    sin_foco: bool,
    pulsado: bool,
    ya: bool,
    pub previsto: bool,
    vivos: (i32, HashSet<String>),
    destino: Option<Cosa>,
    sin_sitio: bool,
    hwnd: Option<HWND>,
    programas: Vec<Programa>,
    ultimas: HashMap<String, u64>,
    llegan: Option<Receiver<Vec<Programa>>>,
    halladas: RefCell<(String, Vec<usize>)>,
    /// Windows' own list, only while something is typed.
    extras: std::cell::OnceCell<Vec<opciones::Extra>>,
    texto: String,
    bajado: i32,
    elegido: usize,
    sobre: Option<Cosa>,
    marco: Rect,
    /// Where the menu itself and the phone go, inside `marco`.
    menu: Rect,
    panel: Option<Rect>,
    pub movil: Option<movil::Telefono>,
    pub movil_llega: Option<Receiver<movil::Telefono>>,
    escala: f32,
    cinta: Option<movimiento::Cinta>,
    cursor_visible: bool,
    pub sin_tecla: bool,
}

struct Plano {
    titulos: Vec<(&'static str, i32)>,
    celdas: Vec<(Cosa, Rect)>,
    alto: i32,
}

fn leer() -> Vec<Programa> {
    let todos = || -> windows::core::Result<Vec<Programa>> {
        unsafe {
            let carpeta: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
            let uno: IEnumShellItems = carpeta.BindToHandler(None, &BHID_EnumItems)?;
            let mut v = vec![];
            loop {
                let mut i = [None];
                let mut n = 0;
                if uno.Next(&mut i, Some(&mut n)).is_err() || n == 0 {
                    break;
                }
                let Some(i) = &i[0] else { break };
                let dato = |que| {
                    let p = i.GetDisplayName(que).ok()?;
                    let s = p.to_string().ok();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                };
                if let (Some(nombre), Some(id)) = (dato(SIGDN_NORMALDISPLAY), dato(SIGDN_PARENTRELATIVEPARSING)) {
                    v.push(Programa { nombre, ruta: format!("shell:AppsFolder\\{id}") });
                }
            }
            Ok(v)
        }
    };
    fn accesos(dir: &std::path::Path, hondo: u8, v: &mut Vec<Programa>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let r = e.path();
            if r.is_dir() && hondo > 0 {
                accesos(&r, hondo - 1, v);
            } else if r.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                v.push(Programa { nombre: r.file_stem().unwrap_or_default().to_string_lossy().into(), ruta: r.to_string_lossy().into() });
            }
        }
    }
    let mut v = todos().unwrap_or_default();
    if v.is_empty() {
        for d in [&FOLDERID_Programs, &FOLDERID_CommonPrograms] {
            archivos::conocida(d).iter().for_each(|d| accesos(d, 4, &mut v));
        }
    }
    inicio::preparar(v)
}

const APPS: &str = "shell:AppsFolder\\";

fn ultimas() -> HashMap<String, u64> {
    let mut v = HashMap::new();
    unsafe {
        let mut k = HKEY::default();
        let clave = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\UserAssist\\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\\Count");
        if RegOpenKeyExW(HKEY_CURRENT_USER, clave, None, KEY_READ, &mut k).is_err() {
            return v;
        }
        for i in 0.. {
            let (mut n, mut d) = ([0u16; 1024], [0u8; 128]);
            let (mut nn, mut nd) = (n.len() as u32, d.len() as u32);
            let r = RegEnumValueW(k, i, Some(PWSTR(n.as_mut_ptr())), &mut nn, None, None, Some(d.as_mut_ptr()), Some(&mut nd));
            if r == ERROR_MORE_DATA {
                continue;
            }
            if r.is_err() {
                break;
            }
            v.extend(inicio::de_windows(&String::from_utf16_lossy(&n[..nn as usize]), &d[..nd as usize]));
        }
        let _ = RegCloseKey(k);
    }
    SABIDOS.store(v.len() as u32, Ordering::Relaxed);
    v
}

pub fn estilo(c: &Config) -> Estilo {
    let base = Estilo { titulo_visible: false, texto_sombra: false, ..c.estilo.clone() };
    if c.inicio.como_parcelas {
        return Estilo { opacidad: base.opacidad.max(88), acento: base.acento.toque(), ..base };
    }
    let p = ajustes::paleta(&c.estilo);
    Estilo {
        fondo: p.fondo,
        degradado: false,
        borde_color: ColorBorde::Uno,
        opacidad: 98,
        redondeo: 14,
        borde: p.texto,
        borde_grosor: 1,
        borde_opacidad: 14,
        acento: c.estilo.acento.azul().unwrap_or(p.acento),
        texto_color: p.texto,
        fuente: "Segoe UI".into(),
        ..base
    }
}

impl Inicio {
    pub fn abierto(&self) -> bool {
        self.hwnd.is_some()
    }

    pub fn listo(&self) -> bool {
        !self.programas.is_empty()
    }

    pub fn usa(&self, ruta: &str, px: i32, version: u64) -> bool {
        let suyo = |v: &[Programa]| v.iter().any(|p| p.ruta == ruta);
        version == 0 && px == self.vivos.0 && self.vivos.1.contains(ruta)
            || self.abierto() && (suyo(&self.programas) || self.vista.as_ref().is_some_and(|v| suyo(&v.fichas)))
    }

    fn s(&self, v: i32) -> i32 {
        esc(v, self.escala)
    }

    fn lista(&self) -> Rect {
        let m = self.s(MARGEN);
        let y = m + self.s(ALTO_BUSCADOR) + self.s(8) + if self.vista.is_some() { self.s(ALTO_CABECERA) } else { 0 };
        Rect::new(m, y, self.menu.w - 2 * m, self.marco.h - self.s(ALTO_PIE) - y)
    }

    fn icono(&self, c: &crate::modelo::Inicio) -> i32 {
        if self.vista.as_ref().is_some_and(|v| v.cual == 2) { c.icono.max(84) } else { c.icono }
    }

    fn plano(&self, c: &crate::modelo::Inicio) -> Plano {
        let zona = self.lista();
        let lado = self.icono(c);
        let tope = if self.vista.as_ref().is_some_and(|v| v.cual == CONFIGURACION) { (zona.w / self.s(108)).max(2) } else { 10 };
        let n = if lado == c.icono { c.columnas.clamp(3, 10).min(tope) } else { (zona.w / self.s(lado + 16)).max(2) };
        let (w, h) = (zona.w / n, self.s(lado + 54));
        let mut p = Plano { titulos: vec![], celdas: vec![], alto: 0 };
        let suya = if self.vista.is_some() { Cosa::Ficha } else { Cosa::Programa };
        let mut seccion = |titulo: &'static str, cosa: fn(usize) -> Cosa, v: Vec<usize>| {
            if v.is_empty() {
                return;
            }
            if !titulo.is_empty() {
                p.titulos.push((titulo, p.alto));
                p.alto += self.s(ALTO_TITULO);
            }
            // Settings have long names: one per row.
            let (n, w, h) = if matches!(cosa(0), Cosa::Opcion(_)) { (1, zona.w, self.s(36)) } else { (n, w, h) };
            for (i, x) in v.iter().enumerate() {
                let (col, fila) = (i as i32 % n, i as i32 / n);
                p.celdas.push((cosa(*x), Rect::new(col * w, p.alto + fila * h, w, h)));
            }
            p.alto += (v.len() as i32 + n - 1) / n * h + self.s(8);
        };
        if let Some(v) = &self.vista {
            seccion("", suya, if self.texto.trim().is_empty() { (0..v.fichas.len()).collect() } else { inicio::buscar(&v.fichas, &self.texto, &Default::default()) });
            return p;
        }
        if !self.texto.trim().is_empty() {
            let suyos = inicio::buscar(&self.programas, &self.texto, &c.usos);
            let opciones = if c.opciones { self.opciones(&suyos) } else { vec![] };
            seccion("Resultados", suya, suyos);
            seccion("Opciones de Windows", Cosa::Opcion, opciones);
            return p;
        }
        let donde = |r: &String| self.programas.iter().position(|q| q.ruta == *r);
        seccion("Fijadas", suya, c.fijadas.iter().filter_map(donde).collect());
        if c.frecuentes {
            let cuando = |r: &str| {
                let suya = r.strip_prefix(APPS).and_then(|id| self.ultimas.get(&id.to_lowercase()));
                suya.max(c.ultimas.get(r)).copied().unwrap_or(0)
            };
            seccion("Últimas usadas", suya, inicio::recientes(&self.programas, cuando, &c.usos, n as usize));
        }
        seccion("Todas", suya, (0..self.programas.len()).collect());
        p
    }

    /// Leaves out what is already among the programs. Remembers the last search.
    fn opciones(&self, suyos: &[usize]) -> Vec<usize> {
        let mut g = self.halladas.borrow_mut();
        if g.0 != self.texto {
            *g = (self.texto.clone(), opciones::buscar(&self.texto, crate::idioma::ingles(), self.extras.get_or_init(super::opciones::lista)));
        }
        let ya = |i: &usize| suyos.iter().any(|p| self.programas[*p].nombre == self.opcion(*i).0);
        g.1.iter().filter(|i| !ya(i)).copied().collect()
    }

    /// Name, sign and how to open it.
    fn opcion(&self, i: usize) -> (&str, char, &str) {
        opciones::una(i, crate::idioma::ingles(), self.extras.get().map_or(&[], |v| v))
    }

    fn pie(&self) -> Vec<(Cosa, Rect)> {
        let (m, lado) = (self.s(MARGEN), self.s(36));
        let y = self.marco.h - self.s(ALTO_PIE) + (self.s(ALTO_PIE) - lado) / 2;
        let mut v = vec![];
        let mut x = self.menu.w - m;
        for (e, _) in ENERGIAS.iter().rev() {
            x -= lado;
            v.push((Cosa::Energia(*e), Rect::new(x, y, lado, lado)));
            x -= self.s(4);
        }
        let b = self.s(ALTO_BUSCADOR);
        v.push((Cosa::Ajustes, Rect::new(self.menu.w - m - b, m, b, b)));
        if self.vista.is_some() {
            let y = m + b + self.s(8);
            v.push((Cosa::Atras, Rect::new(m, y, lado, lado)));
            v.push((Cosa::Abrir, Rect::new(self.menu.w - m - lado, y, lado, lado)));
        }
        let ancho = ((x - m) / CARPETAS.len() as i32).min(self.s(118));
        for i in 0..CARPETAS.len() {
            v.push((Cosa::Carpeta(i), Rect::new(m + i as i32 * ancho, y, ancho, lado)));
        }
        v
    }

    fn en(&self, c: &crate::modelo::Inicio, x: i32, y: i32) -> Option<Cosa> {
        if let (Some(r), Some(m)) = (self.panel.filter(|r| r.contiene(x, y)), &self.movil) {
            return movil::en(m, r, self.escala, c.movil_avisos, x, y).map(Cosa::Movil);
        }
        let x = x - self.menu.x;
        if let Some((q, _)) = self.pie().into_iter().find(|(_, r)| r.contiene(x, y)) {
            return Some(q);
        }
        let z = self.lista();
        if !z.contiene(x, y) {
            return None;
        }
        self.plano(c).celdas.iter().find(|(_, r)| r.contiene(x - z.x, y - z.y + self.bajado)).map(|(c, _)| *c)
    }
}

const HUECO_MOVIL: i32 = 8;

struct Sitio {
    marco: Rect,
    menu: Rect,
    panel: Option<Rect>,
    escala: f32,
}

impl App {
    fn inicio_sitio(&self) -> Option<Sitio> {
        let raton = cursor();
        let suyo = self.monitores.iter().find(|m| m.area.contiene(raton.x, raton.y));
        let mut m = suyo.or(self.monitores.iter().find(|m| m.principal)).or(self.monitores.first())?.clone();
        let barra = self.tareas.marco;
        if self.cfg.tareas.activo && m.area.contiene(barra.x, barra.y) && barra.y > m.area.y {
            m.area.h = m.area.h.min(barra.y - m.area.y);
        }
        let c = &self.cfg.inicio;
        let s = |v| esc(v, m.escala);
        let hueco = s(12);
        // With the phone beside it, the menu gets a little narrower.
        let (aire, movil) = if c.movil { (42, s(movil::ANCHO + HUECO_MOVIL)) } else { (52, 0) };
        let menu = (s(2 * MARGEN) + c.columnas.clamp(3, 10) * s(c.icono + aire)).min(m.area.w - 2 * hueco - movil);
        let ancho = menu + movil;
        let alto = s(c.alto).min(m.area.h - 2 * hueco);
        let x = match c.lado {
            Alineacion::Izquierda => m.area.x + hueco,
            Alineacion::Centro => m.area.x + (m.area.w - ancho) / 2,
            Alineacion::Derecha => m.area.der() - hueco - ancho,
        };
        let izquierda = c.movil && c.movil_izquierda;
        Some(Sitio {
            marco: Rect::new(x, m.area.aba() - hueco - alto, ancho, alto),
            menu: Rect::new(if izquierda { movil } else { 0 }, 0, menu, alto),
            panel: c.movil.then(|| Rect::new(if izquierda { 0 } else { ancho - s(movil::ANCHO) }, 0, s(movil::ANCHO), alto)),
            escala: m.escala,
        })
    }

    fn inicio_alternar(&mut self) -> Option<HWND> {
        if self.inicio.hwnd.is_some() {
            self.inicio_cerrar();
            return None;
        }
        let Sitio { marco, menu, panel, escala } = self.inicio_sitio()?;
        let h = unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, CLASE, &super::util::ancho(t("Menú de inicio")), WS_POPUP, 0, 0, 10, 10, None, None, None, None).ok()? };
        let programas = std::mem::take(&mut self.inicio.programas);
        let vivos = std::mem::take(&mut self.inicio.vivos);
        let movil = self.inicio.movil.take().filter(|_| panel.is_some());
        self.inicio = Inicio { hwnd: Some(h), programas, vivos, marco, menu, panel, movil, escala, cursor_visible: true, ultimas: if self.cfg.inicio.frecuentes { ultimas() } else { Default::default() }, ..Default::default() };
        if panel.is_some() {
            self.movil_leer();
        }
        self.inicio_mirar(if self.inicio.programas.is_empty() { 0 } else { 500 });
        self.texto.guardar();
        super::animar::aparecer(h, marco, esc(12, escala), crate::transicion::RAPIDO);
        self.inicio_pintar();
        unsafe {
            SetTimer(Some(h), T_PARPADEO, 530, None);
            let d: IDropTarget = Destino { rutas: Default::default(), sobre: Cell::new(None) }.into();
            let _ = RegisterDragDrop(h, &d);
        }
        Some(h)
    }

    fn inicio_mirar(&mut self, espera: u64) {
        let ventana = self.hwnd.0 as isize;
        let (tx, rx) = channel();
        self.inicio.llegan = Some(rx);
        std::thread::spawn(move || unsafe {
            std::thread::sleep(std::time::Duration::from_millis(espera));
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            if tx.send(leer()).is_ok() {
                let _ = PostMessageW(Some(HWND(ventana as *mut _)), M_PROGRAMAS, WPARAM(0), LPARAM(0));
            }
        });
    }

    pub fn inicio_preparar(&mut self) {
        self.inicio.previsto = false;
        if self.inicio.hwnd.is_some() {
            return;
        }
        if !self.cfg.inicio.activo {
            self.inicio = Inicio::default();
            return self.podar_iconos();
        }
        if self.inicio.programas.is_empty() && self.inicio.llegan.is_none() {
            self.inicio_mirar(0);
        }
    }

    fn inicio_vivos(&mut self) {
        let Some(Sitio { marco, menu, panel, escala }) = self.inicio_sitio() else { return };
        let i = &mut self.inicio;
        (i.marco, i.menu, i.panel, i.escala) = (marco, menu, panel, escala);
        if i.ultimas.is_empty() && self.cfg.inicio.frecuentes {
            i.ultimas = ultimas();
        }
        let alto = i.lista().h;
        let v: HashSet<String> = i.plano(&self.cfg.inicio).celdas.iter().filter(|c| c.1.y < alto).filter_map(|c| match c.0 {
            Cosa::Programa(n) => Some(i.programas[n].ruta.clone()),
            _ => None,
        }).collect();
        let px = i.s(i.icono(&self.cfg.inicio));
        v.iter().for_each(|r| drop(self.iconos.pedir(r, px, 0)));
        i.vivos = (px, v);
    }

    fn inicio_ver(&mut self, cual: Option<usize>) {
        self.inicio_cambia();
        self.inicio.vista = cual.map(|cual| Vista { cual, ..Default::default() });
        match cual {
            Some(CONFIGURACION) => {
                if let Some(v) = &mut self.inicio.vista {
                    v.fichas = PAGINAS.iter().map(|(n, _, r)| Programa { nombre: t(n).into(), ruta: r.to_string() }).collect();
                    v.de = vec![(false, 0); PAGINAS.len()];
                }
            }
            Some(i) => self.inicio_leer(carpeta_del_pie(i).unwrap_or_default()),
            None => {}
        }
        self.inicio_desde_arriba();
    }

    fn inicio_entrar(&mut self, dir: String) {
        self.inicio_cambia();
        if let Some(v) = &mut self.inicio.vista {
            let antes = std::mem::take(&mut v.dir);
            v.por.push(antes);
            (v.fichas, v.de) = Default::default();
        }
        self.inicio_leer(dir);
        self.inicio_desde_arriba();
    }

    fn inicio_atras(&mut self) {
        let Some(v) = &mut self.inicio.vista else { return };
        let Some(dir) = v.por.pop() else { return self.inicio_ver(None) };
        (v.fichas, v.de) = Default::default();
        self.inicio_cambia();
        self.inicio_leer(dir);
        self.inicio_desde_arriba();
    }

    fn inicio_desde_arriba(&mut self) {
        if let Some(h) = self.inicio.hwnd {
            self.letrero_sobre(h, None);
        }
        let i = &mut self.inicio;
        i.texto.clear();
        (i.bajado, i.elegido, i.desde) = (0, 0, None);
        self.inicio_pintar();
    }

    fn inicio_cambia(&mut self) {
        if !super::animar::activas() {
            return;
        }
        if let (Some(h), Some(mut b)) = (self.inicio.hwnd, self.inicio_dibujar()) {
            super::animar::cambiar(h, self.inicio.marco, b.px().to_vec(), crate::transicion::RAPIDO);
        }
    }

    fn inicio_leer(&mut self, dir: String) {
        let ventana = self.hwnd.0 as isize;
        let Some(v) = &mut self.inicio.vista else { return };
        let (tx, rx) = channel();
        (v.dir, v.llegan) = (dir.clone(), Some(rx));
        std::thread::spawn(move || {
            let r = archivos::leer_carpeta(&dir).map(|mut e| {
                inicio::ordenar_carpeta(&mut e);
                e.truncate(MAXIMO);
                e
            });
            if tx.send(r).is_ok() {
                unsafe {
                    let _ = PostMessageW(Some(HWND(ventana as *mut _)), M_PROGRAMAS, WPARAM(0), LPARAM(0));
                }
            }
        });
    }

    fn inicio_releer(&mut self) {
        if let Some(d) = self.inicio.vista.as_ref().filter(|v| v.cual != CONFIGURACION).map(|v| v.dir.clone()) {
            self.inicio_leer(d);
        }
    }

    fn inicio_destino(&self, x: i32, y: i32) -> Option<(Option<Cosa>, String)> {
        let c = self.inicio.en(&self.cfg.inicio, x, y);
        let v = self.inicio.vista.as_ref().filter(|v| v.cual != CONFIGURACION);
        match c {
            Some(Cosa::Carpeta(i)) => return Some((c, carpeta_del_pie(i)?)),
            Some(Cosa::Ficha(i)) if v.is_some_and(|v| v.de[i].0) => return Some((c, v?.fichas[i].ruta.clone())),
            _ => {}
        }
        let v = v.filter(|v| !v.dir.is_empty())?;
        self.inicio.lista().contiene(x - self.inicio.menu.x, y).then(|| (None, v.dir.clone()))
    }

    fn inicio_rutas(&self, i: usize) -> Vec<String> {
        let Some(v) = &self.inicio.vista else { return vec![] };
        let mut n: Vec<usize> = if v.elegidas.contains(&i) { v.elegidas.iter().copied().collect() } else { vec![i] };
        n.sort_unstable();
        n.into_iter().filter_map(|i| Some(v.fichas.get(i)?.ruta.clone())).collect()
    }

    pub fn inicio_esperar(&mut self, pulsado: bool) {
        if let Some(h) = self.inicio.hwnd {
            unsafe {
                let abajo = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0;
                let i = &mut self.inicio;
                (i.sin_foco, i.pulsado) = (true, pulsado);
                i.ya = !pulsado && abajo && !hay_archivos_debajo();
                SetTimer(Some(h), T_SOLTAR, 10, None);
                if i.ya || !pulsado && !abajo {
                    let _ = PostMessageW(Some(h), WM_TIMER, WPARAM(T_SOLTAR), LPARAM(0));
                }
            }
        }
    }

    pub fn inicio_cerrar(&mut self) {
        if self.inicio.hwnd.is_some() {
            let imagen = if super::animar::activas() { self.inicio_dibujar() } else { None };
            let Some(h) = self.inicio.hwnd.take() else { return };
            (self.inicio.llegan, self.inicio.movil_llega, self.inicio.texto) = Default::default();
            (self.inicio.vista, self.inicio.clic) = Default::default();
            (self.inicio.halladas, self.inicio.extras) = Default::default();
            self.inicio.bajado = 0;
            self.letrero_sobre(h, None);
            unsafe {
                let _ = RevokeDragDrop(h);
                let _ = KillTimer(Some(h), T_PARPADEO);
                let _ = KillTimer(Some(h), T_SOLTAR);
                if let Some(b) = imagen {
                    SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as isize);
                    super::animar::irse(h, self.inicio.marco, b, self.inicio.s(8), crate::transicion::BREVE, super::animar::Fin::Destruir);
                } else {
                    let _ = DestroyWindow(h);
                }
            }
            if self.ajustes.is_none() {
                self.texto.soltar();
            }
            self.inicio_vivos();
            self.podar_iconos();
        }
    }

    pub fn inicio_programas(&mut self) {
        if let Some(v) = &mut self.inicio.vista {
            if let Some(r) = v.llegan.as_ref().and_then(|r| r.try_recv().ok()) {
                let e = r.as_deref().unwrap_or_default();
                let n: Vec<Programa> = e.iter().map(|e| Programa { nombre: e.nombre.clone(), ruta: e.ruta.clone() }).collect();
                if n != v.fichas {
                    v.elegidas.clear();
                }
                v.de = e.iter().map(|e| (e.carpeta, e.modificado)).collect();
                (v.falla, v.fichas, v.llegan) = (r.is_err(), n, None);
                self.inicio_pintar();
            }
        }
        if let Some(m) = self.inicio.movil_llega.as_ref().and_then(|r| r.try_recv().ok()) {
            (self.inicio.movil, self.inicio.movil_llega) = (Some(m), None);
            self.inicio_pintar();
        }
        if let Some(v) = self.inicio.llegan.as_ref().and_then(|r| r.try_recv().ok()) {
            self.inicio.llegan = None;
            if v != self.inicio.programas || v.is_empty() {
                self.inicio.programas = v;
                self.inicio.elegido = 0;
                self.inicio_pintar();
            }
            if self.inicio.hwnd.is_none() {
                self.inicio_vivos();
            }
        }
    }

    pub fn inicio_pintar(&mut self) {
        let (Some(h), Some(buf)) = (self.inicio.hwnd, self.inicio_dibujar()) else { return };
        unsafe { super::util::poner_capa_quieta(h, self.inicio.marco, (0, 0), buf.dc, 255) };
        movimiento::seguir(h, self.inicio.cinta.take(), buf, self.inicio.marco, 255);
    }

    /// The menu and, if it is on, the phone beside it, each with its own frame.
    fn inicio_dibujar(&mut self) -> Option<Bufer> {
        let mut buf = self.inicio_dibujar_menu()?;
        let (i, e) = (&mut self.inicio, estilo(&self.cfg));
        let mut suya = None;
        if let Some(r) = i.panel {
            let sobre = if let Some(Cosa::Movil(p)) = i.sobre { Some(p) } else { None };
            let mut suyo = movil::dibujar(&mut self.texto, i.movil.as_ref(), (r.w, r.h), &e, i.escala, self.cfg.inicio.movil_avisos, sobre)?;
            let mut todo = Bufer::nuevo(i.marco.w, i.marco.h)?;
            for (b, r) in [(&mut buf, i.menu), (&mut suyo, r)] {
                let ancho = i.marco.w as usize;
                for (de, a) in b.px().chunks_exact(r.w as usize).zip(todo.px().chunks_exact_mut(ancho)) {
                    a[r.x as usize..(r.x + r.w) as usize].copy_from_slice(de);
                }
            }
            buf = todo;
            suya = movimiento::borde(&mut buf, r, &e, i.escala, 100);
        }
        i.cinta = movimiento::borde(&mut buf, i.menu, &e, i.escala, 100);
        if let (Some(c), Some(s)) = (&mut i.cinta, suya) {
            c.juntar(s);
        }
        Some(buf)
    }

    fn inicio_dibujar_menu(&mut self) -> Option<Bufer> {
        let i = &mut self.inicio;
        i.hwnd?;
        let (cfg, r, k) = (&self.cfg.inicio, i.menu, i.escala);
        let e = estilo(&self.cfg);
        let plano = i.plano(cfg);
        let zona = i.lista();
        i.bajado = i.bajado.clamp(0, (plano.alto - zona.h).max(0));
        i.elegido = i.elegido.min(plano.celdas.len().saturating_sub(1));
        let i = &*i;
        let mut buf = Bufer::nuevo(r.w, r.h)?;
        let mut l = Lienzo::nuevo(r.w, r.h, buf.px());
        movimiento::marco(&mut l, Rect::new(0, 0, r.w, r.h), &e, k, false);
        let s = |v| esc(v, k);
        let c = e.texto_color;
        let tipo = Tipo { familia: &e.fuente, px: s(14), negrita: false, color: c, alfa: 255, alin: Alineacion::Izquierda, varias: false, sombra: false };
        let txt = &mut self.texto;

        let b = Rect::new(s(MARGEN), s(MARGEN), r.w - s(2 * MARGEN), s(ALTO_BUSCADOR));
        l.caja(b, s(10) as f32, c, 18);
        l.contorno(b, s(10) as f32, k, e.acento, if i.texto.is_empty() { 60 } else { 200 });
        let (cx, cy) = (b.x as f32 + 22. * k, b.y as f32 + b.h as f32 / 2.);
        l.arco(cx - 1.5 * k, cy - 1.5 * k, 5.5 * k, 1.8 * k, 0., 1., c, 170);
        l.trazo(&[(cx + 2.8 * k, cy + 2.8 * k), (cx + 7. * k, cy + 7. * k)], 1.8 * k, |_| c, 170);
        let campo = Rect::new(b.x + s(42), b.y, b.w - s(42) - b.h, b.h);
        let mut fin = campo.x;
        if i.texto.is_empty() {
            let que = i.vista.as_ref().map_or_else(|| t("Escribe para buscar").to_string(), |v| tf("Buscar en {}", &[&v.nombre()]));
            txt.dibujar(&mut l, &que, campo, &Tipo { alfa: 130, ..tipo });
        } else {
            txt.dibujar(&mut l, &i.texto, campo, &tipo);
            let punto = txt.medir(".", &tipo);
            fin += (txt.medir(&format!("{}.", i.texto), &tipo) - punto).min(campo.w);
        }
        if i.cursor_visible {
            l.caja(Rect::new(fin + s(1), b.y + s(12), s(1).max(1), b.h - s(24)), 0., c, 220);
        }

        let antes = l.recortar(zona);
        let (dx, dy) = (zona.x, zona.y - i.bajado);
        for (titulo, y) in &plano.titulos {
            let z = Rect::new(dx + s(4), dy + y, zona.w, s(ALTO_TITULO));
            if z.pisa(&zona) {
                txt.dibujar(&mut l, t(titulo), z, &Tipo { px: s(12), negrita: true, alfa: 170, ..tipo });
            }
        }
        let px = s(i.icono(cfg));
        for (n, (cual, z)) in plano.celdas.iter().enumerate() {
            let z = Rect { x: z.x + dx, y: z.y + dy, ..*z };
            if !z.pisa(&zona) {
                continue;
            }
            let (nombre, ruta, version, signo, elegida) = match (*cual, &i.vista) {
                (Cosa::Ficha(n), Some(v)) if v.cual == CONFIGURACION => (v.fichas[n].nombre.as_str(), "", 0, Some(PAGINAS[n].1), false),
                (Cosa::Ficha(n), Some(v)) => (v.fichas[n].nombre.as_str(), v.fichas[n].ruta.as_str(), v.de[n].1, None, v.elegidas.contains(&n)),
                (Cosa::Programa(n), _) => (i.programas[n].nombre.as_str(), i.programas[n].ruta.as_str(), 0, None, false),
                (Cosa::Opcion(n), _) => (i.opcion(n).0, "", 0, Some(i.opcion(n).1), false),
                _ => continue,
            };
            let caja = z.dentro(s(2));
            if i.sobre == Some(*cual) {
                l.caja(caja, s(8) as f32, c, 24);
            }
            if n == i.elegido && !i.texto.trim().is_empty() || n == i.elegido && n > 0 {
                l.caja(caja, s(8) as f32, e.acento, 60);
            }
            if elegida || i.destino == Some(*cual) {
                l.caja(caja, s(8) as f32, e.acento, 70);
                l.contorno(caja, s(8) as f32, k, e.acento, 180);
            }
            if let (Cosa::Opcion(_), Some(g)) = (*cual, signo) {
                let hueco = Rect::new(z.x + s(8), z.y, s(28), z.h);
                txt.dibujar(&mut l, &g.to_string(), hueco, &Tipo { familia: SIGNOS, px: s(16), color: e.acento, alin: Alineacion::Centro, ..tipo });
                txt.dibujar(&mut l, nombre, Rect::new(z.x + s(44), z.y, z.w - s(52), z.h), &Tipo { px: s(13), ..tipo });
                continue;
            }
            let (ix, iy) = (z.x + (z.w - px) / 2, z.y + s(8));
            if let Some(g) = signo {
                let z = Rect::new(ix, iy, px, px);
                txt.dibujar(&mut l, &g.to_string(), z, &Tipo { familia: SIGNOS, px: px * 7 / 10, color: e.acento, alin: Alineacion::Centro, ..tipo });
            } else {
            match self.iconos.pedir(ruta, px, version) {
                Some(img) => l.imagen(&img, ix + (px - img.w) / 2, iy + (px - img.h) / 2, 255),
                None => l.caja(Rect::new(ix, iy, px, px), s(8) as f32, c, 14),
            }
            }
            let sitio = Rect::new(z.x + s(4), iy + px + s(4), z.w - s(8), s(34));
            txt.dibujar(&mut l, nombre, sitio, &Tipo { px: s(12), alin: Alineacion::Centro, varias: true, ..tipo });
        }
        if plano.celdas.is_empty() {
            let que = if let Some(v) = &i.vista {
                match (v.falla, v.llegan.is_some(), i.texto.trim()) {
                    (true, ..) => t("No se puede leer esta carpeta").into(),
                    (_, true, _) => t("Leyendo…").into(),
                    (_, _, "") => t("Esta carpeta está vacía").into(),
                    (_, _, x) => tf("No hay nada llamado «{}»", &[&x]),
                }
            } else if i.programas.is_empty() { t(if i.llegan.is_some() { "Leyendo…" } else { "No se ha encontrado ningún programa" }).to_string() } else { tf("No hay nada llamado «{}»", &[&i.texto.trim()]) };
            txt.dibujar(&mut l, &que, zona, &Tipo { alin: Alineacion::Centro, alfa: 150, ..tipo });
        }
        if plano.alto > zona.h {
            let alto = (zona.h * zona.h / plano.alto).max(s(24));
            let y = zona.y + (zona.h - alto) * i.bajado / (plano.alto - zona.h);
            l.caja(Rect::new(zona.der() - s(4), y, s(4), alto), s(2) as f32, c, 70);
        }
        l.recorte = antes;
        if let Some(v) = &i.vista {
            let (x, w) = (s(MARGEN) + s(44), r.w - s(2 * MARGEN) - s(88));
            txt.dibujar(&mut l, &v.nombre(), Rect::new(x, s(MARGEN + ALTO_BUSCADOR + 8), w, s(36)), &Tipo { px: s(16), negrita: true, ..tipo });
            if i.destino.is_none() && i.sin_sitio {
                l.contorno(zona, s(8) as f32, 2. * k, e.acento, 200);
            }
        }

        l.caja(Rect::new(s(MARGEN), r.h - s(ALTO_PIE), r.w - s(2 * MARGEN), s(1).max(1)), 0., c, 26);
        for (cosa, z) in i.pie() {
            let encima = i.sobre == Some(cosa);
            if encima {
                l.caja(z, s(8) as f32, c, 24);
            }
            let abierto = matches!(cosa, Cosa::Carpeta(n) if i.vista.as_ref().is_some_and(|v| v.cual == n));
            if abierto || i.destino == Some(cosa) {
                l.caja(z, s(8) as f32, e.acento, 70);
            }
            match cosa {
                Cosa::Atras | Cosa::Abrir => {
                    let g = if cosa == Cosa::Atras { "\u{E72B}" } else { "\u{E8A7}" };
                    txt.dibujar(&mut l, g, z, &Tipo { familia: SIGNOS, px: s(15), alin: Alineacion::Centro, alfa: 220, ..tipo });
                }
                Cosa::Carpeta(n) => txt.dibujar(&mut l, t(CARPETAS[n].0), z, &Tipo { px: s(12), alin: Alineacion::Centro, alfa: 210, ..tipo }),
                Cosa::Energia(q) => dibujo_de_energia(&mut l, z, q, k, if q == Energia::Apagar && encima { Color(248, 113, 113) } else { c }),
                Cosa::Ajustes => {
                    let (x, y) = (z.x as f32 + z.w as f32 / 2., z.y as f32 + z.h as f32 / 2.);
                    for (d, a) in [(-4.5, 3.), (0., -3.), (4.5, 1.)] {
                        l.trazo(&[(x - 7. * k, y + d * k), (x + 7. * k, y + d * k)], 1.5 * k, |_| c, 150);
                        l.circulo((x + a * k) as i32, (y + d * k).round() as i32, s(2), c, 230);
                    }
                }
                Cosa::Programa(_) | Cosa::Ficha(_) | Cosa::Opcion(_) | Cosa::Movil(_) => {}
            }
        }
        Some(buf)
    }

    fn inicio_escribir(&mut self, u: char) {
        let i = &mut self.inicio;
        match u {
            '\u{8}' => {
                i.texto.pop();
            }
            '\u{7f}' => {
                let corte = i.texto.trim_end().rfind(' ').map_or(0, |n| n + 1);
                i.texto.truncate(corte);
            }
            c if !c.is_control() && i.texto.chars().count() < 80 => i.texto.push(c),
            _ => return,
        }
        (i.elegido, i.bajado, i.cursor_visible) = (0, 0, true);
        self.inicio_pintar();
    }

    fn inicio_mover(&mut self, k: VIRTUAL_KEY) {
        let i = &mut self.inicio;
        let p = i.plano(&self.cfg.inicio);
        let Some((_, a)) = p.celdas.get(i.elegido) else { return };
        let ultimo = p.celdas.len() - 1;
        i.elegido = match k {
            VK_LEFT => i.elegido.saturating_sub(1),
            VK_RIGHT => (i.elegido + 1).min(ultimo),
            _ => {
                let baja = k == VK_DOWN;
                let v = p.celdas.iter().enumerate().filter(|(_, (_, r))| if baja { r.y > a.y } else { r.y < a.y });
                v.min_by_key(|(_, (_, r))| ((r.y - a.y).abs(), (r.x - a.x).abs())).map_or(i.elegido, |x| x.0)
            }
        };
        let (r, alto) = (p.celdas[i.elegido].1, i.lista().h);
        i.bajado = i.bajado.min(r.y - i.s(ALTO_TITULO)).max(r.aba() - alto);
        self.inicio_pintar();
    }
}

fn dibujo_de_energia(l: &mut Lienzo, z: Rect, q: Energia, k: f32, c: Color) {
    let (x, y) = (z.x as f32 + z.w as f32 / 2., z.y as f32 + z.h as f32 / 2.);
    let g = 1.7 * k;
    match q {
        Energia::Apagar => {
            l.arco(x, y + k, 7. * k, g, 0.11, 0.78, c, 230);
            l.trazo(&[(x, y - 8. * k), (x, y - k)], g, |_| c, 230);
        }
        Energia::Reiniciar => {
            l.arco(x, y, 7. * k, g, 0.14, 0.80, c, 230);
            l.trazo(&[(x + 0.5 * k, y - 10. * k), (x + 3.5 * k, y - 7. * k), (x + 0.5 * k, y - 3.8 * k)], g, |_| c, 230);
        }
        Energia::Suspender => {
            let (a0, a1) = (0.03f32, 0.72f32);
            let en = |a: f32| (x + (a * std::f32::consts::TAU).cos() * 7. * k, y + (a * std::f32::consts::TAU).sin() * 7. * k);
            let mut v: Vec<(f32, f32)> = (0..=24).map(|n| en(a0 + (a1 - a0) * n as f32 / 24.)).collect();
            let (p, q) = (en(a1), en(a0));
            let control = (x - 2.5 * k, y + 2.5 * k);
            v.extend((1..=16).map(|n| {
                let f = n as f32 / 16.;
                let mezcla = |a: f32, b: f32, c: f32| (1. - f) * (1. - f) * a + 2. * f * (1. - f) * b + f * f * c;
                (mezcla(p.0, control.0, q.0), mezcla(p.1, control.1, q.1))
            }));
            l.trazo(&v, g, |_| c, 230);
        }
        Energia::Bloquear => {
            let r = |v: f32| (v * k).round() as i32;
            l.contorno(Rect::new((x - 6.5 * k).round() as i32, (y - 1.5 * k).round() as i32, r(13.), r(9.5)), 2. * k, g, c, 230);
            l.trazo(&[(x - 4. * k, y - 1.5 * k), (x - 4. * k, y - 5. * k), (x - 2.4 * k, y - 7.6 * k), (x + 2.4 * k, y - 7.6 * k), (x + 4. * k, y - 5. * k), (x + 4. * k, y - 1.5 * k)], g, |_| c, 230);
        }
    }
}

static TARDA: AtomicU32 = AtomicU32::new(0);
static SABIDOS: AtomicU32 = AtomicU32::new(0);

pub fn informe() -> String {
    format!("tarda {} ms en abrirse, {} con última vez, teléfono: {}", TARDA.load(Ordering::Relaxed) as f32 / 10., SABIDOS.load(Ordering::Relaxed), movil::informe())
}

fn hay_archivos_debajo() -> bool {
    let p = cursor();
    let mut c = [0u16; 32];
    let n = unsafe { GetClassNameW(GetAncestor(WindowFromPoint(POINT { x: p.x, y: p.y }), GA_ROOT), &mut c) };
    let c = String::from_utf16_lossy(&c[..n.max(0) as usize]);
    ["Progman", "WorkerW", "CabinetWClass", "ExploreWClass"].contains(&c.as_str())
}

pub fn alternar() {
    let antes = std::time::Instant::now();
    let Some(h) = con(|a| if a.cfg.inicio.activo { a.inicio_alternar() } else { None }).flatten() else { return };
    unsafe {
        let _ = ShowWindow(h, SW_SHOW);
        TARDA.store((antes.elapsed().as_secs_f32() * 10000.) as u32, Ordering::Relaxed);
        let _ = SetForegroundWindow(h);
        let _ = SetFocus(Some(h));
    }
}

/// If something is being dragged, opens without taking focus so the drag goes on.
pub fn con_el_teclado() {
    let en_mano = [VK_LBUTTON, VK_RBUTTON].iter().any(|b| unsafe { GetAsyncKeyState(b.0 as i32) } < 0);
    if en_mano && con(|a| a.inicio.hwnd.is_none()) == Some(true) {
        return abrir_arrastrando();
    }
    alternar();
}

pub fn abrir_arrastrando() {
    let h = con(|a| {
        if !a.cfg.inicio.activo || a.inicio.hwnd.is_some() {
            return None;
        }
        let h = a.inicio_alternar();
        a.inicio.sin_foco = true;
        h
    });
    if let Some(h) = h.flatten() {
        unsafe {
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        }
    }
}

fn hacer(c: Cosa) {
    match c {
        Cosa::Programa(i) => {
            let r = con(|a| {
                let ruta = a.inicio.programas.get(i)?.ruta.clone();
                inicio::usar(&mut a.cfg.inicio.usos, &ruta);
                let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                inicio::apuntar(&mut a.cfg.inicio.ultimas, &ruta, ahora);
                a.guardar_pronto();
                a.inicio_cerrar();
                Some(ruta)
            });
            r.flatten().iter().for_each(|r| archivos::abrir(r));
        }
        Cosa::Opcion(i) => {
            let r = con(|a| a.inicio.opcion(i).2.to_string()).unwrap_or_default();
            if i < opciones::TODAS.len() && !r.starts_with("Microsoft.") {
                ir(&r);
            } else {
                con(|a| a.inicio_cerrar());
                super::opciones::abrir(&r);
            }
        }
        Cosa::Carpeta(i) => {
            con(|a| {
                let ya = a.inicio.vista.as_ref().is_some_and(|v| v.cual == i && v.por.is_empty());
                a.inicio_ver(if ya { None } else { Some(i) });
            });
        }
        Cosa::Atras => {
            con(|a| a.inicio_atras());
        }
        Cosa::Abrir => {
            con(|a| a.inicio.vista.as_ref().map(|v| v.sitio())).flatten().into_iter().for_each(|r| ir(&r));
        }
        Cosa::Ficha(i) => {
            let r = con(|a| a.inicio.vista.as_ref().and_then(|v| Some(v.fichas.get(i)?.ruta.clone()))).flatten();
            r.into_iter().for_each(|r| ir(&r));
        }
        Cosa::Movil(p) => {
            con(|a| a.inicio.movil.as_ref().map(|m| m.direccion(p).to_string())).flatten().iter().for_each(|r| movil::abrir(r));
        }
        Cosa::Ajustes => {
            con(|a| a.inicio_cerrar());
            ajustes::abrir_inicio();
        }
        Cosa::Energia(e) => {
            con(|a| a.inicio_cerrar());
            energia(e);
        }
    }
}

pub fn ir(r: &str) {
    con(|a| a.inicio_cerrar());
    if r.starts_with("ms-settings:") || r.starts_with("ms-phone:") || r.starts_with("shell:") || r.starts_with("windowsdefender:") || !r.contains(['\\', ':']) {
        unsafe {
            ShellExecuteW(None, w!("open"), &HSTRING::from(r), None, None, SW_SHOWNORMAL);
        }
    } else {
        archivos::abrir(r);
    }
}

fn pulsar(c: Option<Cosa>, xy: (i32, i32)) {
    let Some(Some((abre, doble))) = con(|a| {
        let cerca = |p: (i32, i32)| (p.0 - xy.0).abs() < 5 && (p.1 - xy.1).abs() < 5;
        let plazo = unsafe { GetDoubleClickTime() } as u128;
        let doble = a.inicio.clic.take().filter(|(t, p, _)| t.elapsed().as_millis() <= plazo && cerca(*p)).map(|x| x.2);
        let abre = match (c, &a.inicio.vista) {
            (Some(Cosa::Carpeta(i)), _) => Some(CARPETAS[i].1.to_string()),
            (Some(Cosa::Ficha(i)), Some(v)) if v.cual != CONFIGURACION => v.fichas.get(i).map(|f| f.ruta.clone()),
            _ => None,
        };
        if doble.is_none() {
            a.inicio.clic = abre.clone().map(|r| (std::time::Instant::now(), xy, r));
        }
        Some((abre, doble))
    }) else {
        return;
    };
    if let Some(r) = doble {
        return ir(&r);
    }
    match c {
        Some(Cosa::Ficha(i)) if abre.is_some() => {
            con(|a| {
                let control = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                let Some(v) = &mut a.inicio.vista else { return };
                if v.de[i].0 && !control {
                    let r = v.fichas[i].ruta.clone();
                    return a.inicio_entrar(r);
                }
                if !control {
                    v.elegidas = HashSet::from([i]);
                } else if !v.elegidas.remove(&i) {
                    v.elegidas.insert(i);
                }
                a.inicio_pintar();
            });
        }
        Some(c) => hacer(c),
        None => {
            con(|a| {
                if a.inicio.vista.as_mut().is_some_and(|v| !std::mem::take(&mut v.elegidas).is_empty()) {
                    a.inicio_pintar();
                }
            });
        }
    }
}

fn sujetar(h: HWND, f: impl FnOnce()) {
    con(|a| a.inicio.sujeto = true);
    f();
    let fuera = unsafe { GetForegroundWindow() } != h;
    con(|a| {
        a.inicio.sujeto = false;
        if a.inicio.hwnd == Some(h) {
            if fuera && !a.inicio.sin_foco {
                a.inicio_cerrar();
            } else {
                a.inicio_releer();
            }
        }
        a.refrescar_pronto();
    });
}

fn menu_de_archivo(h: HWND, i: usize) {
    let rutas = con(|a| a.inicio_rutas(i)).unwrap_or_default();
    if rutas.is_empty() {
        return;
    }
    sujetar(h, || {
        if let Ok(archivos::Elegido::Renombrar) = archivos::menu_contextual(h, &rutas, &[]) {
            renombrar(h, i, rutas[0].clone());
        }
    });
}

fn renombrar(h: HWND, i: usize, ruta: String) {
    let Some(Some((r, px, nombre))) = con(|a| {
        let z = a.inicio.lista();
        let c = a.inicio.plano(&a.cfg.inicio).celdas.iter().find(|c| c.0 == Cosa::Ficha(i))?.1;
        let (alto, m) = (a.inicio.s(30), a.inicio.marco);
        let r = Rect::new(m.x + a.inicio.menu.x + z.x + c.x, m.y + z.y + c.aba() - a.inicio.bajado - alto, c.w.max(a.inicio.s(200)), alto);
        Some((r, a.inicio.s(14), a.inicio.vista.as_ref()?.fichas.get(i)?.nombre.clone()))
    }) else {
        return;
    };
    let archivo = Path::new(&ruta).file_name().unwrap_or_default().to_string_lossy().into_owned();
    let ext = archivo.strip_prefix(&nombre).unwrap_or_default().to_string();
    super::editor::abrir(r, &nombre, px, move |n| {
        let n = format!("{}{ext}", n.trim());
        if n != ext && n != archivo {
            let destino = Path::new(&ruta).with_file_name(&n).to_string_lossy().into_owned();
            archivos::operar(h, &[ruta], archivos::Operacion::Renombrar(&destino));
            con(|a| a.inicio_releer());
        }
        unsafe {
            let _ = SetForegroundWindow(h);
        }
    });
}

#[implement(IDropTarget)]
struct Destino {
    rutas: RefCell<Vec<String>>,
    sobre: Cell<Option<(Cosa, std::time::Instant)>>,
}

impl Destino {
    fn seguir(&self, pt: &POINTL, teclas: MODIFIERKEYS_FLAGS, permitidos: DROPEFFECT) -> (Option<String>, DROPEFFECT) {
        let d = con(|a| {
            let m = a.inicio.marco;
            let d = a.inicio_destino(pt.x - m.x, pt.y - m.y);
            let marca = d.as_ref().and_then(|d| d.0);
            if self.sobre.get().map(|s| s.0) != marca {
                self.sobre.set(marca.map(|c| (c, std::time::Instant::now())));
            }
            if self.sobre.get().is_some_and(|s| s.1.elapsed().as_millis() > 600) {
                self.sobre.set(marca.map(|c| (c, std::time::Instant::now() + std::time::Duration::from_secs(3600))));
                match marca {
                    Some(Cosa::Carpeta(i)) if a.inicio.vista.as_ref().is_none_or(|v| v.cual != i) => a.inicio_ver(Some(i)),
                    Some(Cosa::Ficha(_)) => d.iter().for_each(|d| a.inicio_entrar(d.1.clone())),
                    _ => {}
                }
            }
            d
        })
        .flatten();
        let rutas = self.rutas.borrow();
        let d = d.filter(|d| !rutas.is_empty() && !rutas.iter().any(|r| r == &d.1 || Path::new(r).parent() == Some(Path::new(&d.1)) || Path::new(&d.1).starts_with(r)));
        let e = d.as_ref().map_or(DROPEFFECT_NONE, |d| super::soltar::efecto(&rutas, &d.1, teclas, permitidos));
        self.marcar(d.as_ref().filter(|_| e != DROPEFFECT_NONE).map(|d| d.0));
        (d.map(|d| d.1), e)
    }

    fn marcar(&self, d: Option<Option<Cosa>>) {
        con(|a| {
            let n = (d.flatten(), d == Some(None));
            if (a.inicio.destino, a.inicio.sin_sitio) != n {
                (a.inicio.destino, a.inicio.sin_sitio) = n;
                a.inicio_pintar();
            }
        });
    }
}

impl IDropTarget_Impl for Destino_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        *self.rutas.borrow_mut() = d.as_ref().map(archivos::rutas_de).unwrap_or_default();
        unsafe { *e = self.seguir(pt, teclas, *e).1 };
        Ok(())
    }

    fn DragOver(&self, teclas: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        unsafe { *e = self.seguir(pt, teclas, *e).1 };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.rutas.borrow_mut().clear();
        self.marcar(None);
        Ok(())
    }

    fn Drop(&self, _: Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        let (a, elegido) = self.seguir(pt, teclas, unsafe { *e });
        unsafe { *e = elegido };
        self.marcar(None);
        let rutas = std::mem::take(&mut *self.rutas.borrow_mut());
        let h = con(|a| a.inicio.hwnd).flatten();
        if let (Some(d), Some(h), true) = (a, h, elegido != DROPEFFECT_NONE) {
            let arrastra = con(|a| a.inicio.sujeto) == Some(true);
            let pasar = || {
                super::soltar::transferir(h, &rutas, &d, elegido, e);
            };
            if arrastra { pasar() } else { sujetar(h, pasar) }
        }
        Ok(())
    }
}

fn energia(e: Energia) {
    let orden = |o: PCWSTR| unsafe {
        ShellExecuteW(None, w!("open"), w!("shutdown.exe"), o, None, SW_HIDE);
    };
    match e {
        Energia::Bloquear => unsafe {
            let _ = windows::Win32::System::Shutdown::LockWorkStation();
        },
        Energia::Suspender if preguntar("Suspender", "¿Suspender el equipo? Lo que tengas abierto seguirá igual al volver.") => unsafe {
            let _ = windows::Win32::System::Power::SetSuspendState(false, false, false);
        },
        Energia::Reiniciar if preguntar("Reiniciar", "¿Reiniciar el equipo? Guarda antes lo que tengas abierto.") => orden(w!("/r /t 0")),
        Energia::Apagar if preguntar("Apagar", "¿Apagar el equipo? Guarda antes lo que tengas abierto.") => orden(w!("/s /t 0")),
        _ => {}
    }
}

fn menu_de(h: HWND, i: usize) {
    let Some((ruta, fijada)) = con(|a| {
        let r = a.inicio.programas.get(i)?.ruta.clone();
        let f = a.cfg.inicio.fijadas.contains(&r);
        Some((r, f))
    })
    .flatten() else {
        return;
    };
    let mut ops = vec![item("Abrir", 0), Op::Linea];
    if fijada {
        ops.extend([item("Mover antes", 2), item("Mover después", 3)]);
    }
    ops.push(item(if fijada { "Quitar de fijadas" } else { "Fijar arriba" }, 1));
    let Some(o) = menu::mostrar(h, ops) else { return };
    if o == 0 {
        return hacer(Cosa::Programa(i));
    }
    super::editar(|c| {
        let v = &mut c.inicio.fijadas;
        let donde = v.iter().position(|x| *x == ruta);
        match (o, donde) {
            (1, Some(n)) => {
                v.remove(n);
            }
            (1, None) => v.push(ruta),
            (2, Some(n)) if n > 0 => v.swap(n, n - 1),
            (3, Some(n)) if n + 1 < v.len() => v.swap(n, n + 1),
            _ => {}
        }
    });
    con(|a| a.inicio_pintar());
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    let en = || con(|a| a.inicio.en(&a.cfg.inicio, xy.0, xy.1)).flatten();
    if con(|a| a.inicio.hwnd != Some(h)) == Some(true) {
        return DefWindowProcW(h, m, wp, lp);
    }
    match m {
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR => {
            return archivos::mensaje_de_menu(m, wp, lp).unwrap_or_else(|| DefWindowProcW(h, m, wp, lp));
        }
        WM_ACTIVATE if wp.0 & 0xFFFF != 0 => {
            con(|a| (a.inicio.sin_foco, a.inicio.ya) = (false, false));
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_ACTIVATE => {
            con(|a| a.inicio_esperar(false));
        }
        WM_TIMER if wp.0 == T_SOLTAR => {
            let abajo = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0;
            let p = cursor();
            con(|a| {
                let i = &mut a.inicio;
                let abajo = abajo && !i.ya;
                i.pulsado |= abajo;
                let escribiendo = super::editor::abierto();
                if abajo || i.sujeto || escribiendo {
                    return;
                }
                let _ = KillTimer(Some(h), T_SOLTAR);
                if i.sin_foco && !(i.pulsado && i.marco.contiene(p.x, p.y)) {
                    a.inicio_cerrar();
                } else if GetForegroundWindow() == h {
                    i.sin_foco = false;
                }
            });
        }
        WM_TIMER => {
            con(|a| {
                let quieto = || [VK_LBUTTON, VK_RBUTTON].iter().all(|b| unsafe { GetAsyncKeyState(b.0 as i32) } >= 0);
                let p = cursor();
                if a.inicio.sin_foco && !a.inicio.sujeto && !super::editor::abierto() && quieto() && !a.inicio.marco.contiene(p.x, p.y) {
                    return a.inicio_cerrar();
                }
                a.inicio.cursor_visible = !a.inicio.cursor_visible;
                a.inicio_pintar();
            });
        }
        WM_CHAR => match char::from_u32(wp.0 as u32) {
            Some('\r') => {
                let que = con(|a| a.inicio.plano(&a.cfg.inicio).celdas.get(a.inicio.elegido).map(|c| c.0)).flatten();
                que.into_iter().for_each(hacer);
            }
            Some('\u{1b}') => {
                con(|a| {
                    if a.inicio.texto.is_empty() && a.inicio.vista.is_some() {
                        a.inicio_atras();
                    } else if a.inicio.texto.is_empty() {
                        a.inicio_cerrar();
                    } else {
                        a.inicio.texto.clear();
                        a.inicio_pintar();
                    }
                });
            }
            Some(u) => {
                con(|a| a.inicio_escribir(u));
            }
            None => {}
        },
        WM_KEYDOWN if [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN].contains(&VIRTUAL_KEY(wp.0 as u16)) => {
            con(|a| a.inicio_mover(VIRTUAL_KEY(wp.0 as u16)));
        }
        WM_MOUSEMOVE => {
            let mut s = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut s);
            let lejos = con(|a| {
                let (i, x, y) = a.inicio.desde.filter(|_| wp.0 & 1 != 0)?;
                let umbral = GetSystemMetrics(SM_CXDRAG).max(4);
                ((x - xy.0).abs() > umbral || (y - xy.1).abs() > umbral).then(|| {
                    (a.inicio.desde, a.inicio.clic) = Default::default();
                    a.inicio_rutas(i)
                })
            });
            if let Some(rutas) = lejos.flatten().filter(|r| !r.is_empty()) {
                sujetar(h, || super::soltar::arrastrar_archivos(h, &rutas));
                return LRESULT(0);
            }
            let c = en();
            con(|a| {
                if a.inicio.sobre != c {
                    a.inicio.sobre = c;
                    a.inicio_pintar();
                }
                let largo = match (c, &a.inicio.vista) {
                    (Some(Cosa::Ficha(i)), Some(v)) => v.fichas.get(i).map(|f| f.nombre.clone()),
                    (Some(Cosa::Opcion(i)), _) => Some(a.inicio.opcion(i).0.to_string()),
                    (Some(Cosa::Movil(p)), _) => a.inicio.movil.as_ref().and_then(|m| Some(m.previo(p)?.to_string())),
                    _ => None,
                };
                let nombre = match c {
                    Some(Cosa::Ficha(_) | Cosa::Opcion(_) | Cosa::Movil(_)) => largo.as_deref(),
                    Some(Cosa::Atras) => Some(t("Atrás")),
                    Some(Cosa::Abrir) => Some(t("Abrir")),
                    Some(Cosa::Energia(q)) => ENERGIAS.iter().find(|x| x.0 == q).map(|x| t(x.1)),
                    Some(Cosa::Ajustes) => Some(t("Personalizar")),
                    _ => None,
                };
                a.letrero_sobre(h, nombre);
            });
        }
        WM_MOUSELEAVE => {
            con(|a| {
                a.inicio.sobre = None;
                a.inicio_pintar();
                a.letrero_sobre(h, None);
            });
        }
        WM_MOUSEWHEEL => {
            con(|a| {
                a.inicio.bajado -= (wp.0 >> 16) as i16 as i32 * a.inicio.s(90) / 120;
                a.inicio_pintar();
            });
        }
        WM_LBUTTONDOWN => {
            let c = en();
            con(|a| {
                let archivo = a.inicio.vista.as_ref().is_some_and(|v| v.cual != CONFIGURACION);
                a.inicio.desde = match c {
                    Some(Cosa::Ficha(i)) if archivo => Some((i, xy.0, xy.1)),
                    _ => None,
                };
            });
        }
        WM_LBUTTONUP => {
            con(|a| a.inicio.desde = None);
            pulsar(en(), xy);
        }
        WM_RBUTTONUP => match en() {
            Some(Cosa::Programa(i)) => menu_de(h, i),
            Some(Cosa::Ficha(i)) if con(|a| a.inicio.vista.as_ref().is_some_and(|v| v.cual != CONFIGURACION)) == Some(true) => menu_de_archivo(h, i),
            _ => {}
        },
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
