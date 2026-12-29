//! Web wallpapers with WebView2. Pages are untrusted: they only see their folder and can't open windows, download, navigate or use devices.

use super::capas::{self, Capas, Visto};
use super::opciones::Opciones;
use super::pagina::{medidas, Pagina, SITIO, SITIO_VARIANTE};
use super::pantalla::*;
use super::registro::{apuntar, escritorio};
use super::sonido::{Analizador, Cuadro};
use super::vigia::paso;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{s, Interface, Result, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const PACIENCIA: Duration = Duration::from_secs(25);
const DORMIR: Duration = Duration::from_secs(8);

type Crear = unsafe extern "system" fn(PCWSTR, PCWSTR, *mut std::ffi::c_void, *mut std::ffi::c_void) -> HRESULT;

struct Hoja {
    control: ICoreWebView2Controller,
    compuesta: ICoreWebView2CompositionController,
    web: ICoreWebView2,
    r: Zona,
    ventana: Option<HWND>,
    _compositor: Option<(IDCompositionDevice, IDCompositionTarget, IDCompositionVisual)>,
    cargada: Rc<Cell<bool>>,
    con_sonido: Rc<Cell<bool>>,
    pausa: Option<Instant>,
    dormida: bool,
}

impl Drop for Hoja {
    fn drop(&mut self) {
        unsafe {
            let _ = self.control.Close();
            if let Some(h) = self.ventana {
                let _ = DestroyWindow(h);
            }
        }
    }
}

unsafe fn atender(mut listo: impl FnMut() -> bool, tiempo: Duration) -> bool {
    let fin = Instant::now() + tiempo;
    loop {
        paso(&"esperar a la página");
        if listo() {
            return true;
        }
        if Instant::now() >= fin || SALIR.get().is_some() {
            return false;
        }
        MsgWaitForMultipleObjectsEx(None, 50, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        mensajes();
    }
}

unsafe fn entorno() -> std::result::Result<ICoreWebView2Environment3, i32> {
    let dll = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("WebView2Loader.dll"))).filter(|p| p.is_file()).ok_or(SIN_CARGADOR)?;
    let crear = LoadLibraryExW(&HSTRING::from(dll.as_os_str()), None, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)
        .ok()
        .and_then(|m| GetProcAddress(m, s!("CreateCoreWebView2EnvironmentWithOptions")))
        .ok_or(SIN_CARGADOR)?;
    let crear: Crear = std::mem::transmute(crear);
    let datos = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(SIN_WEB)?).join("Desktyle").join("web");
    let _ = std::fs::create_dir_all(&datos);

    let o = CoreWebView2EnvironmentOptions::default();
    o.set_additional_browser_arguments("--autoplay-policy=no-user-gesture-required --disable-features=CalculateNativeWinOcclusion".into());
    let o: ICoreWebView2EnvironmentOptions = o.into();
    let hecho = Rc::new(RefCell::new(None));
    let h = hecho.clone();
    let al_acabar = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, e| {
        *h.borrow_mut() = Some(r.and_then(|_| e.ok_or(E_POINTER.into())));
        Ok(())
    }));
    let datos = HSTRING::from(datos.as_os_str());
    let r = crear(PCWSTR::null(), PCWSTR(datos.as_ptr()), o.as_raw(), al_acabar.as_raw());
    if r.is_err() {
        apuntar(format!("WebView2 no está o no arranca: {:#010X}", r.0));
        return Err(SIN_WEB);
    }
    atender(|| hecho.borrow().is_some(), PACIENCIA);
    let e = hecho.borrow_mut().take();
    match e {
        Some(Ok(e)) => {
            let mut v = PWSTR::null();
            if e.BrowserVersionString(&mut v).is_ok() {
                apuntar(format!("WebView2 {}", take_pwstr(v)));
            }
            e.cast().map_err(|_| SIN_WEB)
        }
        Some(Err(e)) => {
            apuntar(format!("WebView2 no arranca: {e}"));
            Err(SIN_WEB)
        }
        None => Err(SIN_WEB),
    }
}

