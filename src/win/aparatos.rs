//! Data for the taskbar panels: sound outputs, networks, Bluetooth and brightness.

use crate::pilas::{ordenar, Aparato, Forma};
use std::ffi::c_void;
use windows::core::{Interface, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationKind};
use windows::Foundation::IPropertyValue;
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::DEVPKEY_Device_ContainerId;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::*;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::{NetworkOperatorTetheringManager, TetheringCapability, TetheringOperationalState};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::*;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::IO::DeviceIoControl;

fn texto(p: windows::core::Result<windows::core::PWSTR>) -> String {
    let Ok(p) = p else { return String::new() };
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Salida {
    pub id: String,
    pub nombre: String,
    pub puesta: bool,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Programa {
    pub pid: u32,
    pub nombre: String,
    pub nivel: f32,
    pub silencio: bool,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sonido {
    pub salidas: Vec<Salida>,
    pub programas: Vec<Programa>,
}

unsafe fn enumerador() -> windows::core::Result<IMMDeviceEnumerator> {
    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
}

unsafe fn sesiones(mut f: impl FnMut(u32, &ISimpleAudioVolume, &IAudioSessionControl2)) -> windows::core::Result<()> {
    let d = enumerador()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
    let s = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
    for i in 0..s.GetCount()? {
        let Ok(c) = s.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
        let Ok(v) = c.cast::<ISimpleAudioVolume>() else { continue };
        if c.GetState().is_ok_and(|e| e != AudioSessionStateExpired) {
            f(c.GetProcessId().unwrap_or(0), &v, &c);
        }
    }
    Ok(())
}

pub fn sonido() -> Sonido {
    if cfg!(feature = "wine") {
        let p = |pid, n: &str, nivel| Programa { pid, nombre: n.into(), nivel, silencio: pid == 3 };
        let s = |n: &str, puesta| Salida { id: n.into(), nombre: n.into(), puesta };
        return Sonido { salidas: vec![s("Speakers", true), s("Headphones", false)], programas: vec![p(0, "System sounds", 1.), p(2, "Browser", 0.7), p(3, "Music", 0.35)] };
    }
    let mut r = Sonido::default();
    unsafe {
        let _ = || -> windows::core::Result<()> {
            let e = enumerador()?;
            let puesta = e.GetDefaultAudioEndpoint(eRender, eConsole).map(|d| texto(d.GetId())).unwrap_or_default();
            let v = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..v.GetCount()? {
                let d = v.Item(i)?;
                let id = texto(d.GetId());
                let nombre = d.OpenPropertyStore(STGM_READ).and_then(|p| p.GetValue(&PKEY_Device_FriendlyName)).and_then(|v| PropVariantToStringAlloc(&v));
                r.salidas.push(Salida { nombre: texto(nombre), puesta: id == puesta, id });
            }
            Ok(())
        }();
        let _ = sesiones(|pid, v, c| {
            let sistema = pid == 0 || c.IsSystemSoundsSession() == S_OK;
            let (nivel, silencio) = (v.GetMasterVolume().unwrap_or(0.), v.GetMute().is_ok_and(|m| m.as_bool()));
            let pid = if sistema { 0 } else { pid };
            if r.programas.iter().any(|p| p.pid == pid) {
                return;
            }
            let nombre = if sistema { crate::idioma::t("Sonidos del sistema").into() } else { nombre_de(pid) };
            if !nombre.is_empty() && !r.programas.iter().any(|p| p.nombre == nombre) {
                r.programas.push(Programa { pid, nombre, nivel, silencio });
            }
        });
    }
    r
}

fn nombre_de(pid: u32) -> String {
    unsafe {
        let exe = super::dock::archivo_de(pid);
        let corto = exe.rsplit('\\').next().unwrap_or_default().trim_end_matches(".exe").to_string();
        let r = HSTRING::from(&exe);
        let n = GetFileVersionInfoSizeW(&r, None);
        let mut b = vec![0u8; n as usize];
        if n == 0 || GetFileVersionInfoW(&r, None, n, b.as_mut_ptr().cast()).is_err() {
            return corto;
        }
        let (mut p, mut l) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(b.as_ptr().cast(), windows::core::w!("\\VarFileInfo\\Translation"), &mut p, &mut l).as_bool() || l < 4 {
            return corto;
        }
        let (a, c) = (*(p as *const u16), *(p as *const u16).add(1));
        let que = HSTRING::from(format!("\\StringFileInfo\\{a:04x}{c:04x}\\FileDescription"));
        if !VerQueryValueW(b.as_ptr().cast(), &que, &mut p, &mut l).as_bool() || l < 2 {
            return corto;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, l as usize - 1));
        if s.trim().is_empty() { corto } else { s.trim().into() }
    }
}

pub fn nivel_de(p: &Programa, nivel: f32, silencio: bool) {
    let hacer = |v: &ISimpleAudioVolume| unsafe {
        let _ = v.SetMasterVolume(nivel.clamp(0., 1.), std::ptr::null());
        let _ = v.SetMute(silencio, std::ptr::null());
    };
    unsafe {
        let _ = sesiones(|pid, v, c| {
            let suya = if p.pid == 0 { c.IsSystemSoundsSession() == S_OK } else { pid == p.pid || pid != 0 && nombre_de(pid) == p.nombre };
            if suya {
                hacer(v);
            }
        });
    }
}

/// Undocumented interface (IPolicyConfig), unchanged since Windows 7.
pub fn poner_salida(id: &str) -> bool {
    const CLASE: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const POLITICA: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    unsafe {
        let Ok(u) = CoCreateInstance::<_, windows::core::IUnknown>(&CLASE, None, CLSCTX_ALL) else { return false };
        let mut p: *mut c_void = std::ptr::null_mut();
        if u.query(&POLITICA, &mut p).is_err() || p.is_null() {
            return false;
        }
        let p = windows::core::IUnknown::from_raw(p);
        type Poner = unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT;
        let tabla = *(p.as_raw() as *const *const *const c_void);
        let f: Poner = std::mem::transmute(*tabla.add(13));
        let id = HSTRING::from(id);
        [eConsole, eMultimedia, eCommunications].into_iter().all(|r| f(p.as_raw(), PCWSTR(id.as_ptr()), r).is_ok())
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Wifi {
    pub nombre: String,
    pub fuerza: u32,
    pub con_clave: bool,
    pub conectada: bool,
    pub perfil: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Redes {
    pub wifi: Option<bool>,
    pub lista: Vec<Wifi>,
    pub sin_permiso: bool,
    pub zona: Option<bool>,
}

macro_rules! de_wlan {
    ($m:expr, $n:literal, fn($($t:ty),*) -> $r:ty) => {{
        let f = GetProcAddress($m, windows::core::s!($n))?;
        std::mem::transmute::<_, unsafe extern "system" fn($($t),*) -> $r>(f)
    }};
}

struct Wlan {
    m: HMODULE,
    h: HANDLE,
    adaptador: GUID,
}

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            if let Some(f) = GetProcAddress(self.m, windows::core::s!("WlanCloseHandle")) {
                let f: unsafe extern "system" fn(HANDLE, *const c_void) -> u32 = std::mem::transmute(f);
                f(self.h, std::ptr::null());
            }
            let _ = FreeLibrary(self.m);
        }
    }
}

impl Wlan {
    unsafe fn abrir() -> Option<Wlan> {
        let m = LoadLibraryExW(windows::core::w!("wlanapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let abrir = de_wlan!(m, "WlanOpenHandle", fn(u32, *const c_void, *mut u32, *mut HANDLE) -> u32);
        let (mut v, mut h) = (0, HANDLE::default());
        if abrir(2, std::ptr::null(), &mut v, &mut h) != 0 {
            let _ = FreeLibrary(m);
            return None;
        }
        let mut w = Wlan { m, h, adaptador: GUID::zeroed() };
        let mirar = de_wlan!(m, "WlanEnumInterfaces", fn(HANDLE, *const c_void, *mut *mut WLAN_INTERFACE_INFO_LIST) -> u32);
        let mut l = std::ptr::null_mut();
        if mirar(h, std::ptr::null(), &mut l) != 0 || l.is_null() {
            return None;
        }
        let hay = (*l).dwNumberOfItems > 0;
        if hay {
            w.adaptador = (*l).InterfaceInfo[0].InterfaceGuid;
        }
        w.soltar(l.cast());
        hay.then_some(w)
    }

    unsafe fn soltar(&self, p: *const c_void) {
        if let Some(f) = GetProcAddress(self.m, windows::core::s!("WlanFreeMemory")) {
            std::mem::transmute::<_, unsafe extern "system" fn(*const c_void)>(f)(p);
        }
    }

    unsafe fn redes(&self) -> Option<Result<Vec<Wifi>, u32>> {
        let f = de_wlan!(self.m, "WlanGetAvailableNetworkList", fn(HANDLE, *const GUID, u32, *const c_void, *mut *mut WLAN_AVAILABLE_NETWORK_LIST) -> u32);
        let mut l = std::ptr::null_mut();
        let r = f(self.h, &self.adaptador, 0, std::ptr::null(), &mut l);
        if r != 0 || l.is_null() {
            return Some(Err(r));
        }
        let todas = std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize);
        let mut v: Vec<Wifi> = vec![];
        for n in todas {
            let largo = (n.dot11Ssid.uSSIDLength as usize).min(32);
            let nombre = String::from_utf8_lossy(&n.dot11Ssid.ucSSID[..largo]).trim().to_string();
            if nombre.is_empty() {
                continue;
            }
            let perfil = Some(super::util::de_z(&n.strProfileName)).filter(|p| !p.is_empty());
            let w = Wifi { nombre, fuerza: n.wlanSignalQuality, con_clave: n.bSecurityEnabled.as_bool(), conectada: n.dwFlags & 1 != 0, perfil };
            match v.iter_mut().find(|x| x.nombre == w.nombre) {
                Some(x) => {
                    x.conectada |= w.conectada;
                    x.fuerza = x.fuerza.max(w.fuerza);
                    x.perfil = x.perfil.take().or(w.perfil);
                }
                None => v.push(w),
            }
        }
        self.soltar(l.cast());
        v.sort_by_key(|w| (!w.conectada, std::cmp::Reverse(w.fuerza)));
        Some(Ok(v))
    }

    unsafe fn buscar(&self) -> Option<u32> {
        let f = de_wlan!(self.m, "WlanScan", fn(HANDLE, *const GUID, *const c_void, *const c_void, *const c_void) -> u32);
        Some(f(self.h, &self.adaptador, std::ptr::null(), std::ptr::null(), std::ptr::null()))
    }

    unsafe fn conectar(&self, perfil: &str) -> Option<u32> {
        let f = de_wlan!(self.m, "WlanConnect", fn(HANDLE, *const GUID, *const WLAN_CONNECTION_PARAMETERS, *const c_void) -> u32);
        let p = HSTRING::from(perfil);
        let c = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(p.as_ptr()), dot11BssType: dot11_BSS_type_any, ..Default::default() };
        Some(f(self.h, &self.adaptador, &c, std::ptr::null()))
    }

    unsafe fn soltar_red(&self) -> Option<u32> {
        let f = de_wlan!(self.m, "WlanDisconnect", fn(HANDLE, *const GUID, *const c_void) -> u32);
        Some(f(self.h, &self.adaptador, std::ptr::null()))
    }
}

pub fn redes() -> Redes {
    if cfg!(feature = "wine") {
        let w = |n: &str, fuerza, conectada, perfil: bool| Wifi { nombre: n.into(), fuerza, con_clave: true, conectada, perfil: perfil.then(|| n.into()) };
        return Redes { wifi: Some(true), lista: vec![w("Home", 90, true, true), w("Studio", 60, false, true), w("Coffee shop", 20, false, false)], sin_permiso: false, zona: Some(false) };
    }
    unsafe {
        let Some(w) = Wlan::abrir() else { return Redes { zona: zona(), ..Default::default() } };
        w.buscar();
        let mut r = Redes { wifi: radio(RadioKind::WiFi).or(Some(true)), zona: zona(), ..Default::default() };
        match w.redes() {
            Some(Ok(v)) => r.lista = v,
            Some(Err(e)) => r.sin_permiso = e == ERROR_ACCESS_DENIED.0,
            None => {}
        }
        r
    }
}

pub fn conectar(perfil: &str) -> bool {
    unsafe { Wlan::abrir().and_then(|w| w.conectar(perfil)) == Some(0) }
}

pub fn desconectar() -> bool {
    unsafe { Wlan::abrir().and_then(|w| w.soltar_red()) == Some(0) }
}

fn compartir() -> windows::core::Result<NetworkOperatorTetheringManager> {
    let p = NetworkInformation::GetInternetConnectionProfile()?;
    if NetworkOperatorTetheringManager::GetTetheringCapabilityFromConnectionProfile(&p)? != TetheringCapability::Enabled {
        return Err(E_NOTIMPL.into());
    }
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&p)
}

fn zona() -> Option<bool> {
    let e = compartir().ok()?.TetheringOperationalState().ok()?;
    Some(matches!(e, TetheringOperationalState::On | TetheringOperationalState::InTransition))
}

pub fn poner_zona(si: bool) -> bool {
    let hacer = || -> windows::core::Result<()> {
        let c = compartir()?;
        if si { c.StartTetheringAsync()? } else { c.StopTetheringAsync()? }.join()?;
        Ok(())
    };
    hacer().is_ok()
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Bluetooth {
    pub encendido: Option<bool>,
    pub aparatos: Vec<Aparato>,
}

fn la_radio(clase: RadioKind) -> Option<Radio> {
    Radio::GetRadiosAsync().ok()?.join().ok()?.into_iter().find(|r| r.Kind() == Ok(clase))
}

fn radio(clase: RadioKind) -> Option<bool> {
    la_radio(clase).and_then(|r| r.State().ok()).map(|e| e == RadioState::On)
}

fn poner_radio(clase: RadioKind, si: bool) -> bool {
    let hacer = || -> windows::core::Result<()> {
        Radio::RequestAccessAsync()?.join()?;
        if let Some(r) = la_radio(clase) {
            r.SetStateAsync(if si { RadioState::On } else { RadioState::Off })?.join()?;
        }
        Ok(())
    };
    hacer().is_ok()
}

pub fn poner_bluetooth(si: bool) -> bool {
    poner_radio(RadioKind::Bluetooth, si)
}

pub fn poner_wifi(si: bool) -> bool {
    poner_radio(RadioKind::WiFi, si)
}

pub fn bluetooth() -> Bluetooth {
    let encendido = if cfg!(feature = "wine") { Some(true) } else { radio(RadioKind::Bluetooth) };
    Bluetooth { encendido, aparatos: if encendido.is_some() { con_bateria(false) } else { vec![] } }
}

/// Asks the audio driver, so it only works with audio devices.
pub fn enlazar(nombre: &str, si: bool) -> bool {
    const DEL_SONIDO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
    let hacer = || unsafe {
        let e = enumerador()?;
        let v = e.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0))?;
        let mut n = 0;
        for i in 0..v.GetCount()? {
            let uno = || -> windows::core::Result<()> {
                let d = v.Item(i)?;
                let suyo = d.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?;
                if !texto(PropVariantToStringAlloc(&suyo)).contains(nombre) {
                    return Err(E_NOTIMPL.into());
                }
                let otro = d.Activate::<IDeviceTopology>(CLSCTX_ALL, None)?.GetConnector(0)?.GetConnectedTo()?;
                let aparato = e.GetDevice(&HSTRING::from(texto(otro.cast::<IPart>()?.GetTopologyObject()?.GetDeviceId())))?;
                let c: IKsControl = aparato.Activate(CLSCTX_ALL, None)?;
                let mut p = KSIDENTIFIER::default();
                p.Anonymous.Anonymous = KSIDENTIFIER_0_0 { Set: DEL_SONIDO, Id: !si as u32, Flags: KSPROPERTY_TYPE_GET };
                let mut b = 0;
                c.KsProperty(&p, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut b)
            };
            n += uno().is_ok() as i32;
        }
        windows::core::Result::Ok(n)
    };
    !nombre.is_empty() && hacer().is_ok_and(|n| n > 0)
}

