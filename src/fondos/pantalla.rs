//! Wallpaper windows, one per monitor, and their message loop.

use super::animacion::{rgba, Animacion};
use super::dibujo::Escenario;
use super::capas::{self, Capas, Visto, MUESTRA};
use super::opciones::Opciones;
use super::registro::{apuntar, escritorio};
use super::video::Video;
use super::vigia::{paso, vigilar};
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows_numerics::Matrix3x2;
use windows::core::{w, Interface, Result, BOOL, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory};
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASE: PCWSTR = w!("ParcelaFondos");
const CLASE_PANTALLA: PCWSTR = w!("ParcelaFondosPantalla");
pub const M_ERROR: u32 = WM_APP + 1;

pub const BIEN: i32 = 0;
const SIN_ARCHIVO: i32 = 2;
pub const NO_COMPATIBLE: i32 = 3;
pub const SIN_GRAFICA: i32 = 4;
pub const SIN_WEB: i32 = 6;
pub const SIN_CARGADOR: i32 = 7;
pub const PAGINA_CAIDA: i32 = 8;

thread_local! {
    pub static SALIR: Cell<Option<i32>> = const { Cell::new(None) };
    pub static REHACER: Cell<Option<Instant>> = const { Cell::new(None) };
    static RELEVADO: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Zona {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo {
    Copia,
    Compositor { capa: bool, sin_copia: bool },
}

impl Modo {
    pub fn todos() -> Vec<Modo> {
        if !una_sola() {
            return vec![Modo::Copia];
        }
        let c = |capa, sin_copia| Modo::Compositor { capa, sin_copia };
        vec![c(true, true), c(true, false), c(false, true), Modo::Copia]
    }
}

/// Remembers which placement worked, until Windows or the icons change.
pub struct Memoria;

impl Memoria {
    fn archivo() -> Option<std::path::PathBuf> {
        Some(std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("Desktyle").join("fondo-visto"))
    }

    fn clave(modo: Modo, encima: bool) -> String {
        format!("{} {} {modo:?} {encima}", capas::version(), unsafe { capas::iconos_a_la_vista() })
    }

    pub fn leer() -> Option<(Modo, bool)> {
        let t = std::fs::read_to_string(Self::archivo()?).ok()?;
        Modo::todos().into_iter().flat_map(|m| [(m, false), (m, true)]).find(|(m, e)| Self::clave(*m, *e) == t)
    }

    pub fn guardar(modo: Modo, encima: bool) {
        if let Some(a) = Self::archivo() {
            let _ = std::fs::write(a, Self::clave(modo, encima));
        }
    }
}

pub struct Pantalla {
    hwnd: HWND,
    _compositor: Option<Compositor>,
    pub r: Zona,
    pub cadena: IDXGISwapChain,
    pub medida: (u32, u32),
    pub visible: bool,
}

impl Pantalla {
    pub fn presentar(&self) -> bool {
        paso(&"presentar");
        let r = unsafe { self.cadena.Present(0, DXGI_PRESENT(0)) };
        if r.0 != 0 {
            apuntar(format!("Presentar: {:#010X}", r.0));
        }
        r.is_ok()
    }
}

impl Pantalla {
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn zona(&self) -> RECT {
        RECT { left: self.r.x, top: self.r.y, right: self.r.x + self.r.w, bottom: self.r.y + self.r.h }
    }

    pub fn ensenar(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNA);
        }
    }

    pub unsafe fn muestra(&self, d3d: &ID3D11Device, ctx: &ID3D11DeviceContext) {
        let Ok(t) = self.cadena.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut v = None;
        if d3d.CreateRenderTargetView(&t, None, Some(&mut v)).is_ok() {
            let c = |n: u32| (MUESTRA >> n & 255) as f32 / 255.;
            if let Some(v) = &v {
                ctx.ClearRenderTargetView(v, &[c(16), c(8), c(0), 1.]);
            }
            self.presentar();
        }
    }
}

