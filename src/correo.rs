//! Minimal IMAP client. Opens the mailbox read-only and never downloads message bodies.

use crate::fechas::{dias_desde_1970, Ahora, MESES};
use std::io::{Read, Write};

const TOPE: usize = 4 << 20;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Mensaje {
    pub de: String,
    pub asunto: String,
    pub fecha: i64,
    pub visto: bool,
    pub hilo: u64,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Buzon {
    pub sin_leer: usize,
    pub mensajes: Vec<Mensaje>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fallo {
    Red,
    Clave,
    Respuesta,
}

impl From<std::io::Error> for Fallo {
    fn from(_: std::io::Error) -> Self {
        Fallo::Red
    }
}

pub fn servidor(cuenta: &str) -> Option<&'static str> {
    match cuenta.rsplit_once('@')?.1.to_lowercase().as_str() {
        "gmail.com" | "googlemail.com" => Some("imap.gmail.com"),
        "icloud.com" | "me.com" | "mac.com" => Some("imap.mail.me.com"),
        d if d.starts_with("yahoo.") => Some("imap.mail.yahoo.com"),
        _ => None,
    }
}

pub fn de_microsoft(cuenta: &str) -> bool {
    let d = cuenta.rsplit_once('@').map(|x| x.1.to_lowercase()).unwrap_or_default();
    ["hotmail.", "outlook.", "live.", "msn."].iter().any(|p| d.starts_with(p))
}

pub fn pagina(cuenta: &str, hilo: u64) -> Option<String> {
    let segura = |c: char| c.is_ascii_alphanumeric() || "@._-".contains(c);
    match servidor(cuenta)? {
        "imap.gmail.com" => {
            let quien: String = cuenta.chars().map(|c| if segura(c) { c.to_string() } else { format!("%{:02X}", c as u32 & 255) }).collect();
            let que = if hilo > 0 { format!("all/{hilo:x}") } else { "inbox".into() };
            Some(format!("https://mail.google.com/mail/?authuser={quien}#{que}"))
        }
        "imap.mail.me.com" => Some("https://www.icloud.com/mail".into()),
        _ => Some("https://mail.yahoo.com".into()),
    }
}

#[derive(Default, Debug)]
struct Linea {
    texto: String,
    datos: Vec<Vec<u8>>,
}

pub struct Cliente<T> {
    t: T,
    tengo: Vec<u8>,
    n: u32,
}

impl<T: Read + Write> Cliente<T> {
    pub fn nuevo(t: T) -> Result<Self, Fallo> {
        let mut c = Cliente { t, tengo: Vec::new(), n: 0 };
        if c.linea()?.texto.starts_with("* OK") { Ok(c) } else { Err(Fallo::Respuesta) }
    }

    fn mas(&mut self) -> Result<(), Fallo> {
        let mut b = [0u8; 8192];
        let n = self.t.read(&mut b)?;
        if n == 0 || self.tengo.len() > TOPE {
            return Err(Fallo::Red);
        }
        self.tengo.extend_from_slice(&b[..n]);
        Ok(())
    }

    fn linea(&mut self) -> Result<Linea, Fallo> {
        let mut l = Linea::default();
        loop {
            let fin = loop {
                match self.tengo.windows(2).position(|p| p == b"\r\n") {
                    Some(i) => break i,
                    None => self.mas()?,
                }
            };
            let trozo = String::from_utf8_lossy(&self.tengo[..fin]).into_owned();
            self.tengo.drain(..fin + 2);
            let n = trozo.strip_suffix('}').and_then(|t| t.rsplit_once('{')?.1.parse::<usize>().ok());
            l.texto += &trozo;
            let Some(n) = n else { return Ok(l) };
            if n > TOPE {
                return Err(Fallo::Respuesta);
            }
            while self.tengo.len() < n {
                self.mas()?;
            }
            l.datos.push(self.tengo.drain(..n).collect());
        }
    }

    fn orden(&mut self, o: &str) -> Result<Option<Vec<Linea>>, Fallo> {
        self.n += 1;
        let marca = format!("p{} ", self.n);
        self.t.write_all(format!("{marca}{o}\r\n").as_bytes())?;
        self.t.flush()?;
        let mut v = Vec::new();
        loop {
            let l = self.linea()?;
            if let Some(r) = l.texto.strip_prefix(&marca) {
                return Ok(r.starts_with("OK").then_some(v));
            }
            if l.texto.starts_with("* BYE") && !o.starts_with("LOGOUT") {
                return Err(Fallo::Red);
            }
            if v.len() > 20000 {
                return Err(Fallo::Respuesta);
            }
            v.push(l);
        }
    }

    fn buscar(&mut self, que: &str) -> Result<Option<Vec<u32>>, Fallo> {
        let r = self.orden(&format!("UID SEARCH {que}"))?;
        Ok(r.map(|v| {
            let mut ids: Vec<u32> = v.iter().filter_map(|l| l.texto.strip_prefix("* SEARCH")).flat_map(|t| t.split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<_>>()).collect();
            ids.sort_unstable();
            ids
        }))
    }

    pub fn leer(&mut self, cuenta: &str, clave: &str, principal: bool, n: usize) -> Result<Buzon, Fallo> {
        if cuenta.chars().chain(clave.chars()).any(|c| c.is_control()) {
            return Err(Fallo::Clave);
        }
        let entre = |t: &str| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""));
        if self.orden(&format!("LOGIN {} {}", entre(cuenta), entre(clave)))?.is_none() {
            return Err(Fallo::Clave);
        }
        let puede = self.orden("CAPABILITY")?.unwrap_or_default();
        let gmail = puede.iter().any(|l| l.texto.contains("X-GM-EXT-1"));
        self.orden("EXAMINE INBOX")?.ok_or(Fallo::Respuesta)?;
        let solo = |t: &str| format!("X-GM-RAW \"category:primary{t}\"");
        let principal = principal && gmail;
        let todos = self.buscar(&if principal { solo(" newer_than:60d") } else { "ALL".into() })?.ok_or(Fallo::Respuesta)?;
        let nuevos = self.buscar(&if principal { solo(" is:unread") } else { "UNSEEN".into() })?.ok_or(Fallo::Respuesta)?;
        let mut b = Buzon { sin_leer: nuevos.len(), mensajes: vec![] };
        let ids: Vec<String> = todos.iter().rev().take(n).map(|i| i.to_string()).collect();
        if !ids.is_empty() {
            let hilo = if gmail { "X-GM-THRID " } else { "" };
            let r = self.orden(&format!("UID FETCH {} (UID {hilo}FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM SUBJECT)])", ids.join(",")))?.ok_or(Fallo::Respuesta)?;
            let mut v: Vec<(u32, Mensaje)> = r.iter().filter_map(mensaje).collect();
            v.sort_by_key(|(uid, _)| std::cmp::Reverse(*uid));
            b.mensajes = v.into_iter().map(|x| x.1).collect();
        }
        let _ = self.orden("LOGOUT");
        Ok(b)
    }
}