unsafe fn hoja(e: &ICoreWebView2Environment3, avisos: HWND, r: Zona, p: &Pagina, o: &Opciones) -> Result<Hoja> {
    let hecho = Rc::new(RefCell::new(None));
    let h = hecho.clone();
    e.CreateCoreWebView2CompositionController(
        avisos,
        &CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |r, c| {
            *h.borrow_mut() = Some(r.and_then(|_| c.ok_or(E_POINTER.into())));
            Ok(())
        })),
    )?;
    atender(|| hecho.borrow().is_some(), PACIENCIA);
    let compuesta: ICoreWebView2CompositionController = hecho.borrow_mut().take().unwrap_or(Err(E_ABORT.into()))?;
    let control: ICoreWebView2Controller = compuesta.cast()?;
    let web = control.CoreWebView2()?;
    let (cargada, con_sonido) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    let nueva = Hoja { control, compuesta, web, r, ventana: None, _compositor: None, cargada, con_sonido, pausa: None, dormida: false };
    let web = &nueva.web;

    if let Ok(c) = nueva.control.cast::<ICoreWebView2Controller3>() {
        c.SetShouldDetectMonitorScaleChanges(false)?;
        c.SetRasterizationScale(1.)?;
        c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 })?;
    }
    nueva.control.SetBounds(RECT { left: 0, top: 0, right: r.w, bottom: r.h })?;

    let a = web.Settings()?;
    a.SetAreDefaultContextMenusEnabled(false)?;
    a.SetAreDefaultScriptDialogsEnabled(false)?;
    a.SetAreDevToolsEnabled(false)?;
    a.SetAreHostObjectsAllowed(false)?;
    a.SetIsStatusBarEnabled(false)?;
    a.SetIsZoomControlEnabled(false)?;
    a.SetIsWebMessageEnabled(true)?;

    let mut t = 0;
    web.add_PermissionRequested(
        &PermissionRequestedEventHandler::create(Box::new(|_, a| a.map_or(Ok(()), |a| a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)))),
        &mut t,
    )?;
    web.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_, a| a.map_or(Ok(()), |a| a.SetHandled(true)))), &mut t)?;
    web.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(|_, a| {
            let Some(a) = a else { return Ok(()) };
            let mut u = PWSTR::null();
            a.Uri(&mut u)?;
            let u = take_pwstr(u);
            if u.starts_with(&format!("https://{SITIO}/")) || u.starts_with("about:") {
                return Ok(());
            }
            apuntar("La página quería ir a otro sitio".into());
            a.SetCancel(true)
        })),
        &mut t,
    )?;
    let c = nueva.cargada.clone();
    web.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |_, a| {
            let mut bien = windows::core::BOOL(0);
            let mut estado = COREWEBVIEW2_WEB_ERROR_STATUS::default();
            if let Some(a) = a {
                a.IsSuccess(&mut bien)?;
                a.WebErrorStatus(&mut estado)?;
            }
            apuntar(format!("Página cargada: {}, {}", bien.as_bool(), estado.0));
            c.set(true);
            Ok(())
        })),
        &mut t,
    )?;
    let c = nueva.con_sonido.clone();
    web.add_WebMessageReceived(
        &WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
            let mut m = PWSTR::null();
            if a.is_some_and(|a| a.TryGetWebMessageAsString(&mut m).is_ok()) && take_pwstr(m) == "sonido" {
                c.set(true);
            }
            Ok(())
        })),
        &mut t,
    )?;
    web.add_ProcessFailed(
        &ProcessFailedEventHandler::create(Box::new(|_, a| {
            let mut que = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(a) = a {
                a.ProcessFailedKind(&mut que)?;
            }
            apuntar(format!("Se ha caído un proceso de la página: {}", que.0));
            if [COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED].contains(&que) {
                SALIR.set(Some(PAGINA_CAIDA));
            }
            Ok(())
        })),
        &mut t,
    )?;
    if let Ok(w4) = web.cast::<ICoreWebView2_4>() {
        w4.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(|_, a| a.map_or(Ok(()), |a| a.SetCancel(true)))), &mut t)?;
    }
    if let Ok(w8) = web.cast::<ICoreWebView2_8>() {
        w8.SetIsMuted(o.volumen == 0)?;
    }
    let w3: ICoreWebView2_3 = web.cast()?;
    for (sitio, dir) in [(SITIO, Some(&p.carpeta)), (SITIO_VARIANTE, p.variante.as_ref())] {
        if let Some(d) = dir {
            w3.SetVirtualHostNameToFolderMapping(&HSTRING::from(sitio), &HSTRING::from(d.as_os_str()), COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW)?;
        }
    }
    let listo = Rc::new(Cell::new(false));
    let l = listo.clone();
    web.AddScriptToExecuteOnDocumentCreated(
        &HSTRING::from(p.guion(o.fps, o.volumen)),
        &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| {
            l.set(true);
            Ok(())
        })),
    )?;
    atender(|| listo.get(), PACIENCIA);
    web.Navigate(&HSTRING::from(p.direccion()))?;
    Ok(nueva)
}

