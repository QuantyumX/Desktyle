//! Drag and drop, compatible with Explorer.

use super::archivos::{self, Operacion};
use super::con;
use crate::modelo::TipoParcela;
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::time::Instant;
use windows::core::{implement, Ref, Result};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoCreateInstance, IDataObject, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::*;
use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper};

thread_local! {
    static PROPIO: RefCell<Option<(u32, Vec<String>)>> = const { RefCell::new(None) };
}

#[implement(IDropTarget)]
struct Destino {
    id: u32,
    sobre: Cell<u32>,
    desde: Cell<Instant>,
    hwnd: HWND,
    rutas: RefCell<Vec<String>>,
    imagen: Option<IDropTargetHelper>,
}

pub fn registrar(hwnd: HWND, id: u32) {
    let imagen = unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok() };
    let d: IDropTarget = Destino { id, sobre: Cell::new(id), desde: Cell::new(Instant::now()), hwnd, rutas: RefCell::new(vec![]), imagen }.into();
    unsafe {
        let _ = RegisterDragDrop(hwnd, &d);
    }
}

/// Invisible window over the desktop that catches drops while Windows icons are hidden.
struct Lamina(Vec<HWND>);

impl Lamina {
    fn poner() -> Lamina {
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::*;
        let areas: Vec<_> = con(|a| if a.iconos_propios() { a.monitores.iter().map(|m| m.area).collect() } else { vec![] }).unwrap_or_default();
        let mut v = Vec::new();
        for r in areas {
            unsafe {
                let estilo = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
                let Ok(h) = CreateWindowExW(estilo, super::panel::CLASE, w!("Desktyle"), WS_POPUP, r.x, r.y, r.w, r.h, None, None, None, None) else { continue };
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA);
                let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                super::escritorio::sobre_el_fondo(h);
                registrar(h, 0);
                v.push(h);
            }
        }
        if !v.is_empty() {
            con(|a| a.ordenar());
        }
        Lamina(v)
    }
}

impl Drop for Lamina {
    fn drop(&mut self) {
        for h in &self.0 {
            unsafe {
                let _ = RevokeDragDrop(*h);
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(*h);
            }
        }
    }
}

pub fn arrastrar(id: u32, claves: Vec<String>, rutas: Vec<String>) {
    PROPIO.with(|p| *p.borrow_mut() = Some((id, claves)));
    let hwnd = con(|a| a.panel(id).map(|p| p.hwnd)).flatten();
    if let Some(h) = hwnd {
        let _lamina = Lamina::poner();
        let _ = archivos::arrastrar(h, &rutas);
    }
    PROPIO.with(|p| *p.borrow_mut() = None);
    con(|a| a.refrescar_pronto());
}

pub fn arrastrar_archivos(ventana: HWND, rutas: &[String]) {
    let _lamina = Lamina::poner();
    let _ = archivos::arrastrar(ventana, rutas);
}

pub fn transferir(ventana: HWND, rutas: &[String], carpeta: &str, elegido: DROPEFFECT, efecto: *mut DROPEFFECT) -> bool {
    let mover = elegido == DROPEFFECT_MOVE;
    if mover {
        unsafe { *efecto = DROPEFFECT_NONE };
    }
    archivos::operar(ventana, rutas, if mover { Operacion::Mover(carpeta) } else { Operacion::Copiar(carpeta) })
}

pub fn efecto(rutas: &[String], destino: &str, teclas: MODIFIERKEYS_FLAGS, permitidos: DROPEFFECT) -> DROPEFFECT {
    let raiz = |r: &str| Path::new(r).components().next().map(|c| c.as_os_str().to_ascii_lowercase());
    let misma = destino.starts_with("::") || rutas.first().is_some_and(|r| raiz(r) == raiz(destino));
    let mover = if teclas.contains(MK_CONTROL) { false } else { teclas.contains(MK_SHIFT) || misma };
    let (a, b) = if mover { (DROPEFFECT_MOVE, DROPEFFECT_COPY) } else { (DROPEFFECT_COPY, DROPEFFECT_MOVE) };
    if permitidos.contains(a) {
        a
    } else if permitidos.contains(b) && b == DROPEFFECT_COPY {
        b
    } else {
        DROPEFFECT_NONE
    }
}

enum Caida {
    Colocar(Option<String>),
    Fuera,
    TraerFuera(String),
    Elemento(String),
    Carpeta(String, Option<String>),
    Nada,
}

