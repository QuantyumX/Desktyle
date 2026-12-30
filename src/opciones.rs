//! Windows settings and tools that the Start menu search also finds.

use crate::inicio::{casi, parecido_ya};
use crate::reglas::normalizar;
use std::collections::HashSet;

pub struct Opcion {
    es: &'static str,
    en: &'static str,
    /// Extra words that also find it, in both languages.
    claves: &'static str,
    pub signo: char,
    pub ruta: &'static str,
}

const fn o(es: &'static str, en: &'static str, claves: &'static str, signo: char, ruta: &'static str) -> Opcion {
    Opcion { es, en, claves, signo, ruta }
}

const AJUSTES: char = '\u{E713}';
const RED: char = '\u{E701}';
const PANTALLA: char = '\u{E7F4}';
const SONIDO: char = '\u{E767}';
const PINCEL: char = '\u{E771}';
const APPS: char = '\u{E71D}';
const ACTUALIZAR: char = '\u{E895}';
const DISCO: char = '\u{EDA2}';
const ENERGIA: char = '\u{E83F}';
const AVISOS: char = '\u{EA8F}';
const RATON: char = '\u{E962}';
const TECLADO: char = '\u{E765}';
const RELOJ: char = '\u{E775}';
const CUENTA: char = '\u{E77B}';
const CANDADO: char = '\u{E72E}';
const EQUIPO: char = '\u{E946}';
const ACCESO: char = '\u{E776}';
const HERRAMIENTA: char = '\u{E90F}';
const ESCUDO: char = '\u{EA18}';
const JUEGO: char = '\u{E7FC}';