impl Hoja {
    unsafe fn ensenar(&mut self, d3d: &ID3D11Device, modo: (bool, bool)) -> Result<()> {
        let h = ventana(&self.r, sitio(), modo.0, modo.1)?;
        self.ventana = Some(h);
        let d: IDCompositionDevice = DCompositionCreateDevice(&d3d.cast::<IDXGIDevice>()?)?;
        let destino = d.CreateTargetForHwnd(h, true)?;
        let raiz = d.CreateVisual()?;
        destino.SetRoot(&raiz)?;
        self.compuesta.SetRootVisualTarget(&raiz)?;
        d.Commit()?;
        self._compositor = Some((d, destino, raiz));
        let _ = ShowWindow(h, SW_SHOWNA);
        Ok(())
    }

    fn mandar(&self, json: &str) {
        unsafe {
            let _ = self.web.PostWebMessageAsJson(&HSTRING::from(json));
        }
    }

    unsafe fn pausar(&mut self, si: bool, tapada: bool) {
        let cambia = si != self.pausa.is_some();
        if cambia {
            self.pausa = si.then(Instant::now);
            apuntar(if si { "Página en pausa" } else { "Página en marcha" }.into());
        }
        if cambia && si {
            self.mandar("{\"pausa\":true}");
        }
        let dormir = tapada && self.pausa.is_some_and(|p| p.elapsed() > DORMIR);
        if dormir != self.dormida {
            self.dormida = dormir;
            if let Ok(w3) = self.web.cast::<ICoreWebView2_3>() {
                if dormir {
                    let _ = self.control.SetIsVisible(false);
                    let _ = w3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
                } else {
                    let _ = w3.Resume();
                    let _ = self.control.SetIsVisible(true);
                }
            }
        }
        if cambia && !si {
            self.mandar("{\"pausa\":false}");
        }
    }
}

pub struct Medidor {
    medidor: Option<IAudioMeterInformation>,
    cuando: Option<Instant>,
    analizador: Analizador,
    cuadro: Cuadro,
    antes: Instant,
    mudo: bool,
}

impl Medidor {
    pub fn nuevo() -> Medidor {
        Medidor { medidor: None, cuando: None, analizador: Analizador::nuevo(48000.), cuadro: Cuadro::default(), antes: Instant::now(), mudo: false }
    }

    unsafe fn abrir() -> Result<IAudioMeterInformation> {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }

    pub unsafe fn medir(&mut self) {
        if self.cuando.is_none_or(|c| c.elapsed() > Duration::from_secs(4)) {
            (self.cuando, self.medidor) = (Some(Instant::now()), Self::abrir().ok());
        }
        let dt = std::mem::replace(&mut self.antes, Instant::now()).elapsed().as_secs_f32().min(0.2);
        let pico = self.medidor.as_ref().and_then(|m| m.GetPeakValue().ok()).unwrap_or(0.);
        self.analizador.anotar(pico, dt);
        self.analizador.avanzar_con_pico(&mut self.cuadro, dt);
    }

    pub fn dieciseis(&self) -> [f32; 16] {
        let b = &self.cuadro.bandas[1];
        std::array::from_fn(|i| b[i * 3..i * 3 + 3].iter().sum::<f32>() / 3.)
    }

    unsafe fn leer(&mut self) -> Option<String> {
        self.medir();
        let mudo = self.cuadro.nivel == 0.;
        if std::mem::replace(&mut self.mudo, mudo) && mudo {
            return None;
        }
        Some(medidas(&self.cuadro.bandas[1]))
    }
}

unsafe fn elegir(d3d: &ID3D11Device, avisos: HWND) -> ((bool, bool), Option<Capas>) {
    let de = |m: Modo| match m {
        Modo::Compositor { capa, sin_copia } => (capa, sin_copia),
        Modo::Copia => (false, true),
    };
    if !una_sola() {
        return ((false, true), None);
    }
    if let Some((modo, encima)) = Memoria::leer() {
        return (de(modo), Capas::nuevas(encima));
    }
    for modo in Modo::todos().into_iter().filter(|m| *m != Modo::Copia) {
        let Ok(v) = montar(|r| (r.w as u32, r.h as u32), d3d, modo) else { continue };
        for p in &v {
            p.ensenar();
        }
        relevar(avisos);
        let (Some(p), Some(mut c), Ok(ctx)) = (v.first(), Capas::nuevas(false), d3d.GetImmediateContext()) else { break };
        let r = p.zona();
        if !capas::se_puede(&r) {
            break;
        }
        if c.probar(p.hwnd(), &r, || p.muestra(d3d, &ctx)) == Visto::Si {
            Memoria::guardar(modo, c.encima);
            return (de(modo), Some(c));
        }
    }
    ((true, true), Capas::nuevas(false))
}

