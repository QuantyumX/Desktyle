//! Bluetooth battery polling. The thread runs only if something shows it.

use super::aparatos;
use crate::pilas::Aparato;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const CADA: Duration = Duration::from_secs(30);

pub struct Pilas {
    novedades: Receiver<Vec<Aparato>>,
    _vive: Sender<()>,
}

impl Pilas {
    pub fn nuevo(ventana: HWND, mensaje: u32) -> Pilas {
        let (_vive, fin) = channel::<()>();
        let (tx, novedades) = channel();
        let v = ventana.0 as isize;
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let mut antes = None;
            loop {
                let ahora = aparatos::con_bateria(true);
                if antes.as_ref() != Some(&ahora) {
                    antes = Some(ahora.clone());
                    if tx.send(ahora).is_err() {
                        break;
                    }
                    let _ = PostMessageW(Some(HWND(v as *mut _)), mensaje, WPARAM(0), LPARAM(0));
                }
                if fin.recv_timeout(CADA) == Err(RecvTimeoutError::Disconnected) {
                    break;
                }
            }
            CoUninitialize();
        });
        Pilas { novedades, _vive }
    }

    pub fn novedad(&self) -> Option<Vec<Aparato>> {
        self.novedades.try_iter().last()
    }
}
