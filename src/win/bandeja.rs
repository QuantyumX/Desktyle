//! Tray icons. A window with the taskbar's class name receives them and forwards them to the real one.

use super::barra::de_windows;
use super::iconos::de_icono;
use super::util::de_z;
use crate::geometria::Rect;
use crate::lienzo::Imagen;
use crate::tareas::{self, Aviso, Repaso};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::NIN_SELECT;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASE: PCWSTR = w!("Shell_TrayWnd");
const T_DELANTE: usize = 1;

#[derive(Clone)]
pub struct Icono {
    pub ventana: isize,
    pub id: u32,
    guid: Option<[u8; 16]>,
    mensaje: u32,
    version: u32,
    pub oculto: bool,
    pub texto: String,
    pub imagen: Option<Arc<Imagen>>,
    pub fijo: bool,
    pub sitio: Rect,
}

static ICONOS: Mutex<Vec<Icono>> = Mutex::new(vec![]);
static LADO: AtomicU32 = AtomicU32::new(16);

static PEDIDAS: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static AVISAR: Cell<(isize, u32)> = const { Cell::new((0, 0)) };
    static REPASO: RefCell<Repaso> = const { RefCell::new(Repaso::nuevo()) };
}

pub fn informe() -> String {
    format!("pedidos {} veces", PEDIDAS.load(Ordering::Relaxed))
}

fn con<R>(f: impl FnOnce(&mut Vec<Icono>) -> R) -> R {
    f(&mut ICONOS.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn iconos() -> Vec<Icono> {
    con(|v| {
        v.retain(|i| unsafe { IsWindow(Some(HWND(i.ventana as *mut _))) }.as_bool());
        v.iter().filter(|i| !i.oculto && i.imagen.is_some()).cloned().collect()
    })
}

pub fn situar(de: &Icono, r: Rect) {
    con(|v| v.iter_mut().filter(|i| i.ventana == de.ventana && i.id == de.id).for_each(|i| i.sitio = r));
}

pub struct Bandeja {
    hilo: u32,
}

impl Drop for Bandeja {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.hilo, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        con(|v| *v = vec![]);
    }
}

impl Bandeja {
    pub fn nueva(ventana: HWND, mensaje: u32, lado: i32, marco: Rect) -> Bandeja {
        LADO.store(lado.max(8) as u32, Ordering::Relaxed);
        let (tx, rx) = std::sync::mpsc::channel();
        let v = ventana.0 as isize;
        std::thread::spawn(move || unsafe {
            let _ = PeekMessageW(&mut MSG::default(), None, WM_USER, WM_USER, PM_NOREMOVE);
            AVISAR.set((v, mensaje));
            REPASO.set(Repaso::nuevo());
            let h = crear(marco);
            let _ = tx.send(GetCurrentThreadId());
            let Some(h) = h else { return };
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
            let _ = DestroyWindow(h);
            let _ = UnregisterClassW(CLASE, GetModuleHandleW(None).ok().map(|m| m.into()));
        });
        Bandeja { hilo: rx.recv().unwrap_or(0) }
    }
}

unsafe fn crear(r: Rect) -> Option<HWND> {
    let yo: HINSTANCE = GetModuleHandleW(None).ok()?.into();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proceso), hInstance: yo, lpszClassName: CLASE, ..Default::default() });
    let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASE, PCWSTR::null(), WS_POPUP, r.x, r.y, r.w, r.h, None, None, Some(yo), None).ok()?;
    let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
    delante(h);
    SetTimer(Some(h), T_DELANTE, Repaso::nuevo().cada().as_millis() as u32, None);
    pedir();
    Some(h)
}

unsafe fn pedir() {
    PEDIDAS.fetch_add(1, Ordering::Relaxed);
    let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
}

/// Tells if another one was in front.
unsafe fn delante(h: HWND) -> bool {
    let tapada = FindWindowW(CLASE, PCWSTR::null()).is_ok_and(|p| p != h);
    if tapada {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING);
    }
    tapada
}

unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => {
            let tapada = delante(h);
            let mio = con(|v| v.iter().any(|i| i.ventana == AVISAR.get().0));
            let (antes, otra_vez, ahora) = REPASO.with_borrow_mut(|r| (r.cada(), r.pasa(tapada, mio), r.cada()));
            if antes != ahora {
                SetTimer(Some(h), T_DELANTE, ahora.as_millis() as u32, None);
            }
            if otra_vez {
                pedir();
            }
            LRESULT(0)
        }
        WM_COPYDATA => {
            let Some(d) = (lp.0 as *const COPYDATASTRUCT).as_ref().filter(|d| !d.lpData.is_null()) else { return LRESULT(0) };
            let b = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize);
            match d.dwData {
                1 => {
                    let Some(a) = tareas::leer_aviso(b) else { return pasar(m, wp, lp) };
                    let hecho = anotar(a);
                    let suyo = pasar(m, wp, lp);
                    LRESULT((hecho || suyo.0 != 0) as isize)
                }
                3 => donde(b).unwrap_or_else(|| pasar(m, wp, lp)),
                _ => pasar(m, wp, lp),
            }
        }
        WM_COMMAND => pasar(m, wp, lp),
        _ if m >= WM_USER => pasar(m, wp, lp),
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

unsafe fn pasar(m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut r = 0;
    if let Some(b) = de_windows() {
        SendMessageTimeoutW(b, m, wp, lp, SMTO_ABORTIFHUNG, 3000, Some(&mut r));
    }
    LRESULT(r as isize)
}

fn anotar(a: Aviso) -> bool {
    let ventana = a.ventana as i32 as isize;
    let imagen = a.icono.and_then(|i| unsafe {
        let copia = CopyIcon(HICON(i as i32 as isize as *mut _));
        #[cfg(feature = "wine")]
        let copia = copia.or_else(|_| CopyIcon(LoadIconW(None, IDI_INFORMATION)?));
        let copia = copia.ok()?;
        de_icono(copia, LADO.load(Ordering::Relaxed) as i32).map(Arc::new)
    });
    let hecho = con(|v| {
        let i = v.iter().position(|i| match (a.guid, i.guid) {
            (Some(x), Some(y)) => x == y,
            _ => i.ventana == ventana && i.id == a.id,
        });
        match (a.orden, i) {
            (tareas::QUITAR, Some(i)) => {
                v.remove(i);
            }
            (tareas::VERSION, Some(i)) => v[i].version = a.version,
            (tareas::PONER | tareas::CAMBIAR, _) => {
                let i = match i {
                    Some(i) => i,
                    None if a.orden == tareas::PONER => {
                        v.push(Icono { ventana, id: a.id, guid: a.guid, mensaje: 0, version: 0, oculto: false, texto: String::new(), imagen: None, fijo: false, sitio: Rect::default() });
                        v.len() - 1
                    }
                    None => return false,
                };
                let x = &mut v[i];
                x.ventana = ventana;
                x.mensaje = a.mensaje.unwrap_or(x.mensaje);
                x.oculto = a.oculto.unwrap_or(x.oculto);
                if a.icono.is_some() {
                    x.imagen = imagen;
                }
                if let Some(t) = a.texto {
                    x.texto = t;
                }
            }
            _ => return false,
        }
        true
    });
    if hecho {
        if a.orden == tareas::PONER {
            let fijo = a_la_vista(ventana);
            con(|v| v.iter_mut().filter(|i| i.ventana == ventana && i.id == a.id).for_each(|i| i.fijo = fijo));
        }
        let (v, m) = AVISAR.get();
        unsafe {
            let _ = PostMessageW(Some(HWND(v as *mut _)), m, WPARAM(0), LPARAM(0));
        }
    }
    hecho
}

