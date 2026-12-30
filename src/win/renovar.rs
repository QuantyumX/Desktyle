//! Installs what is in `actualizacion`. The old version keeps watch and rolls back if the new one fails to start.

use super::util::ancho;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::core::PWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn base() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

pub fn carpeta() -> Option<PathBuf> {
    base().map(|b| b.join("actualizacion")).filter(|c| c.is_dir())
}

pub fn preparar(version: &str, nombre: &str, b: &[u8]) -> std::io::Result<()> {
    let c = base().ok_or(std::io::ErrorKind::NotFound)?.join("actualizacion");
    std::fs::create_dir_all(&c)?;
    std::fs::write(c.join(nombre), b)?;
    std::fs::write(c.join("listo"), version)
}

pub fn comprobar() -> bool {
    let (Some(b), Some(c)) = (base(), carpeta()) else { return false };
    let listo = c.join("listo");
    let version = std::fs::read_to_string(&listo).unwrap_or_default();
    if !listo.exists() || std::fs::remove_file(&listo).is_err() {
        return false;
    }
    let mut archivos = Vec::new();
    recorrer(&c, &c, &mut archivos);
    if archivos.is_empty() || sustituir(&b, &c, &archivos).is_err() {
        return false;
    }
    RELEVADA.store(true, Ordering::Relaxed);
    let _ = std::fs::remove_dir(&c);
    let nueva = b.join(PROGRAMA);
    if archivos.iter().any(|a| a.as_os_str().eq_ignore_ascii_case(PROGRAMA)) {
        let vieja = b.join("anterior");
        let lista: String = archivos.iter().map(|a| format!("\n{}", a.display())).collect();
        let marca = vieja.join(PENDIENTE);
        if std::fs::write(&marca, format!("{}{lista}", version.trim())).is_ok() {
            if Command::new(vieja.join(PROGRAMA)).arg("--vigilar").spawn().is_ok() {
                return true;
            }
            let _ = std::fs::remove_file(marca);
        }
    }
    Command::new(nueva).arg("--renovada").spawn().is_ok()
}

const PROGRAMA: &str = crate::actualizar::PROGRAMA;
const PENDIENTE: &str = "pendiente";

static RELEVADA: AtomicBool = AtomicBool::new(false);

pub fn confirmar() {
    if RELEVADA.load(Ordering::Relaxed) {
        return;
    }
    if let Some(b) = base() {
        let _ = std::fs::remove_file(b.join("anterior").join(PENDIENTE));
    }
}

pub fn vigilar() {
    let Some(vieja) = base() else { return };
    let (Some(b), marca) = (vieja.parent().map(Path::to_path_buf), vieja.join(PENDIENTE)) else { return };
    let Ok(que) = std::fs::read_to_string(&marca) else { return };
    let abierta = Command::new(b.join(PROGRAMA)).arg("--renovada").spawn();
    if let Ok(mut p) = abierta {
        for _ in 0..180 {
            std::thread::sleep(Duration::from_millis(500));
            if !marca.exists() {
                return;
            }
            if matches!(p.try_wait(), Ok(Some(_))) {
                break;
            }
        }
        let _ = p.kill();
        let _ = p.wait();
        if !marca.exists() {
            return;
        }
    }
    let mut lineas = que.lines();
    let version = lineas.next().unwrap_or_default().to_string();
    let archivos: Vec<PathBuf> = lineas.map(PathBuf::from).collect();
    devolver(&b, &archivos);
    let _ = std::fs::remove_file(&marca);
    let _ = Command::new(b.join(PROGRAMA)).args(["--devuelta", &version]).spawn();
}

fn devolver(base: &Path, archivos: &[PathBuf]) {
    let vieja = base.join("anterior");
    for r in archivos {
        let (destino, copia) = (base.join(r), vieja.join(r));
        if !copia.exists() {
            continue;
        }
        let apartada = copia.with_extension("fallida");
        let _ = std::fs::remove_file(&apartada);
        if std::fs::rename(&destino, &apartada).is_ok() || !destino.exists() {
            let _ = std::fs::rename(&copia, &destino);
        }
    }
}

