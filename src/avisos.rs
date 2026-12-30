//! Notification queue and the rules that don't depend on Windows.

pub const TOPE: usize = 3;

#[derive(Clone, PartialEq, Debug)]
pub enum Dibujo {
    Signo(char),
    De(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Aviso {
    pub clave: String,
    pub dibujo: Dibujo,
    pub de: String,
    pub titulo: String,
    pub texto: String,
    pub nivel: Option<f32>,
    pub abre: String,
    pub id: Option<u32>,
}

impl Aviso {
    pub fn del_equipo(clave: &str, signo: char, titulo: String, texto: String, abre: &str) -> Aviso {
        Aviso { clave: clave.into(), dibujo: Dibujo::Signo(signo), de: String::new(), titulo, texto, nivel: None, abre: abre.into(), id: None }
    }
}

#[derive(Default)]
pub struct Cola {
    v: Vec<(Aviso, u64)>,
}

impl Cola {
    pub fn vista(&self) -> impl Iterator<Item = &Aviso> {
        self.v.iter().map(|x| &x.0)
    }

    pub fn vacia(&self) -> bool {
        self.v.is_empty()
    }

    pub fn meter(&mut self, a: Aviso, hasta: u64) {
        if let Some(x) = self.v.iter_mut().find(|x| x.0.clave == a.clave) {
            *x = (a, hasta);
            return;
        }
        self.v.push((a, hasta));
        if self.v.len() > TOPE {
            self.v.remove(0);
        }
    }

    pub fn sacar(&mut self, i: usize) -> Option<Aviso> {
        (i < self.v.len()).then(|| self.v.remove(i).0)
    }

    pub fn alargar(&mut self, hasta: u64) {
        self.v.iter_mut().for_each(|x| x.1 = x.1.max(hasta));
    }

    pub fn caducar(&mut self, ahora: u64) -> bool {
        let n = self.v.len();
        self.v.retain(|x| x.1 > ahora);
        n != self.v.len()
    }
}

/// Some programs hand Windows the same notice twice, less than a second apart.
#[derive(Default)]
pub struct Repetidos {
    v: Vec<(u64, String, String, String)>,
}

impl Repetidos {
    pub fn es(&mut self, ms: u64, app: &str, a: &Aviso) -> bool {
        const JUNTOS: u64 = 1500;
        self.v.retain(|x| x.0.abs_diff(ms) <= JUNTOS);
        let ya = self.v.iter().any(|x| (&*x.1, &x.2, &x.3) == (app, &a.titulo, &a.texto));
        if !ya {
            self.v.push((ms, app.into(), a.titulo.clone(), a.texto.clone()));
        }
        ya
    }
}

/// The latest notices for the report: when, from which program and whether the text repeats, never the text.
#[derive(Default)]
pub struct Registro {
    v: Vec<(u64, String, u64, &'static str)>,
}

impl Registro {
    /// `ms` is the time of day in milliseconds, UTC.
    pub fn anotar(&mut self, ms: u64, app: &str, texto: &str, que: &'static str) {
        use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
        self.v.push((ms, app.into(), BuildHasherDefault::<DefaultHasher>::default().hash_one(texto), que));
        if self.v.len() > 16 {
            self.v.remove(0);
        }
    }

    pub fn informe(&self) -> String {
        let cual = |h: u64| self.v.iter().position(|x| x.2 == h).map_or(0, |i| i + 1);
        self.v.iter().map(|(ms, app, h, que)| format!("\r\n  {:02}:{:02}:{:06.3} {app}, texto {}, {que}", ms / 3_600_000, ms / 60_000 % 60, (ms % 60_000) as f32 / 1000., cual(*h))).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Energia {
    Enchufado,
    Desenchufado,
    Baja,
}

pub fn energia(antes: (i32, bool), ahora: (i32, bool)) -> Option<Energia> {
    match (antes.1, ahora.1) {
        (false, true) => Some(Energia::Enchufado),
        (true, false) => Some(Energia::Desenchufado),
        (false, false) if [20, 10, 5].iter().any(|n| antes.0 > *n && ahora.0 <= *n) => Some(Energia::Baja),
        _ => None,
    }
}

/// Title of the Windows notification window in each language.
const VENTANAS: [&str; 10] = [
    "Nueva notificación",
    "New notification",
    "Nova notificação",
    "Nouvelle notification",
    "Neue Benachrichtigung",
    "Nuova notifica",
    "Notificació nova",
    "Nieuwe melding",
    "Nowe powiadomienie",
    "Yeni bildirim",
];

pub fn es_la_de_windows(titulo: &str) -> bool {
    VENTANAS.iter().any(|v| v.eq_ignore_ascii_case(titulo.trim()))
}

pub fn partes(lineas: Vec<String>) -> Option<(String, String)> {
    let mut v = lineas.into_iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty());
    let titulo = v.next()?;
    Some((titulo, v.collect::<Vec<_>>().join("\n")))
}

pub fn unidades(mascara: u32) -> Vec<char> {
    (0..26).filter(|i| mascara >> i & 1 == 1).map(|i| (b'A' + i) as char).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn a(clave: &str, titulo: &str) -> Aviso {
        Aviso::del_equipo(clave, 'x', titulo.into(), String::new(), "")
    }

    #[test]
    fn la_cola() {
        let mut c = Cola::default();
        let ve = |c: &Cola| c.vista().map(|a| a.titulo.clone()).collect::<Vec<_>>().join(" ");
        c.meter(a("1", "uno"), 100);
        c.meter(a("2", "dos"), 200);
        c.meter(a("1", "otra"), 300);
        assert_eq!(ve(&c), "otra dos");
        c.meter(a("3", "tres"), 400);
        c.meter(a("4", "cuatro"), 400);
        assert_eq!(ve(&c), "dos tres cuatro");
        assert!(!c.caducar(199) && c.caducar(200));
        c.alargar(900);
        assert!(!c.caducar(800));
        assert_eq!(c.sacar(0).unwrap().titulo, "tres");
        assert!(c.sacar(7).is_none() && c.caducar(900) && c.vacia());
    }

    #[test]
    fn el_mismo_aviso_dos_veces_seguidas() {
        let mut r = Repetidos::default();
        let hola = a("1", "hola");
        assert!(!r.es(10_000, "Discord", &hola) && r.es(10_935, "Discord", &hola));
        assert!(!r.es(10_940, "Otro", &hola) && !r.es(10_950, "Discord", &a("2", "adiós")));
        assert!(!r.es(12_000, "Discord", &hola));
    }

    #[test]
    fn el_registro_no_guarda_textos() {
        let mut r = Registro::default();
        r.anotar(3_661_500, "Discord", "hola", "nuestra");
        r.anotar(3_662_000, "Movil", "hola", "de Windows");
        assert_eq!(r.informe(), "\r\n  01:01:01.500 Discord, texto 1, nuestra\r\n  01:01:02.000 Movil, texto 1, de Windows");
        (0..40).for_each(|i| r.anotar(i, "x", &i.to_string(), "callada"));
        assert_eq!(r.informe().lines().count(), 17);
    }

    #[test]
    fn la_bateria() {
        assert_eq!(energia((50, false), (50, true)), Some(Energia::Enchufado));
        assert_eq!(energia((50, true), (50, false)), Some(Energia::Desenchufado));
        assert_eq!(energia((21, false), (20, false)), Some(Energia::Baja));
        assert_eq!(energia((20, false), (19, false)), None);
        assert_eq!(energia((12, false), (9, false)), Some(Energia::Baja));
        assert_eq!(energia((21, true), (20, true)), None);
    }

    #[test]
    fn lo_que_dice_windows() {
        assert!(es_la_de_windows("Nueva notificación") && es_la_de_windows("New Notification"));
        assert!(!es_la_de_windows("Centro de notificaciones") && !es_la_de_windows(""));
        let v = |x: &[&str]| partes(x.iter().map(|s| s.to_string()).collect());
        assert_eq!(v(&["Ana", " ", "hola", "adiós"]), Some(("Ana".into(), "hola\nadiós".into())));
        assert_eq!(v(&["", " "]), None);
        assert_eq!(unidades(0b10100), ['C', 'E']);
    }
}
