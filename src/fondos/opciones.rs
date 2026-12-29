//! Module options and fit calculations.

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Encaje {
    #[default]
    Rellenar,
    Ajustar,
    Estirar,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Opciones {
    pub padre: u32,
    pub archivo: String,
    pub encaje: Encaje,
    pub fps: u32,
    pub volumen: u32,
    pub pausa_tapado: bool,
    pub pausa_bateria: bool,
    pub sin_grafica: bool,
    pub sin_efectos: bool,
}

impl Opciones {
    pub fn leer(args: impl Iterator<Item = String>) -> Opciones {
        let v: Vec<String> = args.collect();
        let mut o = Opciones::default();
        for par in v.chunks(2) {
            let [clave, valor] = par else { continue };
            let n = valor.parse().unwrap_or(0);
            match clave.as_str() {
                "--padre" => o.padre = n,
                "--archivo" => o.archivo = valor.clone(),
                "--encaje" => {
                    o.encaje = match valor.as_str() {
                        "ajustar" => Encaje::Ajustar,
                        "estirar" => Encaje::Estirar,
                        _ => Encaje::Rellenar,
                    }
                }
                "--fps" => o.fps = n,
                "--volumen" => o.volumen = n.min(100),
                "--pausa-tapado" => o.pausa_tapado = n != 0,
                "--pausa-bateria" => o.pausa_bateria = n != 0,
                "--sin-grafica" => o.sin_grafica = n != 0,
                "--sin-efectos" => o.sin_efectos = n != 0,
                _ => {}
            }
        }
        o
    }

    fn extension(&self) -> String {
        self.archivo.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default()
    }

    pub fn es_escena(&self) -> bool {
        matches!(self.extension().as_str(), "pkg" | "json") && !self.es_web()
    }

    pub fn es_web(&self) -> bool {
        let variante = std::path::Path::new(&self.archivo).file_name().is_some_and(|n| n.eq_ignore_ascii_case("project.json"));
        matches!(self.extension().as_str(), "html" | "htm") || variante
    }

    pub fn animable(&self) -> bool {
        !matches!(self.extension().as_str(), "pkg" | "json" | "gif" | "jpg" | "jpeg" | "png" | "bmp" | "webp" | "tif" | "tiff" | "jfif")
    }
}

pub fn encajar(e: Encaje, original: (f32, f32), pantalla: (f32, f32)) -> ([f32; 4], [f32; 4]) {
    let todo = [0., 0., 1., 1.];
    if e == Encaje::Estirar || original.0 <= 0. || original.1 <= 0. || pantalla.0 <= 0. || pantalla.1 <= 0. {
        return (todo, todo);
    }
    let r = (original.0 / original.1) / (pantalla.0 / pantalla.1);
    let franja = |f: f32| (0.5 - f / 2., 0.5 + f / 2.);
    let parcial = if (r > 1.) == (e == Encaje::Rellenar) {
        let (a, b) = franja(if r > 1. { 1. / r } else { r });
        [a, 0., b, 1.]
    } else {
        let (a, b) = franja(if r > 1. { 1. / r } else { r });
        [0., a, 1., b]
    };
    if e == Encaje::Rellenar { (parcial, todo) } else { (todo, parcial) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_las_opciones() {
        let v = ["--padre", "12", "--archivo", "C:\\a b.mp4", "--encaje", "ajustar", "--fps", "30", "--volumen", "400", "--pausa-tapado", "1", "--sin-grafica", "1", "suelto"];
        let o = Opciones::leer(v.iter().map(|s| s.to_string()));
        assert_eq!((o.padre, o.archivo.as_str(), o.encaje, o.fps, o.volumen), (12, "C:\\a b.mp4", Encaje::Ajustar, 30, 100));
        assert!(o.pausa_tapado && !o.pausa_bateria && o.sin_grafica && o.animable());
        let e = Opciones { archivo: "x.PKG".into(), ..o.clone() };
        assert!(!e.animable() && e.es_escena() && !o.es_escena());
        let (suelta, variante) = (Opciones { archivo: "a/techno.json".into(), ..o.clone() }, Opciones { archivo: "a/project.json".into(), ..o.clone() });
        assert!(suelta.es_escena() && !suelta.es_web() && !suelta.animable() && variante.es_web() && !variante.es_escena());
        assert!(!Opciones { archivo: "x.GIF".into(), ..o }.animable());
    }

    #[test]
    fn encaje_conserva_la_proporcion() {
        for (o, p) in [((1920., 1080.), (2560., 1600.)), ((1080., 1920.), (1920., 1080.)), ((3440., 1440.), (1080., 1920.)), ((512., 512.), (1920., 1080.))] {
            for e in [Encaje::Rellenar, Encaje::Ajustar] {
                let (s, d) = encajar(e, o, p);
                let escala_x = (d[2] - d[0]) * p.0 / ((s[2] - s[0]) * o.0);
                let escala_y = (d[3] - d[1]) * p.1 / ((s[3] - s[1]) * o.1);
                assert!((escala_x / escala_y - 1.).abs() < 0.001, "{e:?} {o:?} {p:?}");
                assert!(s.iter().chain(&d).all(|v| (0. ..=1.).contains(v)));
            }
            assert_eq!(encajar(Encaje::Rellenar, o, p).1, [0., 0., 1., 1.]);
            assert_eq!(encajar(Encaje::Ajustar, o, p).0, [0., 0., 1., 1.]);
        }
        assert_eq!(encajar(Encaje::Estirar, (5., 1.), (1., 1.)).0, [0., 0., 1., 1.]);
    }
}
