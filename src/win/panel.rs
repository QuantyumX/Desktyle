//! A container on screen: window, drawing and gestures.

use super::movimiento;
use super::iconos::Iconos;
use super::texto::{Texto, Tipo};
use super::util::*;
use super::widgets::{self, Boton, Datos};
use super::{animar, archivos, con, App};
use crate::color::Color;
use crate::idioma::t;
use crate::geometria::*;
use crate::lienzo::{pct, Lienzo};
use crate::modelo::*;
use crate::reglas::Elemento;
use crate::transicion::NORMAL;
use std::collections::HashSet;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: windows::core::PCWSTR = w!("ParcelaPanel");

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Zona {
    #[default]
    Nada,
    Titulo,
    Pestana(usize),
    Buscar,
    Menu,
    Icono(usize),
    Vacio,
    Borde(Bordes),
    Boton(Boton),
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Gesto {
    #[default]
    Nada,
    Mover { dx: i32, dy: i32 },
    Estirar { b: Bordes, ini: Rect, x: i32, y: i32 },
    Pulsar { i: usize, x: i32, y: i32 },
    Lazo { x: i32, y: i32, x2: i32, y2: i32 },
    Pestana { id: u32, x: i32, y: i32 },
    Volumen,
}

fn nombre_de(z: Zona) -> Option<&'static str> {
    match z {
        Zona::Buscar => Some(t("Buscar")),
        Zona::Menu => Some(t("Opciones")),
        Zona::Boton(b) => b.nombre(),
        _ => None,
    }
}

fn recuadro(x: i32, y: i32, x2: i32, y2: i32) -> Rect {
    Rect::new(x.min(x2), y.min(y2), (x - x2).abs().max(1), (y - y2).abs().max(1))
}

pub struct Panel {
    pub id: u32,
    pub hwnd: HWND,
    pub marco: Rect,
    pub escala: f32,
    pub elementos: Vec<Elemento>,
    pub sitios: Vec<Rect>,
    pub aviso: Option<String>,
    pub pestanas: Vec<(u32, String)>,
    pub recibe: bool,
    pub tapado: Option<Tapar>,
    pub fuera_de_capturas: bool,
    pub desplazado: i32,
    pub sobre: Zona,
    pub elegidos: HashSet<String>,
    pub gesto: Gesto,
    pub abierta: bool,
    era_plegada: Option<bool>,
    pub insertar: Option<usize>,
    pub destino: Option<usize>,
    pub visible: bool,
    pub cubierta: bool,
    pub mes: i32,
    pub sello: i64,
    capa: Vec<u32>,
}

enum Despues {
    Nada,
    Abrir(Vec<String>),
    MenuPanel,
    Buscar,
    Pulsar(Boton),
    Tareas,
    MenuIcono(Vec<String>),
    Arrastrar(Vec<String>, Vec<String>),
}