fn mensaje(l: &Linea) -> Option<(u32, Mensaje)> {
    let t = &l.texto;
    if !t.starts_with("* ") || !t.contains(" FETCH (") {
        return None;
    }
    let tras = |k: &str| t.split_once(k).map(|x| x.1);
    let numero = |k: &str| tras(k).and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u64>().ok());
    let uid = numero(" UID ").or_else(|| numero("(UID "))? as u32;
    let marcas = tras("FLAGS (").and_then(|r| r.split(')').next()).unwrap_or_default();
    let cabeceras = String::from_utf8_lossy(l.datos.first()?).into_owned();
    Some((
        uid,
        Mensaje {
            de: remitente(&cabecera(&cabeceras, "from")),
            asunto: descifrar(&cabecera(&cabeceras, "subject")),
            fecha: tras("INTERNALDATE \"").and_then(|r| fecha(r.split('"').next()?)).unwrap_or(0),
            visto: marcas.to_lowercase().contains("\\seen"),
            hilo: numero("X-GM-THRID ").unwrap_or(0),
        },
    ))
}

fn cabecera(t: &str, nombre: &str) -> String {
    let mut v = String::new();
    let mut dentro = false;
    for l in t.lines() {
        if l.starts_with([' ', '\t']) {
            if dentro {
                v += " ";
                v += l.trim();
            }
            continue;
        }
        dentro = false;
        if let Some((k, r)) = l.split_once(':') {
            if k.trim().eq_ignore_ascii_case(nombre) && v.is_empty() {
                (dentro, v) = (true, r.trim().to_string());
            }
        }
    }
    v
}

