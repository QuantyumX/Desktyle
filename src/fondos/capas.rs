//! Since Windows 11 24H2 icons and wallpaper are layers of one window. Tries placements until the wallpaper is really visible.

use super::registro::{apuntar, clase};
use super::vigia::paso;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const MUESTRA: u32 = 0xFF1E_5A78;

struct Aspecto {
    visible: bool,
    opaca: bool,
}

impl Aspecto {
    unsafe fn de(h: HWND) -> Aspecto {
        let (mut color, mut alfa, mut que) = (COLORREF(0), 255, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
        let hay = GetLayeredWindowAttributes(h, Some(&mut color), Some(&mut alfa), Some(&mut que)).is_ok();
        Aspecto { visible: GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0, opaca: !(hay && que.contains(LWA_ALPHA) && alfa == 0) }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Visto {
    Si,
    No,
    Tapado,
}

pub struct Capas {
    vista: HWND,
    /// Above the icon layer. Used when icons are hidden; clicks go through.
    pub encima: bool,
    con_iconos: bool,
}

pub unsafe fn iconos_a_la_vista() -> bool {
    let lista = FindWindowW(w!("Progman"), PCWSTR::null()).ok().and_then(|p| hija(p, w!("SHELLDLL_DefView"))).and_then(|v| hija(v, w!("SysListView32")));
    lista.is_some_and(|l| {
        let a = Aspecto::de(l);
        a.visible && a.opaca
    })
}

unsafe fn hija(p: HWND, c: PCWSTR) -> Option<HWND> {
    FindWindowExW(Some(p), None, c, PCWSTR::null()).ok()
}

unsafe fn libres(r: &RECT) -> Vec<POINT> {
    let (nx, ny) = (12, 8);
    let punto = |i: i32| POINT { x: r.left + (r.right - r.left) * (i % nx * 2 + 1) / (nx * 2), y: r.top + (r.bottom - r.top) * (i / nx * 2 + 1) / (ny * 2) };
    (0..nx * ny).map(punto).filter(|p| clase(GetAncestor(WindowFromPoint(*p), GA_ROOT)) == "Progman").collect()
}

unsafe fn aciertos(puntos: &[POINT]) -> (usize, u32) {
    let dc = GetDC(None);
    let (mut n, mut otro) = (0, 0);
    for p in puntos {
        let c = GetPixel(dc, p.x, p.y).0;
        let lejos = [(c & 255, MUESTRA >> 16 & 255), (c >> 8 & 255, MUESTRA >> 8 & 255), (c >> 16 & 255, MUESTRA & 255)].iter().any(|(a, b)| a.abs_diff(*b) > 24);
        if lejos {
            otro = c;
        } else {
            n += 1;
        }
    }
    ReleaseDC(None, dc);
    (n, otro)
}

unsafe fn esperar(ms: u64) {
    let fin = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < fin {
        paso(&"probar las capas");
        let mut m = MSG::default();
        for _ in 0..50 {
            if !PeekMessageW(&mut m, None, WM_PAINT, WM_PAINT, PM_REMOVE).as_bool() {
                break;
            }
            DispatchMessageW(&m);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn version() -> String {
    let leer = |n: PCWSTR, que| unsafe {
        let mut b = [0u8; 64];
        let mut t = 64;
        let ok = RegGetValueW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), n, que, None, Some(b.as_mut_ptr().cast()), Some(&mut t)).is_ok();
        (ok, b)
    };
    let (_, b) = leer(w!("CurrentBuild"), RRF_RT_REG_SZ);
    let c: String = b.chunks(2).map_while(|c| (c[0] != 0).then_some(c[0] as char)).collect();
    let (_, r) = leer(w!("UBR"), RRF_RT_REG_DWORD);
    format!("{c}.{}", u32::from_le_bytes([r[0], r[1], r[2], r[3]]))
}

pub unsafe fn se_puede(r: &RECT) -> bool {
    libres(r).len() >= 8
}

impl Capas {
    pub unsafe fn nuevas(encima: bool) -> Option<Capas> {
        let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok()?;
        let con_iconos = iconos_a_la_vista();
        Some(Capas { vista: hija(progman, w!("SHELLDLL_DefView"))?, encima: encima && !con_iconos, con_iconos })
    }

    unsafe fn colocar(&self, nuestra: HWND) {
        let tras = if self.encima { HWND_TOP } else { self.vista };
        let _ = SetWindowPos(nuestra, Some(tras), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }

    pub unsafe fn probar(&mut self, nuestra: HWND, r: &RECT, mut pintar: impl FnMut()) -> Visto {
        for encima in [false, true] {
            if encima && self.con_iconos {
                break;
            }
            self.encima = encima;
            self.colocar(nuestra);
            for _ in 0..2 {
                pintar();
                esperar(300);
            }
            let puntos = libres(r);
            let (n, otro) = aciertos(&puntos);
            apuntar(format!("  Encima de los iconos: {encima}, se ve en {n} de {}, otro {otro:06X}", puntos.len()));
            if puntos.len() < 8 {
                self.encima = false;
                self.colocar(nuestra);
                return Visto::Tapado;
            }
            if n * 10 >= puntos.len() * 8 {
                return Visto::Si;
            }
        }
        self.encima = false;
        self.colocar(nuestra);
        Visto::No
    }

    pub unsafe fn mantener(&mut self, nuestras: impl Iterator<Item = HWND>) -> bool {
        let vale = iconos_a_la_vista() == self.con_iconos;
        let mover = self.encima && !vale;
        self.encima &= vale;
        for h in nuestras {
            let mut debajo = false;
            let mut v = GetWindow(h, GW_HWNDPREV);
            while let Ok(x) = v {
                debajo |= x == self.vista;
                v = GetWindow(x, GW_HWNDPREV);
            }
            if mover || debajo == self.encima {
                self.colocar(h);
            }
        }
        vale
    }
}