pub fn con_bateria(solo_conectados: bool) -> Vec<Aparato> {
    if cfg!(feature = "wine") {
        let t = std::fs::read_to_string("Z:\\tmp\\pilas.txt").unwrap_or_else(|_| "Headphones|1|80\nController|1|45".into());
        let v = t.lines().filter_map(|l| {
            let mut c = l.split('|');
            let nombre = c.next()?.to_string();
            let conectado = c.next()? == "1";
            Some((0, Aparato { conectado, bateria: c.next()?.parse().ok(), forma: Forma::de(&[], &nombre), nombre }))
        });
        return ordenar(v.filter(|a| a.1.conectado || !solo_conectados).collect());
    }
    let conectados = enlazados(true).unwrap_or_default();
    let todos = if solo_conectados { conectados.clone() } else { enlazados(false).unwrap_or_default() };
    if todos.is_empty() {
        return vec![];
    }
    let pilas = if conectados.is_empty() { vec![] } else { unsafe { pilas() } };
    let v = todos.into_iter().map(|(de, nombre, forma)| {
        let conectado = conectados.iter().any(|c| if de != 0 { c.0 == de } else { c.1 == nombre });
        let bateria = pilas.iter().find(|p| de != 0 && p.0 == de).map(|p| p.1);
        (de, Aparato { nombre, conectado, bateria, forma })
    });
    ordenar(v.collect())
}

