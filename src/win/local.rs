//! Music folder player.

use super::iconos;
use super::musica::{Cancion, Pulsacion};
use super::util::ancho;
use crate::lienzo::Imagen;
use crate::lista::{es_musica, Lista};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{implement, s, w, Interface, Result, BSTR, HRESULT, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::Storage::EnhancedStorage::{PKEY_Music_Artist, PKEY_Title};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreFromParsingName, GPS_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

enum Orden {
    Activo(bool),
    Config(String, bool),
    Pulsar(Pulsacion),
    Ir(f32),
    Elegir(String),
    Cargada(u64),
    Suena(u64),
    Fin(u64),
    Fallo(u64),
    Cerrar,
}

type Rutas = Arc<Mutex<Arc<Vec<String>>>>;

pub struct Local {
    activo: bool,
    config: Option<(String, bool)>,
    orden: Sender<Orden>,
    novedades: Receiver<Option<Cancion>>,
    rutas: Rutas,
}

impl Local {
    pub fn nuevo(ventana: HWND, mensaje: u32) -> Local {
        let (orden, ordenes) = channel();
        let (tx, novedades) = channel();
        let rutas = Rutas::default();
        let (v, propio, r) = (ventana.0 as isize, orden.clone(), rutas.clone());
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let enviar = |c| {
                if tx.send(c).is_ok() {
                    unsafe {
                        let _ = PostMessageW(Some(HWND(v as *mut _)), mensaje, WPARAM(0), LPARAM(0));
                    }
                }
            };
            Hilo::nuevo(propio, r).atender(ordenes, enviar);
        });
        Local { activo: false, config: None, orden, novedades, rutas }
    }

    pub fn configurar(&mut self, carpeta: &str, aleatorio: bool) {
        if self.config.as_ref().is_none_or(|(c, a)| c != carpeta || *a != aleatorio) {
            self.config = Some((carpeta.into(), aleatorio));
            let _ = self.orden.send(Orden::Config(carpeta.into(), aleatorio));
        }
    }

    pub fn activar(&mut self, si: bool) {
        if self.activo != si {
            self.activo = si;
            let _ = self.orden.send(Orden::Activo(si));
        }
    }

    pub fn pulsar(&self, p: Pulsacion) {
        let _ = self.orden.send(Orden::Pulsar(p));
    }

    pub fn ir(&self, a: f32) {
        let _ = self.orden.send(Orden::Ir(a));
    }

    pub fn elegir(&self, ruta: String) {
        let _ = self.orden.send(Orden::Elegir(ruta));
    }

    pub fn cancion(&self) -> Option<Option<Cancion>> {
        self.novedades.try_iter().last()
    }

    pub fn rutas(&self) -> Arc<Vec<String>> {
        self.rutas.lock().map(|r| r.clone()).unwrap_or_default()
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        let _ = self.orden.send(Orden::Cerrar);
    }
}

/// Loaded at run time: Windows N editions don't include `mfplat.dll`.
#[derive(Clone, Copy)]
struct Mf {
    iniciar: unsafe extern "system" fn(u32, u32) -> HRESULT,
    cerrar: unsafe extern "system" fn() -> HRESULT,
    tipo: unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT,
    atributos: unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT,
    abrir: unsafe extern "system" fn(MF_FILE_ACCESSMODE, MF_FILE_OPENMODE, MF_FILE_FLAGS, PCWSTR, *mut Option<IMFByteStream>) -> HRESULT,
}

impl Mf {
    fn cargar() -> Option<Mf> {
        unsafe {
            let m = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            Some(Mf {
                iniciar: std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(GetProcAddress(m, s!("MFStartup"))?),
                cerrar: std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(GetProcAddress(m, s!("MFShutdown"))?),
                tipo: std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(GetProcAddress(m, s!("MFCreateMediaType"))?),
                atributos: std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(GetProcAddress(m, s!("MFCreateAttributes"))?),
                abrir: std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(GetProcAddress(m, s!("MFCreateFile"))?),
            })
        }
    }
}

/// Reads the file while it plays, so there is no need to capture the speakers.
pub struct Decodificador {
    mf: Mf,
    lector: Option<IMFSourceReader>,
    canales: usize,
    pub hz: f32,
    cola: std::collections::VecDeque<f32>,
    inicio: f64,
    fin: bool,
}

const PISTA: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;