impl Drop for Pantalla {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

enum Fuente {
    Video(Video),
    Animacion(Animacion),
    Escenario(Box<Escenario>),
}

impl Fuente {
    fn listo(&self) -> bool {
        match self {
            Fuente::Video(v) => v.listo(),
            Fuente::Animacion(_) | Fuente::Escenario(_) => true,
        }
    }
}

unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_CLOSE => {
            RELEVADO.set(wp.0 == 1);
            SALIR.set(Some(BIEN));
        }
        M_ERROR => {
            apuntar(format!("El reproductor falla: {} {:#010X}", wp.0, lp.0 as u32));
            SALIR.set(Some(NO_COMPATIBLE));
        }
        WM_DISPLAYCHANGE => REHACER.set(Some(Instant::now() + Duration::from_millis(800))),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn proceso_pantalla(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            BeginPaint(h, &mut p);
            let _ = EndPaint(h, &p);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

pub fn monitores() -> Vec<Zona> {
    unsafe extern "system" fn uno(_: HMONITOR, _: HDC, r: *mut RECT, v: LPARAM) -> BOOL {
        let r = &*r;
        (*(v.0 as *mut Vec<Zona>)).push(Zona { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top });
        true.into()
    }
    let mut v: Vec<Zona> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(uno), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

pub fn una_sola() -> bool {
    unsafe { FindWindowW(w!("Progman"), PCWSTR::null()) }.is_ok_and(|p| unsafe { GetWindowLongW(p, GWL_EXSTYLE) } as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0)
}

pub unsafe fn sitio() -> Option<(HWND, Option<HWND>)> {
    let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok()?;
    let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None);
    let hija = |p: HWND, tras: Option<HWND>, c: PCWSTR| FindWindowExW(Some(p), tras, c, PCWSTR::null()).ok();
    if una_sola() {
        if let Some(iconos) = hija(progman, None, w!("SHELLDLL_DefView")) {
            if let Some(fondo) = hija(progman, None, w!("WorkerW")) {
                let _ = SetWindowPos(fondo, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            return Some((progman, Some(iconos)));
        }
    }
    let mut h = None;
    while let Ok(v) = FindWindowExW(None, h, PCWSTR::null(), PCWSTR::null()) {
        if hija(v, None, w!("SHELLDLL_DefView")).is_some() {
            if let Ok(f) = FindWindowExW(None, Some(v), w!("WorkerW"), PCWSTR::null()) {
                return Some((f, None));
            }
            return Some((v, hija(v, None, w!("SHELLDLL_DefView"))));
        }
        h = Some(v);
    }
    Some((progman, None))
}

pub unsafe fn grafica(simulada: bool) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut fallo = E_FAIL.into();
    let bgra = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    let todas = [(D3D_DRIVER_TYPE_HARDWARE, bgra | D3D11_CREATE_DEVICE_VIDEO_SUPPORT), (D3D_DRIVER_TYPE_HARDWARE, bgra), (D3D_DRIVER_TYPE_WARP, bgra)];
    for (tipo, marcas) in todas.into_iter().skip(if simulada { 2 } else { 0 }) {
        let (mut d, mut c) = (None, None);
        match D3D11CreateDevice(None, tipo, HMODULE::default(), marcas, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c)) {
            Ok(()) => {
                if let (Some(d), Some(c)) = (d, c) {
                    return Ok((d, c));
                }
            }
            Err(e) => fallo = e,
        }
    }
    Err(fallo)
}

unsafe fn copiar_en(fabrica: &IDXGIFactory2, d3d: &ID3D11Device, hwnd: HWND, medida: (u32, u32)) -> Result<IDXGISwapChain> {
    let d = DXGI_SWAP_CHAIN_DESC {
        BufferDesc: DXGI_MODE_DESC { Width: medida.0, Height: medida.1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, Scaling: DXGI_MODE_SCALING_STRETCHED, ..Default::default() },
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 1,
        OutputWindow: hwnd,
        Windowed: true.into(),
        SwapEffect: DXGI_SWAP_EFFECT_SEQUENTIAL,
        Flags: 0,
    };
    let mut cadena = None;
    fabrica.CreateSwapChain(d3d, &d, &mut cadena).ok()?;
    cadena.ok_or(E_FAIL.into())
}

type Compositor = (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual);

unsafe fn componer_en(fabrica: &IDXGIFactory2, d3d: &ID3D11Device, hwnd: HWND, medida: (u32, u32), ventana: (i32, i32)) -> Result<(IDXGISwapChain, Compositor)> {
    let d = DXGI_SWAP_CHAIN_DESC1 {
        Width: medida.0,
        Height: medida.1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
        AlphaMode: DXGI_ALPHA_MODE_IGNORE,
        ..Default::default()
    };
    let cadena = fabrica.CreateSwapChainForComposition(d3d, &d, None)?;
    let c: IDCompositionDevice = DCompositionCreateDevice(&d3d.cast::<IDXGIDevice>()?)?;
    let destino = c.CreateTargetForHwnd(hwnd, true)?;
    let imagen = c.CreateVisual()?;
    imagen.SetContent(&cadena)?;
    imagen.SetTransform2(&Matrix3x2 { M11: ventana.0 as f32 / medida.0 as f32, M22: ventana.1 as f32 / medida.1 as f32, ..Default::default() })?;
    imagen.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
    destino.SetRoot(&imagen)?;
    c.Commit()?;
    Ok((cadena.cast()?, (c, destino, imagen)))
}

pub unsafe fn ventana(r: &Zona, sitio: Option<(HWND, Option<HWND>)>, capa: bool, sin_copia: bool) -> Result<HWND> {
    let estilo = |b: bool, e: WINDOW_EX_STYLE| if b { e } else { WINDOW_EX_STYLE(0) };
    let hwnd = CreateWindowExW(
        estilo(capa, WS_EX_LAYERED) | estilo(sin_copia, WS_EX_NOREDIRECTIONBITMAP) | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
        CLASE_PANTALLA,
        w!("Fondo de Desktyle"),
        WS_POPUP,
        r.x,
        r.y,
        r.w,
        r.h,
        None,
        None,
        Some(GetModuleHandleW(None)?.into()),
        None,
    )?;
    let opaca = || if capa { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) } else { Ok(()) };
    opaca()?;
    if let Some((padre, iconos)) = sitio {
        let _ = SetWindowLongW(hwnd, GWL_STYLE, WS_CHILD.0 as i32);
        SetParent(hwnd, Some(padre))?;
        opaca()?;
        let mut p = [POINT { x: r.x, y: r.y }];
        MapWindowPoints(None, Some(padre), &mut p);
        SetWindowPos(hwnd, Some(iconos.unwrap_or(HWND_TOP)), p[0].x, p[0].y, r.w, r.h, SWP_NOACTIVATE | SWP_FRAMECHANGED)?;
    } else {
        SetWindowPos(hwnd, Some(HWND_BOTTOM), r.x, r.y, r.w, r.h, SWP_NOACTIVATE)?;
    }
    Ok(hwnd)
}

pub unsafe fn montar(medida: impl Fn(&Zona) -> (u32, u32), d3d: &ID3D11Device, modo: Modo) -> Result<Vec<Pantalla>> {
    let sitio = sitio();
    apuntar(format!("Sitio: {sitio:?}, {modo:?}"));
    let grafica = d3d.cast::<IDXGIDevice>()?.GetAdapter()?;
    if let Ok(d) = grafica.GetDesc() {
        apuntar(format!("Gráfica: {}", String::from_utf16_lossy(&d.Description).split('\0').next().unwrap_or_default()));
    }
    let (capa, sin_copia) = match modo {
        Modo::Copia => (true, false),
        Modo::Compositor { capa, sin_copia } => (capa, sin_copia),
    };
    let fabrica: IDXGIFactory2 = grafica.GetParent()?;
    let mut v = Vec::new();
    for r in monitores() {
        let hwnd = ventana(&r, sitio, capa, sin_copia)?;
        let medida = medida(&r);
        let cadena = match modo {
            Modo::Copia => copiar_en(&fabrica, d3d, hwnd, medida).map(|c| (c, None)),
            Modo::Compositor { .. } => componer_en(&fabrica, d3d, hwnd, medida, (r.w, r.h)).map(|(c, x)| (c, Some(x))),
        };
        let (cadena, compositor) = match cadena {
            Ok(c) => c,
            Err(e) => {
                let _ = DestroyWindow(hwnd);
                return Err(e);
            }
        };
        let _ = fabrica.MakeWindowAssociation(hwnd, DXGI_MWA_NO_WINDOW_CHANGES | DXGI_MWA_NO_ALT_ENTER);
        v.push(Pantalla { hwnd, _compositor: compositor, r, cadena, medida, visible: true });
    }
    if v.is_empty() { Err(E_FAIL.into()) } else { Ok(v) }
}

pub fn se_ve(r: &Zona) -> bool {
    let (nx, ny) = (7, 5);
    (0..nx * ny).any(|i| unsafe {
        let p = POINT { x: r.x + r.w * (i % nx * 2 + 1) / (nx * 2), y: r.y + r.h * (i / nx * 2 + 1) / (ny * 2) };
        de_escritorio(p)
    })
}

pub unsafe fn de_escritorio(p: POINT) -> bool {
    let h = WindowFromPoint(p);
    if h.is_invalid() {
        return false;
    }
    let raiz = GetAncestor(h, GA_ROOT);
    let mut b = [0u16; 64];
    let n = GetClassNameW(if raiz.is_invalid() { h } else { raiz }, &mut b);
    let c = String::from_utf16_lossy(&b[..n as usize]);
    matches!(c.as_str(), "Progman" | "WorkerW" | "#32769" | "ParcelaPanel")
}

pub fn con_bateria() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).is_ok() && s.ACLineStatus == 0 }
}

