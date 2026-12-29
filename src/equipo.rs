//! Computer status and what deserves a warning.

use crate::idioma::{ingles, t, tf};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disco {
    pub nombre: String,
    pub total: u64,
    pub libre: u64,
}

impl Historial {
    pub fn ejemplo() -> Historial {
        let mut h = Historial::default();
        for i in 0..HISTORIAL {
            let t = i as f32 * 0.35;
            let onda = |a: f32, b: f32| (t * a).sin() * 0.5 + (t * b).cos() * 0.5;
            h.anadir(Muestra {
                cpu: 34. + 22. * onda(1., 2.7),
                memoria: 58. + 5. * onda(0.3, 0.7),
                memoria_usada: 9_300_000_000,
                memoria_total: 16_000_000_000,
                gpu: Some(26. + 20. * onda(0.8, 1.9)),
                disco: Some(14. + 13. * onda(1.4, 3.1)),
                baja: 2_400_000. * (1. + onda(0.9, 2.2)),
                sube: 300_000. * (1. + onda(0.5, 1.3)),
                discos: vec![Disco { nombre: "C:".into(), total: 512_000_000_000, libre: 190_000_000_000 }],
                bateria: Some((82, true)),
                encendido: 15_000,
                red: Some(true),
            });
        }
        h
    }
}

impl Disco {
    pub fn usado(&self) -> f32 {
        if self.total == 0 { 0. } else { (self.total.saturating_sub(self.libre)) as f32 * 100. / self.total as f32 }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Muestra {
    pub cpu: f32,
    pub memoria: f32,
    pub memoria_usada: u64,
    pub memoria_total: u64,
    pub gpu: Option<f32>,
    pub disco: Option<f32>,
    pub baja: f32,
    pub sube: f32,
    pub discos: Vec<Disco>,
    pub bateria: Option<(u8, bool)>,
    pub encendido: u64,
    pub red: Option<bool>,
}

pub const HISTORIAL: usize = 60;

#[derive(Default)]
pub struct Historial(pub VecDeque<Muestra>);

impl Historial {
    pub fn anadir(&mut self, m: Muestra) {
        self.0.push_back(m);
        while self.0.len() > HISTORIAL {
            self.0.pop_front();
        }
    }

    pub fn ultima(&self) -> Option<&Muestra> {
        self.0.back()
    }
}

pub fn uso_gpu(v: &[(String, f64)]) -> Option<f32> {
    let mut motores: HashMap<&str, f64> = HashMap::new();
    for (n, uso) in v {
        *motores.entry(n.split_once("_luid_").map_or(n.as_str(), |x| x.1)).or_default() += uso;
    }
    motores.into_values().reduce(f64::max).map(|x| x.clamp(0., 100.) as f32)
}

pub fn avisos(h: &Historial) -> Vec<(bool, String)> {
    let Some(m) = h.ultima() else { return vec![] };
    let mut v = Vec::new();
    for d in m.discos.iter().filter(|d| d.total > 0) {
        if d.usado() >= 95. {
            v.push((true, tf("Disco {} casi lleno: quedan {}", &[&d.nombre, &tamano(d.libre)])));
        } else if d.usado() >= 90. {
            v.push((false, tf("Disco {} con poco espacio: quedan {}", &[&d.nombre, &tamano(d.libre)])));
        }
    }
    if m.memoria >= 90. {
        v.push((m.memoria >= 96., t("Memoria casi llena: cierra algún programa").into()));
    }
    let ultimas: Vec<f32> = h.0.iter().rev().take(30).map(|m| m.cpu).collect();
    if ultimas.len() == 30 && ultimas.iter().sum::<f32>() / 30. >= 90. {
        v.push((false, t("El procesador lleva un rato al máximo").into()));
    }
    if let Some((c, false)) = m.bateria {
        if c <= 20 {
            v.push((c <= 10, tf("Batería baja: {} %", &[&c])));
        }
    }
    if m.red == Some(false) {
        v.push((false, t("Sin conexión de red").into()));
    }
    if m.encendido >= 10 * 86400 {
        v.push((false, tf("{} días sin reiniciar", &[&(m.encendido / 86400)])));
    }
    v.sort_by_key(|(urgente, _)| !urgente);
    v
}

fn coma(v: f32) -> String {
    if v >= 100. { format!("{v:.0}") } else { format!("{v:.1}").replace('.', if ingles() { "." } else { "," }) }
}

pub fn tamano(b: u64) -> String {
    let mut v = b as f32;
    for u in ["B", "KB", "MB", "GB"] {
        if v < 1000. {
            return if u == "B" { format!("{v:.0} B") } else { format!("{} {u}", coma(v)) };
        }
        v /= 1024.;
    }
    format!("{} TB", coma(v))
}

pub fn duracion(s: u64) -> String {
    let (d, h, m) = (s / 86400, s / 3600 % 24, s / 60 % 60);
    if d > 0 { format!("{d} d {h} h") } else if h > 0 { format!("{h} h {m} min") } else { format!("{m} min") }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn gpu_por_motor() {
        let v = [("pid_1_luid_0x0_0xA_phys_0_eng_0_engtype_3D", 30.), ("pid_2_luid_0x0_0xA_phys_0_eng_0_engtype_3D", 25.), ("pid_1_luid_0x0_0xA_phys_0_eng_1_engtype_Copy", 40.)];
        assert_eq!(uso_gpu(&v.map(|(n, x)| (n.to_string(), x))), Some(55.));
        assert_eq!(uso_gpu(&[]), None);
    }

    #[test]
    fn avisos_solo_cuando_toca() {
        let gb = 1u64 << 30;
        let mut h = Historial::default();
        assert!(avisos(&h).is_empty());
        let bien = Muestra { cpu: 99., memoria: 50., discos: vec![Disco { nombre: "C:".into(), total: 500 * gb, libre: 200 * gb }], bateria: Some((9, true)), red: Some(true), ..Default::default() };
        h.anadir(bien.clone());
        assert!(avisos(&h).is_empty());
        (0..HISTORIAL + 5).for_each(|_| h.anadir(bien.clone()));
        assert_eq!(h.0.len(), HISTORIAL);
        assert_eq!(avisos(&h).len(), 1);
        h.anadir(Muestra { cpu: 0., memoria: 97., bateria: Some((15, false)), red: Some(false), encendido: 11 * 86400, discos: vec![Disco { nombre: "D:".into(), total: 100 * gb, libre: gb }], ..bien });
        let v = avisos(&h);
        assert_eq!(v.iter().filter(|a| a.0).count(), 2);
        assert!(v[0].0 && v[0].1.contains("1,0 GB"), "{v:?}");
    }

    #[test]
    fn textos() {
        assert_eq!([tamano(900), tamano(1536), tamano(250 << 30), tamano(3 << 40)], ["900 B", "1,5 KB", "250 GB", "3,0 TB"]);
        assert_eq!([duracion(59), duracion(3700), duracion(90000)], ["0 min", "1 h 1 min", "1 d 1 h"]);
    }
}