impl Decodificador {
    pub fn abrir(ruta: &str) -> Result<Decodificador> {
        let mf = Mf::cargar().ok_or(E_NOTIMPL)?;
        unsafe {
            (mf.iniciar)(MF_VERSION, 0).ok()?;
            let mut d = Decodificador { mf, lector: None, canales: 1, hz: 48000., cola: Default::default(), inicio: 0., fin: false };
            let mut b = None;
            (mf.abrir)(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, PCWSTR(ancho(ruta).as_ptr()), &mut b).ok()?;
            let m = LoadLibraryExW(w!("mfreadwrite.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            type Crear = unsafe extern "system" fn(*mut std::ffi::c_void, *mut std::ffi::c_void, *mut Option<IMFSourceReader>) -> HRESULT;
            let crear: Crear = std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(GetProcAddress(m, s!("MFCreateSourceReaderFromByteStream")).ok_or(E_NOTIMPL)?);
            crear(b.as_ref().map_or(std::ptr::null_mut(), |b| b.as_raw()), std::ptr::null_mut(), &mut d.lector).ok()?;
            let l = d.lector.as_ref().ok_or(E_FAIL)?;
            l.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            l.SetStreamSelection(PISTA, true)?;
            let mut t = None;
            (mf.tipo)(&mut t).ok()?;
            let t = t.ok_or(E_FAIL)?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            l.SetCurrentMediaType(PISTA, None, &t)?;
            let t = l.GetCurrentMediaType(PISTA)?;
            d.canales = t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?.max(1) as usize;
            d.hz = t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?.max(8000) as f32;
            Ok(d)
        }
    }

    pub fn hasta(&mut self, t: f64) -> Result<Vec<f32>> {
        let falta = t - self.inicio;
        if !(-0.3..2.).contains(&falta) {
            unsafe {
                let p = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from((t.max(0.) * 1e7) as i64);
                self.lector.as_ref().ok_or(E_FAIL)?.SetCurrentPosition(&windows::core::GUID::zeroed(), &p)?;
            }
            self.cola.clear();
            (self.inicio, self.fin) = (t, false);
            self.leer(Some(t))?;
        }
        let quiero = ((t - self.inicio) * self.hz as f64).max(0.) as usize;
        while self.cola.len() < quiero && !self.fin {
            self.leer(None)?;
        }
        let n = quiero.min(self.cola.len());
        self.inicio += n as f64 / self.hz as f64;
        Ok(self.cola.drain(..n).collect())
    }

    fn leer(&mut self, t: Option<f64>) -> Result<()> {
        unsafe {
            let l = self.lector.as_ref().ok_or(E_FAIL)?;
            let (mut marcas, mut cuando, mut trozo) = (0u32, 0i64, None);
            l.ReadSample(PISTA, 0, None, Some(&mut marcas), Some(&mut cuando), Some(&mut trozo))?;
            self.fin = marcas & (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32 != 0;
            let Some(trozo) = trozo else { return Ok(()) };
            if t.is_some() {
                self.inicio = cuando as f64 / 1e7;
            }
            let b = trozo.ConvertToContiguousBuffer()?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0);
            b.Lock(&mut p, None, Some(&mut n))?;
            let v = std::slice::from_raw_parts(p.cast::<f32>(), n as usize / 4);
            self.cola.extend(v.chunks_exact(self.canales).map(|c| c.iter().sum::<f32>() / self.canales as f32));
            b.Unlock()
        }
    }
}

impl Drop for Decodificador {
    fn drop(&mut self) {
        self.lector = None;
        unsafe {
            let _ = (self.mf.cerrar)();
        }
    }
}

#[implement(IMFMediaEngineNotify)]
struct Aviso {
    orden: Mutex<Sender<Orden>>,
    turno: u64,
}

#[allow(non_snake_case)]
impl IMFMediaEngineNotify_Impl for Aviso_Impl {
    fn EventNotify(&self, evento: u32, _: usize, _: u32) -> Result<()> {
        let o = match MF_MEDIA_ENGINE_EVENT(evento as i32) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => Orden::Cargada(self.turno),
            MF_MEDIA_ENGINE_EVENT_PLAYING => Orden::Suena(self.turno),
            MF_MEDIA_ENGINE_EVENT_ENDED => Orden::Fin(self.turno),
            MF_MEDIA_ENGINE_EVENT_ERROR => Orden::Fallo(self.turno),
            _ => return Ok(()),
        };
        if let Ok(t) = self.orden.lock() {
            let _ = t.send(o);
        }
        Ok(())
    }
}

struct Motor {
    mf: Mf,
    m: IMFMediaEngine,
}

impl Motor {
    fn abrir(ruta: &str, orden: Sender<Orden>, turno: u64) -> Result<Motor> {
        let mf = Mf::cargar().ok_or(E_NOTIMPL)?;
        unsafe {
            (mf.iniciar)(MF_VERSION, 0).ok()?;
            let r = Self::crear(&mf, ruta, orden, turno);
            if r.is_err() {
                let _ = (mf.cerrar)();
            }
            Ok(Motor { mf, m: r? })
        }
    }