pub const TODAS: &[Opcion] = &[
    o("Configuración de Windows", "Windows settings", "ajustes opciones settings", AJUSTES, "ms-settings:"),
    o("Estado de la red", "Network status", "internet conexion ethernet connection", RED, "ms-settings:network-status"),
    o("Wi-Fi", "Wi-Fi", "wifi internet inalambrica red wireless network", RED, "ms-settings:network-wifi"),
    o("Ethernet", "Ethernet", "red cable ip dns network", RED, "ms-settings:network-ethernet"),
    o("VPN", "VPN", "red privada network private", RED, "ms-settings:network-vpn"),
    o("Proxy", "Proxy", "red servidor network server", RED, "ms-settings:network-proxy"),
    o("Zona con cobertura inalámbrica", "Mobile hotspot", "compartir internet hotspot punto de acceso wifi share", RED, "ms-settings:network-mobilehotspot"),
    o("Modo avión", "Airplane mode", "vuelo flight", '\u{E709}', "ms-settings:network-airplanemode"),
    o("Bluetooth", "Bluetooth", "dispositivos auriculares emparejar devices headphones pair", '\u{E702}', "ms-settings:bluetooth"),
    o("Impresoras y escáneres", "Printers & scanners", "imprimir escanear print scan", '\u{E749}', "ms-settings:printers"),
    o("Ratón", "Mouse", "mouse puntero velocidad rueda pointer speed scroll", RATON, "ms-settings:mousetouchpad"),
    o("Panel táctil", "Touchpad", "gestos trackpad gestures", RATON, "ms-settings:devices-touchpad"),
    o("Escritura", "Typing", "teclado autocorreccion keyboard autocorrect", TECLADO, "ms-settings:typing"),
    o("Reproducción automática", "AutoPlay", "usb memoria drive", HERRAMIENTA, "ms-settings:autoplay"),
    o("USB", "USB", "dispositivos devices", HERRAMIENTA, "ms-settings:usb"),
    o("Pantalla", "Display", "resolucion escala brillo monitor resolution scale brightness", PANTALLA, "ms-settings:display"),
    o("Pantalla avanzada", "Advanced display", "hercios hz frecuencia actualizacion refresh rate", PANTALLA, "ms-settings:display-advanced"),
    o("Gráficos", "Graphics", "gpu tarjeta grafica video rendimiento card performance", PANTALLA, "ms-settings:display-advancedgraphics"),
    o("Luz nocturna", "Night light", "azul calido blue warm", '\u{E708}', "ms-settings:nightlight"),
    o("Proyectar en este equipo", "Projecting to this PC", "pantalla inalambrica miracast wireless display", PANTALLA, "ms-settings:project"),
    o("Sonido", "Sound", "audio volumen altavoces microfono volume speakers microphone", SONIDO, "ms-settings:sound"),
    o("Mezclador de volumen", "Volume mixer", "audio aplicaciones sonido apps sound", SONIDO, "ms-settings:apps-volume"),
    o("Notificaciones", "Notifications", "avisos alertas alerts", AVISOS, "ms-settings:notifications"),
    o("No molestar", "Do not disturb", "concentracion silencio focus quiet", AVISOS, "ms-settings:quiethours"),
    o("Energía y suspensión", "Power & sleep", "apagar pantalla hibernar suspender hibernate battery", ENERGIA, "ms-settings:powersleep"),
    o("Batería", "Battery", "ahorro energia saver power", ENERGIA, "ms-settings:batterysaver"),
    o("Almacenamiento", "Storage", "disco espacio limpiar sensor disk space clean", DISCO, "ms-settings:storagesense"),
    o("Discos y volúmenes", "Disks & volumes", "particiones partitions drives", DISCO, "ms-settings:disksandvolumes"),
    o("Multitarea", "Multitasking", "ventanas acoplar escritorios snap windows desktops", HERRAMIENTA, "ms-settings:multitasking"),
    o("Portapapeles", "Clipboard", "copiar pegar historial copy paste history", '\u{E77F}', "ms-settings:clipboard"),
    o("Escritorio remoto", "Remote Desktop", "rdp conexion remota connection", PANTALLA, "ms-settings:remotedesktop"),
    o("Activación", "Activation", "licencia clave producto license key", EQUIPO, "ms-settings:activation"),
    o("Solucionar problemas", "Troubleshoot", "reparar errores fix problems", HERRAMIENTA, "ms-settings:troubleshoot"),
    o("Recuperación", "Recovery", "restablecer pc formatear reset", ACTUALIZAR, "ms-settings:recovery"),
    o("Acerca de este equipo", "About this PC", "especificaciones nombre ram procesador version specs name processor", EQUIPO, "ms-settings:about"),
    o("Personalización", "Personalization", "aspecto appearance", PINCEL, "ms-settings:personalization"),
    o("Fondo de pantalla", "Background", "escritorio imagen wallpaper desktop", PINCEL, "ms-settings:personalization-background"),
    o("Colores", "Colors", "modo oscuro claro enfasis dark light accent transparencia", PINCEL, "ms-settings:colors"),
    o("Temas", "Themes", "iconos escritorio cursores icons cursors", PINCEL, "ms-settings:themes"),
    o("Pantalla de bloqueo", "Lock screen", "bloquear imagen inicio sesion picture sign in", CANDADO, "ms-settings:lockscreen"),
    o("Inicio", "Start", "menu recomendado recommended", PINCEL, "ms-settings:personalization-start"),
    o("Barra de tareas", "Taskbar", "iconos bandeja icons tray", PINCEL, "ms-settings:taskbar"),
    o("Fuentes", "Fonts", "letras tipografia typeface", '\u{E8D2}', "ms-settings:fonts"),
    o("Aplicaciones instaladas", "Installed apps", "agregar o quitar programas desinstalar eliminar borrar add or remove programs uninstall delete", APPS, "ms-settings:appsfeatures"),
    o("Aplicaciones predeterminadas", "Default apps", "navegador abrir con browser open with", APPS, "ms-settings:defaultapps"),
    o("Aplicaciones de inicio", "Startup apps", "arranque encender boot", APPS, "ms-settings:startupapps"),
    o("Características opcionales", "Optional features", "caracteristicas windows componentes components", APPS, "ms-settings:optionalfeatures"),
    o("Tu cuenta", "Your info", "usuario foto perfil user picture profile account", CUENTA, "ms-settings:yourinfo"),
    o("Opciones de inicio de sesión", "Sign-in options", "contraseña contrasena pin huella hello password fingerprint", CANDADO, "ms-settings:signinoptions"),
    o("Correo y cuentas", "Email & accounts", "agregar cuenta add account mail", CUENTA, "ms-settings:emailandaccounts"),
    o("Otros usuarios", "Other users", "agregar usuario familia add user family", CUENTA, "ms-settings:otherusers"),
    o("Copia de seguridad", "Windows backup", "respaldo onedrive sincronizar sync", ACTUALIZAR, "ms-settings:backup"),
    o("Fecha y hora", "Date & time", "reloj zona horaria clock time zone", RELOJ, "ms-settings:dateandtime"),
    o("Idioma y región", "Language & region", "teclado idiomas formato keyboard languages format", RELOJ, "ms-settings:regionlanguage"),
    o("Modo de juego", "Game Mode", "juegos rendimiento games performance", JUEGO, "ms-settings:gaming-gamemode"),
    o("Barra de juegos", "Game Bar", "xbox juegos games", JUEGO, "ms-settings:gaming-gamebar"),
    o("Capturas de juegos", "Game captures", "grabar video clips record", JUEGO, "ms-settings:gaming-gamedvr"),
    o("Tamaño del texto", "Text size", "letra grande accesibilidad accessibility bigger", ACCESO, "ms-settings:easeofaccess-display"),
    o("Efectos visuales", "Visual effects", "animaciones transparencia accesibilidad animations transparency accessibility", ACCESO, "ms-settings:easeofaccess-visualeffects"),
    o("Tamaño y color del puntero", "Mouse pointer size", "cursor raton accesibilidad accessibility color", ACCESO, "ms-settings:easeofaccess-mousepointer"),
    o("Lupa", "Magnifier", "zoom ampliar accesibilidad accessibility", ACCESO, "ms-settings:easeofaccess-magnifier"),
    o("Filtros de color", "Color filters", "daltonismo grises accesibilidad accessibility blind grayscale", ACCESO, "ms-settings:easeofaccess-colorfilter"),
    o("Contraste", "Contrast themes", "alto contraste accesibilidad accessibility high", ACCESO, "ms-settings:easeofaccess-highcontrast"),
    o("Narrador", "Narrator", "voz leer accesibilidad accessibility voice read", ACCESO, "ms-settings:easeofaccess-narrator"),
    o("Teclas especiales", "Accessibility keyboard", "teclado filtro accesibilidad sticky keys filter", ACCESO, "ms-settings:easeofaccess-keyboard"),
    o("Privacidad", "Privacy", "permisos datos permissions data", CANDADO, "ms-settings:privacy"),
    o("Permiso de la cámara", "Camera access", "privacidad webcam privacy", CANDADO, "ms-settings:privacy-webcam"),
    o("Permiso del micrófono", "Microphone access", "privacidad privacy mic", CANDADO, "ms-settings:privacy-microphone"),
    o("Ubicación", "Location", "privacidad gps privacy", CANDADO, "ms-settings:privacy-location"),
    o("Windows Update", "Windows Update", "actualizaciones actualizar parches updates patches", ACTUALIZAR, "ms-settings:windowsupdate"),
    o("Historial de actualizaciones", "Update history", "desinstalar actualizacion uninstall", ACTUALIZAR, "ms-settings:windowsupdate-history"),
    o("Seguridad de Windows", "Windows Security", "antivirus defender firewall virus", ESCUDO, "ms-settings:windowsdefender"),
    o("Protección antivirus y contra amenazas", "Virus & threat protection", "defender analizar scan malware", ESCUDO, "windowsdefender://threat"),
    o("Protección contra ransomware", "Ransomware protection", "carpetas controladas controlled folder access", ESCUDO, "windowsdefender://ransomwareprotection"),
    o("Firewall y protección de red", "Firewall & network protection", "cortafuegos", ESCUDO, "windowsdefender://network"),
    o("Control de aplicaciones y navegador", "App & browser control", "smartscreen", ESCUDO, "windowsdefender://appbrowser"),
    o("Seguridad del dispositivo", "Device security", "tpm aislamiento nucleo core isolation arranque seguro secure boot", ESCUDO, "windowsdefender://devicesecurity"),
    o("Rendimiento y estado del dispositivo", "Device performance & health", "salud", ESCUDO, "windowsdefender://perfhealth"),
    o("Para desarrolladores", "For developers", "programadores developer mode", HERRAMIENTA, "ms-settings:developers"),
    o("Encontrar mi dispositivo", "Find my device", "perdido robado lost stolen", EQUIPO, "ms-settings:findmydevice"),
    o("Activar o desactivar características de Windows", "Turn Windows features on or off", "hyper-v wsl net framework componentes opcionales", APPS, "optionalfeatures.exe"),
    o("Panel de control", "Control Panel", "clasico classic", HERRAMIENTA, "control.exe"),
    o("Administrador de tareas", "Task Manager", "procesos rendimiento processes performance", HERRAMIENTA, "taskmgr.exe"),
    o("Administrador de dispositivos", "Device Manager", "controladores drivers hardware", HERRAMIENTA, "devmgmt.msc"),
    o("Administración de discos", "Disk Management", "particiones formatear partitions format", DISCO, "diskmgmt.msc"),
    o("Liberador de espacio en disco", "Disk Cleanup", "limpiar temporales clean temporary", DISCO, "cleanmgr.exe"),
    o("Desfragmentar y optimizar unidades", "Defragment and optimize drives", "disco ssd trim disk", DISCO, "dfrgui.exe"),
    o("Servicios", "Services", "administrar manage", HERRAMIENTA, "services.msc"),
    o("Opciones de indización", "Indexing options", "buscador indice search index", HERRAMIENTA, "Microsoft.IndexingOptions"),
    o("Programador de tareas", "Task Scheduler", "automatizar automate", HERRAMIENTA, "taskschd.msc"),
    o("Visor de eventos", "Event Viewer", "registros errores logs errors", HERRAMIENTA, "eventvwr.msc"),
    o("Editor del Registro", "Registry Editor", "regedit", HERRAMIENTA, "regedit.exe"),
    o("Información del sistema", "System Information", "msinfo hardware especificaciones specs", EQUIPO, "msinfo32.exe"),
    o("Conexiones de red", "Network connections", "adaptador adapter ncpa", RED, "ncpa.cpl"),
    o("Firewall de Windows", "Windows Firewall", "cortafuegos puertos ports", ESCUDO, "firewall.cpl"),
    o("Opciones de energía", "Power options", "plan rendimiento tapa performance lid", ENERGIA, "powercfg.cpl"),
    o("Propiedades del ratón", "Mouse properties", "puntero cursor doble clic pointer double click", RATON, "main.cpl"),
    o("Dispositivos de sonido", "Sound devices", "grabacion reproduccion recording playback", SONIDO, "mmsys.cpl"),
    o("Opciones de rendimiento", "Performance options", "efectos visuales memoria virtual visual effects memory", EQUIPO, "SystemPropertiesPerformance.exe"),
    o("Variables de entorno", "Environment variables", "path propiedades sistema avanzada system properties advanced", EQUIPO, "SystemPropertiesAdvanced.exe"),
    o("Crear un punto de restauración", "Create a restore point", "restaurar sistema proteccion system protection", ACTUALIZAR, "SystemPropertiesProtection.exe"),
    o("Configuración del sistema", "System Configuration", "msconfig arranque boot", HERRAMIENTA, "msconfig.exe"),
];

