//! Music: what plays (media controls) and how it sounds (audio output). Each on its own thread, asleep when unused.

use crate::lienzo::Imagen;
use crate::idioma::t;
use crate::reproductores::Procesos;
use crate::sonido::{Analizador, Cuadro};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pulsacion {
    Anterior,
    Alternar,
    Siguiente,
}

impl Pulsacion {
    pub fn nombre(self) -> &'static str {
        match self {
            Pulsacion::Anterior => t("Anterior"),
            Pulsacion::Alternar => t("Reproducir o pausar"),
            Pulsacion::Siguiente => t("Siguiente"),
        }
    }
}

#[derive(Clone, Default)]
pub struct Cancion {
    pub titulo: String,
    pub artista: String,
    pub sonando: bool,
    pub posicion: f32,
    pub duracion: f32,
    pub leida: Option<Instant>,
    pub portada: Option<Arc<Imagen>>,
    pub ruta: String,
}

impl Cancion {
    pub fn avance(&self) -> Option<f32> {
        let extra = self.leida.filter(|_| self.sonando).map_or(0., |t| t.elapsed().as_secs_f32());
        (self.duracion > 1.).then(|| ((self.posicion + extra) / self.duracion).clamp(0., 1.))
    }
}

enum Orden {
    Activo(bool),
    Pulsar(Pulsacion),
    Ir(f32),
}

#[derive(Default)]
struct Compartido {
    cuadro: Mutex<Cuadro>,
    fluida: AtomicBool,
    detalle: AtomicBool,
    /// Capture was denied. Not retried, since each attempt may show another warning.
    denegada: AtomicBool,
    pista: Mutex<Option<(String, f32, Instant)>>,
    sonando: AtomicBool,
    ambito: Mutex<Ambito>,
    vistos: Mutex<String>,
    informe: Mutex<String>,
    pendiente: AtomicBool,
}

/// Capture stays open for a while after pausing, but not forever: it keeps the computer awake.
const ABIERTA: Duration = Duration::from_secs(600);

pub struct Musica {
    activa: (bool, bool),
    canciones: Receiver<Option<Cancion>>,
    al_reproductor: Sender<Orden>,
    al_sonido: Sender<bool>,
    comun: Arc<Compartido>,
}

fn avisar(ventana: isize, mensaje: u32) {
    unsafe {
        let _ = PostMessageW(Some(HWND(ventana as *mut _)), mensaje, WPARAM(0), LPARAM(0));
    }
}