    unsafe fn crear(mf: &Mf, ruta: &str, orden: Sender<Orden>, turno: u64) -> Result<IMFMediaEngine> {
        let aviso: IMFMediaEngineNotify = Aviso { orden: Mutex::new(orden), turno }.into();
        let mut a = None;
        (mf.atributos)(&mut a, 1).ok()?;
        let a = a.ok_or(E_FAIL)?;
        a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &aviso)?;
        let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?;
        let m = f.CreateInstance(MF_MEDIA_ENGINE_AUDIOONLY.0 as u32, &a)?;
        let mut b = None;
        let abierto = (mf.abrir)(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, PCWSTR(ancho(ruta).as_ptr()), &mut b).ok();
        let puesto = abierto.and_then(|_| m.cast::<IMFMediaEngineEx>()?.SetSourceFromByteStream(b.as_ref(), &BSTR::from(ruta)));
        if let Err(e) = puesto.and_then(|_| m.Play()) {
            let _ = m.Shutdown();
            return Err(e);
        }
        Ok(m)
    }
}

impl Drop for Motor {
    fn drop(&mut self) {
        unsafe {
            let _ = self.m.Shutdown();
            let _ = (self.mf.cerrar)();
        }
    }
}

struct Hilo {
    propio: Sender<Orden>,
    rutas: Rutas,
    lista: Lista,
    config: (String, bool),
    leida: Option<Instant>,
    de: String,
    titulo: String,
    artista: String,
    portada: Option<Arc<Imagen>>,
    motor: Option<Motor>,
    turno: u64,
    sonando: bool,
    posicion: f64,
    saltar_a: Option<f64>,
    duracion: f64,
    fallos: usize,
}

const ESPERA: Duration = Duration::from_secs(20);

impl Hilo {
    fn nuevo(propio: Sender<Orden>, rutas: Rutas) -> Hilo {
        Hilo {
            propio,
            rutas,
            lista: Lista::default(),
            config: Default::default(),
            leida: None,
            de: String::new(),
            titulo: String::new(),
            artista: String::new(),
            portada: None,
            motor: None,
            turno: 0,
            sonando: false,
            posicion: 0.,
            saltar_a: None,
            duracion: 0.,
            fallos: 0,
        }
    }