impl Panel {
    pub fn crear(id: u32) -> Option<Panel> {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASE,
                w!("Desktyle"),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                None,
                None,
            )
            .ok()?
        };
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, id as isize) };
        super::soltar::registrar(hwnd, id);
        Some(Panel {
            id,
            hwnd,
            marco: Rect::default(),
            escala: 1.,
            elementos: vec![],
            sitios: vec![],
            aviso: None,
            pestanas: vec![],
            recibe: false,
            tapado: None,
            fuera_de_capturas: false,
            desplazado: 0,
            sobre: Zona::Nada,
            elegidos: HashSet::new(),
            gesto: Gesto::Nada,
            abierta: false,
            era_plegada: None,
            insertar: None,
            destino: None,
            visible: false,
            cubierta: false,
            mes: 0,
            sello: 0,
            capa: vec![],
        })
    }

    pub fn plegada(&self, p: &Parcela, e: &Estilo) -> bool {
        p.plegada && e.titulo_visible && !self.abierta
    }

    pub fn tamano(&self, p: &Parcela, e: &Estilo) -> (i32, i32) {
        let h = if self.plegada(p, e) { esc(e.alto_titulo(), self.escala) } else { self.marco.h };
        (self.marco.w, h)
    }

    pub fn cuadricula(&self, e: &Estilo) -> Cuadricula {
        let mut g = Cuadricula::nueva(e, (self.marco.w, self.marco.h), self.escala);
        if !self.sitios.is_empty() {
            g.zona = Rect::new(0, 0, self.marco.w, self.marco.h);
            g.libres = self.sitios.clone();
        }
        g
    }

    pub fn px_icono(&self, e: &Estilo) -> i32 {
        esc(e.icono, self.escala)
    }

    fn zona(&self, p: &Parcela, e: &Estilo, x: i32, y: i32, bloqueada: bool) -> Zona {
        let (w, h) = self.tamano(p, e);
        let marco = Rect::new(0, 0, w, h);
        if !marco.contiene(x, y) {
            return Zona::Nada;
        }
        if p.suelta() {
            return self.cuadricula(e).en(x, y, self.elementos.len(), 0).map_or(Zona::Nada, Zona::Icono);
        }
        let mut b = borde_en(marco, x, y, esc(6, self.escala));
        if self.plegada(p, e) {
            (b.arr, b.aba) = (false, false);
        }
        if b.alguno() && !bloqueada {
            return Zona::Borde(b);
        }
        let titulo = esc(e.alto_titulo(), self.escala);
        if y < titulo {
            let pestana = || self.rectos(w, titulo).iter().position(|r| r.contiene(x, y));
            if p.admite_pestanas() && x >= w - 2 * titulo && x < w - titulo {
                return Zona::Buscar;
            }
            return if x >= w - titulo { Zona::Menu } else { pestana().map_or(Zona::Titulo, Zona::Pestana) };
        }
        if let Some(q) = &p.widget {
            let z = widgets::zona(e, w, h, self.escala);
            return widgets::botones(q, z, self.escala).into_iter().find(|b| b.1.contiene(x, y)).map_or(Zona::Vacio, |b| Zona::Boton(b.0));
        }
        match self.cuadricula(e).en(x, y, self.elementos.len(), self.desplazado) {
            Some(i) => Zona::Icono(i),
            None => Zona::Vacio,
        }
    }

    fn rectos(&self, w: i32, titulo: i32) -> Vec<Rect> {
        let n = self.pestanas.len() as i32;
        if n == 0 {
            return vec![];
        }
        let (x0, hueco) = (esc(6, self.escala), esc(3, self.escala));
        let ancho = ((w - 2 * titulo - x0 - esc(12, self.escala)) / n).clamp(esc(14, self.escala), esc(130, self.escala));
        (0..n).map(|i| Rect::new(x0 + i * ancho, esc(5, self.escala), ancho - hueco, titulo - esc(8, self.escala))).collect()
    }

    pub fn pestana_en(&self, e: &Estilo, x: i32, y: i32) -> Option<u32> {
        let v = self.rectos(self.marco.w, esc(e.alto_titulo(), self.escala));
        v.iter().position(|r| r.contiene(x - self.marco.x, y - self.marco.y)).map(|i| self.pestanas[i].0)
    }

    pub fn ajustar_desplazamiento(&mut self, e: &Estilo) {
        self.desplazado = self.desplazado.clamp(0, self.cuadricula(e).max_desplazamiento(self.elementos.len()));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pintar(&mut self, p: &Parcela, e: &Estilo, texto: &mut Texto, iconos: &mut Iconos, datos: &mut Datos, solo_onda: bool) {
        self.ajustar_desplazamiento(e);
        let (w, h) = self.tamano(p, e);
        let Some(mut buf) = Bufer::nuevo(w, h) else { return };
        let dc = buf.dc;
        let musica = p.widget.as_ref().filter(|q| q.clase == Clase::Musica && !self.plegada(p, e));
        if solo_onda && musica.is_some() && self.capa.len() == buf.px().len() {
            buf.px().copy_from_slice(&self.capa);
        } else {
            self.dibujar(&mut Lienzo::nuevo(w, h, buf.px()), p, e, texto, iconos, datos);
            self.capa = if musica.is_some() { buf.px().to_vec() } else { vec![] };
        }
        if let Some(q) = musica {
            widgets::onda(&mut Lienzo::nuevo(w, h, buf.px()), q, e, widgets::zona(e, w, h, self.escala), self.escala, &datos.cuadro);
        }
        self.atenuar(e, buf.px());
        let cinta = self.borde(p, e, &mut buf);
        let r = Rect { h, ..self.marco };
        let plegada = self.plegada(p, e);
        if self.visible && self.era_plegada.is_some_and(|x| x != plegada) && animar::activas() {
            let titulo = esc(e.alto_titulo(), self.escala);
            let abierta = if plegada { self.imagen_abierta(p, e, texto, iconos, datos) } else { Some(buf.px().to_vec()) };
            if let Some(v) = abierta {
                animar::plegar(self.hwnd, r, v, if plegada { (self.marco.h, titulo) } else { (titulo, h) }, NORMAL);
            }
        }
        self.era_plegada = Some(plegada);
        unsafe {
            if !animar::recoger(self.hwnd, r, || buf.px().to_vec()) {
                poner_capa_ya(self.hwnd, r, (0, 0), dc, 255);
            }
        }
        movimiento::seguir(self.hwnd, cinta, buf, r, 255);
    }

    pub fn imagen(&self, p: &Parcela, e: &Estilo, texto: &mut Texto, iconos: &mut Iconos, datos: &mut Datos) -> Option<(Rect, Vec<u32>)> {
        let (w, h) = self.tamano(p, e);
        let mut buf = Bufer::nuevo(w, h)?;
        self.dibujar(&mut Lienzo::nuevo(w, h, buf.px()), p, e, texto, iconos, datos);
        self.atenuar(e, buf.px());
        self.borde(p, e, &mut buf);
        Some((Rect { h, ..self.marco }, buf.px().to_vec()))
    }

    fn atenuar(&self, e: &Estilo, px: &mut [u32]) {
        if self.en_reposo(e) {
            crate::lienzo::atenuar_todo(px, e.reposo as u32);
        }
    }

    fn en_reposo(&self, e: &Estilo) -> bool {
        e.reposo < 100 && self.sobre == Zona::Nada && self.gesto == Gesto::Nada && self.insertar.is_none()
    }

    fn borde(&self, p: &Parcela, e: &Estilo, buf: &mut Bufer) -> Option<movimiento::Cinta> {
        let r = Rect::new(0, 0, buf.w, buf.h);
        if p.suelta() { None } else { movimiento::borde(buf, r, e, self.escala, if self.en_reposo(e) { e.reposo } else { 100 }) }
    }

    fn imagen_abierta(&mut self, p: &Parcela, e: &Estilo, texto: &mut Texto, iconos: &mut Iconos, datos: &mut Datos) -> Option<Vec<u32>> {
        let antes = std::mem::replace(&mut self.abierta, true);
        let v = self.imagen(p, e, texto, iconos, datos);
        self.abierta = antes;
        v.map(|v| v.1)
    }

    fn dibujar(&self, l: &mut Lienzo, p: &Parcela, e: &Estilo, texto: &mut Texto, iconos: &mut Iconos, datos: &mut Datos) {
        let s = |v: i32| esc(v, self.escala);
        let todo = Rect::new(0, 0, l.w, l.h);
        if !p.suelta() {
            movimiento::marco(l, todo, e, self.escala, self.plegada(p, e));
        }
        let dentro = self.sobre != Zona::Nada;

        if e.titulo_visible {
            let alto = s(e.alto_titulo());
            let margen = s(12.max(e.redondeo / 2));
            let boton = Rect::new(l.w - alto, 0, alto, alto);
            let tipo = Tipo {
                familia: &e.fuente,
                px: s(e.titulo_tamano),
                negrita: e.titulo_negrita,
                color: e.titulo_color,
                alfa: 255,
                alin: e.titulo_alineacion,
                varias: false,
                sombra: e.texto_sombra,
            };
            let lupa = dentro && p.admite_pestanas();
            let der = if lupa { 2 * alto } else { alto };
            let izq = if e.titulo_alineacion == Alineacion::Centro { der } else { margen };
            if self.recibe {
                l.caja(Rect::new(0, 0, l.w, alto).dentro(s(3)), s(8) as f32, e.acento.toque(), 110);
            }
            if self.pestanas.is_empty() {
                texto.dibujar(l, &p.nombre, Rect::new(izq, 0, l.w - izq - der, alto), &tipo);
            }
            for (i, r) in self.rectos(l.w, alto).into_iter().enumerate() {
                let (id, nombre) = &self.pestanas[i];
                let (activa, encima) = (*id == p.id, self.sobre == Zona::Pestana(i));
                if activa || encima {
                    l.caja(r, s(7) as f32, e.titulo_color, if activa { 38 } else { 18 });
                }
                if activa {
                    l.caja(Rect::new(r.x + s(8), r.aba() - s(2), r.w - s(16), s(2)), 1., e.acento.toque(), 255);
                }
                let t = Tipo { alin: Alineacion::Centro, alfa: if activa { 255 } else { 165 }, ..tipo };
                texto.dibujar(l, nombre, Rect::new(r.x + s(6), r.y, r.w - s(12), r.h - s(1)), &t);
            }
            if dentro {
                if self.sobre == Zona::Menu {
                    l.caja(boton.dentro(s(5)), s(6) as f32, e.acento.toque(), 70);
                }
                if lupa {
                    let b = Rect { x: boton.x - alto, ..boton };
                    if self.sobre == Zona::Buscar {
                        l.caja(b.dentro(s(5)), s(6) as f32, e.acento.toque(), 70);
                    }
                    let (k, cx, cy) = (self.escala, (b.x + b.w / 2) as f32 - self.escala, (b.y + b.h / 2) as f32 - self.escala);
                    l.arco(cx, cy, 4. * k, 1.6 * k, 0., 1., e.titulo_color, 210);
                    l.trazo(&[(cx + 3. * k, cy + 3. * k), (cx + 6. * k, cy + 6. * k)], 1.8 * k, |_| e.titulo_color, 210);
                }
                let c = (boton.x + boton.w / 2, boton.y + boton.h / 2);
                for d in [-1, 0, 1] {
                    l.circulo(c.0 + d * s(5), c.1, s(3) / 2 + 1, e.titulo_color, 210);
                }
            } else if self.plegada(p, e) && !self.elementos.is_empty() {
                let t = Tipo { alin: Alineacion::Centro, negrita: false, px: s(e.titulo_tamano - 1), alfa: 170, ..tipo };
                texto.dibujar(l, &self.elementos.len().to_string(), boton, &t);
            }
        }
        if self.plegada(p, e) {
            return;
        }

        if let Some(w) = &p.widget {
            let z = widgets::zona(e, l.w, l.h, self.escala);
            if w.clase == Clase::Correo && self.tapado.is_some_and(|t| t != Tapar::Capturas) {
                let t = Tipo { familia: &e.fuente, px: s(e.texto_tamano + 1), negrita: false, color: e.texto_color, alfa: 150, alin: Alineacion::Centro, varias: true, sombra: e.texto_sombra };
                return texto.dibujar(l, crate::idioma::t("Modo privado"), Rect { y: z.y + z.h / 2 - s(10), h: s(20), ..z }, &t);
            }
            let sobre = if let Zona::Boton(b) = self.sobre { Some(b) } else { None };
            return widgets::dibujar(l, texto, w, e, z, self.escala, datos, self.mes, sobre);
        }

        let g = self.cuadricula(e);
        let tipo = Tipo {
            familia: &e.fuente,
            px: s(e.texto_tamano),
            negrita: false,
            color: e.texto_color,
            alfa: 255,
            alin: Alineacion::Centro,
            varias: e.lineas > 1,
            sombra: e.texto_sombra,
        };
        if self.elementos.is_empty() {
            let t = self.aviso.as_deref().unwrap_or(crate::idioma::t(match p.tipo {
                TipoParcela::Iconos => "Arrastra aquí lo que quieras",
                TipoParcela::Widget | TipoParcela::Sueltos => "",
                TipoParcela::Carpeta => "Esta carpeta está vacía",
            }));
            texto.dibujar(l, t, g.zona, &Tipo { alfa: 140, varias: g.zona.h > s(60), ..tipo });
        }
        let antes = l.recortar(Rect::new(0, g.zona.y, l.w, g.zona.h));
        let ico = self.px_icono(e);
        for (i, el) in self.elementos.iter().enumerate() {
            let c = g.celda(i, self.desplazado);
            if c.aba() < g.zona.y {
                continue;
            }
            if c.y > g.zona.aba() {
                break;
            }
            let elegido = self.elegidos.contains(&el.clave);
            let alfa = if self.destino == Some(i) {
                130
            } else {
                elegido as u8 * 80 + (self.sobre == Zona::Icono(i)) as u8 * 40
            };
            if p.suelta() {
                l.caja(c, 0., Color(0, 0, 0), 1);
            }
            if alfa > 0 {
                l.caja(c, s(7) as f32, e.acento.toque(), alfa);
                if elegido {
                    l.contorno(c, s(7) as f32, 1., e.acento.toque(), 150);
                }
            }
            let lista = e.vista == Vista::Lista;
            let hueco = if lista {
                Rect::new(c.x + s(6), c.y + (c.h - ico) / 2, ico, ico)
            } else {
                Rect::new(c.x + (c.w - ico) / 2, c.y + s(6), ico, ico)
            };
            if self.tapado == Some(Tapar::Todo) {
                l.caja(hueco.dentro(ico / 10), ico as f32 * 0.18, e.texto_color, 46);
            } else {
            match iconos.pedir(&el.ruta, ico, el.modificado) {
                Some(img) => l.imagen(&img, hueco.x + (ico - img.w) / 2, hueco.y + (ico - img.h) / 2, 255),
                None => l.caja(hueco.dentro(ico / 8), s(6) as f32, e.texto_color, 24),
            }
            }
            if matches!(self.tapado, Some(Tapar::Todo | Tapar::Nombres)) {
                if e.nombres || lista {
                    let r = if lista { Rect::new(hueco.der() + s(10), c.y + (c.h - s(8)) / 2, s(110), s(8)) } else { Rect::new(c.x + c.w / 6, hueco.aba() + s(8), c.w * 2 / 3, s(8)) };
                    l.caja(r, s(4) as f32, e.texto_color, 60);
                }
            } else if e.nombres || lista {
                if lista {
                    let x = hueco.der() + s(10);
                    let r = Rect::new(x, c.y, c.der() - x - s(4), c.h);
                    texto.dibujar(l, &el.nombre, r, &Tipo { alin: Alineacion::Izquierda, varias: false, ..tipo });
                } else {
                    let y = hueco.aba() + s(4);
                    texto.dibujar(l, &el.nombre, Rect::new(c.x + s(2), y, c.w - s(4), s(Cuadricula::alto_nombre(e))), &tipo);
                }
            }
        }
        if let Some(i) = self.insertar {
            let c = g.celda(i, self.desplazado);
            let r = if g.columnas == 1 {
                Rect::new(g.zona.x, (c.y - s(2)).max(g.zona.y), g.zona.w, s(3))
            } else if i > 0 && i as i32 % g.columnas == 0 {
                let a = g.celda(i - 1, self.desplazado);
                Rect::new(a.der(), a.y, s(3), a.h)
            } else {
                Rect::new((c.x - s(3)).max(0), c.y, s(3), c.h)
            };
            l.caja(r, s(2) as f32, e.acento.toque(), 255);
        }
        if let Gesto::Lazo { x, y, x2, y2 } = self.gesto {
            let r = recuadro(x, y, x2, y2);
            l.caja(r, s(3) as f32, e.acento.toque(), 50);
            l.contorno(r, s(3) as f32, 1., e.acento.toque(), 200);
        }
        l.recorte = antes;

        let max = g.max_desplazamiento(self.elementos.len());
        if max > 0 && dentro {
            let largo = (g.zona.h as i64 * g.zona.h as i64 / (g.zona.h + max) as i64).max(s(20) as i64) as i32;
            let y = g.zona.y + ((g.zona.h - largo) as i64 * self.desplazado as i64 / max as i64) as i32;
            l.caja(Rect::new(l.w - s(6), y, s(3), largo), s(2) as f32, e.texto_color, 110);
        }
    }

    pub fn en_recuadro(&self, e: &Estilo, r: Rect) -> HashSet<String> {
        let g = self.cuadricula(e);
        let (y, aba) = (r.y.max(g.zona.y), r.aba().min(g.zona.aba()));
        let r = Rect { y, h: aba - y, ..r };
        (0..self.elementos.len()).filter(|i| r.h > 0 && g.celda(*i, self.desplazado).pisa(&r)).map(|i| self.elementos[i].clave.clone()).collect()
    }
}

