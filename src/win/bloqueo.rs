//! The picture of the lock and sign-in screens, set the way Windows documents.

use super::iconos::Iconos;
use super::ui::Ui;
use super::{archivos, con, escritorio};
use crate::color::Color;
use crate::geometria::Rect;
use crate::idioma::t;
use crate::lienzo::{Imagen, Lienzo};
use crate::modelo::Alineacion;
use std::sync::Mutex;
use windows::core::{Result, HSTRING};
use windows::Foundation::Uri;
use windows::Storage::{IStorageFile, StorageFile};
use windows::System::UserProfile::LockScreen;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::Shell::{PathCreateFromUrlW, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TIPOS: &str = "*.jpg;*.jpeg;*.jfif;*.png;*.bmp";

#[derive(Default, Clone, Copy, PartialEq)]
enum Estado {
    #[default]
    Nada,
    Poniendo,
    Puesta,
    Fallo(i32),
}

#[derive(Default)]
pub struct Bloqueo {
    mirado: bool,
    actual: Option<String>,
    nueva: Option<String>,
    estado: Estado,
    destacado: bool,
    sin_imagen: bool,
}

struct Recado {
    pedida: Option<String>,
    imagen: Option<String>,
    destacado: bool,
    sin_imagen: bool,
    estado: Estado,
}

static LLEGAN: Mutex<Vec<Recado>> = Mutex::new(vec![]);

pub enum Pide {
    Elegir,
    DelEscritorio,
    Ajustes,
}

fn ruta_de(u: &Uri) -> Option<String> {
    let (mut b, mut n) = ([0u16; 1024], 1024u32);
    let url = u.AbsoluteUri().ok()?;
    unsafe { PathCreateFromUrlW(&url, windows::core::PWSTR(b.as_mut_ptr()), &mut n, 0).ok()? };
    Some(super::util::de_z(&b)).filter(|r| std::path::Path::new(r).is_file())
}

/// Windows Spotlight changes the picture by itself every day.
fn destacado() -> bool {
    numero(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", "RotatingLockScreenEnabled") == 1
}

fn numero(raiz: HKEY, clave: &str, valor: &str) -> u32 {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(raiz, &HSTRING::from(clave), &HSTRING::from(valor), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)) };
    if r.is_ok() { v } else { 0 }
}

/// Whether the user or a policy keeps the picture off the sign-in screen. Windows shows it by default.
fn sesion_sin_imagen() -> bool {
    let suya = |sid: String| numero(HKEY_LOCAL_MACHINE, &format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\SystemProtectedUserData\\{sid}\\AnyoneRead\\LockScreen"), "HideLogonBackgroundImage") == 1;
    numero(HKEY_LOCAL_MACHINE, "SOFTWARE\\Policies\\Microsoft\\Windows\\System", "DisableLogonBackgroundImage") == 1 || sid().is_ok_and(suya)
}

fn sid() -> Result<String> {
    unsafe {
        let mut h = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut h)?;
        let (mut b, mut n) = ([0u64; 32], 0);
        let r = GetTokenInformation(h, TokenUser, Some(b.as_mut_ptr() as *mut _), size_of_val(&b) as u32, &mut n);
        let _ = CloseHandle(h);
        r?;
        let mut t = windows::core::PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut t)?;
        let s = t.to_string().unwrap_or_default();
        let _ = LocalFree(Some(HLOCAL(t.0 as *mut _)));
        Ok(s)
    }
}

fn cambiar(ruta: &str) -> Result<()> {
    if cfg!(feature = "wine") {
        return Ok(());
    }
    let f: IStorageFile = windows::core::Interface::cast(&StorageFile::GetFileFromPathAsync(&HSTRING::from(ruta))?.join()?)?;
    LockScreen::SetImageFileAsync(&f)?.join()
}

/// Windows can take a while, so it never runs on the main thread.
fn trabajar(ventana: HWND, poner: Option<String>) {
    let h = ventana.0 as isize;
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let estado = match poner.as_deref().map(cambiar) {
            None => Estado::Nada,
            Some(Ok(())) => Estado::Puesta,
            Some(Err(e)) => Estado::Fallo(e.code().0),
        };
        let puesta = poner.clone().filter(|_| estado == Estado::Puesta);
        let imagen = puesta.or_else(|| LockScreen::OriginalImageFile().ok().as_ref().and_then(ruta_de));
        LLEGAN.lock().unwrap_or_else(|e| e.into_inner()).push(Recado { pedida: poner, imagen, destacado: destacado(), sin_imagen: sesion_sin_imagen(), estado });
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), super::M_BLOQUEO, WPARAM(0), LPARAM(0));
        }
    });
}

