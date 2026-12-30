//! Taskbar layout, and the messages programs send for their tray icons.

use crate::color::Color;
use crate::geometria::Rect;
use crate::modelo::Letras;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cosa {
    Inicio,
    Buscar,
    Vista,
    Programa(usize),
    Flecha,
    Aviso(usize),
    Red,
    Bluetooth,
    Sonido,
    Bateria,
    Idioma,
    Reloj,
    Centro,
    Escritorio,
}

pub struct Pide {
    pub ancho: i32,
    pub alto: i32,
    pub escala: f32,
    pub programas: usize,
    pub nombres: Vec<bool>,
    pub buscar: bool,
    pub vista: bool,
    pub idioma: bool,
    pub avisos: usize,
    pub flecha: bool,
    pub bluetooth: bool,
    pub bateria: bool,
    pub centro: bool,
    pub escritorio: bool,
    pub reloj: i32,
    pub centrados: bool,
    pub inicio_aparte: bool,
    /// Width of each button.
    pub boton: i32,
}

pub fn colocar(p: &Pide) -> Vec<(Cosa, Rect)> {
    let s = |v: i32| (v as f32 * p.escala).round() as i32;
    let mut v = vec![];
    let mut der = p.ancho;
    let mut a_la_derecha = |c: Cosa, w: i32| {
        der -= w;
        v.push((c, Rect::new(der, 0, w, p.alto)));
    };
    if p.escritorio {
        a_la_derecha(Cosa::Escritorio, s(6));
    }
    if p.centro {
        a_la_derecha(Cosa::Centro, s(44));
    }
    a_la_derecha(Cosa::Reloj, p.reloj);
    if p.idioma {
        a_la_derecha(Cosa::Idioma, s(38));
    }
    a_la_derecha(Cosa::Sonido, s(26));
    a_la_derecha(Cosa::Red, s(26));
    if p.bluetooth {
        a_la_derecha(Cosa::Bluetooth, s(26));
    }
    if p.bateria {
        a_la_derecha(Cosa::Bateria, s(26));
    }
    for i in (0..p.avisos).rev() {
        a_la_derecha(Cosa::Aviso(i), s(26));
    }
    if p.flecha {
        a_la_derecha(Cosa::Flecha, s(26));
    }
    let (boton, minimo) = (s(p.boton), s(30));
    let cabeza = [(true, Cosa::Inicio), (p.buscar, Cosa::Buscar), (p.vista, Cosa::Vista)].into_iter().filter(|c| c.0).map(|c| c.1);
    let largo = cabeza.clone().count() as i32 * boton;
    let fijo = !p.centrados || p.inicio_aparte;
    let izq = if fijo { largo } else { 0 };
    let con_cabeza = largo - izq;
    let sitio = (der - s(8) - largo).max(0);
    let anchos = repartir(p.programas, &p.nombres, sitio, boton, minimo, s(160));
    let total = con_cabeza + anchos.iter().sum::<i32>();
    let mut x = if p.centrados { ((p.ancho - total) / 2).min(der - s(8) - total).max(izq) } else { izq };
    let mut de = if fijo { 0 } else { x };
    for c in cabeza {
        v.push((c, Rect::new(de, 0, boton, p.alto)));
        de += boton;
    }
    x += con_cabeza;
    for (i, w) in anchos.into_iter().enumerate() {
        v.push((Cosa::Programa(i), Rect::new(x, 0, w, p.alto)));
        x += w;
    }
    v
}

/// Text color over the bar, and if it needs a shadow. See-through, what is behind is unknown.
pub fn letras(como: Letras, fondo: Color, transparente: bool) -> (Color, bool) {
    let oscuras = match como {
        Letras::Auto => !transparente && fondo.luz() > 0.55,
        Letras::Claras => false,
        Letras::Oscuras => true,
    };
    if oscuras { (Color(20, 20, 20), false) } else { (Color::BLANCO, transparente) }
}

