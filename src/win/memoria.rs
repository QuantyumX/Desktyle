//! Memory use, measured like Task Manager.

use super::util::de_z;
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, MAX_PATH};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};

unsafe fn de(p: HANDLE) -> Option<(usize, usize)> {
    let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
    GetProcessMemoryInfo(p, &mut m as *mut _ as *mut _, m.cb).ok()?;
    Some((m.PrivateWorkingSetSize, m.PrivateUsage))
}

fn mb(b: usize) -> String {
    format!("{:.1} MB", b as f64 / 1048576.)
}

pub fn informe() -> String {
    unsafe {
        let yo = GetCurrentProcess();
        let Some((vista, toda)) = de(yo) else { return "no se sabe".into() };
        let (mut privada, mut de_bibliotecas, mut dir) = (0, 0, 0usize);
        let mut i = MEMORY_BASIC_INFORMATION::default();
        while VirtualQuery(Some(dir as *const _), &mut i, size_of_val(&i)) != 0 {
            if i.State == MEM_COMMIT && i.Type == MEM_PRIVATE {
                privada += i.RegionSize;
            } else if i.State == MEM_COMMIT && i.Type == MEM_IMAGE && (i.Protect.0 & (PAGE_READWRITE.0 | PAGE_WRITECOPY.0)) != 0 {
                de_bibliotecas += i.RegionSize;
            }
            dir = i.BaseAddress as usize + i.RegionSize;
        }
        let mut h = HEAP_SUMMARY { cb: size_of::<HEAP_SUMMARY>() as u32, ..Default::default() };
        type Resumen = unsafe extern "system" fn(HANDLE, u32, *mut HEAP_SUMMARY) -> i32;
        if let Some(f) = GetModuleHandleW(w!("kernel32.dll")).ok().filter(|_| !cfg!(feature = "wine")).and_then(|k| GetProcAddress(k, s!("HeapSummary"))) {
            std::mem::transmute::<_, Resumen>(f)(GetProcessHeap().unwrap_or_default(), 0, &mut h);
        }
        let mut mods = vec![HMODULE::default(); 512];
        let mut n = 0;
        let _ = EnumProcessModules(yo, mods.as_mut_ptr(), size_of_val(&mods[..]) as u32, &mut n);
        mods.truncate(n as usize / size_of::<HMODULE>());
        let nombres: Vec<String> = mods
            .iter()
            .map(|m| {
                let mut b = [0; MAX_PATH as usize];
                GetModuleBaseNameW(yo, Some(*m), &mut b);
                de_z(&b).to_lowercase()
            })
            .collect();
        let fondo = FindWindowW(w!("ParcelaFondos"), PCWSTR::null()).ok().and_then(|v| {
            let mut pid = 0;
            GetWindowThreadProcessId(v, Some(&mut pid));
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let r = de(p);
            let _ = CloseHandle(p);
            r
        });
        format!(
            "{} a la vista, {} en total (suelta {}, montón {} de {}, datos de bibliotecas {}); fondos {}\r\nBibliotecas: {}: {}",
            mb(vista), mb(toda), mb(privada), mb(h.cbAllocated), mb(h.cbCommitted), mb(de_bibliotecas),
            fondo.map_or("cerrado".into(), |(v, t)| format!("{} a la vista, {} en total", mb(v), mb(t))),
            nombres.len(), nombres.join(" ")
        )
    }
}