impl Musica {
    pub fn nueva(ventana: HWND, m_cancion: u32, m_sonido: u32) -> Musica {
        let v = ventana.0 as isize;
        let (al_reproductor, ordenes) = channel();
        let (tx, canciones) = channel();
        let comun = Arc::new(Compartido::default());
        let c = comun.clone();
        std::thread::spawn(move || reproductor(ordenes, &c, |c| tx.send(c).is_ok().then(|| avisar(v, m_cancion)).is_some()));
        let (al_sonido, ordenes) = channel();
        let c = comun.clone();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mut captura = None;
            loop {
                let orden = if captura.is_some() { ordenes.recv_timeout(ABIERTA) } else { ordenes.recv().map_err(|_| RecvTimeoutError::Disconnected) };
                match orden {
                    Ok(true) if !escuchar(&ordenes, &c, &mut captura, || avisar(v, m_sonido)) => return,
                    Ok(_) => {}
                    Err(RecvTimeoutError::Timeout) => captura = None,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                if !c.detalle.load(Ordering::Relaxed) {
                    captura = None;
                }
            }
        });
        Musica { activa: (false, false), canciones, al_reproductor, al_sonido, comun }
    }

    pub fn activar(&mut self, leer: bool, medir: bool, fluida: bool, detalle: bool) {
        self.comun.fluida.store(fluida, Ordering::Relaxed);
        let antes = std::mem::replace(&mut self.activa, (leer, medir));
        if antes.0 != leer {
            let _ = self.al_reproductor.send(Orden::Activo(leer));
        }
        let soltar = self.comun.detalle.swap(detalle, Ordering::Relaxed) && !detalle && !medir;
        if antes.1 != medir || soltar {
            let _ = self.al_sonido.send(medir);
        }
    }

    pub fn sonando(&self, si: bool) {
        self.comun.sonando.store(si, Ordering::Relaxed);
    }

    pub fn pista(&self, c: Option<&Cancion>) {
        if let Ok(mut p) = self.comun.pista.lock() {
            *p = c.filter(|c| c.sonando).and_then(|c| Some((c.ruta.clone(), c.posicion, c.leida?)));
        }
    }

    pub fn denegada(&self) -> bool {
        self.comun.denegada.load(Ordering::Relaxed)
    }

    pub fn informe(&self) -> String {
        let v = |m: &Mutex<String>| m.lock().map(|t| t.clone()).unwrap_or_default();
        format!("Reproductores: {}\r\n{}", v(&self.comun.vistos), v(&self.comun.informe))
    }

    pub fn pulsar(&self, p: Pulsacion) {
        let _ = self.al_reproductor.send(Orden::Pulsar(p));
    }

    /// Jumps to a part of the song, from 0 to 1.
    pub fn ir(&self, a: f32) {
        let _ = self.al_reproductor.send(Orden::Ir(a));
    }

    pub fn cancion(&self) -> Option<Option<Cancion>> {
        self.canciones.try_iter().last()
    }

    pub fn cuadro(&self) -> Cuadro {
        self.comun.pendiente.store(false, Ordering::Release);
        self.comun.cuadro.lock().map(|c| c.clone()).unwrap_or_default()
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Ambito {
    Todo,
    #[default]
    Nada,
    Solo(Procesos),
}

impl Compartido {
    fn ambito(&self, de_carpeta: bool) -> Ambito {
        if de_carpeta {
            return Ambito::Todo;
        }
        self.ambito.lock().map_or(Ambito::Todo, |a| *a)
    }
}

#[derive(Default)]
struct Archivo {
    ruta: String,
    lector: Option<super::local::Decodificador>,
    analizador: Option<Analizador>,
}

impl Archivo {
    fn leer(&mut self, pista: Option<(String, f32, Instant)>) -> bool {
        let Some((ruta, posicion, cuando)) = pista else {
            *self = Self::default();
            return false;
        };
        if self.ruta != ruta {
            self.lector = super::local::Decodificador::abrir(&ruta).ok();
            self.analizador = self.lector.as_ref().map(|l| Analizador::nuevo(l.hz));
            self.ruta = ruta;
        }
        let (Some(l), Some(a)) = (&mut self.lector, &mut self.analizador) else { return false };
        match l.hasta(posicion as f64 + cuando.elapsed().as_secs_f64()) {
            Ok(v) => a.anadir(v),
            Err(_) => self.lector = None,
        }
        self.lector.is_some()
    }
}

fn escuchar(ordenes: &Receiver<bool>, comun: &Compartido, captura: &mut Option<fuente::Captura>, avisar: impl Fn()) -> bool {
    let mut archivo = Archivo::default();
    let mut intento: Option<Instant> = None;
    let mut antes = Instant::now();
    let mut c = Cuadro::default();
    let mut quieto = true;
    let mut sin_dibujar = 0.;
    let salida = loop {
        let detalle = comun.detalle.load(Ordering::Relaxed);
        let cuadro = if comun.fluida.load(Ordering::Relaxed) { 16 } else { 33 };
        let ms = if quieto { 120 } else if detalle { cuadro } else { 15 };
        match ordenes.recv_timeout(Duration::from_millis(ms)) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(true) => continue,
            Ok(false) => break true,
            Err(RecvTimeoutError::Disconnected) => break false,
        }
        let sonando = comun.sonando.load(Ordering::Relaxed);
        if !detalle {
            comun.denegada.store(false, Ordering::Relaxed);
        }
        let pista = comun.pista.lock().ok().and_then(|p| p.clone());
        let ambito = comun.ambito(pista.is_some());
        let de_archivo = archivo.leer(pista);
        if de_archivo {
            intento = None;
            if let Ok(mut t) = comun.informe.lock() {
                *t = "Canción de la carpeta: se lee del propio archivo".into();
            }
        }
        if !de_archivo && intento.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            intento = Some(Instant::now());
            if !captura.as_ref().is_some_and(|c| c.vale(sonando)) {
                drop(captura.take());
                let nueva = fuente::Captura::abrir(sonando);
                if let (Err(e), Ok(mut t)) = (&nueva, comun.informe.lock()) {
                    *t = format!("No hay salida de sonido: {e:?}");
                }
                *captura = nueva.ok();
            }
            if let (Some(c), Ok(mut t)) = (&*captura, comun.informe.lock()) {
                *t = c.informe();
            }
        }
        let dt = antes.elapsed().as_secs_f32();
        antes = Instant::now();
        match &mut *captura {
            _ if de_archivo => {
                if let Some(s) = captura {
                    s.reposar(dt, detalle);
                }
                if let Some(a) = &mut archivo.analizador {
                    a.avanzar(&mut c, dt);
                }
            }
            Some(s) => match s.leer(dt, sonando, detalle, ambito, &comun.denegada) {
                Some(pico) => {
                    s.analizador.anotar(pico, dt);
                    sin_dibujar += dt;
                    if quieto && pico <= 1e-4 {
                        sin_dibujar = 0.;
                        continue;
                    }
                    if !quieto && sin_dibujar < cuadro as f32 * 0.0009 {
                        continue;
                    }
                    s.analizador.avanzar_con_pico(&mut c, std::mem::take(&mut sin_dibujar));
                }
                None if quieto && s.analizador.mudo() => continue,
                None => s.analizador.avanzar(&mut c, dt),
            },
            None if quieto => continue,
            None => c = Cuadro::default(),
        }
        let ahora_quieto = c.nivel == 0.;
        if ahora_quieto && quieto {
            continue;
        }
        quieto = ahora_quieto;
        if let Ok(mut d) = comun.cuadro.lock() {
            *d = c.clone();
        }
        if !comun.pendiente.swap(true, Ordering::AcqRel) {
            avisar();
        }
    };
    if let Ok(mut d) = comun.cuadro.lock() {
        *d = Cuadro::default();
    }
    salida
}