impl Bloqueo {
    pub fn llega(&mut self, ventana: HWND) {
        for r in LLEGAN.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            (self.actual, self.destacado, self.sin_imagen) = (r.imagen, r.destacado, r.sin_imagen);
            if r.pedida == self.nueva {
                (self.nueva, self.estado) = (None, r.estado);
            } else if r.pedida.is_some() {
                // Another one was picked in the meantime.
                trabajar(ventana, self.nueva.clone());
            }
        }
    }

    /// Only one at a time, so the last one picked is the one that stays.
    fn poner(&mut self, ventana: HWND, ruta: String) {
        self.nueva = Some(ruta);
        if std::mem::replace(&mut self.estado, Estado::Poniendo) != Estado::Poniendo {
            trabajar(ventana, self.nueva.clone());
        }
    }

    pub fn informe(&self) -> String {
        let como = match self.estado {
            _ if !self.mirado => return "sin mirar".into(),
            Estado::Nada => "sin cambiar".into(),
            Estado::Poniendo => "poniendo".into(),
            Estado::Puesta => "puesta".into(),
            Estado::Fallo(c) => format!("fallo {c:#010X}"),
        };
        format!("{como}, {}, destacado de Windows: {}, inicio de sesión sin imagen: {}", if self.actual.is_some() { "se ve" } else { "no se puede leer" }, self.destacado, self.sin_imagen)
    }

    pub fn usa(&self, ruta: &str) -> bool {
        [&self.actual, &self.nueva].into_iter().flatten().any(|r| r == ruta)
    }

    pub fn pagina(&mut self, ui: &mut Ui, ventana: HWND, iconos: &mut Iconos) -> Option<Pide> {
        if !std::mem::replace(&mut self.mirado, true) {
            trabajar(ventana, None);
        }
        ui.titulo("Pantalla de bloqueo");
        let ruta = self.nueva.as_ref().or(self.actual.as_ref());
        let w = (ui.w - 12) / 2;
        let alto = w * 9 / 16;
        let (x, y) = (ui.x, ui.y);
        let img = ruta.and_then(|r| iconos.pedir(r, ui.r(0, 0, w, 0).w * 3 / 2, super::iconos::FOTO));
        let ahora = super::ahora().0;
        let (hora, fecha) = (crate::fechas::hora(&ahora, false, false), crate::fechas::fecha_larga(&ahora));
        for (n, nombre) in ["Al bloquear", "Al iniciar sesión"].into_iter().enumerate() {
            let sesion = n == 1;
            let r = ui.r(x + n as i32 * (w + 12), y, w, alto);
            let id = super::ui::huella(700 + n as u64 + 2 * img.is_some() as u64, ruta.map_or("", |r| r));
            let (radio, acento) = (10. * ui.s, ui.p.acento);
            ui.vista(id, r, |l, z| match &img {
                Some(i) => {
                    let mut f = Imagen { w: z.w, h: z.h, px: vec![0; (z.w * z.h) as usize] };
                    cubrir(&mut Lienzo::nuevo(z.w, z.h, &mut f.px), z, &if sesion { borrosa(i, z) } else { (**i).clone() });
                    l.imagen_redonda(&f, 0, 0, radio);
                    l.caja(z, radio, Color(0, 0, 0), if sesion { 70 } else { 30 });
                }
                None => l.paisaje(z, radio, acento),
            });
            let blanco = Color(255, 255, 255);
            let k = |v: i32| v * w / 300;
            let en = |ui: &Ui, dy: i32, h: i32| ui.r(x + n as i32 * (w + 12), y + k(dy), w, k(h));
            if sesion {
                let d = k(38);
                let c = ui.r(x + w + 12 + (w - d) / 2, y + k(44), d, d);
                ui.l.caja(c, c.w as f32 / 2., blanco, 60);
                let (cx, cy, e) = (c.x as f32 + c.w as f32 / 2., c.y as f32 + c.h as f32 / 2., c.w as f32 / 38.);
                ui.l.circulo(cx as i32, (cy - 5. * e) as i32, (6. * e) as i32, blanco, 235);
                ui.l.caja(Rect::new((cx - 10. * e) as i32, (cy + 4. * e) as i32, (20. * e) as i32, (9. * e) as i32), 5. * e, blanco, 235);
                let z = en(ui, 86, 18);
                ui.escribir(&std::env::var("USERNAME").unwrap_or_default(), z, k(12), blanco, true, Alineacion::Centro);
                let z = ui.r(x + w + 12 + (w - k(96)) / 2, y + k(110), k(96), k(17));
                ui.l.caja(z, 4. * ui.s, Color(0, 0, 0), 110);
                ui.l.contorno(z, 4. * ui.s, ui.s, blanco, 90);
            } else {
                let z = en(ui, 18, 44);
                ui.escribir(&hora, z, k(34), blanco, true, Alineacion::Centro);
                let z = en(ui, 60, 16);
                ui.escribir(&fecha, z, k(10), blanco, false, Alineacion::Centro);
            }
            let z = ui.r(x + n as i32 * (w + 12), y + alto + 4, w, 20);
            ui.escribir(t(nombre), z, super::ui::DETALLE, ui.p.tenue, false, Alineacion::Izquierda);
        }
        ui.y = y + alto + 34;
        let mut pide = ui.botones(&[("Elegir imagen", true), ("La del escritorio", false)]).map(|n| if n == 0 { Pide::Elegir } else { Pide::DelEscritorio });
        match self.estado {
            Estado::Poniendo => ui.nota("Poniendo…"),
            Estado::Puesta => ui.nota("Puesta. La verás la próxima vez que bloquees el equipo."),
            Estado::Fallo(_) => ui.nota("Windows no ha dejado cambiarla. Puedes hacerlo en su Configuración."),
            _ => {}
        }
        if self.destacado {
            ui.nota("«Contenido destacado» la cambiará cada día. Elige «Imagen» en Windows.");
        }
        if self.sin_imagen {
            ui.nota("Al iniciar sesión, Windows no muestra esta imagen.");
        }
        if ui.enlace("Abrir la Configuración de Windows") {
            pide = Some(Pide::Ajustes);
        }
        pide
    }
}

