//! Low level keyboard hook for the Windows key, Caps Lock and Num Lock. No key is stored, and it pauses in full screen.

use super::emergente::{en_juego, no_molestar};
use super::App;
use crate::tecla::Tecla;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Sending a shortcut with an unused key stops Windows from opening Start.
pub const ATAJO: i32 = 6;
const NINGUNA: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
const NUESTRA: usize = 0x4465_736B;
/// Sent while the Windows key is still down, so Windows never takes it as pressed alone.
const TAPA: VIRTUAL_KEY = VIRTUAL_KEY(0xFF);
const M_TAPAR: u32 = WM_APP + 1;

static MENU: AtomicBool = AtomicBool::new(false);
static BLOQUEOS: AtomicBool = AtomicBool::new(false);
static QUIEN: AtomicIsize = AtomicIsize::new(0);

/// For the report and for `colada`: when we last sent the Windows key, when the hook last saw it and how many times.
static ENVIADA: AtomicU64 = AtomicU64::new(0);
static VISTA: AtomicU64 = AtomicU64::new(0);
static VECES: AtomicU32 = AtomicU32::new(0);
static CAMBIADA: AtomicU64 = AtomicU64::new(0);
static ANTES: AtomicIsize = AtomicIsize::new(0);
static COLADAS: Mutex<(u32, String)> = Mutex::new((0, String::new()));

/// The last steps around the Windows key, for the report. Program file names only.
static PASOS: Mutex<VecDeque<(u64, String)>> = Mutex::new(VecDeque::new());

pub fn paso(que: impl Into<String>) {
    let mut p = PASOS.lock().unwrap_or_else(|e| e.into_inner());
    if p.len() >= 60 {
        p.pop_front();
    }
    p.push_back((ahora(), que.into()));
}

pub fn pasos() -> String {
    let p = PASOS.lock().unwrap_or_else(|e| e.into_inner());
    let mut antes = p.front().map_or(0, |x| x.0);
    p.iter().map(|(t, q)| format!("  +{} ms {q}\r\n", t - std::mem::replace(&mut antes, *t))).collect()
}

fn ahora() -> u64 {
    unsafe { GetTickCount64() }
}

pub fn informe() -> String {
    let c = COLADAS.lock().unwrap_or_else(|e| e.into_inner());
    let ultima = if c.0 > 0 { format!("; la última, {}", c.1) } else { String::new() };
    format!("vista {} veces, y {} abrió el menú de Windows{ultima}", VECES.load(Ordering::Relaxed), c.0)
}

thread_local!(static TECLA: RefCell<Tecla> = RefCell::default());

pub struct TeclaWindows {
    menu: bool,
    hilo: u32,
    marca: PathBuf,
}

