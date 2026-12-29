//! Text with DirectWrite, drawn white on black and used as a mask to stay smooth on transparent backgrounds.

use super::util::{copiar_z, z, Bufer};
use crate::color::Color;
use crate::geometria::Rect;
use crate::lienzo::Lienzo;
use crate::modelo::Alineacion;
use std::collections::HashMap;
use windows::core::{implement, w, IUnknown, Interface, Ref, Result, BOOL, PCWSTR};
use windows::Win32::Foundation::{COLORREF, LPARAM};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy)]
pub struct Tipo<'a> {
    pub familia: &'a str,
    pub px: i32,
    pub negrita: bool,
    pub color: Color,
    pub alfa: u8,
    pub alin: Alineacion,
    pub varias: bool,
    pub sombra: bool,
}

pub struct Texto {
    dw: IDWriteFactory,
    interop: IDWriteGdiInterop,
    parametros: IDWriteRenderingParams,
    lado: (i32, i32),
    destino: IDWriteBitmapRenderTarget,
    pincel: IDWriteTextRenderer,
    copia: Bufer,
    formatos: HashMap<(String, i32, bool), IDWriteTextFormat>,
    pub interlinea: f32,
    hechos: Option<Hechos>,
}

#[derive(Default)]
struct Hechos {
    textos: HashMap<Clave, Hecho>,
    anchos: HashMap<Clave, i32>,
    bytes: usize,
}

type Clave = (String, String, i32, bool, u8, i32, i32, u32);

struct Hecho {
    zona: Rect,
    cubre: Vec<u8>,
}

const TOPE: usize = 3 << 20;

#[implement(IDWriteTextRenderer)]
struct Pincel {
    destino: IDWriteBitmapRenderTarget,
    parametros: IDWriteRenderingParams,
}

#[allow(non_snake_case)]
impl IDWritePixelSnapping_Impl for Pincel_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> Result<BOOL> {
        Ok(false.into())
    }
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, t: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { *t = DWRITE_MATRIX { m11: 1., m22: 1., ..Default::default() } };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> Result<f32> {
        Ok(1.)
    }
}

#[allow(non_snake_case)]
impl IDWriteTextRenderer_Impl for Pincel_Impl {
    fn DrawGlyphRun(
        &self,
        _: *const core::ffi::c_void,
        x: f32,
        y: f32,
        modo: DWRITE_MEASURING_MODE,
        trazos: *const DWRITE_GLYPH_RUN,
        _: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        unsafe { self.destino.DrawGlyphRun(x, y, modo, trazos, &self.parametros, COLORREF(0xFFFFFF), None) }
    }
    fn DrawUnderline(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawInlineObject(&self, _: *const core::ffi::c_void, x: f32, y: f32, o: Ref<IDWriteInlineObject>, lado: BOOL, rtl: BOOL, _: Ref<IUnknown>) -> Result<()> {
        let yo: IDWriteTextRenderer = windows::core::ComObjectInterface::<IDWriteTextRenderer>::as_interface_ref(self).to_owned();
        match o.as_ref() {
            Some(o) => unsafe { o.Draw(None, &yo, x, y, lado.as_bool(), rtl.as_bool(), None::<&IUnknown>) },
            None => Ok(()),
        }
    }
}

impl Texto {
    pub fn nuevo() -> Texto {
        Self::crear().expect("DirectWrite no está disponible")
    }

