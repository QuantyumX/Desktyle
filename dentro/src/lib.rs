//! Advanced mode. Loaded into Explorer through XAML diagnostics, only if the user turns it on. Undoes its changes if Desktyle closes.
#![cfg(windows)]
#![allow(non_snake_case)]

mod xamlom;

use std::cell::RefCell;
use std::ffi::c_void;
use std::io::Write;
use std::mem::ManuallyDrop;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, OnceLock};
use windows::core::{implement, w, IUnknown, Interface, Ref, Result, BOOL, BSTR, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Ole::{IObjectWithSite, IObjectWithSite_Impl};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;
use xamlom::*;

const CLSID: GUID = GUID::from_u128(0x5d1f0c52_7a3e_4c0b_9a55_2f6b1f0e7d11);
const CLASE: PCWSTR = w!("DesktyleDentro1");
const M_PEDIR: u32 = WM_APP + 1;
const SIN_DIBUJO: usize = 1;
const CON_IMAGEN: usize = 2;
const SIN_BOTON: usize = 4;

struct Compartido<T>(T);
unsafe impl<T> Send for Compartido<T> {}
unsafe impl<T> Sync for Compartido<T> {}

static SERVICIO: OnceLock<Compartido<IVisualTreeService2>> = OnceLock::new();
static CARPETA: OnceLock<String> = OnceLock::new();
static LINEAS: Mutex<u32> = Mutex::new(0);

fn apuntar(t: &str) {
    let (Some(c), Ok(mut n)) = (CARPETA.get(), LINEAS.lock()) else { return };
    *n += 1;
    if *n > 900 {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(format!("{c}\\dentro.log")) {
        let _ = writeln!(f, "{t}\r");
    }
}

fn con_cuidado<T>(malo: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(malo)
}

struct Pieza {
    id: u64,
    madre: u64,
    tipo: String,
    nombre: String,
}

struct Boton {
    id: u64,
    piezas: Vec<Pieza>,
    inicio: Option<bool>,
    escondido: Vec<u64>,
    imagen: Option<(u64, u64)>,
    quitado: bool,
}

#[derive(Default)]
struct Estado {
    ventana: HWND,
    botones: Vec<Boton>,
    pide: usize,
    dueno: HWND,
    puesta: String,
}

thread_local!(static ESTADO: RefCell<Estado> = RefCell::default());

fn indice(id: u64, nombre: &str) -> Option<u32> {
    let mut i = 0;
    let r = unsafe { SERVICIO.get()?.0.GetPropertyIndex(id, PCWSTR(HSTRING::from(nombre).as_ptr()), &mut i) };
    if r.is_err() {
        apuntar(&format!("sin índice de {nombre}: {:08X}", r.0));
    }
    r.is_ok().then_some(i)
}

fn crear(tipo: &str, valor: Option<&str>) -> Option<u64> {
    let mut id = 0;
    let (t, v) = (BSTR::from(tipo), valor.map(BSTR::from).unwrap_or_default());
    let prestar = |b: &BSTR| ManuallyDrop::new(unsafe { std::ptr::read(b) });
    let r = unsafe { SERVICIO.get()?.0.CreateInstance(prestar(&t), prestar(&v), &mut id) };
    if r.is_err() {
        apuntar(&format!("no se crea {tipo} {}: {:08X}", valor.unwrap_or("-"), r.0));
    }
    r.is_ok().then_some(id)
}

fn poner(id: u64, propiedad: &str, tipos: &[&str], valor: &str) -> bool {
    let (Some(s), Some(i)) = (SERVICIO.get(), indice(id, propiedad)) else { return false };
    for t in tipos {
        let Some(v) = crear(t, Some(valor)) else { continue };
        let r = unsafe { s.0.SetProperty(id, v, i) };
        if r.is_ok() {
            return true;
        }
        apuntar(&format!("no se pone {propiedad} como {t}: {:08X}", r.0));
    }
    false
}

fn limpiar(id: u64, propiedad: &str) {
    if let (Some(s), Some(i)) = (SERVICIO.get(), indice(id, propiedad)) {
        let r = unsafe { s.0.ClearProperty(id, i) };
        if r.is_err() {
            apuntar(&format!("no se limpia {propiedad}: {:08X}", r.0));
        }
    }
}

const DOBLE: [&str; 2] = ["Windows.Foundation.Double", "Double"];

/// The returned strings are not freed: a few KB once per button, and a bad free here would crash Explorer.
fn automatico(id: u64) -> Option<String> {
    let (mut a, mut b, mut n) = (0, std::ptr::null_mut(), 0);
    let mut v: *mut Propiedad = std::ptr::null_mut();
    let r = unsafe { SERVICIO.get()?.0.GetPropertyValuesChain(id, &mut a, &mut b, &mut n, &mut v) };
    if r.is_err() || v.is_null() {
        apuntar(&format!("sin propiedades: {:08X}", r.0));
        return None;
    }
    let v = unsafe { std::slice::from_raw_parts(v, n as usize) };
    let x = v.iter().find(|p| leer(p.nombre).ends_with("AutomationId")).map(|p| leer(p.valor));
    apuntar(&format!("{n} propiedades, AutomationId {x:?}"));
    x.filter(|x| !x.is_empty())
}

impl Estado {
    fn cambio(&mut self, r: Relacion, e: &Elemento, quitado: bool) {
        if quitado {
            self.botones.retain(|b| b.id != e.id);
            for b in &mut self.botones {
                b.piezas.retain(|p| p.id != e.id);
                b.escondido.retain(|p| *p != e.id);
            }
            return;
        }
        let (tipo, nombre) = (leer(e.tipo), leer(e.nombre));
        apuntar(&format!("{:X} < {:X} {tipo}#{nombre}", e.id, r.madre));
        let es = tipo.ends_with("ExperienceToggleButton") || tipo.ends_with("StartButton") || nombre == "LaunchListButton" || nombre == "StartButton";
        if es && !self.botones.iter().any(|b| b.id == e.id) {
            self.botones.push(Boton { id: e.id, piezas: vec![], inicio: None, escondido: vec![], imagen: None, quitado: false });
            self.abrir();
        } else if let Some(b) = self.botones.iter_mut().find(|b| b.id == r.madre || b.piezas.iter().any(|p| p.id == r.madre)) {
            if b.imagen.is_none_or(|(_, i)| i != e.id) {
                b.piezas.push(Pieza { id: e.id, madre: r.madre, tipo, nombre });
            }
        } else {
            return;
        }
        if !self.ventana.is_invalid() {
            unsafe { SetTimer(Some(self.ventana), 1, 300, None) };
        }
    }

    fn abrir(&mut self) {
        if !self.ventana.is_invalid() {
            return;
        }
        unsafe {
            let mut yo = HMODULE::default();
            let _ = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, PCWSTR(proceso as *const () as *const u16), &mut yo);
            let c = WNDCLASSW { lpfnWndProc: Some(proceso), hInstance: yo.into(), lpszClassName: CLASE, ..Default::default() };
            RegisterClassW(&c);
            self.ventana = CreateWindowExW(Default::default(), CLASE, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(yo.into()), None).unwrap_or_default();
            SetTimer(Some(self.ventana), 2, 4000, None);
            apuntar(&format!("ventana {:?} en el hilo {}", self.ventana, GetCurrentThreadId()));
        }
    }

    fn reconocer(&mut self) {
        for b in self.botones.iter_mut().filter(|b| b.inicio.is_none()) {
            let id = automatico(b.id);
            let piezas: Vec<String> = b.piezas.iter().map(|p| format!("{}#{}", p.tipo, p.nombre)).collect();
            apuntar(&format!("botón {:X}: {id:?} con {}", b.id, piezas.join(", ")));
            b.inicio = Some(id.is_some_and(|i| i == "StartButton"));
        }
    }

    fn aplicar(&mut self) -> usize {
        self.reconocer();
        let datos = CARPETA.get().and_then(|c| std::fs::read_to_string(format!("{c}\\dentro-icono.txt")).ok()).unwrap_or_default();
        let datos = datos.trim().to_string();
        let mut hecho = usize::MAX;
        let mut alguno = false;
        for b in self.botones.iter_mut().filter(|b| b.inicio == Some(true)) {
            alguno = true;
            let mut bien = 0;
            if self.pide & SIN_BOTON != 0 {
                b.quitado = b.quitado || poner(b.id, "Visibility", &["Windows.UI.Xaml.Visibility"], "Collapsed");
                bien |= if b.quitado { SIN_BOTON } else { 0 };
            } else if std::mem::take(&mut b.quitado) {
                limpiar(b.id, "Visibility");
            }
            let dibujo = b.piezas.iter().find(|p| p.nombre == "Icon" || p.tipo.contains("AnimatedVisualPlayer") || p.tipo.contains("AnimatedIcon")).map(|p| (p.id, p.madre));
            if self.pide & SIN_DIBUJO == 0 {
                b.descubrir();
            } else if let Some((id, madre)) = dibujo {
                if !b.escondido.contains(&id) && poner(id, "Opacity", &DOBLE, "0") {
                    b.escondido.push(id);
                }
                bien |= if b.escondido.contains(&id) { SIN_DIBUJO } else { 0 };
                if self.pide & CON_IMAGEN != 0 {
                    if self.puesta != datos {
                        b.sin_imagen();
                    }
                    if b.imagen.is_none() {
                        b.imagen = imagen(madre, &datos);
                    }
                    bien |= if b.imagen.is_some() { CON_IMAGEN } else { 0 };
                }
            }
            hecho &= bien;
        }
        self.puesta = datos;
        if alguno { hecho } else { 0 }
    }
}

impl Boton {
    fn sin_imagen(&mut self) {
        let (Some((lista, id)), Some(s)) = (self.imagen.take(), SERVICIO.get()) else { return };
        let mut n = 0;
        unsafe {
            if s.0.GetCollectionCount(lista, &mut n).is_ok() && n > 0 {
                let r = s.0.RemoveChild(lista, n - 1);
                apuntar(&format!("imagen {id:X} fuera: {:08X}", r.0));
            }
        }
    }

    fn descubrir(&mut self) {
        self.sin_imagen();
        for id in std::mem::take(&mut self.escondido) {
            limpiar(id, "Opacity");
        }
    }
}

fn imagen(madre: u64, datos: &str) -> Option<(u64, u64)> {
    let s = SERVICIO.get()?;
    let (lado, archivo) = datos.split_once('\n').map(|(a, b)| (a.trim(), b.trim()))?;
    let id = crear("Windows.UI.Xaml.Controls.Image", None)?;
    let de = ["Windows.UI.Xaml.Media.Imaging.BitmapImage", "Windows.UI.Xaml.Media.ImageSource"];
    if !(poner(id, "Source", &de, archivo) && poner(id, "Width", &DOBLE, lado) && poner(id, "Height", &DOBLE, lado)) {
        return None;
    }
    let _ = poner(id, "IsHitTestVisible", &["Windows.Foundation.Boolean", "Boolean"], "False");
    unsafe {
        let mut lista = 0;
        let r = s.0.GetProperty(madre, indice(madre, "Children")?, &mut lista);
        let mut n = 0;
        let q = s.0.GetCollectionCount(lista, &mut n);
        let p = s.0.AddChild(lista, id, n);
        apuntar(&format!("imagen {id:X} en {madre:X}: {:08X} {:08X} {:08X}, eran {n}", r.0, q.0, p.0));
        p.is_ok().then_some((lista, id))
    }
}

unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let con = |f: &mut dyn FnMut(&mut Estado) -> usize| {
        con_cuidado(LRESULT(0), || LRESULT(ESTADO.with(|e| e.try_borrow_mut().map_or(0, |mut e| f(&mut e))) as isize))
    };
    match m {
        M_PEDIR => con(&mut |e| {
            (e.pide, e.dueno) = (wp.0, HWND(lp.0 as *mut c_void));
            let r = e.aplicar();
            apuntar(&format!("pide {} y sale {r}", wp.0));
            r
        }),
        WM_TIMER if wp.0 == 1 => {
            let _ = KillTimer(Some(h), 1);
            con(&mut |e| if e.pide != 0 { e.aplicar() } else { 0 })
        }
        WM_TIMER => con(&mut |e| {
            if e.pide != 0 && !IsWindow(Some(e.dueno)).as_bool() {
                e.pide = 0;
                e.aplicar();
                apuntar("Desktyle no está: todo como antes");
            }
            0
        }),
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[implement(IVisualTreeServiceCallback2, IVisualTreeServiceCallback)]
struct Aviso;

impl IVisualTreeServiceCallback_Impl for Aviso_Impl {
    unsafe fn OnVisualTreeChange(&self, r: Relacion, e: Elemento, cambio: i32) -> HRESULT {
        con_cuidado((), || {
            ESTADO.with(|s| {
                if let Ok(mut s) = s.try_borrow_mut() {
                    s.cambio(r, &e, cambio != 0);
                }
            })
        });
        S_OK
    }
}

impl IVisualTreeServiceCallback2_Impl for Aviso_Impl {
    unsafe fn OnElementStateChanged(&self, _: u64, _: i32, _: PCWSTR) -> HRESULT {
        S_OK
    }
}

#[implement(IObjectWithSite)]
struct Sitio;

impl IObjectWithSite_Impl for Sitio_Impl {
    fn SetSite(&self, sitio: Ref<IUnknown>) -> Result<()> {
        let Some(s) = sitio.as_ref() else { return Ok(()) };
        let (x, v) = (s.cast::<IXamlDiagnostics>()?, s.cast::<IVisualTreeService2>()?);
        let mut datos: Texto = std::ptr::null();
        unsafe {
            let _ = x.GetInitializationData(&mut datos);
        }
        let _ = CARPETA.set(leer(datos));
        apuntar("---- dentro");
        if SERVICIO.set(Compartido(v)).is_err() {
            return Ok(());
        }
        std::thread::spawn(|| {
            con_cuidado((), || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let aviso: IVisualTreeServiceCallback2 = Aviso.into();
                let r = SERVICIO.get().map(|s| s.0.AdviseVisualTreeChange(aviso.as_raw()));
                apuntar(&format!("avisos: {:08X}", r.map_or(-1, |r| r.0)));
                std::mem::forget(aviso);
            })
        });
        Ok(())
    }

    fn GetSite(&self, _: *const GUID, _: *mut *mut c_void) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IClassFactory)]
struct Fabrica;

impl IClassFactory_Impl for Fabrica_Impl {
    fn CreateInstance(&self, fuera: Ref<IUnknown>, iid: *const GUID, v: *mut *mut c_void) -> Result<()> {
        if !fuera.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let s: IUnknown = Sitio.into();
        unsafe { s.query(iid, v).ok() }
    }

    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

#[no_mangle]
unsafe extern "system" fn DllGetClassObject(clase: *const GUID, iid: *const GUID, v: *mut *mut c_void) -> HRESULT {
    if clase.is_null() || *clase != CLSID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    con_cuidado(E_FAIL, || {
        let f: IUnknown = Fabrica.into();
        f.query(iid, v)
    })
}

#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}