fn reproductor(ordenes: Receiver<Orden>, comun: &Compartido, enviar: impl Fn(Option<Cancion>) -> bool) {
    let mut r = fuente::Reproductor::nuevo();
    let mut activo = false;
    let mut enviada: Option<(String, String, bool, i32, i32, usize)> = None;
    let mut primera = true;
    loop {
        let orden = if activo {
            ordenes.recv_timeout(Duration::from_millis(1000))
        } else {
            ordenes.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match orden {
            Ok(Orden::Activo(si)) => activo = si,
            Ok(Orden::Pulsar(p)) => {
                r.pulsar(p);
                std::thread::sleep(Duration::from_millis(180));
            }
            Ok(Orden::Ir(a)) => {
                r.ir(a);
                std::thread::sleep(Duration::from_millis(180));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if !activo {
            continue;
        }
        let c = r.leer();
        if let (Ok(mut d), Ok(mut v)) = (comun.ambito.lock(), comun.vistos.lock()) {
            *d = match r.procesos() {
                _ if !c.as_ref().is_some_and(|c| c.sonando) => Ambito::Nada,
                Some(p) => Ambito::Solo(p),
                None => Ambito::Todo,
            };
            *v = r.vistos();
        }
        let huella = c.as_ref().map(|c| {
            let img = c.portada.as_ref().map_or(0, |p| Arc::as_ptr(p) as usize);
            (c.titulo.clone(), c.artista.clone(), c.sonando, c.posicion as i32, c.duracion as i32, img)
        });
        if primera || huella != enviada {
            (primera, enviada) = (false, huella);
            if !enviar(c) {
                return;
            }
        }
    }
}

#[cfg(not(feature = "wine"))]
mod fuente {
    use super::*;
    use crate::reproductores::{self, Candidata};
    use windows::core::{Interface, Result, GUID};
    use windows::Media::Control::*;
    use windows::Storage::Streams::DataReader;
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    pub struct Captura {
        salida: IMMDevice,
        id: String,
        alterna: bool,
        medidor: Option<IAudioMeterInformation>,
        sesiones: Sesiones,
        flujo: Option<Flujo>,
        callado: f32,
        sordo: f32,
        espera: f32,
        fallo: Option<windows::core::Error>,
        pub analizador: Analizador,
    }

    #[derive(Default)]
    struct Sesiones {
        de: Option<Procesos>,
        medidores: Vec<IAudioMeterInformation>,
        vistas: Option<Instant>,
        falta: Option<Instant>,
    }

    unsafe fn programa(id: u32) -> Option<String> {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let mut b = [0u16; 512];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok().map(|_| String::from_utf16_lossy(&b[..n as usize]))
    }

    unsafe fn medidores(d: &IMMDevice, de: Procesos) -> Result<Vec<IAudioMeterInformation>> {
        let g: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
        let v = g.GetSessionEnumerator()?;
        let uno = |i| {
            let s: IAudioSessionControl2 = v.GetSession(i).ok()?.cast().ok()?;
            let p = programa(s.GetProcessId().ok()?)?;
            reproductores::es_de(de, &p).then(|| s.cast().ok())?
        };
        Ok((0..v.GetCount()?).filter_map(uno).collect())
    }

    impl Sesiones {
        fn pico(&mut self, d: &IMMDevice, de: Procesos) -> Option<f32> {
            if self.de != Some(de) || self.vistas.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
                self.medidores = unsafe { medidores(d, de) }.unwrap_or_default();
                (self.de, self.vistas) = (Some(de), Some(Instant::now()));
                self.falta = if self.medidores.is_empty() { self.falta.or(self.vistas) } else { None };
            }
            if self.medidores.is_empty() {
                return self.falta.is_some_and(|t| t.elapsed() < Duration::from_secs(3)).then_some(0.);
            }
            Some(self.medidores.iter().filter_map(|m| unsafe { m.GetPeakValue() }.ok()).fold(0., f32::max))
        }
    }

    struct Flujo {
        cliente: IAudioClient,
        lector: IAudioCaptureClient,
        canales: usize,
        formato: Formato,
        hz: f32,
    }

    #[derive(Clone, Copy, Debug)]
    enum Formato {
        F32,
        I16,
        I24,
        I32,
    }

    const OYE: f32 = 1e-4;

    unsafe fn nombre(d: &IMMDevice) -> Result<String> {
        let id = d.GetId()?;
        let texto = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as *const _));
        Ok(texto)
    }

    unsafe fn salida() -> Result<(IMMDevice, String)> {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let id = nombre(&d)?;
        Ok((d, id))
    }

    unsafe fn otra(menos: &str) -> Option<(IMMDevice, String)> {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let v = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
        (0..v.GetCount().ok()?).find_map(|i| {
            let d = v.Item(i).ok()?;
            let id = nombre(&d).ok().filter(|id| id != menos)?;
            let m: IAudioMeterInformation = d.Activate(CLSCTX_ALL, None).ok()?;
            (m.GetPeakValue().ok()? > OYE).then_some((d, id))
        })
    }

    impl Captura {
        pub fn abrir(sonando: bool) -> Result<Captura> {
            unsafe {
                let (mut salida, mut id) = salida()?;
                let medir = |d: &IMMDevice| d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok();
                let mut medidor = medir(&salida);
                let mut alterna = false;
                if sonando && medidor.as_ref().is_some_and(|m| m.GetPeakValue().is_ok_and(|p| p <= OYE)) {
                    if let Some((d, i)) = otra(&id) {
                        medidor = medir(&d);
                        (salida, id, alterna) = (d, i, true);
                    }
                }
                Ok(Captura { salida, id, alterna, medidor, sesiones: Default::default(), flujo: None, callado: 0., sordo: 0., espera: 0., fallo: None, analizador: Analizador::nuevo(48000.) })
            }
        }

        pub fn vale(&self, sonando: bool) -> bool {
            let callada = self.callado > 1.5;
            match unsafe { salida() } {
                Ok((_, id)) if id == self.id => !(sonando && callada && unsafe { otra(&id) }.is_some()),
                Ok(_) => self.alterna && !callada,
                Err(_) => false,
            }
        }

        pub fn reposar(&mut self, dt: f32, detalle: bool) {
            self.callado += dt;
            if !detalle || self.callado > ABIERTA.as_secs_f32() {
                self.flujo = None;
            }
        }

        pub fn leer(&mut self, dt: f32, sonando: bool, detalle: bool, ambito: Ambito, denegada: &AtomicBool) -> Option<f32> {
            self.espera = (self.espera - dt).max(0.);
            let todo = |s: &Self| s.medidor.as_ref().and_then(|m| unsafe { m.GetPeakValue() }.ok());
            let pico = match ambito {
                Ambito::Todo => todo(self),
                Ambito::Nada => Some(0.),
                Ambito::Solo(p) => self.sesiones.pico(&self.salida, p).or_else(|| todo(self)),
            };
            let mide = pico.is_some();
            let pico = pico.unwrap_or(0.);
            let suena = pico > OYE;
            let denegada_ya = denegada.load(Ordering::Relaxed);
            if !detalle || denegada_ya {
                (self.flujo, self.sordo) = (None, 0.);
                if !denegada_ya {
                    self.fallo = None;
                }
                self.callado = if suena { 0. } else { self.callado + dt };
                return Some(pico);
            }
            let ajeno = ambito == Ambito::Nada || ambito != Ambito::Todo && mide && !suena;
            let abrir = (suena || sonando || !mide) && ambito != Ambito::Nada;
            let ya = self.espera == 0. || suena && self.fallo.is_none();
            if self.flujo.is_none() && abrir && ya {
                match unsafe { Flujo::abrir(&self.salida) } {
                    Ok(f) => {
                        self.analizador = Analizador::nuevo(f.hz);
                        (self.flujo, self.fallo, self.callado) = (Some(f), None, 0.);
                    }
                    Err(e) => {
                        self.fallo = Some(e);
                        denegada.store(true, Ordering::Relaxed);
                    }
                }
            }
            let leidas = match &self.flujo {
                Some(f) => f.leer(&mut self.analizador, ajeno),
                None => Ok(0),
            };
            match leidas {
                Ok(0) if dt > 0.025 => self.analizador.anadir(std::iter::repeat_n(0., (dt.min(1.) * 48000.) as usize)),
                Ok(_) => {}
                Err(e) => (self.flujo, self.fallo, self.espera) = (None, Some(e), 1.),
            }
            let mudo = self.analizador.mudo();
            self.callado = if suena || !mudo { 0. } else { self.callado + dt };
            if self.callado > ABIERTA.as_secs_f32() && self.flujo.take().is_some() {
                self.espera = 4.;
            }
            self.sordo = if suena && mudo { self.sordo + dt } else { 0. };
            (suena && (self.flujo.is_none() || self.sordo > 0.4)).then_some(pico)
        }

        pub fn informe(&self) -> String {
            let captura = match &self.flujo {
                Some(f) => format!("abierta, {:?}, {} Hz, {} canales", f.formato, f.hz, f.canales),
                None => "cerrada".into(),
            };
            let oye = match (self.callado > 0., self.sordo > 0.4 || self.flujo.is_none()) {
                (true, _) => "nada",
                (_, true) => "solo el volumen",
                _ => "todo",
            };
            format!(
                "Salida: {}\r\nMedidor: {}\r\nGrabación: {captura}\r\nSe oye: {oye}\r\nFallo: {}",
                if self.alterna { "otra que no es la predeterminada" } else { "la predeterminada" },
                if self.medidor.is_some() { "sí" } else { "no" },
                self.fallo.as_ref().map_or("ninguno".into(), |e| format!("{:#010X} {}", e.code().0, e.message())),
            )
        }
    }

    impl Flujo {
        unsafe fn abrir(d: &IMMDevice) -> Result<Flujo> {
            let cliente: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            let f = cliente.GetMixFormat()?;
            let r = Self::empezar(cliente, f);
            CoTaskMemFree(Some(f as *const _));
            r
        }

        unsafe fn empezar(cliente: IAudioClient, f: *const WAVEFORMATEX) -> Result<Flujo> {
            let w = std::ptr::read_unaligned(f);
            let (etiqueta, bits, hz, canales) = (w.wFormatTag, w.wBitsPerSample, w.nSamplesPerSec, w.nChannels.max(1) as usize);
            const COMA_FLOTANTE: u32 = 3;
            let tipo = if etiqueta == 0xFFFE && w.cbSize >= 22 {
                let x = std::ptr::read_unaligned(f as *const WAVEFORMATEXTENSIBLE);
                let g: GUID = x.SubFormat;
                g.data1
            } else {
                etiqueta as u32
            };
            let formato = match (tipo, bits) {
                (COMA_FLOTANTE, 32) => Formato::F32,
                (1, 16) => Formato::I16,
                (1, 24) => Formato::I24,
                (1, 32) => Formato::I32,
                _ => return Err(E_NOTIMPL.into()),
            };
            const DECIMAS_US: i64 = 3_000_000; // 300 ms
            cliente.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, DECIMAS_US, 0, f, None)?;
            let lector = cliente.GetService()?;
            cliente.Start()?;
            Ok(Flujo { cliente, lector, canales, formato, hz: hz as f32 })
        }

        fn leer(&self, a: &mut Analizador, callar: bool) -> Result<u32> {
            let mut leidas = 0;
            unsafe {
                while self.lector.GetNextPacketSize()? > 0 {
                    let (mut p, mut n, mut marcas) = (std::ptr::null_mut(), 0, 0);
                    self.lector.GetBuffer(&mut p, &mut n, &mut marcas, None, None)?;
                    leidas += n;
                    let total = n as usize * self.canales;
                    if callar || marcas & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                        a.anadir(std::iter::repeat_n(0., n as usize));
                    } else {
                        let una = |i: usize| match self.formato {
                            Formato::F32 => (p as *const f32).add(i).read_unaligned(),
                            Formato::I16 => (p as *const i16).add(i).read_unaligned() as f32 / 32768.,
                            Formato::I32 => (p as *const i32).add(i).read_unaligned() as f32 / 2147483648.,
                            Formato::I24 => {
                                let b = std::slice::from_raw_parts(p.add(i * 3), 3);
                                i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2147483648.
                            }
                        };
                        let c = self.canales;
                        a.anadir((0..total).step_by(c).map(|i| (i..i + c).map(una).sum::<f32>() / c as f32));
                    }
                    self.lector.ReleaseBuffer(n)?;
                }
            }
            Ok(leidas)
        }
    }

    impl Drop for Flujo {
        fn drop(&mut self) {
            unsafe {
                let _ = self.cliente.Stop();
            }
        }
    }

    type Gestor = GlobalSystemMediaTransportControlsSessionManager;
    type Sesion = GlobalSystemMediaTransportControlsSession;

    pub struct Reproductor {
        gestor: Option<Gestor>,
        cual: (String, String),
        previa: (String, String),
        ultima: Option<Cancion>,
        candidatas: Vec<Candidata>,
        portada: Option<Arc<Imagen>>,
        bytes: Vec<u8>,
        intentos: u32,
        suelto: Option<Suelto>,
    }

    /// A player without media controls: known by its sound and its window title.
    struct Suelto {
        ventana: isize,
        de: Procesos,
        musica: bool,
    }

    unsafe fn ventana_con_titulo(pid: u32) -> Vec<(isize, String)> {
        struct Busca(u32, Vec<(isize, String)>);
        unsafe extern "system" fn una(h: HWND, lp: LPARAM) -> windows::core::BOOL {
            let b = &mut *(lp.0 as *mut Busca);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == b.0 && IsWindowVisible(h).as_bool() {
                let mut t = [0u16; 512];
                // Doesn't wait for a program that isn't answering.
                let n = InternalGetWindowText(h, &mut t);
                if n > 0 {
                    b.1.push((h.0 as isize, String::from_utf16_lossy(&t[..n as usize])));
                }
            }
            true.into()
        }
        let mut b = Busca(pid, vec![]);
        let _ = EnumWindows(Some(una), LPARAM(&mut b as *mut Busca as isize));
        b.1
    }

    /// The sounding one first. One with a file open but paused also counts.
    unsafe fn buscar_suelto(ya: &[Candidata]) -> Option<(Suelto, Cancion)> {
        let (d, _) = salida().ok()?;
        let g: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None).ok()?;
        let v = g.GetSessionEnumerator().ok()?;
        let una = |i| {
            let s: IAudioSessionControl2 = v.GetSession(i).ok()?.cast().ok()?;
            let pid = s.GetProcessId().ok()?;
            let p = programa(pid)?;
            let de = reproductores::suelto(&p)?;
            if ya.iter().any(|c| de.iter().any(|n| c.id.to_lowercase().contains(n))) {
                return None;
            }
            let suena = s.GetState().is_ok_and(|e| e == AudioSessionStateActive);
            let ventanas = ventana_con_titulo(pid);
            let con_nombre = ventanas.iter().find_map(|(h, t)| Some((*h, reproductores::de_la_ventana(&p, t)?)));
            // Some never write the song in the title: then the name of the player is shown.
            let (ventana, (titulo, artista)) = con_nombre.or_else(|| ventanas.first().filter(|_| suena).map(|(h, t)| (*h, (t.clone(), String::new()))))?;
            let musica = ventanas.iter().any(|(_, t)| reproductores::suelto_de_musica(&p, t));
            Some((Suelto { ventana, de, musica }, Cancion { titulo, artista, sonando: suena, leida: Some(Instant::now()), ..Default::default() }))
        };
        (0..v.GetCount().ok()?).filter_map(una).max_by_key(|x| (x.0.musica, x.1.sonando))
    }

    fn sonando(s: &Sesion) -> bool {
        s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|e| e == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
    }

    impl Reproductor {
        pub fn nuevo() -> Self {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            Reproductor { gestor: None, cual: Default::default(), previa: Default::default(), ultima: None, candidatas: vec![], portada: None, bytes: vec![], intentos: 0, suelto: None }
        }

        fn gestor(&mut self) -> Result<Gestor> {
            if self.gestor.is_none() {
                self.gestor = Some(Gestor::RequestAsync()?.join()?);
            }
            Ok(self.gestor.clone().unwrap())
        }

        fn ver(&mut self) -> Result<Vec<Sesion>> {
            let g = self.gestor()?;
            let actual = g.GetCurrentSession().ok();
            let lista = match g.GetSessions() {
                Ok(l) => l,
                Err(e) => {
                    self.gestor = None;
                    return Err(e);
                }
            };
            let v: Vec<Sesion> = lista.into_iter().collect();
            self.candidatas = v
                .iter()
                .map(|s| {
                    let id = s.SourceAppUserModelId().map(|t| t.to_string()).unwrap_or_default();
                    let p = s.TryGetMediaPropertiesAsync().ok().and_then(|p| p.join().ok());
                    let texto = |r: Option<Result<windows::core::HSTRING>>| r.and_then(|t| t.ok()).map(|t| t.to_string()).unwrap_or_default();
                    Candidata { musica: reproductores::es_musica(&id, &texto(p.as_ref().map(|p| p.AlbumTitle()))), titulo: texto(p.as_ref().map(|p| p.Title())), artista: texto(p.as_ref().map(|p| p.Artist())), sonando: sonando(s), actual: actual.as_ref() == Some(s), id }
                })
                .collect();
            Ok(v)
        }

        fn sesion(&mut self) -> Result<Sesion> {
            let v = self.ver()?;
            let i = reproductores::elegir(&self.candidatas, &self.previa);
            i.map(|i| v[i].clone()).ok_or_else(|| E_FAIL.into())
        }

        pub fn procesos(&self) -> Option<Procesos> {
            self.suelto.as_ref().map(|s| s.de).or_else(|| reproductores::procesos(&self.previa.0))
        }

        pub fn vistos(&self) -> String {
            let v: Vec<String> = self
                .candidatas
                .iter()
                .map(|c| format!("{} ({}, {})", c.id, if c.sonando { "suena" } else { "en pausa" }, if c.cuenta() { "cuenta" } else { "no cuenta" }))
                .chain(self.suelto.iter().map(|s| format!("{} (sin controles de Windows)", s.de.join(" "))))
                .collect();
            if v.is_empty() { "ninguno".into() } else { v.join(", ") }
        }

        fn tapada(&self) -> Option<Cancion> {
            let c = self.ultima.as_ref().filter(|c| c.sonando)?;
            let va = c.leida?.elapsed().as_secs_f32();
            let queda = if c.duracion > 1. { c.duracion - c.posicion } else { 300. };
            (va < queda && reproductores::tapada(&self.candidatas, &self.previa)).then(|| c.clone())
        }

        pub fn pulsar(&mut self, p: Pulsacion) {
            if let Some(s) = &self.suelto {
                let orden = match p {
                    // APPCOMMAND_MEDIA_PREVIOUSTRACK, _PLAY_PAUSE and _NEXTTRACK.
                    Pulsacion::Anterior => 12isize,
                    Pulsacion::Alternar => 14,
                    Pulsacion::Siguiente => 11,
                };
                let h = HWND(s.ventana as *mut _);
                let _ = unsafe { PostMessageW(Some(h), WM_APPCOMMAND, WPARAM(s.ventana as usize), LPARAM(orden << 16)) };
                return;
            }
            let Ok(s) = self.sesion() else { return };
            if !sonando(&s) && self.tapada().is_some() {
                return;
            }
            let _ = match p {
                Pulsacion::Anterior => s.TrySkipPreviousAsync(),
                Pulsacion::Alternar => s.TryTogglePlayPauseAsync(),
                Pulsacion::Siguiente => s.TrySkipNextAsync(),
            };
        }

        pub fn ir(&mut self, a: f32) {
            if self.suelto.is_some() {
                return;
            }
            let Some(s) = self.sesion().ok() else { return };
            let Ok(t) = s.GetTimelineProperties() else { return };
            if let (Ok(desde), Ok(hasta)) = (t.StartTime(), t.EndTime()) {
                let _ = s.TryChangePlaybackPositionAsync(desde.Duration + ((hasta.Duration - desde.Duration) as f64 * a as f64) as i64);
            }
        }

        pub fn leer(&mut self) -> Option<Cancion> {
            let s = self.sesion().ok();
            let suena = s.as_ref().is_some_and(sonando);
            let musica = reproductores::elegir(&self.candidatas, &self.previa).is_some_and(|i| self.candidatas[i].musica);
            let otro = if suena && musica { None } else { unsafe { buscar_suelto(&self.candidatas) } };
            let gana = |x: &Suelto, c: &Cancion| match (x.musica, musica) {
                (true, false) => true,
                (false, true) => false,
                _ => !suena && (c.sonando || s.is_none() || self.suelto.is_some()),
            };
            if let Some((x, c)) = otro.filter(|(x, c)| gana(x, c)) {
                self.suelto = Some(x);
                return Some(c);
            }
            self.suelto = None;
            if !s.as_ref().is_some_and(sonando) {
                if let Some(c) = self.tapada() {
                    return Some(c);
                }
            }
            let c = s.as_ref().and_then(|s| self.detalles(s).ok());
            if let (Some(s), Some(c)) = (&s, &c) {
                self.previa = (s.SourceAppUserModelId().map(|t| t.to_string()).unwrap_or_default(), c.titulo.clone());
            }
            self.ultima = c.clone();
            c
        }

        fn detalles(&mut self, s: &Sesion) -> Result<Cancion> {
            let p = s.TryGetMediaPropertiesAsync()?.join()?;
            let texto = |r: Result<windows::core::HSTRING>| r.map(|t| t.to_string()).unwrap_or_default();
            let mut c = Cancion { titulo: texto(p.Title()), artista: texto(p.Artist()), leida: Some(Instant::now()), ..Default::default() };
            c.sonando = sonando(s);
            if let Ok(t) = s.GetTimelineProperties() {
                let seg = |r: Result<windows::Foundation::TimeSpan>| r.map_or(0., |t| t.Duration as f64 / 1e7);
                let inicio = seg(t.StartTime());
                c.duracion = (seg(t.EndTime()) - inicio) as f32;
                let mut pos = seg(t.Position()) - inicio;
                if let (true, Ok(cuando)) = (c.sonando, t.LastUpdatedTime()) {
                    let ahora = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
                    let ahora = (ahora.dwHighDateTime as i64) << 32 | ahora.dwLowDateTime as i64;
                    let pasado = (ahora - cuando.UniversalTime) as f64 / 1e7;
                    if (0. ..86400.).contains(&pasado) {
                        pos += pasado;
                    }
                }
                c.posicion = (pos as f32).clamp(0., c.duracion.max(0.));
            }
            let cual = (c.titulo.clone(), c.artista.clone());
            if cual != self.cual {
                (self.cual, self.intentos) = (cual, 4);
            }
            if self.intentos > 0 {
                self.intentos -= 1;
                match leer_portada(&p) {
                    Ok(b) if b != self.bytes => {
                        self.portada = super::super::iconos::de_memoria(&b, 320).ok().map(Arc::new);
                        self.bytes = b;
                    }
                    Err(_) if self.intentos == 0 => (self.portada, self.bytes) = (None, vec![]),
                    _ => {}
                }
            }
            c.portada = self.portada.clone();
            Ok(c)
        }
    }

    fn leer_portada(p: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Result<Vec<u8>> {
        let s = p.Thumbnail()?.OpenReadAsync()?.join()?;
        let n = s.Size()?.min(12 << 20) as u32;
        let l = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
        let n = l.LoadAsync(n)?.join()?;
        let mut b = vec![0; n as usize];
        l.ReadBytes(&mut b)?;
        if b.is_empty() { Err(E_FAIL.into()) } else { Ok(b) }
    }
}

