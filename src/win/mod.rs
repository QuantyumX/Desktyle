//! The application. Runs on one thread, driven by messages, and is idle when nothing happens.

mod ajustes;
mod actualizar;
mod animar;
mod archivos;
mod arranque;
mod barra;
mod barra_windows;
mod aparatos;
mod bandeja;
mod bloqueo;
mod boton;
mod flotante;
mod tareas;
mod dentro;
mod tecla;
mod buscar;
mod correo;
mod cursores;
mod estela;
mod descarga;
mod dock;
mod efectos;
mod editor;
mod colocar;
mod avisos;
mod emergente;
mod escritorio;
mod firma;
mod fondos;
mod iconos;
mod lazo;
mod letrero;
mod llevar;
mod memoria;
mod inicio;
mod instalar;
mod local;
mod menu;
mod menu_barra;
mod saltos;
mod miniaturas;
mod modo;
mod movil;
mod movimiento;
mod mudanza;
mod musica;
mod opciones;
mod publicar;
mod reloj;
mod renovar;
mod panel;
mod paquetes;
mod pilas;
mod pestanas;
mod sistema;
mod soltar;
mod sonidos;
mod texto;
mod trazar;
mod ui;
mod util;
mod ventanas;
mod vida;
mod volumen;
mod widgets;

use crate::barra::Pieza;
use crate::color::Color;
use crate::geometria::*;
use crate::modelo::*;
use crate::reglas::{self, Elemento};
use crate::transicion;
use crate::fechas::Ahora;
use crate::idioma::{self, t, tf};
use iconos::Iconos;
use menu::{item, Op};
use local::Local;
use musica::Musica;
use panel::Panel;
use sistema::{Nivel, Sistema};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use texto::Texto;
use util::*;
use widgets::{Boton, Datos, EstadoCorreo};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, VK_CONTROL};
use windows::Win32::UI::Input::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASE: PCWSTR = w!("ParcelaPrincipal");
const M_BANDEJA: u32 = WM_APP + 1;
const M_ICONOS: u32 = WM_APP + 2;
const M_ABRIR: u32 = WM_APP + 3;
const M_PAPELERA: u32 = WM_APP + 4;
const M_MUESTRA: u32 = WM_APP + 5;
const M_CANCION: u32 = WM_APP + 6;
const M_SONIDO: u32 = WM_APP + 7;
const M_LOCAL: u32 = WM_APP + 8;
const M_FONDO: u32 = WM_APP + 9;
const M_VOLUMEN: u32 = WM_APP + 10;
const M_CORREO: u32 = WM_APP + 11;
const M_BARRA: u32 = WM_APP + 12;
const M_PILAS: u32 = WM_APP + 60;
const M_MENU: u32 = WM_APP + 40;
const M_DENTRO: u32 = WM_APP + 41;
const M_AVISOS: u32 = WM_APP + 42;
const M_VOLUMEN_BARRA: u32 = WM_APP + 43;
const M_SIN_GUARDA: u32 = WM_APP + 61;
const M_COMENTARIO: u32 = WM_APP + 44;
const M_EN_INICIO: u32 = WM_APP + 45;
const M_AVISO: u32 = WM_APP + 46;
const M_BLOQUEO: u32 = WM_APP + 47;
const M_PROGRAMAS: u32 = WM_APP + 13;
const M_BUSQUEDA: u32 = WM_APP + 14;
const M_ACTUALIZAR: u32 = WM_APP + 15;

const T_GUARDAR: usize = 1;
const T_REFRESCAR: usize = 2;
const T_ORDEN: usize = 3;
const T_ORDEN2: usize = 4;
const T_PANTALLAS: usize = 5;
const T_OCULTAR: usize = 6;
const T_FONDO: usize = 7;
const T_RITMO: usize = 8;
const T_MODULO: usize = 9;
const T_ORDEN3: usize = 10;
const T_CURSORES: usize = 11;
const T_BORDE: usize = 12;
const T_LAZO: usize = 13;
const T_EFECTO: usize = 14;
const T_ACTUALIZAR: usize = 15;
const T_CONFIRMAR: usize = 16;
const T_LETRERO: usize = 17;
const T_INICIO: usize = 18;
const T_ICONOS: usize = 19;

static EXPLORADOR_NUEVO: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// `None` if the state is in use, which happens when Windows delivers a message synchronously.
pub fn con<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

pub struct Vigilante {
    pub ruta: PathBuf,
    aviso: HANDLE,
}

impl Vigilante {
    fn nuevo(ruta: PathBuf) -> Option<Vigilante> {
        let que = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES;
        let aviso = unsafe { FindFirstChangeNotificationW(&HSTRING::from(ruta.as_os_str()), false, que).ok()? };
        (aviso != INVALID_HANDLE_VALUE).then_some(Vigilante { ruta, aviso })
    }
}

impl Drop for Vigilante {
    fn drop(&mut self) {
        unsafe {
            let _ = FindCloseChangeNotification(self.aviso);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Altura {
    Fondo,
    Frente,
}

pub struct App {
    pub hwnd: HWND,
    pub cfg: Config,
    pub paneles: Vec<Panel>,
    pub items: Vec<Elemento>,
    pub texto: Texto,
    pub iconos: Iconos,
    pub monitores: Vec<Monitor>,
    pub escritorio: PathBuf,
    pub publico: PathBuf,
    pub dir: PathBuf,
    pub ajustes: Option<ajustes::Ajustes>,
    informe: (String, Option<Instant>),
    apuntes: Vec<String>,
    recien_subidas: bool,
    pub ocultas: bool,
    pub altura: Altura,
    pub atajos_ok: [bool; 5],
    pub familias: Vec<String>,
    pub datos: Datos,
    musica: Option<Musica>,
    local: Option<Local>,
    sistema: Option<Sistema>,
    pub fondos: fondos::Fondos,
    emergente: emergente::Emergente,
    avisos: avisos::Avisos,
    icono: Option<Icono>,
    pub actualizar: actualizar::Actualizar,
    barra: barra::Barra,
    boton: Option<boton::Boton>,
    pub tareas: tareas::Tareas,
    pub sin_barra: tareas::SinBarra,
    pub flotante: Option<flotante::Flotante>,
    miniaturas: Option<miniaturas::Miniaturas>,
    tecla: Option<tecla::TeclaWindows>,
    dentro: Option<dentro::Dentro>,
    inicio: inicio::Inicio,
    dock: dock::Dock,
    efectos: efectos::Efectos,
    cursores: Option<(Cursores, i32)>,
    ventanas: ventanas::Ventanas,
    lazo: Option<lazo::Lazo>,
    busqueda: Option<buscar::Busqueda>,
    correo: Option<correo::Correo>,
    pilas: Option<pilas::Pilas>,
    clave_de_correo: u32,
    vigilantes: Vec<Vigilante>,
    historial: Vec<Config>,
    realce: Option<crate::color::Color>,
    comentario: crate::comentarios::Comentario,
    letrero: letrero::Letrero,
    ultimo_cambio: Instant,
    texto_guardado: String,
    refresco_pendiente: bool,
    papelera: u64,
    ultimo_clic: (u32, i32, i32),
    icono_windows: i32,
    estaba_en_escritorio: bool,
}

impl App {
    pub fn panel(&self, id: u32) -> Option<&Panel> {
        self.paneles.iter().find(|p| p.id == id)
    }

    fn archivo(&self) -> PathBuf {
        self.dir.join("desktyle.toml")
    }

    pub fn dir_copias(&self) -> PathBuf {
        self.dir.join("copias")
    }

    fn temporizador(&self, id: usize, ms: u32) {
        unsafe { SetTimer(Some(self.hwnd), id, ms, None) };
    }

    pub fn guardar_pronto(&mut self) {
        self.temporizador(T_GUARDAR, 500);
    }

    pub fn guardar(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), T_GUARDAR);
        }
        let t = self.cfg.escribir();
        if t == self.texto_guardado {
            return;
        }
        let _ = std::fs::create_dir_all(&self.dir);
        let tmp = self.dir.join("desktyle.tmp");
        if std::fs::write(&tmp, &t).and_then(|_| std::fs::rename(&tmp, self.archivo())).is_ok() {
            self.texto_guardado = t;
        }
        self.copia_diaria();
    }

    fn copia_diaria(&self) {
        let hoy = self.dir_copias().join(format!("auto {}.toml", fecha(false)));
        if !hoy.exists() {
            self.copiar_a(&hoy);
            let mut autos: Vec<_> = self.copias().into_iter().filter(|n| n.starts_with("auto ")).collect();
            autos.sort();
            for viejo in autos.iter().rev().skip(10) {
                let _ = std::fs::remove_file(self.dir_copias().join(format!("{viejo}.toml")));
            }
        }
    }

    fn copiar_a(&self, ruta: &std::path::Path) -> bool {
        let _ = std::fs::create_dir_all(self.dir_copias());
        std::fs::write(ruta, self.cfg.escribir()).is_ok()
    }

    pub fn crear_copia(&self) -> bool {
        self.copiar_a(&self.dir_copias().join(format!("{}.toml", fecha(true))))
    }

