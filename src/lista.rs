//! Music folder: valid files, play order and what each widget shows.

use crate::modelo::Fuente;
use std::path::Path;

pub fn es_musica(nombre: &str) -> bool {
    let ext = nombre.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
    !nombre.starts_with('.') && matches!(ext.as_str(), "mp3" | "m4a" | "aac" | "flac" | "wav" | "wma" | "ogg" | "opus")
}

#[derive(Default, Debug)]
pub struct Lista {
    rutas: Vec<String>,
    orden: Vec<usize>,
    i: usize,
}

impl Lista {
    pub fn poner(&mut self, rutas: Vec<String>, aleatorio: bool, mut semilla: u64) -> bool {
        let antes = self.actual().map(str::to_string);
        self.orden = (0..rutas.len()).collect();
        if aleatorio {
            for n in (1..rutas.len()).rev() {
                semilla = semilla.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                self.orden.swap(n, (semilla >> 33) as usize % (n + 1));
            }
        }
        self.rutas = rutas;
        self.i = 0;
        antes.is_some_and(|a| self.ir_a(&a))
    }

    pub fn actual(&self) -> Option<&str> {
        self.orden.get(self.i).map(|n| self.rutas[*n].as_str())
    }

    pub fn mover(&mut self, pasos: isize) {
        if !self.orden.is_empty() {
            self.i = (self.i as isize + pasos).rem_euclid(self.orden.len() as isize) as usize;
        }
    }

    pub fn ir_a(&mut self, ruta: &str) -> bool {
        let i = self.orden.iter().position(|n| self.rutas[*n] == ruta);
        self.i = i.unwrap_or(self.i);
        i.is_some()
    }

    pub fn len(&self) -> usize {
        self.rutas.len()
    }
}

pub fn grupos(rutas: &[String], base: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut v: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for r in rutas {
        let resto = r.strip_prefix(base).unwrap_or(r).trim_start_matches(['\\', '/']);
        let (grupo, archivo) = resto.rsplit_once(['\\', '/']).unwrap_or(("", resto));
        let nombre = Path::new(archivo).file_stem().map_or(archivo.into(), |n| n.to_string_lossy().into_owned());
        match v.iter_mut().find(|g| g.0 == grupo) {
            Some(g) => g.1.push((nombre, r.clone())),
            None => v.push((grupo.to_string(), vec![(nombre, r.clone())])),
        }
    }
    v
}

pub fn toca_carpeta(f: Fuente, aplicacion: Option<bool>, carpeta: Option<bool>, ultima: bool) -> bool {
    match f {
        Fuente::Aplicaciones => false,
        Fuente::Carpeta => true,
        Fuente::Ambas => match (aplicacion, carpeta) {
            (_, Some(true)) => true,
            (Some(true), _) | (_, None) => false,
            (None, _) => true,
            _ => ultima,
        },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn rutas(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("C:\\M\\{i}.mp3")).collect()
    }

    #[test]
    fn archivos_de_musica() {
        assert!(es_musica("Canción.MP3") && es_musica("a.b.flac"));
        assert!(!es_musica("foto.jpg") && !es_musica("mp3") && !es_musica("._a.mp3"));
    }

    #[test]
    fn recorre_y_vuelve_a_empezar() {
        let mut l = Lista::default();
        l.mover(1);
        assert_eq!(l.actual(), None);
        assert!(!l.poner(rutas(3), false, 0));
        l.mover(-1);
        assert_eq!(l.actual(), Some("C:\\M\\2.mp3"));
        l.mover(1);
        assert_eq!(l.actual(), Some("C:\\M\\0.mp3"));
        assert!(l.ir_a("C:\\M\\1.mp3") && !l.ir_a("otra"));
        assert!(l.poner(rutas(9), true, 7));
        assert_eq!(l.actual(), Some("C:\\M\\1.mp3"));
        assert!(!l.poner(vec![], true, 7));
        assert_eq!((l.actual(), l.len()), (None, 0));
    }

    #[test]
    fn al_azar_suenan_todas() {
        let mut l = Lista::default();
        l.poner(rutas(50), true, 99);
        let mut v: Vec<String> = (0..50).map(|_| (l.actual().unwrap().to_string(), l.mover(1)).0).collect();
        assert_ne!(v, rutas(50));
        v.sort();
        v.dedup();
        assert_eq!(v.len(), 50);
    }

    #[test]
    fn menu_por_carpetas() {
        let v = grupos(&["C:\\M\\a.mp3".into(), "C:\\M\\Rock\\b.mp3".into(), "C:\\M\\c.1.mp3".into()], "C:\\M");
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].1[1].0.as_str(), v[1].0.as_str()), ("c.1", "Rock"));
    }

    #[test]
    fn que_fuente_se_ve() {
        let a = |ap, ca, u| toca_carpeta(Fuente::Ambas, ap, ca, u);
        assert!(a(None, Some(false), false) && a(Some(true), Some(true), false) && a(Some(false), Some(false), true));
        assert!(!a(Some(true), Some(false), true) && !a(Some(false), Some(false), false) && !a(Some(false), None, true) && !a(None, None, true));
        assert!(toca_carpeta(Fuente::Carpeta, Some(true), None, false) && !toca_carpeta(Fuente::Aplicaciones, None, Some(true), true));
    }
}
