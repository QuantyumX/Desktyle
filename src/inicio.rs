//! Start menu: which programs appear, their order and search.

use crate::reglas::{normalizar, Elemento};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Programa {
    pub nombre: String,
    pub ruta: String,
}

pub fn preparar(mut v: Vec<Programa>) -> Vec<Programa> {
    const SOBRAN: [&str; 4] = ["desinstalar", "uninstall", "readme", "leeme"];
    v.retain(|p| {
        let n = normalizar(&p.nombre);
        !n.is_empty() && !SOBRAN.iter().any(|s| n.starts_with(s))
    });
    v.sort_by_cached_key(|p| (normalizar(&p.nombre), p.ruta.clone()));
    v.dedup_by(|a, b| a.nombre == b.nombre);
    v
}

pub fn ordenar_carpeta(v: &mut [Elemento]) {
    v.sort_by_cached_key(|e| (std::cmp::Reverse(e.modificado), normalizar(&e.nombre)));
}

fn parecido(nombre: &str, busca: &str) -> Option<u8> {
    parecido_ya(&normalizar(nombre), busca)
}

/// The same, with the name already normalized.
pub fn parecido_ya(n: &str, busca: &str) -> Option<u8> {
    let palabras = || n.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty());
    if n == busca {
        return Some(5);
    }
    if n.starts_with(busca) {
        return Some(4);
    }
    if palabras().any(|p| p.starts_with(busca)) {
        return Some(3);
    }
    let iniciales: String = palabras().filter_map(|p| p.chars().next()).collect();
    if busca.chars().count() > 1 && iniciales.starts_with(busca) {
        return Some(2);
    }
    let todas = busca.split_whitespace().all(|b| palabras().any(|p| p.starts_with(b)));
    if todas || n.contains(busca) {
        return Some(1);
    }
    None
}

