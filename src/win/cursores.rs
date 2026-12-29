//! Applies Desktyle's cursors while it runs. The user's own come back on exit.

use super::App;
use crate::cursores::{archivo, TODOS};
use crate::geometria::esc;
use crate::modelo::Cursores;
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::UI::WindowsAndMessaging::*;

fn marca(dir: &Path) -> PathBuf {
    dir.join("cursores-puestos")
}

pub fn quitar(dir: &Path) {
    if marca(dir).exists() {
        unsafe {
            let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, Default::default());
        }
        let _ = std::fs::remove_file(marca(dir));
    }
}

fn poner(dir: &Path, c: &Cursores, lado: i32) -> std::io::Result<()> {
    let temporal = std::env::temp_dir().join("parcela-cursor.tmp");
    std::fs::write(marca(dir), "")?;
    let cargar = |r: &Path| unsafe { LoadImageW(None, &HSTRING::from(r.as_os_str()), IMAGE_CURSOR, lado, lado, LR_LOADFROMFILE) };
    for (cual, numero, nombre) in TODOS {
        let suyo = c.propios.get(nombre).and_then(|r| cargar(Path::new(r)).ok());
        unsafe {
            let h = match suyo {
                Some(h) => h,
                None => {
                    std::fs::write(&temporal, archivo(cual, c, lado))?;
                    cargar(&temporal)?
                }
            };
            SetSystemCursor(HCURSOR(h.0), SYSTEM_CURSOR_ID(numero))?;
        }
    }
    let _ = std::fs::remove_file(&temporal);
    Ok(())
}

impl App {
    /// Windows restores its cursors when the display or theme changes.
    pub fn cursores_al_dia(&mut self, otra_vez: bool) {
        let c = &self.cfg.cursores;
        super::estela::al_dia(c, &self.monitores);
        self.escuchar_clics();
        let c = &self.cfg.cursores;
        if !c.activo {
            self.cursores = None;
            return quitar(&self.dir);
        }
        let escala = self.monitores.iter().find(|m| m.principal).map_or(1., |m| m.escala);
        let quiere = (Cursores { guardado: None, clic: Default::default(), estela: Default::default(), clics: vec![], estelas: vec![], ..c.clone() }, esc(c.tamano, escala).clamp(16, 256));
        if otra_vez || self.cursores.as_ref() != Some(&quiere) {
            if let Err(e) = poner(&self.dir, &quiere.0, quiere.1) {
                self.apuntes.push(format!("Cursores: {e}"));
            }
            self.cursores = Some(quiere);
        }
    }
}
