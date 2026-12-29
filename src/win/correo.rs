//! Mail polling. The password is kept in Windows Credential Manager.

use super::util::z;
use crate::correo::{Buzon, Cliente, Fallo};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Credentials::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const CUANTOS: usize = 15;
const PACIENCIA: Duration = Duration::from_secs(20);

#[derive(Clone, PartialEq, Default)]
pub struct Cuenta {
    pub correo: String,
    pub servidor: String,
    pub principal: bool,
    pub minutos: u64,
    pub vez: u32,
}

pub struct Correo {
    pedida: Option<Cuenta>,
    orden: Sender<Option<Cuenta>>,
    novedades: Receiver<Result<Buzon, Fallo>>,
}

impl Correo {
    pub fn nuevo(ventana: HWND, mensaje: u32) -> Correo {
        let (orden, ordenes) = channel();
        let (tx, novedades) = channel();
        let v = ventana.0 as isize;
        std::thread::spawn(move || {
            atender(ordenes, |r| {
                let bien = tx.send(r).is_ok();
                unsafe {
                    let _ = PostMessageW(Some(HWND(v as *mut _)), mensaje, WPARAM(0), LPARAM(0));
                }
                bien
            })
        });
        Correo { pedida: None, orden, novedades }
    }

    pub fn vale(&self, c: &Cuenta) -> bool {
        self.pedida.as_ref() == Some(c)
    }

    pub fn configurar(&mut self, c: Cuenta, leer: bool) {
        let _ = self.orden.send(leer.then(|| c.clone()));
        self.pedida = Some(c);
    }

    pub fn novedad(&self) -> Option<Result<Buzon, Fallo>> {
        self.novedades.try_iter().last()
    }
}

fn atender(ordenes: Receiver<Option<Cuenta>>, avisar: impl Fn(Result<Buzon, Fallo>) -> bool) {
    let mut cuenta: Option<Cuenta> = None;
    let mut espera: Option<Duration> = None;
    loop {
        let orden = match espera {
            Some(e) => ordenes.recv_timeout(e),
            None => ordenes.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match orden {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(c) => cuenta = ordenes.try_iter().last().unwrap_or(c),
        }
        let Some(c) = &cuenta else {
            espera = None;
            continue;
        };
        let r = leer(c);
        espera = match r {
            Err(Fallo::Clave) => None,
            Err(_) => Some(Duration::from_secs(90)),
            Ok(_) => Some(Duration::from_secs(c.minutos.max(1) * 60)),
        };
        if !avisar(r) {
            return;
        }
    }
}

fn leer(c: &Cuenta) -> Result<Buzon, Fallo> {
    let clave = leer_clave(&c.correo).ok_or(Fallo::Clave)?;
    Cliente::nuevo(conectar(&c.servidor)?)?.leer(&c.correo, &clave, c.principal, CUANTOS)
}

fn abrir(servidor: &str, puerto: u16) -> Result<TcpStream, Fallo> {
    let mut s = Err(Fallo::Red);
    for d in (servidor, puerto).to_socket_addrs()? {
        if let Ok(t) = TcpStream::connect_timeout(&d, Duration::from_secs(8)) {
            s = Ok(t);
            break;
        }
    }
    let s = s?;
    s.set_read_timeout(Some(PACIENCIA))?;
    s.set_write_timeout(Some(PACIENCIA))?;
    Ok(s)
}

#[cfg(not(feature = "wine"))]
fn conectar(servidor: &str) -> Result<impl Read + Write, Fallo> {
    use schannel::schannel_cred::{Direction, Protocol, SchannelCred};
    let cred = SchannelCred::builder().enabled_protocols(&[Protocol::Tls12, Protocol::Tls13]).acquire(Direction::Outbound);
    let cred = cred.or_else(|_| SchannelCred::builder().enabled_protocols(&[Protocol::Tls12]).acquire(Direction::Outbound))?;
    schannel::tls_stream::Builder::new().domain(servidor).connect(cred, abrir(servidor, 993)?).map_err(|_| Fallo::Red)
}

#[cfg(feature = "wine")]
fn conectar(_: &str) -> Result<impl Read + Write, Fallo> {
    abrir("127.0.0.1", 1143)
}

fn nombre(cuenta: &str) -> Vec<u16> {
    z(&format!("Desktyle: correo de {}", cuenta.to_lowercase()))
}

pub fn guardar_clave(cuenta: &str, clave: &str) -> bool {
    let (mut n, mut u) = (nombre(cuenta), z(cuenta));
    let mut b = clave.as_bytes().to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(n.as_mut_ptr()),
        UserName: PWSTR(u.as_mut_ptr()),
        CredentialBlobSize: b.len() as u32,
        CredentialBlob: b.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    let r = unsafe { CredWriteW(&c, 0) }.is_ok();
    b.fill(0);
    r
}

pub fn leer_clave(cuenta: &str) -> Option<String> {
    leer_de(&nombre(cuenta)).or_else(|| {
        let clave = leer_de(&antiguo(cuenta))?;
        guardar_clave(cuenta, &clave);
        Some(clave)
    })
}

fn antiguo(cuenta: &str) -> Vec<u16> {
    z(&format!("Parcela: correo de {}", cuenta.to_lowercase()))
}

fn leer_de(n: &[u16]) -> Option<String> {
    unsafe {
        let mut p = std::ptr::null_mut();
        CredReadW(PCWSTR(n.as_ptr()), CRED_TYPE_GENERIC, None, &mut p).ok()?;
        let c = &*p;
        let b = if c.CredentialBlob.is_null() { &[][..] } else { std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize) };
        let t = String::from_utf8(b.to_vec()).ok();
        CredFree(p as *const _);
        t.filter(|t| !t.is_empty())
    }
}

pub fn borrar_clave(cuenta: &str) {
    for n in [nombre(cuenta), antiguo(cuenta)] {
        unsafe {
            let _ = CredDeleteW(PCWSTR(n.as_ptr()), CRED_TYPE_GENERIC, None);
        }
    }
}