pub fn marco(l: &mut Lienzo, r: Rect, e: &Estilo, escala: f32, solo_titulo: bool) {
    cuerpo(l, r, e, escala, solo_titulo);
    contorno(l, r, e, escala);
}

pub fn contorno(l: &mut Lienzo, r: Rect, e: &Estilo, escala: f32) {
    let (radio, grosor, alfa) = (e.redondeo as f32 * escala, e.borde_grosor as f32 * escala, pct(e.borde_opacidad));
    match e.borde_color {
        ColorBorde::Uno => l.contorno(r, radio, grosor, e.borde, alfa),
        c => l.contorno_de(r, radio, grosor, alfa, |v| c.en(e.borde, e.borde_final, v)),
    }
}

pub fn cuerpo(l: &mut Lienzo, r: Rect, e: &Estilo, escala: f32, solo_titulo: bool) {
    let radio = e.redondeo as f32 * escala;
    let alfa = pct(e.opacidad).max(1);
    if e.degradado {
        l.caja_degradada(r, radio, e.fondo, e.fondo_final, e.hacia, alfa);
    } else {
        l.caja(r, radio, e.fondo, alfa);
    }
    if e.titulo_visible && e.titulo_opacidad > 0 {
        let alto = if solo_titulo { r.h } else { esc(e.alto_titulo(), escala).min(r.h) };
        let antes = l.recortar(Rect::new(r.x, r.y, r.w, alto));
        l.caja(r, radio, e.titulo_fondo, pct(e.titulo_opacidad));
        l.recorte = antes;
    }
}

