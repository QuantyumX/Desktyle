//! Keyboard shortcuts written as text, such as `Ctrl+Alt+Space`.

pub const ALT: u32 = 1;
pub const CTRL: u32 = 2;
pub const MAYUS: u32 = 4;
pub const WIN: u32 = 8;

pub fn leer(texto: &str) -> Option<(u32, u32)> {
    let mut mods = 0;
    let mut tecla = None;
    for parte in texto.split('+').map(|p| crate::reglas::normalizar(p.trim())) {
        let m = match parte.as_str() {
            "ctrl" | "control" => CTRL,
            "alt" => ALT,
            "mayus" | "shift" => MAYUS,
            "win" | "windows" => WIN,
            otra => {
                if tecla.is_some() {
                    return None;
                }
                tecla = Some(codigo(otra)?);
                continue;
            }
        };
        mods |= m;
    }
    (mods & !MAYUS != 0).then_some((mods, tecla?))
}

fn codigo(t: &str) -> Option<u32> {
    let mut c = t.chars();
    if let (Some(u), None) = (c.next(), c.next()) {
        return u.is_ascii_alphanumeric().then(|| u.to_ascii_uppercase() as u32);
    }
    if let Some(n) = t.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then_some(0x6F + n);
    }
    Some(match t {
        "espacio" | "space" => 0x20,
        "tab" => 0x09,
        "enter" | "intro" => 0x0D,
        "inicio" | "home" => 0x24,
        "fin" | "end" => 0x23,
        "insert" | "insertar" => 0x2D,
        "supr" | "delete" | "del" => 0x2E,
        "izquierda" | "left" => 0x25,
        "arriba" | "up" => 0x26,
        "derecha" | "right" => 0x27,
        "abajo" | "down" => 0x28,
        _ => return None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn combinaciones() {
        assert_eq!(leer("Ctrl+Alt+Espacio"), Some((CTRL | ALT, 0x20)));
        assert_eq!(leer(" win + mayús + F5 "), Some((WIN | MAYUS, 0x74)));
        assert_eq!(leer("ctrl+h"), Some((CTRL, 0x48)));
        for malo in ["", "H", "Mayus+H", "Ctrl", "Ctrl+A+B", "Ctrl+F99", "Ctrl+ñ"] {
            assert_eq!(leer(malo), None, "{malo}");
        }
    }
}
