//! Desktyle's side of the advanced mode: loads the module into Explorer and watches it.

use super::barra::{clasica, de_windows, marco_de};
use super::{renovar, App, M_DENTRO};
use crate::color::Color;
use crate::geometria::esc;
use crate::lienzo::Imagen;
use crate::modelo::BotonInicio;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{s, w, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLSID: GUID = GUID::from_u128(0x5d1f0c52_7a3e_4c0b_9a55_2f6b1f0e7d11);
const M_PEDIR: u32 = WM_APP + 1;
const SIN_DIBUJO: usize = 1;
pub const CON_IMAGEN: usize = 2;
pub const SIN_BOTON: usize = 4;
const NO_ENCONTRADO: HRESULT = HRESULT(0x8007_0490_u32 as i32);

type Pedido = (BotonInicio, Color);

static HECHO: AtomicUsize = AtomicUsize::new(0);
static ESTADO: Mutex<String> = Mutex::new(String::new());

pub fn hecho() -> usize {
    HECHO.load(Ordering::Relaxed)
}

pub fn informe() -> String {
    ESTADO.lock().map(|e| e.clone()).ok().filter(|e| !e.is_empty()).unwrap_or_else(|| "apagado".into())
}

fn decir(t: String) {
    if let Ok(mut e) = ESTADO.lock() {
        *e = t;
    }
}

/// A loaded module can't be replaced, so each version has its own number.
fn modulo() -> Option<(u32, PathBuf)> {
    let c = std::env::current_exe().ok()?.parent()?.join("modulos");
    let numero = |p: &Path| p.file_name()?.to_str()?.strip_prefix("dentro-")?.strip_suffix(".dll")?.parse().ok();
    std::fs::read_dir(c).ok()?.flatten().filter_map(|e| Some((numero(&e.path())?, e.path()))).max()
}

pub fn posible() -> bool {
    modulo().is_some() && de_windows().is_some_and(|b| !clasica(b))
}

fn carpeta() -> Option<PathBuf> {
    let c = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Desktyle");
    std::fs::create_dir_all(&c).ok()?;
    Some(c)
}

pub struct Dentro {
    pedido: Pedido,
    manda: Sender<Pedido>,
}

impl App {
    pub fn dentro_al_dia(&mut self) {
        let b = &self.cfg.barra.boton;
        if !b.activo || !b.avanzado || super::tareas::ventana().is_some() {
            self.dentro = None;
            return;
        }
        let pedido = (b.clone(), if b.del_tema { self.cfg.estilo.acento.toque() } else { b.color });
        if let Some(d) = &mut self.dentro {
            if d.pedido != pedido {
                let _ = d.manda.send(pedido.clone());
                d.pedido = pedido;
            }
            return;
        }
        let Some(c) = carpeta() else { return };
        let marca = c.join("dentro-en-prueba");
        if marca.exists() {
            let _ = std::fs::remove_file(&marca);
            self.dentro_fallo();
            return;
        }
        let (manda, recibe) = channel();
        let (ventana, primero) = (self.hwnd.0 as isize, pedido.clone());
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                bucle(primero, recibe, HWND(ventana as *mut _), &c, &marca);
            }
            HECHO.store(0, Ordering::Relaxed);
        });
        self.dentro = Some(Dentro { pedido, manda });
    }

    pub fn dentro_fallo(&mut self) {
        self.cfg.barra.boton.avanzado = false;
        self.dentro = None;
        self.guardar_pronto();
        decir("apagado solo: el Explorador se cerró al empezar".into());
        self.globo("El modo avanzado se ha apagado", crate::idioma::t("La barra de Windows se cerró al encenderlo. Todo lo demás sigue igual."));
    }
}

fn clase(n: u32) -> HSTRING {
    HSTRING::from(format!("DesktyleDentro{n}"))
}

unsafe fn ventanas(n: u32) -> Vec<HWND> {
    let (mut v, mut h) = (vec![], None);
    while let Ok(x) = FindWindowExW(Some(HWND_MESSAGE), h, &clase(n), PCWSTR::null()) {
        v.push(x);
        h = Some(x);
        if v.len() > 16 {
            break;
        }
    }
    v
}

unsafe fn pedir(n: u32, que: usize, dueno: HWND) -> usize {
    let mut todo = None;
    for h in ventanas(n) {
        let mut r = 0;
        if SendMessageTimeoutW(h, M_PEDIR, WPARAM(que), LPARAM(dueno.0 as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut r)).0 != 0 {
            todo = Some(todo.unwrap_or(0) | r);
        }
    }
    todo.unwrap_or(0) & que
}

