//! Calendar math and time in words.

use crate::idioma::{ingles, t as traducir};

pub const MESES: [&str; 12] =
    ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
pub const DIAS: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ahora {
    pub ano: i32,
    pub mes: i32,
    pub dia: i32,
    pub hora: i32,
    pub minuto: i32,
    pub segundo: i32,
}

pub fn dias_desde_1970(a: i32, m: i32, d: i32) -> i32 {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let ano = a.rem_euclid(400);
    let dia = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146097 + ano * 365 + ano / 4 - ano / 100 + dia - 719468
}

pub fn fecha_de_dias(n: i32) -> (i32, i32, i32) {
    let n = n + 719468;
    let era = n.div_euclid(146097);
    let resto = n.rem_euclid(146097);
    let ano = (resto - resto / 1460 + resto / 36524 - resto / 146096) / 365;
    let dia = resto - (365 * ano + ano / 4 - ano / 100);
    let m = (5 * dia + 2) / 153;
    let mes = if m < 10 { m + 3 } else { m - 9 };
    (ano + era * 400 + (mes <= 2) as i32, mes, dia - (153 * m + 2) / 5 + 1)
}

pub fn dia_semana(a: i32, m: i32, d: i32) -> i32 {
    (dias_desde_1970(a, m, d) + 3).rem_euclid(7)
}

pub fn dias_del_mes(a: i32, m: i32) -> i32 {
    let (a2, m2) = sumar_meses(a, m, 1);
    dias_desde_1970(a2, m2, 1) - dias_desde_1970(a, m, 1)
}

pub fn sumar_meses(a: i32, m: i32, n: i32) -> (i32, i32) {
    let t = a * 12 + m - 1 + n;
    (t.div_euclid(12), t.rem_euclid(12) + 1)
}

pub fn semana(a: i32, m: i32, d: i32) -> i32 {
    let jueves = dias_desde_1970(a, m, d) - dia_semana(a, m, d) + 3;
    let ano = [a + 1, a, a - 1].into_iter().find(|x| dias_desde_1970(*x, 1, 1) <= jueves).unwrap_or(a);
    (jueves - dias_desde_1970(ano, 1, 1)) / 7 + 1
}

pub fn en_palabras(hora: i32, minuto: i32) -> String {
    if ingles() { palabras_en_ingles(hora, minuto) } else { palabras_en_espanol(hora, minuto) }
}

fn palabras_en_ingles(hora: i32, minuto: i32) -> String {
    const HORAS: [&str; 12] = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
    const MINUTOS: [&str; 7] = ["", "five", "ten", "a quarter", "twenty", "twenty-five", "half"];
    let bloque = (minuto + 2) / 5;
    let h = HORAS[(hora + (bloque > 6) as i32).rem_euclid(12) as usize];
    match bloque {
        0 | 12 => format!("It's {h} o'clock"),
        1..=6 => format!("It's {} past {h}", MINUTOS[bloque as usize]),
        _ => format!("It's {} to {h}", MINUTOS[(12 - bloque) as usize]),
    }
}