/// Fills the area without stretching the picture.
fn cubrir(l: &mut Lienzo, z: Rect, i: &Imagen) {
    let k = (z.w as f32 / i.w as f32).max(z.h as f32 / i.h as f32) * 1.02;
    let (w, h) = (i.w as f32 * k, i.h as f32 * k);
    l.imagen_en(i, z.x as f32 + (z.w as f32 - w) / 2., z.y as f32 + (z.h as f32 - h) / 2., w, h, 255);
}

/// Shrinks it a lot and enlarges it again, which is enough for a preview.
fn borrosa(i: &Imagen, z: Rect) -> Imagen {
    let paso = (i.w / 26).max(1);
    let (w, h) = ((i.w / paso).max(1), (i.h / paso).max(1));
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut s = [0u32; 4];
            for fy in 0..paso {
                for fx in 0..paso {
                    let p = i.px[((y * paso + fy) * i.w + x * paso + fx) as usize];
                    (0..4).for_each(|c| s[c] += p >> (8 * c) & 255);
                }
            }
            px.push((0..4).map(|c| (s[c] / (paso * paso) as u32) << (8 * c)).sum());
        }
    }
    let chica = Imagen { w, h, px };
    let mut g = Imagen { w: z.w, h: z.h, px: vec![0; (z.w * z.h) as usize] };
    // A little larger, so the see-through edges stay outside.
    let k = (z.w as f32 / w as f32).max(z.h as f32 / h as f32) * 1.12;
    let (gw, gh) = (w as f32 * k, h as f32 * k);
    Lienzo::nuevo(z.w, z.h, &mut g.px).imagen_en(&chica, (z.w as f32 - gw) / 2., (z.h as f32 - gh) / 2., gw, gh, 255);
    g
}

fn poner(ruta: String) {
    con(|a| a.fondos.bloqueo.poner(a.hwnd, ruta));
}

pub fn atender(h: HWND, p: Pide) {
    match p {
        Pide::Elegir => archivos::elegir_archivo(h, "Imagen de la pantalla de bloqueo", "Imágenes", TIPOS).into_iter().for_each(poner),
        Pide::DelEscritorio => match escritorio::fondos().into_iter().find(|r| std::path::Path::new(r).is_file()) {
            Some(r) => poner(r),
            None => super::util::aviso("Pantalla de bloqueo", "Tu escritorio no tiene ninguna imagen de Windows puesta."),
        },
        Pide::Ajustes => unsafe {
            ShellExecuteW(None, windows::core::w!("open"), windows::core::w!("ms-settings:lockscreen"), None, None, SW_SHOWNORMAL);
        },
    }
    super::ajustes::repintar();
}
