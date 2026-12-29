//! Animated drawings for the Help page. Stateless: each frame depends only on the time.

use crate::color::Color;
use crate::geometria::Rect;
use crate::lienzo::Lienzo;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Escena {
    Parcelas,
    Reglas,
    CarpetaViva,
    Pestanas,
    Buscar,
    Varios,
    Alinear,
    Aspecto,
    Escenas,
    Privado,
    Fondos,
    Emergentes,
    Widgets,
    Tareas,
    Barra,
    Inicio,
    Dock,
    Cursores,
    Efectos,
    Animaciones,
    Marco,
    Iconos,
    Sonidos,
    Paquetes,
    Copias,
    Modo,
}

const ANCHO: f32 = 320.;
const ALTO: f32 = 120.;

const TONOS: [Color; 6] = [Color(96, 165, 250), Color(244, 114, 182), Color(52, 211, 153), Color(251, 191, 36), Color(167, 139, 250), Color(251, 146, 60)];
const OSCURO: Color = Color(24, 28, 40);
const BLANCO: Color = Color(255, 255, 255);

fn paso(t: f32, a: f32, b: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn ida_y_vuelta(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    paso(t, a, b) - paso(t, c, d)
}

fn entre(a: f32, b: f32, f: f32) -> f32 {
    a + (b - a) * f
}

struct Pincel<'a, 'b> {
    l: &'a mut Lienzo<'b>,
    acento: Color,
    todo: Rect,
    radio: f32,
    x: f32,
    y: f32,
    k: f32,
}

impl Pincel<'_, '_> {
    fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let (x0, y0) = ((self.x + x * self.k).round(), (self.y + y * self.k).round());
        Rect::new(x0 as i32, y0 as i32, ((self.x + (x + w) * self.k).round() - x0) as i32, ((self.y + (y + h) * self.k).round() - y0) as i32)
    }

    #[allow(clippy::too_many_arguments)]
    fn caja(&mut self, x: f32, y: f32, w: f32, h: f32, radio: f32, c: Color, alfa: f32) {
        let r = self.r(x, y, w, h);
        if alfa > 0. && r.w > 0 && r.h > 0 {
            self.l.caja(r, radio * self.k, c, (alfa.min(1.) * 255.) as u8);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn borde(&mut self, x: f32, y: f32, w: f32, h: f32, radio: f32, grosor: f32, c: Color, alfa: f32) {
        let r = self.r(x, y, w, h);
        self.l.contorno(r, radio * self.k, grosor * self.k, c, (alfa.clamp(0., 1.) * 255.) as u8);
    }

    fn linea(&mut self, pts: &[(f32, f32)], grosor: f32, c: Color, alfa: f32) {
        let v: Vec<_> = pts.iter().map(|p| (self.x + p.0 * self.k, self.y + p.1 * self.k)).collect();
        self.l.trazo(&v, grosor * self.k, |_| c, (alfa.clamp(0., 1.) * 255.) as u8);
    }

    fn arco(&mut self, x: f32, y: f32, radio: f32, grosor: f32, desde: f32, vueltas: f32, c: Color, alfa: f32) {
        self.l.arco(self.x + x * self.k, self.y + y * self.k, radio * self.k, grosor * self.k, desde, vueltas, c, (alfa.clamp(0., 1.) * 255.) as u8);
    }

    fn franja(&mut self, y0: f32, y1: f32, c: Color, alfa: f32) {
        let r = self.r(0., y0, 0., y1 - y0);
        self.tapar(Rect { x: self.todo.x, w: self.todo.w, ..r }, c, alfa);
    }

    fn tapar(&mut self, trozo: Rect, c: Color, alfa: f32) {
        let antes = self.l.recorte;
        let (x0, y0) = (trozo.x.max(antes.x), trozo.y.max(antes.y));
        let (x1, y1) = (trozo.der().min(antes.der()), trozo.aba().min(antes.aba()));
        if x1 > x0 && y1 > y0 {
            self.l.recorte = Rect::new(x0, y0, x1 - x0, y1 - y0);
            self.l.caja(self.todo, self.radio, c, (alfa.clamp(0., 1.) * 255.) as u8);
            self.l.recorte = antes;
        }
    }

    fn figura(&mut self, pts: &[(f32, f32)], c: Color) {
        let v: Vec<(f32, f32)> = pts.iter().map(|p| (self.x + p.0 * self.k, self.y + p.1 * self.k)).collect();
        let (x0, y0) = v.iter().fold((f32::MAX, f32::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)));
        let (x1, y1) = v.iter().fold((f32::MIN, f32::MIN), |m, p| (m.0.max(p.0), m.1.max(p.1)));
        let r = Rect::new(x0.floor() as i32, y0.floor() as i32, (x1.ceil() - x0.floor()) as i32, (y1.ceil() - y0.floor()) as i32);
        let dentro = |x: f32, y: f32| {
            let cruza = |a: (f32, f32), b: (f32, f32)| (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0;
            (0..v.len()).filter(|i| cruza(v[*i], v[(i + 1) % v.len()])).count() % 2 == 1
        };
        let cob = |x: i32, y: i32| {
            let n = (0..16).filter(|i| dentro(r.x as f32 + x as f32 + (i % 4) as f32 / 4. + 0.125, r.y as f32 + y as f32 + (i / 4) as f32 / 4. + 0.125)).count();
            (n * 255 / 16) as u8
        };
        self.l.mascara(r, cob, c, 255);
    }

    fn icono(&mut self, x: f32, y: f32, c: Color, alfa: f32) {
        self.caja(x, y, 16., 16., 4., c, alfa);
        self.caja(x - 1., y + 19., 18., 3., 1.5, BLANCO, 0.6 * alfa);
    }

    fn parcela(&mut self, x: f32, y: f32, w: f32, h: f32, titulo: Color) {
        self.caja(x, y, w, h, 8., OSCURO, 0.82);
        self.borde(x, y, w, h, 8., 1., BLANCO, 0.14);
        self.caja(x + 9., y + 8., 34., 4., 2., titulo, 0.95);
    }

    fn ventana(&mut self, x: f32, y: f32, w: f32, h: f32, titulo: Color, alfa: f32) {
        self.caja(x, y, w, h, 7., Color(236, 239, 246), alfa);
        self.caja(x, y, w, 14., 7., titulo, alfa);
        self.caja(x, y + 7., w, 7., 0., titulo, alfa);
        for i in 0..3 {
            self.caja(x + w - 10. - 8. * i as f32, y + 5., 4., 4., 2., BLANCO, 0.8 * alfa);
        }
        for (i, f) in [0.75, 0.55, 0.65].into_iter().enumerate() {
            self.caja(x + 9., y + 22. + 9. * i as f32, (w - 18.) * f, 4., 2., Color(150, 160, 180), alfa * if y + 26. + 9. * (i as f32) < y + h { 0.8 } else { 0. });
        }
    }

    fn puntero(&mut self, x: f32, y: f32) {
        self.flecha(x, y, 0.36, BLANCO);
    }

    fn flecha(&mut self, x: f32, y: f32, k: f32, c: Color) {
        let forma = [(0., 0.), (0., 34.), (9., 26.), (23., 25.), (0., 0.)].map(|p| (x + p.0 * k, y + p.1 * k));
        let g = (4. * k).max(1.4);
        self.linea(&forma, 2. * g, OSCURO, 1.);
        self.figura(&forma[..4], c);
        self.linea(&forma, 0.3 * g, c, 1.);
    }
}

pub fn dibujar(l: &mut Lienzo, r: Rect, radio: f32, acento: Color, v: Escena, t: f32) {
    l.paisaje(r, radio, acento);
    let antes = l.recortar(r);
    let k = (r.w as f32 / ANCHO).min(r.h as f32 / ALTO);
    let (x, y) = (r.x as f32 + (r.w as f32 - ANCHO * k) / 2., r.y as f32 + (r.h as f32 - ALTO * k) / 2.);
    escena(&mut Pincel { l, acento, todo: r, radio, x, y, k }, v, t);
    l.recorte = antes;
}

fn escena(e: &mut Pincel, v: Escena, t: f32) {
    let acento = e.acento;
    match v {
        Escena::Parcelas => {
            let t = t % 6.;
            e.parcela(44., 16., 104., 88., acento);
            e.parcela(172., 16., 104., 88., acento);
            let sueltos = [(14., 12.), (150., 92.), (296., 20.), (20., 84.), (152., 40.), (292., 80.)];
            for (i, (x, y)) in sueltos.into_iter().enumerate() {
                let n = i as f32;
                let f = ida_y_vuelta(t, 0.6 + 0.16 * n, 1.4 + 0.16 * n, 5., 5.7);
                let (c, j) = ((i % 2) as f32, (i / 2) as f32);
                e.icono(entre(x, 58. + 128. * c + 30. * j, f), entre(y, 44., f), TONOS[i], 1.);
            }
        }
        Escena::Reglas => {
            let t = t % 6.;
            for i in 0..3 {
                e.parcela(20. + 98. * i as f32, 44., 84., 66., TONOS[i]);
            }
            for i in 0..6 {
                let n = i as f32;
                let f = paso(t, 0.3 + 0.6 * n, 1.1 + 0.6 * n);
                let (c, hueco) = (i * 2 % 3, (i / 3) as f32);
                let x = entre(152., 36. + 98. * c as f32 + 32. * hueco, f);
                let alfa = paso(t, 0.6 * n, 0.3 + 0.6 * n) * (1. - paso(t, 5.4, 5.9));
                e.icono(x, entre(8., 68., f * f), TONOS[c], alfa);
            }
        }
        Escena::CarpetaViva => {
            let t = t % 5.;
            e.caja(30., 34., 28., 14., 5., TONOS[3].mezcla(Color::NEGRO, 0.2), 1.);
            e.caja(30., 40., 64., 44., 6., TONOS[3], 1.);
            e.parcela(150., 14., 146., 92., acento);
            for i in 0..5 {
                e.icono(166. + 42. * (i % 3) as f32, 36. + 34. * (i / 3) as f32, TONOS[i % 3], 1.);
            }
            let f = ida_y_vuelta(t, 0.8, 1.5, 4.3, 4.8);
            e.icono(54., entre(4., 50., f), TONOS[4], f.min(1.));
            e.icono(250., 70., TONOS[4], paso(t, 1.4, 1.9) - paso(t, 4.3, 4.8));
            for i in 0..3 {
                let a = 0.5 + 0.5 * ((t * 5. - i as f32) as f64).sin() as f32;
                e.caja(110. + 11. * i as f32, 58., 5., 5., 2.5, BLANCO, 0.25 + 0.6 * a);
            }
        }
        Escena::Pestanas => {
            let t = t % 6.;
            let cual = (t / 2.) as usize;
            e.caja(60., 12., 200., 96., 8., OSCURO, 0.82);
            e.borde(60., 12., 200., 96., 8., 1., BLANCO, 0.14);
            let desde = paso(t % 2., 0., 0.3);
            let previa = (cual + 2) % 3;
            e.caja(entre(66. + 64. * previa as f32, 66. + 64. * cual as f32, desde), 17., 60., 18., 5., acento, 0.45);
            for i in 0..3 {
                e.caja(78. + 64. * i as f32, 24., 36., 4., 2., BLANCO, if i == cual { 1. } else { 0.45 });
            }
            for i in 0..4 + cual {
                e.icono(78. + 30. * i as f32, 58., TONOS[(i + 2 * cual) % 6], paso(t % 2., 0.03 * i as f32, 0.25 + 0.03 * i as f32));
            }
        }
        Escena::Buscar => {
            let t = t % 5.;
            e.parcela(50., 10., 220., 100., acento);
            let letras = ((t - 0.6) / 0.3).clamp(0., 4.).floor() * (1. - paso(t, 4.4, 4.6)).ceil();
            let filtro = ida_y_vuelta(t, 1.7, 2.1, 4.4, 4.8);
            e.caja(60., 26., 200., 18., 6., BLANCO, 0.14);
            e.arco(70., 34., 3.6, 1.6, 0., 1., BLANCO, 0.9);
            e.linea(&[(72.8, 36.8), (75.5, 39.5)], 1.8, BLANCO, 0.9);
            for i in 0..letras as usize {
                e.caja(82. + 9. * i as f32, 33., 6., 4., 2., BLANCO, 0.95);
            }
            if t % 0.8 < 0.45 {
                e.caja(82. + 9. * letras, 30., 1.6, 10., 0.8, acento, 1.);
            }
            for i in 0..6usize {
                let queda = i == 1 || i == 4;
                let x = 66. + 33. * i as f32;
                let x = if queda { entre(x, 66. + 33. * (i / 4) as f32, filtro) } else { x };
                e.icono(x, 62., TONOS[i], if queda { 1. } else { 1. - filtro });
            }
        }
        Escena::Varios => {
            let t = t % 5.;
            e.parcela(196., 16., 104., 88., acento);
            let marco = paso(t, 0.4, 1.4);
            let mueve = ida_y_vuelta(t, 2., 2.9, 4.5, 4.9);
            for i in 0..4 {
                let (c, f) = ((i % 2) as f32, (i / 2) as f32);
                let (x, y) = (entre(40. + 46. * c, 220. + 34. * c, mueve), entre(26. + 40. * f, 36. + 32. * f, mueve));
                let elegido = marco > 0.35 + 0.18 * i as f32 && t < 4.5;
                e.caja(x - 5., y - 4., 26., 30., 5., acento, if elegido { 0.45 } else { 0. });
                e.icono(x, y, TONOS[i], 1.);
            }
            if t > 0.4 && t < 1.8 {
                e.caja(24., 12., 96. * marco, 94. * marco, 3., acento, 0.2);
                e.borde(24., 12., 96. * marco, 94. * marco, 3., 1., acento, 0.9);
            }
            let (x, y) = (entre(24., 120., marco), entre(12., 106., marco));
            e.puntero(entre(x, 262., mueve), entre(y, 76., mueve));
        }
        Escena::Alinear => {
            let t = t % 5.;
            let f = ida_y_vuelta(t, 1., 1.8, 4.2, 4.8);
            let antes = [(22., 20., 78., 40.), (120., 8., 90., 50.), (226., 24., 70., 36.), (30., 70., 88., 38.), (128., 66., 74., 46.), (218., 74., 84., 34.)];
            for (i, a) in antes.into_iter().enumerate() {
                let (c, fila) = ((i % 3) as f32, (i / 3) as f32);
                e.parcela(entre(a.0, 25. + 92. * c, f), entre(a.1, 14. + 48. * fila, f), entre(a.2, 84., f), entre(a.3, 42., f), TONOS[i]);
            }
            let guia = ida_y_vuelta(t, 1.4, 1.8, 2.4, 3.);
            for y in [14., 62.] {
                e.linea(&[(12., y), (308., y)], 1., acento, guia);
            }
        }
        Escena::Aspecto => {
            let temas = [(OSCURO, TONOS[0], 8.), (Color(247, 240, 228), Color(200, 100, 56), 2.), (Color(32, 62, 50), TONOS[2], 16.), (Color(58, 34, 96), TONOS[1], 11.)];
            let n = (t / 1.6) as usize % 4;
            let f = paso(t % 1.6, 0., 0.45);
            let (a, b) = (temas[(n + 3) % 4], temas[n]);
            let (fondo, realce, radio) = (a.0.mezcla(b.0, f), a.1.mezcla(b.1, f), entre(a.2, b.2, f));
            let texto = fondo.contraste();
            e.caja(84., 14., 152., 78., radio, fondo, 0.94);
            e.borde(84., 14., 152., 78., radio, 1.6, realce, 0.9);
            e.caja(98., 25., 48., 5., 2.5, texto, 0.9);
            for i in 0..4 {
                let c = if i == 0 { realce } else { texto };
                e.caja(100. + 33. * i as f32, 46., 20., 20., 5., c, if i == 0 { 1. } else { 0.4 });
                e.caja(100. + 33. * i as f32, 71., 20., 3., 1.5, texto, 0.6);
            }
            for (i, c) in temas.into_iter().enumerate() {
                let r = if i == n { 5. } else { 3.5 };
                e.caja(130. + 20. * i as f32 - r, 106. - r, 2. * r, 2. * r, r, c.1, 1.);
            }
        }
        Escena::Escenas => {
            let t = t % 5.;
            let f = ida_y_vuelta(t, 1.8, 2.4, 4.4, 5.);
            let d = -320. * f;
            e.parcela(d + 30., 16., 80., 78., TONOS[0]);
            e.parcela(d + 122., 16., 80., 34., TONOS[0]);
            e.parcela(d + 122., 60., 168., 34., TONOS[0]);
            (0..3).for_each(|i| e.icono(d + 136. + 34. * i as f32, 68., TONOS[i], 1.));
            e.parcela(d + 350., 16., 168., 78., TONOS[1]);
            e.parcela(d + 530., 16., 80., 78., TONOS[1]);
            (0..4).for_each(|i| e.icono(d + 368. + 36. * i as f32, 46., TONOS[i + 2], 1.));
            for i in 0..2 {
                let puesta = if i == 0 { 1. - f } else { f };
                e.caja(144. + 18. * i as f32, 104., 12., 5., 2.5, BLANCO, 0.3 + 0.7 * puesta);
            }
        }
        Escena::Privado => {
            let t = t % 5.;
            let f = ida_y_vuelta(t, 1.4, 1.8, 4.1, 4.6);
            e.parcela(60., 14., 200., 92., acento);
            for i in 0..8 {
                let (x, y) = (76. + 46. * (i % 4) as f32, 34. + 34. * (i / 4) as f32);
                e.icono(x, y, TONOS[i % 6], 1. - f);
                e.caja(x - 6., y - 2., 30., 28., 6., Color(120, 130, 155), 0.55 * f);
            }
            e.caja(144., 54., 32., 26., 6., acento, f);
            e.arco(160., 54., 9., 4., 0.75, 0.5, acento, f);
            e.caja(158., 63., 4., 9., 2., acento.contraste(), f);
        }
        Escena::Fondos => {
            let sol = 40. + 8. * (t * 0.6).sin();
            e.caja(214., sol - 20., 40., 40., 20., Color(255, 214, 150), 0.95);
            for (n, (alto, c)) in [(66., Color(92, 84, 140)), (84., Color(58, 60, 108))].into_iter().enumerate() {
                let v = t * (6. + 9. * n as f32);
                for px in e.todo.x..e.todo.der() {
                    let x = (px as f32 - e.x) / e.k + v;
                    let y = alto + 11. * (x * 0.028).sin() + 5. * (x * 0.071).sin();
                    let y = (e.y + y * e.k).round() as i32;
                    e.tapar(Rect::new(px, y, 1, e.todo.aba() - y), c, 1.);
                }
            }
            for i in 0..26 {
                let n = i as f32;
                let y = (n * 37. + t * (14. + n % 5. * 5.)) % 126. - 3.;
                e.caja((n * 53. + 8. * (t + n).sin()).rem_euclid(320.), y, 3., 3., 1.5, BLANCO, 0.8);
            }
            (0..3).for_each(|i| e.icono(18., 10. + 34. * i as f32, TONOS[i], 1.));
        }
        Escena::Emergentes => {
            let t = t % 5.;
            let f = ida_y_vuelta(t, 0.5, 1., 4., 4.5);
            let y = entre(124., 52., f);
            e.caja(80., y, 160., 54., 10., OSCURO, 0.94);
            e.caja(88., y + 8., 38., 38., 7., TONOS[1], 1.);
            e.caja(100., y + 20., 14., 14., 7., TONOS[3], 1.);
            e.caja(136., y + 12., 66., 5., 2.5, BLANCO, 0.95);
            e.caja(136., y + 22., 44., 4., 2., BLANCO, 0.5);
            e.caja(136., y + 37., 92., 4., 2., BLANCO, 0.25);
            e.caja(136., y + 37., 92. * paso(t, 1., 4.), 4., 2., acento, 1.);
        }
        Escena::Widgets => {
            for x in [24., 120., 216.] {
                e.caja(x, 24., 82., 72., 9., OSCURO, 0.82);
                e.borde(x, 24., 82., 72., 9., 1., BLANCO, 0.14);
            }
            e.arco(65., 60., 25., 3., 0., 1., BLANCO, 0.22);
            e.arco(65., 60., 25., 3., 0., (t / 12.).fract(), acento, 1.);
            for (largo, giro) in [(13., t / 30.), (19., t / 6.)] {
                let a = giro * std::f32::consts::TAU;
                e.linea(&[(65., 60.), (65. + largo * a.sin(), 60. - largo * a.cos())], 2.2, BLANCO, 0.95);
            }
            e.caja(130., 34., 20., 20., 5., TONOS[1], 1.);
            e.caja(156., 38., 36., 4., 2., BLANCO, 0.95);
            e.caja(156., 47., 24., 4., 2., BLANCO, 0.5);
            for i in 0..9 {
                let n = i as f32;
                let h = 5. + 20. * (0.5 + 0.5 * (t * (4. + 0.7 * n) + n * 2.).sin());
                e.caja(130. + 7. * n, 88. - h, 4., h, 2., acento, 1.);
            }
            let hoy = (t * 0.8) as usize % 28;
            for i in 0..28 {
                let (c, f) = ((i % 7) as f32, (i / 7) as f32);
                let si = i == hoy;
                e.caja(225. + 9.4 * c, 46. + 11. * f, 7., 7., 2., if si { acento } else { BLANCO }, if si { 1. } else { 0.3 });
            }
            e.caja(225., 34., 30., 4., 2., BLANCO, 0.9);
        }
        Escena::Tareas => {
            let t = t % 6.;
            e.ventana(24., 10., 130., 70., Color(90, 104, 140), 0.7);
            e.franja(98., 121., Color(16, 18, 24), 0.97);
            for i in 0..4 {
                e.caja(12. + 6. * (i % 2) as f32, 104. + 6. * (i / 2) as f32, 5., 5., 0., acento, 1.);
            }
            for i in 0..5 {
                let x = 108. + 22. * i as f32;
                e.caja(x, 102., 13., 13., 3., TONOS[(i + 1) % 6], 0.95);
                if i % 2 == 0 {
                    e.caja(x - 2., 118., 17., 2., 0., acento, 1.);
                }
            }
            for i in 0..3 {
                e.caja(252. + 13. * i as f32, 106., 6., 6., 3., BLANCO, 0.75);
            }
            e.caja(292., 104., 20., 3., 1.5, BLANCO, 0.9);
            e.caja(294., 111., 16., 3., 1.5, BLANCO, 0.6);
            let f = ida_y_vuelta(t, 0.4, 0.9, 5.2, 5.7);
            let y = 32. + 10. * (1. - f);
            e.caja(192., y, 122., 64., 0., Color(24, 26, 32), 0.97 * f);
            e.caja(202., y + 9., 52., 4., 2., BLANCO, 0.85 * f);
            for i in 0..2 {
                let (n, y) = (i as f32, y + 26. + 20. * i as f32);
                let v = 0.5 + 0.3 * (t * (1.1 + 0.6 * n) + n).sin();
                e.caja(202., y, 6., 6., 3., TONOS[2 + i], f);
                e.caja(216., y + 2., 86., 2., 0., BLANCO, 0.3 * f);
                e.caja(216., y + 2., 86. * v, 2., 0., acento, f);
                e.caja(214. + 86. * v, y - 2., 4., 10., 2., acento, f);
            }
        }
        Escena::Barra => {
            e.franja(84., 121., OSCURO, 0.95);
            e.caja(10., 90., 24., 24., 5., TONOS[1], 1.);
            e.caja(41., 95., 44., 4., 2., BLANCO, 0.95);
            e.caja(41., 105., 30., 4., 2., BLANCO, 0.5);
            for i in 0..5 {
                let n = i as f32;
                let h = 4. + 14. * (0.5 + 0.5 * (t * (5. + n) + n * 2.).sin());
                e.caja(94. + 5. * n, 112. - h, 3., h, 1.5, acento, 1.);
            }
            for i in 0..5 {
                e.caja(142. + 22. * i as f32, 94., 16., 16., 4., TONOS[(i + 2) % 6], 0.95);
            }
            for (i, v) in [0.45 + 0.3 * (t * 1.3).sin(), 0.6 + 0.1 * (t * 0.7).sin()].into_iter().enumerate() {
                let y = 97. + 9. * i as f32;
                e.caja(264., y, 44., 4., 2., BLANCO, 0.22);
                e.caja(264., y, 44. * v, 4., 2., TONOS[2 + i], 1.);
            }
            e.ventana(90., 12., 140., 60., Color(90, 104, 140), 0.7);
        }
        Escena::Inicio => {
            let t = t % 5.;
            let f = ida_y_vuelta(t, 0.5, 1., 4.2, 4.7);
            e.franja(104., 121., OSCURO, 0.95);
            let y = entre(108., 8., f);
            e.caja(86., y, 148., 92., 10., Color(30, 34, 48), 0.96 * f);
            e.caja(96., y + 8., 128., 14., 6., BLANCO, 0.14 * f);
            e.arco(104., y + 14.5, 2.8, 1.4, 0., 1., BLANCO, 0.9 * f);
            for i in 0..10 {
                let (c, fila) = ((i % 5) as f32, (i / 5) as f32);
                e.caja(99. + 26. * c, y + 31. + 28. * fila, 18., 18., 5., TONOS[(i * 5 + 1) % 6], f * paso(t, 0.8 + 0.04 * i as f32, 1.1 + 0.04 * i as f32));
            }
            for i in 0..4 {
                e.caja(153. + 7. * (i % 2) as f32, 106. + 6. * (i / 2) as f32, 5.5, 4.8, 1., acento, 1.);
            }
        }
        Escena::Dock => {
            let raton = 160. + 92. * (t * 0.9).sin();
            let lado = |i: usize| 22. + 16. * (-((60. + 33. * i as f32 - raton) / 34.).powi(2)).exp();
            let total: f32 = (0..7).map(|i| lado(i) + 7.).sum::<f32>() - 7.;
            e.caja(160. - total / 2. - 9., 76., total + 18., 36., 11., OSCURO, 0.85);
            let mut x = 160. - total / 2.;
            for i in 0..7 {
                let d = lado(i);
                e.caja(x, 105. - d, d, d, d * 0.24, TONOS[i % 6], 1.);
                if i % 3 == 0 {
                    e.caja(x + d / 2. - 1.5, 107.5, 3., 3., 1.5, BLANCO, 0.9);
                }
                x += d + 7.;
            }
            e.puntero(raton, 88.);
        }
        Escena::Cursores => {
            for (i, c) in [BLANCO, acento, TONOS[1]].into_iter().enumerate() {
                let n = i as f32;
                let (x, y) = (52. + 70. * n, 40. + 4. * (t * 2. + n * 1.4).sin());
                e.flecha(x, y, 1., c);
            }
            e.arco(268., 58., 16., 5., 0., 1., BLANCO, 0.25);
            e.arco(268., 58., 16., 5., t * 0.9 % 1., 0.3, acento, 1.);
        }
        Escena::Efectos => {
            let f = ida_y_vuelta(t % 6., 0.8, 1.4, 5., 5.6);
            e.ventana(30., 12., 130., 78., Color(90, 104, 140), 1.);
            e.franja(-1., 121., Color::NEGRO, 0.5 * f);
            let mueve = ida_y_vuelta(t % 6., 2.4, 2.9, 3.9, 4.4);
            let x = 130. + 36. * ida_y_vuelta(t % 6., 2.6, 3.3, 3.5, 4.2);
            e.ventana(x, 28., 136., 78., Color(70, 84, 120), 1. - 0.45 * mueve);
            let c = Color::de_hsv(t * 60. % 360., 0.65, 1.);
            e.borde(x - 2., 26., 140., 82., 9., 3., c, f);
        }
        Escena::Animaciones => {
            let t = t % 4.;
            let (entra, sale) = (paso(t, 0.3, 0.8), paso(t, 2.6, 3.2));
            let k = entre(1., 0.12, sale);
            let (w, h) = (140. * k, 80. * k);
            let y = entre(10. + 26. * (1. - entra), 98., sale);
            if entra > 0. && sale < 1. {
                if k > 0.5 {
                    e.ventana(160. - w / 2., y, w, h, acento, entra * (1. - sale * 0.6));
                } else {
                    e.caja(160. - w / 2., y, w, h, 7. * k, Color(236, 239, 246), 1. - sale * 0.6);
                }
            }
            e.caja(96., 98., 128., 22., 8., OSCURO, 0.9);
            for i in 0..5 {
                e.caja(105. + 24. * i as f32, 102., 14., 14., 4., if i == 2 { acento } else { BLANCO }, if i == 2 { 1. } else { 0.35 });
            }
        }
        Escena::Marco => {
            let n = (t / 1.5) as usize % 4;
            let f = paso(t % 1.5, 0., 0.4);
            let c = TONOS[(n + 3) % 4].mezcla(TONOS[n], f);
            let radio = [0., 6., 12., 6.];
            let radio = entre(radio[(n + 3) % 4], radio[n], f);
            e.caja(76., 14., 168., 92., radio, Color(236, 239, 246), 1.);
            e.caja(76., 14., 168., 24., radio, c, 1.);
            e.caja(76., 26., 168., 12., 0., c, 1.);
            e.caja(86., 23., 52., 5., 2.5, c.contraste(), 0.9);
            (0..3).for_each(|i| e.caja(226. - 13. * i as f32, 22., 7., 7., 3.5, c.contraste(), 0.8));
            (0..3).for_each(|i| e.caja(88., 52. + 14. * i as f32, 120. - 24. * i as f32, 6., 3., Color(150, 160, 180), 0.8));
        }
        Escena::Iconos => {
            let f = ida_y_vuelta(t % 5., 1.2, 1.9, 4., 4.7);
            for i in 0..5 {
                let x = 30. + 55. * i as f32;
                let radio = [3., 20., 10., 0., 14.][i];
                let lado = [38., 34., 40., 32., 36.][i];
                let d = (40. - lado) / 2. * (1. - f);
                e.caja(x + d, 34. + d, 40. - 2. * d, 40. - 2. * d, entre(radio, 20., f), TONOS[i].mezcla(acento.mezcla(Color::NEGRO, 0.25), f), 1.);
                e.caja(x + 13., 47., 14., 14., entre(2., 4., f), BLANCO, 0.9);
                e.caja(x + 5., 82., 30., 4., 2., BLANCO, 0.6);
            }
        }
        Escena::Sonidos => {
            e.caja(112., 48., 16., 24., 3., BLANCO, 1.);
            e.figura(&[(126., 48.), (146., 34.), (146., 86.), (126., 72.)], BLANCO);
            for i in 0..3 {
                let f = (t * 0.7 + i as f32 / 3.) % 1.;
                e.arco(144., 60., 14. + 52. * f, 4., 0.13, 0.24, TONOS[i], 1. - f);
            }
        }
        Escena::Paquetes => {
            let t = t % 5.;
            for i in 0..4 {
                let n = i as f32;
                let f = paso(t, 0.4 + 0.3 * n, 1.2 + 0.3 * n);
                let (x, y) = (entre(26. + 40. * n, 226., f), entre(24. + 40. * (i % 2) as f32, 52., f) - 34. * (f * std::f32::consts::PI).sin());
                e.caja(x, y, 20. - 6. * f, 20. - 6. * f, 5., TONOS[i], 1. - paso(f, 0.8, 1.) + paso(t, 4.4, 4.9) * f);
            }
            let bote = 3. * ida_y_vuelta(t, 2.1, 2.3, 2.3, 2.6);
            e.caja(204., 50. - bote, 60., 48. + bote, 6., TONOS[3].mezcla(Color(120, 80, 40), 0.35), 1.);
            e.caja(198., 44. - bote, 72., 14., 5., TONOS[3], 1.);
            e.caja(229., 44. - bote, 10., 54. + bote, 1., BLANCO, 0.7);
        }
        Escena::Copias => {
            let t = t % 5.;
            let n = (t / 1.25) as usize % 4;
            for i in 0..4 {
                let d = i as f32;
                e.parcela(56. + 14. * d, 12. + 9. * d, 104., 62., TONOS[i]);
            }
            let f = paso(t % 1.25, 0.1, 0.6);
            e.parcela(entre(56. + 14. * n as f32, 196., f), entre(12. + 9. * n as f32, 26., f), 104., 62., TONOS[n]);
            (0..3).for_each(|i| e.icono(entre(56. + 14. * n as f32, 196., f) + 12. + 30. * i as f32, 50., TONOS[(n + i) % 6], f));
        }
        Escena::Modo => {
            let f = ida_y_vuelta(t % 5., 1.2, 1.7, 3.9, 4.4);
            let (fondo, texto) = (OSCURO.mezcla(Color(246, 247, 250), f), Color(234, 236, 243).mezcla(Color(28, 31, 40), f));
            e.caja(64., 14., 192., 92., 9., fondo, 1.);
            for i in 0..4 {
                e.caja(76., 28. + 17. * i as f32, 38., 5., 2.5, texto, if i == 0 { 0.9 } else { 0.4 });
            }
            for i in 0..2 {
                e.caja(132., 30. + 18. * i as f32, 78. - 22. * i as f32, 5., 2.5, texto, 0.7);
            }
            e.caja(132., 72., 40., 20., 10., acento, 1.);
            e.caja(134. + 20. * f, 74., 16., 16., 8., BLANCO, 1.);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TODAS: [Escena; 26] = [
        Escena::Parcelas, Escena::Reglas, Escena::CarpetaViva, Escena::Pestanas, Escena::Buscar, Escena::Varios, Escena::Alinear, Escena::Aspecto,
        Escena::Escenas, Escena::Privado, Escena::Fondos, Escena::Emergentes, Escena::Widgets, Escena::Tareas, Escena::Barra, Escena::Inicio, Escena::Dock, Escena::Cursores,
        Escena::Efectos, Escena::Animaciones, Escena::Marco, Escena::Iconos, Escena::Sonidos, Escena::Paquetes, Escena::Copias, Escena::Modo,
    ];

    fn pintar(v: Escena, t: f32) -> Vec<u32> {
        let mut px = vec![0; 400 * 200];
        let mut l = Lienzo::nuevo(400, 200, &mut px);
        dibujar(&mut l, Rect::new(20, 20, 340, 128), 10., TONOS[0], v, t);
        px
    }

    #[test]
    fn todas_se_mueven_y_no_se_salen() {
        for v in TODAS {
            let cuadros: Vec<_> = (0..60).map(|i| pintar(v, i as f32 * 0.15)).collect();
            assert!(cuadros.windows(2).any(|w| w[0] != w[1]), "{v:?} está quieta");
            for px in &cuadros {
                let fuera = px.iter().enumerate().any(|(i, p)| *p != 0 && !Rect::new(20, 20, 340, 128).contiene((i % 400) as i32, (i / 400) as i32));
                assert!(!fuera, "{v:?} se sale");
            }
        }
    }

    #[test]
    fn aguanta_cualquier_momento_y_tamano() {
        for v in TODAS {
            for t in [0., 4.999, 3600.7, 1e6] {
                let mut px = vec![0; 100];
                let mut l = Lienzo::nuevo(10, 10, &mut px);
                dibujar(&mut l, Rect::new(0, 0, 10, 4), 10., TONOS[0], v, t);
            }
        }
    }
}
