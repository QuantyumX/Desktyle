//! Low level keyboard hook for the Windows key, Caps Lock and Num Lock. No key is stored, and it pauses in full screen.

use super::emergente::no_molestar;
use super::App;
use crate::tecla::Tecla;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Sending a shortcut with an unused key stops Windows from opening Start.
pub const ATAJO: i32 = 6;
const NINGUNA: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
const NUESTRA: usize = 0x4465_736B;

static MENU: AtomicBool = AtomicBool::new(false);
static BLOQUEOS: AtomicBool = AtomicBool::new(false);
static QUIEN: AtomicIsize = AtomicIsize::new(0);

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

unsafe fn bucle(marca: PathBuf) {
    let mut puesto: Option<(HHOOK, Instant)> = None;
    let mut marca = Some((marca, Instant::now()));
    let reloj = SetTimer(None, 0, 1500, None);
    loop {
        let calla = no_molestar();
        if puesto.is_some_and(|(_, t)| calla || t.elapsed() > Duration::from_secs(60)) {
            if let Some((g, _)) = puesto.take() {
                let _ = UnhookWindowsHookEx(g);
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
        let raton = [VK_LBUTTON, VK_RBUTTON].into_iter().any(pulsada);
        if baja {
            t.baja(pulsada(vk), [VK_CONTROL, VK_SHIFT, VK_MENU].into_iter().any(pulsada), raton);
            return false;
        }
        t.sube(raton) && MENU.load(Ordering::Relaxed) && mandar(vk)
    })
}

pub unsafe fn de_windows(derecho: bool) {
    con_windows(derecho.then_some(b'X'));
}

pub unsafe fn con_windows(letra: Option<u8>) {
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
