//! Reads the orientation a phone or camera saves in a JPEG.

/// From 1, upright, to 8. Anything unreadable counts as upright.
pub fn giro(b: &[u8]) -> u16 {
    buscar(b).filter(|g| (1..=8).contains(g)).unwrap_or(1)
}

fn buscar(b: &[u8]) -> Option<u16> {
    let mut i = 2;
    if b.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    loop {
        let c = b.get(i..i + 4)?;
        let n = u16::from_be_bytes([c[2], c[3]]) as usize;
        if c[0] != 0xFF || c[1] == 0xDA || n < 2 {
            return None;
        }
        if c[1] == 0xE1 {
            if let Some(t) = b.get(i + 4..)?.strip_prefix(b"Exif\0\0") {
                return en_tiff(t);
            }
        }
        i += 2 + n;
    }
}

fn en_tiff(t: &[u8]) -> Option<u16> {
    let chico = t.get(..2)? == b"II";
    let dos = |i: usize| Some([*t.get(i)?, *t.get(i + 1)?]).map(|v| if chico { u16::from_le_bytes(v) } else { u16::from_be_bytes(v) });
    let cuatro = |i: usize| {
        let (a, z) = (dos(i)? as usize, dos(i + 2)? as usize);
        Some(if chico { z << 16 | a } else { a << 16 | z })
    };
    let i = cuatro(4)?;
    (0..dos(i)? as usize).map(|n| i + 2 + n * 12).find(|e| dos(*e) == Some(0x0112)).and_then(|e| dos(e + 8))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn foto(chico: bool, g: u16) -> Vec<u8> {
        let d = |v: u16| if chico { v.to_le_bytes() } else { v.to_be_bytes() };
        let c = |v: u32| if chico { v.to_le_bytes() } else { v.to_be_bytes() };
        let mut t = if chico { b"II".to_vec() } else { b"MM".to_vec() };
        t.extend([&d(42)[..], &c(8), &d(2), &d(0x0100), &d(3), &c(1), &d(9), &d(0), &d(0x0112), &d(3), &c(1), &d(g), &d(0)].concat());
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 2, 0xFF, 0xE1];
        b.extend(((t.len() + 8) as u16).to_be_bytes());
        b.extend(b"Exif\0\0");
        b.extend(t);
        b
    }

    #[test]
    fn la_orientacion() {
        for g in 1..=8 {
            assert_eq!((giro(&foto(true, g)), giro(&foto(false, g))), (g, g));
        }
        assert_eq!(giro(&foto(true, 77)), 1);
        assert_eq!((giro(b""), giro(b"\x89PNG"), giro(&[0xFF, 0xD8, 0xFF, 0xDA, 0, 9])), (1, 1, 1));
        let f = foto(false, 6);
        (0..f.len()).for_each(|n| assert!((1..=8).contains(&giro(&f[..n]))));
    }
}
