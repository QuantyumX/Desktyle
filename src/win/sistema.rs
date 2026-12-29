//! System stats, once per second on a thread that sleeps when unused.

use super::util::{ancho, z};
use crate::equipo::{uso_gpu, Disco, Muestra};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Performance::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Nivel {
    Nada,
    Basico,
    Completo,
}

pub struct Sistema {
    nivel: Nivel,
    orden: Sender<Nivel>,
    muestras: Receiver<Muestra>,
}

impl Sistema {
    pub fn nuevo(ventana: HWND, mensaje: u32) -> Sistema {
        let (orden, ordenes) = channel();
        let (tx, muestras) = channel();
        let ventana = ventana.0 as isize;
        std::thread::spawn(move || {
            let mut nivel = Nivel::Nada;
            loop {
                if nivel == Nivel::Nada {
                    let Ok(n) = ordenes.recv() else { return };
                    nivel = n;
                    continue;
                }
                let mut l = Lector::nuevo(nivel == Nivel::Completo);
                let mut espera = 250;
                nivel = loop {
                    match ordenes.recv_timeout(Duration::from_millis(espera)) {
                        Err(RecvTimeoutError::Timeout) => {}
                        Ok(n) => break n,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                    espera = 1000;
                    if tx.send(l.leer()).is_err() {
                        return;
                    }
                    unsafe {
                        let _ = PostMessageW(Some(HWND(ventana as *mut _)), mensaje, WPARAM(0), LPARAM(0));
                    }
                };
            }
        });
        Sistema { nivel: Nivel::Nada, orden, muestras }
    }

    pub fn activar(&mut self, nivel: Nivel) {
        if self.nivel != nivel {
            self.nivel = nivel;
            let _ = self.orden.send(nivel);
        }
    }

    pub fn recibir(&self) -> Vec<Muestra> {
        self.muestras.try_iter().collect()
    }
}

struct Lector {
    tiempos: Option<(u64, u64)>,
    red: Option<(Instant, u64, u64)>,
    consulta: PDH_HQUERY,
    gpu: Option<PDH_HCOUNTER>,
    disco: Option<PDH_HCOUNTER>,
    discos: Vec<Disco>,
    vez: u32,
}

impl Drop for Lector {
    fn drop(&mut self) {
        if !self.consulta.is_invalid() {
            unsafe { PdhCloseQuery(self.consulta) };
        }
    }
}

impl Lector {
    fn nuevo(completo: bool) -> Lector {
        let mut l = Lector { tiempos: None, red: None, consulta: Default::default(), gpu: None, disco: None, discos: vec![], vez: 0 };
        unsafe {
            if completo && PdhOpenQueryW(PCWSTR::null(), 0, &mut l.consulta) == 0 {
                let contador = |ruta: PCWSTR| {
                    let mut c = PDH_HCOUNTER::default();
                    (PdhAddEnglishCounterW(l.consulta, ruta, 0, &mut c) == 0).then_some(c)
                };
                l.gpu = contador(w!("\\GPU Engine(*)\\Utilization Percentage"));
                l.disco = contador(w!("\\PhysicalDisk(_Total)\\% Idle Time"));
                PdhCollectQueryData(l.consulta);
            }
        }
        l.cpu();
        l.trafico();
        l
    }

    fn leer(&mut self) -> Muestra {
        let mut m = Muestra { cpu: self.cpu(), encendido: unsafe { GetTickCount64() } / 1000, bateria: bateria(), ..Default::default() };
        let mut mem = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
            m.memoria = mem.dwMemoryLoad as f32;
            m.memoria_total = mem.ullTotalPhys;
            m.memoria_usada = mem.ullTotalPhys - mem.ullAvailPhys;
        }
        (m.baja, m.sube, m.red) = self.trafico();
        if !self.consulta.is_invalid() && unsafe { PdhCollectQueryData(self.consulta) } == 0 {
            m.gpu = self.gpu.and_then(|c| uso_gpu(&valores(c)));
            m.disco = self.disco.and_then(|c| valores(c).first().map(|v| (100. - v.1).clamp(0., 100.) as f32));
        }
        if self.vez % 15 == 0 {
            self.discos = discos();
        }
        self.vez = self.vez.wrapping_add(1);
        m.discos = self.discos.clone();
        m
    }

