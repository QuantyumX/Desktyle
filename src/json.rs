//! A small JSON reader, only for files that Windows programs leave on disk.

#[derive(Debug, PartialEq)]
pub enum Json {
    Nada,
    Si(bool),
    Numero(f64),
    Texto(String),
    Lista(Vec<Json>),
    Objeto(Vec<(String, Json)>),
}

const HONDO: u32 = 64;

impl Json {
    pub fn leer(t: &str) -> Option<Json> {
        let mut l = Lector { b: t.trim_start_matches('\u{feff}').as_bytes(), i: 0 };
        let v = l.valor(HONDO)?;
        l.hueco();
        (l.i == l.b.len()).then_some(v)
    }

    pub fn en(&self, clave: &str) -> &Json {
        match self {
            Json::Objeto(v) => v.iter().find(|x| x.0 == clave).map_or(&Json::Nada, |x| &x.1),
            _ => &Json::Nada,
        }
    }

    pub fn texto(&self) -> &str {
        if let Json::Texto(t) = self { t } else { "" }
    }

    pub fn lista(&self) -> &[Json] {
        if let Json::Lista(v) = self { v } else { &[] }
    }
}

struct Lector<'a> {
    b: &'a [u8],
    i: usize,
}

impl Lector<'_> {
    fn hueco(&mut self) {
        while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }

    fn si(&mut self, c: u8) -> Option<()> {
        self.hueco();
        (*self.b.get(self.i)? == c).then(|| self.i += 1)
    }

    fn valor(&mut self, hondo: u32) -> Option<Json> {
        let hondo = hondo.checked_sub(1)?;
        self.hueco();
        match *self.b.get(self.i)? {
            b'"' => self.cadena().map(Json::Texto),
            b'[' => {
                self.i += 1;
                let mut v = vec![];
                if self.si(b']').is_some() {
                    return Some(Json::Lista(v));
                }
                loop {
                    v.push(self.valor(hondo)?);
                    if self.si(b',').is_none() {
                        return self.si(b']').map(|_| Json::Lista(v));
                    }
                }
            }
            b'{' => {
                self.i += 1;
                let mut v = vec![];
                if self.si(b'}').is_some() {
                    return Some(Json::Objeto(v));
                }
                loop {
                    self.hueco();
                    let k = self.cadena()?;
                    self.si(b':')?;
                    v.push((k, self.valor(hondo)?));
                    if self.si(b',').is_none() {
                        return self.si(b'}').map(|_| Json::Objeto(v));
                    }
                }
            }
            _ => {
                let desde = self.i;
                while self.b.get(self.i).is_some_and(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c)) {
                    self.i += 1;
                }
                match std::str::from_utf8(&self.b[desde..self.i]).ok()? {
                    "null" => Some(Json::Nada),
                    "true" => Some(Json::Si(true)),
                    "false" => Some(Json::Si(false)),
                    n => n.parse().ok().map(Json::Numero),
                }
            }
        }
    }

    fn cadena(&mut self) -> Option<String> {
        (*self.b.get(self.i)? == b'"').then_some(())?;
        self.i += 1;
        let mut s = vec![];
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(s).ok(),
                b'\\' => {
                    let c = *self.b.get(self.i)?;
                    self.i += 1;
                    let c = match c {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' | b'f' => ' ',
                        b'u' => {
                            let a = self.cuatro()?;
                            if (0xD800..0xDC00).contains(&a) && self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                self.i += 2;
                                let b = self.cuatro()?;
                                char::decode_utf16([a, b]).next()?.unwrap_or('\u{fffd}')
                            } else {
                                char::from_u32(a as u32).unwrap_or('\u{fffd}')
                            }
                        }
                        c => c as char,
                    };
                    s.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
                c => s.push(c),
            }
        }
    }

    fn cuatro(&mut self) -> Option<u16> {
        let t = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u16::from_str_radix(t, 16).ok()
    }
}

pub fn de_base64(t: &str) -> Option<Vec<u8>> {
    let (mut v, mut junto, mut n) = (Vec::with_capacity(t.len() * 3 / 4), 0u32, 0);
    for c in t.bytes().take_while(|c| *c != b'=') {
        let x = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            c if c.is_ascii_whitespace() => continue,
            _ => return None,
        };
        junto = junto << 6 | x as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            v.push((junto >> n) as u8);
        }
    }
    Some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn leer_json() {
        let j = Json::leer("\u{feff} {\"a\": [1, -2.5e1, true, null, {}, []], \"b\\n\": \"ñ \\u00f1 \\ud83d\\ude00 \\/\"} ").unwrap();
        assert_eq!(j.en("a").lista()[1], Json::Numero(-25.));
        assert_eq!((j.en("a").lista().len(), j.en("b\n").texto(), j.en("c").en("d").texto()), (6, "ñ ñ 😀 /", ""));
        for mal in ["", "{", "[1,", "[1 2]", "{\"a\" 1}", "\"\\u12", "nul", "{} x", "\"ab"] {
            assert_eq!(Json::leer(mal), None, "{mal}");
        }
        assert_eq!(Json::leer(&"[".repeat(100_000)), None);
    }

    #[test]
    fn leer_base64() {
        let v = |t| de_base64(t).map(|v| String::from_utf8(v).unwrap());
        assert_eq!((v("aG9sYQ=="), v("aG9s"), v("aG9 s\n"), v("")), (Some("hola".into()), Some("hol".into()), Some("hol".into()), Some("".into())));
        assert_eq!(de_base64("a*b"), None);
    }
}
