//! Windows taskbar and Start settings, read and written where Windows or ExplorerPatcher keep them.

use super::barra::{clasica, de_windows};
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows::Win32::UI::WindowsAndMessaging::*;

const BUSQUEDA: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Search");
const BUSCADOR: PCWSTR = w!("SearchboxTaskbarMode");
const AVANZADO: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");
const VISTA: PCWSTR = w!("ShowTaskViewButton");
const INICIO: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Start");
const RECIENTES: PCWSTR = w!("ShowRecentSection");
const PATCHER: PCWSTR = w!("Software\\ExplorerPatcher");

fn leer(clave: PCWSTR, valor: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, clave, valor, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)) };
    r.is_ok().then_some(v)
}

fn guardar(clave: PCWSTR, valor: PCWSTR, v: u32) {
    unsafe {
        let mut k = HKEY::default();
        if RegCreateKeyW(HKEY_CURRENT_USER, clave, &mut k).is_ok() {
            let _ = RegSetValueExW(k, valor, None, REG_DWORD, Some(&v.to_le_bytes()));
            let _ = RegCloseKey(k);
        }
    }
}

fn escribir(clave: PCWSTR, valor: PCWSTR, v: u32) {
    guardar(clave, valor, v);
    std::thread::spawn(|| {
        for _ in 0..2 {
            avisar();
            std::thread::sleep(Duration::from_millis(300));
        }
    });
}

fn avisar() {
    unsafe {
            for h in [de_windows(), FindWindowW(w!("Shell_SecondaryTrayWnd"), PCWSTR::null()).ok()] {
                if let Some(h) = h {
                    let l = LPARAM(w!("TraySettings").0 as isize);
                    SendMessageTimeoutW(h, WM_SETTINGCHANGE, WPARAM(0), l, SMTO_ABORTIFHUNG, 1000, None);
                }
            }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Dueno {
    Windows,
    Patcher,
    Otro,
}

fn dueno() -> Dueno {
    match de_windows() {
        Some(b) if !clasica(b) => Dueno::Windows,
        _ if leer(PATCHER, w!("OldTaskbar")).is_some_and(|v| v != 0) => Dueno::Patcher,
        _ => Dueno::Otro,
    }
}

pub fn buscador() -> u32 {
    leer(BUSQUEDA, BUSCADOR).unwrap_or(2)
}

pub fn poner_buscador(v: u32) {
    escribir(BUSQUEDA, BUSCADOR, v);
}

pub fn tiempo() -> bool {
    leer(AVANZADO, w!("TaskbarDa")) != Some(0)
}

pub fn vista_de_tareas() -> bool {
    leer(AVANZADO, VISTA) != Some(0)
}

pub fn poner_vista_de_tareas(si: bool) {
    escribir(AVANZADO, VISTA, si as u32);
}

pub fn recomendado() -> Option<bool> {
    let mut b = [0u16; 16];
    let mut n = size_of_val(&b) as u32;
    let clave = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, clave, w!("CurrentBuild"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    let compilacion = r.is_ok().then(|| super::util::de_z(&b)).and_then(|t| t.parse::<u32>().ok())?;
    (compilacion >= 26100).then(|| leer(INICIO, RECIENTES) != Some(0))
}

/// Start only reads this on launch. Windows restarts its process by itself.
pub fn poner_recomendado(si: bool) {
    guardar(INICIO, RECIENTES, si as u32);
    std::thread::spawn(|| unsafe {
        let Ok(lista) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut sigue = Process32FirstW(lista, &mut p).is_ok();
        while sigue {
            if super::util::de_z(&p.szExeFile).eq_ignore_ascii_case("StartMenuExperienceHost.exe") {
                if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, p.th32ProcessID) {
                    let _ = TerminateProcess(h, 0);
                    let _ = CloseHandle(h);
                }
            }
            sigue = Process32NextW(lista, &mut p).is_ok();
        }
        let _ = CloseHandle(lista);
    });
}

pub fn admite_texto() -> bool {
    dueno() == Dueno::Windows
}

pub fn centrada() -> Option<bool> {
    match dueno() {
        Dueno::Windows => Some(leer(AVANZADO, w!("TaskbarAl")) != Some(0)),
        Dueno::Patcher => Some(leer(PATCHER, w!("OldTaskbarAl")).unwrap_or(0) & 1 == 1),
        Dueno::Otro => None,
    }
}

pub fn centrar(si: bool) {
    match dueno() {
        Dueno::Windows => escribir(AVANZADO, w!("TaskbarAl"), si as u32),
        Dueno::Patcher => {
            let v = leer(PATCHER, w!("OldTaskbarAl")).unwrap_or(0);
            escribir(PATCHER, w!("OldTaskbarAl"), if si { v | 1 } else { v & !1 });
        }
        Dueno::Otro => {}
    }
}

pub fn alineacion() -> u32 {
    leer(AVANZADO, w!("TaskbarAl")).unwrap_or(1)
}

pub fn poner_alineacion(v: u32) {
    guardar(AVANZADO, w!("TaskbarAl"), v);
    avisar();
}

pub fn informe() -> String {
    let n = |v: Option<u32>| v.map_or("-".to_string(), |v| v.to_string());
    let de = match dueno() {
        Dueno::Windows => "la de Windows 11",
        Dueno::Patcher => "la de ExplorerPatcher",
        Dueno::Otro => "clásica",
    };
    let otro = w!("Software\\StartIsBack");
    format!(
        "{de}; buscador {}, vista de tareas {}, recomendado {}, TaskbarAl {}, OldTaskbar {}, OldTaskbarAl {}, TaskbarCenterIcons {}",
        n(leer(BUSQUEDA, BUSCADOR)),
        n(leer(AVANZADO, VISTA)),
        n(leer(INICIO, RECIENTES)),
        n(leer(AVANZADO, w!("TaskbarAl"))),
        n(leer(PATCHER, w!("OldTaskbar"))),
        n(leer(PATCHER, w!("OldTaskbarAl"))),
        n(leer(otro, w!("TaskbarCenterIcons")))
    )
}
