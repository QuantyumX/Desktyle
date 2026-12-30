//! The phone, read from the card that Phone Link writes for the Windows Start menu.

use crate::json::{de_base64, Json};

/// `I` is a picture: first the bytes of the file, then what is drawn.
#[derive(Debug, PartialEq)]
pub struct Movil<I> {
    pub nombre: String,
    /// The phone's screen and the frame that goes over it.
    pub fotos: Vec<I>,
    pub estado: Vec<I>,
    pub bateria: String,
    pub filas: Vec<Fila<I>>,
}

#[derive(Debug, PartialEq)]
pub struct Fila<I> {
    pub icono: Option<I>,
    pub titulo: String,
    pub detalle: String,
    /// The latest notice, shown on hover.
    pub previo: String,
    pub abre: String,
}

impl<I> Fila<I> {
    pub fn reciente(&self) -> bool {
        !self.detalle.is_empty()
    }
}

impl<I> Movil<I> {
    pub fn convertir<J>(self, mut f: impl FnMut(I) -> Option<J>) -> Movil<J> {
        let mut v = |x: Vec<I>| x.into_iter().filter_map(&mut f).collect::<Vec<J>>();
        let (fotos, estado) = (v(self.fotos), v(self.estado));
        let filas = self.filas.into_iter().map(|x| Fila { icono: x.icono.and_then(&mut f), titulo: x.titulo, detalle: x.detalle, previo: x.previo, abre: x.abre }).collect();
        Movil { nombre: self.nombre, fotos, estado, bateria: self.bateria, filas }
    }
}

pub fn es_suya(url: &str) -> bool {
    url.starts_with("ms-phone:")
}

pub fn leer(t: &str) -> Option<Movil<Vec<u8>>> {
    let j = Json::leer(t)?;
    let mut m = Movil { nombre: String::new(), fotos: vec![], estado: vec![], bateria: String::new(), filas: vec![] };
    j.en("body").lista().iter().for_each(|x| mirar(x, false, &mut m));
    (!m.nombre.is_empty() || !m.filas.is_empty()).then_some(m)
}

fn foto(j: &Json) -> Option<Vec<u8>> {
    de_base64(j.en("url").texto().strip_prefix("data:image/")?.split_once(";base64,")?.1).filter(|b| !b.is_empty())
}

fn hijos(j: &Json) -> impl Iterator<Item = &Json> {
    ["items", "columns", "body"].into_iter().flat_map(|k| j.en(k).lista())
}

fn mirar(j: &Json, en_lista: bool, m: &mut Movil<Vec<u8>>) {
    let abre = j.en("selectAction").en("url").texto();
    if en_lista && !abre.is_empty() {
        if es_suya(abre) {
            let (mut textos, mut iconos) = (vec![], vec![]);
            juntar(j, &mut textos, &mut iconos);
            let mut textos = textos.into_iter();
            let (Some(titulo), detalle) = (textos.next(), textos.next().unwrap_or_default()) else { return };
            let mut previo = vec![];
            juntar(j.en("preview"), &mut previo, &mut vec![]);
            // The last two are its age and "1 of 5".
            previo.truncate(previo.len().saturating_sub(2));
            m.filas.push(Fila { icono: iconos.into_iter().next(), titulo, detalle, previo: previo.join(": "), abre: abre.into() });
        }
        return;
    }
    match j.en("type").texto() {
        "ImageSet" if m.fotos.is_empty() => m.fotos = j.en("images").lista().iter().filter_map(foto).collect(),
        "Image" => m.estado.extend(foto(j)),
        "TextBlock" => {
            let t = j.en("text").texto().trim();
            if t.ends_with('%') {
                m.bateria = t.into();
            } else if m.nombre.is_empty() && j.en("weight").texto().eq_ignore_ascii_case("bolder") && j.en("style").texto() != "heading" {
                m.nombre = t.into();
            }
        }
        _ => {}
    }
    let en_lista = en_lista || j.en("customStyle").texto() == "list";
    hijos(j).for_each(|x| mirar(x, en_lista, m));
}