pub const CUANTAS: usize = 24;

/// One entry of the list that Windows' own search uses.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Extra {
    pub nombre: String,
    pub claves: String,
    pub ruta: String,
}

/// Verbs and nouns people type in the other language.
const IGUALES: &[(&str, &str)] = &[
    ("uninstall", "desinstalar"),
    ("install", "instalar"),
    ("add", "agregar"),
    ("remove", "quitar"),
    ("delete", "eliminar"),
    ("change", "cambiar"),
    ("password", "contraseña"),
    ("screen", "pantalla"),
    ("sound", "sonido"),
    ("mouse", "raton"),
    ("keyboard", "teclado"),
    ("network", "red"),
    ("printer", "impresora"),
    ("update", "actualizar"),
];

fn todas(busca: &str, donde: &[&str]) -> bool {
    busca.split_whitespace().all(|b| donde.iter().any(|d| d.split(|c: char| !c.is_alphanumeric()).any(|p| p.starts_with(b))))
}

/// Swaps each misspelled word for the closest one that exists.
fn corregir(busca: &str, nombres: &[String]) -> String {
    let suyas: Vec<String> = TODAS.iter().map(|o| normalizar(&format!("{} {} {}", o.es, o.en, o.claves))).collect();
    let palabras = || suyas.iter().chain(nombres).flat_map(|n| n.split(|c: char| !c.is_alphanumeric()));
    let una = |b: &str| if palabras().any(|p| p.starts_with(b)) { b.to_string() } else { palabras().find(|p| casi(b, p)).unwrap_or(b).to_string() };
    busca.split_whitespace().map(una).collect::<Vec<_>>().join(" ")
}

