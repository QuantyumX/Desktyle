//! HTTPS downloads and forms with WinHTTP.

use super::util::ancho;
use windows::core::{w, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

struct Asa(*mut core::ffi::c_void);

impl Asa {
    fn nueva(h: *mut core::ffi::c_void) -> Option<Asa> {
        (!h.is_null()).then_some(Asa(h))
    }
}

impl Drop for Asa {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Fallo {
    Red,
    NoEsta,
    Grande,
}

pub fn bajar(url: &str, maximo: usize, avance: impl FnMut(usize)) -> Result<Vec<u8>, Fallo> {
    match pedir(url, None, maximo, avance)? {
        (200, todo) => Ok(todo),
        (404 | 410, _) => Err(Fallo::NoEsta),
        _ => Err(Fallo::Red),
    }
}

pub fn mandar(url: &str, cuerpo: &str) -> Result<(u32, Vec<u8>), Fallo> {
    pedir(url, Some(cuerpo), 4 << 20, |_| {})
}

fn pedir(url: &str, cuerpo: Option<&str>, maximo: usize, mut avance: impl FnMut(usize)) -> Result<(u32, Vec<u8>), Fallo> {
    let segura = url.starts_with("https://");
    if !segura && !cfg!(feature = "wine") {
        return Err(Fallo::Red);
    }
    let resto = url.split_once("://").map(|x| x.1).ok_or(Fallo::Red)?;
    let (servidor, ruta) = resto.split_once('/').ok_or(Fallo::Red)?;
    let (servidor, puerto) = match servidor.split_once(':') {
        Some((s, p)) => (s, p.parse().map_err(|_| Fallo::Red)?),
        None => (servidor, if segura { 443 } else { 80 }),
    };
    let red = |_| Fallo::Red;
    unsafe {
        let sesion = Asa::nueva(WinHttpOpen(w!("Desktyle"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0)).ok_or(Fallo::Red)?;
        WinHttpSetTimeouts(sesion.0, 10_000, 10_000, 20_000, 30_000).map_err(red)?;
        let conexion = Asa::nueva(WinHttpConnect(sesion.0, &ancho(servidor), puerto, 0)).ok_or(Fallo::Red)?;
        let modo = if segura { WINHTTP_FLAG_SECURE } else { Default::default() };
        let peticion = Asa::nueva(WinHttpOpenRequest(conexion.0, if cuerpo.is_some() { w!("POST") } else { w!("GET") }, &ancho(&format!("/{ruta}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), modo | WINHTTP_FLAG_REFRESH)).ok_or(Fallo::Red)?;
        let sin = if cuerpo.is_some() { WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS } else { WINHTTP_DISABLE_COOKIES }.to_ne_bytes();
        let _ = WinHttpSetOption(Some(peticion.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&sin));
        match cuerpo {
            None => WinHttpSendRequest(peticion.0, None, None, 0, 0, 0),
            Some(c) => {
                let tipo: Vec<u16> = "Content-Type: application/x-www-form-urlencoded; charset=utf-8".encode_utf16().collect();
                let n = c.len() as u32;
                WinHttpSendRequest(peticion.0, Some(&tipo), Some(c.as_ptr().cast()), n, n, 0)
            }
        }
        .map_err(red)?;
        WinHttpReceiveResponse(peticion.0, std::ptr::null_mut()).map_err(red)?;
        let (mut codigo, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(peticion.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut codigo as *mut _ as *mut _), &mut n, std::ptr::null_mut()).map_err(red)?;
        if codigo != 200 {
            return Ok((codigo, vec![]));
        }
        let largo = {
            let (mut l, mut n) = (0u32, 4u32);
            let r = WinHttpQueryHeaders(peticion.0, WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut l as *mut _ as *mut _), &mut n, std::ptr::null_mut());
            r.ok().map(|_| l as usize)
        };
        let mut todo = Vec::new();
        let mut trozo = vec![0u8; 64 << 10];
        loop {
            let mut leido = 0;
            WinHttpReadData(peticion.0, trozo.as_mut_ptr().cast(), trozo.len() as u32, &mut leido).map_err(red)?;
            if leido == 0 {
                break;
            }
            todo.extend_from_slice(&trozo[..leido as usize]);
            if todo.len() > maximo {
                return Err(Fallo::Grande);
            }
            avance(todo.len());
        }
        if largo.is_some_and(|l| l != todo.len()) { Err(Fallo::Red) } else { Ok((codigo, todo)) }
    }
}