fn juntar(j: &Json, textos: &mut Vec<String>, iconos: &mut Vec<Vec<u8>>) {
    match j.en("type").texto() {
        "TextBlock" => textos.extend(Some(j.en("text").texto().trim().to_string()).filter(|t| !t.is_empty())),
        "Image" => iconos.extend(foto(j)),
        _ => {}
    }
    hijos(j).for_each(|x| juntar(x, textos, iconos));
}

/// Phone Link writes in its own language, so what is known gets Desktyle's name.
pub fn conocida(abre: &str) -> Option<&'static str> {
    let que = abre.strip_prefix("ms-phone:")?.split('?').next()?;
    [("messages", "Mensajes"), ("calling", "Llamadas"), ("photos", "Fotos"), ("filetransfer", "Enviar archivos")].into_iter().find(|x| x.0 == que).map(|x| x.1)
}

/// How many notices a row like "5 new notifications" speaks of.
pub fn cuantos(f: &Fila<impl Sized>) -> Option<u32> {
    f.abre.starts_with("ms-phone:phonenotifications").then(|| f.detalle.split(' ').next()?.parse().ok())?
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TARJETA: &str = r#"{"type":"AdaptiveCard","body":[
        {"type":"ColumnSet","columns":[{"type":"Column","items":[{"type":"ImageSet","images":[{"type":"Image","url":"data:image/png;base64,YQ=="},{"type":"Image","url":"data:image/png;base64,Yg=="}]}],"selectAction":{"url":"ms-phone:"}}]},
        {"type":"TextBlock","text":"Mi móvil","weight":"Bolder"},
        {"type":"ColumnSet","columns":[{"type":"Column","items":[{"type":"Image","url":"data:image/png;base64,Yw=="}]},{"type":"Column","items":[{"type":"TextBlock","text":"62%"}]}]},
        {"type":"Container","customStyle":"scroll","items":[
            {"type":"Container","customStyle":"list","items":[
                {"type":"ColumnSet","selectAction":{"url":"ms-phone:messages?a=1"},"columns":[{"type":"Column","items":[{"type":"Image","url":"data:image/png;base64,ZA=="}]},{"type":"Column","items":[{"type":"TextBlock","text":"Messages"}]}]},
                {"type":"ColumnSet","selectAction":{"url":"https://malo.example"},"columns":[{"type":"Column","items":[{"type":"TextBlock","text":"Otra"}]}]}]},
            {"type":"TextBlock","text":"Recent","weight":"bolder","style":"heading"},
            {"type":"Container","customStyle":"list","items":[
                {"type":"ColumnSet","selectAction":{"url":"ms-phone:phonenotifications?b"},"columns":[{"type":"Column","items":[{"type":"TextBlock","text":"Correo"},{"type":"TextBlock","text":"5 new notifications"}]}],
                 "preview":{"type":"AdaptiveCard","body":[{"type":"TextBlock","text":"Ana"},{"type":"TextBlock","text":"Hola"},{"type":"TextBlock","text":"2m ago"},{"type":"TextBlock","text":"1 of 5"}]}}]}]}]}"#;

    #[test]
    fn la_tarjeta_de_enlace_movil() {
        let m = leer(TARJETA).unwrap();
        assert_eq!((&*m.nombre, &*m.bateria, m.fotos.len(), m.estado.len()), ("Mi móvil", "62%", 2, 1));
        assert_eq!(m.filas.iter().map(|f| &*f.titulo).collect::<Vec<_>>(), ["Messages", "Correo"]);
        assert_eq!((conocida(&m.filas[0].abre), m.filas[0].reciente(), m.filas[0].icono.as_deref()), (Some("Mensajes"), false, Some(&b"d"[..])));
        assert_eq!((conocida(&m.filas[1].abre), cuantos(&m.filas[1]), &*m.filas[1].previo), (None, Some(5), "Ana: Hola"));
        let c = m.convertir(|b| (b != b"b").then_some(b.len()));
        assert_eq!((c.fotos, c.estado), (vec![1], vec![1]));
    }

    #[test]
    fn sin_telefono_no_hay_nada() {
        assert_eq!(leer("{}"), None);
        assert_eq!(leer("no es json"), None);
    }
}
