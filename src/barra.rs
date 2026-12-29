//! Taskbar widgets: where they fit and what is dropped when space runs out.

use crate::geometria::Rect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pieza {
    Musica,
    Equipo,
    Red,
    Correo,
    Pilas,
    Inicio,
}

pub fn hueco(barra: Rect, ocupados: &[Rect], derecha: bool, minimo: i32, margen: i32) -> Option<Rect> {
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
    if derecha {
        libres.reverse();
    }
    libres.iter().find(|r| r.w >= minimo).or(libres.iter().rev().max_by_key(|r| r.w)).copied()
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
        assert_eq!(hueco(BARRA, &v, false, 300, 6), Some(Rect::new(160, 1032, 534, 48)));
        assert_eq!(hueco(BARRA, &v, true, 300, 6), Some(Rect::new(1194, 1032, 440, 48)));
        assert_eq!(hueco(BARRA, &v, true, 500, 6).unwrap().x, 160);
        assert_eq!(hueco(BARRA, &v, true, 900, 6).unwrap().x, 160);
    }

    #[test]
    fn barra_llena_o_vacia() {
        assert_eq!(hueco(BARRA, &[], false, 100, 0), Some(BARRA));
        assert_eq!(hueco(BARRA, &[en(0, 1920)], false, 100, 0), None);
        assert_eq!(hueco(BARRA, &[Rect::new(0, 0, 1920, 40)], true, 100, 0), Some(BARRA));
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
