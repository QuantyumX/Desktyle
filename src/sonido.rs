//! From sound to animation: spectrum bands, waveform and smoothing.

pub const MUESTRAS: usize = 2048;
pub const BANDAS: usize = 48;
pub const PUNTOS: usize = 128;
const GRAVES: usize = 12;
const MUDO: f32 = -100.;

#[derive(Clone, Debug)]
pub struct Cuadro {
    pub bandas: [[f32; BANDAS]; 3],
    pub picos: [f32; BANDAS],
    pub onda: [f32; PUNTOS],
    pub nivel: f32,
    pub golpe: f32,
    pub fase: f32,
}

const CAIDAS: [(f32, f32); 3] = [(9., 0.8), (45., 2.8), (90., 6.5)];

const MARGEN: f32 = 38.;

impl Default for Cuadro {
    fn default() -> Self {
        Cuadro { bandas: [[0.; BANDAS]; 3], picos: [0.; BANDAS], onda: [0.; PUNTOS], nivel: 0., golpe: 0., fase: 0. }
    }
}

pub struct Analizador {
    cola: Vec<f32>,
    hz: f32,
    ventana: Vec<f32>,
    techo: f32,
    media: [f32; BANDAS],
    graves: [f32; GRAVES],
    salto: f32,
    t: f32,
    volumen: Volumen,
}

/// Volume-only mode. Compares with the recent high and low, since modern music barely changes in level.
#[derive(Clone, Copy)]
struct Volumen {
    cima: f32,
    suelo: f32,
    altura: f32,
    media: f32,
    mayor: f32,
    desde: f32,
    golpe: f32,
    presente: f32,
    giro: f32,
    semilla: u32,
    energia: [f32; BANDAS],
}

impl Default for Volumen {
    fn default() -> Self {
        Volumen { cima: 0., suelo: 0., altura: 0., media: 0., mayor: 0., desde: 1., golpe: 0., presente: 0., giro: 0., semilla: 1, energia: [0.; BANDAS] }
    }
}

fn azar(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_add(0x7F4A_7C15).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 15)).wrapping_mul(0xC2B2_AE35);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

fn huella(semilla: u32, i: usize, fuerza: f32) -> f32 {
    let (x, f) = (i as f32, i as f32 / (BANDAS - 1) as f32);
    let campana = |centro: f32, ancho: f32| (-((x - centro) / ancho).powi(2)).exp();
    let bombo = campana(1.5 + 3. * azar(semilla, 100), 3.2) * fuerza;
    let notas = (0..5).map(|k| campana(7. + 32. * azar(semilla, k), 1.3) * (0.7 + 0.3 * azar(semilla, 10 + k))).fold(0., f32::max) * (0.55 + 0.45 * fuerza);
    let platillo = ((f - 0.6) / 0.25).clamp(0., 1.) * azar(semilla, 200 + i as u32).powi(2) * (0.6 + 0.4 * fuerza);
    bombo.max(notas).max(platillo)
}