pub fn filtro(conectado: bool) -> String {
    let clases = "(System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" OR System.Devices.Aep.ProtocolId:=\"{bb7bb05e-5972-42b5-94fc-76eaa7084d49}\")";
    let si = "System.StructuredQueryType.Boolean#True";
    let mut q = format!("{clases} AND System.Devices.Aep.IsPaired:={si}");
    if conectado {
        q += &format!(" AND System.Devices.Aep.IsConnected:={si}");
    }
    q
}

fn enlazados(conectado: bool) -> windows::core::Result<Vec<(u128, String, Forma)>> {
    let q = filtro(conectado);
    let (contenedor, categoria) = (HSTRING::from("System.Devices.Aep.ContainerId"), HSTRING::from("System.Devices.Aep.Category"));
    let pide: windows_collections::IIterable<HSTRING> = vec![contenedor.clone(), categoria.clone()].into();
    let v = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(&HSTRING::from(q), &pide, DeviceInformationKind::AssociationEndpoint)?.join()?;
    let mut r = vec![];
    for d in v {
        let nombre = d.Name().map(|n| n.to_string()).unwrap_or_default();
        if nombre.is_empty() {
            continue;
        }
        let dato = |n: &HSTRING| d.Properties().and_then(|p| p.Lookup(n)).and_then(|x| x.cast::<IPropertyValue>());
        let de = dato(&contenedor).and_then(|x| x.GetGuid()).map_or(0, |g| g.to_u128());
        let mut c = windows::core::Array::<HSTRING>::new();
        let _ = dato(&categoria).and_then(|x| x.GetStringArray(&mut c));
        let c: Vec<String> = c.iter().map(|x| x.to_string()).collect();
        r.push((de, nombre.clone(), Forma::de(&c, &nombre)));
    }
    Ok(r)
}

