//! Animation clock synced with DWM. `SetTimer` works in 15.6 ms steps.

use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_TIMER};

struct Pedido {
    ventana: isize,
    id: usize,
    avisado: Option<Instant>,
}

struct Estado {
    pedidos: Vec<Pedido>,
    vivo: bool,
    cuadros: u32,
    perdidos: u32,
    ms: f32,
}

static ESTADO: Mutex<Estado> = Mutex::new(Estado { pedidos: vec![], vivo: false, cuadros: 0, perdidos: 0, ms: 0. });
static HAY: Condvar = Condvar::new();
const OLVIDO: Duration = Duration::from_millis(100);

pub fn poner(h: HWND, id: usize) {
    let Ok(mut e) = ESTADO.lock() else { return };
    if e.pedidos.iter().any(|p| (p.ventana, p.id) == (h.0 as isize, id)) {
        return;
    }
    e.pedidos.push(Pedido { ventana: h.0 as isize, id, avisado: None });
    if !e.vivo {
        e.vivo = std::thread::Builder::new().stack_size(64 << 10).spawn(marcar).is_ok();
    }
    HAY.notify_one();
}

pub fn quitar(h: HWND, id: usize) {
    if let Ok(mut e) = ESTADO.lock() {
        e.pedidos.retain(|p| (p.ventana, p.id) != (h.0 as isize, id));
    }
}

pub fn visto(h: HWND, id: usize) {
    if let Ok(mut e) = ESTADO.lock() {
        e.pedidos.iter_mut().filter(|p| (p.ventana, p.id) == (h.0 as isize, id)).for_each(|p| p.avisado = None);
    }
}

pub fn informe() -> String {
    ESTADO.lock().map_or(String::new(), |e| format!("{} cuadros, uno cada {:.1} ms, {} perdidos", e.cuadros, e.ms / e.cuadros.max(1) as f32, e.perdidos))
}

fn marcar() {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    }
    loop {
        {
            let Ok(e) = ESTADO.lock() else { return };
            let Ok((mut e, r)) = HAY.wait_timeout_while(e, Duration::from_secs(2), |e| e.pedidos.is_empty()) else { return };
            if r.timed_out() && e.pedidos.is_empty() {
                e.vivo = false;
                return;
            }
        }
        let antes = Instant::now();
        let ok = unsafe { DwmFlush() }.is_ok();
        if !ok || antes.elapsed() < Duration::from_millis(1) {
            std::thread::sleep(Duration::from_millis(8));
        }
        let Ok(mut e) = ESTADO.lock() else { return };
        if !e.pedidos.is_empty() {
            e.cuadros += 1;
            e.ms += antes.elapsed().as_secs_f32() * 1000.;
            e.perdidos += e.pedidos.iter().any(|p| p.avisado.is_some()) as u32;
        }
        e.pedidos.retain_mut(|p| {
            if p.avisado.is_some_and(|t| t.elapsed() < OLVIDO) {
                return true;
            }
            p.avisado = Some(Instant::now());
            unsafe { PostMessageW(Some(HWND(p.ventana as *mut _)), WM_TIMER, WPARAM(p.id), LPARAM(0)) }.is_ok()
        });
    }
}