impl Analizador {
    pub fn nuevo(hz: f32) -> Self {
        let ventana = (0..MUESTRAS).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / MUESTRAS as f32).cos()).collect();
        Analizador { cola: vec![0.; MUESTRAS], hz, ventana, techo: MUDO, media: [MUDO; BANDAS], graves: [MUDO; GRAVES], salto: 0., t: 0., volumen: Volumen::default() }
    }

    pub fn anadir(&mut self, v: impl IntoIterator<Item = f32>) {
        self.cola.extend(v.into_iter().map(|x| if x.is_finite() { x.clamp(-1., 1.) } else { 0. }));
        let sobra = self.cola.len().saturating_sub(MUESTRAS);
        self.cola.drain(..sobra);
    }

    pub fn mudo(&self) -> bool {
        self.cola.iter().all(|v| v.abs() < 1e-5)
    }

    pub fn avanzar(&mut self, c: &mut Cuadro, dt: f32) {
        let db = self.decibelios();
        let tramo = MUESTRAS / 2;
        let ini = (1..MUESTRAS - tramo).find(|i| self.cola[i - 1] <= 0. && self.cola[*i] > 0.).unwrap_or(0);
        let paso = tramo / PUNTOS;
        let onda = std::array::from_fn(|i| self.cola[ini + i * paso..][..paso].iter().sum::<f32>() / paso as f32);
        self.aplicar(c, db, onda, dt);
    }

    pub fn anotar(&mut self, pico: f32, dt: f32) {
        let p = if pico.is_finite() { pico.clamp(0., 1.) } else { 0. };
        let dt = dt.clamp(0., 0.25);
        let hacia = |de: f32, a: f32, v: f32| de + (a - de) * (1. - (-dt * v).exp());
        let v = &mut self.volumen;
        v.cima = hacia(v.cima, p, if p > v.cima { 40. } else { 0.5 });
        v.suelo = hacia(v.suelo, p, if p < v.suelo { 25. } else { 0.5 });
        let margen = (v.cima - v.suelo).max(0.12 * v.cima).max(1e-4);
        v.altura = ((p - v.suelo) / margen).clamp(0., 1.);
        v.presente = if p > 1e-4 { (p / (0.12 * v.cima).max(1e-4)).min(1.) } else { 0. };

        let salto = (v.altura - v.media).max(0.) * v.presente;
        v.media = hacia(v.media, v.altura, 14.);
        v.mayor = salto.max(v.mayor * (-dt * 0.6).exp()).max(0.15);
        let fuerza = salto / v.mayor;
        v.desde += dt;
        if fuerza > 0.14 && v.desde > 0.085 {
            v.desde = 0.;
            v.semilla = v.semilla.wrapping_add(1);
        }
        for (i, e) in v.energia.iter_mut().enumerate() {
            *e *= (-dt * (4.5 + 6. * i as f32 / BANDAS as f32)).exp();
            if v.desde < 0.05 && fuerza > 0.14 {
                *e = e.max(huella(v.semilla, i, fuerza));
            }
            if *e < 0.004 {
                *e = 0.;
            }
        }
        v.golpe = (v.golpe * (-dt * 9.).exp()).max(if fuerza > 0.55 { fuerza } else { 0. });
        v.giro = (v.giro + dt * (1.5 + 5. * v.altura + 9. * v.golpe)) % 1000.;
    }

    pub fn avanzar_con_pico(&mut self, c: &mut Cuadro, dt: f32) {
        let v = self.volumen;
        let metas = std::array::from_fn(|i| {
            let f = i as f32 / BANDAS as f32;
            let (a, b) = (azar(7, i as u32), azar(8, i as u32));
            let vaiven = 0.5 + 0.3 * (v.giro * (1.3 + 2.4 * a) + 40. * b).sin() + 0.2 * (v.giro * (2.9 + 2.6 * b) - 40. * a).sin();
            let fondo = (1. - 0.35 * f) * (0.72 + 0.28 * v.altura) * (1.12 * vaiven).powf(2.2);
            let alto = 1. - (1. - fondo * v.presente) * (1. - v.energia[i]);
            (1.15 * alto.powf(1.4)).clamp(0., 1.)
        });
        let t = self.t;
        let cuerpo = v.presente * (0.1 + 0.3 * v.altura);
        let vueltas = 6. + (8. * azar(v.semilla, 50)).floor();
        let onda = std::array::from_fn(|i| {
            let f = i as f32 / PUNTOS as f32 * std::f32::consts::TAU;
            cuerpo * ((f * 3. + t * 8.).sin() + 0.5 * (f * 5. - t * 13. + v.giro).sin()) + 0.45 * v.golpe * (f * vueltas - t * 21.).sin() + 0.18 * v.golpe * (f * 19. + t * 30.).sin()
        });
        self.mover(c, metas, v.golpe * v.presente, onda, dt);
    }

    fn aplicar(&mut self, c: &mut Cuadro, db: [f32; BANDAS], onda: [f32; PUNTOS], dt: f32) {
        let dt = dt.clamp(0., 0.25);
        let mayor = db.iter().copied().fold(MUDO, f32::max);
        let sigue = |de: f32, a: f32, v: f32| de + (a - de) * (1. - (-dt * v).exp());
        self.techo = if mayor > self.techo { sigue(self.techo, mayor, 12.) } else { self.techo - 2.5 * dt }.max(-48.);

        let mut metas = [0.; BANDAS];
        for (i, meta) in metas.iter_mut().enumerate() {
            let alto = ((db[i] - self.techo + MARGEN) / MARGEN).clamp(0., 1.);
            let cambio = ((db[i] - self.media[i]) / 9.).clamp(-1., 1.);
            *meta = (alto.powf(1.2) * (0.62 + 0.62 * cambio)).clamp(0., 1.);
            self.media[i] = sigue(self.media[i].max(self.techo - MARGEN), db[i].max(self.techo - MARGEN), 1.6);
        }
        let mut salto = 0.;
        for (g, d) in self.graves.iter_mut().zip(db) {
            let (antes, d) = (g.max(self.techo - MARGEN), d.max(self.techo - MARGEN));
            salto += (d - antes).max(0.) / GRAVES as f32;
            *g = sigue(antes, d, 6.);
        }
        self.salto = salto.max(self.salto * (-dt * 0.5).exp()).max(2.5);
        let golpe = salto / self.salto;
        let golpe = if golpe > 0.45 { golpe } else { 0. };
        let ganancia = 0.35 / 10f32.powf(self.techo / 20.).max(0.02);
        self.mover(c, metas, golpe, onda.map(|v| (v * ganancia).clamp(-1.5, 1.5)), dt);
    }

    fn mover(&mut self, c: &mut Cuadro, metas: [f32; BANDAS], golpe: f32, onda: [f32; PUNTOS], dt: f32) {
        let dt = dt.clamp(0., 0.25);
        self.t = (self.t + dt) % 1000.;
        let sigue = |de: f32, a: f32, v: f32| de + (a - de) * (1. - (-dt * v).exp());
        for (bandas, (sube, cae)) in c.bandas.iter_mut().zip(CAIDAS) {
            for (v, n) in bandas.iter_mut().zip(metas) {
                *v = if n > *v { sigue(*v, n, sube) } else { (*v - dt * cae).max(n) };
            }
        }
        for (p, v) in c.picos.iter_mut().zip(c.bandas[1]) {
            *p = (*p - dt * 0.55).max(v);
        }

        c.golpe = (c.golpe * (-dt * 7.).exp()).max(golpe);
        if c.golpe < 0.01 {
            c.golpe = 0.;
        }

        let media = c.bandas[1].iter().sum::<f32>() / BANDAS as f32;
        c.nivel = sigue(c.nivel, media, 10.);
        if c.nivel < 0.002 {
            let quieto = c.picos.iter().chain(c.bandas.iter().flatten()).all(|v| *v == 0.);
            c.nivel = if quieto { 0. } else { 0.002 };
        }
        c.fase = (c.fase + dt * (0.5 + 6. * c.nivel + 9. * c.golpe)) % 1000.;

        for (p, v) in c.onda.iter_mut().zip(onda) {
            *p += (v - *p) * 0.7;
        }
    }

    fn decibelios(&self) -> [f32; BANDAS] {
        let mut re: Vec<f32> = self.cola.iter().zip(&self.ventana).map(|(a, b)| a * b).collect();
        let mut im = vec![0.; MUESTRAS];
        fft(&mut re, &mut im);
        let (f0, f1) = (45f32, 14000f32.min(self.hz * 0.45));
        let limite = |i: usize| f0 * (f1 / f0).powf(i as f32 / BANDAS as f32) * MUESTRAS as f32 / self.hz;
        std::array::from_fn(|i| {
            let (a, b) = (limite(i), limite(i + 1));
            let modulo = |k: usize| re[k].hypot(im[k]);
            let k0 = (a.round() as usize).max(1);
            let k1 = (b.round() as usize).clamp(k0 + 1, MUESTRAS / 2);
            let mayor = if b - a < 1.5 {
                let x = ((a + b) / 2.).max(1.);
                let (k, f) = (x as usize, x.fract());
                modulo(k) * (1. - f) + modulo(k + 1) * f
            } else {
                (k0..k1).map(modulo).fold(0., f32::max)
            };
            let pico = mayor * 4. / MUESTRAS as f32;
            (20. * pico.max(1e-7).log10() + i as f32 / BANDAS as f32 * 20.).max(MUDO)
        })
    }
}

