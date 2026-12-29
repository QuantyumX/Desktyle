//! Brings the settings from Parcela, the program's old name.

use std::path::Path;

const ANTES: &str = "Parcela";

pub fn traer(nueva: &Path) {
    let vieja = nueva.with_file_name(ANTES);
    if nueva.exists() || !vieja.join("parcela.toml").exists() {
        return;
    }
    let tmp = nueva.with_extension("tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    if copiar(&vieja, &tmp, &|t| cambiar_rutas(t, &vieja.to_string_lossy(), &nueva.to_string_lossy())).is_ok() && std::fs::rename(tmp.join("parcela.toml"), tmp.join("desktyle.toml")).is_ok() {
        let _ = std::fs::rename(&tmp, nueva);
    }
}

fn copiar(de: &Path, a: &Path, cambiar: &dyn Fn(&str) -> String) -> std::io::Result<()> {
    std::fs::create_dir_all(a)?;
    for e in std::fs::read_dir(de)? {
        let (r, destino) = { let e = e?; (e.path(), a.join(e.file_name())) };
        if r.is_dir() {
            copiar(&r, &destino, cambiar)?;
        } else if r.extension().is_some_and(|x| x == "toml") {
            std::fs::write(destino, cambiar(&std::fs::read_to_string(&r)?))?;
        } else {
            std::fs::copy(&r, destino)?;
        }
    }
    Ok(())
}

fn cambiar_rutas(t: &str, vieja: &str, nueva: &str) -> String {
    let doble = |r: &str| r.replace('\\', "\\\\");
    t.replace(&format!("{}\\\\", doble(vieja)), &format!("{}\\\\", doble(nueva))).replace(&format!("{vieja}\\"), &format!("{nueva}\\"))
}

pub fn pasar(args: &[String]) -> bool {
    let Ok(yo) = std::env::current_exe() else { return false };
    let nuevo = yo.with_file_name(crate::actualizar::PROGRAMA);
    let antiguo = yo.file_stem().is_some_and(|n| n.eq_ignore_ascii_case(ANTES));
    antiguo && nuevo.is_file() && std::process::Command::new(nuevo).args(args).spawn().is_ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_trae_los_ajustes_y_sus_rutas() {
        let (v, n) = ("C:\\U\\Roaming\\Parcela", "C:\\U\\Roaming\\Desktyle");
        let t = "a = \"C:\\\\U\\\\Roaming\\\\Parcela\\\\s.wav\"\nb = 'C:\\U\\Roaming\\Parcela\\s.wav'\nc = 'C:\\U\\Parcela\\x'";
        assert_eq!(cambiar_rutas(t, v, n), t.replacen("Roaming\\\\Parcela", "Roaming\\\\Desktyle", 1).replacen("Roaming\\Parcela", "Roaming\\Desktyle", 1));
        let b = std::env::temp_dir().join(format!("mudanza-{}", std::process::id()));
        std::fs::create_dir_all(b.join("Parcela/copias")).unwrap();
        std::fs::write(b.join("Parcela/parcela.toml"), "x = 1").unwrap();
        std::fs::write(b.join("Parcela/copias/1.toml"), "y").unwrap();
        traer(&b.join("Desktyle"));
        assert_eq!(std::fs::read_to_string(b.join("Desktyle/desktyle.toml")).unwrap(), "x = 1");
        assert!(b.join("Desktyle/copias/1.toml").exists() && b.join("Parcela/parcela.toml").exists());
        std::fs::remove_dir_all(b).unwrap();
    }
}