pub unsafe fn relevar(mia: HWND) {
    let mut h = None;
    while let Ok(v) = FindWindowExW(None, h, CLASE, PCWSTR::null()) {
        if v != mia {
            let _ = PostMessageW(Some(v), WM_CLOSE, WPARAM(1), LPARAM(0));
        }
        h = Some(v);
    }
}

pub fn ejecutar(o: Opciones) -> i32 {
    if !std::path::Path::new(&o.archivo).is_file() {
        return SIN_ARCHIVO;
    }
    vigilar();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, if o.es_web() { COINIT_APARTMENTTHREADED } else { COINIT_MULTITHREADED });
        for (c, p) in [(CLASE, proceso as unsafe extern "system" fn(_, _, _, _) -> _), (CLASE_PANTALLA, proceso_pantalla)] {
            let k = WNDCLASSW { lpszClassName: c, lpfnWndProc: Some(p), hInstance: GetModuleHandleW(None).unwrap_or_default().into(), ..Default::default() };
            RegisterClassW(&k);
        }
        let Ok(avisos) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASE, w!("Fondos de Desktyle"), WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { return SIN_GRAFICA };
        let padre = OpenProcess(PROCESS_SYNCHRONIZE, false, o.padre).ok();
        if o.es_web() {
            return al_acabar(super::web::ejecutar(&o, avisos, padre));
        }
        let Ok((d3d, ctx)) = grafica(false) else {
            apuntar("Sin gráfica".into());
            return SIN_GRAFICA;
        };
        let fuente = if o.animable() {
            Video::abrir(&o, &d3d, &ctx, avisos).map(Fuente::Video)
        } else if let Some(e) = con_efectos(&o, &d3d, &ctx) {
            Ok(Fuente::Escenario(Box::new(e)))
        } else {
            Animacion::abrir(&o).map(Fuente::Animacion)
        };
        let mut fuente = match fuente {
            Ok(f) => f,
            Err(e) => {
                apuntar(format!("No se puede abrir: {e}"));
                return NO_COMPATIBLE;
            }
        };
        let mut pantallas = Vec::new();
        let codigo = bucle(&o, &mut fuente, &d3d, &ctx, &mut pantallas, avisos, padre);
        paso(&"cerrar");
        drop(fuente);
        drop(pantallas);
        al_acabar(codigo)
    }
}

