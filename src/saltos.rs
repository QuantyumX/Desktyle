//! Jump lists: where Windows stores them and how to read them.

pub fn archivo(id: &str) -> String {
    let mut c = u64::MAX;
    for b in id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        c ^= b as u64;
        for _ in 0..8 {
            c = c >> 1 ^ if c & 1 != 0 { 0x92C6_4265_D321_39A4 } else { 0 };
        }
    }
    format!("{c:x}.customDestinations-ms")
}

/// Default AppUserModelID: the program path with known folders as GUIDs.
pub fn id_de(exe: &str, carpetas: &[(String, &str)]) -> String {
    let en = |c: &str| exe.get(..c.len()).filter(|x| x.eq_ignore_ascii_case(c)).and(exe.get(c.len()..)).filter(|r| r.starts_with('\\'));
    carpetas.iter().find_map(|(c, clave)| (!c.is_empty()).then(|| en(c)).flatten().map(|r| format!("{clave}{r}"))).unwrap_or_else(|| exe.into())
}

#[derive(Debug, PartialEq)]
pub enum Clase {
    Suya(String),
    Frecuentes,
    Recientes,
    Tareas,
}

#[derive(Debug, PartialEq)]
pub struct Grupo<'a> {
    pub clase: Clase,
    pub enlaces: Vec<&'a [u8]>,
}

const ENLACE: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
const FIN: [u8; 4] = 0xBABF_FBABu32.to_le_bytes();

fn empieza(b: &[u8]) -> bool {
    b.len() >= 36 && b[..16] == ENLACE && b[16..20] == [0x4C, 0, 0, 0] && b[20..36] == ENLACE
}

pub fn leer(b: &[u8]) -> Vec<Grupo<'_>> {
    let mut v = vec![];
    let n = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    if n(0) != Some(2) {
        return v;
    }
    let cuantos = n(4).unwrap_or(0).min(32);
    let mut i = 12;
    for _ in 0..cuantos {
        let Some(tipo) = n(i) else { break };
        i += 4;
        let clase = match tipo {
            0 => {
                let Some(l) = b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize) else { break };
                let Some(x) = b.get(i + 2..i + 2 + 2 * l) else { break };
                i += 2 + 2 * l;
                Clase::Suya(String::from_utf16_lossy(&x.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
            }
            1 => {
                let clase = if n(i) == Some(1) { Clase::Frecuentes } else { Clase::Recientes };
                i += 4;
                clase
            }
            2 => Clase::Tareas,
            _ => break,
        };
        if tipo != 1 {
            i += 4;
        }
        let mut enlaces = vec![];
        let mut desde = None;
        loop {
            let Some(r) = b.get(i..).filter(|r| r.len() >= 4) else {
                return v;
            };
            let fin = r[..4] == FIN;
            if fin || empieza(r) {
                enlaces.extend(desde.map(|d| &b[d..i]));
                if fin {
                    i += 4;
                    break;
                }
                desde = Some(i + 16);
                i += 36;
            } else {
                i += 1;
            }
        }
        v.push(Grupo { clase, enlaces });
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_que_pone_windows() {
        assert_eq!(archivo("Microsoft.InternetExplorer.Default"), "28c8b86deab549a1.customDestinations-ms");
        let c = [("C:\\Windows\\System32".to_string(), "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"), ("C:\\Windows".to_string(), "{F38BF404-1D43-42F2-9305-67DE0B28FC23}")];
        assert_eq!(archivo(&id_de("c:\\windows\\system32\\notepad.exe", &c)), "9b9cdc69c1c24e2b.customDestinations-ms");
        assert_eq!(id_de("C:\\WindowsApps\\a.exe", &c), "C:\\WindowsApps\\a.exe");
        assert_eq!(id_de("C:\\ñandú.exe", &c), "C:\\ñandú.exe");
    }

    #[test]
    fn lee_los_grupos_y_no_se_cae_con_basura() {
        let enlace = |x: &[u8]| [&ENLACE[..], &[0x4C, 0, 0, 0], &ENLACE, x].concat();
        let mut b = [2u32, 3, 0].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        b.extend(0u32.to_le_bytes());
        b.extend(3u16.to_le_bytes());
        b.extend("Más".encode_utf16().flat_map(u16::to_le_bytes));
        b.extend(2u32.to_le_bytes());
        b.extend(enlace(b"uno"));
        b.extend(enlace(b"dos!"));
        b.extend(FIN);
        b.extend([1u32, 2].iter().flat_map(|x| x.to_le_bytes()));
        b.extend(FIN);
        b.extend([2u32, 1].iter().flat_map(|x| x.to_le_bytes()));
        b.extend(enlace(b"tarea"));
        b.extend(FIN);
        let v = leer(&b);
        assert_eq!(v.iter().map(|g| g.enlaces.len()).collect::<Vec<_>>(), [2, 0, 1]);
        assert_eq!((&v[0].clase, &v[1].clase, &v[2].clase), (&Clase::Suya("Más".into()), &Clase::Recientes, &Clase::Tareas));
        assert!(v[0].enlaces[1].ends_with(b"dos!") && v[2].enlaces[0].ends_with(b"tarea") && v[2].enlaces[0][0] == 0x4C);
        for n in 0..b.len() {
            leer(&b[..n]);
            let mut roto = b.clone();
            roto[n] ^= 0xFF;
            leer(&roto);
        }
    }
}