    fn atender(mut self, ordenes: Receiver<Orden>, enviar: impl Fn(Option<Cancion>)) {
        let mut activo = false;
        let mut enviada = None;
        loop {
            let orden = if self.sonando && activo {
                ordenes.recv_timeout(Duration::from_secs(1))
            } else if self.motor.is_some() && !self.sonando {
                ordenes.recv_timeout(ESPERA)
            } else {
                ordenes.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match orden {
                Ok(Orden::Activo(si)) => {
                    activo = si;
                    if si && self.leida.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
                        self.leer_carpeta();
                    }
                }
                Ok(Orden::Config(c, a)) => {
                    self.config = (c, a);
                    self.leer_carpeta();
                }
                Ok(Orden::Pulsar(p)) => {
                    self.fallos = 0;
                    self.pulsar(p);
                }
                Ok(Orden::Ir(a)) if self.duracion > 0. => {
                    self.posicion = self.duracion * a as f64;
                    if let Some(m) = &self.motor {
                        unsafe {
                            let _ = m.m.SetCurrentTime(self.posicion);
                        }
                    }
                }
                Ok(Orden::Ir(_)) => continue,
                Ok(Orden::Elegir(r)) => {
                    if self.lista.ir_a(&r) {
                        self.fallos = 0;
                        self.empezar(0.);
                    }
                }
                Ok(Orden::Cargada(t)) if t == self.turno => {
                    if let Some(m) = &self.motor {
                        self.fallos = 0;
                        unsafe {
                            let d = m.m.GetDuration();
                            self.duracion = if d.is_finite() { d } else { 0. };
                        }
                    }
                }
                Ok(Orden::Suena(t)) if t == self.turno => {
                    if let (Some(m), Some(p)) = (&self.motor, self.saltar_a.take()) {
                        unsafe {
                            let _ = m.m.SetCurrentTime(p);
                        }
                    }
                }
                Ok(Orden::Fin(t)) if t == self.turno => {
                    self.lista.mover(1);
                    self.empezar(0.);
                }
                Ok(Orden::Fallo(t)) if t == self.turno => self.saltar(),
                Ok(Orden::Cargada(_) | Orden::Suena(_) | Orden::Fin(_) | Orden::Fallo(_)) => continue,
                Ok(Orden::Cerrar) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    if !self.sonando {
                        self.soltar();
                    }
                }
            }
            if !activo && !self.sonando && enviada.is_none() {
                continue;
            }
            let c = self.cancion();
            let huella = c.as_ref().map(|c| {
                let img = c.portada.as_ref().map_or(0, |p| Arc::as_ptr(p) as usize);
                (self.de.clone(), c.sonando, c.posicion as i32, c.duracion as i32, img)
            });
            if enviada.as_ref() != Some(&huella) {
                enviada = Some(huella);
                enviar(c);
            }
        }
    }

    fn leer_carpeta(&mut self) {
        let mut v = Vec::new();
        buscar(Path::new(&self.config.0), 0, &mut v);
        self.leida = Some(Instant::now());
        if let Ok(mut r) = self.rutas.lock() {
            *r = Arc::new(v.clone());
        }
        let semilla = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        if !self.lista.poner(v, self.config.1, semilla) {
            self.motor = None;
            (self.sonando, self.posicion, self.duracion) = (false, 0., 0.);
        }
    }

    fn pulsar(&mut self, p: Pulsacion) {
        match p {
            Pulsacion::Alternar if self.sonando => {
                self.posicion = self.donde();
                self.sonando = false;
                if let Some(m) = &self.motor {
                    unsafe {
                        let _ = m.m.Pause();
                    }
                }
            }
            Pulsacion::Alternar => match &self.motor {
                Some(m) if unsafe { m.m.Play() }.is_ok() => self.sonando = true,
                _ => self.empezar(self.posicion),
            },
            Pulsacion::Anterior if self.donde() > 4. => self.empezar(0.),
            Pulsacion::Anterior => {
                self.lista.mover(-1);
                self.empezar(0.);
            }
            Pulsacion::Siguiente => {
                self.lista.mover(1);
                self.empezar(0.);
            }
        }
    }

    fn empezar(&mut self, desde: f64) {
        self.motor = None;
        self.turno += 1;
        (self.posicion, self.sonando) = (desde, false);
        self.saltar_a = (desde > 0.).then_some(desde);
        if desde == 0. {
            self.duracion = 0.;
        }
        let Some(r) = self.lista.actual() else { return };
        match Motor::abrir(r, self.propio.clone(), self.turno) {
            Ok(m) => (self.motor, self.sonando) = (Some(m), true),
            Err(_) => {
                let _ = self.propio.send(Orden::Fallo(self.turno));
            }
        }
    }

    fn saltar(&mut self) {
        self.fallos += 1;
        self.motor = None;
        self.sonando = false;
        if self.fallos < self.lista.len().min(10) {
            self.lista.mover(1);
            self.empezar(0.);
        }
    }

    fn soltar(&mut self) {
        self.motor = None;
        self.turno += 1;
    }

    fn donde(&self) -> f64 {
        let t = self.motor.as_ref().filter(|_| self.sonando).map_or(self.posicion, |m| unsafe { m.m.GetCurrentTime() });
        if t.is_finite() { t.max(if t < 0.5 { self.posicion } else { 0. }) } else { 0. }
    }

    fn cancion(&mut self) -> Option<Cancion> {
        let r = self.lista.actual()?.to_string();
        if r != self.de {
            (self.titulo, self.artista) = etiquetas(&r);
            self.portada = iconos::miniatura(&r, 320).map(Arc::new);
            self.de = r;
        }
        Some(Cancion {
            titulo: self.titulo.clone(),
            artista: self.artista.clone(),
            sonando: self.sonando,
            posicion: self.donde() as f32,
            duracion: self.duracion as f32,
            leida: Some(Instant::now()),
            portada: self.portada.clone(),
            ruta: self.de.clone(),
        })
    }
}

