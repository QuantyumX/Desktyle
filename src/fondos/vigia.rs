//! Watchdog: ends the module if it hangs, since its window lives inside the desktop's.

use super::registro::apuntar;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering::Relaxed};
use std::time::Duration;
use windows::Win32::System::Threading::*;

pub const COLGADO: u32 = 5;
const SEGUNDOS: u32 = 12;

static LATIDO: AtomicU32 = AtomicU32::new(0);
static PASO: AtomicPtr<&'static str> = AtomicPtr::new(std::ptr::null_mut());

pub fn paso(que: &'static &'static str) {
    PASO.store(que as *const _ as *mut _, Relaxed);
    LATIDO.fetch_add(1, Relaxed);
}

pub fn vigilar() {
    std::thread::spawn(|| {
        let (mut antes, mut parado) = (LATIDO.load(Relaxed), 0);
        while parado < SEGUNDOS {
            std::thread::sleep(Duration::from_secs(1));
            let ahora = LATIDO.load(Relaxed);
            parado = if ahora == antes { parado + 1 } else { 0 };
            antes = ahora;
        }
        let que = unsafe { PASO.load(Relaxed).as_ref() }.copied().unwrap_or("nada");
        apuntar(format!("Colgado en: {que}"));
        unsafe {
            let _ = TerminateProcess(GetCurrentProcess(), COLGADO);
        }
    });
}