#[cfg(feature = "wine")]
mod fuente {
    use super::*;
    use crate::color::Color;
    use crate::geometria::Rect;
    use crate::lienzo::Lienzo;

    static SONANDO: AtomicBool = AtomicBool::new(true);

    pub struct Captura {
        t: f32,
        pub analizador: Analizador,
    }

    impl Captura {
        pub fn abrir(_: bool) -> Result<Captura, ()> {
            Ok(Captura { t: 0., analizador: Analizador::nuevo(48000.) })
        }
        pub fn vale(&self, _: bool) -> bool {
            true
        }
        pub fn reposar(&mut self, _: f32, _: bool) {}
        pub fn informe(&self) -> String {
            "De prueba".into()
        }
        pub fn leer(&mut self, dt: f32, _: bool, detalle: bool, _: Ambito, _: &AtomicBool) -> Option<f32> {
            let n = ((dt * 48000.) as usize).min(8000);
            let (t0, si) = (self.t, SONANDO.load(Ordering::Relaxed));
            let mut azar = 12345u32;
            self.analizador.anadir((0..n).map(|i| {
                let t = t0 + i as f32 / 48000.;
                let golpe = (-(t * 2.).fract() * 7.).exp();
                let nota = [220., 277., 330., 440.][(t * 4.) as usize % 4];
                azar = azar.wrapping_mul(1664525).wrapping_add(1013904223);
                let ruido = (azar >> 16) as f32 / 32768. - 1.;
                let s = |f: f32| (std::f32::consts::TAU * f * t).sin();
                let v = 0.5 * golpe * s(65.) + (1..7).map(|k| s(nota * k as f32) / k as f32).sum::<f32>() * 0.12 + ruido * 0.12 * (-((t * 4.).fract()) * 9.).exp();
                if si { v } else { 0. }
            }));
            self.t += dt;
            (!detalle).then(|| {
                let t = self.t;
                if si { 0.7 + 0.25 * (-(t * 2.).fract() * 6.).exp() + 0.06 * (-(t * 4.).fract() * 9.).exp() } else { 0. }
            })
        }
    }

