//! Detects the Windows key pressed alone.

#[derive(Default)]
pub struct Tecla {
    sola: bool,
    arrastra: bool,
}

impl Tecla {
    pub fn baja(&mut self, ya: bool, otra: bool, raton: bool) {
        if !ya {
            (self.sola, self.arrastra) = (!otra, raton);
        }
    }

    pub fn otra(&mut self) {
        self.sola = false;
    }

    pub fn sube(&mut self, raton: bool) -> bool {
        std::mem::take(&mut self.sola) && (!raton || self.arrastra)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_cuenta_si_va_sola() {
        let mut t = Tecla::default();
        t.baja(false, false, false);
        t.baja(true, false, false);
        assert!(t.sube(false));
        assert!(!t.sube(false));
        t.baja(false, false, false);
        t.otra();
        t.baja(true, false, false);
        assert!(!t.sube(false));
        t.baja(false, true, false);
        assert!(!t.sube(false));
        t.baja(false, false, false);
        t.otra();
        t.baja(false, false, false);
        assert!(t.sube(false));
        t.baja(false, false, true);
        assert!(t.sube(true));
        t.baja(false, false, true);
        assert!(t.sube(false));
        t.baja(false, false, false);
        assert!(!t.sube(true));
    }
}