fn palabras_en_espanol(hora: i32, minuto: i32) -> String {
    const HORAS: [&str; 12] = ["doce", "una", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once"];
    const MINUTOS: [&str; 7] = ["en punto", "cinco", "diez", "cuarto", "veinte", "veinticinco", "media"];
    let bloque = (minuto + 2) / 5;
    let h = (hora + (bloque > 6) as i32).rem_euclid(12);
    let resto = match bloque {
        0 | 12 => MINUTOS[0].to_string(),
        1..=6 => format!("y {}", MINUTOS[bloque as usize]),
        _ => format!("menos {}", MINUTOS[(12 - bloque) as usize]),
    };
    let (son, las) = if h == 1 { ("Es", "la") } else { ("Son", "las") };
    format!("{son} {las} {} {resto}", HORAS[h as usize])
}

pub fn hora(t: &Ahora, de24: bool, segundos: bool) -> String {
    let h = if de24 { t.hora } else { (t.hora + 11) % 12 + 1 };
    let s = if segundos { format!(":{:02}", t.segundo) } else { String::new() };
    if de24 { format!("{h:02}:{:02}{s}", t.minuto) } else { format!("{h}:{:02}{s}", t.minuto) }
}

pub fn fecha_larga(t: &Ahora) -> String {
    let d = traducir(DIAS[dia_semana(t.ano, t.mes, t.dia) as usize]);
    let m = traducir(MESES[(t.mes - 1).clamp(0, 11) as usize]);
    if ingles() { format!("{d}, {m} {}", t.dia) } else { format!("{d}, {} de {m}", t.dia) }
}

pub fn fecha_corta(t: &str) -> Option<String> {
    let v: Vec<i32> = t.split(['-', ' ', '.']).map_while(|n| n.parse().ok()).collect();
    let [ano, mes @ 1..=12, dia, resto @ ..] = &v[..] else { return None };
    let m: String = traducir(MESES[*mes as usize - 1]).chars().take(3).collect();
    Some(match resto {
        [h, min, ..] => format!("{dia} {m} {ano}, {h}:{min:02}"),
        _ => format!("{dia} {m} {ano}"),
    })
}

pub fn iniciales() -> [&'static str; 7] {
    if ingles() { ["M", "T", "W", "T", "F", "S", "S"] } else { ["L", "M", "X", "J", "V", "S", "D"] }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn corta() {
        assert_eq!(fecha_corta("2026-12-28 18.05.00").as_deref(), Some("28 dic 2026, 18:05"));
        assert_eq!(fecha_corta("2026-01-02").as_deref(), Some("2 ene 2026"));
        assert_eq!((fecha_corta(""), fecha_corta("2026-13-01"), fecha_corta("hola")), (None, None, None));
    }

    #[test]
    fn calendario() {
        assert_eq!(dia_semana(1970, 1, 1), 3);
        assert_eq!(dia_semana(2024, 2, 29), 3);
        assert_eq!(dia_semana(2026, 12, 23), 2);
        assert_eq!([dias_del_mes(2024, 2), dias_del_mes(2025, 2), dias_del_mes(1900, 2), dias_del_mes(2026, 12)], [29, 28, 28, 31]);
        assert_eq!([sumar_meses(2026, 12, 1), sumar_meses(2026, 1, -1), sumar_meses(2026, 5, -17)], [(2027, 1), (2025, 12), (2024, 12)]);
    }

    #[test]
    fn ida_y_vuelta() {
        assert_eq!([fecha_de_dias(0), fecha_de_dias(-1)], [(1970, 1, 1), (1969, 12, 31)]);
        for n in (-200_000..200_000).step_by(37) {
            let (a, m, d) = fecha_de_dias(n);
            assert_eq!(dias_desde_1970(a, m, d), n);
            assert!((1..=12).contains(&m) && (1..=dias_del_mes(a, m)).contains(&d));
        }
    }

    #[test]
    fn semanas_iso() {
        assert_eq!([semana(2026, 1, 1), semana(2027, 1, 1), semana(2024, 12, 30), semana(2026, 12, 23), semana(2025, 12, 29)], [1, 53, 1, 52, 1]);
    }

    #[test]
    fn palabras_en_los_dos_idiomas() {
        let casos = [((3, 15), "It's a quarter past three"), ((0, 58), "It's one o'clock"), ((12, 35), "It's twenty-five to one"), ((23, 30), "It's half past eleven")];
        for ((h, m), en) in casos {
            assert_eq!(palabras_en_ingles(h, m), en);
        }
    }

    #[test]
    fn palabras_y_formato() {
        assert_eq!(en_palabras(15, 16), "Son las tres y cuarto");
        assert_eq!(en_palabras(12, 35), "Es la una menos veinticinco");
        assert_eq!(en_palabras(23, 58), "Son las doce en punto");
        assert_eq!(en_palabras(1, 30), "Es la una y media");
        let t = Ahora { ano: 2026, mes: 12, dia: 23, hora: 0, minuto: 5, segundo: 9 };
        assert_eq!((hora(&t, true, true), hora(&t, false, false)), ("00:05:09".into(), "12:05".into()));
        assert_eq!(fecha_larga(&t), "miércoles, 23 de diciembre");
    }
}