fn remitente(t: &str) -> String {
    let (nombre, direccion) = match t.rsplit_once('<') {
        Some((n, d)) => (n.trim(), d.trim_end_matches('>').trim()),
        None => ("", t.trim()),
    };
    let nombre = descifrar(nombre.trim_matches('"')).replace("\\\"", "\"");
    let nombre = nombre.trim().trim_matches('"').to_string();
    if nombre.is_empty() { direccion.to_string() } else { nombre }
}

fn descifrar(t: &str) -> String {
    let mut salida = String::new();
    let mut pendiente: Option<(String, Vec<u8>)> = None;
    let mut resto = t;
    fn soltar(p: &mut Option<(String, Vec<u8>)>, s: &mut String) {
        if let Some((j, b)) = p.take() {
            *s += &texto(&j, &b);
        }
    }
    while let Some(i) = resto.find("=?") {
        let trozo = (|| {
            let mut p = resto[i + 2..].splitn(3, '?');
            let (juego, modo, cola) = (p.next()?, p.next()?, p.next()?);
            let f = cola.find("?=")?;
            let b = match modo {
                "B" | "b" => base64(&cola[..f]),
                "Q" | "q" => quebrado(&cola[..f]),
                _ => return None,
            };
            let largo = 2 + juego.len() + 1 + modo.len() + 1 + f + 2;
            Some((juego.split('*').next()?.to_lowercase(), b, i + largo))
        })();
        let Some((juego, b, fin)) = trozo else {
            soltar(&mut pendiente, &mut salida);
            salida += &resto[..i + 2];
            resto = &resto[i + 2..];
            continue;
        };
        if !(pendiente.is_some() && resto[..i].trim().is_empty()) {
            soltar(&mut pendiente, &mut salida);
            salida += &resto[..i];
        }
        match &mut pendiente {
            Some((j, v)) if *j == juego => v.extend(b),
            _ => {
                soltar(&mut pendiente, &mut salida);
                pendiente = Some((juego, b));
            }
        }
        resto = &resto[fin..];
    }
    soltar(&mut pendiente, &mut salida);
    salida += resto;
    salida.chars().filter(|c| !c.is_control() && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')).collect()
}

fn texto(juego: &str, b: &[u8]) -> String {
    match juego {
        "iso-8859-1" | "windows-1252" | "iso-8859-15" | "latin1" => b.iter().map(|c| cp1252(*c)).collect(),
        _ => String::from_utf8_lossy(b).into_owned(),
    }
}

fn cp1252(b: u8) -> char {
    match b {
        0x80 => '€',
        0x85 => '…',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x99 => '™',
        _ => b as char,
    }
}

fn base64(t: &str) -> Vec<u8> {
    let (mut v, mut n, mut bits) = (Vec::new(), 0u32, 0);
    for c in t.bytes() {
        let x = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        n = n << 6 | x as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            v.push((n >> bits) as u8);
        }
    }
    v
}

fn quebrado(t: &str) -> Vec<u8> {
    let b = t.as_bytes();
    let (mut v, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let hex = (b[i] == b'=').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        match (b[i], hex) {
            (_, Some(x)) => {
                v.push(x);
                i += 2;
            }
            (b'_', _) => v.push(b' '),
            (c, _) => v.push(c),
        }
        i += 1;
    }
    v
}

