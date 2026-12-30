#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod actualizar;
mod atajos;
mod avisos;
mod ayuda;
mod barra;
mod biblioteca;
mod boton;
mod color;
mod comentarios;
mod correo;
mod cursores;
mod dock;
mod efectos;
mod equipo;
mod estela;
mod explicado;
mod exif;
mod fechas;
mod geometria;
mod idioma;
mod inicio;
mod instalador;
mod opciones;
mod json;
mod lienzo;
mod lista;
mod logo;
mod modelo;
mod movil;
mod packs;
mod paquete;
mod pilas;
mod reglas;
mod tecla;
mod reproductores;
mod saltos;
mod sonido;
mod sonidos;
mod tareas;
mod temas;
mod transicion;
mod zip;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    win::ejecutar();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Desktyle solo funciona en Windows.");
}