impl Drop for TeclaWindows {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.marca);
        unsafe {
            let _ = PostThreadMessageW(self.hilo, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

impl TeclaWindows {
    pub fn abre_menu(&self) -> bool {
        self.menu
    }
}

impl App {
    /// Windows doesn't let us see the key while a program running as administrator is in front, and its own menu opens.
    /// With our taskbar on, nothing else opens that menu, so ours takes its place.
    pub fn tecla_colada(&mut self, h: HWND) {
        let antes = HWND(ANTES.swap(h.0 as isize, Ordering::Relaxed) as *mut _);
        let hace = |t: &AtomicU64| ahora().saturating_sub(t.load(Ordering::Relaxed));
        let nombre = |h: HWND| super::renovar::ruta_de(h).rsplit('\\').next().unwrap_or_default().to_lowercase();
        if hace(&VISTA) < 3000 || hace(&CAMBIADA) < 3000 {
            paso(format!("delante: {} ({})", nombre(h), super::escritorio::clase(h)));
        }
        let nuestra = self.tareas.puesta() && self.cfg.inicio_propio() && self.tecla.as_ref().is_some_and(|t| t.menu);
        if !nuestra || hace(&ENVIADA) < 1500 || hace(&CAMBIADA) < 1000 || en_juego() {
            return;
        }
        if nombre(h) != "startmenuexperiencehost.exe" {
            return;
        }
        CAMBIADA.store(ahora(), Ordering::Relaxed);
        let mut c = COLADAS.lock().unwrap_or_else(|e| e.into_inner());
        *c = (c.0 + 1, format!("desde «{}», el gancho la vio hace {} ms, en pausa: {}", nombre(antes), hace(&VISTA), no_molestar()));
        drop(c);
        // Both can open at once. The shortcut would close ours instead of opening it.
        self.inicio_cerrar();
        paso("sale el de Windows: se cambia");
        unsafe { con_windows(Some(NINGUNA.0 as u8)) };
    }

    pub fn tecla_al_dia(&mut self) {
        if self.cfg.inicio.activo != self.inicio.listo() && !std::mem::replace(&mut self.inicio.previsto, true) {
            unsafe { SetTimer(Some(self.hwnd), super::T_INICIO, 2500, None) };
        }
        let quiere = self.cfg.tecla_propia() && !self.inicio.sin_tecla;
        let bloqueos = self.cfg.emergente.avisos.teclas;
        QUIEN.store(self.hwnd.0 as isize, Ordering::Relaxed);
        BLOQUEOS.store(bloqueos, Ordering::Relaxed);
        let menu = self.tecla.as_ref().is_some_and(|t| t.menu);
        if quiere == menu && (quiere || bloqueos) == self.tecla.is_some() {
            return;
        }
        if menu && !quiere {
            MENU.store(false, Ordering::Relaxed);
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), ATAJO);
            }
            self.tecla.iter_mut().for_each(|t| t.menu = false);
        }
        if !quiere && !bloqueos {
            self.tecla = None;
            return;
        }
        if self.tecla.is_some() && !quiere {
            return;
        }
        let marca = self.dir.join("tecla-en-prueba");
        if marca.exists() {
            let _ = std::fs::remove_file(&marca);
            self.inicio.sin_tecla = true;
            self.cfg.emergente.avisos.teclas = false;
            BLOQUEOS.store(false, Ordering::Relaxed);
            self.guardar_pronto();
            return;
        }
        let puesto = quiere && unsafe { RegisterHotKey(Some(self.hwnd), ATAJO, MOD_WIN | MOD_NOREPEAT, NINGUNA.0 as u32) }.is_ok();
        if quiere && !puesto {
            self.inicio.sin_tecla = true;
            if !bloqueos {
                return;
            }
        }
        MENU.store(puesto, Ordering::Relaxed);
        if let Some(t) = &mut self.tecla {
            t.menu = puesto;
            return;
        }
        let _ = std::fs::write(&marca, "");
        let (tx, rx) = std::sync::mpsc::channel();
        let suya = marca.clone();
        std::thread::spawn(move || unsafe {
            let _ = PeekMessageW(&mut MSG::default(), None, WM_USER, WM_USER, PM_NOREMOVE);
            let _ = tx.send(GetCurrentThreadId());
            bucle(suya);
        });
        self.tecla = rx.recv().ok().map(|hilo| TeclaWindows { menu: puesto, hilo, marca });
    }
}

unsafe fn poner() -> Option<HHOOK> {
    let m = GetModuleHandleW(None).ok()?;
    SetWindowsHookExW(WH_KEYBOARD_LL, Some(gancho), Some(m.into()), 0).ok()
}

fn abajo_ya() -> bool {
    [VK_LWIN, VK_RWIN].iter().any(|v| unsafe { GetAsyncKeyState(v.0 as i32) } < 0)
}

