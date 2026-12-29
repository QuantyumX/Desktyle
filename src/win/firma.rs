//! ECDSA P-256 signatures with CNG. The private key is encrypted for the Windows account and kept outside the program folder.

use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

const LADO: usize = 32;

pub fn huella(b: &[u8]) -> Option<[u8; 32]> {
    let mut h = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut h) }.is_ok().then_some(h)
}

struct Clave(BCRYPT_KEY_HANDLE);

impl Drop for Clave {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptDestroyKey(self.0);
        }
    }
}

struct Algoritmo(BCRYPT_ALG_HANDLE);

impl Algoritmo {
    fn abrir() -> Option<Algoritmo> {
        let mut a = BCRYPT_ALG_HANDLE::default();
        unsafe { BCryptOpenAlgorithmProvider(&mut a, BCRYPT_ECDSA_P256_ALGORITHM, PCWSTR::null(), Default::default()) }.is_ok().then_some(Algoritmo(a))
    }

    fn importar(&self, privada: bool, b: &[u8]) -> Option<Clave> {
        let (tipo, magia, partes) = if privada { (BCRYPT_ECCPRIVATE_BLOB, BCRYPT_ECDSA_PRIVATE_P256_MAGIC, 3) } else { (BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_PUBLIC_P256_MAGIC, 2) };
        if b.len() != partes * LADO {
            return None;
        }
        let mut v = [magia.to_le_bytes(), (LADO as u32).to_le_bytes()].concat();
        v.extend(b);
        let mut k = BCRYPT_KEY_HANDLE::default();
        unsafe { BCryptImportKeyPair(self.0, None, tipo, &mut k, &v, 0) }.is_ok().then_some(Clave(k))
    }
}

impl Drop for Algoritmo {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptCloseAlgorithmProvider(self.0, 0);
        }
    }
}

pub fn vale(publica: &[u8], datos: &[u8], firma: &[u8]) -> bool {
    let hecho = || {
        let a = Algoritmo::abrir()?;
        let k = a.importar(false, publica)?;
        let h = huella(datos)?;
        Some(unsafe { BCryptVerifySignature(k.0, None, &h, firma, Default::default()) }.is_ok())
    };
    firma.len() == 2 * LADO && hecho() == Some(true)
}

pub fn firmar(privada: &[u8], datos: &[u8]) -> Option<Vec<u8>> {
    let a = Algoritmo::abrir()?;
    let k = a.importar(true, privada)?;
    let h = huella(datos)?;
    let (mut f, mut n) = (vec![0; 2 * LADO], 0);
    unsafe { BCryptSignHash(k.0, None, &h, Some(&mut f), &mut n, Default::default()) }.ok().ok()?;
    (n as usize == f.len() && vale(&privada[..2 * LADO], datos, &f)).then_some(f)
}

pub fn crear() -> Option<Vec<u8>> {
    let a = Algoritmo::abrir()?;
    let mut k = BCRYPT_KEY_HANDLE::default();
    unsafe {
        BCryptGenerateKeyPair(a.0, &mut k, 256, 0).ok().ok()?;
        let k = Clave(k);
        BCryptFinalizeKeyPair(k.0, 0).ok().ok()?;
        let (mut b, mut n) = ([0u8; 8 + 3 * LADO], 0);
        BCryptExportKey(k.0, None, BCRYPT_ECCPRIVATE_BLOB, Some(&mut b), &mut n, 0).ok().ok()?;
        (n as usize == b.len()).then(|| b[8..].to_vec())
    }
}

pub fn publica(privada: &[u8]) -> &[u8] {
    &privada[..2 * LADO]
}

pub fn correcta(privada: &[u8]) -> bool {
    privada.len() == 3 * LADO && firmar(privada, b"prueba").is_some()
}

fn ruta() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Desktyle").join("clave-privada.dat"))
}

pub fn hay_guardada() -> bool {
    ruta().is_some_and(|r| r.exists())
}

fn con_la_cuenta(b: &[u8], cifrar: bool) -> Option<Vec<u8>> {
    let entra = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut _ };
    let mut sale = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let r = if cifrar { CryptProtectData(&entra, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut sale) } else { CryptUnprotectData(&entra, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut sale) };
        r.ok()?;
        let v = std::slice::from_raw_parts(sale.pbData, sale.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(sale.pbData.cast())));
        Some(v)
    }
}

pub fn guardar(privada: &[u8]) -> Option<()> {
    use std::io::Write;
    let r = ruta()?;
    std::fs::create_dir_all(r.parent()?).ok()?;
    let b = con_la_cuenta(privada, true)?;
    std::fs::OpenOptions::new().write(true).create_new(true).open(r).ok()?.write_all(&b).ok()
}

pub fn leer() -> Option<Vec<u8>> {
    con_la_cuenta(&std::fs::read(ruta()?).ok()?, false).filter(|p| correcta(p))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_vale_lo_firmado_con_su_clave() {
        let (k, otra) = (crear().unwrap(), crear().unwrap());
        let f = firmar(&k, b"hola").unwrap();
        assert!(correcta(&k) && vale(publica(&k), b"hola", &f));
        assert!(!vale(publica(&k), b"holA", &f) && !vale(publica(&otra), b"hola", &f));
        assert!(!vale(publica(&k), b"hola", &f[..63]) && !vale(&[], b"hola", &f));
        assert!(!correcta(&[&k[..64], &otra[64..]].concat()) && !correcta(&k[1..]));
        assert_eq!(crate::actualizar::a_hex(&huella(b"abc").unwrap())[..8], *"ba7816bf");
    }
}