fn buscar(dir: &Path, nivel: u32, v: &mut Vec<String>) {
    const MAX: usize = 5000;
    let mut dentro: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().collect();
    dentro.sort_by(|a, b| crate::reglas::natural(&a.file_name().to_string_lossy(), &b.file_name().to_string_lossy()));
    let es_dir = |e: &std::fs::DirEntry| e.file_type().is_ok_and(|t| t.is_dir());
    for e in dentro.iter().filter(|e| !es_dir(e) && es_musica(&e.file_name().to_string_lossy())) {
        if v.len() < MAX {
            v.push(e.path().to_string_lossy().into_owned());
        }
    }
    for e in dentro.iter().filter(|e| nivel < 6 && es_dir(e)) {
        if v.len() < MAX {
            buscar(&e.path(), nivel + 1, v);
        }
    }
}

fn etiquetas(ruta: &str) -> (String, String) {
    let leer = || -> Result<(String, String)> {
        unsafe {
            let p: IPropertyStore = SHGetPropertyStoreFromParsingName(&ancho(ruta), None, GPS_DEFAULT)?;
            let uno = |k: &PROPERTYKEY| -> String {
                let Ok(t) = p.GetValue(k).and_then(|v| PropVariantToStringAlloc(&v)) else { return String::new() };
                let s = t.to_string().unwrap_or_default();
                CoTaskMemFree(Some(t.0 as *const _));
                s.trim().to_string()
            };
            Ok((uno(&PKEY_Title), uno(&PKEY_Music_Artist)))
        }
    };
    let (t, a) = leer().unwrap_or_default();
    let nombre = || Path::new(ruta).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (if t.is_empty() { nombre() } else { t }, a)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::sonido::{Analizador, Cuadro};

    fn wav(ruta: &Path) {
        const HZ: u32 = 44100;
        let mut d = Vec::new();
        for i in 0..HZ * 4 {
            let t = i as f32 / HZ as f32;
            let f = if t < 2. { 80. } else { 6000. };
            let v = ((std::f32::consts::TAU * f * t).sin() * 12000.) as i16;
            d.extend(v.to_le_bytes());
            d.extend(v.to_le_bytes());
        }
        let mut b = Vec::new();
        b.extend(b"RIFF");
        b.extend((36 + d.len() as u32).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend([1, 0, 2, 0]);
        b.extend(HZ.to_le_bytes());
        b.extend((HZ * 4).to_le_bytes());
        b.extend([4, 0, 16, 0]);
        b.extend(b"data");
        b.extend((d.len() as u32).to_le_bytes());
        b.extend(d);
        std::fs::write(ruta, b).unwrap();
    }

    #[test]
    fn graves_y_agudos_del_archivo() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let r = std::env::temp_dir().join("parcela prueba #1 100%.wav");
        wav(&r);
        let mut d = Decodificador::abrir(&r.to_string_lossy()).unwrap();
        let mitades = |d: &mut Decodificador, desde: f64| {
            let (mut a, mut c) = (Analizador::nuevo(d.hz), Cuadro::default());
            let mut total = 0;
            for i in 0..30 {
                let v = d.hasta(desde + i as f64 / 30.).unwrap();
                total += v.len();
                a.anadir(v);
                a.avanzar(&mut c, 1. / 30.);
            }
            let b = &c.bandas[1];
            let n = b.len() / 2;
            (b[..n].iter().sum::<f32>(), b[n..].iter().sum::<f32>(), total)
        };
        for (t, grave, seguido) in [(0.3, true, 0.3), (2.6, false, 2.6 - 0.3 - 29. / 30.), (0.5, true, 0.)] {
            let (g, a, n) = mitades(&mut d, t);
            assert!((g > a * 1.5) == grave && (a > g * 1.5) != grave, "{t}: {g} {a}");
            let espero = (29. / 30. + seguido) * d.hz as f64;
            assert!((n as f64 - espero).abs() < 0.3 * d.hz as f64, "{t}: {n} y no {espero}");
        }
        let _ = d.hasta(5.);
        assert!(d.hasta(5.5).unwrap().is_empty());
        drop(d);
        let _ = std::fs::remove_file(r);
        assert!(Decodificador::abrir("C:\\no existe.mp3").is_err());
    }
}
