//! Start button icons, and the patch that imitates the taskbar behind them.

use crate::color::Color;
use crate::geometria::{esc, Rect};
use crate::lienzo::{Imagen, Lienzo};
use crate::logo;
use crate::modelo::IconoInicio::{self, *};

pub const ICONOS: [(IconoInicio, &str); 11] = [
    (Ventana, "Ventana"),
    (Inclinada, "Inclinada"),
    (Desktyle, "Desktyle"),
    (Puntos, "Puntos"),
    (Anillo, "Anillo"),
    (Estrella, "Estrella"),
    (Luna, "Luna"),
    (Rayo, "Rayo"),
    (Casa, "Casa"),
    (Corazon, "Corazón"),
    (Archivo, "Tuyo"),
];

pub const FORMATOS: [&str; 4] = ["png", "ico", "jpg", "jpeg"];

pub fn vale(ruta: &str) -> bool {
    ruta.rsplit_once('.').is_some_and(|(_, e)| FORMATOS.contains(&e.to_lowercase().as_str()))
}

pub fn se_puede_pintar(ruta: &str) -> bool {
    !ruta.to_lowercase().ends_with(".jpg") && !ruta.to_lowercase().ends_with(".jpeg")
}

fn forma(l: &mut Lienzo, r: Rect, c: Color, f: impl Fn(f32, f32) -> bool) {
    const N: i32 = 5;
    let lado = r.w.max(1) as f32;
    let en = |p: i32, i: i32| (p as f32 + (i as f32 + 0.5) / N as f32) / lado;
    l.mascara(
        r,
        |x, y| {
            let n = (0..N * N).filter(|i| f(en(x, i % N), en(y, i / N))).count() as i32;
            (n * 255 / (N * N)) as u8
        },
        c,
        255,
    );
}

fn en_poligono(p: &[(f32, f32)], u: f32, v: f32) -> bool {
    let mut si = false;
    let mut a = p[p.len() - 1];
    for &b in p {
        if (a.1 > v) != (b.1 > v) && u < (b.0 - a.0) * (v - a.1) / (b.1 - a.1) + a.0 {
            si = !si;
        }
        a = b;
    }
    si
}

pub fn dibujar(l: &mut Lienzo, r: Rect, icono: IconoInicio, c: Color, base: Color) {
    let lejos = |u: f32, v: f32, x: f32, y: f32| ((u - x).powi(2) + (v - y).powi(2)).sqrt();
    match icono {
        Ventana => {
            let hueco = (r.w as f32 * 0.08).round().max(1.) as i32;
            let q = (r.w - hueco) / 2;
            for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                l.caja(Rect::new(r.x + x * (q + hueco), r.y + y * (q + hueco), q, q), r.w as f32 * 0.05, c, 255);
            }
        }
        Inclinada => forma(l, r, c, |u, v| {
            let alto = 0.33 + 0.15 * u;
            let hoja = (0.02..0.44).contains(&u) || (0.51..0.98).contains(&u);
            let d = (v - 0.5).abs();
            hoja && (0.035..alto).contains(&d)
        }),
        Desktyle => logo::dibujar(l, r.x + (r.w - logo::ancho(r.h)) / 2, r.y, r.h, base, c),
        Puntos => forma(l, r, c, |u, v| lejos((u * 3.).fract(), (v * 3.).fract(), 0.5, 0.5) < 0.33),
        Anillo => forma(l, r, c, |u, v| {
            let d = lejos(u, v, 0.5, 0.5);
            (0.33..0.48).contains(&d) || d < 0.15
        }),
        Estrella => {
            let p: Vec<(f32, f32)> = (0..10)
                .map(|i| {
                    let (a, d) = (i as f32 * std::f32::consts::PI / 5., if i % 2 == 0 { 0.52 } else { 0.235 });
                    (0.5 + d * a.sin(), 0.54 - d * a.cos())
                })
                .collect();
            forma(l, r, c, |u, v| en_poligono(&p, u, v));
        }
        Luna => forma(l, r, c, |u, v| lejos(u, v, 0.48, 0.5) < 0.47 && lejos(u, v, 0.70, 0.36) > 0.38),
        Rayo => forma(l, r, c, |u, v| en_poligono(&[(0.60, 0.02), (0.16, 0.57), (0.46, 0.57), (0.38, 0.98), (0.84, 0.41), (0.53, 0.41)], u, v)),
        Casa => forma(l, r, c, |u, v| {
            let tejado = en_poligono(&[(0.5, 0.06), (0.99, 0.50), (0.01, 0.50)], u, v);
            let paredes = (0.15..0.85).contains(&u) && (0.45..0.94).contains(&v);
            let puerta = (0.40..0.60).contains(&u) && v > 0.62;
            (tejado || paredes) && !puerta
        }),
        Corazon => forma(l, r, c, |u, v| {
            let (x, y) = ((u - 0.5) * 2.5, (0.55 - v) * 2.5);
            let k = x * x + y * y - 1.;
            k * k * k < x * x * y * y * y
        }),
        Archivo => {
            l.contorno(r, r.w as f32 * 0.16, (r.w as f32 * 0.08).max(1.), c, 255);
            forma(l, r, c, |u, v| lejos(u, v, 0.68, 0.32) < 0.09 || en_poligono(&[(0.16, 0.82), (0.40, 0.44), (0.56, 0.66), (0.66, 0.56), (0.84, 0.82)], u, v));
        }
    }
}

pub fn distintos(a: u32, b: u32) -> bool {
    [0, 8, 16].iter().any(|d| (a >> d & 255).abs_diff(b >> d & 255) > 24)
}

