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
