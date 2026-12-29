//! Wallpaper module. A separate program, so closing it frees all its memory and a crash doesn't affect Desktyle.

#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod efectos;
mod escena;
mod espacio;
mod opciones;
mod pagina;
mod particulas;
mod sombreador;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../sonido.rs"]
mod sonido;
#[cfg(windows)]
mod animacion;
#[cfg(windows)]
mod capas;
#[cfg(windows)]
mod dibujo;
#[cfg(windows)]
mod pantalla;
#[cfg(windows)]
mod registro;
#[cfg(windows)]
mod vigia;
#[cfg(windows)]
mod video;
#[cfg(windows)]
mod web;

#[cfg(windows)]
fn main() {
    let o = opciones::Opciones::leer(std::env::args().skip(1));
    registro::apuntar(format!("Fondos {}, archivo .{}", env!("CARGO_PKG_VERSION"), o.archivo.rsplit('.').next().unwrap_or_default()));
    let codigo = pantalla::ejecutar(o);
    registro::apuntar(format!("Termina con {codigo}"));
    std::process::exit(codigo);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Este módulo solo funciona en Windows.");
}