fn donde(b: &[u8]) -> Option<LRESULT> {
    let n = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let (que, ventana, id) = (n(4)?, n(12)? as i32 as isize, n(16)?);
    let guid: Option<[u8; 16]> = b.get(20..36).and_then(|g| g.try_into().ok()).filter(|g| *g != [0; 16]);
    let r = con(|v| v.iter().find(|i| if guid.is_some() { i.guid == guid } else { i.ventana == ventana && i.id == id }).map(|i| i.sitio))?;
    let junto = |a: i32, b: i32| LRESULT((a as u16 as isize) | (b as u16 as isize) << 16);
    match que {
        _ if r.w == 0 => None,
        1 => Some(junto(r.x, r.y)),
        2 => Some(junto(r.w, r.h)),
        _ => None,
    }
}

fn a_la_vista(ventana: isize) -> bool {
    let mut si = false;
    en_su_ajuste(ventana, |k, clave| unsafe {
        let (mut p, mut m) = (0u32, 4u32);
        si |= RegGetValueW(k, clave, w!("IsPromoted"), RRF_RT_REG_DWORD, None, Some(&mut p as *mut _ as *mut _), Some(&mut m)).is_ok() && p != 0;
    });
    si
}

pub fn dejar(i: &Icono, fijo: bool) {
    en_su_ajuste(i.ventana, |k, clave| unsafe {
        let _ = RegSetKeyValueW(k, clave, w!("IsPromoted"), REG_DWORD.0, Some(&(fijo as u32) as *const _ as *const _), 4);
    });
    let mut pid = 0;
    let de = |v: isize, p: &mut u32| unsafe { GetWindowThreadProcessId(HWND(v as *mut _), Some(p)) };
    de(i.ventana, &mut pid);
    con(|v| {
        for x in v.iter_mut() {
            let mut suyo = 0;
            de(x.ventana, &mut suyo);
            if suyo == pid {
                x.fijo = fijo;
            }
        }
    });
}

fn en_su_ajuste(ventana: isize, mut f: impl FnMut(HKEY, PCWSTR)) {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(HWND(ventana as *mut _), Some(&mut pid));
        let nombre = |r: &str| r.rsplit('\\').next().unwrap_or_default().to_lowercase();
        let exe = nombre(&super::dock::archivo_de(pid));
        let mut k = HKEY::default();
        if exe.is_empty() || RegOpenKeyExW(HKEY_CURRENT_USER, w!("Control Panel\\NotifyIconSettings"), None, KEY_READ | KEY_WRITE, &mut k).is_err() {
            return;
        }
        for i in 0.. {
            let (mut b, mut n) = ([0u16; 64], 64);
            if RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let clave = PCWSTR(b.as_ptr());
            let (mut r, mut n) = ([0u16; 520], 1040u32);
            if RegGetValueW(k, clave, w!("ExecutablePath"), RRF_RT_REG_SZ, None, Some(r.as_mut_ptr().cast()), Some(&mut n)).is_ok() && nombre(&de_z(&r)) == exe {
                f(k, clave);
            }
        }
        let _ = RegCloseKey(k);
    }
}

pub fn raton(i: &Icono, m: u32) {
    let p = super::util::cursor();
    let (h, nueva) = (HWND(i.ventana as *mut _), i.version >= 4);
    let mandar = |e: u32| unsafe {
        let (wp, lp) = if nueva { ((p.x as u16 as usize) | (p.y as u16 as usize) << 16, (e as isize & 0xFFFF) | (i.id as isize) << 16) } else { (i.id as usize, e as isize) };
        let _ = SendNotifyMessageW(h, i.mensaje, WPARAM(wp), LPARAM(lp));
    };
    if m != WM_MOUSEMOVE {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
        }
    }
    mandar(m);
    if i.version >= 3 {
        match m {
            WM_LBUTTONUP => mandar(NIN_SELECT),
            WM_RBUTTONUP => mandar(WM_CONTEXTMENU),
            _ => {}
        }
    }
}

