//! Position editor for the pop-ups.

use super::ajustes::paleta;
use super::emergente::{de_siempre, pantalla_de};
use super::texto::{Texto, Tipo};
use super::ui::{Paleta, CUERPO, DETALLE, TITULO};
use super::util::*;
use super::widgets::Datos;
use super::{editar, probar_emergente};
use crate::color::Color;
use crate::geometria::{del_hueco, en_hueco, esc, pegar, Rect};
use crate::idioma::t;
use crate::lienzo::{Imagen, Lienzo};
use crate::modelo::*;
use std::cell::RefCell;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASE: windows::core::PCWSTR = w!("ParcelaColocar");
const VELO: u32 = 212 << 24 | 9 << 16 | 11 << 8 | 17;

struct Marco {
    r: Rect,
    pantalla: usize,
    dibujo: Imagen,
}

#[derive(Clone, Copy, PartialEq)]
enum Que {
    Marco(usize),
    Guardar,
    Cancelar,
    Volver,
}

struct Colocar {
    hwnd: HWND,
    cfg: Config,
    pantallas: Vec<Monitor>,
    zona: Rect,
    buf: Bufer,
    texto: Texto,
    marcos: [Marco; 4],
    elegido: usize,
    agarre: Option<(i32, i32)>,
    guias: (Option<i32>, Option<i32>),
    sobre: Option<Que>,
    mandos: Rect,
}

thread_local! {
    static COLOCAR: RefCell<Option<Colocar>> = const { RefCell::new(None) };
}

fn con_el<R>(f: impl FnOnce(&mut Colocar) -> R) -> Option<R> {
    COLOCAR.with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.as_mut().map(f)))
}

pub fn abierto() -> bool {
    COLOCAR.with(|c| c.try_borrow().map_or(true, |c| c.is_some()))
}

pub fn empezar(cfg: Config, mut pantallas: Vec<Monitor>) {
    if abierto() || pantallas.is_empty() {
        return;
    }
    let m = |i| unsafe { GetSystemMetrics(i) };
    let zona = Rect::new(m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN), m(SM_CXVIRTUALSCREEN), m(SM_CYVIRTUALSCREEN));
    for p in &mut pantallas {
        (p.area.x, p.area.y) = (p.area.x - zona.x, p.area.y - zona.y);
    }
    let Some(buf) = Bufer::nuevo(zona.w, zona.h) else { return };
    let estilo = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
    let titulo = windows::core::HSTRING::from(t("Personalizar posición"));
    let Ok(hwnd) = (unsafe { CreateWindowExW(estilo, CLASE, &titulo, WS_POPUP, zona.x, zona.y, zona.w, zona.h, None, None, None, None) }) else { return };
    let vacio = || Marco { r: Rect::default(), pantalla: 0, dibujo: Imagen::default() };
    let mut c = Colocar {
        hwnd,
        cfg,
        pantallas,
        zona,
        buf,
        texto: Texto::nuevo(),
        marcos: [vacio(), vacio(), vacio(), vacio()],
        elegido: 0,
        agarre: None,
        guias: (None, None),
        sobre: None,
        mandos: Rect::default(),
    };
    c.situar();
    c.apartar_mandos();
    c.pintar();
    COLOCAR.set(Some(c));
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
}

fn cerrar() {
    if let Some(c) = COLOCAR.take() {
        unsafe {
            let _ = DestroyWindow(c.hwnd);
        }
    }
}

fn guardar() {
    let Some((sitios, avisos, teclas)) = con_el(|c| (c.sitios(), c.sitio(2), c.sitio(3))) else { return };
    cerrar();
    editar(|c| {
        (c.emergente.sitios, c.emergente.avisos.sitio) = (Some(sitios), Some(avisos));
        c.emergente.avisos.de_teclas.sitio = Some(teclas);
    });
    probar_emergente();
}

impl Colocar {
    fn escala(&self) -> f32 {
        self.pantallas[0].escala
    }

