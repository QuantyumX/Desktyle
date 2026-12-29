//! Built-in themes and theme generator.

use crate::color::Color;
use crate::modelo::{Alineacion, Estilo};

pub fn temas() -> Vec<(&'static str, Estilo)> {
    let h = |s: &str| Color::leer(s).unwrap();
    let b = Estilo::default;
    vec![
        ("Medianoche", b()),
        ("Cristal", Estilo {
            fondo: h("#FFFFFF"), degradado: false, opacidad: 14, redondeo: 18, borde_opacidad: 38,
            titulo_opacidad: 0, acento: h("#7DD3FC"), titulo_color: h("#FFFFFF"), texto_color: h("#FFFFFF"), ..b()
        }),
        ("Papel", Estilo {
            fondo: h("#FBF8F1"), fondo_final: h("#F1EADB"), opacidad: 95, redondeo: 8, borde: h("#8A7B5C"), borde_opacidad: 30,
            acento: h("#C2683A"), titulo_color: h("#4A3F2B"), titulo_fondo: h("#C2683A"), titulo_opacidad: 10,
            texto_color: h("#3B3426"), texto_sombra: false, ..b()
        }),
        ("Terracota", Estilo {
            fondo: h("#5B2A1E"), fondo_final: h("#8C4530"), opacidad: 86, redondeo: 20, borde: h("#F3B48B"), borde_opacidad: 30,
            acento: h("#FFB37A"), titulo_color: h("#FFE3CF"), texto_color: h("#FFF1E6"), titulo_alineacion: Alineacion::Centro, ..b()
        }),
        ("Bosque", Estilo {
            fondo: h("#10241C"), fondo_final: h("#1F4534"), opacidad: 84, redondeo: 16, borde: h("#8FD9B0"), borde_opacidad: 22,
            acento: h("#6EE7A9"), titulo_color: h("#D8F5E4"), texto_color: h("#E9F8EF"), ..b()
        }),
        ("Aurora", Estilo {
            fondo: h("#3B1D6E"), fondo_final: h("#0E6E7A"), opacidad: 80, redondeo: 22, borde: h("#C9B8FF"), borde_opacidad: 34,
            acento: h("#F0ABFC"), titulo_color: h("#F6EEFF"), texto_color: h("#F3F7FF"), titulo_opacidad: 0, ..b()
        }),
        ("Terminal", Estilo {
            fondo: h("#050805"), degradado: false, opacidad: 92, redondeo: 0, borde: h("#39FF88"), borde_opacidad: 70,
            acento: h("#39FF88"), titulo_color: h("#050805"), titulo_fondo: h("#39FF88"), titulo_opacidad: 88,
            texto_color: h("#9BFFC4"), fuente: "Consolas".into(), texto_sombra: false, ..b()
        }),
        ("Invisible", Estilo {
            fondo: h("#000000"), degradado: false, opacidad: 0, redondeo: 10, borde_grosor: 0, titulo_opacidad: 0,
            acento: h("#FFFFFF"), titulo_color: h("#FFFFFF"), texto_color: h("#FFFFFF"), titulo_alineacion: Alineacion::Centro, ..b()
        }),
        ("Neón", Estilo {
            fondo: h("#0B0620"), fondo_final: h("#240B45"), opacidad: 88, redondeo: 6, borde: h("#FF2BD6"), borde_grosor: 2, borde_opacidad: 85,
            acento: h("#22E6FF"), titulo_color: h("#7DF1FF"), titulo_fondo: h("#FF2BD6"), titulo_opacidad: 16, texto_color: h("#F3EEFF"), ..b()
        }),
        ("Océano", Estilo {
            fondo: h("#0A2540"), fondo_final: h("#0F5C7A"), opacidad: 82, redondeo: 26, borde: h("#8FE3F5"), borde_opacidad: 26,
            acento: h("#5EEAD4"), titulo_color: h("#DDF7FF"), titulo_opacidad: 0, texto_color: h("#EAF8FF"), ..b()
        }),
        ("Sakura", Estilo {
            fondo: h("#FFF3F7"), fondo_final: h("#FAD3E1"), opacidad: 94, redondeo: 22, borde: h("#D9799B"), borde_opacidad: 34,
            acento: h("#C93A70"), titulo_color: h("#7A2347"), titulo_opacidad: 0, titulo_alineacion: Alineacion::Centro,
            texto_color: h("#4A1F30"), texto_sombra: false, ..b()
        }),
        ("Atardecer", Estilo {
            fondo: h("#4A1942"), fondo_final: h("#B4472F"), opacidad: 86, redondeo: 18, borde: h("#FFC48A"), borde_opacidad: 30,
            acento: h("#FFD66B"), titulo_color: h("#FFEBD2"), titulo_fondo: h("#FFD66B"), titulo_opacidad: 10, texto_color: h("#FFF4E8"), ..b()
        }),
        ("Nórdico", Estilo {
            fondo: h("#2B313D"), degradado: false, opacidad: 96, redondeo: 6, borde_grosor: 0,
            acento: h("#88C0D0"), titulo_color: h("#D8DEE9"), titulo_fondo: h("#88C0D0"), titulo_opacidad: 14, texto_color: h("#ECEFF4"), texto_sombra: false, ..b()
        }),
        ("Café", Estilo {
            fondo: h("#2A1C14"), fondo_final: h("#4B3325"), opacidad: 92, redondeo: 10, borde: h("#E8B878"), borde_opacidad: 40,
            acento: h("#E8B878"), titulo_color: h("#F6DDBB"), titulo_opacidad: 0, titulo_alineacion: Alineacion::Centro,
            texto_color: h("#F7ECDF"), fuente: "Georgia".into(), ..b()
        }),
        ("Escarcha", Estilo {
            fondo: h("#EAF3FF"), fondo_final: h("#C9DDF7"), opacidad: 78, redondeo: 28, borde: h("#FFFFFF"), borde_grosor: 2, borde_opacidad: 80,
            acento: h("#2563EB"), titulo_color: h("#1E3A5F"), titulo_opacidad: 0, texto_color: h("#17283F"), texto_sombra: false, ..b()
        }),
        ("Alto contraste", Estilo {
            fondo: h("#000000"), degradado: false, opacidad: 100, redondeo: 0, borde: h("#FFFFFF"), borde_grosor: 2, borde_opacidad: 100,
            acento: h("#FFE600"), titulo_color: h("#000000"), titulo_fondo: h("#FFE600"), titulo_opacidad: 100,
            texto_color: h("#FFFFFF"), texto_sombra: false, ..b()
        }),
    ]
}

