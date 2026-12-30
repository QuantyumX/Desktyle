//! Which media sessions count, and players that don't tell Windows what they play.

#![cfg_attr(feature = "wine", allow(dead_code))]

use std::collections::BTreeMap;
use std::sync::Mutex;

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

/// Voice messages and calls are not music.
const CHARLAS: [&str; 10] = ["whatsapp", "telegram", "messenger", "signal", "discord", "msteams", "microsoftteams", "slack", "skype", "zoom.us"];
const CHARLAS_WEB: [&str; 5] = ["whatsapp", "telegram", "messenger", "discord", "teams.microsoft"];

fn alguna(v: &[&str], t: &str) -> bool {
    v.iter().any(|c| t.contains(c))
}

fn navegador(id: &str) -> Option<Procesos> {
    NAVEGADORES.iter().find(|(n, _)| id.contains(n)).map(|(_, p)| *p).or_else(|| id.contains("mozilla").then_some(&["firefox"][..]))
}

/// Which programs make the sound of a session. None if its name doesn't tell.
pub fn procesos(id: &str) -> Option<Procesos> {
    let id = id.to_lowercase();
    if id.contains("webview") || alguna(&CHARLAS, &id) {
        return None;
    }
    if id.contains("spotify") {
        return Some(&["spotify"]);
    }
    if id.contains("youtube") || id.contains("ytmd") {
        return Some(&["msedge", "chrome", "brave", "youtube", "ytmd"]);
    }
    navegador(&id).or_else(|| {
        let n = id.rsplit(['\\', '/']).next()?.strip_suffix(".exe")?;
        (!n.is_empty()).then(|| guardado(n))
    })
}

/// One small entry per player, kept until the program ends.
fn guardado(n: &str) -> Procesos {
    static NOMBRES: Mutex<BTreeMap<String, Procesos>> = Mutex::new(BTreeMap::new());
    let mut v = NOMBRES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = v.get(n) {
        return p;
    }
    let p: Procesos = Box::leak(vec![&*Box::leak(n.to_string().into_boxed_str())].into_boxed_slice());
    v.insert(n.into(), p);
    p
}

fn sin_exe(programa: &str) -> String {
    let n = programa.rsplit(['\\', '/']).next().unwrap_or(programa).to_lowercase();
    n.strip_suffix(".exe").map(String::from).unwrap_or(n)
}

pub fn es_de(p: Procesos, programa: &str) -> bool {
    let n = sin_exe(programa);
    p.iter().any(|q| n == *q || matches!(*q, "youtube" | "ytmd") && n.contains(q))
}

/// Any program counts, except chats. In a browser, a chat is known by its page.
pub fn cuenta(id: &str, titulo: &str, artista: &str) -> bool {
    let id = id.to_lowercase();
    if id.is_empty() || alguna(&CHARLAS, &id) {
        return false;
    }
    if id.contains("spotify") || id.contains("youtube") {
        return true;
    }
    let (titulo, a) = (titulo.trim().to_lowercase(), artista.trim().to_lowercase());
    let direccion = !a.contains(' ') && a.contains('.') && !a.ends_with('.');
    if !a.is_empty() && !direccion {
        return !alguna(&["whatsapp", "telegram"], &a);
    }
    // The desktop WhatsApp plays its voice messages through WebView, without an author.
    if id.contains("webview") {
        return false;
    }
    navegador(&id).is_none() || !alguna(&CHARLAS_WEB, &a) && !alguna(&CHARLAS_WEB, &titulo)
}

/// Players that may not use the Windows media controls, and how they sign their window title.
const SUELTOS: [(&str, &[&str]); 18] = [
    ("vlc", &["vlc"]),
    ("metrolist", &["metrolist"]),
    ("mpv", &["mpv"]),
    ("mpvnet", &["mpv"]),
    ("mpc-hc64", &["mpc-hc", "media player classic"]),
    ("mpc-hc", &["mpc-hc", "media player classic"]),
    ("mpc-be64", &["mpc-be"]),
    ("mpc-be", &["mpc-be"]),
    ("potplayermini64", &["potplayer"]),
    ("potplayer64", &["potplayer"]),
    ("potplayermini", &["potplayer"]),
    ("winamp", &["winamp"]),
    ("aimp", &["aimp"]),
    ("musicbee", &["musicbee"]),
    ("smplayer", &["smplayer"]),
    ("kmplayer64", &["kmplayer"]),
    ("gom64", &["gom player"]),
    ("wmplayer", &["windows media"]),
];

