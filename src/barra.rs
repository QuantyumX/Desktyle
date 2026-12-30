//! Taskbar widgets: where they fit and what is dropped when space runs out.

use crate::geometria::Rect;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Pieza {
    Musica,
    Equipo,
    Red,
    Correo,
    Pilas,
    Inicio,
}

/// The free place, and whether to align it to the right. If the right one is too small and it ends up in another, no.
pub fn hueco(barra: Rect, ocupados: &[Rect], derecha: bool, minimo: i32, margen: i32) -> Option<(Rect, bool)> {
    let mut v: Vec<Rect> = ocupados.iter().filter(|r| r.w > 0 && r.h > 0 && r.pisa(&barra)).copied().collect();
    v.sort_by_key(|r| r.x);
    let mut libres = vec![];
    let mut x = barra.x;
    for (a, b) in v.iter().map(|r| (r.x, r.der())).chain([(barra.der(), barra.der())]) {
        let w = a - x - 2 * margen;
        if w > 0 {
            libres.push(Rect::new(x + margen, barra.y, w, barra.h));
        }
        x = x.max(b);
    }
    let ultimo = libres.last().copied();
    if derecha {
        libres.reverse();
    }
    let r = libres.iter().find(|r| r.w >= minimo).or(libres.iter().rev().max_by_key(|r| r.w)).copied()?;
    Some((r, derecha && Some(r) == ultimo))
}

/// The ones without a saved place go last, as they came.
pub fn ordenar(piezas: &mut [(Pieza, i32, i32)], orden: &[Pieza]) {
    piezas.sort_by_key(|p| orden.iter().position(|o| *o == p.0).unwrap_or(usize::MAX));
}

/// One step towards its place. Same pace as the icons of the bar.
pub fn acercar(x: f32, meta: f32, dt: f32) -> f32 {
    let nueva = x + (meta - x) * (1. - (-dt / 0.06).exp());
    if (meta - nueva).abs() <= 0.5 { meta } else { nueva }
}

/// The new order when a piece is dragged and its left edge is at `x`. None while it stays in its place.
/// It passes another when its front edge reaches the middle, so it can't jump back and forth.
pub fn llevar(piezas: &[(Pieza, Rect)], cual: Pieza, x: i32) -> Option<Vec<Pieza>> {
    let a = piezas.iter().position(|p| p.0 == cual)?;
    let medio = |i: usize| piezas[i].1.x + piezas[i].1.w / 2;
    let der = x + piezas[a].1.w;
    let b = (0..a).find(|i| x < medio(*i)).or_else(|| (a + 1..piezas.len()).rev().find(|i| der > medio(*i)))?;
    let mut v: Vec<Pieza> = piezas.iter().map(|p| p.0).collect();
    let p = v.remove(a);
    v.insert(b, p);
    Some(v)
}

/// Whether the strip changes sides: the mouse is closer to the place over there, and it is another place.
pub fn cruza(x: i32, aqui: Rect, alli: Rect) -> bool {
    let lejos = |r: Rect| (x - r.x - r.w / 2).abs();
    !alli.pisa(&aqui) && lejos(alli) < lejos(aqui)
}