/// «change background» also has to find «Background».
fn sin_verbos(busca: &str) -> String {
    const SOBRAN: [&str; 12] = ["cambiar", "configurar", "configuracion", "ajustes", "opciones", "de", "del", "el", "la", "change", "settings", "the"];
    busca.split_whitespace().filter(|p| !SOBRAN.contains(p)).collect::<Vec<_>>().join(" ")
}

fn por_nombre(nombre: &str, busca: &str) -> Option<u8> {
    match parecido_ya(nombre, busca)? {
        5 => Some(100),
        4 => Some(90),
        3 => Some(80),
        2 => Some(55),
        _ if todas(busca, &[nombre]) => Some(70),
        _ => (busca.chars().count() > 3).then_some(40),
    }
}

fn por_claves(nombre: &str, claves: &str, busca: &str) -> Option<u8> {
    let frases = || claves.split(';').map(str::trim);
    if frases().any(|f| f == busca) {
        return Some(60);
    }
    if frases().any(|f| f.starts_with(busca)) {
        return Some(50);
    }
    todas(busca, &[nombre, claves]).then_some(35)
}

fn propia(o: &Opcion, busca: &str, ingles: bool) -> Option<u8> {
    let (suyo, otro) = (normalizar(o.nombre(ingles)), normalizar(o.nombre(!ingles)));
    let c = todas(busca, &[&normalizar(o.claves), &suyo]).then_some(62);
    por_nombre(&suyo, busca).max(c).max(por_nombre(&otro, busca).map(|n| n.min(60))).map(|n| n + 3)
}