fn repartir(cuantos: usize, nombres: &[bool], sitio: i32, boton: i32, minimo: i32, con_nombre: i32) -> Vec<i32> {
    let lleva = |i: usize| nombres.get(i) == Some(&true);
    let largos = (0..cuantos).filter(|i| lleva(*i)).count() as i32;
    let queda = sitio - (cuantos as i32 - largos) * boton;
    if largos > 0 && queda / largos >= boton {
        let w = con_nombre.min(queda / largos);
        return (0..cuantos).map(|i| if lleva(i) { w } else { boton }).collect();
    }
    let w = if cuantos == 0 { boton } else { boton.min(sitio / cuantos as i32).max(minimo) };
    vec![w; cuantos.min((sitio / w) as usize)]
}

pub fn clave(ruta: &str, id: &str) -> String {
    format!("{ruta}|{id}")
}

pub fn ordenados(claves: &[String], orden: &[String]) -> Vec<usize> {
    let ruta = |c: &str| c.split('|').next().unwrap_or_default().to_string();
    let rutas: Vec<String> = orden.iter().map(|c| ruta(c)).collect();
    let puesto = |c: &String| {
        orden.iter().position(|o| o == c).or_else(|| rutas.iter().position(|r| *r == ruta(c))).unwrap_or(usize::MAX)
    };
    let mut v: Vec<usize> = (0..claves.len()).collect();
    v.sort_by_cached_key(|i| puesto(&claves[*i]));
    v
}

pub fn llevar(claves: &[String], sitios: &[Rect], a: usize, x: i32) -> Option<Vec<usize>> {
    let n = sitios.len().min(claves.len());
    if a >= n {
        return None;
    }
    let b = sitios[..n].iter().position(|r| x < r.der()).unwrap_or(n - 1);
    let grupo = |i: usize| {
        let desde = (0..i).rev().take_while(|j| claves[*j] == claves[i]).last().unwrap_or(i);
        let hasta = (i..n).take_while(|j| claves[*j] == claves[i]).last().unwrap_or(i);
        (desde, hasta)
    };
    let ((a1, a2), (b1, b2)) = (grupo(a), grupo(b));
    if a1 == b1 {
        return None;
    }
    let ancho = sitios[a2].der() - sitios[a1].x;
    if if b > a { x < sitios[b2].der() - ancho } else { x >= sitios[b1].x + ancho } {
        return None;
    }
    let mut v: Vec<usize> = (0..claves.len()).collect();
    let suyos: Vec<usize> = v.drain(a1..=a2).collect();
    let donde = if b > a { b2 + 1 - suyos.len() } else { b1 };
    v.splice(donde..donde, suyos);
    Some(v)
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Aviso {
    pub orden: u32,
    pub ventana: u32,
    pub id: u32,
    pub mensaje: Option<u32>,
    pub icono: Option<u32>,
    pub texto: Option<String>,
    pub oculto: Option<bool>,
    pub version: u32,
    pub guid: Option<[u8; 16]>,
}

pub const PONER: u32 = 0;
pub const CAMBIAR: u32 = 1;
pub const QUITAR: u32 = 2;
pub const VERSION: u32 = 4;

const FIRMA: u32 = 0x3475_3423;

fn u32_en(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn texto_en(b: &[u8], i: usize, letras: usize) -> Option<String> {
    let v: Vec<u16> = b.get(i..i + 2 * letras)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&v))
}

/// Handles are 32-bit even on 64-bit Windows. Older programs send shorter messages.
pub fn leer_aviso(b: &[u8]) -> Option<Aviso> {
    if u32_en(b, 0)? != FIRMA {
        return None;
    }
    let (orden, d) = (u32_en(b, 4)?, b.get(8..)?);
    let (tamano, que) = (u32_en(d, 0)? as usize, u32_en(d, 12)?);
    let hay = |bit: u32| que & bit != 0;
    let largo = if tamano >= 936 { 128 } else { 64 };
    let estado = u32_en(d, 280).zip(u32_en(d, 284)).filter(|_| hay(8) && tamano >= 936 && d.len() >= 288);
    Some(Aviso {
        orden,
        ventana: u32_en(d, 4)?,
        id: u32_en(d, 8)?,
        mensaje: if hay(1) { u32_en(d, 16) } else { None },
        icono: if hay(2) { u32_en(d, 20) } else { None },
        texto: if hay(4) { texto_en(d, 24, largo) } else { None },
        oculto: estado.filter(|(_, mascara)| mascara & 1 != 0).map(|(e, _)| e & 1 != 0),
        version: if tamano >= 936 { u32_en(d, 800).unwrap_or(0) } else { 0 },
        guid: if hay(0x20) { d.get(936..952).and_then(|g| g.try_into().ok()) } else { None },
    })
}

