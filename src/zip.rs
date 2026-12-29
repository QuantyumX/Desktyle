//! Minimal ZIP reader and writer.

const TOPE: usize = 64 << 20;
const TOPE_TODO: usize = 256 << 20;

pub fn crc(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }))
}

fn n16(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize)
}

fn n32(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize)
}

pub fn nombre_seguro(n: &str) -> bool {
    !n.is_empty() && n.len() < 200 && !n.contains([':', '\0', '*', '?', '"', '<', '>', '|']) && n.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && !p.ends_with([' ', '.']))
}

/// Skips encrypted entries, unknown methods and unsafe names.
pub fn leer(b: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    leer_los(b, |_| true)
}

pub fn leer_los(b: &[u8], quiero: impl Fn(&str) -> bool) -> Option<Vec<(String, Vec<u8>)>> {
    let fin = (0..b.len().checked_sub(21)?).rev().take(66_000).find(|i| b[*i..].starts_with(b"PK\x05\x06"))?;
    let (cuantos, mut i) = (n16(b, fin + 10)?, n32(b, fin + 16)?);
    let mut v = vec![];
    let mut total = 0;
    for _ in 0..cuantos {
        if !b.get(i..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (marcas, modo, suma) = (n16(b, i + 8)?, n16(b, i + 10)?, n32(b, i + 16)?);
        let (junto, suelto) = (n32(b, i + 20)?, n32(b, i + 24)?);
        let (nombre, extra, nota, local) = (n16(b, i + 28)?, n16(b, i + 30)?, n16(b, i + 32)?, n32(b, i + 42)?);
        let n = String::from_utf8_lossy(b.get(i + 46..i + 46 + nombre)?).replace('\\', "/");
        i += 46 + nombre + extra + nota;
        if !quiero(&n) || marcas & 1 != 0 || !nombre_seguro(&n) || suelto > TOPE || total + suelto > TOPE_TODO {
            continue;
        }
        let Some(datos) = n16(b, local + 26).zip(n16(b, local + 28)).map(|(a, c)| local + 30 + a + c).and_then(|d| b.get(d..d.checked_add(junto)?)) else { continue };
        let datos = match modo {
            0 => datos.to_vec(),
            8 => match miniz_oxide::inflate::decompress_to_vec_with_limit(datos, suelto) {
                Ok(d) => d,
                Err(_) => continue,
            },
            _ => continue,
        };
        if datos.len() == suelto && crc(&datos) as usize == suma {
            total += suelto;
            v.push((n, datos));
        }
    }
    Some(v)
}

pub fn escribir(archivos: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut b, mut indice) = (vec![], vec![]);
    for (n, d) in archivos {
        let junto = miniz_oxide::deflate::compress_to_vec(d, 6);
        let mut cab = vec![20, 0, 0, 8, 8, 0, 0, 0, 0x21, 0];
        for x in [crc(d), junto.len() as u32, d.len() as u32] {
            cab.extend(x.to_le_bytes());
        }
        cab.extend((n.len() as u16).to_le_bytes());
        cab.extend([0, 0]);
        indice.extend(b"PK\x01\x02\x14\0");
        indice.extend(&cab);
        indice.extend([0; 10]);
        indice.extend((b.len() as u32).to_le_bytes());
        indice.extend(n.as_bytes());
        b.extend(b"PK\x03\x04");
        b.extend(cab);
        b.extend(n.as_bytes());
        b.extend(junto);
    }
    let (n, donde) = (archivos.len() as u16, b.len() as u32);
    b.extend(&indice);
    b.extend(b"PK\x05\x06\0\0\0\0");
    b.extend(n.to_le_bytes());
    b.extend(n.to_le_bytes());
    b.extend((indice.len() as u32).to_le_bytes());
    b.extend(donde.to_le_bytes());
    b.extend([0, 0]);
    b
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn va_y_vuelve() {
        let v = vec![("paquete.toml".to_string(), b"nombre = \"x\"\n".repeat(50)), ("sonidos/abrir ñ.wav".into(), (0..=255).collect()), ("vacio".into(), vec![])];
        let b = escribir(&v);
        assert_eq!(leer(&b).unwrap(), v);
        for i in 0..b.len() {
            let _ = leer(&b[..i]);
            let mut c = b.clone();
            c[i] ^= 0x55;
            let _ = leer(&c);
        }
    }

    #[test]
    fn lo_abren_otros_y_abre_los_de_otros() {
        let dir = std::env::temp_dir().join(format!("parcela-zip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let r = dir.join("a.zip");
        std::fs::write(&r, escribir(&[("a/b.txt".into(), b"hola".repeat(99))])).unwrap();
        let py = |s: &str| std::process::Command::new("python3").arg("-c").arg(s).arg(&r).status();
        if let Ok(s) = py("import sys,zipfile;z=zipfile.ZipFile(sys.argv[1]);assert z.testzip() is None and z.read('a/b.txt')==b'hola'*99") {
            assert!(s.success());
            assert!(py("import sys,zipfile;z=zipfile.ZipFile(sys.argv[1],'w',8);z.writestr('c/d',b'x'*5000);z.writestr('../malo',b'x');z.comment=b'hola';z.close()").unwrap().success());
            assert_eq!(leer(&std::fs::read(&r).unwrap()).unwrap(), [("c/d".to_string(), b"x".repeat(5000))]);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn no_se_sale_de_su_carpeta() {
        for n in ["../a", "a/../b", "/a", "C:/a", "a//b", "", "a/", "con:x", "a./b"] {
            assert!(!nombre_seguro(n), "{n}");
        }
        assert!(nombre_seguro("iconos/Google Chrome.png"));
    }
}