/// Places in `TODAS`, and after them places in `mas`, best first.
pub fn buscar(texto: &str, ingles: bool, mas: &[Extra]) -> Vec<usize> {
    let busca = normalizar(texto.trim());
    if busca.chars().count() < 2 {
        return vec![];
    }
    let nombres: Vec<String> = mas.iter().map(|e| normalizar(&e.nombre)).collect();
    let ver = |b: &str, resta: u8, v: &mut Vec<(u8, usize)>| {
        v.extend(TODAS.iter().enumerate().filter_map(|(i, o)| Some((propia(o, b, ingles)? - resta, i))));
        v.extend(mas.iter().zip(&nombres).enumerate().filter_map(|(i, (e, n))| {
            let p = por_nombre(n, b).filter(|p| *p != 55).max(por_claves(n, &e.claves, b))?;
            Some((p - resta, TODAS.len() + i))
        }));
    };
    let mut v = vec![];
    ver(&busca, 0, &mut v);
    let mas_ideas = |busca: &str, resta: u8, v: &mut Vec<(u8, usize)>| {
        if let Some(otra) = en_el_otro(busca) {
            ver(&otra, resta + 20, v);
        }
        let corta = sin_verbos(busca);
        if corta != busca && corta.chars().count() > 1 {
            ver(&corta, resta + 15, v);
        }
    };
    mas_ideas(&busca, 0, &mut v);
    if v.is_empty() {
        for otra in [corregir(&busca, &nombres), busca.replace(' ', "")] {
            if v.is_empty() && otra != busca {
                ver(&otra, 0, &mut v);
                mas_ideas(&otra, 0, &mut v);
            }
        }
    }
    let largo = |i: usize| una(i, ingles, mas).0.chars().count();
    v.sort_by_cached_key(|(p, i)| (std::cmp::Reverse(*p), largo(*i), *i));
    let mut vistos = HashSet::new();
    v.retain(|(_, i)| {
        let (nombre, _, ruta) = una(*i, ingles, mas);
        vistos.insert(normalizar(nombre)) && (!ruta.contains("&target=") || vistos.insert(ruta.into()))
    });
    v.into_iter().take(CUANTAS).map(|x| x.1).collect()
}