unsafe fn bucle(marca: PathBuf) {
    let mut puesto: Option<(HHOOK, Instant)> = None;
    let mut marca = Some((marca, Instant::now()));
    let reloj = SetTimer(None, 0, 1500, None);
    loop {
        let calla = no_molestar();
        if !abajo_ya() && puesto.is_some_and(|(_, t)| calla || t.elapsed() > Duration::from_secs(60)) {
            if let Some((g, _)) = puesto.take() {
                let _ = UnhookWindowsHookEx(g);
            }
            if calla {
                paso("gancho en pausa");
            }
        }
        if puesto.is_none() && !calla {
            puesto = poner().map(|g| (g, Instant::now()));
        }
        if marca.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(10)) {
            let _ = marca.take().map(|(m, _)| std::fs::remove_file(m));
        }
        let mut m = MSG::default();
        if !GetMessageW(&mut m, None, 0, 0).as_bool() {
            break;
        }
        if m.message == M_TAPAR && abajo_ya() {
            SendInput(&[una(TAPA, KEYBD_EVENT_FLAGS(0)), una(TAPA, KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32);
        }
    }
    let _ = KillTimer(None, reloj);
    if let Some((g, _)) = puesto {
        let _ = UnhookWindowsHookEx(g);
    }
}

unsafe extern "system" fn gancho(n: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if n == HC_ACTION as i32 {
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != NUESTRA && tecla(k, matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN)) {
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, n, wp, lp)
}

unsafe fn tecla(k: &KBDLLHOOKSTRUCT, baja: bool) -> bool {
    let vk = VIRTUAL_KEY(k.vkCode as u16);
    let pulsada = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
    TECLA.with_borrow_mut(|t| {
        if vk != VK_LWIN && vk != VK_RWIN {
            if !baja && [VK_CAPITAL, VK_NUMLOCK].contains(&vk) && BLOQUEOS.load(Ordering::Relaxed) {
                let dato = (vk == VK_NUMLOCK) as isize * 2 + (GetKeyState(vk.0 as i32) & 1) as isize;
                let _ = PostMessageW(Some(HWND(QUIEN.load(Ordering::Relaxed) as *mut _)), super::M_AVISO, WPARAM(super::avisos::DE_TECLA), LPARAM(dato));
            }
            if baja {
                t.otra();
            }
            return false;
        }
        VISTA.store(ahora(), Ordering::Relaxed);
        VECES.fetch_add(!baja as u32, Ordering::Relaxed);
        let raton = [VK_LBUTTON, VK_RBUTTON].into_iter().any(pulsada);
        if baja {
            let ya = pulsada(vk);
            t.baja(ya, [VK_CONTROL, VK_SHIFT, VK_MENU].into_iter().any(pulsada), raton);
            if !ya {
                paso("tecla abajo");
                if MENU.load(Ordering::Relaxed) {
                    let _ = PostThreadMessageW(GetCurrentThreadId(), M_TAPAR, WPARAM(0), LPARAM(0));
                }
            }
            return false;
        }
        let (sola, menu) = (t.sube(raton), MENU.load(Ordering::Relaxed));
        let va = sola && menu && mandar(vk);
        paso(format!("tecla arriba: sola {sola}, menú {menu}, ratón {raton}, enviada {va}, {} ms de retraso", (ahora() as u32).wrapping_sub(k.time)));
        va
    })
}

pub unsafe fn de_windows(derecho: bool) {
    con_windows(derecho.then_some(b'X'));
}

pub unsafe fn con_windows(letra: Option<u8>) {
    ENVIADA.store(ahora(), Ordering::Relaxed);
    let (baja, sube) = (KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP);
    let mut v = vec![una(VK_LWIN, baja | KEYEVENTF_EXTENDEDKEY)];
    if let Some(x) = letra.map(|l| VIRTUAL_KEY(l as u16)) {
        v.extend([una(x, baja), una(x, sube)]);
    }
    v.push(una(VK_LWIN, sube | KEYEVENTF_EXTENDEDKEY));
    SendInput(&v, size_of::<INPUT>() as i32);
}

fn una(vk: VIRTUAL_KEY, f: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: f, dwExtraInfo: NUESTRA, ..Default::default() } } }
}

unsafe fn mandar(windows: VIRTUAL_KEY) -> bool {
    let v = [una(NINGUNA, KEYBD_EVENT_FLAGS(0)), una(NINGUNA, KEYEVENTF_KEYUP), una(windows, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)];
    SendInput(&v, size_of::<INPUT>() as i32) == v.len() as u32
}
