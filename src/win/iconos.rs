//! Icons and thumbnails, loaded on a separate thread.

use super::util::cabecera;
use crate::lienzo::Imagen;
use crate::modelo::Iconos as Iconos_;
use crate::packs::{adornar, Cosa, Pack};
use std::collections::HashMap;
use std::rc::Rc;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub type Clave = (String, i32, u64);

pub struct Iconos {
    cache: HashMap<Clave, Option<Rc<Imagen>>>,
    pedidos: Sender<Clave>,
    listos: Receiver<(Clave, Option<Imagen>)>,
    arreglo: Arc<Mutex<Option<Arc<Arreglo>>>>,
    pub avisado: bool,
}

pub const TAL_CUAL: u64 = 1;
/// The picture itself, never the icon of its file type.
pub const FOTO: u64 = 2;

struct Arreglo {
    c: Iconos_,
    pack: Pack,
}

impl Iconos {
    pub fn nuevo(ventana: HWND, mensaje: u32) -> Iconos {
        let (pedidos, cola) = channel::<Clave>();
        let (tx, listos) = channel();
        let ventana = ventana.0 as isize;
        let arreglo: Arc<Mutex<Option<Arc<Arreglo>>>> = Default::default();
        let suyo = arreglo.clone();
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            while let Ok(clave) = cola.recv() {
                let arreglo = suyo.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let img = match &arreglo {
                    _ if clave.2 == FOTO => imagen(&clave.0, clave.1 as u32),
                    Some(a) if clave.2 != TAL_CUAL => a.cargar(&clave.0, clave.1),
                    _ => cargar(&clave.0, clave.1),
                };
                if tx.send((clave, img)).is_err() {
                    break;
                }
                let _ = PostMessageW(Some(HWND(ventana as *mut _)), mensaje, WPARAM(0), LPARAM(0));
            }
        });
        Iconos { cache: HashMap::new(), pedidos, listos, arreglo, avisado: false }
    }

    pub fn arreglar(&mut self, c: &Iconos_) {
        *self.arreglo.lock().unwrap_or_else(|e| e.into_inner()) = c.activo.then(|| Arc::new(Arreglo { c: c.clone(), pack: leer_pack(&c.carpeta) }));
        while self.listos.try_recv().is_ok() {}
        self.cache.clear();
    }

    pub fn del_pack(&self) -> usize {
        self.arreglo.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |a| a.pack.cuantos())
    }

    pub fn pedir(&mut self, ruta: &str, px: i32, version: u64) -> Option<Rc<Imagen>> {
        let clave = (ruta.to_string(), px, version);
        if let Some(i) = self.cache.get(&clave) {
            return i.clone();
        }
        self.cache.insert(clave.clone(), None);
        let _ = self.pedidos.send(clave);
        None
    }

    pub fn recibir(&mut self) -> Vec<Clave> {
        let mut algo = vec![];
        while let Ok((clave, img)) = self.listos.try_recv() {
            if let Some(hueco) = self.cache.get_mut(&clave) {
                *hueco = img.map(Rc::new);
                algo.push(clave);
            }
        }
        algo
    }

    pub fn podar(&mut self, viva: impl Fn(&str, i32, u64) -> bool) {
        self.cache.retain(|(r, p, v), _| viva(r, *p, *v));
    }
}

fn leer_pack(carpeta: &str) -> Pack {
    if carpeta.is_empty() {
        return Pack::default();
    }
    let v = std::fs::read_dir(carpeta).into_iter().flatten().flatten().map(|e| e.path());
    let mut v: Vec<String> = v.filter(|r| r.extension().is_some_and(|x| ["ico", "png"].iter().any(|y| x.eq_ignore_ascii_case(y)))).map(|r| r.to_string_lossy().into_owned()).take(5000).collect();
    v.sort();
    Pack::nuevo(v)
}

pub fn clave_de(ruta: &str) -> String {
    ruta.rsplit(['/', '\\']).next().unwrap_or(ruta).to_lowercase()
}