unsafe fn pilas() -> Vec<(u128, u8)> {
    const BATERIA: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
    let mut r = vec![];
    for rama in ["BTHENUM", "BTHLE", "BTHLEDEVICE", "BTHHFENUM"] {
        let (rama, que) = (HSTRING::from(rama), CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT);
        let mut n = 0;
        if CM_Get_Device_ID_List_SizeW(&mut n, &rama, que) != CR_SUCCESS || n < 2 {
            continue;
        }
        let mut lista = vec![0u16; n as usize];
        if CM_Get_Device_ID_ListW(&rama, &mut lista, que) != CR_SUCCESS {
            continue;
        }
        for id in lista.split(|c| *c == 0).filter(|i| !i.is_empty()) {
            let mut nodo = 0;
            if CM_Locate_DevNodeW(&mut nodo, &HSTRING::from_wide(id), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
                continue;
            }
            let leer = |clave: &DEVPROPKEY, b: &mut [u8]| {
                let (mut tipo, mut largo) = (Default::default(), b.len() as u32);
                CM_Get_DevNode_PropertyW(nodo, clave, &mut tipo, Some(b.as_mut_ptr()), &mut largo, 0) == CR_SUCCESS && largo as usize == b.len()
            };
            let (mut carga, mut de) = ([0u8; 1], [0u8; 16]);
            if leer(&BATERIA, &mut carga) && carga[0] <= 100 && leer(&DEVPKEY_Device_ContainerId, &mut de) {
                r.push((std::mem::transmute::<[u8; 16], GUID>(de).to_u128(), carga[0]));
            }
        }
    }
    r
}

