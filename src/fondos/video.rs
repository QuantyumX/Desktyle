//! Video playback with Media Foundation, decoded on the GPU.

use super::opciones::{encajar, Opciones};
use super::pantalla::{Pantalla, M_ERROR};
use super::registro::apuntar;
use super::vigia::paso;
use windows::core::{implement, IUnknown, Interface, Result, BSTR, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIResource;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[implement(IMFMediaEngineNotify)]
struct Aviso(isize);

#[allow(non_snake_case)]
impl IMFMediaEngineNotify_Impl for Aviso_Impl {
    fn EventNotify(&self, evento: u32, clase: usize, codigo: u32) -> Result<()> {
        if MF_MEDIA_ENGINE_EVENT(evento as i32) == MF_MEDIA_ENGINE_EVENT_ERROR && self.0 != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(self.0 as *mut _)), M_ERROR, WPARAM(clase), LPARAM(codigo as isize));
            }
        }
        Ok(())
    }
}

type Texturas = Vec<((u32, u32), ID3D11Texture2D, ID3D11Texture2D)>;

enum Uso {
    Dibujar,
    Compartir,
    Leer,
}

enum Via {
    Comun { suyo: ID3D11Device, contexto: ID3D11DeviceContext, nuestro: ID3D11Device, dibujo: ID3D11DeviceContext, texturas: Texturas },
    Directa,
    Memoria { suyo: ID3D11Device, contexto: ID3D11DeviceContext, dibujo: ID3D11DeviceContext, texturas: Texturas },
}

pub struct Video {
    m: IMFMediaEngine,
    via: Via,
    ultima: i64,
    minimo: i64,
}

unsafe fn textura(d: &ID3D11Device, (w, h): (u32, u32), uso: Uso) -> Result<ID3D11Texture2D> {
    let leer = matches!(uso, Uso::Leer);
    let que = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: if leer { D3D11_USAGE_STAGING } else { D3D11_USAGE_DEFAULT },
        BindFlags: if leer { 0 } else { (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32 },
        CPUAccessFlags: if leer { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 },
        MiscFlags: if matches!(uso, Uso::Compartir) { D3D11_RESOURCE_MISC_SHARED.0 as u32 } else { 0 },
        ..Default::default()
    };
    let mut t = None;
    d.CreateTexture2D(&que, None, Some(&mut t))?;
    t.ok_or(E_FAIL.into())
}

unsafe fn compartir(suyo: &ID3D11Device, nuestro: &ID3D11Device, medida: (u32, u32)) -> Result<(ID3D11Texture2D, ID3D11Texture2D)> {
    let a = textura(suyo, medida, Uso::Compartir)?;
    let mut b = None;
    nuestro.OpenSharedResource::<ID3D11Texture2D>(a.cast::<IDXGIResource>()?.GetSharedHandle()?, &mut b)?;
    Ok((a, b.ok_or(E_FAIL)?))
}

impl Via {
    unsafe fn elegir(o: &Opciones, d3d: &ID3D11Device, ctx: &ID3D11DeviceContext) -> Result<Via> {
        if o.sin_grafica {
            let (suyo, contexto) = super::pantalla::grafica(true)?;
            return Ok(Via::Memoria { suyo, contexto, dibujo: ctx.clone(), texturas: Vec::new() });
        }
        if let Ok((suyo, contexto)) = super::pantalla::grafica(false) {
            if compartir(&suyo, d3d, (64, 64)).is_ok() {
                return Ok(Via::Comun { suyo, contexto, nuestro: d3d.clone(), dibujo: ctx.clone(), texturas: Vec::new() });
            }
        }
        Ok(Via::Directa)
    }

    unsafe fn copiar(&mut self, m: &IMFMediaEngine, destino: &ID3D11Texture2D, medida: (u32, u32), de: &MFVideoNormalizedRect, a: &RECT) -> Result<()> {
        let negro = MFARGB { rgbAlpha: 255, ..Default::default() };
        let pedir = |u: IUnknown| {
            paso(&"copiar la imagen");
            m.TransferVideoFrame(&u, Some(de), a, Some(&negro))
        };
        match self {
            Via::Directa => pedir(destino.cast()?),
            Via::Comun { suyo, contexto, nuestro, dibujo, texturas } => {
                let i = match texturas.iter().position(|t| t.0 == medida) {
                    Some(i) => i,
                    None => {
                        let (a, b) = compartir(suyo, nuestro, medida)?;
                        texturas.push((medida, a, b));
                        texturas.len() - 1
                    }
                };
                pedir(texturas[i].1.cast()?)?;
                paso(&"pasar la imagen");
                contexto.Flush();
                dibujo.CopyResource(destino, &texturas[i].2);
                Ok(())
            }
            Via::Memoria { contexto, suyo, dibujo, texturas } => {
                let i = match texturas.iter().position(|t| t.0 == medida) {
                    Some(i) => i,
                    None => {
                        texturas.push((medida, textura(suyo, medida, Uso::Dibujar)?, textura(suyo, medida, Uso::Leer)?));
                        texturas.len() - 1
                    }
                };
                let (_, imagen, copia) = &texturas[i];
                pedir(imagen.cast()?)?;
                paso(&"pasar la imagen");
                contexto.CopyResource(copia, imagen);
                let mut p = D3D11_MAPPED_SUBRESOURCE::default();
                contexto.Map(copia, 0, D3D11_MAP_READ, 0, Some(&mut p))?;
                dibujo.UpdateSubresource(destino, 0, None, p.pData, p.RowPitch, 0);
                contexto.Unmap(copia, 0);
                Ok(())
            }
        }
    }
}