    pub fn copias(&self) -> Vec<String> {
        let mut v: Vec<(std::time::SystemTime, String)> = std::fs::read_dir(self.dir_copias())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().strip_suffix(".toml")?.to_string();
                Some((e.metadata().ok()?.modified().ok()?, n))
            })
            .collect();
        v.sort_by(|a, b| b.cmp(a));
        v.into_iter().map(|(_, n)| n).collect()
    }

    pub fn restaurar(&mut self, nombre: &str) -> Result<(), String> {
        let t = std::fs::read_to_string(self.dir_copias().join(format!("{nombre}.toml"))).map_err(|e| e.to_string())?;
        let nueva = Config::leer(&t)?;
        let antes = std::mem::replace(&mut self.cfg, nueva);
        self.cambio(antes);
        Ok(())
    }

    fn releer_config(&mut self) {
        let Ok(t) = std::fs::read_to_string(self.archivo()) else { return };
        if t == self.texto_guardado {
            return;
        }
        self.texto_guardado = t.clone();
        match Config::leer(&t) {
            Ok(c) => {
                let antes = std::mem::replace(&mut self.cfg, c);
                self.cambio(antes);
            }
            Err(e) => self.globo("Hay un error en desktyle.toml", &tf("Sigo con la configuración anterior. {}", &[&e])),
        }
    }

    pub fn cambio(&mut self, antes: Config) {
        self.cfg.sanear();
        self.cfg.seguir_iconos(self.icono_windows);
        if self.cfg.tareas.activo && !antes.tareas.activo && antes.dock.sin_barra {
            self.cfg.dock.sin_barra = false;
        }
        if antes == self.cfg {
            return;
        }
        if self.ultimo_cambio.elapsed() > Duration::from_millis(700) {
            self.historial.push(antes.clone());
            if self.historial.len() > 40 {
                self.historial.remove(0);
            }
        }
        self.ultimo_cambio = Instant::now();
        self.efectos(&antes);
    }

    pub fn deshacer(&mut self) {
        if let Some(c) = self.historial.pop() {
            let antes = std::mem::replace(&mut self.cfg, c);
            self.ultimo_cambio = Instant::now() - Duration::from_secs(5);
            self.efectos(&antes);
        }
    }

    fn poner_modo(&self) {
        modo::aplicar(self.cfg.general.modo);
        crate::color::poner_toque(self.cfg.general.toque_windows);
        animar::poner(self.hwnd, self.cfg.general.animaciones);
        movimiento::empezar(self.hwnd);
        estela::empezar(self.hwnd);
        ajustes::cambiar_modo(self);
    }

    fn poner_idioma(&mut self, al_abrir: bool) {
        let ingles = match self.cfg.general.idioma {
            Idioma::Espanol => false,
            Idioma::Ingles => true,
            Idioma::Windows => !windows_en_espanol(),
        };
        if idioma::poner(ingles) || al_abrir {
            for p in &mut self.cfg.parcelas {
                p.nombre = idioma::nombre_de_fabrica(&p.nombre, ingles);
            }
            let atajo = &mut self.cfg.general.atajo_frente;
            *atajo = idioma::nombre_de_fabrica(atajo, ingles);
            self.releer();
            ajustes::cambiar_modo(self);
        }
    }

    fn efectos(&mut self, antes: &Config) {
        if self.cfg.general.realce != antes.general.realce || self.cfg.general.realce == Realce::Fondo && self.cfg.fondo != antes.fondo {
            self.mirar_realce();
        }
        self.cfg.estilo.acento = self.realce.unwrap_or(self.cfg.estilo.acento);
        self.poner_modo();
        self.poner_idioma(false);
        let (g, v) = (&self.cfg.general, &antes.general);
        let inicio = |c: &Config| c.inicio.activo.then(|| c.inicio.atajo.clone());
        let atajos = self.cfg.privado.atajo != antes.privado.atajo || inicio(&self.cfg) != inicio(antes) || (&g.atajo_ocultar, &g.atajo_frente, &g.atajo_escena) != (&v.atajo_ocultar, &v.atajo_frente, &v.atajo_escena);
        let (arranque, clic) = (g.iniciar_con_windows != v.iniciar_con_windows, g.doble_clic_fondo != v.doble_clic_fondo);
        if atajos {
            self.registrar_atajos();
        }
        if arranque {
            arranque::al_dia(self.cfg.general.iniciar_con_windows);
        }
        if clic {
            self.escuchar_clics();
        }
        if self.cfg.efectos() != antes.efectos() {
            self.ventanas_al_dia();
            self.efectos_al_dia();
        }
        if self.cfg.cursores != antes.cursores {
            self.temporizador(T_CURSORES, 250);
        }
        if self.cfg.sonidos != antes.sonidos {
            self.sonidos_al_dia();
        }
        if self.cfg.iconos != antes.iconos {
            self.iconos.arreglar(&self.cfg.iconos);
        }
        if self.cfg.estilo.acento != antes.estilo.acento {
            self.icono_al_dia();
        }
        if self.cfg.actualizar.avisar != antes.actualizar.avisar {
            self.actualizar_al_dia(false);
        }
        if self.cfg.fondo != antes.fondo {
            self.temporizador(T_MODULO, 350);
        }
        if self.texto.fuentes_en_uso() > 60 {
            self.texto.vaciar();
        }
        if self.cfg.estilo != antes.estilo && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) } >= 0 && animar::activas() {
            for i in 0..self.paneles.len() {
                if let Some((r, v)) = self.imagen(i, Some(antes)).filter(|_| self.paneles[i].visible) {
                    animar::cambiar(self.paneles[i].hwnd, r, v, transicion::NORMAL);
                }
            }
        }
        self.reconstruir();
        if self.cfg.tareas != antes.tareas || self.cfg.barra.boton != antes.barra.boton {
            self.tareas_al_dia();
        }
        self.tareas_pintar();
        if self.cfg.dock != antes.dock {
            self.dock_al_dia();
        }
        self.dock_pintar();
        self.guardar_pronto();
    }

    pub fn reconstruir(&mut self) {
        let ids: Vec<u32> = self.cfg.puestas().map(|p| p.id).collect();
        self.paneles.retain(|p| {
            let sigue = ids.contains(&p.id);
            if !sigue {
                unsafe {
                    let _ = windows::Win32::System::Ole::RevokeDragDrop(p.hwnd);
                    let _ = DestroyWindow(p.hwnd);
                }
            }
            sigue
        });
        for id in &ids {
            if self.panel(*id).is_none() {
                self.paneles.extend(Panel::crear(*id));
            }
        }
        self.paneles.sort_by_key(|p| ids.iter().position(|i| *i == p.id));
        for i in 0..self.paneles.len() {
            self.situar(i);
        }
        self.repartir();
        self.fuera_de_capturas();
        for i in 0..self.paneles.len() {
            self.pintar(i);
        }
        self.mostrar_paneles();
        self.vigilar();
        self.iconos_de_windows();
        self.podar_iconos();
    }

    fn fuera_de_capturas(&mut self) {
        let m = &self.cfg.privado;
        let quiero = m.activo && m.que == Tapar::Capturas;
        for p in self.paneles.iter_mut().filter(|p| p.fuera_de_capturas != quiero) {
            let como = if quiero { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
            p.fuera_de_capturas = unsafe { SetWindowDisplayAffinity(p.hwnd, como) }.is_ok() && quiero;
        }
    }

    fn iconos_llegan(&mut self) {
        self.iconos.avisado = false;
        let v = self.iconos.recibir();
        if v.is_empty() {
            return;
        }
        let rutas: std::collections::HashSet<&str> = v.iter().map(|c| c.0.as_str()).collect();
        for i in 0..self.paneles.len() {
            if self.paneles[i].visible && self.paneles[i].elementos.iter().any(|e| rutas.contains(e.ruta.as_str())) {
                self.pintar(i);
            }
        }
        if self.inicio.abierto() && v.iter().any(|c| self.inicio.usa(&c.0, c.1, c.2)) {
            self.inicio_pintar();
        }
        if v.iter().any(|c| self.avisos.rutas().any(|r| r == c.0)) {
            self.avisos_repintar();
        }
        if v.iter().any(|c| self.dock.usa(&c.0, c.1)) {
            self.dock_pintar();
        }
        if v.iter().any(|c| self.tareas.usa(&c.0, c.1)) {
            self.tareas_pintar();
        }
    }

    pub fn podar_iconos(&mut self) {
        let vivos: std::collections::HashSet<(&str, i32, u64)> = self
            .paneles
            .iter()
            .filter_map(|p| Some((p, self.cfg.parcela(p.id)?.estilo(&self.cfg.estilo))))
            .flat_map(|(p, e)| {
                let px = p.px_icono(&e);
                p.elementos.iter().map(move |el| (el.ruta.as_str(), px, el.modificado))
            })
            .collect();
        let vistas: std::collections::HashSet<&str> = self.fondos.biblioteca.iter().flatten().flat_map(|x| x.b.fondos.iter().map(|f| f.vista.as_str())).collect();
        let avisos: Vec<&str> = self.avisos.rutas().collect();
        self.iconos.podar(|r, px, v| avisos.contains(&r) || self.fondos.bloqueo.usa(r) || vistas.contains(r) || self.dock.usa(r, px) || self.tareas.usa(r, px) || self.inicio.usa(r, px, v) || vivos.contains(&(r, px, v)));
    }

    fn monitor_de(&self, p: &Parcela) -> &Monitor {
        self.monitores.iter().find(|m| m.nombre == p.monitor).unwrap_or(&self.monitores[0])
    }

    fn situar(&mut self, i: usize) {
        if self.paneles[i].gesto != panel::Gesto::Nada {
            return;
        }
        let Some(p) = self.cfg.parcela(self.paneles[i].id).filter(|p| !p.suelta()) else { return };
        let m = self.monitor_de(p).clone();
        let logica = ((m.area.w as f32 / m.escala) as i32, (m.area.h as f32 / m.escala) as i32);
        let r = adaptar(p, logica);
        let s = |v| esc(v, m.escala);
        let panel = &mut self.paneles[i];
        panel.escala = m.escala;
        panel.marco = Rect::new(m.area.x + s(r.x), m.area.y + s(r.y), s(r.w), s(r.h));
    }

    fn celda_suelta(&self) -> ((i32, i32), i32) {
        let g = Cuadricula::nueva(&Parcela { tipo: TipoParcela::Sueltos, ..Default::default() }.estilo(&self.cfg.estilo), (1000, 1000), 1.);
        (g.celda, g.paso.0 - g.celda.0)
    }

    fn situar_sueltos(&mut self, i: usize) -> bool {
        let Some(p) = self.cfg.parcela(self.paneles[i].id) else { return false };
        let m = self.monitor_de(p).clone();
        let area = ((m.area.w as f32 / m.escala) as i32, (m.area.h as f32 / m.escala) as i32);
        let (celda, hueco) = self.celda_suelta();
        let quiere: Vec<[i32; 2]> = self.paneles[i].elementos.iter().map(|e| p.sitios.get(&e.clave).copied().unwrap_or([8, 8])).collect();
        let s = |v| esc(v, m.escala);
        let v: Vec<Rect> = acomodar(&quiere, p.area, area, celda, hueco).iter().map(|r| Rect::new(s(r.x), s(r.y), s(r.w), s(r.h))).collect();
        let (x, y) = (v.iter().map(|r| r.x).min().unwrap_or(0), v.iter().map(|r| r.y).min().unwrap_or(0));
        let (x2, y2) = (v.iter().map(|r| r.der()).max().unwrap_or(1), v.iter().map(|r| r.aba()).max().unwrap_or(1));
        let marco = Rect::new(m.area.x + x, m.area.y + y, x2 - x, y2 - y);
        let sitios: Vec<Rect> = v.iter().map(|r| Rect { x: r.x - x, y: r.y - y, ..*r }).collect();
        let panel = &mut self.paneles[i];
        let cambia = panel.marco != marco || panel.sitios != sitios || panel.escala != m.escala;
        (panel.marco, panel.sitios, panel.escala) = (marco, sitios, m.escala);
        cambia
    }

    fn sueltos_en<'a>(&'a self, m: &'a Monitor, menos: &'a [String]) -> impl Iterator<Item = Rect> + 'a {
        self.paneles
            .iter()
            .filter(|p| self.cfg.parcela(p.id).is_some_and(|q| q.suelta() && self.monitor_de(q).nombre == m.nombre))
            .flat_map(|p| p.elementos.iter().zip(&p.sitios).map(move |(e, r)| (e, Rect { x: r.x + p.marco.x, y: r.y + p.marco.y, ..*r })))
            .filter(|(e, _)| !menos.contains(&e.clave))
            .map(|(_, r)| r)
    }

    pub fn sacar(&mut self, claves: &[String], punto: POINT) {
        if claves.is_empty() {
            return;
        }
        let m = self.monitores.iter().find(|m| m.area.contiene(punto.x, punto.y)).unwrap_or(&self.monitores[0]).clone();
        let l = |v: i32| (v as f32 / m.escala).round() as i32;
        let area = ((m.area.w as f32 / m.escala) as i32, (m.area.h as f32 / m.escala) as i32);
        let (celda, hueco) = self.celda_suelta();
        let ocupado: Vec<Rect> = self
            .parcelas_en(&m)
            .chain(self.sueltos_en(&m, claves))
            .map(|r| Rect::new(l(r.x - m.area.x), l(r.y - m.area.y), l(r.w), l(r.h)))
            .collect();
        let sitios = celdas_libres(area, celda, hueco, &ocupado, (l(punto.x - m.area.x), l(punto.y - m.area.y)), claves.len());
        let nuevos: Vec<(String, [i32; 2])> = claves.iter().cloned().zip(sitios.into_iter().map(|(x, y)| [x, y])).collect();
        let antes = self.cfg.clone();
        let vistos: Vec<(String, [i32; 2])> = self
            .paneles
            .iter()
            .filter(|p| self.cfg.parcela(p.id).is_some_and(|q| q.suelta() && q.monitor == m.nombre && q.area != [area.0, area.1]))
            .flat_map(|p| p.elementos.iter().zip(&p.sitios).map(|(e, r)| (e.clave.clone(), [l(r.x + p.marco.x - m.area.x), l(r.y + p.marco.y - m.area.y)])))
            .collect();
        self.cfg.soltar(&m.nombre, [area.0, area.1], &vistos);
        self.cfg.soltar(&m.nombre, [area.0, area.1], &nuevos);
        self.cambio(antes);
    }

    pub fn iconos_propios(&self) -> bool {
        self.cfg.general.ocultar_iconos && self.cfg.puestas().any(|p| p.tipo == TipoParcela::Iconos)
    }

    pub fn mover(&mut self, i: usize, r: Rect, b: Bordes) {
        self.mover_(i, r, b, 10);
    }

    fn mover_(&mut self, i: usize, r: Rect, b: Bordes, fuerza: i32) {
        let centro = (r.x + r.w / 2, r.y + r.h / 2);
        let m = self.monitores.iter().find(|m| m.area.contiene(centro.0, centro.1)).unwrap_or(&self.monitores[0]);
        let escala = m.escala;
        let mut r = r;
        if self.cfg.general.iman {
            let otras: Vec<Rect> = self
                .paneles
                .iter()
                .enumerate()
                .filter(|(n, p)| *n != i && p.visible)
                .filter_map(|(_, p)| {
                    let q = self.cfg.parcela(p.id).filter(|q| !q.suelta())?;
                    let (w, h) = p.tamano(q, &q.estilo(&self.cfg.estilo));
                    Some(Rect::new(p.marco.x, p.marco.y, w, h))
                })
                .collect();
            r = iman(r, &otras, m.area, esc(fuerza, escala), esc(self.cfg.general.hueco, escala), b);
        }
        self.paneles[i].marco = r;
        unsafe {
            let _ = SetWindowPos(self.paneles[i].hwnd, None, r.x, r.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub fn fijar_sitio(&mut self, i: usize, b: Bordes) {
        self.mover_(i, self.paneles[i].marco, b, 22);
        let r = self.paneles[i].marco;
        let centro = (r.x + r.w / 2, r.y + r.h / 2);
        let dist = |m: &Monitor| {
            let (dx, dy) = (centro.0 - centro.0.clamp(m.area.x, m.area.der()), centro.1 - centro.1.clamp(m.area.y, m.area.aba()));
            dx as i64 * dx as i64 + dy as i64 * dy as i64
        };
        let m = self.monitores.iter().min_by_key(|m| dist(m)).unwrap().clone();
        let vieja = self.paneles[i].escala;
        let l = |v: i32| (v as f32 / m.escala).round() as i32;
        let Some(p) = self.cfg.parcela_mut(self.paneles[i].id) else { return };
        (p.x, p.y) = (l(r.x - m.area.x), l(r.y - m.area.y));
        (p.ancho, p.alto) = ((r.w as f32 / vieja).round() as i32, (r.h as f32 / vieja).round() as i32);
        p.monitor = m.nombre.clone();
        p.area = [(m.area.w as f32 / m.escala) as i32, (m.area.h as f32 / m.escala) as i32];
        let id = self.paneles[i].id;
        self.cfg.seguir_a(id);
        self.situar(i);
        self.pintar(i);
        self.guardar_pronto();
    }

    pub fn pintar(&mut self, i: usize) {
        self.pintar_(i, false);
    }

    fn pintar_(&mut self, i: usize, solo_onda: bool) {
        let App { paneles, cfg, texto, iconos, datos, .. } = self;
        let Some(p) = paneles.get_mut(i) else { return };
        if let Some(q) = cfg.parcela(p.id) {
            if texto.fuentes_en_uso() > 120 {
                texto.vaciar();
            }
            p.tapado = q.tapada(&cfg.privado, p.sobre != panel::Zona::Nada);
            if p.tapado == Some(Tapar::Capturas) && !p.fuera_de_capturas {
                p.tapado = Some(Tapar::Todo);
            }
            p.pestanas = cfg.pestanas(q.id).into_iter().map(|p| (p.id, p.nombre.clone())).collect();
            p.pintar(q, &q.estilo(&cfg.estilo), texto, iconos, datos, solo_onda);
        }
    }

    fn imagen(&mut self, i: usize, con: Option<&Config>) -> Option<(crate::geometria::Rect, Vec<u32>)> {
        let App { paneles, texto, iconos, datos, cfg, .. } = self;
        let c = con.unwrap_or(cfg);
        let p = paneles.get(i)?;
        let q = c.parcela(p.id)?;
        p.imagen(q, &q.estilo(&c.estilo), texto, iconos, datos)
    }

    fn va_a_atenuarse(&mut self, i: usize) {
        let atenua = |c: &Config, id| c.parcela(id).is_some_and(|q| q.estilo(&c.estilo).reposo < 100);
        if self.paneles[i].visible && animar::activas() && atenua(&self.cfg, self.paneles[i].id) {
            if let Some((r, v)) = self.imagen(i, None) {
                animar::cambiar(self.paneles[i].hwnd, r, v, transicion::RAPIDO);
            }
        }
    }

    fn mirar_realce(&mut self) {
        self.realce = match self.cfg.general.realce {
            Realce::Propio => None,
            Realce::Fondo => {
                let img = fondos::a_la_vista(&self.cfg.fondo).iter().find_map(|r| iconos::imagen(r, 160));
                let px = img.map_or_else(|| vec![escritorio::color_liso(); 64], |i| i.px);
                Some(crate::temas::realce(crate::temas::paleta(&px)))
            }
            Realce::Windows => modo::enfasis(),
        };
        self.cfg.estilo.acento = self.realce.unwrap_or(self.cfg.estilo.acento);
    }

    fn realce_al_dia(&mut self) {
        let antes = self.cfg.clone();
        self.mirar_realce();
        if self.cfg != antes {
            self.efectos(&antes);
        }
    }

    fn toca_verla(&self, i: usize, propios: bool) -> bool {
        let p = &self.paneles[i];
        !self.ocultas && self.cfg.parcela(p.id).is_some_and(|q| q.visible_en(&self.cfg.general.escena) && (!q.suelta() || propios && !p.elementos.is_empty()))
    }

    pub fn mostrar_paneles(&mut self) {
        let mut nuevas = false;
        let propios = self.iconos_propios();
        let mut imagenes = std::collections::HashMap::new();
        if animar::activas() {
            for i in 0..self.paneles.len() {
                if self.toca_verla(i, propios) != self.paneles[i].visible {
                    let v = self.imagen(i, None);
                    imagenes.extend(v.map(|v| (self.paneles[i].id, v)));
                }
            }
        }
        for i in 0..self.paneles.len() {
            let ver = self.toca_verla(i, propios);
            let p = &mut self.paneles[i];
            if ver != p.visible {
                p.visible = ver;
                nuevas |= ver;
                if let Some((r, b)) = imagenes.remove(&p.id).and_then(|(r, v)| Some((r, util::en_mapa(r.w, r.h, &v)?))) {
                    if !ver {
                        animar::irse(p.hwnd, r, b, 0, transicion::RAPIDO, animar::Fin::Esconder);
                        continue;
                    }
                    animar::aparecer(p.hwnd, r, 0, transicion::NORMAL);
                    unsafe { util::poner_capa_quieta(p.hwnd, r, (0, 0), b.dc, 255) };
                }
                let tras = if self.altura == Altura::Fondo { HWND_BOTTOM } else { HWND_TOPMOST };
                let modo = if ver { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW | SWP_NOZORDER };
                unsafe {
                    let _ = SetWindowPos(p.hwnd, Some(tras), 0, 0, 0, 0, modo | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
        if nuevas {
            self.ordenar();
            self.temporizador(T_FONDO, 80);
        }
        self.ritmo();
    }

    fn ritmo(&mut self) {
        let (t, ms) = ahora();
        self.datos.ahora = t;
        let (mut musica, mut fluida, mut alguno, mut cada_segundo) = (false, false, false, false);
        let mut nivel = Nivel::Nada;
        let mut carpeta = false;
        for i in 0..self.paneles.len() {
            let p = &mut self.paneles[i];
            let Some(q) = self.cfg.parcela(p.id) else { continue };
            let Some(w) = q.widget.as_ref().filter(|_| p.visible) else { continue };
            alguno = true;
            let minuto = (((t.ano * 12 + t.mes) * 31 + t.dia) as i64 * 24 + t.hora as i64) * 60 + t.minuto as i64;
            let (sello, vivo) = match w.clase {
                Clase::Reloj if w.segundos => (minuto * 60 + t.segundo as i64, true),
                Clase::Reloj => (minuto, false),
                Clase::Calendario => (minuto / 1440, false),
                _ => (0, true),
            };
            cada_segundo |= vivo;
            if p.plegada(q, &q.estilo(&self.cfg.estilo)) {
                continue;
            }
            let tapada = vivo && cubierta(p);
            let antes = std::mem::replace(&mut p.cubierta, tapada);
            if !p.cubierta {
                match w.clase {
                    Clase::Musica => {
                        (musica, fluida) = (true, fluida | w.fluida);
                        carpeta |= w.fuente != Fuente::Aplicaciones;
                    }
                    Clase::Monitor if w.gpu || w.disco => nivel = Nivel::Completo,
                    Clase::Monitor | Clase::Diagnostico if nivel == Nivel::Nada => nivel = Nivel::Basico,
                    _ => {}
                }
                if antes || p.sello != sello {
                    p.sello = sello;
                    self.pintar(i);
                }
            }
        }
        self.barra_al_dia();
        self.boton_al_dia();
        self.tecla_al_dia();
        self.dentro_al_dia();
        alguno |= self.cfg.barra.activa;
        cada_segundo |= self.cfg.barra.activa;
        if nivel == Nivel::Nada && (self.barra_usa(Pieza::Equipo) || self.barra_usa(Pieza::Red)) {
            nivel = Nivel::Basico;
        }
        self.cerrar_sobrantes();
        if carpeta && self.local.is_none() {
            self.local = Some(Local::nuevo(self.hwnd, M_LOCAL));
        }
        if let Some(l) = &mut self.local {
            l.configurar(&carpeta_de_musica(&self.cfg.general), self.cfg.general.musica_aleatoria);
            l.activar(carpeta);
        }
        self.emergente_al_dia();
        self.avisos_al_dia();
        self.correo_al_dia();
        self.pilas_al_dia();
        let leer = musica || self.cfg.emergente.musica || self.barra_usa(Pieza::Musica);
        if leer && self.musica.is_none() {
            self.musica = Some(Musica::nueva(self.hwnd, M_CANCION, M_SONIDO));
        }
        if nivel != Nivel::Nada && self.sistema.is_none() {
            self.sistema = Some(Sistema::nuevo(self.hwnd, M_MUESTRA));
        }
        let suena = [&self.datos.cancion, &self.datos.local].iter().any(|c| c.as_ref().is_some_and(|c| c.sonando));
        if let Some(m) = &mut self.musica {
            m.sonando(suena);
            m.activar(leer, musica, fluida, self.cfg.general.graves_agudos);
            m.pista(self.datos.local.as_ref());
            self.datos.denegado = m.denegada();
        }
        self.informar(musica);
        self.sistema.iter_mut().for_each(|s| s.activar(nivel));
        if alguno {
            let falta = if cada_segundo { 1000 - ms } else { (60 - t.segundo) * 1000 - ms };
            self.temporizador(T_RITMO, falta.max(1) as u32 + 8);
        } else {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), T_RITMO);
            }
        }
    }

    fn informar(&mut self, activa: bool) {
        let sonido = self.musica.as_ref().map(|m| m.informe()).unwrap_or_default();
        let t = format!(
            "Desktyle {}\r\nWidget de música a la vista: {}\r\nGraves y agudos reales: {}\r\nFondo: {}\r\nEmergente: {} veces, y {} calladas por la pantalla completa\r\nBarra de tareas: {}\r\nBotón Inicio: {}\r\nBarra: {}\r\nMenú de inicio: {}\r\nTecla Windows: {}\r\nModo avanzado: {}\r\nVentanas animadas: {} al aparecer, {} al minimizar y {} sin copia\r\n{sonido}\r\nVeces que hubo que recolocar los contenedores:\r\n{}\r\n",
            env!("CARGO_PKG_VERSION"),
            if activa { "sí" } else { "no" },
            if self.cfg.general.graves_agudos { "sí" } else { "no" },
            match (self.cfg.fondo.activo, self.fondos.aviso) {
                (false, _) => "apagado",
                (_, None) => "puesto",
                (_, Some(a)) => a,
            },
            self.emergente.veces.0,
            self.emergente.veces.1,
            self.barra_informe(),
            self.boton_informe(),
            barra_windows::informe(),
            match (self.cfg.inicio.activo, self.cfg.inicio_propio()) {
                (false, _) => "apagado".to_string(),
                (_, true) => format!("encendido, también con el botón de la barra de Desktyle; {}", inicio::informe()),
                _ => format!("encendido; {}", inicio::informe()),
            },
            if self.tecla.as_ref().is_some_and(|t| t.abre_menu()) { format!("abre el menú de Desktyle; {}", tecla::informe()) } else { "la de Windows".into() },
            dentro::informe(),
            self.efectos.veces.0,
            self.efectos.veces.1,
            self.efectos.veces.2,
            self.apuntes.join("\r\n")
        );
        let pilas = self.datos.pilas.as_ref().map_or("sin preguntar".into(), |v| format!("{} conectados, {} con batería", v.len(), v.iter().filter(|a| a.bateria.is_some()).count()));
        let t = format!("{t}Arranque: {}\r\nBarra de Desktyle: {}\r\nAparatos Bluetooth: {pilas}\r\nAnimaciones: {}\r\nNotificaciones: {}\r\nColor en movimiento: {}\r\nEfectos del ratón: {}\r\nPantalla de bloqueo: {}\r\nÚltimo cierre: {}\r\nVentanas con marco de Desktyle: {}\r\n", arranque::informe(), self.tareas.informe(), reloj::informe(), avisos::informe(), movimiento::informe(), estela::informe(), self.fondos.bloqueo.informe(), vida::informe(), self.vestidas_informe());
        let t = format!("{t}Programas de la barra (quién es cada icono <- sus ventanas):\r\n{}", self.tareas.programas.informe());
        let t = format!("{t}Ventanas de administrador: {}\r\n", dock::informe_de_ordenes());
        let t = format!("{t}Últimos pasos de la tecla Windows:\r\n{}", tecla::pasos());
        let espera = Duration::from_secs(if t == self.informe.0 { 300 } else { 20 });
        if self.informe.1.is_some_and(|i| i.elapsed() < espera) {
            return;
        }
        if let Some(c) = renovar::carpeta() {
            let _ = std::fs::write(c.with_file_name("diagnostico.txt"), format!("{t}Memoria: {}\r\n", memoria::informe()));
        }
        self.informe = (t, Some(Instant::now()));
    }

    fn musica_pulsar(&self, f: Fuente, p: musica::Pulsacion) {
        if self.datos.es_carpeta(f) {
            self.local.iter().for_each(|l| l.pulsar(p));
        } else {
            self.musica.iter().for_each(|m| m.pulsar(p));
        }
    }

    fn musica_ir(&self, f: Fuente, a: f32) {
        if self.datos.es_carpeta(f) {
            self.local.iter().for_each(|l| l.ir(a));
        } else {
            self.musica.iter().for_each(|m| m.ir(a));
        }
    }

    fn pilas_al_dia(&mut self) {
        if self.barra_usa(Pieza::Pilas) || self.cfg.puestas().any(|p| p.clase() == Some(Clase::Baterias)) {
            let h = self.hwnd;
            self.pilas.get_or_insert_with(|| pilas::Pilas::nuevo(h, M_PILAS));
        } else if self.pilas.take().is_some() {
            self.datos.pilas = None;
        }
    }

    fn correo_al_dia(&mut self) {
        if !self.barra_usa(Pieza::Correo) && !self.cfg.puestas().any(|p| p.clase() == Some(Clase::Correo)) {
            if self.correo.take().is_some() {
                (self.datos.correo, self.datos.estado_correo) = Default::default();
            }
            return;
        }
        let c = &self.cfg.general.correo;
        let servidor = if c.servidor.is_empty() { crate::correo::servidor(&c.cuenta).unwrap_or_default().to_string() } else { c.servidor.clone() };
        let cuenta = correo::Cuenta { correo: c.cuenta.clone(), servidor, principal: c.principal, minutos: c.minutos as u64, vez: self.clave_de_correo };
        let falta = if c.cuenta.is_empty() {
            Some(EstadoCorreo::SinCuenta)
        } else if cuenta.servidor.is_empty() {
            Some(EstadoCorreo::SinServidor)
        } else {
            None
        };
        let (h, m) = (self.hwnd, M_CORREO);
        let hilo = self.correo.get_or_insert_with(|| correo::Correo::nuevo(h, m));
        if !hilo.vale(&cuenta) {
            let falta = falta.or_else(|| correo::leer_clave(&cuenta.correo).is_none().then_some(EstadoCorreo::SinClave));
            hilo.configurar(cuenta, falta.is_none());
            self.datos.correo = Default::default();
            self.datos.estado_correo = falta.unwrap_or(EstadoCorreo::Leyendo);
            self.pintar_widgets(&[Clase::Correo], false);
        }
    }

    fn cerrar_sobrantes(&mut self) {
        let hay = |f: &dyn Fn(&Widget) -> bool| self.cfg.puestas().filter_map(|p| p.widget.as_ref()).any(f);
        let musica = self.cfg.emergente.musica || self.barra_usa(Pieza::Musica) || hay(&|w| w.clase == Clase::Musica);
        let carpeta = hay(&|w| w.clase == Clase::Musica && w.fuente != Fuente::Aplicaciones);
        let equipo = self.barra_usa(Pieza::Equipo) || self.barra_usa(Pieza::Red) || hay(&|w| matches!(w.clase, Clase::Monitor | Clase::Diagnostico));
        if !musica && self.musica.take().is_some() {
            (self.datos.cancion, self.datos.cuadro) = Default::default();
        }
        if !carpeta && self.local.take().is_some() {
            self.datos.local = None;
        }
        if !equipo && self.sistema.take().is_some() {
            self.datos.historial = Default::default();
        }
    }

    fn pintar_widgets(&mut self, de: &[Clase], solo_onda: bool) {
        for i in 0..self.paneles.len() {
            let p = &self.paneles[i];
            let suyo = self.cfg.parcela(p.id).and_then(|q| q.clase()).is_some_and(|c| de.contains(&c));
            if suyo && p.visible && !p.cubierta {
                self.pintar_(i, solo_onda);
            }
        }
    }

    pub fn nuevo_widget(&mut self, clase: Clase) -> u32 {
        let m = &self.monitores[0];
        let s = |v| esc(v, m.escala);
        let (w, h) = clase.tamano();
        let r = self.sitio_libre(m, s(w), s(h), None);
        if self.ocultas {
            self.alternar_ocultas();
        }
        let mut p = Parcela::de_widget(clase);
        p.nombre = t(&p.nombre).into();
        let usado = |n: &str| self.cfg.parcelas.iter().any(|p| p.nombre == n);
        if usado(&p.nombre) {
            p.nombre = (2..).map(|i| format!("{} {i}", p.nombre)).find(|n| !usado(n)).unwrap_or_default();
        }
        self.nueva_parcela(r, p)
    }

    pub fn alinear_todo(&mut self) {
        let antes = self.cfg.clone();
        for m in self.monitores.clone() {
            let area = ((m.area.w as f32 / m.escala) as i32, (m.area.h as f32 / m.escala) as i32);
            let suyas: Vec<u32> = self.cfg.parcelas.iter().filter(|p| !p.suelta() && self.panel(p.id).is_some_and(|x| x.visible) && self.monitor_de(p).nombre == m.nombre).map(|p| p.id).collect();
            let rs: Vec<Rect> = suyas.iter().filter_map(|id| Some(adaptar(self.cfg.parcela(*id)?, area))).collect();
            for (id, r) in suyas.iter().zip(alinear(&rs, area, self.cfg.general.hueco)) {
                let Some(p) = self.cfg.parcela_mut(*id) else { continue };
                (p.x, p.y, p.ancho, p.alto) = (r.x, r.y, r.w, r.h);
                (p.monitor, p.area) = (m.nombre.clone(), [area.0, area.1]);
            }
        }
        self.cambio(antes);
    }

    pub fn ordenar(&self) {
        let suelta = |p: &&Panel| self.cfg.parcela(p.id).is_some_and(|q| q.suelta());
        let (abajo, arriba): (Vec<&Panel>, Vec<&Panel>) = self.paneles.iter().filter(|p| p.visible).partition(suelta);
        for p in abajo.into_iter().chain(arriba) {
            if self.altura == Altura::Frente {
                unsafe {
                    let _ = SetWindowPos(p.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                }
            } else {
                escritorio::sobre_el_fondo(p.hwnd);
            }
        }
    }

    pub fn poner_altura(&mut self, a: Altura) {
        if self.altura != a {
            self.altura = a;
            self.ordenar();
        }
    }

    fn revisar_altura(&mut self) {
        let f = unsafe { GetForegroundWindow() };
        if self.altura == Altura::Frente {
            if f.is_invalid() {
                self.temporizador(T_ORDEN2, 250);
            } else if f != self.hwnd && !escritorio::es_escritorio(f) && escritorio::clase(f) != "Shell_TrayWnd" {
                self.poner_altura(Altura::Fondo);
            }
            return;
        }
        let cuenta = |a: &App| {
            let v: Vec<escritorio::Sitio> = a.paneles.iter().filter(|p| p.visible).map(|p| escritorio::sitio(p.hwnd)).collect();
            [escritorio::Sitio::Tapada, escritorio::Sitio::SobrePrograma].map(|s| v.iter().filter(|x| **x == s).count())
        };
        let antes = cuenta(self);
        if antes == [0, 0] {
            return;
        }
        for p in self.paneles.iter().filter(|p| p.visible && escritorio::sitio(p.hwnd) != escritorio::Sitio::Bien) {
            escritorio::sobre_el_fondo(p.hwnd);
        }
        let ahora = cuenta(self);
        if ahora[0] < antes[0] {
            self.recien_subidas = true;
            self.temporizador(T_ORDEN2, 350);
        }
        if renovar::carpeta().is_some() {
            let t = self.datos.ahora;
            let activa = if f.is_invalid() { "ninguna" } else if escritorio::es_escritorio(f) { "escritorio" } else { "un programa" };
            self.apuntes.push(format!("{:02}:{:02} activa: {activa}, tapadas: {}, sobre un programa: {}, después: {} y {}", t.hora, t.minuto, antes[0], antes[1], ahora[0], ahora[1]));
            if self.apuntes.len() > 12 {
                self.apuntes.remove(0);
            }
        }
    }

    pub fn releer(&mut self) {
        self.items = archivos::leer_escritorio();
        if let Some(p) = self.items.iter_mut().find(|e| e.clave == archivos::PAPELERA) {
            p.modificado = self.papelera;
        }
    }

    pub fn refrescar_pronto(&mut self) {
        if !self.refresco_pendiente {
            self.refresco_pendiente = true;
            self.temporizador(T_REFRESCAR, 300);
        }
    }

    fn refrescar(&mut self) {
        self.refresco_pendiente = false;
        self.releer_config();
        self.releer();
        for i in self.repartir() {
            self.pintar(i);
        }
        self.mostrar_paneles();
        self.vigilar();
        self.podar_iconos();
    }

    fn repartir(&mut self) -> Vec<usize> {
        let r = reglas::repartir(&self.items, &self.cfg.parcelas);
        let mut cambiados = Vec::new();
        let mut sueltas = Vec::new();
        for (p, suyos) in self.cfg.parcelas.iter().zip(r) {
            let Some(i) = self.paneles.iter().position(|x| x.id == p.id) else { continue };
            let (lista, aviso) = match p.tipo {
                TipoParcela::Iconos | TipoParcela::Sueltos => (suyos.into_iter().map(|k| self.items[k].clone()).collect(), None),
                TipoParcela::Widget => (vec![], None),
                TipoParcela::Carpeta => match archivos::leer_carpeta(&p.carpeta) {
                    Ok(mut v) => {
                        if !p.regla.trim().is_empty() {
                            v.retain(|e| reglas::coincide(e, &p.regla));
                        }
                        v.sort_by(|a, b| reglas::comparar(a, b, p.orden));
                        (v, None)
                    }
                    Err(_) => (vec![], Some(t("No se puede abrir esta carpeta").to_string())),
                },
            };
            let (lista, aviso) = match self.busqueda.as_ref().filter(|b| b.id == p.id) {
                Some(b) => b.filtrar(lista, aviso),
                None => (lista, aviso),
            };
            let suelta = p.suelta();
            let panel = &mut self.paneles[i];
            let mut cambia = false;
            if panel.elementos != lista || panel.aviso != aviso {
                panel.elegidos.retain(|k| lista.iter().any(|e| e.clave == *k));
                panel.elementos = lista;
                panel.aviso = aviso;
                panel.sobre = Default::default();
                if matches!(panel.gesto, panel::Gesto::Pulsar { .. }) {
                    panel.gesto = Default::default();
                }
                cambia = true;
            }
            if suelta {
                sueltas.push((i, cambia));
            } else if cambia {
                cambiados.push(i);
            }
        }
        for (i, cambia) in sueltas {
            if self.situar_sueltos(i) || cambia {
                cambiados.push(i);
            }
        }
        cambiados
    }

    pub fn colocar(&mut self, id: u32, claves: &[String], antes_de: Option<&str>) {
        self.dejar_de_buscar();
        let Some(p) = self.panel(id) else { return };
        if claves.is_empty() {
            return;
        }
        let actuales: Vec<String> = p.elementos.iter().map(|e| e.clave.clone()).collect();
        let antes = self.cfg.clone();
        self.cfg.colocar(id, &actuales, claves, antes_de);
        self.cambio(antes);
    }

    fn vigilar(&mut self) {
        let mut quiero = vec![self.escritorio.clone(), self.publico.clone(), self.dir.clone()];
        quiero.extend(renovar::carpeta());
        quiero.extend(self.cfg.puestas().filter(|p| p.tipo == TipoParcela::Carpeta && !p.carpeta.is_empty()).map(|p| PathBuf::from(&p.carpeta)));
        quiero.sort();
        quiero.dedup();
        quiero.truncate(60); // Windows waits on 63 handles at most.
        self.vigilantes.retain(|v| quiero.contains(&v.ruta));
        for r in quiero {
            if !self.vigilantes.iter().any(|v| v.ruta == r) {
                self.vigilantes.extend(Vigilante::nuevo(r));
            }
        }
    }

    fn marca_ocultos(&self) -> PathBuf {
        self.dir.join("iconos-ocultos")
    }

    fn iconos_de_windows(&mut self) {
        let ocultar = self.iconos_propios();
        let marca = self.marca_ocultos();
        if ocultar {
            let Some(estan) = escritorio::iconos() else { return };
            if estan == escritorio::DeWindows::Ocultos && !marca.exists() {
                return;
            }
            let con_fondo = self.cfg.fondo.activo && escritorio::todo_en_progman();
            let quiero = if con_fondo { escritorio::DeWindows::Transparentes } else { escritorio::DeWindows::Ocultos };
            if estan != quiero {
                let _ = std::fs::write(&marca, "");
                escritorio::poner_iconos(quiero);
            }
        } else if !ocultar && marca.exists() {
            escritorio::mostrar_iconos(true);
            let _ = std::fs::remove_file(&marca);
        }
    }

    fn registrar_atajos(&mut self) {
        let g = &self.cfg.general;
        let del_menu = if self.cfg.inicio.activo { self.cfg.inicio.atajo.clone() } else { String::new() };
        for (i, t) in [&g.atajo_ocultar, &g.atajo_frente, &g.atajo_escena, &del_menu, &self.cfg.privado.atajo].into_iter().enumerate() {
            let n = i as i32 + 1;
            self.atajos_ok[i] = unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), n);
                t.trim().is_empty()
                    || crate::atajos::leer(t).is_some_and(|(m, vk)| RegisterHotKey(Some(self.hwnd), n, HOT_KEY_MODIFIERS(m | 0x4000), vk).is_ok())
            };
        }
    }

    /// Raw input, so no global hooks are needed.
    pub fn escuchar_clics(&self) {
        // Only with the desktop in front: raw input is too frequent during games.
        let delante = self.iconos_propios() && escritorio::en_escritorio(unsafe { GetForegroundWindow() });
        let si = delante || estela::activa() && !emergente::en_juego() || self.cfg.general.doble_clic_fondo || self.paneles.iter().any(|p| !p.elegidos.is_empty());
        let d = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: if si { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
            hwndTarget: if si { self.hwnd } else { HWND::default() },
        };
        unsafe {
            let _ = RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32);
        }
    }

    fn clic_global(&mut self, lp: LPARAM) {
        let mut r = RAWINPUT::default();
        let mut n = size_of::<RAWINPUT>() as u32;
        let leido = unsafe { GetRawInputData(HRAWINPUT(lp.0 as *mut _), RID_INPUT, Some(&mut r as *mut _ as *mut _), &mut n, size_of::<RAWINPUTHEADER>() as u32) };
        let boton: u16 = if lazo::cambiados() { 4 } else { 1 };
        if leido == u32::MAX {
            return;
        }
        let botones = unsafe { r.data.mouse.Anonymous.Anonymous.usButtonFlags };
        estela::raton(botones & boton != 0, botones & (5 - boton) != 0);
        if botones & boton == 0 {
            return;
        }
        let c = cursor();
        let bajo = unsafe { WindowFromPoint(c) };
        if !self.paneles.iter().any(|p| p.hwnd == bajo) {
            self.lazo_empezar();
            if !unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) < 0 } {
                self.soltar_otras(usize::MAX);
            }
            self.escuchar_clics();
        }
        if !self.cfg.general.doble_clic_fondo {
            return;
        }
        let t = unsafe { GetMessageTime() } as u32;
        let (t0, x0, y0) = self.ultimo_clic;
        self.ultimo_clic = (t, c.x, c.y);
        let doble = t.wrapping_sub(t0) <= unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() } && (c.x - x0).abs() < 5 && (c.y - y0).abs() < 5;
        if doble && escritorio::en_escritorio(bajo) && !escritorio::iconos_visibles() {
            self.ultimo_clic.0 = 0;
            self.alternar_ocultas();
        }
    }

    pub fn alternar_ocultas(&mut self) {
        self.ocultas = !self.ocultas;
        self.mostrar_paneles();
    }

    fn icono_bandeja(&self) -> NOTIFYICONDATAW {
        let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.hwnd, uID: 1, ..Default::default() };
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        n.uCallbackMessage = M_BANDEJA;
        n.hIcon = self.icono.as_ref().map_or_else(icono_app, |i| i.chico);
        copiar_z(&mut n.szTip, "Desktyle");
        n
    }

    pub fn icono_al_dia(&mut self) {
        let (h, s, v) = self.cfg.estilo.acento.hsv();
        let acento = Color::de_hsv(h, s.min(0.8), v.max(0.75));
        let ventana = self.ajustes.as_ref().map(|j| j.ventana());
        if self.icono.as_ref().is_none_or(|i| i.acento != acento) {
            let lado = |m| unsafe { GetSystemMetrics(m) };
            let (Some(chico), Some(grande)) = (crear_icono(lado(SM_CXSMICON), acento), crear_icono(lado(SM_CXICON), acento)) else { return };
            let antes = self.icono.replace(Icono { acento, chico, grande });
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &self.icono_bandeja());
            }
            self.icono_en(ventana);
            drop(antes);
        } else {
            self.icono_en(ventana);
        }
    }

    fn icono_en(&self, ventana: Option<HWND>) {
        if let (Some(h), Some(i)) = (ventana, &self.icono) {
            for (cual, icono) in [(ICON_SMALL, i.chico), (ICON_BIG, i.grande)] {
                unsafe { SendMessageW(h, WM_SETICON, Some(WPARAM(cual as usize)), Some(LPARAM(icono.0 as isize))) };
            }
        }
    }

    fn globo(&self, titulo: &str, texto: &str) {
        let mut n = self.icono_bandeja();
        n.uFlags = NIF_INFO;
        copiar_z(&mut n.szInfoTitle, t(titulo));
        copiar_z(&mut n.szInfo, texto);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &n);
        }
    }

    pub fn nueva_parcela(&mut self, r: Rect, base: Parcela) -> u32 {
        let antes = self.cfg.clone();
        let id = self.cfg.id_libre();
        let m = self.monitores.iter().find(|m| m.area.contiene(r.x + r.w / 2, r.y + r.h / 2)).unwrap_or(&self.monitores[0]);
        let l = |v: i32| (v as f32 / m.escala).round() as i32;
        if base.widget.is_some() {
            self.cfg.modulos.widgets = true;
        } else {
            self.cfg.modulos.contenedores = true;
        }
        self.cfg.parcelas.push(Parcela {
            id,
            x: l(r.x - m.area.x),
            y: l(r.y - m.area.y),
            ancho: l(r.w),
            alto: l(r.h),
            monitor: m.nombre.clone(),
            area: [l(m.area.w), l(m.area.h)],
            escena: String::new(),
            ..base
        });
        self.cambio(antes);
        id
    }

    pub fn hueco(&self) -> Rect {
        let m = &self.monitores[0];
        let s = |v| esc(v, m.escala);
        self.sitio_libre(m, s(340), s(240), None)
    }

    fn parcelas_en<'a>(&'a self, m: &'a Monitor) -> impl Iterator<Item = Rect> + 'a {
        let l = |v: i32| (v as f32 / m.escala) as i32;
        let s = |v| esc(v, m.escala);
        let suyas = self.cfg.puestas().filter(|p| !p.suelta() && p.visible_en(&self.cfg.general.escena) && self.monitor_de(p).nombre == m.nombre);
        suyas.map(move |p| {
            let r = adaptar(p, (l(m.area.w), l(m.area.h)));
            Rect::new(m.area.x + s(r.x), m.area.y + s(r.y), s(r.w), s(r.h))
        })
    }

    fn sitio_libre(&self, m: &Monitor, w: i32, h: i32, cerca: Option<(i32, i32)>) -> Rect {
        let s = |v| esc(v, m.escala);
        let ocupado: Vec<Rect> = self.parcelas_en(m).chain(self.sueltos_en(m, &[])).collect();
        let minimo = (s(LADO_MIN), s(ALTO_MIN));
        hueco_libre(m.area, &ocupado, (w, h), minimo, s(self.cfg.general.hueco), cerca)
    }

    fn cerrar(&mut self) {
        renovar::confirmar();
        vida::apuntar("cerrado con normalidad");
        self.tecla = None;
        self.tareas_quitar();
        self.sin_barra_quitar();
        self.avisos_quitar();
        fondos::cerrar();
        cursores::quitar(&self.dir);
        sonidos::quitar(&self.dir);
        self.ventanas_quitar();
        self.guardar();
        self.efectos_quitar();
        if self.marca_ocultos().exists() {
            escritorio::mostrar_iconos(true);
            let _ = std::fs::remove_file(self.marca_ocultos());
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.icono_bandeja());
        }
    }
}