fn pantalla(que: u32, manda: &[u8], recibe: &mut [u8]) -> Option<u32> {
    unsafe {
        let h = CreateFileW(windows::core::w!("\\\\.\\LCD"), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let mut n = 0;
        let (a, b) = ((!manda.is_empty()).then(|| manda.as_ptr().cast()), (!recibe.is_empty()).then(|| recibe.as_mut_ptr().cast()));
        let r = DeviceIoControl(h, que, a, manda.len() as u32, b, recibe.len() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        r.ok().map(|_| n)
    }
}

pub fn brillo() -> Option<i32> {
    let mut b = [0u8; 3];
    let n = pantalla(0x23_0498, &[], &mut b)?;
    (n >= 3).then(|| if b[0] == 1 { b[1] } else { b[2] } as i32).filter(|v| *v <= 100)
}

pub fn poner_brillo(v: i32) {
    let v = v.clamp(0, 100) as u8;
    pantalla(0x23_049C, &[3, v, v], &mut []);
}

const MODOS: [GUID; 3] = [GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a), GUID::zeroed(), GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238)];

type DeEnergia = unsafe extern "system" fn(*mut GUID) -> u32;

unsafe fn de_energia(con_corriente: windows::core::PCSTR, con_bateria: windows::core::PCSTR, enchufado: bool) -> Option<DeEnergia> {
    let m = LoadLibraryExW(windows::core::w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
    let f = GetProcAddress(m, if enchufado { con_corriente } else { con_bateria })?;
    Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, DeEnergia>(f))
}

pub fn energia(enchufado: bool) -> Option<usize> {
    if cfg!(feature = "wine") {
        return Some(1);
    }
    unsafe {
        let f = de_energia(windows::core::s!("PowerGetUserConfiguredACPowerMode"), windows::core::s!("PowerGetUserConfiguredDCPowerMode"), enchufado)?;
        let mut g = GUID::zeroed();
        (f(&mut g) == 0).then(|| MODOS.iter().position(|m| *m == g)).flatten()
    }
}

pub fn poner_energia(n: usize, enchufado: bool) -> bool {
    let poner = || unsafe {
        let mut g = *MODOS.get(n)?;
        let f = de_energia(windows::core::s!("PowerSetUserConfiguredACPowerMode"), windows::core::s!("PowerSetUserConfiguredDCPowerMode"), enchufado)?;
        Some(f(&mut g) == 0)
    };
    poner() == Some(true)
}
