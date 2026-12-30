//! Settings, saved as an editable TOML file.

use crate::color::Color;
use std::borrow::Cow;
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Config {
    pub modulos: Modulos,
    pub general: General,
    pub fondo: Fondo,
    pub emergente: Emergente,
    pub actualizar: Actualizar,
    pub barra: Barra,
    pub inicio: Inicio,
    pub dock: Dock,
    pub tareas: Tareas,
    pub cursores: Cursores,
    pub ventanas: Ventanas,
    pub iconos: Iconos,
    pub sonidos: Sonidos,
    pub privado: Privado,
    pub estilo: Estilo,
    pub parcelas: Vec<Parcela>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Modulos {
    pub contenedores: bool,
    pub widgets: bool,
    pub ventanas: bool,
    pub encendidos_primero: bool,
}

impl Default for Modulos {
    fn default() -> Self {
        Modulos { contenedores: true, widgets: true, ventanas: true, encendidos_primero: false }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct General {
    pub ocultar_iconos: bool,
    pub un_clic: bool,
    pub iman: bool,
    pub hueco: i32,
    pub bloquear: bool,
    pub doble_clic_fondo: bool,
    pub iniciar_con_windows: bool,
    pub atajo_ocultar: String,
    pub atajo_frente: String,
    pub atajo_escena: String,
    pub escena: String,
    pub escenas: Vec<String>,
    pub musica_carpeta: String,
    pub musica_aleatoria: bool,
    /// Off by default: some antivirus take it for microphone access.
    pub graves_agudos: bool,
    pub modo: Modo,
    pub realce: Realce,
    pub animaciones: bool,
    #[serde(default)]
    pub realce_verde: bool,
    #[serde(default)]
    pub toque_windows: bool,
    pub idioma: Idioma,
    pub correo: CuentaCorreo,
    pub carpetas_de_fondos: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct CuentaCorreo {
    pub cuenta: String,
    pub servidor: String,
    pub principal: bool,
    pub minutos: i32,
}

impl Default for CuentaCorreo {
    fn default() -> Self {
        CuentaCorreo { cuenta: String::new(), servidor: String::new(), principal: true, minutos: 5 }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Idioma {
    #[default]
    Windows,
    Espanol,
    Ingles,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Modo {
    #[default]
    Oscuro,
    Claro,
    Windows,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Realce {
    #[default]
    Propio,
    Fondo,
    Windows,
}

impl Default for General {
    fn default() -> Self {
        General {
            ocultar_iconos: true,
            un_clic: false,
            animaciones: true,
            iman: true,
            hueco: 10,
            bloquear: false,
            doble_clic_fondo: false,
            iniciar_con_windows: false,
            atajo_ocultar: "Ctrl+Alt+H".into(),
            atajo_frente: "Ctrl+Alt+Espacio".into(),
            atajo_escena: "Ctrl+Alt+E".into(),
            escena: String::new(),
            escenas: Vec::new(),
            musica_carpeta: String::new(),
            carpetas_de_fondos: vec![],
            musica_aleatoria: false,
            graves_agudos: false,
            modo: Modo::Oscuro,
            realce: Realce::Propio,
            realce_verde: true,
            toque_windows: true,
            idioma: Idioma::Windows,
            correo: CuentaCorreo::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum TipoParcela {
    #[default]
    Iconos,
    Carpeta,
    Widget,
    Sueltos,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Clase {
    #[default]
    Reloj,
    Calendario,
    Musica,
    Monitor,
    Diagnostico,
    Correo,
    Baterias,
}

impl Clase {
    pub const TODAS: [(Clase, &'static str); 7] = [
        (Clase::Reloj, "Reloj"),
        (Clase::Calendario, "Calendario"),
        (Clase::Musica, "Música"),
        (Clase::Monitor, "Monitoreo"),
        (Clase::Diagnostico, "Diagnóstico"),
        (Clase::Correo, "Correo"),
        (Clase::Baterias, "Baterías"),
    ];

    pub fn nombre(self) -> &'static str {
        Self::TODAS.iter().find(|c| c.0 == self).map_or("", |c| c.1)
    }

    pub fn tamano(self) -> (i32, i32) {
        match self {
            Clase::Reloj => (280, 130),
            Clase::Calendario => (280, 270),
            Clase::Musica => (380, 190),
            Clase::Monitor => (340, 230),
            Clase::Diagnostico => (320, 250),
            Clase::Correo => (340, 280),
            Clase::Baterias => (300, 190),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum FormaReloj {
    #[default]
    Digital,
    Agujas,
    Palabras,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum FormaOnda {
    #[default]
    Barras,
    Espejo,
    Onda,
    Lineas,
    Puntos,
    Circulo,
}

impl FormaReloj {
    pub const TODAS: [(FormaReloj, &'static str); 3] = [(FormaReloj::Digital, "Digital"), (FormaReloj::Agujas, "De agujas"), (FormaReloj::Palabras, "Con palabras")];
}

impl FormaMonitor {
    pub const TODAS: [(FormaMonitor, &'static str); 3] = [(FormaMonitor::Graficas, "Gráficas"), (FormaMonitor::Anillos, "Anillos"), (FormaMonitor::Barras, "Barras")];
}

impl FormaOnda {
    pub const TODAS: [(FormaOnda, &'static str); 6] = [
        (FormaOnda::Barras, "Barras"),
        (FormaOnda::Espejo, "Espejo"),
        (FormaOnda::Onda, "Onda"),
        (FormaOnda::Lineas, "Líneas"),
        (FormaOnda::Puntos, "Puntos"),
        (FormaOnda::Circulo, "Círculo"),
    ];
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ColorOnda {
    #[default]
    Degradado,
    Realce,
    Arcoiris,
    Propio,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Reaccion {
    Suave,
    #[default]
    Normal,
    Viva,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum FormaMonitor {
    #[default]
    Graficas,
    Anillos,
    Barras,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Fondo {
    pub activo: bool,
    pub archivo: String,
    pub encaje: Encaje,
    pub fps: i32,
    pub volumen: i32,
    pub pausa_tapado: bool,
    pub pausa_bateria: bool,
    pub efectos: bool,
}

impl Default for Fondo {
    fn default() -> Self {
        Fondo { activo: false, archivo: String::new(), encaje: Encaje::Rellenar, fps: 30, volumen: 0, pausa_tapado: true, pausa_bateria: true, efectos: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Encaje {
    #[default]
    Rellenar,
    Ajustar,
    Estirar,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Emergente {
    pub musica: bool,
    pub volumen: bool,
    pub abajo: bool,
    pub lado: Alineacion,
    pub segundos: i32,
    pub tamano: i32,
    pub como_parcelas: bool,
    pub cruz: Cruz,
    pub cruz_tamano: i32,
    pub cruz_fuerza: i32,
    pub cruz_izquierda: bool,
    pub sitios: Option<Sitios>,
    pub avisos: Avisos,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Avisos {
    pub notificaciones: bool,
    /// Apps that keep using Windows notifications because they need its buttons.
    pub de_windows: Vec<String>,
    pub teclas: bool,
    pub brillo: bool,
    pub energia: bool,
    pub unidades: bool,
    pub internet: bool,
    pub bluetooth: bool,
    pub abajo: bool,
    pub lado: Alineacion,
    pub sitio: Option<Sitio>,
    /// Caps and Num Lock, in a window of their own.
    pub de_teclas: DeTeclas,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct DeTeclas {
    pub abajo: bool,
    pub lado: Alineacion,
    pub sitio: Option<Sitio>,
    pub segundos: i32,
    pub tamano: i32,
}

impl Default for DeTeclas {
    fn default() -> Self {
        DeTeclas { abajo: true, lado: Alineacion::Centro, sitio: None, segundos: 2, tamano: 100 }
    }
}

impl Default for Avisos {
    fn default() -> Self {
        let de_windows = ["Microsoft.WindowsAlarms_8wekyb3d8bbwe!App", "Microsoft.YourPhone_8wekyb3d8bbwe!App"].map(String::from).to_vec();
        Avisos { notificaciones: false, de_windows, teclas: false, brillo: false, energia: false, unidades: false, internet: false, bluetooth: false, abajo: true, lado: Alineacion::Derecha, sitio: None, de_teclas: DeTeclas::default() }
    }
}

impl Avisos {
    pub fn todos(&mut self) -> [&mut bool; 7] {
        [&mut self.notificaciones, &mut self.teclas, &mut self.brillo, &mut self.energia, &mut self.unidades, &mut self.internet, &mut self.bluetooth]
    }

    pub fn algo(&self) -> bool {
        self.clone().todos().iter().any(|x| **x)
    }

    /// Any that is not about keys.
    pub fn otros(&self) -> bool {
        Avisos { teclas: false, ..self.clone() }.algo()
    }

    pub fn apagar(&mut self) {
        self.todos().into_iter().for_each(|x| *x = false);
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Actualizar {
    pub avisar: bool,
    pub despues: i64,
    pub fallida: String,
}

impl Default for Actualizar {
    fn default() -> Self {
        Actualizar { avisar: true, despues: 0, fallida: String::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Cruz {
    #[default]
    Siempre,
    AlPasar,
    Nunca,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Sitios {
    pub cancion: Sitio,
    pub volumen: Sitio,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Sitio {
    pub pantalla: String,
    pub x: i32,
    pub y: i32,
}

impl Emergente {
    /// Everything back to the edge of the screen.
    pub fn sin_sitios(&mut self) {
        (self.sitios, self.avisos.sitio, self.avisos.de_teclas.sitio) = (None, None, None);
    }
}

impl Default for Emergente {
    fn default() -> Self {
        Emergente { musica: false, volumen: false, abajo: false, lado: Alineacion::Centro, segundos: 4, tamano: 100, como_parcelas: false, cruz: Cruz::Siempre, cruz_tamano: 9, cruz_fuerza: 40, cruz_izquierda: false, sitios: None, avisos: Avisos::default() }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Barra {
    pub activa: bool,
    pub musica: bool,
    pub equipo: bool,
    pub red: bool,
    pub correo: bool,
    pub pilas: bool,
    pub lado: Alineacion,
    pub orden: Vec<crate::barra::Pieza>,
    pub ancho: i32,
    pub como_parcelas: bool,
    pub boton: BotonInicio,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum IconoInicio {
    #[default]
    Ventana,
    Inclinada,
    Desktyle,
    Puntos,
    Anillo,
    Estrella,
    Luna,
    Rayo,
    Casa,
    Corazon,
    Archivo,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct BotonInicio {
    pub activo: bool,
    pub izquierda: bool,
    pub avanzado: bool,
    pub icono: IconoInicio,
    pub archivo: String,
    pub pintar: bool,
    pub del_tema: bool,
    pub color: Color,
    pub tamano: i32,
}

impl Default for BotonInicio {
    fn default() -> Self {
        BotonInicio { activo: false, izquierda: false, avanzado: false, icono: IconoInicio::Ventana, archivo: String::new(), pintar: false, del_tema: true, color: Color::REALCE, tamano: 22 }
    }
}

impl Default for Barra {
    fn default() -> Self {
        Barra { activa: false, musica: true, equipo: true, red: false, correo: false, pilas: false, lado: Alineacion::Izquierda, orden: vec![], ancho: 260, como_parcelas: false, boton: Default::default() }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Inicio {
    pub activo: bool,
    pub atajo: String,
    #[serde(default)]
    pub estrenado: bool,
    pub lado: Alineacion,
    pub columnas: i32,
    pub icono: i32,
    pub alto: i32,
    pub como_parcelas: bool,
    pub frecuentes: bool,
    /// The search also finds Windows settings.
    pub opciones: bool,
    /// The phone panel, with what Phone Link writes for the Windows menu.
    pub movil: bool,
    pub movil_izquierda: bool,
    pub movil_avisos: bool,
    pub fijadas: Vec<String>,
    pub usos: BTreeMap<String, u32>,
    pub ultimas: BTreeMap<String, u64>,
}

impl Default for Inicio {
    fn default() -> Self {
        Inicio {
            activo: false,
            atajo: "Ctrl+Alt+M".into(),
            estrenado: true,
            lado: Alineacion::Centro,
            columnas: 6,
            icono: 40,
            alto: 620,
            como_parcelas: false,
            frecuentes: true,
            opciones: true,
            movil: false,
            movil_izquierda: false,
            movil_avisos: true,
            fijadas: vec![],
            usos: BTreeMap::new(),
            ultimas: BTreeMap::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Orilla {
    #[default]
    Abajo,
    Arriba,
    Izquierda,
    Derecha,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Esconder {
    Nunca,
    #[default]
    Tapado,
    Siempre,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Fijado {
    pub nombre: String,
    pub ruta: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Dock {
    pub activo: bool,
    pub orilla: Orilla,
    pub esconder: Esconder,
    pub sin_barra: bool,
    pub icono: i32,
    pub aumento: i32,
    pub entre: i32,
    pub margen: i32,
    pub abiertos: bool,
    pub nombres: bool,
    pub como_parcelas: bool,
    pub estrenado: bool,
    pub fijados: Vec<Fijado>,
}

impl Default for Dock {
    fn default() -> Self {
        Dock {
            activo: false,
            orilla: Orilla::Abajo,
            esconder: Esconder::Tapado,
            sin_barra: false,
            icono: 44,
            aumento: 150,
            entre: 8,
            margen: 8,
            abiertos: true,
            nombres: true,
            como_parcelas: false,
            estrenado: false,
            fijados: vec![],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Tareas {
    pub activo: bool,
    pub centrados: bool,
    pub inicio_aparte: bool,
    pub menu_propio: bool,
    pub miniaturas: bool,
    pub animada: bool,
    pub apilados: bool,
    pub nombres: bool,
    pub buscar: bool,
    pub vista: bool,
    pub idioma: bool,
    pub icono: i32,
    pub entre: i32,
    pub opacidad: i32,
    pub color_propio: bool,
    pub color: Color,
    pub letras: Letras,
    pub linea_propia: bool,
    pub linea: Color,
    pub como_parcelas: bool,
    pub segundos: bool,
    pub bluetooth: bool,
    pub centro: bool,
    pub escritorio: bool,
    pub como_windows: bool,
    pub estrenado: bool,
    pub orden: Vec<String>,
    pub fijados: Vec<Fijado>,
}

impl Tareas {
    pub const SOLIDA: i32 = 92;

    pub fn transparente(&self) -> bool {
        self.opacidad < 35
    }

    pub fn alternar_transparente(&mut self) {
        self.opacidad = if self.transparente() { Self::SOLIDA } else { 0 };
    }
}

/// Color of the text and symbols on the taskbar.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Letras {
    #[default]
    Auto,
    Claras,
    Oscuras,
}

impl Default for Tareas {
    fn default() -> Self {
        Tareas {
            activo: false,
            centrados: true,
            inicio_aparte: true,
            menu_propio: false,
            miniaturas: true,
            animada: true,
            apilados: true,
            nombres: false,
            buscar: true,
            vista: true,
            idioma: true,
            icono: 24,
            entre: 48,
            opacidad: Tareas::SOLIDA,
            color_propio: false,
            color: Color(24, 34, 56),
            letras: Letras::Auto,
            linea_propia: false,
            linea: Color::WINDOWS_CLARO,
            como_parcelas: false,
            segundos: false,
            bluetooth: true,
            centro: true,
            escritorio: true,
            como_windows: false,
            estrenado: false,
            fijados: vec![],
            orden: vec![],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum FormaCursor {
    Clasica,
    #[default]
    Moderna,
    Punto,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Cursores {
    pub activo: bool,
    pub forma: FormaCursor,
    pub color: Color,
    pub borde: Color,
    pub acento: Color,
    pub grosor: i32,
    pub tamano: i32,
    pub sombra: bool,
    pub guardado: Option<(bool, FormaClic, FormaEstela)>,
    pub propios: BTreeMap<String, String>,
    pub clic: EfectoClic,
    pub estela: Estela,
    pub clics: Vec<EfectoClic>,
    pub estelas: Vec<Estela>,
}

impl Cursores {
    pub fn con_efectos(&self) -> bool {
        self.clic.forma != FormaClic::Ninguno || self.estela.forma != FormaEstela::Ninguna
    }

    pub fn algo(&self) -> bool {
        self.activo || self.con_efectos()
    }

    pub fn usar(&mut self, si: bool) {
        if si {
            let (activo, clic, estela) = self.guardado.take().filter(|_| !self.algo()).unwrap_or((true, self.clic.forma, self.estela.forma));
            self.activo = activo;
            self.poner_clic(clic);
            self.poner_estela(estela);
        } else if self.algo() {
            self.guardado = Some((self.activo, self.clic.forma, self.estela.forma));
            self.activo = false;
            self.poner_clic(FormaClic::Ninguno);
            self.poner_estela(FormaEstela::Ninguna);
        }
    }

    pub fn clic_de(&self, f: FormaClic) -> EfectoClic {
        if f == self.clic.forma {
            return self.clic.clone();
        }
        self.clics.iter().find(|c| c.forma == f).cloned().unwrap_or_else(|| EfectoClic::de(f))
    }

    pub fn estela_de(&self, f: FormaEstela) -> Estela {
        if f == self.estela.forma {
            return self.estela.clone();
        }
        self.estelas.iter().find(|e| e.forma == f).cloned().unwrap_or_else(|| Estela::de(f))
    }

    pub fn poner_clic(&mut self, f: FormaClic) {
        if f != self.clic.forma {
            let nuevo = self.clic_de(f);
            let antes = std::mem::replace(&mut self.clic, nuevo);
            self.clics.retain(|c| c.forma != f && c.forma != antes.forma);
            if antes.forma != FormaClic::Ninguno && antes != EfectoClic::de(antes.forma) {
                self.clics.push(antes);
            }
        }
    }

    pub fn poner_estela(&mut self, f: FormaEstela) {
        if f != self.estela.forma {
            let nuevo = self.estela_de(f);
            let antes = std::mem::replace(&mut self.estela, nuevo);
            self.estelas.retain(|e| e.forma != f && e.forma != antes.forma);
            if antes.forma != FormaEstela::Ninguna && antes != Estela::de(antes.forma) {
                self.estelas.push(antes);
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Colorido {
    #[default]
    Uno,
    Dos,
    Varios,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Tinta {
    pub colores: Colorido,
    pub color: Color,
    pub segundo: Color,
    pub con_tono: bool,
    pub tono: Color,
    pub cuanto: i32,
}

impl Default for Tinta {
    fn default() -> Self {
        Tinta { colores: Colorido::Uno, color: Color::AMARILLO, segundo: Color(255, 92, 122), con_tono: false, tono: Color(110, 120, 255), cuanto: 50 }
    }
}

impl Tinta {
    pub fn uno(color: Color) -> Tinta {
        Tinta { color, ..Default::default() }
    }

    pub fn dos(color: Color, segundo: Color) -> Tinta {
        Tinta { colores: Colorido::Dos, color, segundo, ..Default::default() }
    }

    pub fn varios() -> Tinta {
        Tinta { colores: Colorido::Varios, ..Default::default() }
    }

    pub fn en(&self, t: f32) -> Color {
        match self.colores {
            Colorido::Uno => self.color,
            Colorido::Dos => self.color.mezcla(self.segundo, t.clamp(0., 1.)),
            Colorido::Varios => {
                let c = Color::de_hsv(t.rem_euclid(1.) * 359.9, 0.75, 1.);
                if self.con_tono { c.mezcla(self.tono, self.cuanto as f32 / 100.) } else { c }
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum FormaClic {
    #[default]
    Ninguno,
    Circulo,
    Anillo,
    Ondas,
    Rayos,
    Chispas,
    Confeti,
    Corazones,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct EfectoClic {
    pub forma: FormaClic,
    #[serde(flatten)]
    pub tinta: Tinta,
    pub derecho: bool,
    pub color_derecho: Color,
    pub tamano: i32,
    pub ms: i32,
    pub opacidad: i32,
}

impl Default for EfectoClic {
    fn default() -> Self {
        EfectoClic { forma: FormaClic::Ninguno, tinta: Tinta::default(), derecho: true, color_derecho: Color(56, 189, 248), tamano: 30, ms: 450, opacidad: 75 }
    }
}

impl EfectoClic {
    pub fn de(forma: FormaClic) -> EfectoClic {
        let (tamano, ms, opacidad, tinta) = match forma {
            FormaClic::Ninguno => return EfectoClic::default(),
            FormaClic::Circulo => (30, 450, 75, Tinta::uno(Color::AMARILLO)),
            FormaClic::Anillo => (32, 450, 90, Tinta::uno(Color(255, 59, 72))),
            FormaClic::Ondas => (46, 700, 85, Tinta::dos(Color(255, 64, 200), Color(120, 110, 255))),
            FormaClic::Rayos => (32, 350, 95, Tinta::uno(Color(255, 150, 60))),
            FormaClic::Chispas => (48, 600, 100, Tinta::dos(Color(255, 236, 150), Color(255, 130, 40))),
            FormaClic::Confeti => (70, 900, 100, Tinta::varios()),
            FormaClic::Corazones => (60, 1000, 95, Tinta::uno(Color(255, 92, 122))),
        };
        EfectoClic { forma, tamano, ms, opacidad, tinta, ..Default::default() }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum FormaEstela {
    #[default]
    Ninguna,
    Halo,
    Cinta,
    Arcoiris,
    Puntos,
    Chispas,
    Estrellas,
    Burbujas,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Estela {
    pub forma: FormaEstela,
    #[serde(flatten)]
    pub tinta: Tinta,
    pub tamano: i32,
    pub ms: i32,
    pub opacidad: i32,
}

impl Default for Estela {
    fn default() -> Self {
        Estela { forma: FormaEstela::Ninguna, tinta: Tinta::default(), tamano: 28, ms: 400, opacidad: 45 }
    }
}

impl Estela {
    pub fn de(forma: FormaEstela) -> Estela {
        let (tamano, ms, opacidad, tinta) = match forma {
            FormaEstela::Ninguna => return Estela::default(),
            FormaEstela::Halo => (28, 400, 45, Tinta::uno(Color::AMARILLO)),
            FormaEstela::Cinta => (8, 300, 80, Tinta::dos(Color(0, 229, 255), Color(150, 90, 255))),
            FormaEstela::Arcoiris => (10, 450, 90, Tinta::varios()),
            FormaEstela::Puntos => (8, 450, 75, Tinta::uno(Color::WINDOWS)),
            FormaEstela::Chispas => (5, 700, 100, Tinta::dos(Color(255, 236, 150), Color(255, 130, 40))),
            FormaEstela::Estrellas => (12, 800, 95, Tinta::uno(Color(255, 226, 130))),
            FormaEstela::Burbujas => (12, 1000, 80, Tinta::uno(Color(120, 205, 255))),
        };
        Estela { forma, tamano, ms, opacidad, tinta }
    }
}

impl Default for Cursores {
    fn default() -> Self {
        Cursores { activo: false, forma: FormaCursor::Moderna, color: Color(24, 26, 33), borde: Color::BLANCO, acento: Color::WINDOWS, grosor: 13, tamano: 32, sombra: true, guardado: None, propios: BTreeMap::new(), clic: EfectoClic::default(), estela: Estela::default(), clics: vec![], estelas: vec![] }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Ventanas {
    pub borde: bool,
    pub borde_color: Color,
    pub borde_vivo: bool,
    pub atenuar: bool,
    pub cuanto: i32,
    pub mover: bool,
    pub mover_opacidad: i32,
    pub abrir: Efecto,
    pub restaurar: Efecto,
    pub minimizar: Efecto,
    pub vestido: Vestido,
    pub excepto: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Efecto {
    pub movimiento: Movimiento,
    pub curva: Curva,
    pub ms: i32,
    pub distancia: i32,
}

impl Default for Efecto {
    fn default() -> Self {
        Efecto { movimiento: Movimiento::Ninguno, curva: Curva::Suave, ms: 220, distancia: 40 }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Movimiento {
    #[default]
    Ninguno,
    Fundir,
    Subir,
    Bajar,
    Izquierda,
    Derecha,
    Encoger,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Curva {
    #[default]
    Suave,
    Lineal,
    Elastica,
    Rebote,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Vestido {
    pub activo: bool,
    pub titulo: Color,
    pub texto: Color,
    pub distinguir: bool,
    pub titulo_detras: Color,
    pub texto_detras: Color,
    pub esquinas: Esquinas,
    pub material: Material,
}

impl Default for Vestido {
    fn default() -> Self {
        Vestido {
            activo: false,
            titulo: Color(38, 44, 66),
            texto: Color(240, 243, 250),
            distinguir: true,
            titulo_detras: Color(30, 33, 46),
            texto_detras: Color(150, 156, 172),
            esquinas: Esquinas::Windows,
            material: Material::Color,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Esquinas {
    #[default]
    Windows,
    Rectas,
    Pequenas,
    Redondas,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Material {
    #[default]
    Color,
    Mica,
    Acrilico,
}

impl Default for Ventanas {
    fn default() -> Self {
        Ventanas {
            borde: false,
            borde_color: Color::WINDOWS,
            borde_vivo: false,
            atenuar: false,
            cuanto: 35,
            mover: false,
            mover_opacidad: 75,
            abrir: Efecto::default(),
            restaurar: Efecto::default(),
            minimizar: Efecto::default(),
            vestido: Vestido::default(),
            excepto: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Iconos {
    pub activo: bool,
    pub carpeta: String,
    pub forma: FormaIcono,
    pub placa: Color,
    pub dentro: i32,
    pub tinte: i32,
    pub tinte_color: Color,
    pub propios: BTreeMap<String, String>,
}

impl Default for Iconos {
    fn default() -> Self {
        Iconos { activo: false, carpeta: String::new(), forma: FormaIcono::Ninguna, placa: Color(44, 50, 72), dentro: 64, tinte: 0, tinte_color: Color::WINDOWS, propios: BTreeMap::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum FormaIcono {
    #[default]
    Ninguna,
    Circulo,
    Redondeada,
    Cuadrada,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Sonidos {
    pub activo: bool,
    pub eventos: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Privado {
    pub activo: bool,
    pub que: Tapar,
    pub al_pasar: bool,
    pub atajo: String,
}

impl Default for Privado {
    fn default() -> Self {
        Privado { activo: false, que: Tapar::Todo, al_pasar: false, atajo: "Ctrl+Alt+P".into() }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tapar {
    #[default]
    Todo,
    Nombres,
    Capturas,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Fuente {
    #[default]
    Ambas,
    Aplicaciones,
    Carpeta,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Widget {
    pub clase: Clase,
    pub titulo: bool,

    pub reloj: FormaReloj,
    pub horas24: bool,
    pub segundos: bool,
    pub fecha: bool,
    pub numeros: bool,
    pub hora_realce: bool,

    pub desde_domingo: bool,
    pub semanas: bool,
    pub finde_realce: bool,

    pub fuente: Fuente,
    pub onda: FormaOnda,
    pub onda_color: ColorOnda,
    pub onda_a: Color,
    pub onda_b: Color,
    pub onda_mueve: bool,
    pub sensibilidad: i32,
    pub reaccion: Reaccion,
    pub grosor: i32,
    pub hueco: i32,
    pub marcas: bool,
    pub brillo: bool,
    pub fluida: bool,
    pub cancion: bool,
    pub controles: bool,
    pub volumen: bool,

    pub monitor: FormaMonitor,
    pub cpu: bool,
    pub memoria: bool,
    pub gpu: bool,
    pub disco: bool,
    pub red: bool,
    pub medidas_color: bool,

    pub discos: bool,
    pub detalles: bool,

    pub este_equipo: bool,
}

impl Widget {
    pub fn formas(&self) -> Vec<(&'static str, Widget)> {
        match self.clase {
            Clase::Reloj => FormaReloj::TODAS.iter().map(|(f, n)| (*n, Widget { reloj: *f, ..self.clone() })).collect(),
            Clase::Musica => FormaOnda::TODAS.iter().map(|(f, n)| (*n, Widget { onda: *f, ..self.clone() })).collect(),
            Clase::Monitor => FormaMonitor::TODAS.iter().map(|(f, n)| (*n, Widget { monitor: *f, ..self.clone() })).collect(),
            Clase::Calendario | Clase::Diagnostico | Clase::Correo | Clase::Baterias => vec![],
        }
    }
}

impl Default for Widget {
    fn default() -> Self {
        Widget {
            clase: Clase::Reloj,
            titulo: false,
            reloj: FormaReloj::Digital,
            horas24: true,
            segundos: false,
            fecha: true,
            numeros: false,
            hora_realce: false,
            desde_domingo: false,
            semanas: false,
            finde_realce: false,
            fuente: Fuente::Ambas,
            onda: FormaOnda::Barras,
            onda_color: ColorOnda::Degradado,
            onda_a: Color(56, 189, 248),
            onda_b: Color(232, 121, 249),
            onda_mueve: false,
            sensibilidad: 100,
            reaccion: Reaccion::Normal,
            grosor: 100,
            hueco: 36,
            marcas: true,
            brillo: true,
            fluida: false,
            cancion: true,
            controles: true,
            volumen: true,
            monitor: FormaMonitor::Graficas,
            cpu: true,
            memoria: true,
            gpu: true,
            disco: true,
            red: true,
            medidas_color: false,
            discos: true,
            detalles: true,
            este_equipo: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Orden {
    #[default]
    Manual,
    Nombre,
    Tipo,
    Reciente,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Alineacion {
    #[default]
    Izquierda,
    Centro,
    Derecha,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Vista {
    #[default]
    Cuadricula,
    Lista,
}

fn es_cero(v: &u32) -> bool {
    *v == 0
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Parcela {
    pub id: u32,
    pub nombre: String,
    pub tipo: TipoParcela,
    pub carpeta: String,
    pub regla: String,
    pub por_tipo: bool,
    pub recibe_resto: bool,
    pub orden: Orden,
    pub plegada: bool,
    pub abrir_al_pasar: bool,
    pub escena: String,
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
    pub monitor: String,
    pub area: [i32; 2],
    #[serde(skip_serializing_if = "es_cero")]
    pub grupo: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub privada: bool,
    #[serde(skip_serializing_if = "es_cero")]
    pub puesto: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub detras: bool,
    pub elementos: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sitios: BTreeMap<String, [i32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estilo: Option<Estilo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widget: Option<Widget>,
}

impl Default for Parcela {
    fn default() -> Self {
        Parcela {
            id: 0,
            nombre: "Nuevo contenedor".into(),
            tipo: TipoParcela::Iconos,
            carpeta: String::new(),
            regla: String::new(),
            por_tipo: false,
            recibe_resto: false,
            orden: Orden::Manual,
            plegada: false,
            abrir_al_pasar: true,
            escena: String::new(),
            x: 40,
            y: 40,
            ancho: 340,
            alto: 240,
            monitor: String::new(),
            area: [0, 0],
            grupo: 0,
            puesto: 0,
            privada: false,
            detras: false,
            elementos: Vec::new(),
            sitios: BTreeMap::new(),
            estilo: None,
            widget: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Hacia {
    #[default]
    Abajo,
    Derecha,
    Diagonal,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ColorBorde {
    #[default]
    Uno,
    Degradado,
    Arcoiris,
}

impl ColorBorde {
    pub fn en(self, a: Color, b: Color, vuelta: f32) -> Color {
        let v = vuelta.rem_euclid(1.);
        match self {
            ColorBorde::Uno => a,
            ColorBorde::Degradado => a.mezcla(b, 1. - (2. * v - 1.).abs()),
            ColorBorde::Arcoiris => Color::de_hsv(360. * v, 0.75, 1.),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Ritmo {
    Lento,
    #[default]
    Normal,
    Rapido,
}

impl Ritmo {
    pub fn vuelta(self) -> u32 {
        match self {
            Ritmo::Lento => 14_000,
            Ritmo::Normal => 7_000,
            Ritmo::Rapido => 3_000,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Estilo {
    pub fondo: Color,
    pub fondo_final: Color,
    pub degradado: bool,
    pub hacia: Hacia,
    pub opacidad: i32,
    pub redondeo: i32,
    pub reposo: i32,
    pub borde: Color,
    pub borde_grosor: i32,
    pub borde_opacidad: i32,
    pub borde_color: ColorBorde,
    pub borde_final: Color,
    pub borde_mueve: bool,
    pub borde_ritmo: Ritmo,
    pub acento: Color,

    pub titulo_visible: bool,
    pub titulo_color: Color,
    pub titulo_fondo: Color,
    pub titulo_opacidad: i32,
    pub titulo_tamano: i32,
    pub titulo_negrita: bool,
    pub titulo_alineacion: Alineacion,

    pub vista: Vista,
    pub icono_de_windows: bool,
    pub icono: i32,
    pub separacion: i32,

    pub fuente: String,
    pub nombres: bool,
    pub lineas: i32,
    pub texto_color: Color,
    pub texto_tamano: i32,
    pub texto_sombra: bool,
}

impl Default for Estilo {
    fn default() -> Self {
        Estilo {
            fondo: Color(22, 26, 36),
            fondo_final: Color(38, 44, 66),
            degradado: true,
            hacia: Hacia::Abajo,
            opacidad: 90,
            redondeo: 14,
            reposo: 100,
            borde: Color(255, 255, 255),
            borde_grosor: 1,
            borde_opacidad: 14,
            borde_color: ColorBorde::Uno,
            borde_final: Color(232, 121, 249),
            borde_mueve: false,
            borde_ritmo: Ritmo::Normal,
            acento: Color::REALCE,
            titulo_visible: true,
            titulo_color: Color(240, 243, 250),
            titulo_fondo: Color(255, 255, 255),
            titulo_opacidad: 5,
            titulo_tamano: 13,
            titulo_negrita: true,
            titulo_alineacion: Alineacion::Izquierda,
            vista: Vista::Cuadricula,
            icono_de_windows: true,
            icono: 48,
            separacion: 8,
            fuente: "Segoe UI".into(),
            nombres: true,
            lineas: 2,
            texto_color: Color(236, 239, 246),
            texto_tamano: 12,
            texto_sombra: true,
        }
    }
}

pub const LADO_MIN: i32 = 110;
pub const ALTO_MIN: i32 = 70;

impl Estilo {
    pub fn sanear(&mut self) {
        for v in [&mut self.opacidad, &mut self.borde_opacidad, &mut self.titulo_opacidad] {
            *v = (*v).clamp(0, 100);
        }
        self.redondeo = self.redondeo.clamp(0, 40);
        self.reposo = self.reposo.clamp(10, 100);
        self.lineas = self.lineas.clamp(1, 2);
        self.borde_grosor = self.borde_grosor.clamp(0, 6);
        self.titulo_tamano = self.titulo_tamano.clamp(8, 32);
        self.texto_tamano = self.texto_tamano.clamp(7, 24);
        self.icono = self.icono.clamp(16, 160);
        self.separacion = self.separacion.clamp(0, 40);
        if self.fuente.trim().is_empty() {
            self.fuente = "Segoe UI".into();
        }
        self.fuente = self.fuente.chars().take(31).collect();
    }

    pub fn poner_borde(&mut self, c: ColorBorde) {
        const LISO: (i32, i32) = (1, 14);
        const VIVO: (i32, i32) = (2, 100);
        let ahora = (self.borde_grosor, self.borde_opacidad);
        if c == ColorBorde::Uno && ahora == VIVO {
            (self.borde_grosor, self.borde_opacidad) = LISO;
        } else if c != ColorBorde::Uno && self.borde_color == ColorBorde::Uno && ahora.1 < 60 {
            (self.borde_grosor, self.borde_opacidad) = (ahora.0.max(VIVO.0), VIVO.1);
        }
        self.borde_color = c;
    }

    const TAMANOS: [(i32, i32, i32, i32); 3] = [(32, 4, 11, 12), (48, 8, 12, 13), (72, 12, 15, 17)];

    pub fn tamano(&self) -> Option<usize> {
        Self::TAMANOS.iter().enumerate().position(|(i, t)| {
            let icono = if i == 1 { self.icono_de_windows } else { !self.icono_de_windows && self.icono == t.0 };
            icono && (self.separacion, self.texto_tamano, self.titulo_tamano) == (t.1, t.2, t.3)
        })
    }

    pub fn poner_tamano(&mut self, i: usize) {
        self.icono_de_windows = i == 1;
        (self.icono, self.separacion, self.texto_tamano, self.titulo_tamano) = Self::TAMANOS[i];
    }

    pub fn alto_titulo(&self) -> i32 {
        if self.titulo_visible { self.titulo_tamano + 19 } else { 0 }
    }
}

impl Parcela {
    pub fn estilo<'a>(&'a self, general: &'a Estilo) -> Cow<'a, Estilo> {
        if self.suelta() {
            let blanco = Color(255, 255, 255);
            return Cow::Owned(Estilo { titulo_visible: false, vista: Vista::Cuadricula, nombres: true, reposo: 100, texto_color: blanco, texto_sombra: true, ..general.clone() });
        }
        let suyo = self.estilo.as_ref().unwrap_or(general);
        if self.grupo != 0 && !suyo.titulo_visible {
            return Cow::Owned(Estilo { titulo_visible: true, ..suyo.clone() });
        }
        match (&self.estilo, &self.widget) {
            (Some(e), _) => Cow::Borrowed(e),
            (None, Some(w)) if w.titulo != general.titulo_visible => Cow::Owned(Estilo { titulo_visible: w.titulo, ..general.clone() }),
            _ => Cow::Borrowed(general),
        }
    }

    pub fn de_widget(clase: Clase) -> Parcela {
        let widget = Some(Widget { clase, ..Default::default() });
        Parcela { nombre: clase.nombre().into(), tipo: TipoParcela::Widget, widget, ..Default::default() }
    }

    pub fn suelta(&self) -> bool {
        self.tipo == TipoParcela::Sueltos
    }

    pub fn clase(&self) -> Option<Clase> {
        self.widget.as_ref().map(|w| w.clase)
    }

    pub fn admite_pestanas(&self) -> bool {
        matches!(self.tipo, TipoParcela::Iconos | TipoParcela::Carpeta)
    }

    pub fn tapada(&self, m: &Privado, encima: bool) -> Option<Tapar> {
        match m.que {
            _ if self.privada && !encima => Some(Tapar::Todo),
            _ if !m.activo || encima && (m.al_pasar || self.privada) => None,
            que => Some(que),
        }
    }

    pub fn visible_en(&self, escena: &str) -> bool {
        !self.detras && (self.escena.is_empty() || self.escena == escena)
    }
}

impl Ventanas {
    pub fn algo(&self) -> bool {
        let mueve = |e: &Efecto| e.movimiento != Movimiento::Ninguno;
        self.borde || self.atenuar || self.mover || self.vestido.activo || mueve(&self.abrir) || mueve(&self.restaurar) || mueve(&self.minimizar)
    }
}

impl Config {
    pub fn puestas(&self) -> impl Iterator<Item = &Parcela> {
        self.parcelas.iter().filter(|p| if p.widget.is_some() { self.modulos.widgets } else { self.modulos.contenedores })
    }

    pub fn efectos(&self) -> &Ventanas {
        static NADA: std::sync::OnceLock<Ventanas> = std::sync::OnceLock::new();
        if self.modulos.ventanas { &self.ventanas } else { NADA.get_or_init(Ventanas::default) }
    }

    /// What a new user gets. A file that lacks these keys keeps them off.
    pub fn recien_instalado() -> Config {
        let mut c = Config::default();
        (c.general.iniciar_con_windows, c.fondo.activo, c.iconos.activo) = (true, true, true);
        c
    }

    pub fn usar_inicio(&mut self, si: bool) {
        self.inicio.activo = si;
        if !si {
            return;
        }
        self.tareas.menu_propio = true;
        let t = &self.tareas;
        if t.activo && (!t.centrados || t.inicio_aparte) && self.inicio.lado == Alineacion::Centro {
            self.inicio.lado = Alineacion::Izquierda;
        }
    }

    /// Never hides the taskbar without a dock to open something from.
    pub fn sin_barra(&self) -> bool {
        self.dock.activo && self.dock.sin_barra && !self.dock.fijados.is_empty()
    }

    pub fn inicio_propio(&self) -> bool {
        self.inicio.activo && self.tareas.menu_propio
    }

    /// The Windows 11 Start button can't be changed, so there the menu alone is enough.
    pub fn tecla_propia(&self) -> bool {
        self.inicio.activo && (self.tareas.menu_propio || !self.tareas.activo)
    }

    pub fn leer(texto: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(texto).map_err(|e| e.to_string())?;
        if !texto.contains("icono_de_windows") {
            c.estilos().for_each(|e| e.icono_de_windows = e.icono == 48);
        }
        if !std::mem::replace(&mut c.general.realce_verde, true) {
            c.azul_a_verde();
        }
        if !std::mem::replace(&mut c.inicio.estrenado, true) && c.inicio.activo {
            c.usar_inicio(true);
        }
        for p in &mut c.parcelas {
            for (antes, ahora) in [("Nueva parcela", "Nuevo contenedor"), ("New parcel", "New container")] {
                match p.nombre.strip_prefix(antes) {
                    Some(n) if n.is_empty() || n.trim().parse::<u32>().is_ok() => p.nombre = format!("{ahora}{n}"),
                    _ => {}
                }
            }
        }
        c.sanear();
        Ok(c)
    }

    fn azul_a_verde(&mut self) {
        const DE_ANTES: [Color; 2] = [Color(96, 165, 250), Color(106, 160, 255)];
        let sueltos = [&mut self.cursores.acento, &mut self.ventanas.borde_color, &mut self.iconos.tinte_color];
        sueltos.into_iter().filter(|c| DE_ANTES.contains(c)).for_each(|c| *c = Color::REALCE);
        self.estilos().filter(|e| DE_ANTES.contains(&e.acento)).for_each(|e| e.acento = Color::REALCE);
    }

    pub fn escribir(&self) -> String {
        let cuerpo = toml::to_string_pretty(self).unwrap_or_default();
        format!("# Configuración de Desktyle. Puedes editarla: los cambios se aplican al guardar.\n\n{cuerpo}")
    }

    pub fn sanear(&mut self) {
        self.estilo.sanear();
        let g = &mut self.general;
        g.hueco = g.hueco.clamp(0, 60);
        g.correo.minutos = g.correo.minutos.clamp(1, 60);
        self.fondo.fps = self.fondo.fps.clamp(0, 240);
        self.fondo.volumen = self.fondo.volumen.clamp(0, 100);
        self.emergente.segundos = self.emergente.segundos.clamp(1, 15);
        self.emergente.tamano = self.emergente.tamano.clamp(70, 160);
        let k = &mut self.emergente.avisos.de_teclas;
        (k.segundos, k.tamano) = (k.segundos.clamp(1, 15), k.tamano.clamp(70, 160));
        self.emergente.cruz_tamano = self.emergente.cruz_tamano.clamp(6, 18);
        self.emergente.cruz_fuerza = self.emergente.cruz_fuerza.clamp(10, 100);
        for e in [&mut self.ventanas.abrir, &mut self.ventanas.restaurar, &mut self.ventanas.minimizar] {
            e.ms = e.ms.clamp(60, 1200);
            e.distancia = e.distancia.clamp(5, 600);
        }
        self.barra.boton.tamano = self.barra.boton.tamano.clamp(14, 30);
        self.iconos.dentro = self.iconos.dentro.clamp(30, 100);
        self.iconos.tinte = self.iconos.tinte.clamp(0, 100);
        self.tareas.icono = self.tareas.icono.clamp(16, 40);
        self.tareas.opacidad = self.tareas.opacidad.clamp(0, 100);
        self.tareas.entre = self.tareas.entre.clamp(36, 80);
        let d = &mut self.dock;
        d.icono = d.icono.clamp(20, 128);
        d.aumento = d.aumento.clamp(100, 250);
        d.entre = d.entre.clamp(0, 40);
        d.margen = d.margen.clamp(0, 80);
        let mut vistas = Vec::new();
        g.escenas.retain(|e| {
            let ok = !e.trim().is_empty() && !vistas.contains(e);
            vistas.push(e.clone());
            ok
        });
        if !g.escenas.contains(&g.escena) {
            g.escena = g.escenas.first().cloned().unwrap_or_default();
        }
        let mut ids = std::collections::HashSet::from([0]);
        for i in 0..self.parcelas.len() {
            if !ids.insert(self.parcelas[i].id) {
                let libre = self.id_libre();
                self.parcelas[i].id = libre;
                ids.insert(libre);
            }
            let p = &mut self.parcelas[i];
            p.ancho = p.ancho.clamp(LADO_MIN, 8000);
            p.alto = p.alto.clamp(ALTO_MIN, 8000);
            p.x = p.x.clamp(-20000, 20000);
            p.y = p.y.clamp(-20000, 20000);
            if !self.general.escenas.contains(&p.escena) {
                p.escena.clear();
            }
            if let Some(e) = &mut p.estilo {
                e.sanear();
            }
            if p.suelta() {
                (p.estilo, p.recibe_resto, p.plegada, p.orden) = (None, false, false, Orden::Manual);
                p.escena.clear();
                p.regla.clear();
                let Parcela { elementos, sitios, .. } = p;
                elementos.retain(|k| sitios.contains_key(k));
                sitios.retain(|k, _| elementos.contains(k));
            }
            if p.tipo == TipoParcela::Widget {
                let w = p.widget.get_or_insert_default();
                w.sensibilidad = w.sensibilidad.clamp(30, 250);
                w.grosor = w.grosor.clamp(40, 300);
                w.hueco = w.hueco.clamp(0, 80);
                p.recibe_resto = false;
            } else {
                p.widget = None;
            }
        }
        self.parcelas.retain(|p| !p.suelta() || !p.elementos.is_empty());
        self.igualar_grupos();
    }

    pub fn pestanas(&self, id: u32) -> Vec<&Parcela> {
        let Some(g) = self.parcela(id).map(|p| p.grupo).filter(|g| *g != 0) else { return vec![] };
        let mut v: Vec<&Parcela> = self.parcelas.iter().filter(|p| p.grupo == g).collect();
        v.sort_by_key(|p| p.puesto);
        v
    }

    pub fn igualar_grupos(&mut self) {
        for p in self.parcelas.iter_mut().filter(|p| !p.admite_pestanas()) {
            p.grupo = 0;
        }
        let grupos: std::collections::BTreeSet<u32> = self.parcelas.iter().map(|p| p.grupo).collect();
        for g in grupos {
            let suyas: Vec<usize> = (0..self.parcelas.len()).filter(|i| self.parcelas[*i].grupo == g).collect();
            if g == 0 || suyas.len() < 2 {
                for i in suyas {
                    let p = &mut self.parcelas[i];
                    (p.grupo, p.puesto, p.detras) = (0, 0, false);
                }
                continue;
            }
            let activa = suyas.iter().copied().find(|i| !self.parcelas[*i].detras).unwrap_or(suyas[0]);
            self.seguir(activa, &suyas);
        }
    }

    fn seguir(&mut self, guia: usize, suyas: &[usize]) {
        let g = self.parcelas[guia].clone();
        for i in suyas {
            let p = &mut self.parcelas[*i];
            (p.x, p.y, p.ancho, p.alto, p.area) = (g.x, g.y, g.ancho, g.alto, g.area);
            (p.plegada, p.abrir_al_pasar) = (g.plegada, g.abrir_al_pasar);
            p.monitor.clone_from(&g.monitor);
            p.escena.clone_from(&g.escena);
            p.detras |= *i != guia;
        }
    }

    pub fn seguir_a(&mut self, id: u32) {
        let Some(guia) = self.parcelas.iter().position(|p| p.id == id && p.grupo != 0) else { return };
        let detras = self.parcelas[guia].detras;
        let suyas: Vec<usize> = (0..self.parcelas.len()).filter(|i| self.parcelas[*i].grupo == self.parcelas[guia].grupo && !(*i != guia && !self.parcelas[*i].detras)).collect();
        let vista = self.parcelas.iter().position(|p| p.grupo == self.parcelas[guia].grupo && !p.detras);
        self.seguir(guia, &suyas);
        if let Some(v) = vista {
            self.seguir(guia, &[v]);
            self.parcelas[v].detras = false;
        }
        self.parcelas[guia].detras = detras;
    }

    pub fn activar(&mut self, id: u32) {
        let g = self.parcela(id).map_or(0, |p| p.grupo);
        if g != 0 {
            self.parcelas.iter_mut().filter(|p| p.grupo == g).for_each(|p| p.detras = p.id != id);
        }
    }

    pub fn juntar(&mut self, id: u32, con: u32) {
        let vale = |c: &Config, id| c.parcela(id).is_some_and(|p| p.admite_pestanas());
        let grupo = self.parcela(con).map_or(0, |p| p.grupo);
        if id == con || !vale(self, id) || !vale(self, con) || grupo != 0 && grupo == self.parcela(id).map_or(0, |p| p.grupo) {
            return;
        }
        let grupo = if grupo != 0 { grupo } else { (1..).find(|n| self.parcelas.iter().all(|p| p.grupo != *n)).unwrap() };
        let mut ids: Vec<u32> = self.pestanas(con).iter().map(|p| p.id).collect();
        if ids.is_empty() {
            ids.push(con);
        }
        let otras: Vec<u32> = self.pestanas(id).iter().map(|p| p.id).collect();
        ids.extend(if otras.is_empty() { vec![id] } else { otras });
        for (n, k) in ids.into_iter().enumerate() {
            if let Some(p) = self.parcela_mut(k) {
                (p.grupo, p.puesto) = (grupo, n as u32);
            }
        }
        self.activar(con);
        self.igualar_grupos();
        self.activar(id);
    }

    pub fn separar(&mut self, id: u32) {
        let resto = self.pestanas(id).into_iter().map(|p| p.id).find(|k| *k != id);
        let Some(p) = self.parcela_mut(id) else { return };
        let vista = !p.detras;
        (p.grupo, p.puesto, p.detras) = (0, 0, false);
        if let Some(r) = resto.filter(|_| vista) {
            self.activar(r);
        }
        self.igualar_grupos();
    }

    fn estilos(&mut self) -> impl Iterator<Item = &mut Estilo> {
        std::iter::once(&mut self.estilo).chain(self.parcelas.iter_mut().filter_map(|p| p.estilo.as_mut()))
    }

    pub fn seguir_iconos(&mut self, px: i32) {
        self.estilos().filter(|e| e.icono_de_windows).for_each(|e| e.icono = px.clamp(16, 160));
    }

    pub fn id_libre(&self) -> u32 {
        (1..).find(|n| self.parcelas.iter().all(|p| p.id != *n)).unwrap()
    }

    pub fn parcela(&self, id: u32) -> Option<&Parcela> {
        self.parcelas.iter().find(|p| p.id == id)
    }

    pub fn parcela_mut(&mut self, id: u32) -> Option<&mut Parcela> {
        self.parcelas.iter_mut().find(|p| p.id == id)
    }

    pub fn colocar(&mut self, id: u32, actuales: &[String], claves: &[String], antes_de: Option<&str>) {
        for p in &mut self.parcelas {
            p.elementos.retain(|k| !claves.contains(k));
            p.sitios.retain(|k, _| !claves.contains(k));
        }
        let Some(p) = self.parcela_mut(id) else { return };
        let desde = antes_de.and_then(|k| actuales.iter().position(|a| a == k)).unwrap_or(actuales.len());
        let ancla = actuales[desde..].iter().find(|k| !claves.contains(k));
        let mut lista: Vec<String> = actuales.iter().filter(|k| !claves.contains(k)).cloned().collect();
        let pos = ancla.and_then(|a| lista.iter().position(|k| k == a)).unwrap_or(lista.len());
        lista.splice(pos..pos, claves.iter().cloned());
        p.elementos = lista;
        p.orden = Orden::Manual;
    }

    pub fn soltar(&mut self, monitor: &str, area: [i32; 2], claves: &[(String, [i32; 2])]) {
        for p in &mut self.parcelas {
            p.elementos.retain(|k| !claves.iter().any(|c| c.0 == *k));
            p.sitios.retain(|k, _| !claves.iter().any(|c| c.0 == *k));
        }
        let id = match self.parcelas.iter().find(|p| p.suelta() && p.monitor == monitor) {
            Some(p) => p.id,
            None => {
                let id = self.id_libre();
                self.parcelas.push(Parcela { id, nombre: String::new(), tipo: TipoParcela::Sueltos, monitor: monitor.into(), ..Default::default() });
                id
            }
        };
        if let Some(p) = self.parcela_mut(id) {
            p.area = area;
            for (k, s) in claves {
                p.elementos.push(k.clone());
                p.sitios.insert(k.clone(), *s);
            }
        }
    }

    pub fn olvidar(&mut self, claves: &[String]) {
        for p in &mut self.parcelas {
            p.elementos.retain(|k| !claves.contains(k));
            p.sitios.retain(|k, _| !claves.contains(k));
        }
    }

    pub fn renombrar(&mut self, vieja: &str, nueva: &str) {
        for p in &mut self.parcelas {
            p.elementos.iter_mut().filter(|k| *k == vieja).for_each(|k| *k = nueva.into());
            if let Some(s) = p.sitios.remove(vieja) {
                p.sitios.insert(nueva.into(), s);
            }
        }
    }

    pub fn sueltos(&self) -> usize {
        self.parcelas.iter().filter(|p| p.suelta()).map(|p| p.elementos.len()).sum()
    }

    pub fn quitar_escena(&mut self, escena: &str) {
        self.general.escenas.retain(|e| e != escena);
        self.sanear();
    }

    pub fn escena_siguiente(&mut self) {
        let g = &mut self.general;
        if g.escenas.is_empty() {
            return;
        }
        let i = g.escenas.iter().position(|e| *e == g.escena).map_or(0, |i| (i + 1) % g.escenas.len());
        g.escena = g.escenas[i].clone();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_parcelas_de_antes_siguen_como_contenedores() {
        let c = Config::leer("[[parcelas]]\nid = 1\nnombre = \"Nueva parcela 2\"\nregla = \"@juegos, *.pdf\"\n[[parcelas]]\nid = 2\nnombre = \"Mi parcela\"\nelementos = [\"a\"]\n").unwrap();
        assert_eq!((c.parcelas[0].nombre.as_str(), c.parcelas[0].regla.as_str()), ("Nuevo contenedor 2", "@juegos, *.pdf"));
        assert_eq!((c.parcelas[1].nombre.as_str(), c.parcelas[1].elementos.len()), ("Mi parcela", 1));
    }

    #[test]
    fn ida_y_vuelta() {
        let mut c = Config::default();
        c.general.escenas = vec!["Trabajo".into(), "Juegos «1»".into()];
        c.general.escena = "Trabajo".into();
        c.parcelas.push(Parcela { id: 1, elementos: vec!["a \"b\".txt".into()], estilo: Some(Estilo::default()), ..Default::default() });
        c.parcelas.push(Parcela { id: 2, tipo: TipoParcela::Carpeta, carpeta: "C:\\Users\\ñ".into(), ..Default::default() });
        assert_eq!(Config::leer(&c.escribir()).unwrap(), c);
    }

    #[test]
    fn archivo_parcial_y_valores_absurdos() {
        let c = Config::leer(
            "[estilo]\nopacidad = 900\nicono = -4\n[[parcelas]]\nid = 3\nancho = 1\n[[parcelas]]\nid = 3\nescena = \"no existe\"\n",
        )
        .unwrap();
        assert_eq!((c.estilo.opacidad, c.estilo.icono), (100, 16));
        assert_eq!(c.parcelas[0].ancho, LADO_MIN);
        assert_ne!(c.parcelas[0].id, c.parcelas[1].id);
        assert!(c.parcelas[1].escena.is_empty());
        assert!(Config::leer("[estilo]\nfondo = \"rojo\"").unwrap_err().contains("rojo"));
    }

    #[test]
    fn modo_privado() {
        let (p, m) = (Parcela::default(), Privado { activo: true, ..Default::default() });
        assert_eq!((p.tapada(&Privado::default(), false), p.tapada(&m, true)), (None, Some(Tapar::Todo)));
        assert_eq!(p.tapada(&Privado { al_pasar: true, ..m.clone() }, true), None);
        let p = Parcela { privada: true, ..p };
        assert_eq!((p.tapada(&Privado::default(), false), p.tapada(&Privado::default(), true)), (Some(Tapar::Todo), None));
    }

    #[test]
    fn pestanas() {
        let p = |id, x| Parcela { id, x, nombre: format!("P{id}"), ..Default::default() };
        let mut c = Config { parcelas: vec![p(1, 10), p(2, 400), p(3, 800), Parcela { id: 4, ..Parcela::de_widget(Clase::Reloj) }], ..Default::default() };
        let ids = |c: &Config, id| c.pestanas(id).iter().map(|p| p.id).collect::<Vec<_>>();
        let vistas = |c: &Config| c.parcelas.iter().filter(|p| p.visible_en("")).map(|p| p.id).collect::<Vec<_>>();
        c.juntar(2, 1);
        assert_eq!((ids(&c, 1), vistas(&c), c.parcelas[1].x), (vec![1, 2], vec![2, 3, 4], 10));
        c.juntar(4, 1);
        c.juntar(1, 3);
        assert_eq!((ids(&c, 3), vistas(&c), c.parcelas[0].x), (vec![3, 1, 2], vec![1, 4], 800));
        assert_eq!(Config::leer(&c.escribir()).unwrap(), c);
        c.activar(3);
        c.parcela_mut(1).unwrap().ancho = 500;
        c.seguir_a(1);
        c.sanear();
        assert!(c.parcelas[..3].iter().all(|p| p.ancho == 500) && vistas(&c) == [3, 4]);
        c.separar(3);
        assert_eq!((ids(&c, 1), vistas(&c)), (vec![1, 2], vec![1, 3, 4]));
        c.parcelas.retain(|p| p.id != 1);
        c.sanear();
        assert_eq!((ids(&c, 2).len(), vistas(&c), c.parcelas[0].grupo), (0, vec![2, 3, 4], 0));
    }

    #[test]
    fn iconos_sueltos() {
        let mut c = Config { parcelas: vec![Parcela { id: 1, elementos: vec!["a".into(), "b.txt".into()], ..Default::default() }], ..Default::default() };
        c.soltar("M1", [1920, 1040], &[("a".into(), [8, 8]), ("c d.lnk".into(), [100, 8])]);
        c.soltar("M1", [1920, 1040], &[("a".into(), [200, 8])]);
        c.sanear();
        assert_eq!((c.parcelas[0].elementos.len(), c.parcelas.len(), c.sueltos()), (1, 2, 2));
        assert_eq!(c.parcelas[1].sitios["a"], [200, 8]);
        assert_eq!(Config::leer(&c.escribir()).unwrap(), c);
        c.renombrar("a", "z");
        assert!(c.parcelas[1].sitios.contains_key("z") && c.sueltos() == 2);
        c.colocar(1, &["b.txt".into()], &["z".into()], None);
        c.olvidar(&["c d.lnk".into()]);
        c.sanear();
        assert_eq!((c.sueltos(), c.parcelas.len(), c.parcelas[0].elementos.len()), (0, 1, 2));
    }

    #[test]
    fn de_fabrica_se_pulsa_en_azul_y_quien_ya_lo_usaba_sigue_igual() {
        let c = Config::default();
        let sin = c.escribir().replace("toque_windows = true\n", "");
        assert!(c.general.toque_windows && !Config::leer(&sin).unwrap().general.toque_windows);
        assert!(!c.emergente.musica && !c.emergente.volumen && !c.emergente.avisos.algo());
    }

    #[test]
    fn recien_instalado_trae_cuatro_modulos() {
        let c = Config::recien_instalado();
        assert!(c.general.iniciar_con_windows && c.modulos.contenedores && c.modulos.widgets && c.fondo.activo && c.iconos.activo);
        assert!(!c.tareas.activo && !c.barra.activa && !c.inicio.activo && !c.dock.activo && !c.cursores.activo && !c.sonidos.activo);
        assert!(!c.emergente.musica && !c.emergente.volumen && !c.emergente.avisos.algo() && !c.ventanas.algo());
        assert_eq!(Config::leer(&c.escribir()).unwrap(), c);
        assert!(!Config::leer("").unwrap().general.iniciar_con_windows);
    }

    #[test]
    fn las_teclas_van_aparte() {
        let mut c = Config::leer("[emergente.avisos]\nteclas = true\nlado = \"izquierda\"\n").unwrap();
        let a = &c.emergente.avisos;
        assert!(a.algo() && !a.otros() && a.de_teclas == DeTeclas::default());
        c.emergente.avisos.de_teclas.segundos = 99;
        c.sanear();
        assert_eq!(c.emergente.avisos.de_teclas.segundos, 15);
        c.emergente.avisos.brillo = true;
        assert!(c.emergente.avisos.otros());
    }

    #[test]
    fn el_azul_de_antes_pasa_a_verde_una_vez() {
        let mut c = Config::default();
        let azul = Color(96, 165, 250);
        c.estilo.acento = azul;
        c.cursores.acento = Color(106, 160, 255);
        c.ventanas.borde_color = Color(200, 0, 0);
        c.parcelas.push(Parcela { id: 1, estilo: Some(Estilo { acento: Color(57, 255, 136), ..Default::default() }), ..Default::default() });
        let ahora = c.escribir();
        assert_eq!(Config::leer(&ahora).unwrap().estilo.acento, azul);
        let n = Config::leer(&ahora.replace("realce_verde = true\n", "")).unwrap();
        assert_eq!((n.estilo.acento, n.cursores.acento, n.ventanas.borde_color), (Color::REALCE, Color::REALCE, Color(200, 0, 0)));
        assert_eq!(n.parcelas[0].estilo.as_ref().unwrap().acento, Color(57, 255, 136));
        assert!(n.general.realce_verde);
    }

    #[test]
    fn el_menu_se_abre_con_todo_al_encenderlo() {
        let mut d = Config::default();
        (d.dock.activo, d.dock.sin_barra) = (true, true);
        assert!(!d.sin_barra(), "sin nada fijado, la barra se queda");
        d.dock.fijados.push(Fijado::default());
        assert!(d.sin_barra());
        d.dock.activo = false;
        assert!(!d.sin_barra());
        let antes = "[inicio]\nactivo = true\ntecla = false\n[tareas]\nactivo = true\nmenu_propio = false\n";
        let mut c = Config::leer(antes).unwrap();
        assert!(c.tecla_propia() && c.inicio_propio() && c.inicio.lado == Alineacion::Izquierda);
        c.tareas.menu_propio = false;
        let mut c = Config::leer(&c.escribir()).unwrap();
        assert!(!c.tecla_propia() && !c.inicio_propio());
        c.tareas.activo = false;
        assert!(c.tecla_propia());
        c.usar_inicio(false);
        assert!(!c.tecla_propia() && !c.inicio_propio());
        assert!(Config::leer("[inicio]\nactivo = true\ntecla = false\n").unwrap().tecla_propia());
    }

    #[test]
    fn tamano_de_icono_de_windows() {
        let mut c = Config::leer("[estilo]\nicono = 48\n[[parcelas]]\nid = 1\n[parcelas.estilo]\nicono = 72\n").unwrap();
        c.seguir_iconos(32);
        assert_eq!((c.estilo.icono, c.parcelas[0].estilo.as_ref().unwrap().icono), (32, 72));
        let mut c = Config::leer(&c.escribir()).unwrap();
        c.seguir_iconos(96);
        assert_eq!((c.estilo.icono, c.parcelas[0].estilo.as_ref().unwrap().icono), (96, 72));
    }

    #[test]
    fn colocar_reordena_y_quita_de_otras() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let mut c = Config { parcelas: vec![Parcela { id: 1, elementos: s(&["x"]), ..Default::default() }, Parcela { id: 2, ..Default::default() }], ..Default::default() };
        c.colocar(2, &s(&["a", "b", "c"]), &s(&["x"]), Some("b"));
        assert_eq!(c.parcelas[1].elementos, s(&["a", "x", "b", "c"]));
        assert!(c.parcelas[0].elementos.is_empty());
        c.colocar(2, &s(&["a", "x", "b", "c"]), &s(&["a", "x"]), None);
        assert_eq!(c.parcelas[1].elementos, s(&["b", "c", "a", "x"]));
        c.colocar(2, &s(&["b", "c", "a", "x"]), &s(&["c"]), Some("c"));
        assert_eq!(c.parcelas[1].elementos, s(&["b", "c", "a", "x"]));
    }

    #[test]
    fn escenas() {
        let mut c = Config::default();
        c.escena_siguiente();
        c.general.escenas = vec!["A".into(), "B".into()];
        c.general.escena = "B".into();
        c.parcelas.push(Parcela { id: 1, escena: "B".into(), ..Default::default() });
        c.escena_siguiente();
        assert_eq!(c.general.escena, "A");
        assert!(!c.parcelas[0].visible_en("A"));
        c.quitar_escena("B");
        assert!(c.parcelas[0].visible_en("A"));
    }

    #[test]
    fn quien_escuchaba_los_altavoces_vuelve_a_decidir() {
        let c = Config::leer("[general]\nescuchar_altavoces = true\n").unwrap();
        assert!(!c.general.graves_agudos);
        assert!(Config::leer("[general]\ngraves_agudos = true\n").unwrap().general.graves_agudos);
    }

    #[test]
    fn widgets() {
        let mut c = Config::leer("[[parcelas]]\nid = 1\ntipo = \"widget\"\n[parcelas.widget]\nclase = \"musica\"\nonda = \"circulo\"\nsensibilidad = 9999\n[[parcelas]]\nid = 2\ntipo = \"widget\"\n").unwrap();
        let w = c.parcelas[0].widget.clone().unwrap();
        assert_eq!((w.clase, w.onda, w.sensibilidad), (Clase::Musica, FormaOnda::Circulo, 250));
        assert_eq!(c.parcelas[1].clase(), Some(Clase::Reloj));
        assert!(!c.parcelas[0].estilo(&c.estilo).titulo_visible && c.estilo.titulo_visible);
        assert_eq!(c.parcelas[0].estilo(&c.estilo).fondo, c.estilo.fondo);
        c.parcelas.push(Parcela { id: 3, ..Parcela::de_widget(Clase::Monitor) });
        assert_eq!(Config::leer(&c.escribir()).unwrap(), c);
        c.parcelas[0].tipo = TipoParcela::Iconos;
        c.sanear();
        assert!(c.parcelas[0].widget.is_none());
    }
}