fn windows_en_espanol() -> bool {
    const ESPANOL: u16 = 0x0A;
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 0x3FF == ESPANOL }
}

fn carpeta_de_musica(g: &General) -> String {
    if g.musica_carpeta.is_empty() { archivos::musica().to_string_lossy().into_owned() } else { g.musica_carpeta.clone() }
}

fn ahora() -> (Ahora, i32) {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let n = |v: u16| v as i32;
    (Ahora { ano: n(t.wYear), mes: n(t.wMonth), dia: n(t.wDay), hora: n(t.wHour), minuto: n(t.wMinute), segundo: n(t.wSecond) }, n(t.wMilliseconds))
}

fn cubierta(p: &Panel) -> bool {
    let r = p.marco.dentro((p.marco.w.min(p.marco.h) / 6).max(1));
    let puntos = [(r.x + r.w / 2, r.y + r.h / 2), (r.x, r.y), (r.der(), r.y), (r.x, r.aba()), (r.der(), r.aba())];
    puntos.iter().all(|(x, y)| unsafe { WindowFromPoint(POINT { x: *x, y: *y }) } != p.hwnd)
}

fn fecha(con_hora: bool) -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let dia = format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay);
    if con_hora { format!("{dia} {:02}.{:02}.{:02}", t.wHour, t.wMinute, t.wSecond) } else { dia }
}