impl Video {
    pub fn abrir(o: &Opciones, d3d: &ID3D11Device, ctx: &ID3D11DeviceContext, ventana: HWND) -> Result<Video> {
        unsafe {
            paso(&"abrir el reproductor");
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let via = Via::elegir(o, d3d, ctx)?;
            let del_reproductor = match &via {
                Via::Comun { suyo, .. } | Via::Memoria { suyo, .. } => suyo,
                Via::Directa => d3d,
            };
            apuntar(format!("Vía: {}", match via { Via::Comun { .. } => "común", Via::Directa => "directa", Via::Memoria { .. } => "memoria" }));

            let aviso: IMFMediaEngineNotify = Aviso(ventana.0 as isize).into();
            let mut a = None;
            MFCreateAttributes(&mut a, 3)?;
            let a = a.ok_or(E_FAIL)?;
            a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &aviso)?;
            a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            if let Ok(m) = del_reproductor.cast::<ID3D11Multithread>() {
                let _ = m.SetMultithreadProtected(true);
            }
            let (mut ficha, mut gestor) = (0, None);
            MFCreateDXGIDeviceManager(&mut ficha, &mut gestor)?;
            let gestor = gestor.ok_or(E_FAIL)?;
            gestor.ResetDevice(del_reproductor, ficha)?;
            a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &gestor)?;
            let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?;
            let marcas = if o.volumen == 0 { MF_MEDIA_ENGINE_FORCEMUTE.0 as u32 } else { 0 };
            let m = f.CreateInstance(marcas, &a)?;
            let b = MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(&o.archivo))?;
            let _ = m.SetLoop(true);
            let _ = m.SetMuted(o.volumen == 0);
            let _ = m.SetVolume(o.volumen as f64 / 100.);
            m.cast::<IMFMediaEngineEx>()?.SetSourceFromByteStream(&b, &BSTR::from(&o.archivo))?;
            m.Play()?;
            let minimo = if o.fps == 0 { 0 } else { 10_000_000 / o.fps as i64 * 3 / 4 };
            Ok(Video { m, via, ultima: i64::MIN, minimo })
        }
    }

    pub fn listo(&self) -> bool {
        unsafe { self.m.OnVideoStreamTick().is_ok_and(|t| t >= 0) && self.m.HasVideo().as_bool() }
    }

    pub fn pausar(&mut self, si: bool) {
        unsafe {
            let _ = if si { self.m.Pause() } else { self.m.Play() };
        }
    }

    pub fn repasar(&mut self) {
        unsafe {
            if self.m.IsEnded().as_bool() {
                let _ = self.m.Pause();
                let _ = self.m.SetCurrentTime(0.);
                let _ = self.m.Play();
            }
        }
    }

    pub fn paso(&mut self, o: &Opciones, pantallas: &[Pantalla], todas: bool) -> bool {
        unsafe {
            paso(&"mirar si hay imagen");
            let t = self.m.OnVideoStreamTick().unwrap_or(-1);
            if t < 0 && !todas {
                return false;
            }
            if !todas && (t == self.ultima || (t > self.ultima && t.saturating_sub(self.ultima) < self.minimo)) {
                return false;
            }
            let (mut w, mut h) = (0, 0);
            let _ = self.m.GetNativeVideoSize(Some(&mut w), Some(&mut h));
            if w == 0 || h == 0 {
                return false;
            }
            let mut algo = false;
            for p in pantallas.iter().filter(|p| p.visible || todas) {
                let (pw, ph) = (p.r.w as f32, p.r.h as f32);
                let (s, d) = encajar(o.encaje, (w as f32, h as f32), (pw, ph));
                let de = MFVideoNormalizedRect { left: s[0], top: s[1], right: s[2], bottom: s[3] };
                let a = RECT { left: (d[0] * pw).round() as i32, top: (d[1] * ph).round() as i32, right: (d[2] * pw).round() as i32, bottom: (d[3] * ph).round() as i32 };
                let Ok(destino) = p.cadena.GetBuffer::<ID3D11Texture2D>(0) else { continue };
                match self.via.copiar(&self.m, &destino, p.medida, &de, &a) {
                    Ok(()) => algo |= p.presentar(),
                    Err(e) => apuntar(format!("Copiar la imagen: {e}")),
                }
            }
            if algo {
                self.ultima = t;
            }
            algo
        }
    }
}

pub struct Musica(IMFMediaEngine);

impl Musica {
    pub fn abrir(archivo: &[u8], nombre: &str, volumen: f32) -> Result<Musica> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let aviso: IMFMediaEngineNotify = Aviso(0).into();
            let mut a = None;
            MFCreateAttributes(&mut a, 1)?;
            let a = a.ok_or(E_FAIL)?;
            a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &aviso)?;
            let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?;
            let m = f.CreateInstance(MF_MEDIA_ENGINE_AUDIOONLY.0 as u32, &a)?;
            let b = MFCreateMFByteStreamOnStream(&SHCreateMemStream(Some(archivo)).ok_or(E_OUTOFMEMORY)?)?;
            let _ = m.SetLoop(true);
            let _ = m.SetVolume(volumen as f64);
            m.cast::<IMFMediaEngineEx>()?.SetSourceFromByteStream(&b, &BSTR::from(nombre))?;
            m.Play()?;
            Ok(Musica(m))
        }
    }

    pub fn pausar(&self, si: bool) {
        unsafe {
            let _ = if si { self.0.Pause() } else { self.0.Play() };
        }
    }
}

impl Drop for Musica {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Shutdown();
            let _ = MFShutdown();
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        unsafe {
            let _ = self.m.Shutdown();
            let _ = MFShutdown();
        }
    }
}