fn pulsada(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let id = GetWindowLongPtrW(h, GWLP_USERDATA) as u32;
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_SETCURSOR => return LRESULT(1),
        WM_RBUTTONDOWN => {
            con(|a| a.inicio_cerrar());
        }
        _ => {}
    }
    let despues = con(|a| {
        let i = a.paneles.iter().position(|p| p.id == id)?;
        let r = raton(a, i, m, wp, lp);
        if m == WM_LBUTTONDOWN {
            match a.paneles.get(i).map(|p| &p.gesto) {
                Some(Gesto::Pulsar { .. }) => a.inicio_esperar(true),
                _ => a.inicio_cerrar(),
            }
        }
        r
    })
    .flatten();
    match despues {
        None => DefWindowProcW(h, m, wp, lp),
        Some(d) => {
            ejecutar(id, d);
            LRESULT(0)
        }
    }
}

fn ejecutar(id: u32, d: Despues) {
    match d {
        Despues::Nada => {}
        Despues::Abrir(rutas) => rutas.iter().for_each(|r| archivos::abrir(r)),
        Despues::MenuPanel => super::menu_de_panel(id),
        Despues::Buscar => super::buscar::abrir(id),
        Despues::Tareas => archivos::administrador_de_tareas(),
        Despues::Pulsar(b) => super::pulsar(id, b),
        Despues::MenuIcono(rutas) => super::menu_de_iconos(id, rutas),
        Despues::Arrastrar(claves, rutas) => super::soltar::arrastrar(id, claves, rutas),
    }
}

