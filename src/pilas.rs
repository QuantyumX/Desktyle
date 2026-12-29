//! Bluetooth batteries: device type and order.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Forma {
    Auriculares,
    Altavoz,
    Raton,
    Teclado,
    Mando,
    Telefono,
    Equipo,
    #[default]
    Otro,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Aparato {
    pub nombre: String,
    pub conectado: bool,
    pub bateria: Option<u8>,
    pub forma: Forma,
}

impl Forma {
    pub fn de(categorias: &[String], nombre: &str) -> Forma {
        let busca = |t: &str| {
            let t = t.to_lowercase();
            let hay = |v: &[&str]| v.iter().any(|x| t.contains(x));
            if hay(&["headphone", "headset", "earbud", "buds", "airpods", "auricular", "audífono", "audifono"]) {
                Some(Forma::Auriculares)
            } else if hay(&["speaker", "altavoz", "parlante", "soundbar"]) {
                Some(Forma::Altavoz)
            } else if hay(&["mouse", "ratón", "raton"]) {
                Some(Forma::Raton)
            } else if hay(&["keyboard", "teclado"]) {
                Some(Forma::Teclado)
            } else if hay(&["gaming", "gamepad", "controller", "joystick", "mando", "joy-con"]) {
                Some(Forma::Mando)
            } else if hay(&["phone", "teléfono", "telefono"]) {
                Some(Forma::Telefono)
            } else {
                None
            }
        };
        categorias.iter().find_map(|c| busca(c)).or_else(|| busca(nombre)).unwrap_or_default()
    }

    pub fn signo(self) -> char {
        match self {
            Forma::Auriculares => '\u{E7F6}',
            Forma::Altavoz => '\u{E7F5}',
            Forma::Raton => '\u{E962}',
            Forma::Teclado => '\u{E765}',
            Forma::Mando => '\u{E7FC}',
            Forma::Telefono => '\u{E8EA}',
            Forma::Equipo => '\u{E7F8}',
            Forma::Otro => '\u{E702}',
        }
    }
}

pub fn ordenar(v: Vec<(u128, Aparato)>) -> Vec<Aparato> {
    let mut r: Vec<(u128, Aparato)> = vec![];
    for (de, a) in v {
        match r.iter_mut().find(|x| if de != 0 && x.0 != 0 { x.0 == de } else { x.1.nombre == a.nombre }) {
            Some((_, b)) => {
                b.conectado |= a.conectado;
                b.bateria = b.bateria.or(a.bateria);
                if b.forma == Forma::Otro {
                    b.forma = a.forma;
                }
            }
            None => r.push((de, a)),
        }
    }
    let mut r: Vec<Aparato> = r.into_iter().map(|x| x.1).collect();
    r.iter_mut().filter(|a| !a.conectado).for_each(|a| a.bateria = None);
    r.sort_by_key(|a| (!a.conectado, a.bateria.is_none(), a.nombre.to_lowercase()));
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn a(nombre: &str, conectado: bool, bateria: Option<u8>) -> Aparato {
        Aparato { nombre: nombre.into(), conectado, bateria, ..Default::default() }
    }

    #[test]
    fn se_sabe_que_es_cada_uno() {
        assert_eq!(Forma::de(&["Audio.Headphone".into()], "XM4"), Forma::Auriculares);
        assert_eq!(Forma::de(&["Communication.Phone.Smartphone".into()], "Uno"), Forma::Telefono);
        assert_eq!(Forma::de(&["Input.Mouse".into()], "MX"), Forma::Raton);
        assert_eq!(Forma::de(&[], "Xbox Wireless Controller"), Forma::Mando);
        assert_eq!(Forma::de(&["Rara".into()], "Cosa"), Forma::Otro);
    }

    #[test]
    fn cada_aparato_sale_una_vez() {
        let v = ordenar(vec![(1, a("Teclado", false, Some(9))), (2, a("Cascos", true, None)), (2, a("LE_Cascos", true, Some(80))), (0, a("Raton", true, None)), (0, a("Raton", false, None))]);
        assert_eq!(v, vec![a("Cascos", true, Some(80)), a("Raton", true, None), a("Teclado", false, None)]);
    }
}
