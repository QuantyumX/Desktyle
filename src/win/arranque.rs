//! Starting with Windows. A logon task runs before the programs that Explorer starts, which wait their turn.

use super::util::{ancho, z};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use windows::core::{w, Result, BSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;

/// 0 unknown, 1 off, 2 task, 3 registry, 4 nothing worked.
static COMO: AtomicU32 = AtomicU32::new(0);
static TROPIEZO: AtomicI32 = AtomicI32::new(0);
/// Tenths of a second between Explorer's start and our bar.
static TRAS_EXPLORADOR: AtomicU32 = AtomicU32::new(u32::MAX);

fn usuario() -> String {
    let de = |v: &str| std::env::var(v).unwrap_or_default();
    format!("{}\\{}", de("USERDOMAIN"), de("USERNAME"))
}

/// One per user: a task made by someone else can't be changed.
fn nombre(usuario: &str) -> String {
    format!("Desktyle {}", usuario.rsplit('\\').next().unwrap_or(""))
}

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Priority 4 is a normal process. The default, 7, would also slow down whatever is opened from Desktyle.
fn tarea(usuario: &str, exe: &str) -> String {
    let (u, e) = (escapar(usuario), escapar(exe));
    let dir = e.rsplit_once('\\').map_or("", |x| x.0);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Desktyle</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{u}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{u}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings>
<Actions Context="Author"><Exec><Command>{e}</Command><Arguments>--inicio</Arguments><WorkingDirectory>{dir}</WorkingDirectory></Exec></Actions>
</Task>"#
    )
}

fn carpeta() -> Result<ITaskFolder> {
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let nada = VARIANT::default();
        s.Connect(&nada, &nada, &nada, &nada)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}

fn con_tarea(si: bool, exe: &str) -> Result<()> {
    let (c, u) = (carpeta()?, usuario());
    let n = BSTR::from(nombre(&u));
    unsafe {
        let hay = c.GetTask(&n);
        if !si {
            return if hay.is_ok() { c.DeleteTask(&n, 0) } else { Ok(()) };
        }
        let suya = hay.and_then(|t| t.Xml()).is_ok_and(|x| x.to_string().contains(&format!("<Command>{}</Command>", escapar(exe))));
        if suya {
            return Ok(());
        }
        let nada = VARIANT::default();
        c.RegisterTask(&n, &BSTR::from(tarea(&u, exe)), TASK_CREATE_OR_UPDATE.0, &nada, &nada, TASK_LOGON_INTERACTIVE_TOKEN, &nada).map(drop)
    }
}

fn en_el_registro(exe: Option<&str>) -> bool {
    unsafe {
        let mut k = HKEY::default();
        if RegCreateKeyW(HKEY_CURRENT_USER, &ancho("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), &mut k).is_err() {
            return false;
        }
        let _ = RegDeleteValueW(k, w!("Parcela"));
        let r = match exe {
            Some(e) => {
                let orden = z(&format!("\"{e}\" --inicio"));
                let datos = std::slice::from_raw_parts(orden.as_ptr().cast::<u8>(), orden.len() * 2);
                RegSetValueExW(k, w!("Desktyle"), None, REG_SZ, Some(datos)).is_ok()
            }
            None => {
                let _ = RegDeleteValueW(k, w!("Desktyle"));
                true
            }
        };
        let _ = RegCloseKey(k);
        r
    }
}

/// Needs COM on this thread.
pub fn poner(si: bool, exe: &str) {
    let r = con_tarea(si, exe);
    if let Err(e) = &r {
        TROPIEZO.store(e.code().0, Ordering::Relaxed);
    }
    let como = match (si, r.is_ok()) {
        (true, false) => 4 - en_el_registro(Some(exe)) as u32,
        (_, _) => {
            en_el_registro(None);
            1 + si as u32
        }
    };
    COMO.store(como, Ordering::Relaxed);
}

/// In the background: the Task Scheduler can take a while to answer.
pub fn al_dia(si: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        poner(si, &exe.to_string_lossy());
        CoUninitialize();
    });
}

pub fn apagado() {
    COMO.store(1, Ordering::Relaxed);
}

/// The task can win the race against Explorer. Without its bar there's nothing to replace yet.
pub fn esperar_a_windows() {
    let hasta = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < hasta {
        if super::barra::de_windows().map(super::barra::marco_de).is_some_and(|r| r.h >= 20 && r.w >= 4 * r.h) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
}

pub fn barra_puesta(suya: HWND) {
    let mut pid = 0;
    let mut t = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(suya, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return };
        let r = GetProcessTimes(p, a, b, c, d);
        let _ = CloseHandle(p);
        if r.is_err() {
            return;
        }
    }
    let en = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    let ya = en(unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() });
    let _ = TRAS_EXPLORADOR.compare_exchange(u32::MAX, (ya.saturating_sub(en(t[0])) / 1_000_000) as u32, Ordering::Relaxed, Ordering::Relaxed);
}

pub fn informe() -> String {
    let como = match COMO.load(Ordering::Relaxed) {
        0 => "sin mirar",
        1 => "apagado",
        2 => "con una tarea",
        3 => "con el registro",
        _ => "no se ha podido",
    };
    let fallo = TROPIEZO.load(Ordering::Relaxed);
    let tras = match TRAS_EXPLORADOR.load(Ordering::Relaxed) {
        u32::MAX => String::new(),
        d => format!(", la barra salió {} s después del Explorador", d as f32 / 10.),
    };
    let fallo = if fallo == 0 { String::new() } else { format!(" (tareas: {fallo:#010X})") };
    let abierto = if std::env::args().any(|a| a == "--inicio") { "abierto solo" } else { "abierto a mano" };
    format!("{como}{fallo}, {abierto}{tras}")
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn la_tarea_es_xml_y_lleva_la_ruta() {
        let x = super::tarea("PC\\Ana & Luis", "C:\\Mis <cosas>\\Desktyle.exe");
        assert!(x.contains("<UserId>PC\\Ana &amp; Luis</UserId>") && x.contains("<Command>C:\\Mis &lt;cosas&gt;\\Desktyle.exe</Command>"));
        assert!(x.contains("<WorkingDirectory>C:\\Mis &lt;cosas&gt;</WorkingDirectory>"));
        assert_eq!(super::nombre("PC\\ana"), "Desktyle ana");
    }
}