fn en_el_otro(busca: &str) -> Option<String> {
    let una = |b: &str| {
        let par = IGUALES.iter().find(|(a, c)| b.chars().count() > 2 && (a.starts_with(b) && a.len() < b.len() + 3 || c.starts_with(b) && c.len() < b.len() + 3));
        par.map_or(b.to_string(), |(a, c)| if a.starts_with(b) { c } else { a }.to_string())
    };
    let r = busca.split_whitespace().map(una).collect::<Vec<_>>().join(" ");
    (r != busca).then(|| normalizar(&r))
}

/// Name, sign and how to open it.
pub fn una(i: usize, ingles: bool, mas: &[Extra]) -> (&str, char, &str) {
    if let Some(o) = TODAS.get(i) {
        return (o.nombre(ingles), o.signo, o.ruta);
    }
    mas.get(i - TODAS.len()).map_or(("", AJUSTES, ""), |e| (&e.nombre, signo(&e.ruta), &e.ruta))
}

fn signo(ruta: &str) -> char {
    const DE: &[(&str, char)] = &[
        ("EaseOfAccess", ACCESO),
        ("Privacy", CANDADO),
        ("Network", RED),
        ("Display", PANTALLA),
        ("Audio", SONIDO),
        ("Bluetooth", '\u{E702}'),
        ("Printers", '\u{E749}'),
        ("Keyboard", TECLADO),
        ("Devices", RATON),
        ("Power", ENERGIA),
        ("Storage", DISCO),
        ("Notifications", AVISOS),
        ("TimeRegion", RELOJ),
        ("Security", ESCUDO),
        ("SignIn", CANDADO),
        ("Account", CUENTA),
        ("Users", CUENTA),
        ("Game", JUEGO),
        ("Gaming", JUEGO),
        ("Restore", ACTUALIZAR),
        ("Apps", APPS),
        ("Fonts", '\u{E8D2}'),
        ("About", EQUIPO),
        ("Taskbar", PINCEL),
        ("Start", PINCEL),
        ("Colors", PINCEL),
        ("Themes", PINCEL),
        ("Background", PINCEL),
        ("LockScreen", CANDADO),
        ("Personal", PINCEL),
    ];
    let Some(p) = ruta.strip_prefix("page=") else { return HERRAMIENTA };
    let p = p.split('&').next().unwrap_or(p);
    DE.iter().find(|(q, _)| p.contains(q)).map_or(AJUSTES, |x| x.1)
}

/// Settings of hardware or services that most PCs lack: Recall, Cloud PC, DirectAccess, cellular.
const SOBRAN: [&str; 4] = ["SettingsPageA9", "SettingsPageCloudPC", "SettingsPageNetworkDirectAccess", "SettingsPageNetworkMobileBroadband"];

fn entre<'a>(t: &'a str, abre: &str) -> Option<&'a str> {
    let i = t.find(abre)? + abre.len();
    Some(t[i..i + t[i..].find("</")?].trim())
}

/// One of Windows' lists of settings. Names and words come out as references, still to be resolved.
pub fn leer_lista(t: &str) -> Vec<(String, Extra)> {
    let mut v = vec![];
    for x in t.split("<SearchableContent").skip(1) {
        let de = |q: &str| entre(x, &format!("<{q}>")).filter(|s| !s.is_empty());
        let nodo = |q: &str| entre(x, &format!("<Node Type=\"{q}\">")).filter(|s| !s.is_empty());
        let cabeza = &x[..x.find('>').unwrap_or(0)];
        if cabeza.contains("IncludeWithFeature") && !cabeza.contains("ActionWords") && !cabeza.contains("KeywordsCleanup") {
            continue;
        }
        let pagina = nodo("Page").or(de("PageID")).filter(|p| p.starts_with("SettingsPage"));
        let ruta = match (pagina, de("DeepLink")) {
            (Some(p), _) if SOBRAN.contains(&p) => continue,
            (Some(p), _) => nodo("Setting").or(de("SettingID")).map_or(format!("page={p}"), |s| format!("page={p}&target={s}")),
            (None, Some(d)) if !x.contains("<Condition>") && !d.contains("msdt.exe") && (d.starts_with("Microsoft.") || d.starts_with('%') || d.starts_with("shell:")) => d.into(),
            _ => continue,
        };
        let (Some(archivo), Some(nombre)) = (de("Filename"), de("Description")) else { continue };
        let claves = de("HighKeywords").or(de("Keywords")).unwrap_or_default();
        let ruta = ruta.replace("&amp;", "&");
        v.push((archivo.into(), Extra { nombre: nombre.into(), claves: claves.into(), ruta }));
    }
    v
}