pub fn pintar(img: &mut Imagen, c: Color) {
    for p in &mut img.px {
        let a = *p >> 24;
        let de = |v: u8| (v as u32 * a + 127) / 255;
        *p = a << 24 | de(c.0) << 16 | de(c.1) << 8 | de(c.2);
    }
}

pub fn tapa(boton: Rect, icono: i32, escala: f32) -> Rect {
    let e = |v: f32| (v * escala).round() as i32;
    let lado = (icono + e(4.)).max(e(30.)).min(boton.w.min(boton.h) - e(4.)).max(1);
    Rect::new(boton.x + (boton.w - lado) / 2, boton.y + (boton.h - lado) / 2, lado, lado)
}

/// `None` while the taskbar is too low to hold anything, as when it hides or Explorer restarts.
pub fn sitio_propio(barra: Rect, tiempo: Option<Rect>, escala: f32) -> Option<Rect> {
    let (m, w) = (esc(4, escala), esc(44, escala));
    let x = tiempo.filter(|t| t.x < barra.x + barra.w / 4).map_or(barra.x + 2 * m, |t| t.der() + m);
    Some(Rect::new(x, barra.y + m, w, barra.h - 2 * m)).filter(|r| r.h > 0)
}

/// Fills a rectangle from its surrounding pixels, so gradients and the hover glow are kept.
pub fn placa(borde: &[u32], w: i32, h: i32) -> Vec<u32> {
    let en = |x: i32, y: i32| borde[(y * (w + 2) + x) as usize];
    let canal = |p: u32, d: u32| (p >> d & 255) as f32;
    let mut v = Vec::with_capacity((w * h) as usize);
    for y in 1..=h {
        for x in 1..=w {
            let lados = [(en(0, y), x), (en(w + 1, y), w + 1 - x), (en(x, 0), y), (en(x, h + 1), h + 1 - y)].map(|(p, d)| (p, 1. / d as f32));
            let suma: f32 = lados.iter().map(|l| l.1).sum();
            let de = |d: u32| (lados.iter().map(|(p, k)| canal(*p, d) * k).sum::<f32>() / suma).round() as u32;
            v.push(0xFF00_0000 | de(16) << 16 | de(8) << 8 | de(0));
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_dibujo_se_ve_y_no_se_sale() {
        for lado in 14..=40 {
            for (i, n) in ICONOS {
                let w = lado + 2;
                let mut px = vec![0u32; (w * w) as usize];
                dibujar(&mut Lienzo::nuevo(w, w, &mut px), Rect::new(1, 1, lado, lado), i, Color(255, 0, 0), Color(255, 255, 255));
                let en = |x: i32, y: i32| px[(y * w + x) as usize];
                assert!((0..w).all(|k| en(k, 0) | en(k, w - 1) | en(0, k) | en(w - 1, k) == 0), "{n} {lado}");
                let llenos = px.iter().filter(|p| *p >> 24 > 200).count() as i32;
                assert!(llenos > lado * lado / 8, "{n} {lado}: {llenos}");
            }
        }
    }

    #[test]
    fn la_placa_sigue_a_su_alrededor() {
        assert!(placa(&[0xFF20_2428; 12 * 12], 10, 10).iter().all(|p| *p == 0xFF20_2428));
        let borde: Vec<u32> = (0..12 * 12).map(|i| 0xFF00_0000 | (i % 12) * 20).collect();
        let v = placa(&borde, 10, 10);
        assert!(v[50..60].windows(2).all(|p| p[0] <= p[1]) && v[50] < v[59]);
        let mut otro = borde.clone();
        otro[5 * 12 + 5] = 0xFFFF_FFFF;
        assert_eq!(placa(&otro, 10, 10), v);
    }

    #[test]
    fn la_tapa_cabe_en_el_boton() {
        let b = Rect::new(561, 1030, 62, 50);
        let r = tapa(b, 30, 1.25);
        assert_eq!((r.w, r.x, r.y), (38, 573, 1036));
        assert_eq!(tapa(b, 90, 1.25).w, 45);
        assert_eq!(tapa(Rect::new(0, 0, 3, 3), 20, 1.).w, 1);
    }

    #[test]
    fn formatos_que_valen() {
        assert!(vale("C:\\a\\mi logo.PNG") && vale("x.ico") && vale("x.jpeg"));
        assert!(!vale("x.gif") && !vale("x.svg") && !vale("png"));
        assert!(se_puede_pintar("x.png") && !se_puede_pintar("x.JPG"));
    }

    #[test]
    fn pintar_respeta_la_transparencia() {
        let mut i = Imagen { w: 3, h: 1, px: vec![0, 0x8010_2030, 0xFFFF_FFFF] };
        pintar(&mut i, Color(255, 0, 100));
        assert_eq!(i.px, [0, 0x8080_0032, 0xFFFF_0064]);
    }

    #[test]
    fn el_propio_va_a_la_esquina_o_tras_el_tiempo() {
        let barra = Rect::new(0, 1020, 1920, 60);
        assert_eq!(sitio_propio(barra, None, 1.25), Some(Rect::new(10, 1025, 55, 50)));
        assert_eq!(sitio_propio(barra, Some(Rect::new(8, 1020, 190, 60)), 1.25).unwrap().x, 203);
        assert_eq!(sitio_propio(barra, Some(Rect::new(1500, 1020, 190, 60)), 1.25).unwrap().x, 10);
        for h in [0, 2, 10] {
            assert_eq!(sitio_propio(Rect { h, ..barra }, None, 1.25), None);
        }
    }
}
