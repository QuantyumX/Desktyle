//! The settings that Windows' own search knows, with the names Windows gives them.

use super::util::de_z;
use crate::opciones::{self, Extra};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Storage::EnhancedStorage::PKEY_Keywords;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const TAREAS: PCWSTR = w!("shell:::{ED7BA470-8E54-465E-825C-99712043E01C}");
const AJUSTES: PCWSTR = w!("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel");
pub const ARCHIVO: &str = "opciones-de-windows";

static HACIENDO: AtomicBool = AtomicBool::new(false);

fn texto(p: Result<windows::core::PWSTR>) -> String {
    let Ok(p) = p else { return String::new() };
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// The «All tasks» folder: every task of the Control Panel. `f` gets each one and says when to stop.
fn tareas(mut f: impl FnMut(&IShellItem) -> bool) -> Result<()> {
    unsafe {
        let c: IShellItem = SHCreateItemFromParsingName(TAREAS, None)?;
        let e: IEnumShellItems = c.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let (mut i, mut n) = ([None], 0);
            match (e.Next(&mut i, Some(&mut n)), &i[0]) {
                (Ok(()), Some(i)) if !f(i) => {}
                _ => return Ok(()),
            }
        }
    }
}

fn camino(i: &IShellItem) -> String {
    texto(unsafe { i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) })
}

fn del_panel() -> Vec<Extra> {
    let mut v = vec![];
    let _ = tareas(|i| unsafe {
        let claves = i.cast::<IShellItem2>().and_then(|i| i.GetString(&PKEY_Keywords));
        v.push(Extra { nombre: texto(i.GetDisplayName(SIGDN_NORMALDISPLAY)), claves: texto(claves), ruta: camino(i) });
        false
    });
    v
}

fn resolver(r: &str) -> String {
    let mut b = [0u16; 4096];
    if !r.starts_with('@') {
        return r.into();
    }
    unsafe { SHLoadIndirectString(&HSTRING::from(r), &mut b, None) }.map(|_| de_z(&b)).unwrap_or_default()
}

fn listas() -> Vec<std::path::PathBuf> {
    let dir = format!("{}\\ImmersiveControlPanel\\Settings", std::env::var("SystemRoot").unwrap_or_default());
    let mut v: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|r| r.extension().is_some_and(|e| e == "xml")).collect();
    v.sort_by_cached_key(|r| (std::cmp::Reverse(std::fs::metadata(r).map_or(0, |m| m.len())), r.clone()));
    v
}

/// Changes when Windows updates its lists or its language.
fn sello() -> String {
    let de = |r: &std::path::PathBuf| {
        let m = std::fs::metadata(r).ok()?;
        Some(format!("{}-{}", m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()))
    };
    format!("1 {} {}", unsafe { GetUserDefaultUILanguage() }, listas().iter().filter_map(de).collect::<Vec<_>>().join(" "))
}

/// Windows has the same settings in several files: the longest wins.
fn hacer() -> Vec<Extra> {
    let mut vistos = std::collections::HashSet::new();
    let (mut suyas, mut clasicas) = (vec![], vec![]);
    for r in listas() {
        let t = std::fs::read(&r).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        for (archivo, e) in opciones::leer_lista(&t) {
            if vistos.insert(archivo) {
                let e = Extra { nombre: resolver(&e.nombre), claves: resolver(&e.claves), ruta: e.ruta };
                if e.ruta.starts_with("page=") { &mut suyas } else { &mut clasicas }.push(e);
            }
        }
    }
    suyas.extend(del_panel());
    suyas.extend(clasicas);
    opciones::juntar(suyas)
}

/// Looking up the names takes seconds, so it is done once per Windows update, in the background.
pub fn al_dia() {
    let r = super::archivos::datos().join(ARCHIVO);
    if HACIENDO.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let s = sello();
        let hay = std::fs::read_to_string(&r).is_ok_and(|t| t.lines().next() == Some(&s));
        if !hay {
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let v = hacer();
            if !v.is_empty() {
                let _ = std::fs::write(&r, opciones::escribir(&s, &v));
            }
            unsafe { CoUninitialize() };
        }
        HACIENDO.store(false, Ordering::Relaxed);
    });
}

pub fn lista() -> Vec<Extra> {
    let t = std::fs::read_to_string(super::archivos::datos().join(ARCHIVO)).unwrap_or_default();
    let v = opciones::leer(&t, &sello());
    if v.is_none() {
        al_dia();
    }
    v.unwrap_or_default()
}

pub fn abrir(ruta: &str) {
    let ruta = ruta.to_string();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = abrir_aqui(&ruta);
        CoUninitialize();
    });
}

unsafe fn abrir_aqui(ruta: &str) -> Result<()> {
    if ruta.starts_with("page=") {
        let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
        let _ = CoAllowSetForegroundWindow(&m, None);
        return m.ActivateApplication(AJUSTES, &HSTRING::from(ruta), AO_NONE).map(|_| ());
    }
    if ruta.starts_with("::{") {
        // These paths cannot be parsed back: the task has to be found in its folder.
        let mut cual = None;
        tareas(|i| {
            let es = camino(i) == ruta;
            cual = es.then(|| i.clone());
            es
        })?;
        let Some(i) = cual else { return Ok(()) };
        let id = SHGetIDListFromObject(&i)?;
        let mut e = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_INVOKEIDLIST | SEE_MASK_NOASYNC, lpIDList: id as *mut _, nShow: SW_SHOWNORMAL.0, ..Default::default() };
        let r = ShellExecuteExW(&mut e);
        CoTaskMemFree(Some(id as *const _));
        return r;
    }
    let (que, con) = opciones::orden(ruta, &std::env::var("SystemRoot").unwrap_or_default());
    ShellExecuteW(None, w!("open"), &HSTRING::from(que), &HSTRING::from(con), None, SW_SHOWNORMAL);
    Ok(())
}