pub fn encajar(z: Rect, w: i32, h: i32) -> Rect {
    if w <= 0 || h <= 0 {
        return z;
    }
    let f = (z.w as f32 / w as f32).min(z.h as f32 / h as f32).min(1.);
    let (w, h) = (((w as f32 * f) as i32).max(1), ((h as f32 * f) as i32).max(1));
    Rect::new(z.x + (z.w - w) / 2, z.y + (z.h - h) / 2, w, h)
}

pub fn ancho_de_cada(cuantas: i32, hay: i32, quiero: i32, minimo: i32) -> Option<i32> {
    (cuantas > 0).then(|| quiero.min(hay / cuantas)).filter(|w| *w >= minimo)
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Boton {
    pub luz: f32,
    pub activo: f32,
    pub hundido: f32,
    pub linea: f32,
    pub entra: f32,
    pub x: f32,
}

impl Boton {
    pub fn paso(&mut self, meta: &Boton, dt: f32) -> bool {
        let mut sigue = false;
        let mut ir = |v: &mut f32, a: f32, sube: f32, baja: f32, cerca: f32| {
            *v += (a - *v) * (1. - (-dt / if a > *v { sube } else { baja }).exp());
            if (a - *v).abs() <= cerca {
                *v = a;
            }
            sigue |= *v != a;
        };
        ir(&mut self.luz, meta.luz, 0.035, 0.09, 0.02);
        ir(&mut self.activo, meta.activo, 0.05, 0.09, 0.02);
        ir(&mut self.hundido, meta.hundido, 0.025, 0.06, 0.02);
        ir(&mut self.linea, meta.linea, 0.05, 0.05, 0.02);
        ir(&mut self.entra, meta.entra, 0.08, 0.08, 0.02);
        ir(&mut self.x, meta.x, 0.06, 0.06, 0.5);
        sigue
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Red {
    #[default]
    Nada,
    Cable,
    Wifi,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Conexion {
    pub por: Red,
    pub sin_internet: bool,
}

impl Conexion {
    pub fn nombre(self) -> &'static str {
        match (self.por, self.sin_internet) {
            (Red::Nada, _) => "Sin conexión",
            (Red::Cable, false) => "Conectado por cable",
            (Red::Wifi, false) => "Conectado por Wi-Fi",
            (Red::Cable, true) => "Conectado por cable, sin internet",
            (Red::Wifi, true) => "Conectado por Wi-Fi, sin internet",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Adaptador {
    pub indice: u32,
    pub wifi: bool,
    pub fisico: bool,
}

pub fn conexion(todos: &[Adaptador], mejor: Option<u32>, nivel: i32) -> Conexion {
    let mut fisicos = todos.iter().filter(|a| a.fisico);
    let suyo = fisicos.clone().find(|a| Some(a.indice) == mejor).or_else(|| fisicos.clone().find(|a| a.wifi)).or_else(|| fisicos.next());
    let por = match suyo {
        Some(a) if a.wifi => Red::Wifi,
        Some(_) => Red::Cable,
        None if nivel == 3 => Red::Cable,
        None => Red::Nada,
    };
    Conexion { por, sin_internet: por != Red::Nada && matches!(nivel, 1 | 2 | 4) }
}

/// Programs answer the request once, and Explorer's bar can get in front right then. Our own icon tells if the answers arrive here.
pub struct Repaso {
    edad: Duration,
    toca: Duration,
    espera: Duration,
    tapada: bool,
}

const PRISA: Duration = Duration::from_millis(250);
const CALMA: Duration = Duration::from_secs(1);
const TOPE: Duration = Duration::from_secs(600);

impl Repaso {
    pub const fn nuevo() -> Repaso {
        Repaso { edad: Duration::ZERO, toca: Duration::from_secs(2), espera: Duration::from_secs(2), tapada: false }
    }

    pub fn cada(&self) -> Duration {
        if self.edad < Duration::from_secs(60) { PRISA } else { CALMA }
    }

    /// True when the icons have to be requested again. Each time it waits longer.
    pub fn pasa(&mut self, tapada: bool, llega_el_mio: bool) -> bool {
        self.edad += self.cada();
        self.tapada |= tapada;
        if self.edad < self.toca || llega_el_mio && !self.tapada {
            return false;
        }
        self.espera = (self.espera * 2).min(TOPE);
        self.toca = self.edad + self.espera;
        self.tapada = false;
        true
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pide() -> Pide {
        Pide { ancho: 1920, alto: 60, escala: 1.25, programas: 10, nombres: vec![], buscar: false, vista: false, idioma: false, avisos: 2, flecha: true, bluetooth: true, bateria: true, centro: true, escritorio: true, reloj: 100, centrados: true, inicio_aparte: true, boton: 48 }
    }

    fn sin_pisarse(v: &[(Cosa, Rect)]) {
        let mut r: Vec<Rect> = v.iter().map(|x| x.1).collect();
        r.sort_by_key(|r| r.x);
        assert!(r.windows(2).all(|w| w[0].der() <= w[1].x), "{v:?}");
    }

    #[test]
    fn centrados_con_inicio_en_la_esquina() {
        let v = colocar(&pide());
        sin_pisarse(&v);
        let de = |c| v.iter().find(|x| x.0 == c).unwrap().1;
        assert_eq!(de(Cosa::Inicio), Rect::new(0, 0, 60, 60));
        assert_eq!(de(Cosa::Programa(0)).x, 960 - 300);
        assert_eq!(de(Cosa::Escritorio).der(), 1920);
        assert!(de(Cosa::Aviso(0)).x < de(Cosa::Aviso(1)).x);
    }

    #[test]
    fn inicio_con_los_programas_o_todo_a_la_izquierda() {
        let v = colocar(&Pide { inicio_aparte: false, ..pide() });
        sin_pisarse(&v);
        let de = |v: &[(Cosa, Rect)], c| v.iter().find(|x| x.0 == c).unwrap().1.x;
        assert_eq!(de(&v, Cosa::Inicio) + 60, de(&v, Cosa::Programa(0)));
        let v = colocar(&Pide { centrados: false, ..pide() });
        assert_eq!(de(&v, Cosa::Programa(0)), 60);
    }

    #[test]
    fn con_muchos_se_estrechan_y_luego_sobran() {
        for n in [25, 30, 80] {
            for aparte in [true, false] {
                sin_pisarse(&colocar(&Pide { programas: n, inicio_aparte: aparte, ..pide() }));
            }
        }
        assert!(colocar(&Pide { programas: 80, ..pide() }).len() < 80);
        sin_pisarse(&colocar(&Pide { ancho: 500, ..pide() }));
    }

    #[test]
    fn buscar_vista_e_idioma() {
        for aparte in [true, false] {
            let v = colocar(&Pide { buscar: true, vista: true, idioma: true, inicio_aparte: aparte, ..pide() });
            sin_pisarse(&v);
            let de = |c| v.iter().find(|x| x.0 == c).unwrap().1;
            assert_eq!([de(Cosa::Buscar).x - de(Cosa::Inicio).x, de(Cosa::Vista).x - de(Cosa::Buscar).x], [60, 60]);
            assert_eq!(de(Cosa::Idioma).der(), de(Cosa::Reloj).x);
        }
    }

    #[test]
    fn con_titulo_son_mas_anchos_mientras_quepan() {
        assert_eq!(repartir(3, &[false, true, true], 1000, 48, 30, 160), [48, 160, 160]);
        assert_eq!(repartir(3, &[false, true, true], 248, 48, 30, 160), [48, 100, 100]);
        assert_eq!(repartir(3, &[false, true, true], 105, 48, 30, 160), [35, 35, 35]);
        assert_eq!(repartir(0, &[], 100, 48, 30, 160), [0; 0]);
        sin_pisarse(&colocar(&Pide { nombres: vec![true; 10], ..pide() }));
    }

    #[test]
    fn mas_juntos_o_mas_separados() {
        let v = colocar(&Pide { boton: 64, ..pide() });
        sin_pisarse(&v);
        assert_eq!(v.iter().find(|x| x.0 == Cosa::Programa(0)).unwrap().1.w, 80);
        sin_pisarse(&colocar(&Pide { boton: 36, programas: 60, ..pide() }));
    }

    #[test]
    fn las_letras_se_leen() {
        let (claro, oscuro) = (Color(238, 238, 238), Color(16, 16, 16));
        assert_eq!(letras(Letras::Auto, claro, false).0, Color(20, 20, 20));
        assert_eq!(letras(Letras::Auto, oscuro, false), (Color::BLANCO, false));
        assert_eq!(letras(Letras::Auto, claro, true), (Color::BLANCO, true));
        assert_eq!(letras(Letras::Oscuras, oscuro, true), (Color(20, 20, 20), false));
    }

    #[test]
    fn lee_los_avisos() {
        let mut d = vec![0u8; 956];
        let mut pon = |i: usize, v: u32| d[i..i + 4].copy_from_slice(&v.to_le_bytes());
        pon(0, 956);
        pon(4, 0x1234);
        pon(8, 7);
        pon(12, 1 | 2 | 4 | 8);
        pon(16, 0x8001);
        pon(20, 99);
        pon(280, 1);
        pon(284, 1);
        for (i, c) in "Hola".encode_utf16().enumerate() {
            d[24 + 2 * i..26 + 2 * i].copy_from_slice(&c.to_le_bytes());
        }
        let mut b = FIRMA.to_le_bytes().to_vec();
        b.extend(PONER.to_le_bytes());
        b.extend(&d);
        let a = leer_aviso(&b).unwrap();
        assert_eq!((a.ventana, a.id, a.mensaje, a.icono, a.texto.as_deref(), a.oculto), (0x1234, 7, Some(0x8001), Some(99), Some("Hola"), Some(true)));
        assert_eq!(a.guid, None);
        assert_eq!(leer_aviso(&b[..20]), None);
        assert_eq!(leer_aviso(&[0; 1000]), None);
        assert!(leer_aviso(&b[..40]).is_some_and(|a| a.texto.is_none()));
    }

    #[test]
    fn conservan_la_forma() {
        let z = Rect::new(10, 20, 200, 125);
        assert_eq!(encajar(z, 1920, 1080), Rect::new(10, 26, 200, 112));
        assert_eq!(encajar(z, 100, 50), Rect::new(60, 57, 100, 50));
        assert_eq!(encajar(z, 0, 0), z);
    }

    #[test]
    fn caben_o_no_salen() {
        assert_eq!(ancho_de_cada(1, 1904, 270, 137), Some(270));
        assert_eq!(ancho_de_cada(10, 1904, 270, 137), Some(190));
        assert_eq!(ancho_de_cada(20, 1904, 270, 137), None);
        assert_eq!(ancho_de_cada(0, 1904, 270, 137), None);
    }

    #[test]
    fn la_red_no_se_inventa_un_cable() {
        let a = |indice, wifi, fisico| Adaptador { indice, wifi, fisico };
        let c = |por, sin_internet| Conexion { por, sin_internet };
        let (wifi, cable, vpn) = (a(1, true, true), a(2, false, true), a(3, false, false));
        assert_eq!(conexion(&[vpn], Some(3), 1), c(Red::Nada, false));
        assert_eq!(conexion(&[vpn], Some(3), 0), c(Red::Nada, false));
        assert_eq!(conexion(&[], None, 1), c(Red::Nada, false));
        assert_eq!(conexion(&[vpn, wifi], Some(3), 3), c(Red::Wifi, false));
        assert_eq!(conexion(&[wifi], Some(1), 2), c(Red::Wifi, true));
        assert_eq!(conexion(&[wifi, cable], Some(2), 3), c(Red::Cable, false));
        assert_eq!(conexion(&[vpn], Some(3), 3), c(Red::Cable, false));
    }

    #[test]
    fn los_botones_llegan_y_se_paran() {
        let meta = Boton { luz: 1., linea: 0.8, entra: 1., x: 300., ..Default::default() };
        let mut b = Boton { x: 100., activo: 1., ..Default::default() };
        let mut pasos = 0;
        while b.paso(&meta, 0.016) {
            assert!((100. ..=300.).contains(&b.x) && (0. ..=1.).contains(&b.luz));
            pasos += 1;
            assert!(pasos < 60, "no se para");
        }
        assert_eq!(b, meta);
        let mut b = Boton::default();
        assert!(!b.paso(&meta, f32::INFINITY));
        assert_eq!(b, meta);
    }

    fn v(c: &[&str]) -> Vec<String> {
        c.iter().map(|c| c.to_string()).collect()
    }

    #[test]
    fn el_orden_guardado() {
        let c = v(&["fijo|", "otro|", "word|a", "bloc|b"]);
        assert_eq!(ordenados(&c, &[]), [0, 1, 2, 3], "sin mover nada, como estaban");
        assert_eq!(ordenados(&c, &v(&["word|a", "cerrado|", "fijo|"])), [2, 0, 1, 3], "los nuevos, al final");
        assert_eq!(ordenados(&c, &v(&["bloc|distinto", "otro|"])), [3, 1, 0, 2], "recién anclado");
    }

    #[test]
    fn se_lleva_cualquiera() {
        let c = v(&["a", "b", "c"]);
        let s = [Rect::new(100, 0, 48, 40), Rect::new(148, 0, 48, 40), Rect::new(196, 0, 48, 40)];
        assert_eq!(llevar(&c, &s, 0, 120), None);
        assert_eq!(llevar(&c, &s, 0, 150), Some(vec![1, 0, 2]));
        assert_eq!(llevar(&c, &s, 0, 900), Some(vec![1, 2, 0]), "más allá del último");
        assert_eq!(llevar(&c, &s, 2, 3), Some(vec![2, 0, 1]), "antes del primero");
        assert_eq!(llevar(&c, &s, 7, 3), None);
    }

    #[test]
    fn con_titulos_no_baila() {
        let c = v(&["a", "b", "b", "c"]);
        let s = [Rect::new(0, 0, 48, 40), Rect::new(48, 0, 160, 40), Rect::new(208, 0, 160, 40), Rect::new(368, 0, 48, 40)];
        assert_eq!(llevar(&c, &s, 0, 60), None, "caería fuera del ratón");
        assert_eq!(llevar(&c, &s, 0, 330), Some(vec![1, 2, 0, 3]), "salta el grupo entero");
        assert_eq!(llevar(&c, &s, 1, 250), None, "entre las suyas no cambia");
        assert_eq!(llevar(&c, &s, 2, 20), Some(vec![1, 2, 0, 3]), "va con las suyas");
    }

    fn cuando(segundos: u64, tapada: impl Fn(Duration) -> bool, mio: impl Fn(Duration) -> bool) -> Vec<u64> {
        let (mut r, mut v) = (Repaso::nuevo(), vec![]);
        while r.edad < Duration::from_secs(segundos) {
            let e = r.edad;
            if r.pasa(tapada(e), mio(e)) {
                v.push(r.edad.as_secs());
            }
        }
        v
    }

    #[test]
    fn pide_los_iconos_hasta_que_llegan() {
        assert!(cuando(3600, |_| false, |_| true).is_empty());
        assert_eq!(cuando(60, |_| false, |_| false), [2, 6, 14, 30]);
        assert_eq!(cuando(3600, |_| false, |e| e.as_secs() >= 3), [2]);
        assert_eq!(cuando(3600, |e| e.as_secs() == 40, |_| true), [40, 44]);
        assert!(cuando(86_400, |_| true, |_| true).len() < 160);
    }
}