    pub struct Reproductor(i32, Instant, Arc<Imagen>);

    impl Reproductor {
        pub fn nuevo() -> Self {
            let mut px = vec![0; 200 * 200];
            let mut l = Lienzo::nuevo(200, 200, &mut px);
            l.caja_degradada(Rect::new(0, 0, 200, 200), 0., Color(255, 94, 98), Color(80, 40, 140), crate::modelo::Hacia::Abajo, 255);
            l.circulo(100, 120, 55, Color(255, 210, 120), 255);
            Reproductor(0, Instant::now(), Arc::new(Imagen { w: 200, h: 200, px }))
        }
        pub fn procesos(&self) -> Option<Procesos> {
            None
        }
        pub fn vistos(&self) -> String {
            "de prueba".into()
        }
        pub fn ir(&mut self, a: f32) {
            self.1 = Instant::now().checked_sub(Duration::from_secs_f32(200. * a)).unwrap_or(self.1);
        }
        pub fn pulsar(&mut self, p: Pulsacion) {
            match p {
                Pulsacion::Alternar => {
                    SONANDO.fetch_xor(true, Ordering::Relaxed);
                }
                _ => (self.0, self.1) = (self.0 + if p == Pulsacion::Siguiente { 1 } else { -1 }, Instant::now()),
            }
        }
        pub fn leer(&mut self) -> Option<Cancion> {
            Some(Cancion {
                titulo: ["Night drive", "Paper planes", "Slow river"][self.0.rem_euclid(3) as usize].into(),
                artista: "The Lanterns".into(),
                sonando: SONANDO.load(Ordering::Relaxed),
                posicion: self.1.elapsed().as_secs_f32() % 200.,
                duracion: 200.,
                leida: Some(Instant::now()),
                portada: Some(self.2.clone()),
                ruta: String::new(),
            })
        }
    }
}