impl Destino_Impl {
    fn calcular(&self, pt: &POINTL, marcar: bool) -> Caida {
        let propio = PROPIO.with(|p| p.borrow().clone());
        let rutas = self.rutas.borrow();
        if rutas.is_empty() {
            return Caida::Nada;
        }
        let sobre = con(|a| a.parcela_en(self.id, pt.x, pt.y)).unwrap_or(self.id);
        if self.sobre.get() != sobre {
            self.despejar();
            self.sobre.set(sobre);
            self.desde.set(Instant::now());
        }
        if marcar && self.desde.get().elapsed().as_millis() > 450 {
            con(|a| a.cambiar_pestana(sobre));
        }
        con(|a| {
            let del_escritorio = |r: &String| {
                r.starts_with("::") || Path::new(r).parent().is_some_and(|d| d == a.escritorio || d == a.publico)
            };
            let hay_virtuales = rutas.iter().any(|r| r.starts_with("::"));
            let fuera = || {
                if rutas.iter().all(del_escritorio) {
                    Caida::Fuera
                } else if hay_virtuales {
                    Caida::Nada
                } else {
                    Caida::TraerFuera(a.escritorio.to_string_lossy().into_owned())
                }
            };
            if sobre == 0 {
                return fuera();
            }
            let Some(i) = a.paneles.iter().position(|p| p.id == sobre) else { return Caida::Nada };
            let Some(parcela) = a.cfg.parcela(sobre) else { return Caida::Nada };
            if parcela.tipo == TipoParcela::Widget {
                return Caida::Nada;
            }
            let estilo = &*parcela.estilo(&a.cfg.estilo);
            let de_iconos = parcela.tipo == TipoParcela::Iconos;
            let carpeta = if de_iconos { a.escritorio.to_string_lossy().into_owned() } else { parcela.carpeta.clone() };
            let p = &a.paneles[i];
            let c = POINT { x: pt.x - p.marco.x, y: pt.y - p.marco.y };
            let g = p.cuadricula(estilo);
            let n = p.elementos.len();
            let bajo = g.en(c.x, c.y, n, p.desplazado).filter(|n| {
                let e = &p.elementos[*n];
                (e.carpeta || e.ruta == archivos::PAPELERA) && !rutas.contains(&e.ruta) && {
                    let r = g.celda(*n, p.desplazado);
                    c.x > r.x + r.w / 5 && c.x < r.der() - r.w / 5
                }
            });
            let ins = g.insercion(c.x, c.y, n, p.desplazado);
            let antes_de = p.elementos.get(ins).map(|e| e.clave.clone());
            let bajo = bajo.filter(|_| !hay_virtuales);
            let caida = if let Some(b) = bajo {
                Caida::Elemento(p.elementos[b].ruta.clone())
            } else if parcela.suelta() {
                fuera()
            } else if de_iconos && (rutas.iter().all(del_escritorio) || propio.as_ref().is_some_and(|(o, _)| *o == sobre)) {
                Caida::Colocar(antes_de)
            } else if hay_virtuales || rutas.iter().any(|r| Path::new(r).parent() == Some(Path::new(&carpeta))) {
                Caida::Nada
            } else {
                Caida::Carpeta(carpeta, antes_de)
            };
            if marcar {
                let ins = (de_iconos && !matches!(caida, Caida::Elemento(_) | Caida::Nada)).then_some(ins);
                let p = &mut a.paneles[i];
                let abrir = !p.abierta;
                if p.insertar != ins || p.destino != bajo || abrir {
                    (p.insertar, p.destino, p.abierta) = (ins, bajo, true);
                    a.pintar(i);
                }
            }
            caida
        })
        .unwrap_or(Caida::Nada)
    }

    fn elegir(&self, caida: &Caida, teclas: MODIFIERKEYS_FLAGS, permitidos: DROPEFFECT) -> DROPEFFECT {
        let destino = match caida {
            Caida::Nada => return DROPEFFECT_NONE,
            Caida::Colocar(_) | Caida::Fuera => {
                return [DROPEFFECT_MOVE, DROPEFFECT_COPY, DROPEFFECT_LINK].into_iter().find(|e| permitidos.contains(*e)).unwrap_or(DROPEFFECT_NONE)
            }
            Caida::Elemento(r) | Caida::Carpeta(r, _) | Caida::TraerFuera(r) => r,
        };
        efecto(&self.rutas.borrow(), destino, teclas, permitidos)
    }