fn raton(a: &mut App, i: usize, m: u32, wp: WPARAM, lp: LPARAM) -> Option<Despues> {
    let id = a.paneles[i].id;
    let bloqueada = a.cfg.general.bloquear;
    let un_clic = a.cfg.general.un_clic;
    let parcela = a.cfg.parcela(id)?.clone();
    let estilo = parcela.estilo(&a.cfg.estilo).into_owned();
    let widget = parcela.clase();
    let p = &mut a.paneles[i];
    let (x, y) = punto(lp);
    let parte = |p: &Panel, b: Boton| parcela.widget.as_ref().and_then(|w| widgets::parte(w, widgets::zona(&estilo, p.marco.w, p.marco.h, p.escala), p.escala, b, x));
    let zona = |p: &Panel| p.zona(&parcela, &estilo, x, y, bloqueada);
    match m {
        WM_MOUSEMOVE => {
            let c = cursor();
            match p.gesto {
                Gesto::Mover { dx, dy } => {
                    let r = Rect { x: c.x - dx, y: c.y - dy, ..p.marco };
                    a.mover(i, r, Bordes::TODOS);
                    a.marcar_union(id, true);
                }
                Gesto::Volumen => {
                    let n = parte(p, Boton::Volumen)?;
                    a.volumen_poner(n);
                }
                Gesto::Pestana { id: cual, x: x0, y: y0 } => {
                    let titulo = esc(estilo.alto_titulo(), p.escala);
                    if let Zona::Pestana(n) = zona(p) {
                        let otra = p.pestanas[n].0;
                        if otra != cual && (x - x0).abs() > 4 {
                            a.cambiar_puesto(cual, otra);
                        }
                    } else if !bloqueada && ((y - y0).abs() > titulo || x < -titulo || x > p.marco.w + titulo) {
                        p.gesto = Gesto::Nada;
                        a.sacar_pestana(cual);
                    }
                }
                Gesto::Estirar { b, ini, x, y } => {
                    let min = (esc(LADO_MIN, p.escala), esc(ALTO_MIN, p.escala));
                    let r = estirar(ini, b, c.x - x, c.y - y, min);
                    a.mover(i, r, b);
                    a.pintar(i);
                }
                Gesto::Pulsar { i: n, x: x0, y: y0 } => {
                    let umbral = unsafe { GetSystemMetrics(SM_CXDRAG) }.max(4);
                    if (x - x0).abs() > umbral || (y - y0).abs() > umbral {
                        p.gesto = Gesto::Nada;
                        unsafe {
                            let _ = ReleaseCapture();
                        }
                        let clave = p.elementos.get(n)?.clave.clone();
                        if !p.elegidos.contains(&clave) {
                            p.elegidos = HashSet::from([clave]);
                        }
                        let (claves, rutas) = a.elegidas(id);
                        return Some(Despues::Arrastrar(claves, rutas));
                    }
                }
                Gesto::Lazo { x: x0, y: y0, .. } => {
                    p.gesto = Gesto::Lazo { x: x0, y: y0, x2: x, y2: y };
                    p.elegidos = p.en_recuadro(&estilo, recuadro(x0, y0, x, y));
                    a.pintar(i);
                }
                Gesto::Nada => {
                    let z = zona(p);
                    poner_cursor(z);
                    if p.sobre == Zona::Nada {
                        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: p.hwnd, dwHoverTime: 0 };
                        unsafe {
                            let _ = TrackMouseEvent(&mut t);
                        }
                    }
                    if z != p.sobre {
                        if p.sobre == Zona::Nada {
                            a.va_a_atenuarse(i);
                        }
                        let p = &mut a.paneles[i];
                        p.sobre = z;
                        if parcela.plegada && parcela.abrir_al_pasar && !p.abierta && matches!(z, Zona::Titulo | Zona::Pestana(_)) {
                            unsafe { SetTimer(Some(p.hwnd), 1, 220, None) };
                        }
                        let (h, nombre) = (p.hwnd, nombre_de(z));
                        a.pintar(i);
                        a.letrero_sobre(h, nombre);
                    }
                }
            }
        }
        WM_MOUSELEAVE => {
            a.va_a_atenuarse(i);
            let p = &mut a.paneles[i];
            p.sobre = Zona::Nada;
            if p.abierta {
                p.abierta = false;
            }
            let h = p.hwnd;
            a.pintar(i);
            a.letrero_sobre(h, None);
        }
        WM_TIMER => {
            unsafe {
                let _ = KillTimer(Some(p.hwnd), 1);
            }
            if parcela.plegada && p.sobre != Zona::Nada && p.gesto == Gesto::Nada {
                p.abierta = true;
                a.pintar(i);
            }
        }
        WM_LBUTTONDOWN => {
            let c = cursor();
            let ctrl = pulsada(VK_CONTROL);
            let z = zona(p);
            let mut junto = ctrl;
            match z {
                Zona::Borde(b) => p.gesto = Gesto::Estirar { b, ini: p.marco, x: c.x, y: c.y },
                Zona::Pestana(n) => p.gesto = Gesto::Pestana { id: p.pestanas[n].0, x, y },
                Zona::Titulo if !bloqueada => p.gesto = Gesto::Mover { dx: c.x - p.marco.x, dy: c.y - p.marco.y },
                Zona::Vacio if widget.is_none() && !p.elementos.is_empty() && (estilo.titulo_visible || bloqueada || ctrl) => {
                    p.gesto = Gesto::Lazo { x, y, x2: x, y2: y }
                }
                Zona::Vacio if !bloqueada && (!estilo.titulo_visible || widget.is_some()) => {
                    p.gesto = Gesto::Mover { dx: c.x - p.marco.x, dy: c.y - p.marco.y }
                }
                Zona::Boton(Boton::Volumen) => p.gesto = Gesto::Volumen,
                Zona::Icono(n) => {
                    let clave = p.elementos[n].clave.clone();
                    junto |= p.elegidos.contains(&clave);
                    if ctrl {
                        if !p.elegidos.remove(&clave) {
                            p.elegidos.insert(clave);
                        }
                    } else if !p.elegidos.contains(&clave) {
                        p.elegidos = HashSet::from([clave]);
                    }
                    p.gesto = Gesto::Pulsar { i: n, x, y };
                }
                _ => {}
            }
            if !matches!(z, Zona::Icono(_)) {
                p.elegidos.clear();
                junto = false;
            }
            if p.gesto != Gesto::Nada {
                unsafe { SetCapture(p.hwnd) };
            }
            let nivel = if p.gesto == Gesto::Volumen { parte(p, Boton::Volumen) } else { None };
            if !junto {
                a.soltar_otras(i);
            }
            nivel.into_iter().for_each(|n| a.volumen_poner(n));
            a.escuchar_clics();
            a.pintar(i);
        }
        WM_LBUTTONUP => {
            let gesto = std::mem::take(&mut p.gesto);
            unsafe {
                let _ = ReleaseCapture();
            }
            match gesto {
                Gesto::Lazo { .. } => {
                    a.escuchar_clics();
                    a.pintar(i);
                }
                Gesto::Mover { .. } => match a.marcar_union(id, false) {
                    Some(otra) => {
                        let antes = a.cfg.clone();
                        a.cfg.juntar(id, otra);
                        a.cambio(antes);
                    }
                    None => a.fijar_sitio(i, Bordes::TODOS),
                },
                Gesto::Pestana { id: cual, .. } => a.cambiar_pestana(cual),
                Gesto::Estirar { b, .. } => a.fijar_sitio(i, b),
                Gesto::Pulsar { i: n, .. } if !pulsada(VK_CONTROL) => {
                    let e = p.elementos.get(n)?;
                    let (clave, ruta) = (e.clave.clone(), e.ruta.clone());
                    p.elegidos = HashSet::from([clave]);
                    a.soltar_otras(i);
                    if un_clic {
                        a.paneles[i].elegidos.clear();
                        a.pintar(i);
                        return Some(Despues::Abrir(vec![ruta]));
                    }
                    a.pintar(i);
                }
                Gesto::Nada if zona(p) == Zona::Menu => return Some(Despues::MenuPanel),
                Gesto::Nada if zona(p) == Zona::Buscar => return Some(Despues::Buscar),
                Gesto::Nada => {
                    if let Zona::Boton(b) = zona(p) {
                        if let (Boton::Avance, Some(n), Some(w)) = (b, parte(p, b), &parcela.widget) {
                            a.musica_ir(w.fuente, n);
                        }
                        return Some(Despues::Pulsar(b));
                    }
                }
                _ => {}
            }
        }
        WM_CAPTURECHANGED => {
            match std::mem::take(&mut p.gesto) {
                Gesto::Lazo { .. } => a.pintar(i),
                Gesto::Mover { .. } => {
                    a.marcar_union(0, false);
                    a.fijar_sitio(i, Bordes::TODOS);
                }
                Gesto::Estirar { b, .. } => a.fijar_sitio(i, b),
                _ => {}
            }
        }
        WM_LBUTTONDBLCLK => match zona(p) {
            Zona::Titulo | Zona::Pestana(_) => {
                p.abierta = false;
                if let Some(q) = a.cfg.parcela_mut(id) {
                    q.plegada = !q.plegada;
                }
                a.cfg.seguir_a(id);
                a.guardar_pronto();
                a.pintar(i);
            }
            Zona::Vacio if matches!(widget, Some(Clase::Monitor | Clase::Diagnostico)) => return Some(Despues::Tareas),
            Zona::Icono(n) if !un_clic => return Some(Despues::Abrir(vec![p.elementos[n].ruta.clone()])),
            _ => {}
        },
        WM_RBUTTONUP => {
            if let Zona::Icono(n) = zona(p) {
                let clave = p.elementos[n].clave.clone();
                if !p.elegidos.contains(&clave) {
                    p.elegidos = HashSet::from([clave]);
                    a.soltar_otras(i);
                }
                let rutas = a.elegidas(id).1;
                a.pintar(i);
                return Some(Despues::MenuIcono(rutas));
            }
            if parcela.suelta() {
                return Some(Despues::Nada);
            }
            return Some(Despues::MenuPanel);
        }
        WM_MOUSEWHEEL if parcela.suelta() => {}
        WM_MOUSEWHEEL => {
            let pasos = (wp.0 >> 16) as i16 as i32;
            if let Some(clase) = widget {
                if clase == Clase::Musica {
                    a.volumen_rueda(pasos > 0);
                } else if clase == Clase::Calendario {
                    p.mes = (p.mes - pasos.signum()).clamp(-1200, 1200);
                    a.pintar(i);
                }
                return Some(Despues::Nada);
            }
            if wp.0 & 8 != 0 {
                let e = a.cfg.parcela_mut(id)?.estilo.get_or_insert_with(|| estilo.clone());
                e.icono_de_windows = false;
                e.icono = (e.icono + pasos.signum() * 4).clamp(16, 160);
                a.guardar_pronto();
                a.pintar(i);
                return Some(Despues::Nada);
            }
            p.desplazado -= pasos * esc(90, p.escala) / 120;
            p.ajustar_desplazamiento(&estilo);
            a.pintar(i);
        }
        _ => return None,
    }
    Some(Despues::Nada)
}

fn poner_cursor(z: Zona) {
    let id = match z {
        Zona::Borde(b) if (b.izq && b.arr) || (b.der && b.aba) => IDC_SIZENWSE,
        Zona::Borde(b) if (b.der && b.arr) || (b.izq && b.aba) => IDC_SIZENESW,
        Zona::Borde(b) if b.izq || b.der => IDC_SIZEWE,
        Zona::Borde(_) => IDC_SIZENS,
        Zona::Boton(_) | Zona::Buscar => IDC_HAND,
        _ => IDC_ARROW,
    };
    unsafe {
        SetCursor(LoadCursorW(None, id).ok());
    }
}
