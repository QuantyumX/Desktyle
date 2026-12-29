//! Search inside a container. Live folders also search their subfolders on a thread.

use super::{archivos, con, editor, App};
use crate::geometria::{esc, Rect};
use crate::idioma::t;
use crate::modelo::TipoParcela;
use crate::reglas::{normalizar, Elemento};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const MAX_RESULTADOS: usize = 300;
const MAX_CARPETAS: usize = 4000;

pub struct Busqueda {
    pub id: u32,
    palabras: Vec<String>,
    dentro: Vec<Elemento>,
    hilo: Option<(Receiver<Vec<Elemento>>, Arc<AtomicBool>)>,
}

impl Drop for Busqueda {
    fn drop(&mut self) {
        if let Some((_, parar)) = &self.hilo {
            parar.store(true, Ordering::Relaxed);
        }
    }
}

fn encaja(e: &Elemento, palabras: &[String]) -> bool {
    let n = normalizar(&e.nombre);
    palabras.iter().all(|p| n.contains(p))
}

impl Busqueda {
    pub fn filtrar(&self, mut v: Vec<Elemento>, aviso: Option<String>) -> (Vec<Elemento>, Option<String>) {
        if self.palabras.is_empty() {
            return (v, aviso);
        }
        v.retain(|e| encaja(e, &self.palabras));
        v.extend(self.dentro.iter().cloned());
        (v, Some(t(if self.hilo.is_some() { "Buscando…" } else { "No hay nada con ese nombre" }).to_string()))
    }
}

fn recorrer(raiz: PathBuf, palabras: &[String], parar: &AtomicBool) -> Vec<Elemento> {
    let (mut v, mut cola, mut vistas) = (Vec::new(), std::collections::VecDeque::from([(raiz, String::new())]), 0);
    while let Some((dir, prefijo)) = cola.pop_front() {
        vistas += 1;
        if parar.load(Ordering::Relaxed) || vistas > MAX_CARPETAS {
            break;
        }
        for e in archivos::leer(&dir, &prefijo).unwrap_or_default() {
            if e.carpeta && !std::fs::symlink_metadata(&e.ruta).is_ok_and(|m| m.file_type().is_symlink()) {
                cola.push_back((PathBuf::from(&e.ruta), format!("{}\\", e.clave)));
            }
            if !prefijo.is_empty() && encaja(&e, palabras) {
                v.push(e);
                if v.len() >= MAX_RESULTADOS {
                    return v;
                }
            }
        }
    }
    v
}

pub fn abrir(id: u32) {
    let Some(Some((r, px))) = con(|a| {
        let p = a.panel(id)?;
        let alto = esc(30, p.escala);
        Some((Rect::new(p.marco.x, p.marco.y, p.marco.w, alto), esc(14, p.escala)))
    }) else {
        return;
    };
    con(|a| a.buscar(id, ""));
    editor::abrir_vivo(
        r,
        px,
        move |texto| {
            con(|a| a.buscar(id, texto));
        },
        move |aceptado| {
            let primera = con(|a| {
                let hay = a.busqueda.as_ref().is_some_and(|b| !b.palabras.is_empty());
                let r = a.panel(id).filter(|_| hay && aceptado).and_then(|p| p.elementos.first()).map(|e| e.ruta.clone());
                a.dejar_de_buscar();
                r
            });
            if let Some(r) = primera.flatten() {
                archivos::abrir(&r);
            }
        },
    );
}

impl App {
    fn buscar(&mut self, id: u32, texto: &str) {
        let palabras: Vec<String> = normalizar(texto).split_whitespace().map(String::from).collect();
        let carpeta = self.cfg.parcela(id).filter(|p| p.tipo == TipoParcela::Carpeta).map(|p| PathBuf::from(&p.carpeta));
        let hilo = carpeta.filter(|_| palabras.iter().any(|p| p.chars().count() > 1)).map(|raiz| {
            let parar = Arc::new(AtomicBool::new(false));
            let (tx, rx) = channel();
            let (p, ventana, palabras) = (parar.clone(), self.hwnd.0 as isize, palabras.clone());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(180));
                let v = recorrer(raiz, &palabras, &p);
                if !p.load(Ordering::Relaxed) && tx.send(v).is_ok() {
                    unsafe {
                        let _ = PostMessageW(Some(HWND(ventana as *mut _)), super::M_BUSQUEDA, WPARAM(0), LPARAM(0));
                    }
                }
            });
            (rx, parar)
        });
        self.busqueda = Some(Busqueda { id, palabras, dentro: vec![], hilo });
        if let Some(i) = self.paneles.iter().position(|p| p.id == id) {
            self.paneles[i].desplazado = 0;
        }
        self.ver_busqueda();
    }

    pub fn busqueda_lista(&mut self) {
        let Some(b) = &mut self.busqueda else { return };
        if let Some(v) = b.hilo.as_ref().and_then(|h| h.0.try_recv().ok()) {
            (b.dentro, b.hilo) = (v, None);
            self.ver_busqueda();
        }
    }

    pub fn dejar_de_buscar(&mut self) {
        if self.busqueda.take().is_some() {
            self.ver_busqueda();
        }
    }

    fn ver_busqueda(&mut self) {
        for i in self.repartir() {
            self.pintar(i);
        }
    }
}