struct Icono {
    acento: Color,
    chico: HICON,
    grande: HICON,
}

impl Drop for Icono {
    fn drop(&mut self) {
        for i in [self.chico, self.grande] {
            unsafe {
                let _ = DestroyIcon(i);
            }
        }
    }
}

fn crear_icono(lado: i32, acento: Color) -> Option<HICON> {
    use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
    let i = crate::logo::icono(lado, acento);
    unsafe {
        let color = CreateBitmap(lado, lado, 1, 32, Some(i.px.as_ptr().cast()));
        let mascara = CreateBitmap(lado, lado, 1, 1, None);
        let r = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mascara, hbmColor: color }).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mascara.into());
        r
    }
}

pub fn icono_app() -> HICON {
    unsafe {
        let m = GetModuleHandleW(None).unwrap_or_default();
        LoadIconW(Some(m.into()), PCWSTR(1 as *const u16)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default()
    }
}

#[derive(Clone)]
enum Orden_ {
    Personalizar(Option<u32>),
    Dibujar,
    CarpetaViva,
    Widget(Clase),
    Ajustar(u32, Widget),
    CarpetaMusica,
    Aleatorio,
    Cancion(String),
    Ocultar,
    Frente,
    Escena(String),
    Plegar(u32),
    Renombrar(u32),
    Mover(u32),
    Ordenar(u32, Orden),
    Vista(u32, Vista),
    Juntar(u32, u32),
    Separar(u32),
    Eliminar(u32),
    AbrirCarpeta(String),
    Alinear,
    Fondo,
    Privado,
    Privada(u32),
    Buscar(u32),
    Bloquear,
    Salir,
}

fn opciones_generales(a: &App) -> Vec<Op<Orden_>> {
    let g = &a.cfg.general;
    let mut v = vec![item("Dibujar un contenedor nuevo", Orden_::Dibujar), item("Añadir una carpeta en vivo…", Orden_::CarpetaViva)];
    v.push(Op::Sub(t("Añadir un widget").into(), Clase::TODAS.iter().map(|(c, n)| item(n, Orden_::Widget(*c))).collect()));
    v.push(Op::Linea);
    if !g.escenas.is_empty() {
        let e = g.escenas.iter().map(|e| Op::Marca(e.clone(), *e == g.escena, Orden_::Escena(e.clone()))).collect();
        v.push(Op::Sub(t("Escena").into(), e));
    }
    if !a.cfg.fondo.archivo.is_empty() {
        v.push(Op::Marca(t("Fondo animado").into(), a.cfg.fondo.activo, Orden_::Fondo));
    }
    v.push(Op::Marca(t("Modo privado").into(), a.cfg.privado.activo, Orden_::Privado));
    v.push(item("Alinear todo", Orden_::Alinear));
    v.push(Op::Marca(t("Bloquear posiciones").into(), g.bloquear, Orden_::Bloquear));
    v
}

fn menu_de_musica(a: &App, id: u32, w: &Widget, v: &mut Vec<Op<Orden_>>) {
    let g = &a.cfg.general;
    let fuentes = [("Cualquier aplicación", Fuente::Aplicaciones), ("Cualquier aplicación y mi carpeta", Fuente::Ambas), ("Solo mi carpeta", Fuente::Carpeta)];
    v.push(Op::Sub(t("Origen").into(), fuentes.map(|(t, f)| Op::Marca(idioma::t(t).into(), w.fuente == f, Orden_::Ajustar(id, Widget { fuente: f, ..w.clone() }))).into()));
    if w.fuente == Fuente::Aplicaciones {
        return;
    }
    let rutas = a.local.as_ref().map(|l| l.rutas()).unwrap_or_default();
    let rutas = &rutas[..rutas.len().min(1500)];
    let mut m: Vec<Op<Orden_>> = Vec::new();
    for (grupo, canciones) in crate::lista::grupos(rutas, &carpeta_de_musica(g)) {
        let c = canciones.into_iter().map(|(n, r)| Op::Item(n.replace('&', "&&"), Orden_::Cancion(r)));
        if grupo.is_empty() {
            m.extend(c);
        } else {
            m.push(Op::Sub(grupo.replace('&', "&&"), c.collect()));
        }
    }
    if !m.is_empty() {
        v.push(Op::Sub(t("Elegir canción").into(), m));
    }
    v.push(Op::Marca(t("Orden aleatorio").into(), g.musica_aleatoria, Orden_::Aleatorio));
    v.push(item("Cambiar la carpeta de música…", Orden_::CarpetaMusica));
}

fn formas(id: u32, w: &Widget) -> Vec<Op<Orden_>> {
    let alterna = |t: &str, puesta: bool, f: &dyn Fn(&mut Widget)| {
        let mut n = w.clone();
        f(&mut n);
        Op::Marca(idioma::t(t).into(), puesta, Orden_::Ajustar(id, n))
    };
    let mut v: Vec<Op<Orden_>> = w.formas().into_iter().map(|(n, x)| Op::Marca(t(n).into(), x == *w, Orden_::Ajustar(id, x))).collect();
    match w.clase {
        Clase::Reloj => v.extend([
            Op::Linea,
            alterna("Segundos", w.segundos, &|w| w.segundos = !w.segundos),
            alterna("Fecha", w.fecha, &|w| w.fecha = !w.fecha),
        ]),
        Clase::Calendario => v.extend([
            alterna("Empezar en domingo", w.desde_domingo, &|w| w.desde_domingo = !w.desde_domingo),
            alterna("Números de semana", w.semanas, &|w| w.semanas = !w.semanas),
        ]),
        _ => {}
    }
    v
}

fn menu_de_bandeja() {
    let Some((h, ops)) = con(|a| {
        let mut v = vec![item("Personalizar…", Orden_::Personalizar(None)), Op::Linea];
        v.extend(opciones_generales(a));
        v.extend([
            Op::Marca(t("Ocultar contenedores").into(), a.ocultas, Orden_::Ocultar),
            Op::Marca(t("Traer al frente").into(), a.altura == Altura::Frente, Orden_::Frente),
            Op::Linea,
            item("Salir", Orden_::Salir),
        ]);
        (a.hwnd, v)
    }) else {
        return;
    };
    if let Some(o) = menu::mostrar(h, ops) {
        ordenar(o);
    }
}

pub fn menu_de_panel(id: u32) {
    let Some(Some((h, ops))) = con(|a| {
        let p = a.cfg.parcela(id)?;
        let vista = p.estilo(&a.cfg.estilo).vista;
        let mut v = vec![
            item(if p.widget.is_some() { "Personalizar este widget…" } else { "Personalizar este contenedor…" }, Orden_::Personalizar(Some(id))),
            item("Cambiar nombre", Orden_::Renombrar(id)),
        ];
        if !a.cfg.general.bloquear {
            v.insert(0, item("Cambiar de sitio con un clic", Orden_::Mover(id)));
        }
        if p.estilo(&a.cfg.estilo).titulo_visible {
            v.push(Op::Marca(t("Plegado").into(), p.plegada, Orden_::Plegar(id)));
        }
        if let Some(w) = &p.widget {
            let f = formas(id, w);
            if !f.is_empty() {
                v.push(Op::Sub(t("Forma").into(), f));
            }
            if w.clase == Clase::Musica {
                menu_de_musica(a, id, w, &mut v);
            }
        } else {
            v.push(Op::Sub(
                t("Ordenar").into(),
                [("A mano", Orden::Manual), ("Por nombre", Orden::Nombre), ("Por tipo", Orden::Tipo), ("Recientes primero", Orden::Reciente)]
                    .into_iter()
                    .map(|(t, o)| Op::Marca(idioma::t(t).into(), p.orden == o, Orden_::Ordenar(id, o)))
                    .collect(),
            ));
            v.push(Op::Sub(
                t("Ver como").into(),
                [("Cuadrícula", Vista::Cuadricula), ("Lista", Vista::Lista)]
                    .into_iter()
                    .map(|(t, o)| Op::Marca(idioma::t(t).into(), vista == o, Orden_::Vista(id, o)))
                    .collect(),
            ));
        }
        if p.admite_pestanas() || p.clase() == Some(Clase::Correo) {
            v.push(Op::Marca(t("Siempre tapado").into(), p.privada, Orden_::Privada(id)));
        }
        if p.admite_pestanas() {
            v.insert(1, item("Buscar…", Orden_::Buscar(id)));
            let libres = a.cfg.parcelas.iter().filter(|q| q.id != id && q.admite_pestanas() && !q.detras && (q.grupo == 0 || q.grupo != p.grupo));
            let otras: Vec<Op<Orden_>> = libres.map(|q| Op::Item(q.nombre.replace('&', "&&"), Orden_::Juntar(id, q.id))).collect();
            if !otras.is_empty() {
                v.push(Op::Sub(t("Poner como pestaña en").into(), otras));
            }
            if p.grupo != 0 {
                v.push(item("Separar esta pestaña", Orden_::Separar(id)));
            }
        }
        if p.tipo == TipoParcela::Carpeta {
            v.push(item("Abrir la carpeta", Orden_::AbrirCarpeta(p.carpeta.clone())));
        }
        v.push(item(if p.widget.is_some() { "Eliminar widget" } else { "Eliminar contenedor" }, Orden_::Eliminar(id)));
        v.push(Op::Linea);
        v.extend(opciones_generales(a));
        Some((a.hwnd, v))
    }) else {
        return;
    };
    if let Some(o) = menu::mostrar(h, ops) {
        ordenar(o);
    }
}

pub fn menu_de_iconos(id: u32, rutas: Vec<String>) {
    #[derive(Clone, Copy, PartialEq)]
    enum Propia {
        Sacar,
        Reglas,
        Icono,
        IconoSuyo,
    }
    let Some((h, propias, punto)) = con(|a| {
        let mut v = Vec::new();
        let p = a.cfg.parcela(id);
        let fijo = p.is_some_and(|p| a.items.iter().any(|e| rutas.contains(&e.ruta) && p.elementos.contains(&e.clave)));
        match p.map(|p| p.tipo) {
            Some(TipoParcela::Sueltos) => v.push((t("Devolver a los contenedores"), Propia::Reglas)),
            Some(TipoParcela::Iconos) => {
                if a.iconos_propios() {
                    v.push((t("Sacar al escritorio"), Propia::Sacar));
                }
                if fijo {
                    v.push((t("Dejar que decidan las reglas"), Propia::Reglas));
                }
            }
            _ => {}
        }
        if rutas.len() == 1 {
            v.push((t("Cambiar icono en Desktyle…"), Propia::Icono));
            if a.cfg.iconos.propios.contains_key(&iconos::clave_de(&rutas[0])) {
                v.push((t("Volver a su icono"), Propia::IconoSuyo));
            }
        }
        (a.hwnd, v, cursor())
    }) else {
        return;
    };
    let textos: Vec<&str> = propias.iter().map(|p| p.0).collect();
    match archivos::menu_contextual(h, &rutas, &textos) {
        Ok(archivos::Elegido::Renombrar) => renombrar_archivo(id, rutas[0].clone()),
        Ok(archivos::Elegido::Propia(n)) if propias[n].1 == Propia::Icono => {
            if let Some(r) = archivos::elegir_archivo(h, "Elige un icono", "Iconos e imágenes", "*.ico;*.png") {
                editar(|c| {
                    c.iconos.activo = true;
                    c.iconos.propios.insert(iconos::clave_de(&rutas[0]), r);
                });
            }
        }
        Ok(archivos::Elegido::Propia(n)) => {
            con(|a| {
                let claves: Vec<String> = a.items.iter().filter(|e| rutas.contains(&e.ruta)).map(|e| e.clave.clone()).collect();
                match propias[n].1 {
                    Propia::Sacar => a.sacar(&claves, punto),
                    Propia::Icono => {}
                    Propia::IconoSuyo => {
                        let antes = a.cfg.clone();
                        a.cfg.iconos.propios.remove(&iconos::clave_de(&rutas[0]));
                        a.cambio(antes);
                    }
                    Propia::Reglas => {
                        let antes = a.cfg.clone();
                        a.cfg.olvidar(&claves);
                        a.cambio(antes);
                    }
                }
            });
        }
        _ => {}
    }
    con(|a| a.refrescar_pronto());
}

fn renombrar_archivo(id: u32, ruta: String) {
    let Some(Some((h, r, px, el))) = con(|a| {
        let e = a.cfg.parcela(id)?.estilo(&a.cfg.estilo).into_owned();
        let p = a.panel(id)?;
        let i = p.elementos.iter().position(|e| e.ruta == ruta)?;
        let c = p.cuadricula(&e).celda(i, p.desplazado);
        let alto = esc(30, p.escala);
        let r = Rect::new(p.marco.x + c.x, p.marco.y + c.aba() - alto, c.w.max(esc(200, p.escala)), alto);
        Some((a.hwnd, r, esc(14, p.escala), p.elementos[i].clone()))
    }) else {
        return;
    };
    let ext = el.archivo.strip_prefix(&el.nombre).unwrap_or_default().to_string();
    editor::abrir(r, &el.nombre, px, move |n| {
        let n = format!("{}{ext}", n.trim());
        if n == ext || n == el.archivo {
            return;
        }
        let destino = std::path::Path::new(&ruta).with_file_name(&n).to_string_lossy().into_owned();
        if archivos::operar(h, &[ruta], archivos::Operacion::Renombrar(&destino)) {
            con(|a| {
                let nueva = format!("{}{n}", el.clave.strip_suffix(&el.archivo).unwrap_or_default());
                a.cfg.renombrar(&el.clave, &nueva);
                a.guardar_pronto();
                a.refrescar_pronto();
            });
        }
    });
}

fn renombrar_parcela(id: u32) {
    let Some(Some((r, px, nombre))) = con(|a| {
        let p = a.panel(id)?;
        let alto = esc(30, p.escala);
        Some((Rect::new(p.marco.x, p.marco.y, p.marco.w, alto), esc(14, p.escala), a.cfg.parcela(id)?.nombre.clone()))
    }) else {
        return;
    };
    editor::abrir(r, &nombre, px, move |n| {
        editar(|c| {
            if let Some(p) = c.parcela_mut(id) {
                p.nombre = n.trim().to_string();
            }
        });
    });
}

pub fn editar(f: impl FnOnce(&mut Config)) {
    con(|a| {
        let antes = a.cfg.clone();
        f(&mut a.cfg);
        a.cambio(antes);
    });
    ajustes::repintar();
}

pub fn alinear_todo() {
    con(|a| a.alinear_todo());
    ajustes::repintar();
}

pub fn dibujar_nueva() {
    trazar::empezar(|r| {
        let id = con(|a| {
            let m = a.monitores.iter().find(|m| m.area.contiene(r.x + r.w / 2, r.y + r.h / 2)).unwrap_or(&a.monitores[0]);
            let r = a.sitio_libre(m, r.w, r.h, Some((r.x, r.y)));
            a.nueva_parcela(r, Parcela { nombre: t("Nuevo contenedor").into(), ..Default::default() })
        });
        if let Some(id) = id {
            ajustes::seleccionar(id);
            renombrar_parcela(id);
        }
    });
}

pub fn carpeta_viva() {
    let Some(h) = con(|a| a.hwnd) else { return };
    if let Some(ruta) = archivos::elegir_carpeta(h) {
        let nombre = std::path::Path::new(&ruta).file_name().map_or(ruta.clone(), |n| n.to_string_lossy().into_owned());
        let id = con(|a| {
            let r = a.hueco();
            a.nueva_parcela(r, Parcela { nombre, tipo: TipoParcela::Carpeta, carpeta: ruta, orden: Orden::Nombre, ..Default::default() })
        });
        id.into_iter().for_each(ajustes::seleccionar);
    }
}

pub fn clave_de_correo(clave: &str) {
    con(|a| {
        let cuenta = &a.cfg.general.correo.cuenta;
        let clave: String = clave.chars().filter(|c| !c.is_whitespace()).collect();
        if clave.is_empty() {
            correo::borrar_clave(cuenta);
        } else {
            correo::guardar_clave(cuenta, &clave);
        }
        a.clave_de_correo += 1;
        a.correo_al_dia();
    });
}

fn desfase() -> i64 {
    use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
    let s = |t: SYSTEMTIME| crate::fechas::dias_desde_1970(t.wYear as i32, t.wMonth as i32, t.wDay as i32) as i64 * 86400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60;
    let d = unsafe { s(GetLocalTime()) - s(GetSystemTime()) };
    (d + 450).div_euclid(900) * 900
}

pub fn probar_emergente() {
    con(|a| {
        let e = &a.cfg.emergente;
        if e.musica || e.volumen || !e.avisos.algo() {
            a.emergente_prueba();
        }
        a.avisos_prueba();
    });
}

pub fn colocar_emergentes() {
    let datos = con(|a| {
        a.cerrar_emergentes();
        a.avisos_cerrar_todos();
        a.monitores = monitores();
        (a.cfg.clone(), a.monitores.clone())
    });
    if let Some((cfg, pantallas)) = datos {
        colocar::empezar(cfg, pantallas);
    }
}

pub fn nuevo_widget(clase: Clase) {
    con(|a| a.nuevo_widget(clase)).into_iter().for_each(ajustes::seleccionar);
}

fn pagina_de_correo(hilo: u64) -> Option<String> {
    con(|a| {
        let puesto = matches!(a.datos.estado_correo, EstadoCorreo::Bien | EstadoCorreo::Leyendo | EstadoCorreo::Fallo(crate::correo::Fallo::Red));
        puesto.then(|| crate::correo::pagina(&a.cfg.general.correo.cuenta, hilo)).flatten()
    })
    .flatten()
}

pub fn pulsar(id: u32, b: Boton) {
    if let Boton::Buzon | Boton::Mensaje(_) = b {
        let hilo = match b {
            Boton::Mensaje(i) => con(|a| a.datos.correo.mensajes.get(i as usize).map(|m| m.hilo)).flatten(),
            _ => Some(0),
        };
        match (hilo.and_then(pagina_de_correo), b) {
            (Some(p), _) => archivos::abrir_web(&p),
            (_, Boton::Buzon) => ajustes::abrir(Some(id)),
            _ => {}
        }
        return;
    }
    con(|a| {
        if let Boton::Musica(p) = b {
            let Some(f) = a.cfg.parcela(id).and_then(|p| p.widget.as_ref()).map(|w| w.fuente) else { return };
            return a.musica_pulsar(f, p);
        }
        if b == Boton::Silencio {
            return a.volumen_silencio();
        }
        let Some(i) = a.paneles.iter().position(|p| p.id == id) else { return };
        let mes = &mut a.paneles[i].mes;
        *mes = match b {
            Boton::MesAntes => *mes - 1,
            Boton::MesDespues => *mes + 1,
            Boton::MesHoy => 0,
            _ => return,
        };
        a.pintar(i);
    });
}

pub fn elegir_musica() {
    let Some(h) = con(|a| a.hwnd) else { return };
    if let Some(r) = archivos::elegir_carpeta(h) {
        editar(|c| c.general.musica_carpeta = r);
    }
}

fn ordenar(o: Orden_) {
    match o {
        Orden_::Personalizar(id) => ajustes::abrir(id),
        Orden_::Dibujar => dibujar_nueva(),
        Orden_::CarpetaViva => carpeta_viva(),
        Orden_::Widget(c) => nuevo_widget(c),
        Orden_::Ajustar(id, w) => editar(|c| c.parcela_mut(id).into_iter().for_each(|p| p.widget = Some(w.clone()))),
        Orden_::CarpetaMusica => elegir_musica(),
        Orden_::Aleatorio => editar(|c| c.general.musica_aleatoria = !c.general.musica_aleatoria),
        Orden_::Cancion(r) => {
            con(|a| a.local.iter().for_each(|l| l.elegir(r.clone())));
        }
        Orden_::Ocultar => {
            con(|a| a.alternar_ocultas());
        }
        Orden_::Frente => alternar_frente(),
        Orden_::Escena(e) => editar(|c| c.general.escena = e),
        Orden_::Fondo => editar(|c| c.fondo.activo = !c.fondo.activo),
        Orden_::Privado => editar(|c| c.privado.activo = !c.privado.activo),
        Orden_::Privada(id) => editar(|c| c.parcela_mut(id).into_iter().for_each(|p| p.privada = !p.privada)),
        Orden_::Buscar(id) => buscar::abrir(id),
        Orden_::Alinear => alinear_todo(),
        Orden_::Bloquear => editar(|c| c.general.bloquear = !c.general.bloquear),
        Orden_::Renombrar(id) => renombrar_parcela(id),
        Orden_::Mover(id) => llevar::empezar(id),
        Orden_::Plegar(id) => editar(|c| c.parcela_mut(id).into_iter().for_each(|p| p.plegada = !p.plegada)),
        Orden_::Ordenar(id, o) => editar(|c| c.parcela_mut(id).into_iter().for_each(|p| p.orden = o)),
        Orden_::Vista(id, v) => editar(|c| {
            let general = c.estilo.clone();
            if let Some(p) = c.parcela_mut(id) {
                let e = p.estilo.get_or_insert(general);
                e.vista = v;
                e.icono_de_windows = v == Vista::Cuadricula;
                e.icono = e.icono.min(24);
            }
        }),
        Orden_::Juntar(id, otra) => editar(|c| c.juntar(id, otra)),
        Orden_::Separar(id) => {
            con(|a| a.separar_pestana(id));
        }
        Orden_::Eliminar(id) => eliminar(id),
        Orden_::AbrirCarpeta(r) => archivos::abrir(&r),
        Orden_::Salir => unsafe {
            PostQuitMessage(0);
        },
    }
}

pub fn eliminar(id: u32) {
    let (nombre, widget) = con(|a| a.cfg.parcela(id).map(|p| (p.nombre.clone(), p.widget.is_some()))).flatten().unwrap_or_default();
    if widget || preguntar("Eliminar contenedor", &tf("¿Eliminar «{}»?\n\nTus archivos no se tocan: pasarán a otro contenedor.", &[&nombre])) {
        editar(|c| c.parcelas.retain(|p| p.id != id));
    }
}

/// Asking Explorer pumps messages, so the state must not be held.
pub fn medir_iconos() {
    let Some(px) = escritorio::tamano_icono() else { return };
    con(|a| {
        if a.icono_windows != px {
            a.icono_windows = px;
            let antes = a.cfg.clone();
            a.cfg.seguir_iconos(px);
            if a.cfg != antes {
                a.reconstruir();
                a.guardar_pronto();
            }
        }
    });
}

fn alternar_frente() {
    con(|a| {
        if a.ocultas {
            a.alternar_ocultas();
        }
        let n = if a.altura == Altura::Fondo { Altura::Frente } else { Altura::Fondo };
        a.poner_altura(n);
    });
}

unsafe extern "system" fn al_cambiar_ventana(_: HWINEVENTHOOK, evento: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    if evento == EVENT_OBJECT_REORDER {
        if h == GetDesktopWindow() {
            con(|a| a.temporizador(T_ORDEN, 15));
        }
        return;
    }
    con(|a| {
        a.tecla_colada(h);
        a.revisar_altura();
        a.ventanas_al_dia();
        a.vestir_foco();
        a.escuchar_clics();
        if lazo::pulsado() {
            a.lazo_empezar();
        }
        a.temporizador(T_ORDEN, 40);
        a.temporizador(T_ORDEN2, 350);
        a.temporizador(T_ORDEN3, 1500);
    });
}

unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        M_BANDEJA => match lp.0 as u32 {
            WM_RBUTTONUP => menu_de_bandeja(),
            WM_LBUTTONUP => ajustes::abrir(None),
            _ => {}
        },
        M_ABRIR => ajustes::abrir(None),
        M_ACTUALIZAR => actualizar::noticias(),
        M_EN_INICIO => {
            con(|a| a.letrero_sobre(HWND(wp.0 as *mut _), Some(t("Inicio"))));
        }
        M_BLOQUEO => {
            con(|a| a.fondos.bloqueo.llega(a.hwnd));
            ajustes::repintar();
        }
        M_COMENTARIO => ajustes::comentario_enviado(wp.0 == 1),
        M_BUSQUEDA => {
            con(|a| a.busqueda_lista());
        }
        M_ICONOS => {
            con(|a| {
                if !std::mem::replace(&mut a.iconos.avisado, true) {
                    SetTimer(Some(h), T_ICONOS, 30, None);
                }
            });
        }
        M_MUESTRA => {
            con(|a| {
                let nuevas = a.sistema.as_ref().map(|s| s.recibir()).unwrap_or_default();
                nuevas.into_iter().for_each(|m| a.datos.historial.anadir(m));
                a.pintar_widgets(&[Clase::Monitor, Clase::Diagnostico], false);
                a.barra_datos(if a.barra_usa(Pieza::Equipo) { Pieza::Equipo } else { Pieza::Red });
            });
        }
        M_CANCION => {
            con(|a| {
                if let Some(c) = a.musica.as_ref().and_then(|m| m.cancion()) {
                    let sonaba = a.datos.cancion.as_ref().is_some_and(|c| c.sonando);
                    if !sonaba && c.as_ref().is_some_and(|c| c.sonando) {
                        a.datos.ultima_local = false;
                    }
                    a.datos.cancion = c;
                    a.emergente_cancion(false);
                    a.pintar_widgets(&[Clase::Musica], false);
                    a.barra_datos(Pieza::Musica);
                }
            });
        }
        M_FONDO => {
            if con(|a| a.fondos.terminado(wp.0, lp.0 as i32, a.hwnd, M_FONDO)) == Some(true) {
                ajustes::repintar();
            }
            con(|a| a.ritmo());
        }
        M_LOCAL => {
            con(|a| {
                if let Some(c) = a.local.as_ref().and_then(|l| l.cancion()) {
                    let sonaba = a.datos.local.as_ref().is_some_and(|c| c.sonando);
                    if !sonaba && c.as_ref().is_some_and(|c| c.sonando) {
                        a.datos.ultima_local = true;
                    }
                    a.datos.local = c;
                    a.emergente_cancion(true);
                    a.musica.iter().for_each(|m| m.pista(a.datos.local.as_ref()));
                    a.pintar_widgets(&[Clase::Musica], false);
                    a.barra_datos(Pieza::Musica);
                }
            });
        }
        M_CORREO => {
            con(|a| {
                let Some(r) = a.correo.as_ref().and_then(|c| c.novedad()) else { return };
                a.datos.estado_correo = match r {
                    Ok(b) => {
                        a.datos.correo = b;
                        EstadoCorreo::Bien
                    }
                    Err(f) => EstadoCorreo::Fallo(f),
                };
                a.datos.desfase = desfase();
                a.pintar_widgets(&[Clase::Correo], false);
                a.barra_datos(Pieza::Correo);
            });
        }
        M_PILAS => {
            con(|a| {
                let Some(v) = a.pilas.as_ref().and_then(|p| p.novedad()) else { return };
                a.datos.pilas = Some(v);
                a.pintar_widgets(&[Clase::Baterias], false);
                a.barra_datos(Pieza::Pilas);
            });
        }
        M_PROGRAMAS => {
            con(|a| a.inicio_programas());
        }
        M_MENU => inicio::alternar(),
        M_DENTRO => {
            con(|a| a.dentro_fallo());
            ajustes::repintar();
        }
        M_BARRA => {
            con(|a| a.barra_medida());
        }
        M_AVISOS => {
            let _ = PeekMessageW(&mut MSG::default(), Some(h), M_AVISOS, M_AVISOS, PM_REMOVE);
            con(|a| {
                a.tareas_situar();
                flotante::repintar(a);
            });
        }
        M_SIN_GUARDA => drop(con(|a| a.otra_guarda())),
        M_VOLUMEN_BARRA => {
            con(|a| a.tareas_volumen(wp, lp));
        }
        M_AVISO => {
            con(|a| a.avisos_llegan(wp.0, lp.0));
        }
        WM_DEVICECHANGE => {
            con(|a| a.avisos_aparato(wp, lp));
            return LRESULT(1);
        }
        M_VOLUMEN => {
            con(|a| a.emergente_volumen(wp, lp));
        }
        M_SONIDO => {
            con(|a| {
                if let Some(m) = &a.musica {
                    let sonaba = std::mem::replace(&mut a.datos.cuadro, m.cuadro()).nivel > 0.;
                    a.pintar_widgets(&[Clase::Musica], sonaba == (a.datos.cuadro.nivel > 0.));
                }
            });
        }
        WM_TIMECHANGE | WM_POWERBROADCAST => {
            SetTimer(Some(h), T_RITMO, 50, None);
            if m == WM_POWERBROADCAST {
                con(|a| a.avisos_energia(wp, lp));
            }
            return LRESULT(1);
        }
        M_PAPELERA => {
            con(|a| {
                a.papelera += 1;
                a.refrescar_pronto();
            });
        }
        WM_HOTKEY => match wp.0 {
            1 => {
                con(|a| a.alternar_ocultas());
            }
            2 => alternar_frente(),
            3 => editar(|c| c.escena_siguiente()),
            4 | 6 => {
                tecla::paso(format!("atajo {}", wp.0));
                inicio::con_el_teclado()
            }
            5 => editar(|c| c.privado.activo = !c.privado.activo),
            _ => {}
        },
        WM_INPUT => {
            con(|a| a.clic_global(lp));
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_TIMER if wp.0 == animar::T_ANIMAR => drop(animar::paso()),
        WM_TIMER if wp.0 == movimiento::T_MOVER => movimiento::paso(),
        WM_TIMER if wp.0 == estela::T_ESTELA => estela::paso(),
        WM_TIMER => {
            let _ = KillTimer(Some(h), wp.0);
            if wp.0 == T_REFRESCAR {
                renovar::comprobar();
            }
            let hecho = con(|a| match wp.0 {
                x if a.avisos_reloj(x) => {}
                T_GUARDAR => a.guardar(),
                T_REFRESCAR => a.refrescar(),
                T_ORDEN | T_ORDEN2 | T_ORDEN3 => {
                    a.revisar_altura();
                    a.tareas_al_dia();
                    a.barra_situar();
                    a.dock_al_dia();
                    if wp.0 != T_ORDEN {
                        a.ventanas_al_dia();
                    }
                    if a.recien_subidas {
                        a.recien_subidas = wp.0 == T_ORDEN;
                        for i in 0..a.paneles.len() {
                            if a.paneles[i].visible {
                                a.pintar(i);
                            }
                        }
                    }
                }
                T_PANTALLAS => {
                    a.realce_al_dia();
                    a.poner_modo();
                    ajustes::cambiar_modo(a);
                    a.monitores = monitores();
                    a.texto.vaciar();
                    a.reconstruir();
                    a.ordenar();
                    a.cursores_al_dia(true);
                    a.tareas_al_dia();
                    a.dock_al_dia();
                }
                T_EFECTO => a.efectos_cuadro(),
                T_LAZO => a.lazo_seguir(),
                T_BORDE => a.ventanas_color(),
                T_CURSORES => a.cursores_al_dia(false),
                T_OCULTAR => {
                    a.iconos_de_windows();
                    if !a.tareas.puesta() {
                        a.tareas_al_dia();
                    }
                }
                T_FONDO => a.ordenar(),
                T_RITMO => a.ritmo(),
                T_ACTUALIZAR => a.actualizar_buscar(false),
                T_CONFIRMAR => {
                    renovar::confirmar();
                    if a.cfg.inicio.activo && a.cfg.inicio.opciones {
                        opciones::al_dia();
                    }
                }
                T_LETRERO => a.letrero_tic(),
                T_INICIO => a.inicio_preparar(),
                T_ICONOS => a.iconos_llegan(),
                T_MODULO => {
                    a.actualizar_modulo();
                    a.iconos_de_windows();
                    a.fondos.aplicar(&a.cfg.fondo, a.hwnd, M_FONDO);
                }
                _ => {}
            });
            if [T_REFRESCAR, T_ICONOS, T_PANTALLAS].contains(&wp.0) {
                ajustes::repintar();
            }
            if wp.0 == T_ORDEN2 {
                let ahora = escritorio::es_escritorio(GetForegroundWindow());
                if con(|a| std::mem::replace(&mut a.estaba_en_escritorio, ahora) || ahora) == Some(true) {
                    medir_iconos();
                }
            }
            if hecho.is_none() {
                SetTimer(Some(h), wp.0, 100, None);
            }
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            SetTimer(Some(h), T_PANTALLAS, 400, None);
        }
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR => {
            if let Some(r) = archivos::mensaje_de_menu(m, wp, lp) {
                return r;
            }
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_CTLCOLOREDIT => return editor::colores(windows::Win32::Graphics::Gdi::HDC(wp.0 as *mut _)),
        WM_ENDSESSION => {
            con(|a| {
                vida::apuntar("al cerrar la sesión de Windows");
                a.tecla = None;
                a.guardar();
                tareas::devolver(&a.dir, None);
            });
        }
        WM_CLOSE => PostQuitMessage(0),
        _ if m != 0 && m == EXPLORADOR_NUEVO.load(Ordering::Relaxed) => {
            con(|a| {
                let _ = Shell_NotifyIconW(NIM_ADD, &a.icono_bandeja());
                a.ordenar();
                a.temporizador(T_OCULTAR, 1500);
                a.temporizador(T_ORDEN2, 1600);
            });
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn sin_nada(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, wp, lp)
}

unsafe fn registrar_clase(nombre: PCWSTR, p: WNDPROC, estilo: WNDCLASS_STYLES) {
    let c = WNDCLASSW {
        style: estilo,
        lpfnWndProc: p,
        hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
        hIcon: icono_app(),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        lpszClassName: nombre,
        ..Default::default()
    };
    RegisterClassW(&c);
}

fn preparar_avisos_de_fallo(dir: PathBuf) {
    std::panic::set_hook(Box::new(move |i| {
        escritorio::mostrar_iconos(true);
        cursores::quitar(&dir);
        sonidos::quitar(&dir);
        ventanas::devolver();
        efectos::devolver();
        tareas::devolver(&dir, None);
        let _ = std::fs::remove_file(dir.join("iconos-ocultos"));
        vida::apuntar("error de Rust");
        let ruta = dir.join("error.log");
        let _ = std::fs::write(&ruta, format!("Desktyle {} · {}\n{i}\n", env!("CARGO_PKG_VERSION"), fecha(true)));
        aviso("Desktyle se ha cerrado", &tf("Ha ocurrido un error. Los iconos de Windows vuelven a verse.\n\nDetalles en:\n{}", &[&ruta.display()]));
    }));
}

pub fn ejecutar() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let tiene = |a: &str| args.iter().any(|x| x == a);
    if !tiene("--vigilar") && mudanza::pasar(&args) {
        return;
    }
    if tiene("--vigilar") {
        return renovar::vigilar();
    }
    if args.is_empty() && instalar::soy_instalador() {
        return instalar::ventana(false);
    }
    if tiene("--desinstalar") {
        return instalar::ventana(true);
    }
    let instalada = args.iter().skip_while(|x| *x != "--instalada").nth(1).cloned();
    let devuelta = args.iter().skip_while(|x| *x != "--devuelta").nth(1).cloned();
    let dir = archivos::datos();
    if let Some(pid) = args.iter().skip_while(|x| *x != "--cuidar-barra").nth(1).and_then(|p| p.parse().ok()) {
        return tareas::cuidar(&dir, pid);
    }
    if let Some(pid) = args.iter().skip_while(|x| *x != "--soltar-guarda").nth(1).and_then(|p| p.parse().ok()) {
        std::process::exit(tareas::soltar_guarda(pid));
    }
    if let Some(pid) = args.iter().skip_while(|x| *x != "--cuidar-avisos").nth(1).and_then(|p| p.parse().ok()) {
        return avisos::cuidar(pid);
    }
    if tiene("--restaurar-iconos") {
        return instalar::restaurar(&dir);
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let otra = FindWindowW(CLASE, PCWSTR::null()).ok().filter(|h| tiene("--salir") || !renovar::relevar(*h, tiene("--renovada") || tiene("--devuelta")));
        if let Some(otra) = otra {
            if tiene("--inicio") {
                return;
            }
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let _ = PostMessageW(Some(otra), if tiene("--salir") { WM_CLOSE } else { M_ABRIR }, WPARAM(0), LPARAM(0));
            return;
        }
        if tiene("--salir") {
            return;
        }
        if tiene("--inicio") {
            arranque::esperar_a_windows();
        }
        mudanza::traer(&dir);
        let _ = std::fs::create_dir_all(&dir);
        preparar_avisos_de_fallo(dir.clone());
        vida::empezar(&dir);
        let _ = OleInitialize(None);
        registrar_clase(CLASE, Some(proceso), Default::default());
        registrar_clase(panel::CLASE, Some(panel::proceso), CS_DBLCLKS);
        registrar_clase(avisos::CLASE, Some(avisos::proceso), Default::default());
        registrar_clase(emergente::CLASE, Some(emergente::proceso), Default::default());
        registrar_clase(actualizar::CLASE, Some(actualizar::proceso), Default::default());
        registrar_clase(colocar::CLASE, Some(colocar::proceso), Default::default());
        registrar_clase(barra::CLASE, Some(barra::proceso), Default::default());
        registrar_clase(tareas::CLASE, Some(tareas::proceso), CS_DBLCLKS);
        registrar_clase(letrero::CLASE, Some(sin_nada), Default::default());
        registrar_clase(miniaturas::CLASE, Some(miniaturas::proceso), Default::default());
        registrar_clase(flotante::CLASE, Some(flotante::proceso), CS_DBLCLKS);
        registrar_clase(boton::CLASE, Some(boton::proceso), Default::default());
        registrar_clase(efectos::CLASE, Some(efectos::proceso), Default::default());
        registrar_clase(dock::CLASE, Some(dock::proceso), Default::default());
        registrar_clase(inicio::CLASE, Some(inicio::proceso), Default::default());
        registrar_clase(ventanas::CLASE, Some(ventanas::proceso), Default::default());
        registrar_clase(trazar::CLASE, Some(trazar::proceso), Default::default());
        registrar_clase(llevar::CLASE, Some(llevar::proceso), Default::default());
        registrar_clase(ajustes::CLASE, Some(ajustes::proceso), CS_DBLCLKS);
        // Hidden top-level window: message-only windows don't get system broadcasts.
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASE, w!("Desktyle"), WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { return };
        EXPLORADOR_NUEVO.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);

        let mut app = App {
            hwnd,
            cfg: Config::default(),
            paneles: vec![],
            items: vec![],
            texto: Texto::nuevo(),
            iconos: Iconos::nuevo(hwnd, M_ICONOS),
            monitores: monitores(),
            escritorio: archivos::escritorio(),
            publico: archivos::escritorio_publico(),
            dir,
            ajustes: None,
            informe: Default::default(),
            apuntes: vec![],
            recien_subidas: false,
            ocultas: false,
            altura: Altura::Fondo,
            atajos_ok: [true; 5],
            familias: vec![],
            datos: Datos::default(),
            musica: None,
            local: None,
            sistema: None,
            fondos: Default::default(),
            emergente: Default::default(),
            avisos: Default::default(),
            icono: None,
            actualizar: Default::default(),
            barra: Default::default(),
            boton: None,
            tareas: Default::default(),
            sin_barra: Default::default(),
            flotante: None,
            miniaturas: None,
            tecla: None,
            dentro: None,
            inicio: Default::default(),
            dock: Default::default(),
            efectos: Default::default(),
            cursores: None,
            ventanas: Default::default(),
            lazo: None,
            busqueda: None,
            correo: None,
            pilas: None,
            clave_de_correo: 0,
            vigilantes: vec![],
            historial: vec![],
            realce: None,
            comentario: Default::default(),
            letrero: Default::default(),
            ultimo_cambio: Instant::now(),
            texto_guardado: String::new(),
            refresco_pendiente: false,
            papelera: 0,
            ultimo_clic: (0, 0, 0),
            icono_windows: escritorio::tamano_icono().unwrap_or(48),
            estaba_en_escritorio: false,
        };
        let _ = Shell_NotifyIconW(NIM_ADD, &app.icono_bandeja());
        idioma::poner(!windows_en_espanol());
        app.releer();
        app.datos.ahora = ahora().0;
        let primera = cargar(&mut app);
        if let Some(si) = &instalada {
            app.cfg.general.iniciar_con_windows = si == "si";
            if si != "si" {
                arranque::al_dia(false);
            }
        }
        instalar::al_dia();
        app.poner_idioma(true);
        app.mirar_realce();
        app.poner_modo();
        app.cfg.seguir_iconos(app.icono_windows);
        app.registrar_atajos();
        app.iconos.arreglar(&app.cfg.iconos);
        app.sonidos_al_dia();
        if app.cfg.general.iniciar_con_windows {
            arranque::al_dia(true);
        } else {
            arranque::apagado();
        }
        tareas::devolver(&app.dir, None);
        app.tareas_al_dia();
        app.reconstruir();
        app.icono_al_dia();
        app.cursores_al_dia(true);
        app.ventanas_al_dia();
        app.dock_al_dia();
        app.efectos_al_dia();
        app.escuchar_clics();
        if tiene("--renovada") {
            app.temporizador(T_MODULO, 25_000);
        } else {
            app.fondos.aplicar(&app.cfg.fondo, hwnd, M_FONDO);
        }
        if let Some(v) = devuelta {
            app.cfg.actualizar.fallida = v;
        }
        app.actualizar_al_dia(true);
        app.temporizador(T_CONFIRMAR, 15_000);
        app.guardar();
        APP.with(|a| *a.borrow_mut() = Some(app));

        let gancho = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(al_cambiar_ventana), 0, 0, WINEVENT_OUTOFCONTEXT);
        let gancho_orden = SetWinEventHook(EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER, None, Some(al_cambiar_ventana), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        let aviso_papelera = vigilar_papelera(hwnd);
        if tiene("--renovada") {
            con(|a| a.globo("Desktyle se ha actualizado", &tf("Ya tienes la versión {}.", &[&crate::actualizar::para_ver(env!("CARGO_PKG_VERSION"))])));
        }
        if instalada.is_some() && !primera {
            con(|a| a.globo("Desktyle está instalado", &tf("Ya tienes la versión {}.", &[&crate::actualizar::para_ver(env!("CARGO_PKG_VERSION"))])));
        }
        if tiene("--devuelta") {
            con(|a| a.globo("No se ha podido actualizar", &tf("La versión nueva no ha arrancado bien. Sigues con la {}.", &[&crate::actualizar::para_ver(env!("CARGO_PKG_VERSION"))])));
        }
        renovar::comprobar();
        if primera {
            ajustes::abrir(None);
        }

        bucle();

        if aviso_papelera != 0 {
            let _ = SHChangeNotifyDeregister(aviso_papelera);
        }
        let _ = windows::Win32::UI::Accessibility::UnhookWinEvent(gancho);
        let _ = windows::Win32::UI::Accessibility::UnhookWinEvent(gancho_orden);
        con(|a| a.cerrar());
    }
}

fn cargar(app: &mut App) -> bool {
    if let Ok(t) = std::fs::read_to_string(app.archivo()) {
        match Config::leer(&t) {
            Ok(c) => {
                app.texto_guardado = t;
                app.cfg = c;
                return false;
            }
            Err(e) => {
                let _ = std::fs::rename(app.archivo(), app.dir.join(format!("parcela con error {}.toml", fecha(true))));
                for n in app.copias() {
                    let copia = std::fs::read_to_string(app.dir_copias().join(format!("{n}.toml"))).ok();
                    if let Some(c) = copia.and_then(|t| Config::leer(&t).ok()) {
                        app.cfg = c;
                        app.globo("La configuración tenía un error", &tf("He recuperado la copia «{}». {}", &[&n, &e]));
                        return false;
                    }
                }
            }
        }
    }
    let m = &app.monitores[0];
    let area = ((m.area.w as f32 / m.escala) as i32, (m.area.h as f32 / m.escala) as i32);
    app.cfg = Config { parcelas: reglas::iniciales(&app.items, area), ..Config::recien_instalado() };
    for p in &mut app.cfg.parcelas {
        p.monitor = m.nombre.clone();
    }
    true
}

unsafe fn vigilar_papelera(hwnd: HWND) -> u32 {
    let mut pidl = std::ptr::null_mut();
    if SHParseDisplayName(&ancho(archivos::PAPELERA), None, &mut pidl, 0, None).is_err() {
        return 0;
    }
    let e = SHChangeNotifyEntry { pidl, fRecursive: false.into() };
    let n = SHChangeNotifyRegister(hwnd, SHCNRF_ShellLevel, SHCNE_ALLEVENTS.0 as i32, M_PAPELERA, 1, &e);
    windows::Win32::System::Com::CoTaskMemFree(Some(pidl as *const _));
    n
}

unsafe fn bucle() {
    loop {
        let avisos: Vec<HANDLE> = con(|a| a.vigilantes.iter().map(|v| v.aviso).collect()).unwrap_or_default();
        let r = MsgWaitForMultipleObjectsEx((!avisos.is_empty()).then_some(&avisos[..]), u32::MAX, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        let n = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
        if n < avisos.len() {
            con(|a| {
                if FindNextChangeNotification(avisos[n]).is_err() || !a.vigilantes.get(n).is_some_and(|v| v.ruta.exists()) {
                    a.vigilantes.retain(|v| v.aviso != avisos[n]);
                }
                a.refrescar_pronto();
            });
        }
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_QUIT {
                return;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