unsafe fn cargar(pid: u32, dll: &Path, datos: &Path) -> HRESULT {
    type Inicia = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;
    let Ok(m) = LoadLibraryExW(w!("Windows.UI.Xaml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return HRESULT::from_win32(126) };
    let Some(f) = GetProcAddress(m, s!("InitializeXamlDiagnosticsEx")) else { return HRESULT::from_win32(127) };
    let f: Inicia = std::mem::transmute(f);
    let (dll, datos) = (HSTRING::from(dll), HSTRING::from(datos));
    let mut r = NO_ENCONTRADO;
    for n in 1..=30 {
        let punto = HSTRING::from(format!("VisualDiagConnection{n}"));
        r = f(PCWSTR(punto.as_ptr()), pid, PCWSTR::null(), PCWSTR(dll.as_ptr()), CLSID, PCWSTR(datos.as_ptr()));
        if r != NO_ENCONTRADO {
            break;
        }
    }
    r
}

fn dejar_icono(p: &Pedido, escala: f32, c: &Path, antes: &mut String) -> bool {
    let Some(i) = super::boton::icono(p, esc(p.0.tamano, escala)) else { return false };
    let png = png(&i);
    let archivo = c.join(format!("inicio-{:08x}.png", crate::zip::crc(&png)));
    let texto = format!("{}\nfile:///{}", p.0.tamano, archivo.to_string_lossy().replace('\\', "/").replace(' ', "%20"));
    if *antes == texto {
        return false;
    }
    for v in std::fs::read_dir(c).into_iter().flatten().flatten() {
        if v.file_name().to_string_lossy().starts_with("inicio-") {
            let _ = std::fs::remove_file(v.path());
        }
    }
    let _ = std::fs::write(&archivo, png);
    let _ = std::fs::write(c.join("dentro-icono.txt"), &texto);
    *antes = texto;
    true
}

fn png(i: &Imagen) -> Vec<u8> {
    let mut crudo = Vec::with_capacity((i.w * i.h * 4 + i.h) as usize);
    for fila in i.px.chunks(i.w.max(1) as usize) {
        crudo.push(0);
        for p in fila {
            let a = p >> 24;
            let de = |d: u32| if a == 0 { 0 } else { ((p >> d & 255) * 255 / a).min(255) as u8 };
            crudo.extend([de(16), de(8), de(0), a as u8]);
        }
    }
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut trozo = |tipo: &[u8], d: &[u8]| {
        let junto = [tipo, d].concat();
        v.extend((d.len() as u32).to_be_bytes());
        v.extend(&junto);
        v.extend(crate::zip::crc(&junto).to_be_bytes());
    };
    let cabeza = [&(i.w as u32).to_be_bytes()[..], &(i.h as u32).to_be_bytes()[..], &[8, 6, 0, 0, 0]].concat();
    trozo(b"IHDR", &cabeza);
    trozo(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&crudo, 6));
    trozo(b"IEND", &[]);
    v
}

unsafe fn bucle(mut pedido: Pedido, recibe: Receiver<Pedido>, ventana: HWND, c: &Path, marca: &Path) {
    let Some((numero, dll)) = modulo() else {
        decir("falta el módulo".into());
        return;
    };
    let _ = std::fs::remove_file(c.join("dentro.log"));
    let mut icono = String::new();
    let mut cargado: Option<(u32, Instant, HRESULT)> = None;
    let mut puestas = vec![];
    let mut pedido_a_las: Option<Instant> = None;
    let mut copiado = 0;
    loop {
        match recibe.recv_timeout(Duration::from_millis(700)) {
            Ok(p) => (pedido, pedido_a_las) = (p, None),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        let barra = de_windows();
        let mut pid = 0;
        if let Some(b) = barra {
            GetWindowThreadProcessId(b, Some(&mut pid));
        }
        if let Some((p, t, _)) = cargado {
            if p != pid && t.elapsed() < Duration::from_secs(20) {
                let _ = std::fs::remove_file(marca);
                HECHO.store(0, Ordering::Relaxed);
                let _ = PostMessageW(Some(ventana), M_DENTRO, WPARAM(0), LPARAM(0));
                return;
            }
            if t.elapsed() > Duration::from_secs(20) && marca.exists() {
                let _ = std::fs::remove_file(marca);
            }
        }
        let lista = barra.filter(|b| !clasica(*b) && IsWindowVisible(*b).as_bool() && marco_de(*b).h > 8);
        let Some(barra) = lista else {
            HECHO.store(0, Ordering::Relaxed);
            decir("esperando a la barra de Windows 11".into());
            continue;
        };
        let suyas = ventanas(numero);
        if suyas.is_empty() {
            HECHO.store(0, Ordering::Relaxed);
            if cargado.is_none_or(|c| c.0 != pid) {
                let _ = std::fs::write(marca, "");
                let r = cargar(pid, &dll, c);
                cargado = Some((pid, Instant::now(), r));
            }
            decir(format!("cargado ({:08X}), sin contestar", cargado.map_or(0, |c| c.2 .0)));
        } else {
            let escala = GetDpiForWindow(barra).max(96) as f32 / 96.;
            let cambia = dejar_icono(&pedido, escala, c, &mut icono);
            if cambia || suyas != puestas || pedido_a_las.is_none_or(|t| t.elapsed() > Duration::from_secs(5) && hecho() == 0) {
                let que = if pedido.0.izquierda { SIN_BOTON } else { SIN_DIBUJO | CON_IMAGEN };
                let r = pedir(numero, que, ventana);
                HECHO.store(r, Ordering::Relaxed);
                (puestas, pedido_a_las) = (suyas, Some(Instant::now()));
                decir(format!("módulo {numero}, pide {que} y sale {r}"));
            }
        }
        let log = c.join("dentro.log");
        let mide = std::fs::metadata(&log).map_or(0, |m| m.len());
        if mide != copiado {
            copiado = mide;
            if let Some(d) = renovar::carpeta() {
                let _ = std::fs::copy(&log, d.with_file_name("dentro.txt"));
            }
        }
    }
    pedir(numero, 0, ventana);
    let _ = std::fs::remove_file(marca);
    decir("apagado".into());
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_png_vuelve_igual() {
        let i = Imagen { w: 2, h: 1, px: vec![0xFF10_2030, 0x8040_0000] };
        let b = png(&i);
        assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&b[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
        let largo = u32::from_be_bytes(b[33..37].try_into().unwrap()) as usize;
        let d = miniz_oxide::inflate::decompress_to_vec_zlib(&b[41..41 + largo]).unwrap();
        assert_eq!(d, [0, 0x10, 0x20, 0x30, 255, 127, 0, 0, 128]);
    }
}
