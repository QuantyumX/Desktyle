//! Colors: `#RRGGBB` parsing and HSV conversion.

use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static TOQUE_WINDOWS: AtomicBool = AtomicBool::new(false);

/// Hover, press and selection use Windows blue while the accent is still the factory one.
pub fn poner_toque(si: bool) {
    TOQUE_WINDOWS.store(si, Relaxed);
}

#[derive(Hash, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    pub const BLANCO: Color = Color(255, 255, 255);
    pub const REALCE: Color = Color(110, 231, 168);
    pub const WINDOWS: Color = Color(0, 120, 215);
    pub const WINDOWS_CLARO: Color = Color(118, 185, 237);
    pub const NEGRO: Color = Color(0, 0, 0);
    pub const AMARILLO: Color = Color(255, 214, 10);

    pub fn azul(self) -> Option<Color> {
        (self == Color::REALCE && TOQUE_WINDOWS.load(Relaxed)).then_some(Color::WINDOWS)
    }

    pub fn toque(self) -> Color {
        self.azul().unwrap_or(self)
    }

    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }

    pub fn leer(texto: &str) -> Option<Color> {
        let t = texto.trim().trim_start_matches('#');
        if !t.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let n = u32::from_str_radix(t, 16).ok()?;
        match t.len() {
            6 => Some(Color((n >> 16) as u8, (n >> 8) as u8, n as u8)),
            3 => {
                let d = |s: u32| (((n >> s) & 15) * 17) as u8;
                Some(Color(d(8), d(4), d(0)))
            }
            _ => None,
        }
    }

    pub fn hsv(self) -> (f32, f32, f32) {
        let (r, g, b) = (self.0 as f32 / 255., self.1 as f32 / 255., self.2 as f32 / 255.);
        let max = r.max(g).max(b);
        let d = max - r.min(g).min(b);
        let h = if d == 0. {
            0.
        } else if max == r {
            60. * ((g - b) / d).rem_euclid(6.)
        } else if max == g {
            60. * ((b - r) / d + 2.)
        } else {
            60. * ((r - g) / d + 4.)
        };
        (h, if max == 0. { 0. } else { d / max }, max)
    }

    pub fn de_hsv(h: f32, s: f32, v: f32) -> Color {
        let f = |n: f32| {
            let k = (n + h / 60.).rem_euclid(6.);
            let c = v - v * s * k.min(4. - k).clamp(0., 1.);
            (c * 255.).round() as u8
        };
        Color(f(5.), f(3.), f(1.))
    }

    pub fn mezcla(self, otro: Color, t: f32) -> Color {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Color(m(self.0, otro.0), m(self.1, otro.1), m(self.2, otro.2))
    }

    pub fn luz(self) -> f32 {
        (0.299 * self.0 as f32 + 0.587 * self.1 as f32 + 0.114 * self.2 as f32) / 255.
    }

    pub fn contraste(self) -> Color {
        if self.luz() > 0.58 { Color(24, 26, 32) } else { Color(245, 246, 250) }
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        Color::leer(&t).ok_or_else(|| D::Error::custom(format!("color no válido: «{t}» (usa #RRGGBB)")))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_hexadecimal() {
        assert_eq!(Color::leer("#1A2b3C"), Some(Color(0x1a, 0x2b, 0x3c)));
        assert_eq!(Color::leer("fff"), Some(Color::BLANCO));
        for malo in ["", "#12", "#GGGGGG", "+12345", "ñandú1"] {
            assert_eq!(Color::leer(malo), None, "{malo}");
        }
    }

    #[test]
    fn hsv_ida_y_vuelta() {
        for c in [Color(200, 30, 90), Color(10, 250, 120), Color(12, 40, 255), Color(128, 128, 128), Color::NEGRO] {
            let (h, s, v) = c.hsv();
            assert_eq!(Color::de_hsv(h, s, v), c);
        }
    }
}
