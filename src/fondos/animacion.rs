//! GIFs, images and scenes. Keeps one frame in memory.

use super::escena::Escena;
use super::opciones::{encajar, Encaje, Opciones};
use super::pantalla::Pantalla;
use std::time::{Duration, Instant};
use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;

enum Origen {
    Archivo(IWICImagingFactory, IWICBitmapDecoder),
    Escena(Vec<(Vec<u8>, Duration)>),
}

pub struct Animacion {
    origen: Origen,
    total: u32,
    i: u32,
    pub w: usize,
    pub h: usize,
    lienzo: Vec<u32>,
    antes: Option<Vec<u32>>,
    limpiar: Option<(usize, usize, usize, usize)>,
    siguiente: Instant,
}

const NEGRO: u32 = 0xFF00_0000;

impl Animacion {
    pub fn abrir(o: &Opciones) -> Result<Animacion> {
        unsafe {
            let fabrica: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            if o.es_escena() {
                return Self::escena(o, &fabrica).ok_or(E_INVALIDARG.into());
            }
            let lector = fabrica.CreateDecoderFromFilename(&HSTRING::from(&o.archivo), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            let total = lector.GetFrameCount()?;
            let (mut w, mut h) = (0, 0);
            let f = lector.GetFrame(0)?;
            f.GetSize(&mut w, &mut h)?;
            if let Ok(m) = lector.GetMetadataQueryReader() {
                w = w.max(numero(&m, w!("/logscrdesc/Width"), 0));
                h = h.max(numero(&m, w!("/logscrdesc/Height"), 0));
            }
            if w == 0 || h == 0 || w as u64 * h as u64 > 120_000_000 {
                return Err(E_INVALIDARG.into());
            }
            let (w, h) = (w as usize, h as usize);
            let mut a = Animacion { origen: Origen::Archivo(fabrica, lector), total, i: 0, w, h, lienzo: vec![NEGRO; w * h], antes: None, limpiar: None, siguiente: Instant::now() };
            a.componer(o)?;
            Ok(a)
        }
    }

    fn escena(o: &Opciones, fabrica: &IWICImagingFactory) -> Option<Animacion> {
        let ruta = std::path::Path::new(&o.archivo);
        let b = super::escena::abrir(ruta)?;
        let mut e = Escena::leer(&b, &ruta.file_stem()?.to_string_lossy())?;
        let (w, h) = (e.ancho, e.alto);
        let abrir = |b: &[u8]| unsafe { rgba(fabrica, b) }.ok();
        let tiempos = e.tiempos();
        let mut cuadros = Vec::new();
        let mut lienzo = e.componer(0, &abrir)?;
        if tiempos.len() > 1 {
            for (i, s) in tiempos.iter().enumerate() {
                let px = if i == 0 { std::mem::take(&mut lienzo) } else { e.componer(i, &abrir)? };
                let bytes = unsafe { std::slice::from_raw_parts(px.as_ptr().cast::<u8>(), px.len() * 4) };
                cuadros.push((lz4_flex::block::compress(bytes), Duration::from_secs_f32(s.clamp(0.02, 10.))));
            }
            lienzo = vec![NEGRO; w * h];
        }
        let mut a = Animacion { origen: Origen::Escena(cuadros), total: tiempos.len() as u32, i: 0, w, h, lienzo, antes: None, limpiar: None, siguiente: Instant::now() };
        a.componer(o).ok()?;
        Some(a)
    }

    fn esperar(&mut self, tiempo: Duration, o: &Opciones) {
        let tiempo = if o.fps > 0 { tiempo.max(Duration::from_millis(1000 / o.fps as u64)) } else { tiempo };
        self.siguiente = Instant::now().max(self.siguiente + tiempo).min(Instant::now() + tiempo);
    }

    fn componer(&mut self, o: &Opciones) -> Result<()> {
        let (fabrica, lector) = match &self.origen {
            Origen::Archivo(f, l) => (f.clone(), l.clone()),
            Origen::Escena(v) => {
                if let Some((datos, tiempo)) = v.get(self.i as usize) {
                    let bytes = unsafe { std::slice::from_raw_parts_mut(self.lienzo.as_mut_ptr().cast::<u8>(), self.lienzo.len() * 4) };
                    lz4_flex::block::decompress_into(datos, bytes).map_err(|_| windows::core::Error::from(E_FAIL))?;
                    self.esperar(*tiempo, o);
                }
                return Ok(());
            }
        };
        if self.i == 0 {
            self.lienzo.fill(NEGRO);
            (self.antes, self.limpiar) = (None, None);
        } else if let Some(v) = self.antes.take() {
            self.lienzo = v;
        } else if let Some((x, y, w, h)) = self.limpiar.take() {
            for f in y..y + h {
                self.lienzo[f * self.w + x..f * self.w + x + w].fill(NEGRO);
            }
        }
        unsafe {
            let f = lector.GetFrame(self.i)?;
            let (mut w, mut h) = (0, 0);
            f.GetSize(&mut w, &mut h)?;
            let (mut x, mut y, mut espera, mut despues) = (0, 0, 10, 0);
            if let Ok(m) = f.GetMetadataQueryReader() {
                x = numero(&m, w!("/imgdesc/Left"), 0) as usize;
                y = numero(&m, w!("/imgdesc/Top"), 0) as usize;
                espera = numero(&m, w!("/grctlext/Delay"), 10);
                despues = numero(&m, w!("/grctlext/Disposal"), 0);
            }
            let c = fabrica.CreateFormatConverter()?;
            c.Initialize(&f, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
            let (w, h) = (w as usize, h as usize);
            let mut px = vec![0u32; w * h];
            let bytes = std::slice::from_raw_parts_mut(px.as_mut_ptr().cast::<u8>(), px.len() * 4);
            c.CopyPixels(std::ptr::null(), w as u32 * 4, bytes)?;

            let (vw, vh) = (w.min(self.w.saturating_sub(x)), h.min(self.h.saturating_sub(y)));
            if despues == 3 {
                self.antes = Some(self.lienzo.clone());
            }
            self.limpiar = (despues == 2).then_some((x, y, vw, vh));
            for f in 0..vh {
                let destino = &mut self.lienzo[(y + f) * self.w + x..][..vw];
                for (d, s) in destino.iter_mut().zip(&px[f * w..]) {
                    *d = sobre(*d, *s);
                }
            }
            self.esperar(Duration::from_millis(if espera <= 1 { 100 } else { espera as u64 * 10 }), o);
        }
        Ok(())
    }

    pub fn animada(&self) -> bool {
        self.total > 1
    }

    pub fn espera(&self) -> Duration {
        self.siguiente.saturating_duration_since(Instant::now())
    }

    /// Size of the frames sent to the screen. The GPU scales them up.
    pub fn medida(&self, e: Encaje, pantalla: (i32, i32)) -> (u32, u32) {
        let (o, p) = ((self.w as f32, self.h as f32), (pantalla.0 as f32, pantalla.1 as f32));
        let (s, d) = encajar(e, o, p);
        let lado = |s0: f32, s1: f32, d0: f32, d1: f32, o: f32| (((s1 - s0) * o / (d1 - d0)).round() as u32).max(1);
        (lado(s[0], s[2], d[0], d[2], o.0), lado(s[1], s[3], d[1], d[3], o.1))
    }

    pub fn paso(&mut self, o: &Opciones, ctx: &ID3D11DeviceContext, pantallas: &[Pantalla], todas: bool) -> bool {
        if !todas {
            if !self.animada() || !self.espera().is_zero() {
                return false;
            }
            self.i = (self.i + 1) % self.total;
            if self.componer(o).is_err() {
                self.siguiente = Instant::now() + Duration::from_millis(100);
                return false;
            }
        }
        let mut algo = false;
        for p in pantallas.iter().filter(|p| p.visible || todas) {
            unsafe {
                let Ok(t) = p.cadena.GetBuffer::<ID3D11Texture2D>(0) else { continue };
                let (tw, th) = (p.medida.0 as usize, p.medida.1 as usize);
                let (sx, sy) = (self.w.saturating_sub(tw) / 2, self.h.saturating_sub(th) / 2);
                let (dx, dy) = (tw.saturating_sub(self.w) / 2, th.saturating_sub(self.h) / 2);
                let (cw, ch) = (tw.min(self.w), th.min(self.h));
                let Ok(r) = t.cast::<ID3D11Resource>() else { continue };
                if todas && (cw < tw || ch < th) {
                    let negro = vec![NEGRO; tw * th];
                    ctx.UpdateSubresource(&r, 0, None, negro.as_ptr().cast(), tw as u32 * 4, 0);
                }
                let caja = D3D11_BOX { left: dx as u32, top: dy as u32, front: 0, right: (dx + cw) as u32, bottom: (dy + ch) as u32, back: 1 };
                ctx.UpdateSubresource(&r, 0, Some(&caja), self.lienzo[sy * self.w + sx..].as_ptr().cast(), self.w as u32 * 4, 0);
                algo |= p.presentar();
            }
        }
        algo
    }
}

fn sobre(d: u32, s: u32) -> u32 {
    match s >> 24 {
        255 => s,
        0 => d,
        a => {
            let c = |n: u32| ((s >> n & 255) + (d >> n & 255) * (255 - a) / 255).min(255) << n;
            NEGRO | c(16) | c(8) | c(0)
        }
    }
}

pub unsafe fn rgba(fabrica: &IWICImagingFactory, b: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    let flujo = fabrica.CreateStream()?;
    flujo.InitializeFromMemory(b)?;
    let f = fabrica.CreateDecoderFromStream(&flujo, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    f.GetSize(&mut w, &mut h)?;
    if w == 0 || h == 0 || w as u64 * h as u64 > 120_000_000 {
        return Err(E_INVALIDARG.into());
    }
    let c = fabrica.CreateFormatConverter()?;
    c.Initialize(&f, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
    let mut px = vec![0u8; w as usize * h as usize * 4];
    c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
    Ok((w as usize, h as usize, px))
}

unsafe fn numero(m: &IWICMetadataQueryReader, nombre: PCWSTR, si_no: u32) -> u32 {
    let mut v = PROPVARIANT::default();
    if m.GetMetadataByName(nombre, &mut v).is_err() {
        return si_no;
    }
    PropVariantToUInt32WithDefault(&v, si_no)
}