impl Arreglo {
    unsafe fn cargar(&self, ruta: &str, px: i32) -> Option<Imagen> {
        let suya = self.c.propios.get(&clave_de(ruta)).map(String::as_str);
        let suya = suya.or_else(|| {
            if self.pack.cuantos() == 0 {
                return None;
            }
            let nombre = || {
                let p = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(ruta), None).ok()?.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            };
            let especial = ruta.starts_with("::") || ruta.starts_with("shell:");
            let r = Path::new(ruta);
            let extension = r.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            let (nombre, extension, clase) = if especial {
                let clase = if ruta == super::archivos::PAPELERA { "papelera" } else if ruta.starts_with("::") { "equipo" } else { "archivo" };
                (nombre().unwrap_or_default(), if ruta.starts_with("shell:") { "app".into() } else { String::new() }, clase)
            } else if r.is_dir() {
                (r.file_name()?.to_string_lossy().into_owned(), String::new(), "carpeta")
            } else {
                (r.file_stem()?.to_string_lossy().into_owned(), extension, "archivo")
            };
            self.pack.para(&Cosa { nombre: &nombre, extension: &extension, clase })
        });
        const CON_VISTA: [&str; 13] = ["jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "mp4", "mkv", "mov", "avi", "webm", "psd"];
        if suya.is_none() && Path::new(ruta).extension().is_some_and(|x| CON_VISTA.iter().any(|y| x.eq_ignore_ascii_case(y))) {
            return cargar(ruta, px);
        }
        let img = suya.and_then(|r| ajustada(r, px)).or_else(|| cargar(ruta, px))?;
        Some(adornar(img, &self.c, px))
    }
}

fn ajustada(ruta: &str, px: i32) -> Option<Imagen> {
    let ico = ruta.to_lowercase().ends_with(".ico");
    if ico { cargar(ruta, px) } else { imagen(ruta, px as u32) }
}

pub fn cargar(ruta: &str, px: i32) -> Option<Imagen> {
    unsafe {
        let nativo = || -> windows::core::Result<HBITMAP> {
            let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(ruta), None)?;
            f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_RESIZETOFIT)
        };
        if let Ok(b) = nativo() {
            let img = de_mapa(b);
            let _ = DeleteObject(b.into());
            if img.as_ref().is_some_and(|i| i.w > 1 || i.h > 1) {
                return img;
            }
        }
        clasico(ruta, px)
    }
}

pub fn imagen(ruta: &str, px: u32) -> Option<Imagen> {
    use windows::Win32::Graphics::Imaging::*;
    let leer = || -> windows::core::Result<Imagen> {
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let d = f.CreateDecoderFromFilename(&HSTRING::from(ruta), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            let cuadro = d.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            cuadro.GetSize(&mut w, &mut h)?;
            let k = (px as f32 / w.max(h).max(1) as f32).min(1.);
            let (w, h) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
            let c = f.CreateFormatConverter()?;
            c.Initialize(&cuadro, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
            let e = f.CreateBitmapScaler()?;
            e.Initialize(&c, w, h, WICBitmapInterpolationModeFant)?;
            let mut b = vec![0u8; (w * h * 4) as usize];
            e.CopyPixels(std::ptr::null(), w * 4, &mut b)?;
            let px = b.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect();
            let mut cabeza = vec![];
            let _ = std::fs::File::open(ruta).and_then(|f| std::io::Read::read_to_end(&mut std::io::Read::take(f, 256 * 1024), &mut cabeza));
            Ok(Imagen { w: w as i32, h: h as i32, px }.girada(crate::exif::giro(&cabeza)))
        }
    };
    leer().ok().or_else(|| miniatura(ruta, px as i32))
}

/// Decodes a picture that is already in memory.
pub fn de_memoria(b: &[u8], tope: u32) -> windows::core::Result<Imagen> {
    use windows::Win32::Graphics::Imaging::*;
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL)?;
        let s = SHCreateMemStream(Some(b)).ok_or(E_OUTOFMEMORY)?;
        let cuadro = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        cuadro.GetSize(&mut w, &mut h)?;
        let k = (tope as f32 / w.max(h).max(1) as f32).min(1.);
        let (w, h) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
        let c = f.CreateFormatConverter()?;
        c.Initialize(&cuadro, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
        let e = f.CreateBitmapScaler()?;
        e.Initialize(&c, w, h, WICBitmapInterpolationModeFant)?;
        let mut px = vec![0u8; (w * h * 4) as usize];
        e.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        let px = px.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect();
        Ok(Imagen { w: w as i32, h: h as i32, px })
    }
}