    fn cpu(&mut self) -> f32 {
        let (mut libre, mut nucleo, mut usuario) = Default::default();
        if unsafe { GetSystemTimes(Some(&mut libre), Some(&mut nucleo), Some(&mut usuario)) }.is_err() {
            return 0.;
        }
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let (libre, total) = (n(libre), n(nucleo) + n(usuario));
        let antes = self.tiempos.replace((libre, total));
        let Some((l0, t0)) = antes else { return 0. };
        let (dl, dt) = (libre.saturating_sub(l0) as f32, total.saturating_sub(t0) as f32);
        if dt <= 0. { 0. } else { (100. * (1. - dl / dt)).clamp(0., 100.) }
    }

    fn trafico(&mut self) -> (f32, f32, Option<bool>) {
        let mut tabla: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        let (mut baja, mut sube, mut conectada, mut fisicas) = (0u64, 0u64, false, 0);
        unsafe {
            if GetIfTable2(&mut tabla) != NO_ERROR || tabla.is_null() {
                return (0., 0., None);
            }
            let filas = std::slice::from_raw_parts((*tabla).Table.as_ptr(), (*tabla).NumEntries as usize);
            for f in filas {
                let marcas = f.InterfaceAndOperStatusFlags._bitfield;
                if marcas & 1 == 0 || marcas & 2 != 0 {
                    continue;
                }
                fisicas += 1;
                baja += f.InOctets;
                sube += f.OutOctets;
                conectada |= f.OperStatus == IfOperStatusUp;
            }
            FreeMibTable(tabla as *const _);
        }
        let red = (fisicas > 0).then_some(conectada);
        let ahora = Instant::now();
        let Some((t, b, s)) = self.red.replace((ahora, baja, sube)) else { return (0., 0., red) };
        let dt = ahora.duration_since(t).as_secs_f32().max(0.05);
        (baja.saturating_sub(b) as f32 / dt, sube.saturating_sub(s) as f32 / dt, red)
    }
}

fn valores(c: PDH_HCOUNTER) -> Vec<(String, f64)> {
    unsafe {
        let (mut bytes, mut n) = (0, 0);
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut bytes, &mut n, None) != PDH_MORE_DATA || bytes == 0 {
            return vec![];
        }
        let mut bloque = vec![0u64; bytes as usize / 8 + 1];
        let p = bloque.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut bytes, &mut n, Some(p)) != 0 {
            return vec![];
        }
        let v = std::slice::from_raw_parts(p, n as usize);
        v.iter().filter(|i| i.FmtValue.CStatus <= 1).map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue)).collect()
    }
}

fn discos() -> Vec<Disco> {
    const FIJO: u32 = 3;
    let letras = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| letras >> i & 1 != 0)
        .filter_map(|i| {
            let nombre = format!("{}:", (b'A' + i as u8) as char);
            let ruta = z(&format!("{nombre}\\"));
            let (mut total, mut libre) = (0, 0);
            unsafe {
                if GetDriveTypeW(PCWSTR(ruta.as_ptr())) != FIJO {
                    return None;
                }
                GetDiskFreeSpaceExW(&ancho(&format!("{nombre}\\")), None, Some(&mut total), Some(&mut libre)).ok()?;
            }
            Some(Disco { nombre, total, libre })
        })
        .collect()
}

fn bateria() -> Option<(u8, bool)> {
    let mut e = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut e).ok()? };
    (e.BatteryFlag & 128 == 0 && e.BatteryLifePercent <= 100).then_some((e.BatteryLifePercent, e.ACLineStatus == 1))
}