pub unsafe fn ejecutar(o: &Opciones, avisos: HWND, padre: Option<HANDLE>) -> i32 {
    let Some(p) = Pagina::abrir(std::path::Path::new(&o.archivo)) else { return NO_COMPATIBLE };
    apuntar(format!("Página con {} ajustes, variante: {}", p.propiedades.len(), p.variante.is_some()));
    let Ok((d3d, _)) = grafica(false) else { return SIN_GRAFICA };
    let e = match entorno() {
        Ok(e) => e,
        Err(c) => return SALIR.get().unwrap_or(c),
    };
    let inicio = Instant::now();
    let mut fallos = 0;
    let (modo, mut capas) = elegir(&d3d, avisos);
    loop {
        let r = una_vez(o, &p, &e, &d3d, avisos, padre, modo, &mut capas, inicio);
        match r {
            Ok(Some(c)) => return c,
            Ok(None) => fallos = 0,
            Err(e) => {
                apuntar(format!("No se puede enseñar la página: {e}"));
                fallos += 1;
                if fallos > 3 {
                    return NO_COMPATIBLE;
                }
            }
        }
        if atender(|| false, Duration::from_millis(1500)) || SALIR.get().is_some() {
            return SALIR.get().unwrap_or(BIEN);
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn una_vez(o: &Opciones, p: &Pagina, e: &ICoreWebView2Environment3, d3d: &ID3D11Device, avisos: HWND, padre: Option<HANDLE>, modo: (bool, bool), capas: &mut Option<Capas>, inicio: Instant) -> Result<Option<i32>> {
    REHACER.set(None);
    let mut hojas = Vec::new();
    for r in monitores() {
        hojas.push(hoja(e, avisos, r, p, o)?);
    }
    atender(|| hojas.iter().all(|h| h.cargada.get()), PACIENCIA);
    if let Some(c) = SALIR.get() {
        return Ok(Some(c));
    }
    for h in &mut hojas {
        h.ensenar(d3d, modo)?;
    }
    if let Some(c) = capas.as_mut() {
        c.mantener(hojas.iter().filter_map(|h| h.ventana));
    }
    atender(|| false, Duration::from_millis(350));
    relevar(avisos);
    apuntar(format!("Página a la vista a los {} ms", inicio.elapsed().as_millis()));
    escritorio();

    let esperas: Vec<HANDLE> = padre.into_iter().collect();
    let mut repaso = Instant::now() - Duration::from_secs(1);
    let mut raton = POINT::default();
    let mut medidor = Medidor::nuevo();
    loop {
        paso(&"vuelta de la página");
        if repaso.elapsed() >= Duration::from_millis(400) {
            repaso = Instant::now();
            let quieto = o.pausa_bateria && con_bateria();
            for h in &mut hojas {
                let tapada = o.pausa_tapado && !se_ve(&h.r);
                h.pausar(quieto || tapada, tapada);
            }
            if let Some(c) = capas.as_mut() {
                c.mantener(hojas.iter().filter_map(|h| h.ventana));
            }
            if hojas.iter().any(|h| h.ventana.is_some_and(|v| !IsWindow(Some(v)).as_bool())) {
                return Ok(None);
            }
        }
        if REHACER.get().is_some_and(|t| Instant::now() >= t) {
            return Ok(None);
        }
        let activas = hojas.iter().any(|h| h.pausa.is_none());
        let sonido = hojas.iter().any(|h| h.pausa.is_none() && h.con_sonido.get());
        if activas {
            let mut q = POINT::default();
            if GetCursorPos(&mut q).is_ok() && q != raton {
                raton = q;
                if de_escritorio(q) {
                    for h in hojas.iter().filter(|h| h.pausa.is_none()) {
                        let (x, y) = (q.x - h.r.x, q.y - h.r.y);
                        if (0..h.r.w).contains(&x) && (0..h.r.h).contains(&y) {
                            let _ = h.compuesta.SendMouseInput(COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE, 0, POINT { x, y });
                        }
                    }
                }
            }
        }
        if sonido {
            if let Some(m) = medidor.leer() {
                hojas.iter().filter(|h| h.pausa.is_none() && h.con_sonido.get()).for_each(|h| h.mandar(&m));
            }
        }
        let ms = if activas { 33 } else { 400 };
        let r = MsgWaitForMultipleObjectsEx(Some(&esperas), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        if !esperas.is_empty() && r == WAIT_OBJECT_0 {
            return Ok(Some(BIEN));
        }
        mensajes();
        if let Some(c) = SALIR.get() {
            return Ok(Some(c));
        }
    }
}