const QUITAR: &str = "page=SettingsPageInstalledApps";

/// Joins entries with the same name, and leaves the words ready to compare.
pub fn juntar(v: Vec<Extra>) -> Vec<Extra> {
    let mut r: Vec<Extra> = vec![];
    let mut donde = std::collections::HashMap::new();
    for e in v {
        let limpio = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        let (nombre, claves) = (limpio(&e.nombre), normalizar(&limpio(&e.claves)));
        if nombre.is_empty() || nombre.starts_with('@') || claves.starts_with('@') {
            continue;
        }
        let i = *donde.entry(normalizar(&nombre)).or_insert_with(|| {
            r.push(Extra { nombre, claves: String::new(), ruta: e.ruta });
            r.len() - 1
        });
        let suyas = if r[i].ruta.starts_with(QUITAR) { ";uninstall;add or remove programs;remove programs" } else { "" };
        for c in (claves + suyas).split(';').map(str::trim).filter(|c| !c.is_empty()) {
            if !r[i].claves.split(';').any(|x| x == c) {
                if !r[i].claves.is_empty() {
                    r[i].claves.push(';');
                }
                r[i].claves.push_str(c);
            }
        }
    }
    r
}

/// Program and arguments of a Control Panel entry.
pub fn orden(ruta: &str, windows: &str) -> (String, String) {
    if let Some(n) = ruta.strip_prefix("Microsoft.") {
        let (nombre, pagina) = n.split_once('\\').unwrap_or((n, ""));
        let pagina = if pagina.is_empty() { String::new() } else { format!(" /page {pagina}") };
        return ("control.exe".into(), format!("/name Microsoft.{nombre}{pagina}"));
    }
    let r = ruta.replace("%windir%", windows);
    match r.find(".exe ") {
        Some(i) => (r[..i + 4].into(), r[i + 5..].into()),
        None => (r, String::new()),
    }
}

/// The first line says which Windows and language the list was made for.
pub fn escribir(sello: &str, v: &[Extra]) -> String {
    let mut s = format!("{sello}\n");
    v.iter().for_each(|e| s += &format!("{}\t{}\t{}\n", e.nombre, e.ruta, e.claves));
    s
}

pub fn leer(t: &str, sello: &str) -> Option<Vec<Extra>> {
    let mut l = t.lines();
    (l.next()? == sello).then(|| {
        l.filter_map(|l| {
            let mut c = l.split('\t');
            Some(Extra { nombre: c.next()?.into(), ruta: c.next()?.into(), claves: c.next()?.into() })
        })
        .collect()
    })
}

impl Opcion {
    pub fn nombre(&self, ingles: bool) -> &'static str {
        if ingles { self.en } else { self.es }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn primera(t: &str, ingles: bool) -> &'static str {
        buscar(t, ingles, &[]).first().map_or("", |i| TODAS[*i].nombre(ingles))
    }

    #[test]
    fn encuentra_por_nombre_y_por_otras_palabras() {
        assert_eq!(primera("bluet", false), "Bluetooth");
        assert_eq!(primera("raton", false), "Ratón");
        assert_eq!(primera("contraseña", false), "Opciones de inicio de sesión");
        assert_eq!(primera("modo oscuro", false), "Colores");
        assert_eq!(primera("desinstalar", false), "Aplicaciones instaladas");
        assert_eq!(primera("drivers", false), "Administrador de dispositivos");
        assert_eq!(primera("caracteristicas de windows", false), "Activar o desactivar características de Windows");
        assert_eq!(primera("night", true), "Night light");
        assert_eq!(primera("taskbar", true), "Taskbar");
        assert!(buscar("a", false, &[]).is_empty() && buscar("", false, &[]).is_empty() && buscar("zzz", false, &[]).is_empty());
        assert!(buscar("de", false, &[]).len() <= CUANTAS);
    }

    #[test]
    fn aguanta_erratas_y_el_otro_idioma() {
        assert_eq!(primera("uininstal", false), "Aplicaciones instaladas");
        assert_eq!(primera("agregar o quitar", false), "Aplicaciones instaladas");
        assert_eq!(primera("blutooth", false), "Bluetooth");
        assert_eq!(primera("notificasiones", false), "Notificaciones");
        assert_eq!(primera("add or remove", true), "Installed apps");
    }

    const LISTA: &str = r#"<PCSettings>
