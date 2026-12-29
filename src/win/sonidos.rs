//! Applies sounds to the Windows scheme and restores the old ones on exit.

use super::util::*;
use super::App;
use crate::sonidos::{crear, EVENTOS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
use windows::Win32::System::Registry::*;

#[derive(Serialize, Deserialize, Default)]
struct Antes {
    #[serde(default)]
    estaban: BTreeMap<String, String>,
    #[serde(default)]
    faltaban: Vec<String>,
}

fn clave(evento: &str) -> HSTRING {
    HSTRING::from(format!("AppEvents\\Schemes\\Apps\\{evento}\\.Current"))
}

fn leer(evento: &str) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    let que = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &clave(evento), PCWSTR::null(), que, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    r.is_ok().then(|| de_z(&b))
}

fn escribir(evento: &str, ruta: Option<&str>) {
    unsafe {
        let Some(ruta) = ruta else {
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &clave(evento));
            return;
        };
        let mut k = HKEY::default();
        if RegCreateKeyW(HKEY_CURRENT_USER, &clave(evento), &mut k).is_ok() {
            let v = z(ruta);
            let _ = RegSetValueExW(k, PCWSTR::null(), None, REG_EXPAND_SZ, Some(std::slice::from_raw_parts(v.as_ptr().cast(), v.len() * 2)));
            let _ = RegCloseKey(k);
        }
    }
}

fn archivo(dir: &Path) -> PathBuf {
    dir.join("sonidos-antes.toml")
}

fn devolver(dir: &Path, quedan: &[&str]) {
    let Ok(t) = std::fs::read_to_string(archivo(dir)) else { return };
    let mut a: Antes = toml::from_str(&t).unwrap_or_default();
    a.estaban.retain(|k, v| {
        let sigue = quedan.contains(&k.as_str());
        if !sigue {
            escribir(k, Some(v));
        }
        sigue
    });
    a.faltaban.retain(|k| {
        let sigue = quedan.contains(&k.as_str());
        if !sigue {
            escribir(k, None);
        }
        sigue
    });
    if a.estaban.is_empty() && a.faltaban.is_empty() {
        let _ = std::fs::remove_file(archivo(dir));
    } else {
        let _ = std::fs::write(archivo(dir), toml::to_string(&a).unwrap_or_default());
    }
}

pub fn quitar(dir: &Path) {
    devolver(dir, &[]);
}

pub fn probar(ruta: &str) {
    unsafe {
        let _ = PlaySoundW(&HSTRING::from(ruta), None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT);
    }
}

pub fn juego(dir: &Path, cual: &str) -> BTreeMap<String, String> {
    let d = dir.join("sonidos").join(cual);
    let _ = std::fs::create_dir_all(&d);
    let uno = |n: &str| {
        let r = d.join(format!("{n}.wav"));
        std::fs::write(&r, crear(cual, n)).ok()?;
        Some((n.to_string(), r.to_string_lossy().into_owned()))
    };
    EVENTOS.iter().filter_map(|e| uno(e.2)).collect()
}

impl App {
    pub fn sonidos_al_dia(&mut self) {
        let c = &self.cfg.sonidos;
        let quiero: Vec<(&str, &str)> = if c.activo {
            EVENTOS.iter().filter_map(|(k, _, n)| Some((*k, c.eventos.get(*n)?.as_str()))).filter(|x| x.1.is_empty() || Path::new(x.1).exists()).collect()
        } else {
            vec![]
        };
        devolver(&self.dir, &quiero.iter().map(|x| x.0).collect::<Vec<_>>());
        if quiero.is_empty() {
            return;
        }
        let mut a: Antes = std::fs::read_to_string(archivo(&self.dir)).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        for (k, _) in &quiero {
            if a.estaban.contains_key(*k) || a.faltaban.iter().any(|f| f == k) {
                continue;
            }
            match leer(k) {
                Some(v) => {
                    a.estaban.insert(k.to_string(), v);
                }
                None => a.faltaban.push(k.to_string()),
            }
        }
        if std::fs::write(archivo(&self.dir), toml::to_string(&a).unwrap_or_default()).is_ok() {
            quiero.iter().for_each(|(k, r)| escribir(k, Some(r)));
        }
    }
}

