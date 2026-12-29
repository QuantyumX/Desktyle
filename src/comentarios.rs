//! Feedback form: builds the request a Google Form expects.

#[cfg(not(feature = "wine"))]
pub const BUZON: &str = "https://docs.google.com/forms/d/e/1FAIpQLSdluVp7PVVnmANBLNsuhF3AJMY2bkRgpHLxfaUZIygn9QlU1Q/formResponse";
#[cfg(not(feature = "wine"))]
pub const PREGUNTA: &str = "entry.1478669867";

#[cfg(feature = "wine")]
pub const BUZON: &str = "http://127.0.0.1:8099/formResponse";
#[cfg(feature = "wine")]
pub const PREGUNTA: &str = "entry.1";

pub const MAXIMO: usize = 4000;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Estado {
    #[default]
    Nada,
    Enviando,
    Enviado,
    Fallo,
}

#[derive(Default)]
pub struct Comentario {
    pub texto: String,
    pub estado: Estado,
}

pub fn hay_buzon() -> bool {
    !BUZON.is_empty() && !PREGUNTA.is_empty()
}

pub fn cuerpo(pregunta: &str, texto: &str, version: &str) -> String {
    let texto: String = texto.trim().chars().take(MAXIMO).collect();
    format!("{pregunta}={}", codificar(&format!("{texto}\n\nDesktyle {version}")))
}

fn codificar(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

const CON_PREGUNTAS: &[u8] = b"data-params=";

pub fn recibido(codigo: u32, pagina: &[u8]) -> bool {
    codigo == 200 && !pagina.windows(CON_PREGUNTAS.len()).any(|v| v == CON_PREGUNTAS)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_manda_solo_lo_escrito_y_la_version() {
        assert_eq!(cuerpo("entry.7", "  Más & menos\n50% ", "0.0.1"), "entry.7=M%C3%A1s%20%26%20menos%0A50%25%0A%0ADesktyle%200.0.1");
        let largo = cuerpo("e", &"a".repeat(MAXIMO + 50), "1");
        assert_eq!(largo.matches('a').count(), MAXIMO);
    }

    #[test]
    fn solo_vale_si_lo_acepta() {
        assert!(recibido(200, b"<div>Se ha registrado tu respuesta</div>"));
        assert!(!recibido(200, b"<div role=\"listitem\"><div data-params=\"%.@.[1]\">"));
        for codigo in [302, 400, 401, 404, 500] {
            assert!(!recibido(codigo, b""));
        }
    }
}