pub fn aplicar(destino: &mut Estilo, tema: &Estilo) {
    *destino = Estilo {
        vista: destino.vista,
        icono_de_windows: destino.icono_de_windows,
        icono: destino.icono,
        separacion: destino.separacion,
        nombres: destino.nombres,
        lineas: destino.lineas,
        reposo: destino.reposo,
        texto_tamano: destino.texto_tamano,
        titulo_tamano: destino.titulo_tamano,
        titulo_visible: destino.titulo_visible,
        ..tema.clone()
    };
}

pub fn es(e: &Estilo, tema: &Estilo) -> bool {
    let de = |e: &Estilo| (e.fondo, e.fondo_final, e.opacidad, e.redondeo, e.texto_color);
    de(e) == de(tema)
}

pub fn realce(p: Paleta) -> Color {
    Color::de_hsv(p.principal.0, (p.principal.1 * 0.8).clamp(0.12, 0.6), 0.98)
}

pub fn generar(tono: f32, saturacion: f32, azar: [f32; 3]) -> Estilo {
    let s = saturacion.clamp(0.12, 0.85);
    let claro = azar[0] > 0.72;
    let giro = [30., -30., 150., 60.][(azar[1] * 3.99) as usize];
    let otro = (tono + giro).rem_euclid(360.);
    let (fondo, fondo_final) = if claro {
        (Color::de_hsv(tono, s * 0.12, 0.98), Color::de_hsv(otro, s * 0.22, 0.93))
    } else {
        (Color::de_hsv(tono, s * 0.75, 0.20), Color::de_hsv(otro, s * 0.75, 0.36))
    };
    let texto = fondo.mezcla(fondo_final, 0.5).contraste();
    let acento = Color::de_hsv(otro, 0.65, if claro { 0.72 } else { 0.98 });
    Estilo {
        fondo,
        fondo_final,
        degradado: true,
        opacidad: if claro { 92 } else { 82 },
        redondeo: 4 + (azar[2] * 22.) as i32,
        borde: acento,
        borde_opacidad: 34,
        acento,
        titulo_color: texto,
        titulo_fondo: acento,
        titulo_opacidad: 12,
        texto_color: texto,
        texto_sombra: !claro,
        ..Estilo::default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paleta {
    pub principal: (f32, f32),
    pub segundo: (f32, f32),
}

fn giro(de: f32, a: f32) -> f32 {
    (a - de + 180.).rem_euclid(360.) - 180.
}

const FAMILIA: f32 = 70.;

pub fn paleta(px: &[u32]) -> Paleta {
    const N: usize = 36;
    let paso = 360. / N as f32;
    let mut peso = [0f32; N];
    let mut colores = Vec::new();
    for p in px.iter().filter(|p| *p >> 24 > 127) {
        let (h, s, v) = Color((p >> 16) as u8, (p >> 8) as u8, *p as u8).hsv();
        let viveza = s * v;
        if viveza < 0.05 || s < 0.1 {
            continue;
        }
        let w = viveza.min(0.3).sqrt();
        peso[((h / paso) as usize).min(N - 1)] += w;
        colores.push((h, s, w));
    }
    let suave: [f32; N] = std::array::from_fn(|i| peso[i] + 0.7 * (peso[(i + 1) % N] + peso[(i + N - 1) % N]) + 0.3 * (peso[(i + 2) % N] + peso[(i + N - 2) % N]));
    if peso.iter().sum::<f32>() < px.len() as f32 * 0.01 {
        return Paleta { principal: (220., 0.12), segundo: (232., 0.12) };
    }
    let mayor = |vale: &dyn Fn(f32) -> bool| (0..N).filter(|i| vale((*i as f32 + 0.5) * paso)).max_by(|a, b| suave[*a].total_cmp(&suave[*b]));
    let media = |i: usize| {
        let centro = (i as f32 + 0.5) * paso;
        let (mut g, mut s, mut w) = (0., 0., 0f32);
        for (h, sat, p) in &colores {
            let d = giro(centro, *h);
            if d.abs() <= 15. {
                (g, s, w) = (g + d * p, s + sat * p, w + p);
            }
        }
        let w = w.max(1e-6);
        ((centro + g / w).rem_euclid(360.), s / w)
    };
    let i = mayor(&|_| true).unwrap_or(0);
    let principal = media(i);
    let vecino = mayor(&|h| (25. ..=FAMILIA - 5.).contains(&giro(principal.0, h).abs())).filter(|j| suave[*j] > suave[i] * 0.12);
    let segundo = vecino.map(media).unwrap_or_else(|| {
        let lado = |s: f32| colores.iter().filter(|c| (0. ..40.).contains(&(giro(principal.0, c.0) * s))).map(|c| c.2).sum::<f32>();
        ((principal.0 + if lado(1.) >= lado(-1.) { 14. } else { -14. }).rem_euclid(360.), principal.1)
    });
    Paleta { principal, segundo }
}

pub fn a_juego(p: Paleta, azar: [f32; 3]) -> Estilo {
    let (mut a, mut b) = (p.principal, p.segundo);
    if azar[0] > 0.6 {
        std::mem::swap(&mut a, &mut b);
    }
    let sat = |s: f32| (s * 0.85).clamp(0.1, 0.72);
    let fondo = Color::de_hsv(a.0, sat(a.1), 0.17 + 0.05 * azar[1]);
    let fondo_final = Color::de_hsv(b.0, sat(b.1), 0.32 + 0.08 * azar[1]);
    let texto = fondo.mezcla(fondo_final, 0.5).contraste();
    let acento = realce(p);
    Estilo {
        fondo,
        fondo_final,
        opacidad: 80,
        redondeo: 6 + (azar[2] * 18.) as i32,
        borde: acento,
        borde_opacidad: 32,
        acento,
        titulo_color: texto,
        titulo_fondo: acento,
        titulo_opacidad: 10,
        texto_color: texto,
        ..Estilo::default()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn contraste(a: Color, b: Color) -> f32 {
        let luz = |c: Color| {
            let v = |x: u8| { let x = x as f32 / 255.; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
            0.2126 * v(c.0) + 0.7152 * v(c.1) + 0.0722 * v(c.2) + 0.05
        };
        (luz(a) / luz(b)).max(luz(b) / luz(a))
    }

    #[test]
    fn temas_validos_y_legibles() {
        for (n, t) in temas() {
            let mut c = t.clone();
            c.sanear();
            assert_eq!(c, t, "{n} fuera de rango");
            if t.opacidad >= 50 {
                let final_ = if t.degradado { t.fondo_final } else { t.fondo };
                assert!(contraste(t.texto_color, t.fondo).min(contraste(t.texto_color, final_)) >= 4.5, "{n} no se lee");
                let barra = t.fondo.mezcla(t.titulo_fondo, t.titulo_opacidad as f32 / 100.);
                assert!(contraste(t.titulo_color, barra) >= 4.5, "el título de {n} no se lee");
            }
        }
        let mut v: Vec<_> = temas().into_iter().map(|t| t.0).collect();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), 16);
        for i in 0..200 {
            let f = i as f32 / 200.;
            let e = generar(f * 360., f, [f, (f * 7.) % 1., (f * 3.) % 1.]);
            let mut c = e.clone();
            c.sanear();
            assert_eq!(c, e);
            for fondo in [e.fondo, e.fondo_final] {
                assert!((fondo.luz() - e.texto_color.luz()).abs() > 0.4, "{e:?}");
            }
        }
    }

    fn imagen(partes: &[(f32, f32, f32, usize)]) -> Vec<u32> {
        let px = |c: Color| 0xFF00_0000 | (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32;
        partes.iter().flat_map(|(h, s, v, n)| (0..*n).map(move |i| px(Color::de_hsv(h + (i % 9) as f32 - 4., *s, *v)))).collect()
    }

    #[test]
    fn a_juego_no_se_sale_de_los_colores_del_fondo() {
        let casos = [
            (vec![(215., 0.8, 0.35, 700), (265., 0.6, 0.4, 250), (28., 0.95, 1., 90)], 215.),
            (vec![(280., 0.7, 0.3, 500), (225., 0.7, 0.5, 200), (0., 0., 0.05, 900)], 280.),
            (vec![(222., 0.75, 0.6, 900)], 222.),
            (vec![(355., 0.8, 0.6, 600), (5., 0.8, 0.6, 600)], 0.),
        ];
        for (c, tono) in casos {
            let p = paleta(&imagen(&c));
            assert!(giro(tono, p.principal.0).abs() < 12., "{tono}: {p:?}");
            assert!(giro(p.principal.0, p.segundo.0).abs() <= FAMILIA, "{p:?}");
            for i in 0..60 {
                let f = i as f32 / 60.;
                let e = a_juego(p, [f, (f * 7.) % 1., (f * 3.) % 1.]);
                for c in [e.fondo, e.fondo_final, e.acento, e.borde] {
                    assert!(giro(p.principal.0, c.hsv().0).abs() <= FAMILIA + 6., "{tono}: {c:?} de {p:?}");
                }
                assert!((e.fondo_final.luz() - e.texto_color.luz()).abs() > 0.4);
                let mut sano = e.clone();
                sano.sanear();
                assert_eq!(sano, e);
            }
        }
        assert!(paleta(&[0xFF80_8080; 90]).principal.1 < 0.2);
        assert!(paleta(&[]).principal.1 < 0.2);
    }

    #[test]
    fn cada_tema_se_reconoce() {
        let todos = temas();
        for (n, t) in &todos {
            let mut e = Estilo::default();
            aplicar(&mut e, t);
            e.acento = Color(1, 2, 3);
            assert_eq!(todos.iter().filter(|(_, o)| es(&e, o)).map(|o| o.0).collect::<Vec<_>>(), [*n]);
        }
    }

    #[test]
    fn aplicar_respeta_la_distribucion() {
        let mut e = Estilo { icono: 96, nombres: false, ..Default::default() };
        aplicar(&mut e, &temas()[2].1);
        assert_eq!((e.icono, e.nombres, e.fondo), (96, false, temas()[2].1.fondo));
    }
}
