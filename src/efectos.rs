//! Window animation math: position and opacity over time.

use crate::modelo::{Curva, Efecto, Movimiento};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Momento {
    pub alfa: f32,
    pub dx: f32,
    pub dy: f32,
    pub encogida: f32,
}

pub fn curva(c: Curva, t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    match c {
        Curva::Suave => 1. - (1. - t).powi(3),
        Curva::Lineal => t,
        Curva::Elastica => {
            const K: f32 = 1.9;
            let u = t - 1.;
            1. + (K + 1.) * u.powi(3) + K * u * u
        }
        Curva::Rebote => {
            let (n, d) = (7.5625, 2.75);
            let bote = |u: f32, alto: f32| n * u * u + alto;
            match t * d {
                x if x < 1. => bote(t, 0.),
                x if x < 2. => bote(t - 1.5 / d, 0.75),
                x if x < 2.5 => bote(t - 2.25 / d, 0.9375),
                _ => bote(t - 2.625 / d, 0.984375),
            }
        }
    }
}

fn sentido(m: Movimiento) -> (f32, f32) {
    match m {
        Movimiento::Subir => (0., 1.),
        Movimiento::Bajar => (0., -1.),
        Movimiento::Izquierda => (1., 0.),
        Movimiento::Derecha => (-1., 0.),
        Movimiento::Ninguno | Movimiento::Fundir | Movimiento::Encoger => (0., 0.),
    }
}

pub fn entrar(e: &Efecto, t: f32) -> Momento {
    let falta = 1. - curva(e.curva, t);
    let (x, y) = sentido(e.movimiento);
    let d = e.distancia as f32 * falta;
    Momento { alfa: (t * 1.7).clamp(0., 1.), dx: x * d, dy: y * d, encogida: 0. }
}

pub fn salir(e: &Efecto, t: f32) -> Momento {
    let t = t.clamp(0., 1.);
    let hecho = t * t;
    let (x, y) = sentido(e.movimiento);
    let d = e.distancia as f32 * hecho;
    let encogida = if e.movimiento == Movimiento::Encoger { hecho } else { 0. };
    let alfa = if encogida > 0. { 1. - hecho * hecho } else { 1. - t };
    Momento { alfa, dx: -x * d, dy: -y * d, encogida }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CURVAS: [Curva; 4] = [Curva::Suave, Curva::Lineal, Curva::Elastica, Curva::Rebote];

    #[test]
    fn las_curvas_empiezan_y_acaban_bien() {
        for c in CURVAS {
            assert!(curva(c, 0.).abs() < 0.001 && (curva(c, 1.) - 1.).abs() < 0.001, "{c:?}");
            assert_eq!(curva(c, 5.), curva(c, 1.));
            let v: Vec<f32> = (0..=100).map(|i| curva(c, i as f32 / 100.)).collect();
            assert!(v.windows(2).all(|p| (p[0] - p[1]).abs() < 0.09), "salto en {c:?}");
            assert_eq!(v.iter().any(|x| *x > 1.01), c == Curva::Elastica, "{c:?}");
        }
    }

    #[test]
    fn entra_y_sale() {
        for c in CURVAS {
            let e = Efecto { movimiento: Movimiento::Subir, distancia: 60, curva: c, ..Default::default() };
            let (a, b) = (entrar(&e, 0.), entrar(&e, 1.));
            assert!(a.alfa == 0. && (a.dy - 60.).abs() < 0.1, "viene de abajo");
            assert!(b.alfa == 1. && b.dx.abs() < 0.1 && b.dy.abs() < 0.1, "acaba en su sitio");
            assert_eq!((salir(&e, 0.).alfa, salir(&e, 1.).alfa, salir(&e, 1.).dy), (1., 0., -60.), "se va hacia arriba");
        }
        let e = Efecto { movimiento: Movimiento::Encoger, distancia: 60, ..Default::default() };
        assert_eq!((salir(&e, 1.).encogida, salir(&e, 1.).dx, salir(&e, 1.).alfa), (1., 0., 0.));
    }
}