fn recorrer(raiz: &Path, dir: &Path, v: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            recorrer(raiz, &p, v);
        } else if let Ok(r) = p.strip_prefix(raiz) {
            v.push(r.to_path_buf());
        }
    }
}

/// A running program can't be overwritten, but it can be moved. All files are replaced or none.
fn sustituir(base: &Path, nueva: &Path, archivos: &[PathBuf]) -> std::io::Result<()> {
    let vieja = base.join("anterior");
    let mut hechos: Vec<&PathBuf> = Vec::new();
    let uno = |r: &PathBuf| -> std::io::Result<bool> {
        let (destino, copia) = (base.join(r), vieja.join(r));
        for p in [&destino, &copia] {
            std::fs::create_dir_all(p.parent().unwrap_or(base))?;
        }
        let habia = destino.exists();
        if habia {
            let _ = std::fs::remove_file(&copia);
            std::fs::rename(&destino, &copia)?;
        }
        if let Err(e) = std::fs::rename(nueva.join(r), &destino) {
            if habia {
                let _ = std::fs::rename(&copia, &destino);
            }
            return Err(e);
        }
        Ok(habia)
    };
    for r in archivos {
        match uno(r) {
            Ok(true) => hechos.push(r),
            Ok(false) => {}
            Err(e) => {
                for h in hechos {
                    let _ = std::fs::rename(base.join(h), nueva.join(h));
                    let _ = std::fs::rename(vieja.join(h), base.join(h));
                }
                return Err(e);
            }
        }
    }
    Ok(())
}

pub fn ruta_de(ventana: HWND) -> String {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(ventana, Some(&mut pid)) };
    unsafe { super::dock::archivo_de(pid) }
}

pub fn relevar(ventana: HWND, forzar: bool) -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(ventana, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid) else { return false };
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let ruta = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).map(|_| String::from_utf16_lossy(&b[..n as usize]));
        let mia = std::env::current_exe().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let otra = forzar || ruta.is_ok_and(|r| ancho(&r.to_lowercase()) != ancho(&mia));
        let libre = otra && {
            let _ = PostMessageW(Some(ventana), WM_CLOSE, WPARAM(0), LPARAM(0));
            WaitForSingleObject(p, 10_000) == WAIT_OBJECT_0
        };
        let _ = CloseHandle(p);
        libre
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cambia_todo_o_nada() {
        let b = std::env::temp_dir().join(format!("parcela-prueba-{}", std::process::id()));
        let n = b.join("actualizacion");
        std::fs::create_dir_all(n.join("modulos")).unwrap();
        std::fs::write(b.join("a"), "1").unwrap();
        std::fs::write(n.join("a"), "2").unwrap();
        std::fs::write(n.join("modulos/b"), "2").unwrap();
        let mut v = Vec::new();
        recorrer(&n, &n, &mut v);
        sustituir(&b, &n, &v).unwrap();
        let lee = |r: &str| std::fs::read_to_string(b.join(r)).unwrap();
        assert_eq!((lee("a"), lee("anterior/a"), lee("modulos/b")), ("2".into(), "1".into(), "2".into()));
        devolver(&b, &v);
        assert_eq!((lee("a"), lee("anterior/a.fallida"), lee("modulos/b")), ("1".into(), "2".into(), "2".into()));
        std::fs::write(b.join("a"), "2").unwrap();
        std::fs::write(n.join("a"), "3").unwrap();
        assert!(sustituir(&b, &n, &["a".into(), "no-existe".into()]).is_err());
        assert_eq!((lee("a"), lee("actualizacion/a")), ("2".into(), "3".into()));
        std::fs::remove_dir_all(&b).unwrap();
    }
}
