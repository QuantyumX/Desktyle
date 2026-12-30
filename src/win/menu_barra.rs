//! Right-click menu of the Desktyle taskbar.

use super::dock::{self, Pieza};
use super::saltos::{Lista, Salto};
use super::{ajustes, archivos, editar, tecla};
use crate::geometria::Rect;
use crate::idioma::t;
use crate::lienzo::Imagen;
use crate::modelo::Fijado;
use windows::core::Interface;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::{IShellDispatch, Shell};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetForegroundWindow, WM_CLOSE, WM_INPUTLANGCHANGEREQUEST};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Orden {
    Abrir,
    Fijar,
    Quitar,
    Cerrar,
    Tareas,
    Escritorio,
    Cascada,
    Apiladas,
    Paralelo,
    Ajustes,
    Volver,
    Pagina(&'static str),
    Herramienta(&'static str, &'static str),
    Buscar,
    Vista,
    Transparente,
    Restaurar,
    Minimizar,
    CerrarTodo,
    Idioma(isize),
    Salto(usize, usize),
}

pub enum Dibujo {
    Nada,
    Signo(char),
    Programa,
    Salto(usize, usize),
}

pub enum Renglon {
    Linea,
    Grupo(String),
    Orden(Dibujo, String, Orden),
}

pub struct Menu {
    pub sitio: Rect,
    pub pieza: Option<Pieza>,
    pub icono: Option<Imagen>,
    pub listas: Vec<Lista>,
    fijos: Vec<Renglon>,
    ventanas: Vec<isize>,
}

impl Menu {
    pub fn de_pieza(sitio: Rect, p: Pieza) -> Menu {
        let mut fijos = vec![Renglon::Orden(Dibujo::Programa, p.nombre.clone(), Orden::Abrir)];
        fijos.push(if p.fijada {
            Renglon::Orden(Dibujo::Signo('\u{E77A}'), t("Desanclar de la barra de tareas").into(), Orden::Quitar)
        } else {
            Renglon::Orden(Dibujo::Signo('\u{E718}'), t("Anclar a la barra de tareas").into(), Orden::Fijar)
        });
        if !p.ventanas.is_empty() {
            let x = if p.ventanas.len() > 1 { "Cerrar todas las ventanas" } else { "Cerrar ventana" };
            fijos.push(Renglon::Orden(Dibujo::Signo('\u{E8BB}'), t(x).into(), Orden::Cerrar));
        }
        Menu { sitio, pieza: Some(p), icono: None, listas: vec![], fijos, ventanas: vec![] }
    }

    pub fn de_ordenes(sitio: Rect, v: &[Option<(char, &'static str, Orden)>]) -> Menu {
        let uno = |x: &Option<(char, &'static str, Orden)>| match *x {
            None => Renglon::Linea,
            Some((c, x, o)) => Renglon::Orden(if c == ' ' { Dibujo::Nada } else { Dibujo::Signo(c) }, t(x).into(), o),
        };
        Menu { sitio, pieza: None, icono: None, listas: vec![], fijos: v.iter().map(uno).collect(), ventanas: vec![] }
    }

    pub fn de_ventanas(sitio: Rect, ventanas: Vec<isize>) -> Menu {
        let v = [
            Some((' ', "Restaurar todas las ventanas", Orden::Restaurar)),
            Some((' ', "Minimizar todas las ventanas", Orden::Minimizar)),
            None,
            Some(('\u{E8BB}', "Cerrar todas las ventanas", Orden::CerrarTodo)),
        ];
        Menu { ventanas, ..Menu::de_ordenes(sitio, &v) }
    }

    pub fn de_idiomas(sitio: Rect, idiomas: Vec<(String, isize, bool)>, ventana: isize) -> Menu {
        let mut m = Menu::de_ordenes(sitio, &[None, Some((' ', "Preferencias de idioma", Orden::Pagina("ms-settings:regionlanguage")))]);
        let v = idiomas.into_iter().map(|(x, n, si)| Renglon::Orden(if si { Dibujo::Signo('\u{E73E}') } else { Dibujo::Nada }, x, Orden::Idioma(n)));
        m.fijos.splice(0..0, v);
        m.ventanas = vec![ventana];
        m
    }

    pub fn renglones(&self, tope: usize) -> Vec<Renglon> {
        let cuantos = repartir(&self.listas.iter().map(|l| l.saltos.len()).collect::<Vec<_>>(), tope.saturating_sub(self.fijos.len() + self.listas.len() + 1));
        let mut v = vec![];
        for (i, (l, n)) in self.listas.iter().zip(cuantos).enumerate().filter(|x| x.1 .1 > 0) {
            v.push(Renglon::Grupo(l.nombre.clone()));
            v.extend(l.saltos.iter().take(n).enumerate().map(|(j, s)| Renglon::Orden(Dibujo::Salto(i, j), s.texto.clone(), Orden::Salto(i, j))));
        }
        if !v.is_empty() {
            v.push(Renglon::Linea);
        }
        v.extend(self.fijos.iter().map(|r| match r {
            Renglon::Orden(d, x, o) => Renglon::Orden(
                match d {
                    Dibujo::Signo(c) => Dibujo::Signo(*c),
                    Dibujo::Programa => Dibujo::Programa,
                    _ => Dibujo::Nada,
                },
                x.clone(),
                *o,
            ),
            _ => Renglon::Linea,
        }));
        v
    }

    pub fn salto(&self, i: usize, j: usize) -> Option<&Salto> {
        self.listas.get(i)?.saltos.get(j)
    }

    pub fn hacer(&self, o: Orden) {
        match (o, &self.pieza) {
            (Orden::Tareas, _) => archivos::administrador_de_tareas(),
            (Orden::Escritorio, _) => unsafe { tecla::con_windows(Some(b'D')) },
            (Orden::Cascada | Orden::Apiladas | Orden::Paralelo, _) => ordenar(o),
            (Orden::Ajustes, _) => ajustes::abrir_tareas(),
            (Orden::Volver, _) => editar(|c| c.tareas.activo = false),
            (Orden::Pagina(r), _) => archivos::abrir(r),
            (Orden::Salto(i, j), _) => {
                if let Some(s) = self.salto(i, j) {
                    s.abrir();
                }
            }
            (Orden::Herramienta(x, con), _) => archivos::herramienta(x, con),
            (Orden::Buscar, _) => editar(|c| c.tareas.buscar = !c.tareas.buscar),
            (Orden::Vista, _) => editar(|c| c.tareas.vista = !c.tareas.vista),
            (Orden::Transparente, _) => editar(|c| c.tareas.alternar_transparente()),
            (Orden::Restaurar, _) => self.ventanas.iter().rev().for_each(|h| unsafe { dock::traer_delante(*h) }),
            (Orden::Minimizar, _) => self.ventanas.iter().for_each(|h| dock::alternar(*h, true)),
            (Orden::CerrarTodo, _) => cerrar(&self.ventanas),
            (Orden::Idioma(n), _) => self.ventanas.iter().for_each(|h| unsafe {
                let _ = SetForegroundWindow(dock::hwnd(*h));
                let _ = PostMessageW(Some(dock::hwnd(*h)), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(n));
            }),
            (Orden::Abrir, Some(p)) => archivos::abrir(&p.ruta),
            (Orden::Fijar, Some(p)) => editar(|c| c.tareas.fijados.push(Fijado { nombre: p.nombre.clone(), ruta: p.ruta.clone() })),
            (Orden::Quitar, Some(p)) => editar(|c| c.tareas.fijados.retain(|f| f.ruta != p.ruta)),
            (Orden::Cerrar, Some(p)) => cerrar(&p.ventanas),
            _ => {}
        }
    }
}

fn cerrar(v: &[isize]) {
    v.iter().for_each(|h| unsafe {
        let _ = PostMessageW(Some(dock::hwnd(*h)), WM_CLOSE, WPARAM(0), LPARAM(0));
    });
}

fn repartir(v: &[usize], tope: usize) -> Vec<usize> {
    let mut v = v.to_vec();
    while v.iter().sum::<usize>() > tope {
        let Some(m) = v.iter_mut().max() else { break };
        *m -= 1;
    }
    v
}

fn ordenar(o: Orden) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(s) = CoCreateInstance::<_, IDispatch>(&Shell, None, CLSCTX_ALL).and_then(|s| s.cast::<IShellDispatch>()) {
            let _ = match o {
                Orden::Cascada => s.CascadeWindows(),
                Orden::Apiladas => s.TileHorizontally(),
                _ => s.TileVertically(),
            };
        }
        CoUninitialize();
    });
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn se_recorta_la_lista_mas_larga() {
        assert_eq!(super::repartir(&[10, 3], 8), [5, 3]);
        assert_eq!(super::repartir(&[2, 3], 8), [2, 3]);
        assert_eq!(super::repartir(&[4], 0), [0]);
    }
}
