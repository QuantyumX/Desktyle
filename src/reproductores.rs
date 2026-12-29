//! Decides which media sessions count as music.

#![cfg_attr(feature = "wine", allow(dead_code))]

pub type Procesos = &'static [&'static str];

const NAVEGADORES: [(&str, Procesos); 7] = [
    ("msedge", &["msedge"]),
    ("chrome", &["chrome"]),
    ("brave", &["brave"]),
    ("opera", &["opera"]),
    ("vivaldi", &["vivaldi"]),
    ("firefox", &["firefox"]),
    ("308046b0af4a39cb", &["firefox"]),
];

pub fn procesos(id: &str) -> Option<Procesos> {
    let id = id.to_lowercase();
    if id.contains("webview") || id.contains("whatsapp") {
        return None;
    }
    if id.contains("spotify") {
        return Some(&["spotify"]);
    }
    if id.contains("youtube") || id.contains("ytmd") {
        return Some(&["msedge", "chrome", "brave", "youtube", "ytmd"]);
    }
    NAVEGADORES.iter().find(|(n, _)| id.contains(n)).map(|(_, p)| *p).or_else(|| id.contains("mozilla").then_some(&["firefox"][..]))
}

pub fn es_de(p: Procesos, programa: &str) -> bool {
    let n = programa.rsplit(['\\', '/']).next().unwrap_or(programa).to_lowercase();
    let n = n.strip_suffix(".exe").unwrap_or(&n);
    p.iter().any(|q| n == *q || matches!(*q, "youtube" | "ytmd") && n.contains(q))
}

/// YouTube always reports an author. WhatsApp Web audio doesn't.
pub fn cuenta(id: &str, artista: &str) -> bool {
    let Some(p) = procesos(id) else { return false };
    if p == ["spotify"] || id.to_lowercase().contains("youtube") {
        return true;
    }
    let a = artista.trim().to_lowercase();
    let direccion = !a.contains(' ') && [".com", ".net", ".org", ".tv", ".io", ".app", ".pe", ".es"].iter().any(|f| a.ends_with(f));
    !a.is_empty() && !direccion && !a.contains("whatsapp") && !a.contains("telegram")
}

#[derive(Clone, Debug, Default)]
pub struct Candidata {
    pub id: String,
    pub titulo: String,
    pub artista: String,
    pub sonando: bool,
    pub actual: bool,
}

pub fn elegir(v: &[Candidata], previa: &(String, String)) -> Option<usize> {
    let puntos = |c: &Candidata| (c.sonando, c.id == previa.0, c.id == previa.0 && c.titulo == previa.1, c.actual);
    (0..v.len()).rev().filter(|i| cuenta(&v[*i].id, &v[*i].artista)).max_by_key(|i| puntos(&v[*i]))
}

/// Each browser reports a single session, so a song may play without being listed.
pub fn tapada(v: &[Candidata], previa: &(String, String)) -> bool {
    v.iter().any(|c| c.id == previa.0 && c.sonando && !cuenta(&c.id, &c.artista))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const WHATSAPP: &str = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";

    fn c(id: &str, titulo: &str, artista: &str, sonando: bool, actual: bool) -> Candidata {
        Candidata { id: id.into(), titulo: titulo.into(), artista: artista.into(), sonando, actual }
    }

    fn previa(id: &str, titulo: &str) -> (String, String) {
        (id.into(), titulo.into())
    }

    #[test]
    fn reconoce_los_reproductores() {
        for id in ["Spotify.exe", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Chrome", "MSEdge", "Chrome._crx_cinhimbnkkaeohfgghhklpknlk", "308046B0AF4A39CB", "music.youtube.com-8BF5F2E6_x!App", "com.github.th-ch.youtube-music"] {
            assert!(procesos(id).is_some(), "{id}");
        }
        for id in [WHATSAPP, "MSEdgeWebView2", "web.whatsapp.com-1234_x!App", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", ""] {
            assert!(procesos(id).is_none(), "{id}");
        }
    }

    #[test]
    fn el_sonido_es_de_su_programa() {
        let chrome = procesos("Chrome").unwrap();
        assert!(es_de(chrome, r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
        assert!(!es_de(chrome, r"C:\X\WhatsApp.exe") && !es_de(procesos("MSEdge").unwrap(), r"C:\X\msedgewebview2.exe"));
        assert!(es_de(procesos("com.github.th-ch.youtube-music").unwrap(), r"C:\X\YouTube Music.exe"));
    }

    #[test]
    fn un_audio_de_whatsapp_no_quita_la_cancion() {
        let v = [c(WHATSAPP, "Mensaje de voz", "Ana", true, true), c("Chrome", "Tema", "Grupo", true, false)];
        assert_eq!(elegir(&v, &previa("Chrome", "Tema")), Some(1));
        assert_eq!(elegir(&v, &previa("", "")), Some(1));
        assert_eq!(elegir(&v[..1], &previa("", "")), None);
        let v = [v[0].clone(), c("Chrome", "Tema", "Grupo", false, false)];
        assert_eq!(elegir(&v, &previa("Chrome", "Tema")), Some(1));
    }

    #[test]
    fn whatsapp_web_en_el_mismo_navegador() {
        for a in ["", "web.whatsapp.com", "WhatsApp Web"] {
            let v = [c("Chrome", "(2) WhatsApp", a, true, true)];
            assert_eq!(elegir(&v, &previa("Chrome", "Tema")), None);
            assert!(tapada(&v, &previa("Chrome", "Tema")) && !tapada(&v, &previa("MSEdge", "Tema")));
        }
    }

    #[test]
    fn entre_dos_canciones() {
        let v = [c("Spotify.exe", "A", "X", true, true), c("Chrome", "B", "Y", true, false)];
        assert_eq!(elegir(&v, &previa("Chrome", "B")), Some(1), "sigue la que estaba");
        let v = [c("Spotify.exe", "A", "X", true, false), c("Chrome", "B", "Y", false, true)];
        assert_eq!(elegir(&v, &previa("Chrome", "B")), Some(0), "gana la que suena");
        let v = [c("Chrome", "B", "Y", false, false), c("Spotify.exe", "A", "X", false, true)];
        assert_eq!(elegir(&v, &previa("", "")), Some(1), "en pausa, la de Windows");
    }
}