    fn crear() -> Result<Texto> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let interop = dw.GetGdiInterop()?;
            let parametros = dw.CreateCustomRenderingParams(1., 0., 0., DWRITE_PIXEL_GEOMETRY_FLAT, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC)?;
            let lado = (512, 96);
            let (destino, pincel) = Self::lienzo(&interop, &parametros, lado)?;
            let copia = Bufer::nuevo(lado.0, lado.1).ok_or_else(windows::core::Error::from_thread)?;
            Ok(Texto { dw, interop, parametros, lado, destino, pincel, copia, formatos: HashMap::new(), interlinea: 0., hechos: None })
        }
    }

    unsafe fn lienzo(interop: &IDWriteGdiInterop, p: &IDWriteRenderingParams, lado: (i32, i32)) -> Result<(IDWriteBitmapRenderTarget, IDWriteTextRenderer)> {
        let destino = interop.CreateBitmapRenderTarget(None, lado.0 as u32, lado.1 as u32)?;
        destino.SetPixelsPerDip(1.)?;
        if let Ok(d) = destino.cast::<IDWriteBitmapRenderTarget1>() {
            let _ = d.SetTextAntialiasMode(DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        let pincel = Pincel { destino: destino.clone(), parametros: p.clone() }.into();
        Ok((destino, pincel))
    }

    fn formato(&mut self, t: &Tipo) -> Result<IDWriteTextFormat> {
        let clave = (t.familia.to_string(), t.px, t.negrita);
        if let Some(f) = self.formatos.get(&clave) {
            return Ok(f.clone());
        }
        let peso = if t.negrita { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let (familia, peso, estilo, anchura) = self.resolver(t).unwrap_or((z(t.familia), peso, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL));
        let f = unsafe {
            let f = self.dw.CreateTextFormat(PCWSTR(familia.as_ptr()), None, peso, estilo, anchura, t.px as f32, w!("es"))?;
            let puntos = self.dw.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &puntos)?;
            f
        };
        self.formatos.insert(clave, f.clone());
        Ok(f)
    }

    fn resolver(&self, t: &Tipo) -> Option<(Vec<u16>, DWRITE_FONT_WEIGHT, DWRITE_FONT_STYLE, DWRITE_FONT_STRETCH)> {
        let mut l = LOGFONTW { lfHeight: -t.px, lfWeight: if t.negrita { 600 } else { 400 }, lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        copiar_z(&mut l.lfFaceName, t.familia);
        unsafe {
            let f = self.interop.CreateFontFromLOGFONT(&l).ok()?;
            let nombres = f.GetFontFamily().ok()?.GetFamilyNames().ok()?;
            let mut n = vec![0u16; nombres.GetStringLength(0).ok()? as usize + 1];
            nombres.GetString(0, &mut n).ok()?;
            Some((n, f.GetWeight(), f.GetStyle(), f.GetStretch()))
        }
    }

    pub fn guardar(&mut self) {
        self.hechos.get_or_insert_default();
    }

    pub fn soltar(&mut self) {
        self.hechos = None;
    }

    pub fn vaciar(&mut self) {
        self.formatos.clear();
        self.hechos = None;
    }

    pub fn fuentes_en_uso(&self) -> usize {
        self.formatos.len()
    }

    fn composicion(&mut self, texto: &[u16], t: &Tipo, w: f32, h: f32, varias: bool) -> Result<IDWriteTextLayout> {
        let f = self.formato(t)?;
        unsafe {
            let c = self.dw.CreateTextLayout(texto, &f, w, h)?;
            c.SetWordWrapping(if varias { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            c.SetTextAlignment(match t.alin {
                Alineacion::Izquierda => DWRITE_TEXT_ALIGNMENT_LEADING,
                Alineacion::Centro => DWRITE_TEXT_ALIGNMENT_CENTER,
                Alineacion::Derecha => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            if varias && self.interlinea > 0. {
                let fila = (t.px as f32 * self.interlinea).round();
                c.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, fila, (fila * 0.72).round())?;
            }
            Ok(c)
        }
    }

    pub fn medir(&mut self, texto: &str, t: &Tipo) -> i32 {
        let clave = self.clave(texto, t, 0, 0);
        if let Some(w) = self.hechos.as_ref().and_then(|h| h.anchos.get(&clave)) {
            return *w;
        }
        let v: Vec<u16> = texto.encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        let t = Tipo { alin: Alineacion::Izquierda, ..*t };
        let r = self.composicion(&v, &t, 10000., 1000., false).and_then(|c| unsafe { c.GetMetrics(&mut m) });
        let w = if r.is_err() { 0 } else { m.widthIncludingTrailingWhitespace.ceil() as i32 };
        if let Some(h) = &mut self.hechos {
            h.anchos.insert(clave, w);
        }
        w
    }

    fn clave(&self, texto: &str, t: &Tipo, w: i32, h: i32) -> Clave {
        if self.hechos.is_none() {
            return Clave::default();
        }
        (texto.into(), t.familia.into(), t.px, t.negrita, t.alin as u8 * 2 + t.varias as u8, w, h, self.interlinea.to_bits())
    }

    pub fn alto(&mut self, texto: &str, t: &Tipo, ancho: i32) -> i32 {
        let v: Vec<u16> = texto.encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        let r = self.composicion(&v, t, ancho as f32, 10000., true).and_then(|c| unsafe { c.GetMetrics(&mut m) });
        if r.is_err() { 0 } else { m.height.ceil() as i32 }
    }

    fn componer(&mut self, texto: &str, r: Rect, t: &Tipo) -> Result<()> {
        let v: Vec<u16> = texto.encode_utf16().collect();
        let (w, h) = (r.w as f32, r.h as f32);
        if !t.varias {
            let c = self.composicion(&v, t, w, h, false)?;
            unsafe {
                c.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                return c.Draw(None, &self.pincel, 0., 0.);
            }
        }
        let c = self.composicion(&v, t, w, h, true)?;
        let mut lineas = vec![DWRITE_LINE_METRICS::default(); v.len() + 1];
        let mut n = 0;
        unsafe { c.GetLineMetrics(Some(&mut lineas), &mut n)? };
        lineas.truncate(n as usize);
        let alto = lineas.first().map_or(1., |l| l.height).max(1.);
        let caben = ((h / alto + 0.3) as usize).max(1);
        if lineas.len() <= caben {
            return unsafe { c.Draw(None, &self.pincel, 0., 0.) };
        }
        let corte: usize = lineas[..caben - 1].iter().map(|l| l.length as usize).sum();
        if corte > 0 {
            unsafe { self.composicion(&v[..corte], t, w, h, true)?.Draw(None, &self.pincel, 0., 0.)? };
        }
        let y = alto * (caben - 1) as f32;
        unsafe { self.composicion(&v[corte..], t, w, h, false)?.Draw(None, &self.pincel, 0., y) }
    }

    pub fn dibujar(&mut self, l: &mut Lienzo, texto: &str, r: Rect, t: &Tipo) {
        if r.w <= 0 || r.h <= 0 || texto.is_empty() || t.alfa == 0 {
            return;
        }
        let c = l.recorte;
        if r.x >= c.der() || r.der() <= c.x || r.y >= c.aba() || r.aba() <= c.y {
            return;
        }
        let clave = self.clave(texto, t, r.w, r.h);
        if let Some(h) = self.hechos.as_ref().filter(|_| !t.sombra).and_then(|h| h.textos.get(&clave)) {
            return h.pintar(l, r, t);
        }
        if r.w > self.lado.0 || r.h > self.lado.1 {
            let lado = (r.w.max(self.lado.0), r.h.max(self.lado.1));
            let nuevo = unsafe { Self::lienzo(&self.interop, &self.parametros, lado) };
            let (Ok((d, p)), Some(c)) = (nuevo, Bufer::nuevo(lado.0, lado.1)) else { return };
            (self.destino, self.pincel, self.copia, self.lado) = (d, p, c, lado);
        }
        unsafe {
            let dc = self.destino.GetMemoryDC();
            let _ = PatBlt(dc, 0, 0, r.w, r.h, BLACKNESS);
            if self.componer(texto, r, t).is_err() {
                return;
            }
            let _ = BitBlt(self.copia.dc, 0, 0, r.w, r.h, Some(dc), 0, 0, SRCCOPY);
        }
        let paso = self.lado.0;
        let px = self.copia.px();
        let cruda = |x: i32, y: i32| (px[(y * paso + x) as usize] >> 8) as u8;
        if t.sombra {
            sombra(l, r, cruda, t);
        }
        if let Some(hechos) = self.hechos.as_mut().filter(|_| !t.sombra) {
            let h = Hecho::nuevo(r.w, r.h, cruda);
            h.pintar(l, r, t);
            hechos.bytes += h.cubre.len() + 200;
            if hechos.bytes > TOPE {
                *hechos = Hechos::default();
            }
            hechos.textos.insert(clave, h);
            return;
        }
        let tabla = refuerzo(t.color);
        l.mascara(r, |x, y| tabla[cruda(x, y) as usize], t.color, t.alfa);
    }
}

fn refuerzo(c: Color) -> [u8; 256] {
    let g = if c.luz() > 0.5 { 0.80 } else { 0.95 };
    std::array::from_fn(|i| ((i as f32 / 255.).powf(g) * 255.).round() as u8)
}

impl Hecho {
    fn nuevo(w: i32, h: i32, cruda: impl Fn(i32, i32) -> u8) -> Hecho {
        let filas = |y: &i32| (0..w).any(|x| cruda(x, *y) > 0);
        let (y0, y1) = ((0..h).find(filas).unwrap_or(0), (0..h).rev().find(filas).map_or(0, |y| y + 1));
        let columnas = |x: &i32| (y0..y1).any(|y| cruda(*x, y) > 0);
        let (x0, x1) = ((0..w).find(columnas).unwrap_or(0), (0..w).rev().find(columnas).map_or(0, |x| x + 1));
        let cubre = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| cruda(x, y)).collect();
        Hecho { zona: Rect::new(x0, y0, x1 - x0, y1 - y0), cubre }
    }

    fn pintar(&self, l: &mut Lienzo, r: Rect, t: &Tipo) {
        let tabla = refuerzo(t.color);
        let z = self.zona;
        l.mascara(Rect::new(r.x + z.x, r.y + z.y, z.w, z.h), |x, y| tabla[self.cubre[(y * z.w + x) as usize] as usize], t.color, t.alfa);
    }
}

fn sombra(l: &mut Lienzo, r: Rect, cob: impl Fn(i32, i32) -> u8, t: &Tipo) {
    const M: i32 = 3;
    let (w, h) = (r.w + 2 * M, r.h + 2 * M);
    let mut a = vec![0u8; (w * h) as usize];
    for y in 0..r.h {
        for x in 0..r.w {
            a[((y + M) * w + x + M) as usize] = cob(x, y);
        }
    }
    let mut b = a.clone();
    for paso in [1, w, 1, w] {
        let p = paso as usize;
        for i in p..b.len() - p {
            b[i] = ((a[i - p] as u32 + 2 * a[i] as u32 + a[i + p] as u32) / 4) as u8;
        }
        std::mem::swap(&mut a, &mut b);
    }
    let baja = (t.px / 14).max(1);
    let alfa = (t.alfa as u32 * 215 / 255) as u8;
    l.mascara(Rect::new(r.x - M, r.y - M + baja, w, h), |x, y| (a[(y * w + x) as usize] as u32 * 8 / 5).min(255) as u8, Color::NEGRO, alfa);
}

pub fn familias() -> std::collections::BTreeSet<String> {
    unsafe extern "system" fn una(f: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, l: LPARAM) -> i32 {
        let nombre = super::util::de_z(&(*f).lfFaceName);
        if !nombre.starts_with('@') {
            (*(l.0 as *mut std::collections::BTreeSet<String>)).insert(nombre);
        }
        1
    }
    let mut s = std::collections::BTreeSet::new();
    let filtro = LOGFONTW { lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    unsafe {
        let dc = GetDC(None);
        EnumFontFamiliesExW(dc, &filtro, Some(una), LPARAM(&mut s as *mut _ as isize), 0);
        ReleaseDC(None, dc);
    }
    s
}
