//! Dark or light mode for windows, text boxes and menus.

use crate::modelo::Modo;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use windows::core::{w, PCSTR, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

const CLAVE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

static OSCURO: AtomicBool = AtomicBool::new(true);
static EN_MENUS: AtomicU8 = AtomicU8::new(2);

pub fn oscuro() -> bool {
    OSCURO.load(Ordering::Relaxed)
}

fn windows_oscuro() -> bool {
    dato(w!("AppsUseLightTheme")) == Some(0)
}

pub fn barra_clara() -> bool {
    dato(w!("SystemUsesLightTheme")) == Some(1)
}

/// None when programs and the taskbar don't match.
pub fn de_windows() -> Option<bool> {
    (windows_oscuro() != barra_clara()).then(windows_oscuro)
}

/// The same two values that Windows' Settings writes, and the notice that makes open programs follow.
pub fn poner_en_windows(oscuro: bool) {
    let v = (!oscuro as u32).to_le_bytes();
    unsafe {
        for n in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, CLAVE, n, REG_DWORD.0, Some(v.as_ptr().cast()), 4);
        }
    }
    // A program that doesn't answer would hold us up.
    std::thread::spawn(|| unsafe {
        let que = w!("ImmersiveColorSet");
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(que.0 as isize), SMTO_ABORTIFHUNG, 1000, None);
    });
}

fn dato(nombre: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, CLAVE, nombre, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n))
    };
    r.is_ok().then_some(v)
}

pub fn enfasis() -> Option<crate::color::Color> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)) };
    r.is_ok().then_some(crate::color::Color(v as u8, (v >> 8) as u8, (v >> 16) as u8))
}

pub fn aplicar(m: Modo) {
    let si = match m {
        Modo::Oscuro => true,
        Modo::Claro => false,
        Modo::Windows => windows_oscuro(),
    };
    OSCURO.store(si, Ordering::Relaxed);
    if EN_MENUS.swap(si as u8, Ordering::Relaxed) != si as u8 {
        unsafe { menus(si) };
    }
}

/// Undocumented uxtheme ordinals, available since Windows 10 1903.
unsafe fn menus(oscuro: bool) {
    let compilacion = || {
        let f = GetProcAddress(GetModuleHandleW(w!("ntdll.dll")).ok()?, windows::core::s!("RtlGetNtVersionNumbers"))?;
        let f: unsafe extern "system" fn(*mut u32, *mut u32, *mut u32) = std::mem::transmute(f);
        let (mut a, mut b, mut c) = (0, 0, 0);
        f(&mut a, &mut b, &mut c);
        Some(c & 0xFFFF)
    };
    if compilacion().is_none_or(|c| c < 18362) {
        return;
    }
    let Ok(m) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
    let ordinal = |n: usize| GetProcAddress(m, PCSTR(n as *const u8));
    if let (Some(preferir), Some(vaciar)) = (ordinal(135), ordinal(136)) {
        let preferir: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(preferir);
        let vaciar: unsafe extern "system" fn() = std::mem::transmute(vaciar);
        const FORZAR_OSCURO: i32 = 2;
        const FORZAR_CLARO: i32 = 3;
        preferir(if oscuro { FORZAR_OSCURO } else { FORZAR_CLARO });
        vaciar();
    }
}

pub fn barra(h: HWND) {
    let v = oscuro() as i32;
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &v as *const _ as *const _, 4);
    }
}