<SearchableContent IncludeWithFeature="SettingsKeywordsCleanup"><Filename>AAA_Apps</Filename>
<Path><Node Type="Page">SettingsPageInstalledApps</Node><Node Type="Group">G</Node></Path>
<Description>Agregar o quitar programas</Description><HighKeywords>Aplicación;desinstalar</HighKeywords></SearchableContent>
<SearchableContent><Filename>AAA_Reloj</Filename><Path><PageID>SettingsPageTimeRegionDateTime</PageID><SettingID>S_Reloj</SettingID></Path>
<Description>Visibilidad del reloj</Description><HighKeywords>hora</HighKeywords></SearchableContent>
<SearchableContent><Filename>B</Filename><DeepLink>Microsoft.IndexingOptions</DeepLink><PageID>{87}</PageID><Description>Opciones de indización</Description><Keywords>indice</Keywords></SearchableContent>
<SearchableContent><Filename>C</Filename><DeepLink>%windir%\system32\msdt.exe -id X</DeepLink><Description>Viejo</Description></SearchableContent>
<SearchableContent IncludeWithFeature="Rara"><Filename>D</Filename><Path><PageID>SettingsPageX</PageID></Path><Description>Rara</Description></SearchableContent>
</PCSettings>"#;

    #[test]
    fn lee_la_lista_de_windows() {
        let v = juntar(leer_lista(LISTA).into_iter().map(|x| x.1).collect());
        let rutas: Vec<_> = v.iter().map(|e| e.ruta.as_str()).collect();
        assert_eq!(rutas, ["page=SettingsPageInstalledApps", "page=SettingsPageTimeRegionDateTime&target=S_Reloj", "Microsoft.IndexingOptions"]);
        assert!(v[0].claves.starts_with("aplicacion;desinstalar;uninstall"));
        assert_eq!(leer(&escribir("a 1", &v), "a 1"), Some(v.clone()));
        assert!(leer(&escribir("a 1", &v), "a 2").is_none() && leer("", "a").is_none());
        let nombres = |t: &str| buscar(t, false, &v).into_iter().map(|i| una(i, false, &v).0).collect::<Vec<_>>();
        assert_eq!(nombres("agregar o quitar")[..2], ["Agregar o quitar programas", "Aplicaciones instaladas"]);
        assert!(nombres("uninstall").contains(&"Agregar o quitar programas"));
        assert_eq!(nombres("indizacion"), ["Opciones de indización"]);
        assert!(nombres("uininstal").contains(&"Agregar o quitar programas"));
        assert_eq!(nombres("cambiar fondo")[0], "Fondo de pantalla");
        assert_eq!(una(TODAS.len() + 1, false, &v).1, RELOJ);
    }

    #[test]
    fn ordenes_del_panel() {
        let o = |r: &str| orden(r, "C:\\W");
        assert_eq!(o("Microsoft.Mouse\\2"), ("control.exe".into(), "/name Microsoft.Mouse /page 2".into()));
        assert_eq!(o("Microsoft.System"), ("control.exe".into(), "/name Microsoft.System".into()));
        assert_eq!(o("%windir%\\system32\\mmc.exe %windir%\\a.msc"), ("C:\\W\\system32\\mmc.exe".into(), "C:\\W\\a.msc".into()));
        assert_eq!(o("%windir%\\system32\\cttune.exe"), ("C:\\W\\system32\\cttune.exe".into(), String::new()));
    }

    #[test]
    fn ninguna_se_repite() {
        for (i, a) in TODAS.iter().enumerate() {
            assert!(!a.es.is_empty() && !a.en.is_empty() && !a.ruta.is_empty());
            assert!(TODAS[..i].iter().all(|b| a.ruta != b.ruta && a.es != b.es && a.en != b.en), "{}", a.es);
        }
    }
}