pub fn repartir(piezas: &[(Pieza, i32, i32)], w: i32, entre: i32) -> Vec<(Pieza, i32, i32)> {
    let mut n = piezas.len();
    let ancho = |n: usize, f: fn(&(Pieza, i32, i32)) -> i32| piezas[..n].iter().map(f).sum::<i32>() + entre * (n as i32 - 1).max(0);
    while n > 0 && ancho(n, |p| p.2) > w {
        n -= 1;
    }
    let mut falta = (ancho(n, |p| p.1) - w).max(0);
    let mut x = 0;
    piezas[..n]
        .iter()
        .map(|(p, quiere, minimo)| {
            let quita = falta.min(quiere - minimo);
            falta -= quita;
            let sitio = (*p, x, quiere - quita);
            x += quiere - quita + entre;
            sitio
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const BARRA: Rect = Rect { x: 0, y: 1032, w: 1920, h: 48 };

    fn en(x: i32, w: i32) -> Rect {
        Rect::new(x, 1034, w, 44)
    }

    #[test]
    fn iconos_centrados() {
        let v = [en(1640, 280), en(700, 44), en(744, 44), en(788, 400), en(4, 150)];
        assert_eq!(hueco(BARRA, &v, false, 300, 6), Some((Rect::new(160, 1032, 534, 48), false)));
        assert_eq!(hueco(BARRA, &v, true, 300, 6), Some((Rect::new(1194, 1032, 440, 48), true)));
        assert_eq!(hueco(BARRA, &v, true, 500, 6), Some((Rect::new(160, 1032, 534, 48), false)), "sin sitio a la derecha, pegado a Inicio");
        assert_eq!(hueco(BARRA, &v, true, 900, 6).unwrap().0.x, 160);
    }

    #[test]
    fn barra_llena_o_vacia() {
        assert_eq!(hueco(BARRA, &[], false, 100, 0), Some((BARRA, false)));
        assert_eq!(hueco(BARRA, &[en(0, 1920)], false, 100, 0), None);
        assert_eq!(hueco(BARRA, &[Rect::new(0, 0, 1920, 40)], true, 100, 0), Some((BARRA, true)));
    }

    #[test]
    fn se_acercan_sin_pasarse() {
        let (mut x, mut n) = (0., 0);
        while x != 300. {
            let y = acercar(x, 300., 0.016);
            assert!(y > x && y <= 300.);
            (x, n) = (y, n + 1);
        }
        assert!((10..40).contains(&n), "{n}");
        assert_eq!(acercar(0., 300., f32::INFINITY), 300.);
    }

    #[test]
    fn se_cambian_de_orden() {
        let v = [(Pieza::Musica, Rect::new(0, 0, 200, 40)), (Pieza::Equipo, Rect::new(206, 0, 90, 40)), (Pieza::Red, Rect::new(302, 0, 90, 40))];
        assert_eq!(llevar(&v, Pieza::Musica, 50), None);
        assert_eq!(llevar(&v, Pieza::Musica, 52), Some(vec![Pieza::Equipo, Pieza::Musica, Pieza::Red]));
        assert_eq!(llevar(&v, Pieza::Equipo, 100), None);
        assert_eq!(llevar(&v, Pieza::Equipo, 99), Some(vec![Pieza::Equipo, Pieza::Musica, Pieza::Red]));
        let ya = [(Pieza::Equipo, Rect::new(0, 0, 90, 40)), (Pieza::Musica, Rect::new(96, 0, 200, 40)), v[2]];
        assert_eq!(llevar(&ya, Pieza::Equipo, 99), None, "no vuelve atrás");
        assert_eq!(llevar(&v, Pieza::Musica, 150), Some(vec![Pieza::Equipo, Pieza::Red, Pieza::Musica]));
        assert_eq!(llevar(&v, Pieza::Red, 10), Some(vec![Pieza::Red, Pieza::Musica, Pieza::Equipo]));
        assert_eq!(llevar(&v, Pieza::Correo, 10), None);
        let mut p = [(Pieza::Musica, 1, 1), (Pieza::Equipo, 1, 1), (Pieza::Red, 1, 1)];
        ordenar(&mut p, &[Pieza::Red, Pieza::Musica]);
        assert_eq!(p.map(|p| p.0), [Pieza::Red, Pieza::Musica, Pieza::Equipo]);
    }

    #[test]
    fn cambia_de_lado_solo_si_hay_otro_sitio() {
        let (izq, der) = (en(70, 430), en(1200, 430));
        assert!(!cruza(700, izq, der));
        assert!(cruza(900, izq, der) && !cruza(900, der, izq));
        assert!(cruza(800, der, izq) && !cruza(800, izq, der));
        assert!(!cruza(1900, izq, izq) && !cruza(1900, izq, en(100, 430)), "es el mismo hueco");
    }

    #[test]
    fn se_estrecha_y_luego_quita() {
        let v = [(Pieza::Musica, 260, 150), (Pieza::Equipo, 90, 90), (Pieza::Correo, 50, 50)];
        assert_eq!(repartir(&v, 1000, 10), [(Pieza::Musica, 0, 260), (Pieza::Equipo, 270, 90), (Pieza::Correo, 370, 50)]);
        assert_eq!(repartir(&v, 380, 10), [(Pieza::Musica, 0, 220), (Pieza::Equipo, 230, 90), (Pieza::Correo, 330, 50)]);
        assert_eq!(repartir(&v, 300, 10), [(Pieza::Musica, 0, 200), (Pieza::Equipo, 210, 90)]);
        assert_eq!(repartir(&v, 100, 10), []);
        assert_eq!(repartir(&[], 100, 10), []);
    }
}
