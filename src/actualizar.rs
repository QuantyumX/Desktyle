//! The signed `version.txt` published with each release. Nothing is trusted without a valid signature.

/// Public half of the release signing key, in hex.
pub const PUBLICA: &str = "108f93a6e9817457ed5011287375a886430f26a18d17e9a5cdb0ff4e8ec8973e172e17af4ea9ef533364ded432cae7d331050c27d38643c4bf2268aa61cd704b";
pub const PAGINA: &str = "QuantyumX/Desktyle";

pub const FICHA: &str = "version.txt";
pub const PROGRAMA: &str = "Desktyle.exe";
pub const MODULO: &str = "fondos.exe";
pub const MAXIMO: usize = 64 << 20;

const CABECERA: &str = "formato 1";
const FIRMA: &str = "firma ";

#[derive(Clone, PartialEq, Debug)]
pub struct Archivo {
    pub nombre: String,
    pub largo: usize,
    pub sha256: String,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ficha {
    pub version: String,
    pub archivos: Vec<Archivo>,
}

pub fn a_hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn de_hex(t: &str) -> Option<Vec<u8>> {
    let t = t.trim().as_bytes();
    if t.len() % 2 != 0 || !t.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    t.chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect()
}

pub fn numeros(v: &str) -> Option<[u32; 3]> {
    let mut p = v.split('.').map(|n| if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) { None } else { n.parse().ok() });
    let r = [p.next()??, p.next()??, p.next()??];
    p.next().is_none().then_some(r)
}

pub fn es_beta() -> bool {
    env!("CARGO_PKG_VERSION").starts_with("0.")
}

pub fn para_ver(v: &str) -> String {
    if matches!(numeros(v), Some([0, ..])) { format!("{v} beta") } else { v.into() }
}

pub fn es_posterior(nueva: &str, actual: &str) -> bool {
    matches!((numeros(nueva), numeros(actual)), (Some(n), Some(a)) if n > a)
}

pub fn escribir(f: &Ficha) -> String {
    let mut t = format!("{CABECERA}\nversion {}\n", f.version);
    for a in &f.archivos {
        t += &format!("archivo {} {} {}\n", a.largo, a.sha256, a.nombre);
    }
    t
}

pub fn con_firma(cuerpo: &str, firma: &[u8]) -> String {
    format!("{cuerpo}{FIRMA}{}\n", a_hex(firma))
}

pub fn leer(b: &[u8], vale: impl Fn(&[u8], &[u8]) -> bool) -> Option<Ficha> {
    let t = std::str::from_utf8(b).ok()?;
    let corte = t.trim_end().rfind('\n')? + 1;
    let (cuerpo, firma) = t.split_at(corte);
    let firma = de_hex(firma.strip_prefix(FIRMA)?)?;
    if !vale(cuerpo.as_bytes(), &firma) {
        return None;
    }
    let mut lineas = cuerpo.lines();
    if lineas.next()? != CABECERA {
        return None;
    }
    let mut f = Ficha { version: lineas.next()?.strip_prefix("version ")?.into(), ..Default::default() };
    numeros(&f.version)?;
    for l in lineas {
        let mut p = l.strip_prefix("archivo ")?.splitn(3, ' ');
        let (largo, sha256, nombre) = (p.next()?.parse().ok()?, p.next()?.to_string(), p.next()?.to_string());
        if largo > MAXIMO || sha256.len() != 64 || nombre.contains(['/', '\\', ':']) {
            return None;
        }
        f.archivos.push(Archivo { nombre, largo, sha256 });
    }
    Some(f)
}

impl Ficha {
    pub fn archivo(&self, nombre: &str) -> Option<&Archivo> {
        self.archivos.iter().find(|a| a.nombre == nombre)
    }
}

pub fn repositorio(t: &str) -> Option<String> {
    let t = t.trim();
    let t = t.strip_prefix("https://").or(t.strip_prefix("http://")).unwrap_or(t);
    let t = t.strip_prefix("www.").unwrap_or(t);
    let t = t.strip_prefix("github.com/").unwrap_or(t);
    let mut p = t.split(['/', '?', '#']);
    let (u, r) = (p.next()?, p.next()?);
    let r = r.strip_suffix(".git").unwrap_or(r);
    let bien = |s: &str| !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (bien(u) && !u.contains('.') && bien(r)).then(|| format!("{u}/{r}"))
}

pub fn direccion(repo: &str, archivo: &str) -> String {
    format!("https://github.com/{repo}/releases/latest/download/{archivo}")
}

pub fn pagina_de_cambios(repo: &str, version: Option<&str>) -> String {
    format!("https://github.com/{repo}/releases{}", version.map_or(String::new(), |v| format!("/tag/v{v}")))
}

pub fn pagina_nueva(repo: &str, version: &str) -> String {
    format!("https://github.com/{repo}/releases/new?tag=v{version}&title=Desktyle%20{}", para_ver(version).replace(' ', "%20"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn una() -> Ficha {
        let a = |n: &str| Archivo { nombre: n.into(), largo: 5, sha256: "ab".repeat(32) };
        Ficha { version: "0.18.1".into(), archivos: vec![a(PROGRAMA), a(MODULO)] }
    }

    #[test]
    fn va_y_vuelve_y_solo_con_firma() {
        let t = con_firma(&escribir(&una()), &[1, 2, 3]);
        let vale = |c: &[u8], f: &[u8]| c == escribir(&una()).as_bytes() && f == [1, 2, 3];
        assert_eq!(leer(t.as_bytes(), vale), Some(una()));
        assert_eq!(leer(t.as_bytes(), |_, _| false), None);
        assert_eq!(leer(t.replace("0.18.1", "0.99.0").as_bytes(), vale), None);
        assert_eq!(leer(format!("{t}archivo 1 2 3\n").as_bytes(), vale), None);
        for malo in ["", "\n", "firma 00", "x\nfirma zz\n"] {
            assert_eq!(leer(malo.as_bytes(), |_, _| true), None);
        }
    }

    #[test]
    fn no_se_sale_de_su_carpeta() {
        let mut f = una();
        f.archivos[0].nombre = "..\\otro.exe".into();
        assert_eq!(leer(con_firma(&escribir(&f), &[1]).as_bytes(), |_, _| true), None);
    }

    #[test]
    fn versiones() {
        assert_eq!((para_ver("0.0.1").as_str(), para_ver("1.0.0").as_str()), ("0.0.1 beta", "1.0.0"));
        assert!(pagina_nueva("a/b", "0.0.1").ends_with("?tag=v0.0.1&title=Desktyle%200.0.1%20beta"));
        assert!(es_posterior("0.18.10", "0.18.9") && es_posterior("1.0.0", "0.99.99"));
        assert!(!es_posterior("0.18.0", "0.18.0") && !es_posterior("0.17.9", "0.18.0"));
        assert!(!es_posterior("0.19", "0.18.0") && !es_posterior("0.19.0-x", "0.18.0") && !es_posterior("+1.0.0", "0.18.0"));
    }

    #[test]
    fn enlaces() {
        for t in ["https://github.com/ana/parcela-descargas", "github.com/ana/parcela-descargas/releases?x=1", " ana/parcela-descargas ", "https://github.com/ana/parcela-descargas.git"] {
            assert_eq!(repositorio(t).as_deref(), Some("ana/parcela-descargas"), "{t}");
        }
        for t in ["", "ana", "https://github.com/ana", "https://otra.com/ana/x", "ana/.."] {
            assert_eq!(repositorio(t), None, "{t}");
        }
    }
}
