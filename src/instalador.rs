//! The installer is the program itself followed by a ZIP with the rest of the files.

use crate::zip;

pub const NOMBRE: &str = "Desktyle-Setup.exe";
pub const MODULO: &str = "modulos/fondos.exe";
/// Goes with the program, relative to its folder.
pub const JUNTO: [&str; 4] = ["LICENSE.txt", "THIRD-PARTY.txt", MODULO, "modulos/WebView2Loader.dll"];

const MARCA: &[u8; 16] = b"DESKTYLE-SETUP-1";
pub const COLA: usize = 8 + MARCA.len();

pub fn empaquetar(programa: &[u8], junto: &[(String, Vec<u8>)]) -> Vec<u8> {
    let z = zip::escribir(junto);
    [programa, &z, &(z.len() as u64).to_le_bytes(), MARCA].concat()
}

/// Length of the ZIP, read from the last bytes of the file.
pub fn hay(cola: &[u8]) -> Option<usize> {
    let n = cola.strip_suffix(MARCA)?;
    let n = u64::from_le_bytes(n.get(n.len().checked_sub(8)?..)?.try_into().ok()?);
    usize::try_from(n).ok().filter(|n| *n > 0)
}

pub fn abrir(todo: &[u8]) -> Option<(&[u8], Vec<(String, Vec<u8>)>)> {
    let z = todo.len().checked_sub(COLA)?;
    let programa = z.checked_sub(hay(&todo[z..])?).filter(|p| *p > 0)?;
    let junto = zip::leer_los(&todo[programa..z], |n| JUNTO.contains(&n))?;
    JUNTO.iter().all(|j| junto.iter().any(|(n, _)| n == j)).then_some((&todo[..programa], junto))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn va_y_vuelve_entero_o_no_se_abre() {
        let junto: Vec<_> = JUNTO.iter().map(|n| (n.to_string(), format!("dentro de {n}").repeat(40).into_bytes())).collect();
        let b = empaquetar(b"MZ programa", &junto);
        assert!(hay(&b[b.len() - COLA..]).is_some());
        let (p, j) = abrir(&b).unwrap();
        assert_eq!((p, &j), (&b"MZ programa"[..], &junto));
        assert!(abrir(p).is_none() && hay(b"").is_none() && hay(p).is_none());
        assert!(abrir(&b[..b.len() - 1]).is_none() && abrir(&b[20..]).is_none());
        assert!(abrir(&empaquetar(b"MZ", &junto[..2])).is_none());
        let otro = [&junto[..], &[("../fuera".to_string(), vec![1])]].concat();
        assert_eq!(abrir(&empaquetar(b"MZ", &otro)).unwrap().1, junto);
    }
}