/// Whether the start of `palabra` is `busca` with a typo or two.
pub fn casi(busca: &str, palabra: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (busca.chars().collect(), palabra.chars().collect());
    let tope = match a.len() {
        0..=4 => return false,
        5..=7 => 1,
        _ => 2,
    };
    if a.first() != b.first() || b.len() + tope < a.len() {
        return false;
    }
    let mut f: Vec<Vec<usize>> = vec![(0..=b.len()).collect()];
    for i in 1..=a.len() {
        let mut n = vec![i];
        for j in 1..=b.len() {
            let mut c = (f[i - 1][j - 1] + (a[i - 1] != b[j - 1]) as usize).min(f[i - 1][j] + 1).min(n[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                c = c.min(f[i - 2][j - 2] + 1);
            }
            n.push(c);
        }
        f.push(n);
    }
    f[a.len()].iter().any(|d| *d <= tope)
}

pub fn buscar(v: &[Programa], texto: &str, usos: &BTreeMap<String, u32>) -> Vec<usize> {
    let busca = normalizar(texto.trim());
    let mut r: Vec<(u8, u32, usize)> =
        v.iter().enumerate().filter_map(|(i, p)| Some((parecido(&p.nombre, &busca)?, usos.get(&p.ruta).copied().unwrap_or(0), i))).collect();
    if r.is_empty() && busca.len() > 4 {
        let suyo = |p: &Programa| normalizar(&p.nombre).split(|c: char| !c.is_alphanumeric()).any(|x| casi(&busca, x));
        r = v.iter().enumerate().filter(|(_, p)| suyo(p)).map(|(i, p)| (0, usos.get(&p.ruta).copied().unwrap_or(0), i)).collect();
    }
    r.sort_by_key(|(k, u, i)| (std::cmp::Reverse((*k, *u)), *i));
    r.into_iter().map(|x| x.2).collect()
}

pub fn recientes(v: &[Programa], cuando: impl Fn(&str) -> u64, usos: &BTreeMap<String, u32>, cuantos: usize) -> Vec<usize> {
    let mut r: Vec<((u64, u32), usize)> =
        v.iter().enumerate().map(|(i, p)| ((cuando(&p.ruta), usos.get(&p.ruta).copied().unwrap_or(0)), i)).filter(|x| x.0 != (0, 0)).collect();
    r.sort_by_key(|(c, i)| (std::cmp::Reverse(*c), *i));
    r.into_iter().take(cuantos).map(|x| x.1).collect()
}

/// UserAssist: names are ROT13, and the last use is a FILETIME at byte 60.
pub fn de_windows(nombre: &str, datos: &[u8]) -> Option<(String, u64)> {
    let gira = |c: char, a: u8| ((c as u8 - a + 13) % 26 + a) as char;
    let id = nombre
        .chars()
        .map(|c| match c {
            'a'..='z' => gira(c, b'a'),
            'A'..='Z' => gira(c, b'A'),
            _ => c,
        })
        .collect::<String>()
        .to_lowercase();
    let t = u64::from_le_bytes(datos.get(60..68)?.try_into().ok()?);
    Some((id, (t / 10_000_000).checked_sub(11_644_473_600)?))
}

pub fn apuntar(ultimas: &mut BTreeMap<String, u64>, ruta: &str, ahora: u64) {
    ultimas.insert(ruta.into(), ahora);
    while ultimas.len() > 30 {
        let Some(r) = ultimas.iter().min_by_key(|x| x.1).map(|x| x.0.clone()) else { return };
        ultimas.remove(&r);
    }
}

/// Counts decay from time to time, so recent use weighs more.
pub fn usar(usos: &mut BTreeMap<String, u32>, ruta: &str) {
    *usos.entry(ruta.into()).or_default() += 1;
    if usos.values().sum::<u32>() > 400 {
        usos.values_mut().for_each(|u| *u /= 2);
        usos.retain(|_, u| *u > 0);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lista(n: &[&str]) -> Vec<Programa> {
        preparar(n.iter().map(|n| Programa { nombre: n.to_string(), ruta: format!("r:{n}") }).collect())
    }

    fn nombres(v: &[Programa], t: &str, usos: &BTreeMap<String, u32>) -> Vec<String> {
        buscar(v, t, usos).into_iter().map(|i| v[i].nombre.clone()).collect()
    }

    #[test]
    fn en_una_carpeta_va_primero_lo_ultimo() {
        let e = |n: &str, modificado| Elemento { nombre: n.into(), modificado, ..Default::default() };
        let mut v = [e("viejo", 1), e("Zeta", 9), e("álbum", 9), e("medio", 5)];
        ordenar_carpeta(&mut v);
        assert_eq!(v.iter().map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["álbum", "Zeta", "medio", "viejo"]);
    }

    #[test]
    fn limpia_y_ordena() {
        let v = lista(&["Word", "Álbum", "Bloc de notas", "Desinstalar Steam", "Word", "zoom"]);
        assert_eq!(v.iter().map(|p| p.nombre.as_str()).collect::<Vec<_>>(), ["Álbum", "Bloc de notas", "Word", "zoom"]);
    }

    #[test]
    fn busca_por_parecido_y_uso() {
        let v = lista(&["Visual Studio Code", "Configuración", "Code", "Barcode", "Códec", "Chrome", "Google Chrome Beta"]);
        let mut usos = BTreeMap::new();
        assert_eq!(nombres(&v, "code", &usos), ["Code", "Códec", "Visual Studio Code", "Barcode"]);
        assert_eq!(nombres(&v, "cod", &usos), ["Code", "Códec", "Visual Studio Code", "Barcode"]);
        usar(&mut usos, "r:Códec");
        assert_eq!(nombres(&v, "cod", &usos)[0], "Códec");
        assert_eq!(nombres(&v, "vsc", &usos), ["Visual Studio Code"]);
        assert_eq!(nombres(&v, "beta goo", &usos), ["Google Chrome Beta"]);
        assert!(nombres(&v, "nada", &usos).is_empty());
    }

    #[test]
    fn perdona_una_letra() {
        assert!(casi("uininstal", "uninstall") && casi("chorme", "chrome") && casi("spotfy", "spotify"));
        assert!(!casi("casa", "cosa") && !casi("chrome", "word"));
        let v = lista(&["Google Chrome", "Word"]);
        assert_eq!(nombres(&v, "chorme", &Default::default()), ["Google Chrome"]);
    }

    #[test]
    fn usos_y_recientes() {
        let v = lista(&["A", "B", "C"]);
        let mut u = BTreeMap::new();
        for r in ["r:B", "r:B", "r:C", "r:A", "r:A", "r:A"] {
            usar(&mut u, r);
        }
        assert_eq!(recientes(&v, |_| 0, &u, 5), [0, 1, 2]);
        let mut ultimas = BTreeMap::new();
        apuntar(&mut ultimas, "r:B", 10);
        apuntar(&mut ultimas, "r:C", 20);
        assert_eq!(recientes(&v, |r| ultimas.get(r).copied().unwrap_or(0), &u, 5), [2, 1, 0]);
        assert_eq!(recientes(&v, |r| ultimas.get(r).copied().unwrap_or(0), &u, 2), [2, 1]);
        assert!(recientes(&v, |_| 0, &BTreeMap::new(), 5).is_empty());
        (100..200).for_each(|n| apuntar(&mut ultimas, &format!("x{n}"), n));
        assert!(ultimas.len() == 30 && !ultimas.contains_key("r:B") && ultimas.contains_key("x199"));
        let mut d = [0u8; 72];
        d[60..68].copy_from_slice(&((11_644_473_600u64 + 77) * 10_000_000).to_le_bytes());
        assert_eq!(de_windows("Puebzr", &d), Some(("chrome".into(), 77)));
        assert!(de_windows("Puebzr", &[0; 72]).is_none() && de_windows("Puebzr", &[0; 8]).is_none());
        for _ in 0..400 {
            usar(&mut u, "r:B");
        }
        assert!(u.values().sum::<u32>() <= 400 && !u.contains_key("r:C"));
    }
}