    fn limpiar(&self) {
        self.rutas.borrow_mut().clear();
        self.despejar();
    }

    fn despejar(&self) {
        con(|a| {
            if let Some(i) = a.paneles.iter().position(|p| p.id == self.sobre.get()) {
                let p = &mut a.paneles[i];
                (p.insertar, p.destino, p.abierta) = (None, None, false);
                a.pintar(i);
            }
        });
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for Destino_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, pt: &POINTL, efecto: *mut DROPEFFECT) -> Result<()> {
        if let Some(d) = d.as_ref() {
            *self.rutas.borrow_mut() = archivos::rutas_de(d);
        }
        let caida = self.calcular(pt, true);
        unsafe {
            *efecto = self.elegir(&caida, teclas, *efecto);
            if let Some(i) = &self.imagen {
                let _ = i.DragEnter(self.hwnd, d.as_ref(), &POINT { x: pt.x, y: pt.y }, *efecto);
            }
        }
        Ok(())
    }

    fn DragOver(&self, teclas: MODIFIERKEYS_FLAGS, pt: &POINTL, efecto: *mut DROPEFFECT) -> Result<()> {
        let caida = self.calcular(pt, true);
        unsafe {
            *efecto = self.elegir(&caida, teclas, *efecto);
            if let Some(i) = &self.imagen {
                let _ = i.DragOver(&POINT { x: pt.x, y: pt.y }, *efecto);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        if let Some(i) = &self.imagen {
            let _ = unsafe { i.DragLeave() };
        }
        self.limpiar();
        Ok(())
    }

    fn Drop(&self, d: Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, pt: &POINTL, efecto: *mut DROPEFFECT) -> Result<()> {
        let caida = self.calcular(pt, false);
        let permitidos = unsafe { *efecto };
        let elegido = self.elegir(&caida, teclas, permitidos);
        let rutas = self.rutas.borrow().clone();
        self.limpiar();
        unsafe {
            *efecto = elegido;
            if let Some(i) = &self.imagen {
                let _ = i.Drop(d.as_ref(), &POINT { x: pt.x, y: pt.y }, elegido);
            }
        }
        if elegido == DROPEFFECT_NONE {
            return Ok(());
        }
        let ventana = con(|a| a.hwnd).unwrap_or_default();
        let nombres = || rutas.iter().filter_map(|r| Path::new(r).file_name()).map(|n| n.to_string_lossy().into_owned());
        match caida {
            Caida::Nada => {}
            Caida::Colocar(antes_de) => {
                unsafe { *efecto = DROPEFFECT_NONE };
                con(|a| {
                    let claves: Vec<String> = rutas.iter().filter_map(|r| a.items.iter().find(|e| e.ruta == *r)).map(|e| e.clave.clone()).collect();
                    a.colocar(self.sobre.get(), &claves, antes_de.as_deref());
                });
            }
            Caida::Fuera => {
                unsafe { *efecto = DROPEFFECT_NONE };
                con(|a| {
                    let claves: Vec<String> = rutas.iter().filter_map(|r| a.items.iter().find(|e| e.ruta == *r)).map(|e| e.clave.clone()).collect();
                    a.sacar(&claves, POINT { x: pt.x, y: pt.y });
                });
            }
            Caida::TraerFuera(carpeta) => {
                if transferir(ventana, &rutas, &carpeta, elegido, efecto) {
                    con(|a| {
                        a.releer();
                        let claves: Vec<String> = nombres().filter(|n| a.items.iter().any(|e| e.clave == *n)).collect();
                        a.sacar(&claves, POINT { x: pt.x, y: pt.y });
                    });
                }
            }
            Caida::Elemento(ruta) if ruta == archivos::PAPELERA => {
                unsafe { *efecto = DROPEFFECT_NONE };
                archivos::operar(ventana, &rutas, Operacion::Reciclar);
            }
            Caida::Elemento(carpeta) => {
                transferir(ventana, &rutas, &carpeta, elegido, efecto);
            }
            Caida::Carpeta(carpeta, antes_de) => {
                if transferir(ventana, &rutas, &carpeta, elegido, efecto) {
                    con(|a| {
                        a.releer();
                        let claves: Vec<String> = nombres().filter(|n| a.items.iter().any(|e| e.clave == *n)).collect();
                        a.colocar(self.sobre.get(), &claves, antes_de.as_deref());
                    });
                }
            }
        }
        con(|a| a.refrescar_pronto());
        Ok(())
    }
}