/// `None` without effects or without a real GPU: software rendering would use a whole core.
unsafe fn con_efectos(o: &Opciones, d3d: &ID3D11Device, ctx: &ID3D11DeviceContext) -> Option<Escenario> {
    let de_microsoft = d3d.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.GetDesc()).is_ok_and(|d| d.VendorId == 0x1414);
    if !o.es_escena() || de_microsoft {
        return None;
    }
    let fabrica: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
    Escenario::abrir(o, d3d, ctx, &|b| rgba(&fabrica, b).ok())
}

unsafe fn al_acabar(codigo: i32) -> i32 {
    if !RELEVADO.get() && !una_sola() {
        let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, None, SPIF_UPDATEINIFILE);
    }
    codigo
}

/// High resolution timer. The default one is up to 15 ms late.
struct Reloj(Option<HANDLE>);

impl Reloj {
    unsafe fn nuevo() -> Reloj {
        Reloj(CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).or_else(|_| CreateWaitableTimerExW(None, None, 0, TIMER_ALL_ACCESS.0)).ok())
    }

    unsafe fn poner(&self, falta: Duration) {
        if let Some(h) = self.0 {
            let _ = SetWaitableTimer(h, &-(falta.as_nanos() as i64 / 100).max(1), 0, None, None, false);
        }
    }
}