const ARCHIVOS: [&str; 20] = ["mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "wma", "aiff", "mp4", "mkv", "avi", "mov", "webm", "wmv", "m4v", "mpg", "mpeg", "ts", "flv"];

pub fn suelto(programa: &str) -> Option<Procesos> {
    let n = sin_exe(programa);
    SUELTOS.iter().any(|s| s.0 == n).then(|| guardado(&n))
}

/// Title and artist from the window title. None when the player has nothing open.
pub fn de_la_ventana(programa: &str, ventana: &str) -> Option<(String, String)> {
    let n = sin_exe(programa);
    let marcas = SUELTOS.iter().find(|s| s.0 == n)?.1;
    // Winamp puts the number in the list first.
    let ventana = ventana.split_once(". ").filter(|(a, _)| n == "winamp" && a.bytes().all(|b| b.is_ascii_digit())).map_or(ventana, |(_, b)| b);
    let mut trozos: Vec<&str> = ventana.split(" - ").map(str::trim).collect();
    while trozos.last().is_some_and(|x| x.is_empty() || alguna(marcas, &x.to_lowercase())) {
        trozos.pop();
    }
    let sin_tipo = |t: &str| match t.rsplit_once('.') {
        Some((a, b)) if !a.is_empty() && ARCHIVOS.contains(&b.to_lowercase().as_str()) => a.trim().to_string(),
        _ => t.to_string(),
    };
    match trozos.as_slice() {
        [] => None,
        [uno] => Some((sin_tipo(uno), String::new())),
        [artista, resto @ ..] => Some((sin_tipo(&resto.join(" - ")), artista.to_string())),
    }
}

/// Players of music, not of any video. The first is YouTube Music installed from a browser.
const DE_MUSICA: [&str; 27] = [
    "_crx_cinhimbnkk", "music.youtube", "youtube-music", "youtubemusic", "youtube music", "ytmd", "spotify", "metrolist", "applemusic", "itunes", "tidal", "deezer", "qobuz", "amazonmusic", "amazon music",
    "soundcloud", "zunemusic", "foobar2000", "musicbee", "aimp", "winamp", "dopamine", "strawberry", "clementine", "harmonoid", "nuclear", "plexamp",
];

/// Browsers don't say which page it is, but only music pages give the album.
pub fn es_musica(id: &str, album: &str) -> bool {
    alguna(&DE_MUSICA, &id.to_lowercase()) || !album.trim().is_empty()
}

/// Players of both things show the file they have open.
pub fn suelto_de_musica(programa: &str, ventana: &str) -> bool {
    let v = ventana.to_lowercase();
    es_musica(&sin_exe(programa), "") || ARCHIVOS[..9].iter().any(|x| v.contains(&format!(".{x}")))
}

#[derive(Clone, Debug, Default)]
pub struct Candidata {
    pub id: String,
    pub titulo: String,
    pub artista: String,
    pub musica: bool,
    pub sonando: bool,
    pub actual: bool,
}

impl Candidata {
    pub fn cuenta(&self) -> bool {
        cuenta(&self.id, &self.titulo, &self.artista)
    }
}

/// Music goes before any video, even paused. The video shows when there is no music open.
pub fn elegir(v: &[Candidata], previa: &(String, String)) -> Option<usize> {
    let puntos = |c: &Candidata| (c.musica, c.sonando, c.id == previa.0, c.id == previa.0 && c.titulo == previa.1, c.actual);
    (0..v.len()).rev().filter(|i| v[*i].cuenta()).max_by_key(|i| puntos(&v[*i]))
}

/// Each browser reports a single session, so a song may play without being listed.
pub fn tapada(v: &[Candidata], previa: &(String, String)) -> bool {
    v.iter().any(|c| c.id == previa.0 && c.sonando && !c.cuenta())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const WHATSAPP: &str = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";

    fn c(id: &str, titulo: &str, artista: &str, sonando: bool, actual: bool) -> Candidata {
        Candidata { musica: es_musica(id, ""), id: id.into(), titulo: titulo.into(), artista: artista.into(), sonando, actual }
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
        assert_eq!(procesos("AIMP.exe"), Some(&["aimp"][..]));
        assert_eq!(procesos(r"C:\Program Files\foobar2000\foobar2000.exe"), Some(&["foobar2000"][..]));
    }

    #[test]
    fn cuenta_cualquier_reproductor() {
        for id in ["Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "vlc.exe", "Metrolist.exe", "com.metrolist.music", "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", "com.squirrel.TIDAL.TIDAL", "foobar2000.exe"] {
            assert!(cuenta(id, "Tema", "") && cuenta(id, "Tema", "Grupo"), "{id}");
        }
        for id in [WHATSAPP, "com.squirrel.Discord.Discord", "org.telegram.desktop", "MSTeams_8wekyb3d8bbwe!MSTeams", ""] {
            assert!(!cuenta(id, "Tema", "Grupo"), "{id}");
        }
        assert!(cuenta("Chrome", "Un directo", "twitch.tv") && cuenta("Chrome", "Una película", ""));
        assert!(cuenta("Chrome", "Cómo usar WhatsApp", "Un canal"), "un vídeo sobre WhatsApp sí cuenta");
        assert!(cuenta("MSEdgeWebView2", "Tema", "Grupo") && !cuenta("MSEdgeWebView2", "Audio", ""));
    }

    #[test]
    fn lee_el_titulo_de_la_ventana() {
        let v = |p: &str, t: &str| de_la_ventana(p, t).map(|(a, b)| format!("{a}|{b}"));
        assert_eq!(v(r"C:\X\vlc.exe", "Grupo - Tema.mp3 - Reproductor multimedia VLC").as_deref(), Some("Tema|Grupo"));
        assert_eq!(v("vlc.exe", "pelicula.mkv - VLC media player").as_deref(), Some("pelicula|"));
        assert_eq!(v("vlc.exe", "Reproductor multimedia VLC"), None);
        assert_eq!(v("mpv.exe", "Dr. House - mpv").as_deref(), Some("Dr. House|"));
        assert_eq!(v("vlc.exe", "A - B - C.flac - VLC media player").as_deref(), Some("B - C|A"));
        assert_eq!(v("winamp.exe", ""), None);
        assert_eq!(v("winamp.exe", "3. Grupo - Tema - Winamp [Paused]").as_deref(), Some("Tema|Grupo"));
        assert_eq!(v("juego.exe", "Algo"), None);
        assert!(suelto(r"C:\X\VLC.exe").is_some() && suelto("chrome.exe").is_none());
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
    fn la_musica_en_pausa_va_antes_que_un_video() {
        const YT_MUSIC: &str = "Chrome._crx_cinhimbnkkghhklpknlkffjgod";
        let v = [c("Chrome", "Un vídeo", "Un canal", true, true), c(YT_MUSIC, "Tema", "Grupo", false, false)];
        assert_eq!(elegir(&v, &previa("Chrome", "Un vídeo")), Some(1));
        assert_eq!(elegir(&v[..1], &previa(YT_MUSIC, "Tema")), Some(0), "sin música, el vídeo");
        let v = [v[0].clone(), v[1].clone(), c("Spotify.exe", "Otro", "X", true, false)];
        assert_eq!(elegir(&v, &previa(YT_MUSIC, "Tema")), Some(2), "de dos de música, la que suena");
        assert!(es_musica("Chrome", "Un disco") && !es_musica("Chrome", " ") && !es_musica("www.youtube.com-1234_x!App", ""));
        assert!(es_musica("Metrolist.Desktop", "") && es_musica("music.youtube.com-8BF5F2E6_x!App", ""));
        assert!(suelto_de_musica("vlc.exe", "Grupo - Tema.mp3 - VLC") && !suelto_de_musica("vlc.exe", "pelicula.mp4 - VLC") && suelto_de_musica("AIMP.exe", "Tema"));
    }

    #[test]
    fn entre_dos_canciones() {
        let v = [c("Spotify.exe", "A", "X", true, true), c("AIMP.exe", "B", "Y", true, false)];
        assert_eq!(elegir(&v, &previa("AIMP.exe", "B")), Some(1), "sigue la que estaba");
        let v = [c("Spotify.exe", "A", "X", true, false), c("AIMP.exe", "B", "Y", false, true)];
        assert_eq!(elegir(&v, &previa("AIMP.exe", "B")), Some(0), "gana la que suena");
        let v = [c("AIMP.exe", "B", "Y", false, false), c("Spotify.exe", "A", "X", false, true)];
        assert_eq!(elegir(&v, &previa("", "")), Some(1), "en pausa, la de Windows");
    }
}
