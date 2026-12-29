//! Pop-up menus described as data.

use super::util::{ancho, cursor};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum Op<T> {
    Linea,
    Item(String, T),
    Marca(String, bool, T),
    Sub(String, Vec<Op<T>>),
}

pub fn item<T>(t: &str, a: T) -> Op<T> {
    Op::Item(crate::idioma::t(t).into(), a)
}

pub fn mostrar<T>(ventana: HWND, ops: Vec<Op<T>>) -> Option<T> {
    unsafe fn montar<T>(ops: Vec<Op<T>>, acciones: &mut Vec<T>) -> Option<HMENU> {
        let m = CreatePopupMenu().ok()?;
        for op in ops {
            let _ = match op {
                Op::Linea => AppendMenuW(m, MF_SEPARATOR, 0, None),
                Op::Item(t, a) => {
                    acciones.push(a);
                    AppendMenuW(m, MF_STRING, acciones.len(), &ancho(&t))
                }
                Op::Marca(t, si, a) => {
                    acciones.push(a);
                    AppendMenuW(m, MF_STRING | if si { MF_CHECKED } else { MF_UNCHECKED }, acciones.len(), &ancho(&t))
                }
                Op::Sub(t, sub) => match montar(sub, acciones) {
                    Some(s) => AppendMenuW(m, MF_POPUP, s.0 as usize, &ancho(&t)),
                    None => Ok(()),
                },
            };
        }
        Some(m)
    }
    unsafe {
        let mut acciones = Vec::new();
        let m = montar(ops, &mut acciones)?;
        let n = desplegar(ventana, m);
        let _ = DestroyMenu(m);
        (n > 0 && n <= acciones.len()).then(|| acciones.swap_remove(n - 1))
    }
}

pub unsafe fn desplegar(ventana: HWND, m: HMENU) -> usize {
    let p = cursor();
    let _ = SetForegroundWindow(ventana);
    let mut r = RECT::default();
    let _ = GetWindowRect(ventana, &mut r);
    let (lado, y) = match super::tareas::ventana() == Some(ventana) {
        true if r.top > 0 => (TPM_BOTTOMALIGN, r.top),
        true => (TPM_TOPALIGN, r.bottom),
        false => (TPM_TOPALIGN, p.y),
    };
    let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | lado, p.x, y, None, ventana, None);
    let _ = PostMessageW(Some(ventana), WM_NULL, WPARAM(0), LPARAM(0));
    n.0 as usize
}