impl Drop for Reloj {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }
}

pub unsafe fn mensajes() {
    let mut m = MSG::default();
    for n in 0..200 {
        if !PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            break;
        }
        if n == 199 {
            apuntar(format!("Demasiados mensajes: {:#X} para {}", m.message, super::registro::clase(m.hwnd)));
        }
        let _ = TranslateMessage(&m);
        DispatchMessageW(&m);
    }
}

unsafe fn bucle(o: &Opciones, fuente: &mut Fuente, d3d: &ID3D11Device, ctx: &ID3D11DeviceContext, pantallas: &mut Vec<Pantalla>, avisos: HWND, padre: Option<HANDLE>) -> i32 {
    let mut esperas: Vec<HANDLE> = padre.into_iter().collect();
    let reloj = Reloj::nuevo();
    if let (Fuente::Escenario(_), Some(r)) = (&*fuente, &reloj.0) {
        esperas.push(*r);
    }
    let (mut mostradas, mut pausado, mut todas) = (false, false, true);
    let mut repaso = Instant::now();
    let inicio = Instant::now();
    let mut foto: Option<Instant> = None;
    let mut montajes = 0;
    let mut algo_visto = false;
    let mut modos = Modo::todos();
    let mut capas: Option<Capas> = None;
    let mut comprobado = !una_sola();
    if let Some((modo, encima)) = Memoria::leer().filter(|_| !comprobado) {
        modos.retain(|m| *m != modo);
        modos.insert(0, modo);
        capas = Capas::nuevas(encima);
        comprobado = capas.is_some();
    }
    loop {
        paso(&"vuelta");
        if foto.is_some_and(|f| f.elapsed() > Duration::from_secs(6)) {
            foto = None;
            apuntar("A los 6 s:".into());
            escritorio();
        }
        if repaso.elapsed() >= Duration::from_millis(400) {
            repaso = Instant::now();
            let quieto = mostradas && o.pausa_bateria && con_bateria();
            for p in pantallas.iter_mut() {
                let antes = std::mem::replace(&mut p.visible, !quieto && (!mostradas || !o.pausa_tapado || se_ve(&p.r)));
                todas |= !antes && p.visible;
            }
            let pausa = mostradas && !pantallas.iter().any(|p| p.visible);
            if pausa != pausado {
                apuntar(format!("{} a los {} s", if pausa { "En pausa" } else { "Sigue" }, inicio.elapsed().as_secs()));
                pausado = pausa;
                match fuente {
                    Fuente::Video(v) => v.pausar(pausa),
                    Fuente::Escenario(e) => e.pausar(pausa),
                    Fuente::Animacion(_) => {}
                }
            }
            if capas.as_mut().is_some_and(|c| !c.mantener(pantallas.iter().map(|p| p.hwnd))) {
                capas = None;
                comprobado = false;
            }
            if let Fuente::Video(v) = fuente {
                if !pausado {
                    v.repasar();
                }
            }
            if mostradas && pantallas.iter().any(|p| !IsWindow(Some(p.hwnd)).as_bool()) && REHACER.get().is_none() {
                REHACER.set(Some(Instant::now() + Duration::from_millis(1500)));
            }
            if !algo_visto && inicio.elapsed() > Duration::from_secs(20) {
                return NO_COMPATIBLE;
            }
        }
        if mostradas && !comprobado && REHACER.get().is_none() && inicio.elapsed() > Duration::from_secs(1) {
            if let (Some(mut c), Some(p)) = (Capas::nuevas(false), pantallas.first()) {
                let r = p.zona();
                if capas::se_puede(&r) {
                    apuntar(format!("¿Se ve? Windows {}, {:?}", capas::version(), modos[0]));
                    let visto = c.probar(p.hwnd, &r, || p.muestra(d3d, ctx));
                    todas = true;
                    match visto {
                        Visto::Si => {
                            Memoria::guardar(modos[0], c.encima);
                            comprobado = true;
                            capas = Some(c);
                        }
                        Visto::Tapado => {}
                        Visto::No if modos.len() == 1 => comprobado = true,
                        Visto::No => {
                            modos.remove(0);
                            REHACER.set(Some(Instant::now()));
                        }
                    }
                }
            }
        }
        if REHACER.get().is_some_and(|t| Instant::now() >= t) {
            REHACER.set(None);
            pantallas.clear();
            capas = capas.and_then(|c| Capas::nuevas(c.encima));
            (mostradas, pausado) = (false, false);
        }
        if pantallas.is_empty() && REHACER.get().is_none() && (algo_visto || fuente.listo()) {
            algo_visto = true;
            paso(&"montar");
            let medida = |r: &Zona| match &*fuente {
                Fuente::Video(_) => (r.w as u32, r.h as u32),
                Fuente::Animacion(a) => a.medida(o.encaje, (r.w, r.h)),
                Fuente::Escenario(e) => e.medida(o.encaje, (r.w, r.h)),
            };
            match montar(medida, d3d, modos[0]) {
                Ok(v) => (*pantallas, todas, mostradas) = (v, true, false),
                Err(e) => {
                    apuntar(format!("No se puede montar: {e}"));
                    if modos.len() > 1 {
                        modos.remove(0);
                    } else if montajes > 5 {
                        return SIN_GRAFICA;
                    } else {
                        montajes += 1;
                        REHACER.set(Some(Instant::now() + Duration::from_secs(3)));
                    }
                }
            }
        }
        if !pausado && !pantallas.is_empty() {
            let hecho = match fuente {
                Fuente::Video(v) => v.paso(o, pantallas, todas),
                Fuente::Animacion(a) => a.paso(o, ctx, pantallas, todas),
                Fuente::Escenario(e) => e.paso(pantallas, todas),
            };
            if hecho {
                todas = false;
                if !mostradas {
                    mostradas = true;
                    for p in pantallas.iter() {
                        let _ = ShowWindow(p.hwnd, SW_SHOWNA);
                        p.presentar();
                    }
                    todas = true;
                    relevar(avisos);
                    apuntar(format!("Primera imagen a los {} ms", inicio.elapsed().as_millis()));
                    escritorio();
                    foto = Some(Instant::now());
                }
            }
            if d3d.GetDeviceRemovedReason().is_err() {
                return SIN_GRAFICA;
            }
        }

        let ms = match fuente {
            _ if pausado => 400,
            _ if todas => 15,
            Fuente::Video(_) => 8,
            Fuente::Escenario(e) => {
                reloj.poner(e.espera());
                if reloj.0.is_some() { 100 } else { (e.espera().as_millis() as u32).max(1) }
            }
            Fuente::Animacion(a) if a.animada() => (a.espera().as_millis() as u32).clamp(1, 400),
            Fuente::Animacion(_) if !comprobado => 400,
            Fuente::Animacion(_) => 1000,
        };
        paso(&"esperar");
        let r = MsgWaitForMultipleObjectsEx(Some(&esperas), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        if padre.is_some() && r == WAIT_OBJECT_0 {
            return BIEN;
        }
        paso(&"atender mensajes");
        mensajes();
        if let Some(c) = SALIR.get() {
            drop(capas);
            return c;
        }
    }
}