    fn situar(&mut self) {
        let sitios = self.cfg.emergente.sitios.clone();
        let avisos = self.cfg.emergente.avisos.clone();
        for i in 0..4 {
            let suyo = match i {
                0 => sitios.as_ref().map(|s| &s.cancion),
                1 => sitios.as_ref().map(|s| &s.volumen),
                2 => avisos.sitio.as_ref(),
                _ => avisos.de_teclas.sitio.as_ref(),
            };
            let nombre = suyo.map_or("", |s| &s.pantalla);
            let cual = pantalla_de(&self.pantallas, nombre).and_then(|m| self.pantallas.iter().position(|p| p == m)).unwrap_or(0);
            self.dibujar(i, cual);
            let Monitor { area, escala, .. } = self.pantallas[cual];
            let (w, h) = (self.marcos[i].r.w, self.marcos[i].r.h);
            let mut r = match suyo {
                Some(s) => en_hueco(area, w, h, (s.x, s.y)),
                None if i > 1 => super::avisos::de_siempre(&avisos, i == 3, area, w, h, escala),
                None => de_siempre(&self.cfg.emergente, area, w, h, escala),
            };
            if suyo.is_none() && i == 1 {
                let salto = self.marcos[0].r.h + esc(64, escala);
                r.y += if self.cfg.emergente.abajo { -salto } else { salto };
            }
            self.marcos[i].r = r;
        }
    }

    fn dibujar(&mut self, i: usize, pantalla: usize) {
        let e = &self.cfg.emergente;
        let escala = self.pantallas[pantalla].escala * if i == 3 { e.avisos.de_teclas.tamano } else { e.tamano } as f32 / 100.;
        let img = match i {
            2 => super::avisos::muestra(&mut self.texto, &self.cfg, escala, &super::avisos::ejemplo()),
            3 => super::avisos::muestra(&mut self.texto, &self.cfg, escala, &super::avisos::ejemplo_de_teclas()),
            _ => super::emergente::muestra(&mut self.texto, &self.cfg, escala, i == 1, &mut Datos::ejemplo()),
        };
        let m = &mut self.marcos[i];
        (m.r.w, m.r.h) = (img.w, img.h);
        (m.pantalla, m.dibujo) = (pantalla, img);
    }

    fn sitio(&self, i: usize) -> Sitio {
        let m = &self.marcos[i];
        let p = &self.pantallas[m.pantalla];
        let (x, y) = del_hueco(p.area, m.r);
        Sitio { pantalla: if p.principal { String::new() } else { p.nombre.clone() }, x, y }
    }

    fn sitios(&self) -> Sitios {
        Sitios { cancion: self.sitio(0), volumen: self.sitio(1) }
    }

    fn orden(&self) -> [usize; 4] {
        [1, 2, 3, 4].map(|n| (self.elegido + n) % 4)
    }

    fn apartar_mandos(&mut self) {
        let (a, s) = (self.pantallas[0].area, self.escala());
        let (w, h) = (esc(460, s).min(a.w), esc(158, s));
        let en = |parte: i32| Rect::new(a.x + (a.w - w) / 2, a.y + (a.h - h) * parte / 100, w, h);
        let libre = |r: &Rect| {
            let r = r.dentro(-esc(30, s));
            self.marcos.iter().all(|m| !m.r.pisa(&r))
        };
        self.mandos = [50, 20, 80, 35, 65].map(en).into_iter().find(libre).unwrap_or(en(50));
    }

