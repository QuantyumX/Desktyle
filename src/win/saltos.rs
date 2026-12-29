//! Reads jump lists when a taskbar menu opens. Stores nothing.

use super::iconos;
use super::util::*;
use crate::dock::Quien;
use crate::idioma::t;
use crate::lienzo::Imagen;
use crate::saltos::{archivo, id_de, leer, Clase};
use std::path::Path;
use windows::core::{Interface, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_IsDestListSeparator, PKEY_Title};
use windows::Win32::System::Com::StructuredStorage::{PropVariantToBoolean, PropVariantToStringAlloc};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::{IObjectArray, ITEMIDLIST};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{HICON, SW_SHOWNORMAL};

const DE_CADA: usize = 10;

pub struct Salto {
    pub texto: String,
    pub icono: Option<Imagen>,
    archivo: String,
    argumentos: String,
    carpeta: String,
    sitio: Vec<u8>,
}

pub struct Lista {
    pub nombre: String,
    pub saltos: Vec<Salto>,
}

impl Salto {
    pub fn abrir(&self) {
        let (archivo, argumentos, carpeta) = (z(&self.archivo), z(&self.argumentos), z(&self.carpeta));
        let mut i = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            lpParameters: PCWSTR(argumentos.as_ptr()),
            lpDirectory: PCWSTR(carpeta.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        if self.archivo.is_empty() {
            (i.fMask, i.lpIDList) = (SEE_MASK_IDLIST, self.sitio.as_ptr() as *mut _);
        } else {
            i.lpFile = PCWSTR(archivo.as_ptr());
        }
        let _ = unsafe { ShellExecuteExW(&mut i) };
    }
}

unsafe fn texto(p: windows::core::Result<PWSTR>) -> String {
    let Ok(p) = p else { return String::new() };
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

unsafe fn de_verdad(s: String) -> String {
    if !s.starts_with('@') {
        return s;
    }
    let mut b = [0u16; 512];
    if SHLoadIndirectString(&HSTRING::from(&s), &mut b, None).is_ok() { de_z(&b) } else { String::new() }
}

fn sin_variables(s: &str) -> String {
    let mut v = s.split('%');
    let mut r = v.next().unwrap_or_default().to_string();
    let mut dentro = true;
    for x in v {
        match std::env::var(x).ok().filter(|_| dentro) {
            Some(y) => {
                r += &y;
                dentro = false;
            }
            None => {
                if dentro {
                    r.push('%');
                }
                r += x;
                dentro = true;
            }
        }
    }
    r
}

unsafe fn icono_de(ruta: &str, n: i32, px: i32) -> Option<Imagen> {
    let mut i = HICON::default();
    SHDefExtractIconW(&HSTRING::from(sin_variables(ruta)), n, 0, Some(&mut i), None, px as u32).ok().ok()?;
    (!i.is_invalid()).then(|| iconos::de_icono(i, px)).flatten()
}

unsafe fn de_enlace(e: &IShellLinkW, px: i32) -> Option<Salto> {
    let p: Option<IPropertyStore> = e.cast().ok();
    let valor = |c| p.as_ref().and_then(|p| p.GetValue(c).ok());
    if valor(&PKEY_AppUserModel_IsDestListSeparator).is_some_and(|v| PropVariantToBoolean(&v).is_ok_and(|b| b.as_bool())) {
        return None;
    }
    let mut b = [0u16; 2048];
    let mut leer = |f: &dyn Fn(&mut [u16]) -> bool| {
        b.fill(0);
        if f(&mut b) { de_z(&b) } else { String::new() }
    };
    let archivo = leer(&|b| e.GetPath(b, std::ptr::null_mut(), 0).is_ok());
    let argumentos = leer(&|b| e.GetArguments(b).is_ok());
    let carpeta = leer(&|b| e.GetWorkingDirectory(b).is_ok());
    let mut n = 0;
    let n_ = &mut n as *mut i32;
    let dibujo = leer(&|b| e.GetIconLocation(b, n_).is_ok());
    let (mut sitio, mut nombre) = (vec![], String::new());
    if let Ok(l) = e.GetIDList() {
        if !l.is_null() {
            sitio = std::slice::from_raw_parts(l as *const u8, ILGetSize(Some(l as *const ITEMIDLIST)) as usize).to_vec();
            nombre = texto(SHGetNameFromIDList(l, SIGDN_NORMALDISPLAY));
            CoTaskMemFree(Some(l as *const _));
        }
    }
    if archivo.is_empty() && sitio.is_empty() {
        return None;
    }
    let titulo = valor(&PKEY_Title).map(|v| de_verdad(texto(PropVariantToStringAlloc(&v)))).filter(|x| !x.trim().is_empty());
    let texto = titulo.or(Some(nombre).filter(|x| !x.is_empty())).or_else(|| Path::new(&archivo).file_stem().map(|x| x.to_string_lossy().into_owned()))?;
    let icono = (!dibujo.is_empty()).then(|| icono_de(&dibujo, n, px)).flatten().or_else(|| (!archivo.is_empty()).then(|| iconos::cargar(&archivo, px)).flatten());
    Some(Salto { texto, icono, archivo, argumentos, carpeta, sitio })
}

unsafe fn abiertos(id: &str, frecuentes: bool, px: i32) -> Vec<Salto> {
    let pedir = || -> windows::core::Result<IObjectArray> {
        let l: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        l.SetAppID(&HSTRING::from(id))?;
        l.GetList(if frecuentes { ADLT_FREQUENT } else { ADLT_RECENT }, DE_CADA as u32)
    };
    let Ok(v) = pedir() else { return vec![] };
    let uno = |i: u32| -> Option<Salto> {
        if let Ok(x) = v.GetAt::<IShellItem>(i) {
            let archivo = texto(x.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING));
            let nombre = texto(x.GetDisplayName(SIGDN_NORMALDISPLAY));
            let carpeta = Path::new(&archivo).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
            return (!archivo.is_empty()).then(|| Salto { texto: nombre, icono: iconos::cargar(&archivo, px), archivo, argumentos: String::new(), carpeta, sitio: vec![] });
        }
        de_enlace(&v.GetAt::<IShellLinkW>(i).ok()?, px)
    };
    (0..v.GetCount().unwrap_or(0).min(DE_CADA as u32)).filter_map(uno).collect()
}

fn ids(quien: &[Quien]) -> Vec<String> {
    let de = |v: &str| std::env::var(v).unwrap_or_default();
    let w = de("SystemRoot");
    let carpetas = [
        (format!("{w}\\System32"), "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"),
        (de("ProgramFiles(x86)"), "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}"),
        (de("ProgramW6432"), "{6D809377-6AF0-444B-8957-A3773F02200E}"),
        (w, "{F38BF404-1D43-42F2-9305-67DE0B28FC23}"),
    ];
    let mut v: Vec<String> = quien.iter().map(|q| q.id.clone()).chain(quien.iter().map(|q| id_de(&q.exe, &carpetas))).filter(|x| !x.is_empty()).collect();
    let mut vistos = std::collections::HashSet::new();
    v.retain(|x| vistos.insert(x.to_lowercase()));
    v
}

pub unsafe fn de(quien: &[Quien], px: i32) -> Vec<Lista> {
    const ENLACE: GUID = ShellLink;
    let ids = ids(quien);
    let dir = std::env::var("APPDATA").unwrap_or_default();
    let guardada = ids.iter().find_map(|id| Some((id, std::fs::read(Path::new(&dir).join("Microsoft\\Windows\\Recent\\CustomDestinations").join(archivo(id))).ok()?)));
    let mut v = vec![];
    if let Some((id, b)) = &guardada {
        for g in leer(b) {
            let (nombre, saltos) = match g.clase {
                Clase::Frecuentes => (t("Frecuente").into(), abiertos(id, true, px)),
                Clase::Recientes => (t("Reciente").into(), abiertos(id, false, px)),
                clase => {
                    let uno = |b: &&[u8]| -> Option<Salto> {
                        let e: IShellLinkW = CoCreateInstance(&ENLACE, None, CLSCTX_INPROC_SERVER).ok()?;
                        e.cast::<IPersistStream>().ok()?.Load(&SHCreateMemStream(Some(b))?).ok()?;
                        de_enlace(&e, px)
                    };
                    let (nombre, tope) = match clase {
                        Clase::Suya(n) => (de_verdad(n), DE_CADA),
                        _ => (t("Tareas").into(), 20),
                    };
                    (nombre, g.enlaces.iter().filter_map(uno).take(tope).collect())
                }
            };
            v.push(Lista { nombre, saltos });
        }
    } else {
        let explorador = ids.iter().any(|x| x.eq_ignore_ascii_case("Microsoft.Windows.Explorer"));
        let nombre = t(if explorador { "Frecuente" } else { "Reciente" });
        let saltos = ids.iter().map(|id| abiertos(id, explorador, px)).find(|v| !v.is_empty()).unwrap_or_default();
        v.push(Lista { nombre: nombre.into(), saltos });
    }
    v.retain(|l| !l.saltos.is_empty());
    v
}