pub fn muestra(t: f32) -> Cuadro {
    let golpe = (-(t * 2.).fract() * 5.).exp();
    let bandas: [f32; BANDAS] = std::array::from_fn(|i| {
        let f = i as f32 / BANDAS as f32;
        let nota = (-((t * 4. + i as f32 * 0.37).fract()) * 2.6).exp();
        let vaiven = 0.5 + 0.5 * (t * 2.3 + f * 9.).sin() * (t * 1.1 - f * 5.).cos();
        ((1. - f) * (1. - f) * 0.75 * golpe + 0.55 * nota * vaiven + 0.12).min(1.)
    });
    let onda = std::array::from_fn(|i| {
        let f = i as f32 / PUNTOS as f32 * std::f32::consts::TAU;
        (0.25 + 0.55 * golpe) * (0.6 * (f * 3. + t * 4.).sin() + 0.3 * (f * 8. - t * 7.).sin() + 0.15 * (f * 17. + t * 3.).sin())
    });
    Cuadro { bandas: [bandas; 3], picos: bandas.map(|v| (v + 0.1).min(1.)), onda, nivel: 0.35, golpe, fase: t * 2.2 }
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut largo = 2;
    while largo <= n {
        let (s, c) = (-std::f32::consts::TAU / largo as f32).sin_cos();
        for ini in (0..n).step_by(largo) {
            let (mut wr, mut wi) = (1f32, 0f32);
            for k in ini..ini + largo / 2 {
                let q = k + largo / 2;
                let (tr, ti) = (re[q] * wr - im[q] * wi, re[q] * wi + im[q] * wr);
                (re[q], im[q]) = (re[k] - tr, im[k] - ti);
                re[k] += tr;
                im[k] += ti;
                (wr, wi) = (wr * c - wi * s, wr * s + wi * c);
            }
        }
        largo *= 2;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tono(f: f32, amp: f32) -> Analizador {
        let mut a = Analizador::nuevo(48000.);
        a.anadir((0..5000).map(|i| amp * (std::f32::consts::TAU * f * i as f32 / 48000.).sin()));
        a
    }

    fn compas(volumen: f32) -> Vec<Cuadro> {
        let (mut a, mut c) = (Analizador::nuevo(48000.), Cuadro::default());
        (0..150)
            .map(|k| {
                a.anadir((k * 1600..(k + 1) * 1600).map(|i| {
                    let t = i as f32 / 48000.;
                    let s = |f: f32| (std::f32::consts::TAU * f * t).sin();
                    let acorde = [220., 330., 440., 880., 1760., 3520.].iter().map(|f| s(*f)).sum::<f32>() * 0.08;
                    volumen * (0.5 * (-(t * 2.).fract() * 9.).exp() * s(60.) + acorde)
                }));
                a.avanzar(&mut c, 1. / 30.);
                c.clone()
            })
            .collect()
    }

    fn recorrido(v: impl Iterator<Item = f32> + Clone) -> f32 {
        v.clone().fold(0., f32::max) - v.fold(1., f32::min)
    }

    #[test]
    fn cada_tono_en_su_sitio() {
        let mayor = |a: Analizador| a.decibelios().iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1)).unwrap().0;
        let (g, m, a) = (mayor(tono(90., 0.1)), mayor(tono(1000., 0.1)), mayor(tono(9000., 0.02)));
        assert!(g < m && m < a, "{g} {m} {a}");
        assert!((22..=28).contains(&m), "{m}");
    }

    #[test]
    fn se_mueve_con_la_musica_a_cualquier_volumen() {
        for volumen in [1., 0.3, 0.02] {
            let v = &compas(volumen)[60..];
            let graves = recorrido(v.iter().map(|c| c.bandas[1][2]));
            assert!(graves > 0.5, "graves {graves} con volumen {volumen}");
            assert!(recorrido(v.iter().map(|c| c.golpe)) > 0.6, "golpe con volumen {volumen}");
            let llenas = v.iter().filter(|c| c.bandas[1].iter().filter(|b| **b > 0.97).count() > BANDAS / 3).count();
            assert!(llenas == 0, "{llenas}");
            assert!(v.iter().all(|c| c.onda.iter().any(|o| o.abs() > 0.05)));
        }
    }

    #[test]
    fn el_ritmo_no_es_continuo() {
        let v = &compas(0.5)[60..];
        let subidas = v.windows(2).filter(|w| w[0].golpe < 0.5 && w[1].golpe >= 0.5).count();
        assert!((5..=7).contains(&subidas), "{subidas}");
    }

    #[test]
    fn tambien_solo_con_el_volumen() {
        for volumen in [0.8, 0.05] {
            let (mut a, mut c) = (Analizador::nuevo(48000.), Cuadro::default());
            let mut v = vec![];
            for k in 0..240 {
                let t = k as f32 / 60.;
                a.anotar(volumen * (0.3 + 0.7 * (-(t * 2.).fract() * 9.).exp()), 1. / 60.);
                if k % 2 == 1 {
                    a.avanzar_con_pico(&mut c, 1. / 30.);
                    v.push(c.clone());
                }
            }
            let v = &v[60..];
            for (nombre, de) in [("graves", 2..8), ("medios", 20..26), ("agudos", 38..44)] {
                let mayor = de.map(|i| recorrido(v.iter().map(|c| c.bandas[1][i]))).fold(0., f32::max);
                assert!(mayor > 0.35, "{nombre} {mayor} con volumen {volumen}");
            }
            let golpes = v.windows(2).filter(|w| w[0].golpe < 0.4 && w[1].golpe >= 0.4).count();
            assert!((3..=6).contains(&golpes), "{golpes}");
            (0..200).for_each(|_| {
                a.anotar(0., 1. / 30.);
                a.avanzar_con_pico(&mut c, 1. / 30.)
            });
            assert!(c.nivel == 0.);
        }
    }

    #[test]
    fn oye_los_golpes_de_una_cancion_comprimida() {
        let (mut a, mut c) = (Analizador::nuevo(48000.), Cuadro::default());
        let mut g = 1f32;
        let mut v = vec![];
        for k in 0..300 {
            let trozo: Vec<f32> = (k * 1600..(k + 1) * 1600)
                .map(|i| {
                    let t = i as f32 / 48000.;
                    let s = |f: f32| (std::f32::consts::TAU * f * t).sin();
                    let acorde = (1..6).map(|j| s(220. * j as f32) / j as f32).sum::<f32>();
                    let x = 1.7 * (-(t * 2.).fract() * 7.).exp() * s(55.) + 0.5 * acorde + 0.5 * s(110.);
                    g = if x.abs() * g > 0.95 { 0.95 / x.abs() } else { g + (1. - g) * 0.00025 };
                    x * g
                })
                .collect();
            a.anadir(trozo);
            a.avanzar(&mut c, 1. / 30.);
            v.push(c.golpe);
        }
        let golpes = v[150..].windows(2).filter(|w| w[0] < 0.4 && w[1] >= 0.4).count();
        assert!((9..=11).contains(&golpes), "{golpes}");
    }

    #[test]
    fn viva_aunque_el_volumen_apenas_cambie() {
        let (mut a, mut c) = (Analizador::nuevo(48000.), Cuadro::default());
        let mut v = vec![];
        for k in 0..600 {
            let t = k as f32 / 60.;
            a.anotar(0.7 + 0.25 * (-(t * 2.).fract() * 6.).exp(), 1. / 60.);
            if k % 2 == 1 {
                a.avanzar_con_pico(&mut c, 1. / 30.);
                v.push(c.clone());
            }
        }
        let v = &v[150..];
        let golpes = v.windows(2).filter(|w| w[0].golpe < 0.5 && w[1].golpe >= 0.5).count();
        assert!((9..=11).contains(&golpes), "{golpes}");
        let media = |c: &Cuadro| c.bandas[2].iter().sum::<f32>() / BANDAS as f32;
        let en = |de: std::ops::Range<usize>| v.iter().enumerate().filter(|(i, _)| de.contains(&(i % 15))).map(|(_, c)| media(c)).sum::<f32>();
        assert!(en(1..5) > 1.3 * en(10..14), "{} {}", en(1..5), en(10..14));
        let desvio = v.iter().map(|c| (c.bandas[2].iter().map(|b| (b - media(c)).powi(2)).sum::<f32>() / BANDAS as f32).sqrt()).sum::<f32>() / v.len() as f32;
        assert!(desvio > 0.18, "{desvio}");
    }

    #[test]
    fn el_silencio_apaga_la_animacion() {
        let mut c = Cuadro::default();
        let mut a = tono(440., 0.8);
        (0..20).for_each(|_| a.avanzar(&mut c, 0.033));
        assert!(c.nivel > 0.005 && c.bandas.iter().flatten().all(|v| (0. ..=1.).contains(v)));
        assert!(!a.mudo());
        a.anadir(vec![0.; MUESTRAS]);
        assert!(a.mudo());
        (0..120).for_each(|_| a.avanzar(&mut c, 0.033));
        assert!(c.nivel == 0. && c.golpe == 0. && c.bandas.iter().flatten().all(|v| *v == 0.) && c.onda.iter().all(|v| v.abs() < 1e-3));
    }

    #[test]
    fn muestras_corruptas() {
        let mut a = Analizador::nuevo(44100.);
        a.anadir([f32::NAN, f32::INFINITY, 1e9, -1e9]);
        let mut c = Cuadro::default();
        a.avanzar(&mut c, f32::MAX);
        a.anotar(f32::NAN, 0.03);
        a.avanzar_con_pico(&mut c, 0.03);
        assert!(c.bandas.iter().flatten().chain(&c.onda).all(|v| v.is_finite()));
    }
}