    fn botones(&self) -> [(Que, Rect, &'static str); 3] {
        let (s, m) = (self.escala(), self.mandos);
        let (y, h, hueco) = (m.aba() - esc(50, s), esc(34, s), esc(8, s));
        let (g, c, v) = (esc(116, s), esc(100, s), esc(180, s));
        let x = m.x + esc(20, s);
        [
            (Que::Guardar, Rect::new(x, y, g, h), "Guardar"),
            (Que::Cancelar, Rect::new(x + g + hueco, y, c, h), "Cancelar"),
            (Que::Volver, Rect::new(m.der() - esc(20, s) - v, y, v, h), "Volver a empezar"),
        ]
    }

    fn en(&self, x: i32, y: i32) -> Option<Que> {
        self.orden().into_iter().rev().find(|i| self.marcos[*i].r.contiene(x, y)).map(Que::Marco).or_else(|| self.botones().iter().find(|b| b.1.contiene(x, y)).map(|b| b.0))
    }

    fn mover(&mut self, r: Rect, pantalla: usize, con_iman: bool) {
        let i = self.elegido;
        if self.marcos[i].pantalla != pantalla {
            self.dibujar(i, pantalla);
        }
        let p = &self.pantallas[pantalla];
        let (margen, cerca) = (esc(16, p.escala), if con_iman { esc(8, p.escala) } else { -1 });
        let r = Rect { w: self.marcos[i].r.w, h: self.marcos[i].r.h, ..r };
        let lejos = |o: &Rect| (o.x + o.w / 2 - r.x - r.w / 2).abs() + (o.y + o.h / 2 - r.y - r.h / 2).abs();
        let otro = (0..4).filter(|j| *j != i && self.marcos[*j].pantalla == pantalla).map(|j| self.marcos[j].r).min_by_key(lejos);
        let (r, vertical, horizontal) = pegar(r, p.area, otro, margen, cerca);
        self.marcos[i].r = r;
        self.guias = (vertical, horizontal);
    }

    fn pulsar(&mut self, x: i32, y: i32) -> Option<Que> {
        let que = self.en(x, y);
        if let Some(Que::Marco(i)) = que {
            self.elegido = i;
            self.agarre = Some((x - self.marcos[i].r.x, y - self.marcos[i].r.y));
            unsafe { SetCapture(self.hwnd) };
            self.pintar();
        }
        que
    }

    fn raton(&mut self, x: i32, y: i32) {
        if let Some((dx, dy)) = self.agarre {
            let cual = self.pantallas.iter().position(|p| p.area.contiene(x, y)).unwrap_or(self.marcos[self.elegido].pantalla);
            let libre = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            self.mover(Rect::new(x - dx, y - dy, 0, 0), cual, !libre);
            return self.pintar();
        }
        let sobre = self.en(x, y);
        if sobre != self.sobre {
            self.sobre = sobre;
            self.pintar();
        }
    }

    fn soltar(&mut self) {
        if self.agarre.take().is_some() {
            self.guias = (None, None);
            self.apartar_mandos();
            self.pintar();
        }
    }

    fn empujar(&mut self, dx: i32, dy: i32) {
        let m = &self.marcos[self.elegido];
        let paso = if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 { 10 } else { 1 };
        self.mover(Rect::new(m.r.x + dx * paso, m.r.y + dy * paso, 0, 0), m.pantalla, false);
        self.apartar_mandos();
        self.pintar();
    }

    fn volver(&mut self) {
        self.cfg.emergente.sin_sitios();
        self.situar();
        self.apartar_mandos();
        self.pintar();
    }

    fn pintar(&mut self) {
        let p: Paleta = paleta(&self.cfg.estilo);
        let (s, botones, orden) = (self.escala(), self.botones(), self.orden());
        let blanco = Color::BLANCO;
        let px = self.buf.px();
        px.fill(VELO);
        let mut l = Lienzo::nuevo(self.zona.w, self.zona.h, px);
        let texto = &mut self.texto;
        let mut escribir = |l: &mut Lienzo, que: &str, r: Rect, px: i32, negrita: bool, color: Color, alin: Alineacion, varias: bool, s: f32| {
            texto.dibujar(l, que, r, &Tipo { familia: "Segoe UI", px: esc(px, s), negrita, color, alfa: 255, alin, varias, sombra: false });
        };

        let m = self.mandos;
        if self.agarre.is_none() {
            l.caja(m, 14. * s, p.fondo, 255);
            l.contorno(m, 14. * s, s.max(1.), p.texto, 36);
            let x = m.x + esc(20, s);
            let w = m.w - esc(40, s);
            escribir(&mut l, t("Personalizar posición"), Rect::new(x, m.y + esc(14, s), w, esc(26, s)), TITULO, true, p.texto, Alineacion::Izquierda, false, s);
            let nota = t("Arrastra cada panel a su sitio. Con Ctrl no se pega a los márgenes.");
            escribir(&mut l, nota, Rect::new(x, m.y + esc(42, s), w, esc(56, s)), DETALLE, false, p.tenue, Alineacion::Izquierda, true, s);
            for (que, r, nombre) in botones {
                let fondo = if que == Que::Guardar { p.acento } else { p.control };
                let fondo = if self.sobre == Some(que) { fondo.mezcla(p.texto, 0.12) } else { fondo };
                l.caja(r, 8. * s, fondo, 255);
                let color = if que == Que::Guardar { fondo.contraste() } else { p.texto };
                escribir(&mut l, t(nombre), r, CUERPO, que == Que::Guardar, color, Alineacion::Centro, false, s);
            }
        }

        let a = self.pantallas[self.marcos[self.elegido].pantalla].area;
        let fino = esc(1, s).max(1);
        if let Some(x) = self.guias.0 {
            l.caja(Rect::new(x - fino / 2, a.y, fino, a.h), 0., p.acento, 200);
        }
        if let Some(y) = self.guias.1 {
            l.caja(Rect::new(a.x, y - fino / 2, a.w, fino), 0., p.acento, 200);
        }

        for i in orden {
            let m = &self.marcos[i];
            let s = self.pantallas[m.pantalla].escala;
            let vivo = i == self.elegido || self.sobre == Some(Que::Marco(i));
            l.imagen(&m.dibujo, m.r.x, m.r.y, 255);
            let (aire, grosor) = (esc(6, s), if vivo { 2. * s } else { s.max(1.) });
            l.contorno(m.r.dentro(-aire), 14. * s, grosor, if vivo { p.acento } else { blanco }, if vivo { 255 } else { 130 });
            let e = &self.cfg.emergente;
            let (nombre, puesto) = [(t("Canción"), e.musica), (t("Volumen"), e.volumen), (t("Avisos"), e.avisos.otros()), (t("Mayúsculas y números"), e.avisos.teclas)][i];
            let nombre = if puesto { nombre.to_string() } else { format!("{nombre} ({})", t("apagado")) };
            let alto = esc(20, s);
            let arriba = m.r.y - aire - alto - esc(3, s);
            let y = if arriba >= self.pantallas[m.pantalla].area.y { arriba } else { m.r.aba() + aire + esc(3, s) };
            escribir(&mut l, &nombre, Rect::new(m.r.x, y, m.r.w, alto), DETALLE, true, if vivo { p.acento.mezcla(blanco, 0.35) } else { blanco }, Alineacion::Izquierda, false, s);
        }

        unsafe {
            let mezcla = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let (punto, tamano) = (POINT { x: self.zona.x, y: self.zona.y }, SIZE { cx: self.zona.w, cy: self.zona.h });
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&punto), Some(&tamano), Some(self.buf.dc), Some(&POINT::default()), COLORREF(0), Some(&mezcla), ULW_ALPHA);
        }
    }
}