pub fn miniatura(ruta: &str, px: i32) -> Option<Imagen> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(ruta), None).ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_RESIZETOFIT | SIIGBF_THUMBNAILONLY).ok()?;
        let img = de_mapa(b);
        let _ = DeleteObject(b.into());
        img.filter(|i| i.w > 1 && i.h > 1)
    }
}

unsafe fn clasico(ruta: &str, px: i32) -> Option<Imagen> {
    let mut pidl = std::ptr::null_mut();
    SHParseDisplayName(&HSTRING::from(ruta), None, &mut pidl, 0, None).ok()?;
    let mut info = SHFILEINFOW::default();
    let ok = SHGetFileInfoW(
        windows::core::PCWSTR(pidl as *const u16),
        Default::default(),
        Some(&mut info),
        size_of::<SHFILEINFOW>() as u32,
        SHGFI_PIDL | SHGFI_ICON | SHGFI_LARGEICON,
    );
    CoTaskMemFree(Some(pidl as *const _));
    if ok == 0 || info.hIcon.is_invalid() {
        return None;
    }
    de_icono(info.hIcon, px)
}

pub unsafe fn de_icono(i: HICON, px: i32) -> Option<Imagen> {
    let b = super::util::Bufer::nuevo(px, px);
    let img = b.and_then(|mut b| DrawIconEx(b.dc, 0, 0, i, px, px, 0, None, DI_NORMAL).is_ok().then(|| Imagen { w: px, h: px, px: normalizar(b.px().to_vec()) }));
    let _ = DestroyIcon(i);
    img
}

pub fn elegida(ruta: &str, px: i32) -> Option<Imagen> {
    if !ruta.to_lowercase().ends_with(".ico") {
        return imagen(ruta, px as u32);
    }
    unsafe {
        let i = LoadImageW(None, &HSTRING::from(ruta), IMAGE_ICON, px, px, LR_LOADFROMFILE).ok()?;
        de_icono(HICON(i.0), px)
    }
}

unsafe fn de_mapa(b: HBITMAP) -> Option<Imagen> {
    let mut m = BITMAP::default();
    if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut m as *mut _ as *mut _)) == 0 {
        return None;
    }
    let (w, h) = (m.bmWidth, m.bmHeight.abs());
    if w <= 0 || h <= 0 || w > 2048 || h > 2048 {
        return None;
    }
    let mut px = vec![0u32; (w * h) as usize];
    let mut info = BITMAPINFO { bmiHeader: cabecera(w, h), ..Default::default() };
    let dc = GetDC(None);
    let n = GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    (n == h).then(|| Imagen { w, h, px: normalizar(px) })
}

/// Windows returns bitmaps with no alpha, straight alpha or premultiplied alpha.
fn normalizar(mut px: Vec<u32>) -> Vec<u32> {
    if px.iter().all(|p| p >> 24 == 0) {
        px.iter_mut().for_each(|p| *p |= 0xFF00_0000);
        return px;
    }
    let canales = |p: u32| [p >> 16 & 255, p >> 8 & 255, p & 255];
    if px.iter().any(|p| canales(*p).iter().any(|c| *c > p >> 24)) {
        for p in &mut px {
            let a = *p >> 24;
            let [r, g, b] = canales(*p).map(|c| c * a / 255);
            *p = a << 24 | r << 16 | g << 8 | b;
        }
    }
    px
}