fn fecha(t: &str) -> Option<i64> {
    let mut p = t.split_whitespace();
    let (dia, hora, zona) = (p.next()?, p.next()?, p.next().unwrap_or("+0000"));
    let mut d = dia.split('-');
    let n = |t: Option<&str>| t?.parse::<i32>().ok();
    let (dia, mes, ano) = (n(d.next())?, d.next()?, n(d.next())?);
    let mes = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|m| mes.eq_ignore_ascii_case(m))? as i32 + 1;
    let mut h = hora.split(':').map(|x| x.parse::<i64>().unwrap_or(0));
    let s = h.next()? * 3600 + h.next()? * 60 + h.next().unwrap_or(0);
    let z: i64 = zona.parse().ok()?;
    let z = z / 100 * 3600 + z % 100 * 60;
    Some(dias_desde_1970(ano, mes, dia) as i64 * 86400 + s - z)
}

pub fn cuando(fecha: i64, ahora: &Ahora, desfase: i64) -> String {
    let local = fecha + desfase;
    let hoy = dias_desde_1970(ahora.ano, ahora.mes, ahora.dia) as i64;
    let dia = local.div_euclid(86400);
    if dia == hoy {
        let s = local.rem_euclid(86400);
        return format!("{:02}:{:02}", s / 3600, s / 60 % 60);
    }
    if dia == hoy - 1 {
        return crate::idioma::t("Ayer").into();
    }
    let (mut a, mut m) = (ahora.ano, ahora.mes);
    for _ in 0..240 {
        let primero = dias_desde_1970(a, m, 1) as i64;
        if dia >= primero {
            let mes: String = crate::idioma::t(MESES[(m - 1) as usize]).chars().take(3).collect();
            return format!("{} {mes}", dia - primero + 1);
        }
        (a, m) = crate::fechas::sumar_meses(a, m, -1);
    }
    String::new()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Falso {
        salida: Vec<u8>,
        ordenes: Vec<String>,
        clave: &'static str,
        gmail: bool,
    }

    impl Read for Falso {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            let n = self.salida.len().min(b.len()).min(7);
            b[..n].copy_from_slice(&self.salida[..n]);
            self.salida.drain(..n);
            Ok(n)
        }
    }

    impl Write for Falso {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            let t = String::from_utf8_lossy(b).trim_end().to_string();
            let (marca, orden) = t.split_once(' ').unwrap();
            self.ordenes.push(orden.to_string());
            let cab = |t: &str| format!("BODY[HEADER.FIELDS (FROM SUBJECT)] {{{}}}\r\n{t}", t.len());
            let r = match orden.split(' ').next().unwrap() {
                "LOGIN" if !orden.ends_with(self.clave) => return self.no(marca, b.len()),
                "CAPABILITY" => format!("* CAPABILITY IMAP4rev1{}\r\n", if self.gmail { " X-GM-EXT-1" } else { "" }),
                "UID" if orden.contains("SEARCH") && (orden.contains("UNSEEN") || orden.contains("unread")) => "* SEARCH 12\r\n".into(),
                "UID" if orden.contains("SEARCH") => "* SEARCH 3 12 10\r\n".into(),
                "UID" => format!(
                    "* 1 FETCH (UID 10 X-GM-THRID 255 FLAGS (\\Seen) INTERNALDATE \"22-Dec-2026 23:30:00 -0500\" {})\r\n* 2 FETCH (UID 12 X-GM-THRID 16 FLAGS () INTERNALDATE \"23-Dec-2026 17:20:05 +0000\" {})\r\n",
                    cab("Subject: Hola\r\nFrom: \"P\\\"epe\" <p@x.com>\r\n\r\n"),
                    cab("From: =?utf-8?Q?Ana_P=C3=A9rez?= <ana@x.com>\r\nSubject: =?UTF-8?B?wr9R?=\r\n =?UTF-8?B?dcOpIHRhbD8=?= ya\r\n\r\n"),
                ),
                _ => String::new(),
            };
            self.salida.extend(format!("{r}{marca} OK hecho\r\n").bytes());
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Falso {
        fn no(&mut self, marca: &str, n: usize) -> std::io::Result<usize> {
            self.salida.extend(format!("{marca} NO [AUTHENTICATIONFAILED] no\r\n").bytes());
            Ok(n)
        }
    }

    fn falso(gmail: bool) -> Falso {
        Falso { salida: b"* OK listo\r\n".to_vec(), ordenes: vec![], clave: "\"abcd\"", gmail }
    }

    #[test]
    fn lee_un_buzon() {
        for gmail in [true, false] {
            let mut c = Cliente::nuevo(falso(gmail)).unwrap();
            let b = c.leer("yo@gmail.com", "abcd", true, 2).unwrap();
            assert_eq!(b.sin_leer, 1);
            let (a, p) = (&b.mensajes[0], &b.mensajes[1]);
            assert_eq!((a.de.as_str(), a.asunto.as_str(), a.visto, a.hilo), ("Ana Pérez", "¿Qué tal? ya", false, 16));
            assert_eq!((p.de.as_str(), p.asunto.as_str(), p.visto, p.hilo), ("P\"epe", "Hola", true, 255));
            assert_eq!(p.fecha, a.fecha - (17 * 3600 + 20 * 60 + 5) + 4 * 3600 + 30 * 60);
            assert!(c.t.ordenes.iter().any(|o| o == "EXAMINE INBOX"));
            assert!(c.t.ordenes.iter().any(|o| o.starts_with("UID FETCH 12,10 ")));
            assert_eq!(c.t.ordenes.iter().any(|o| o.contains("category:primary")), gmail);
            assert!(!c.t.ordenes.iter().any(|o| o.contains("STORE") || o.contains("SELECT") || o.contains("BODY[")));
        }
    }

    #[test]
    fn claves_malas_y_cortes() {
        assert_eq!(Cliente::nuevo(falso(true)).unwrap().leer("yo@gmail.com", "otra", true, 2), Err(Fallo::Clave));
        let mut c = Cliente::nuevo(falso(true)).unwrap();
        assert_eq!(c.leer("yo@gmail.com", "ab\r\np9 DELETE INBOX", true, 2), Err(Fallo::Clave));
        assert!(c.t.ordenes.is_empty());
        let mudo = Falso { salida: vec![], ..falso(true) };
        assert_eq!(Cliente::nuevo(mudo).err(), Some(Fallo::Red));
    }

    #[test]
    fn descifra_cabeceras() {
        assert_eq!(descifrar("=?iso-8859-1?Q?A=F1o_nuevo?= 2027"), "Año nuevo 2027");
        assert_eq!(descifrar("=?utf-8?B?w4M=?= =?utf-8?Q?=C3?= =?utf-8?Q?=B1?="), "Ãñ");
        assert_eq!(descifrar("a =? b"), "a =? b");
        assert_eq!(descifrar("=?x?Z?y?="), "=?x?Z?y?=");
        assert_eq!(descifrar("fin\u{202E}cod"), "fincod");
        assert_eq!(remitente("solo@x.com"), "solo@x.com");
    }

    #[test]
    fn fechas_y_paginas() {
        let ahora = Ahora { ano: 2026, mes: 12, dia: 23, hora: 12, ..Default::default() };
        let f = fecha("23-Dec-2026 17:20:05 +0000").unwrap();
        assert_eq!(cuando(f, &ahora, -5 * 3600), "12:20");
        assert_eq!(cuando(f - 86400, &ahora, -5 * 3600), "Ayer");
        assert_eq!(cuando(fecha(" 5-Nov-2026 10:00:00 -0500").unwrap(), &ahora, -5 * 3600), "5 nov");
        assert_eq!(pagina("yo@gmail.com", 255).unwrap(), "https://mail.google.com/mail/?authuser=yo@gmail.com#all/ff");
        assert!(pagina("yo@hotmail.com", 0).is_none() && de_microsoft("yo@Hotmail.com") && !de_microsoft("yo@gmail.com"));
    }
}