pub unsafe extern "system" fn proceso(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = punto(lp);
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_SETCURSOR => {
            let c = match con_el(|c| (c.agarre.is_some(), c.sobre)) {
                Some((true, _)) | Some((_, Some(Que::Marco(_)))) => IDC_SIZEALL,
                Some((_, Some(_))) => IDC_HAND,
                _ => IDC_ARROW,
            };
            SetCursor(LoadCursorW(None, c).ok());
            return LRESULT(1);
        }
        WM_LBUTTONDOWN => match con_el(|c| c.pulsar(x, y)).flatten() {
            Some(Que::Guardar) => guardar(),
            Some(Que::Cancelar) => cerrar(),
            Some(Que::Volver) => {
                con_el(|c| c.volver());
            }
            _ => {}
        },
        WM_MOUSEMOVE => {
            con_el(|c| c.raton(x, y));
        }
        WM_LBUTTONUP => {
            con_el(|c| c.soltar());
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => {
            con_el(|c| c.soltar());
        }
        WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
            VK_ESCAPE => cerrar(),
            VK_RETURN => guardar(),
            VK_TAB => {
                con_el(|c| {
                    c.elegido = (c.elegido + 1) % 3;
                    c.pintar();
                });
            }
            k => {
                let paso = match k {
                    VK_LEFT => (-1, 0),
                    VK_RIGHT => (1, 0),
                    VK_UP => (0, -1),
                    VK_DOWN => (0, 1),
                    _ => return LRESULT(0),
                };
                con_el(|c| c.empujar(paso.0, paso.1));
            }
        },
        WM_DISPLAYCHANGE | WM_CLOSE => cerrar(),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
