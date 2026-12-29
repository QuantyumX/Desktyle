//! System volume notifications.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub enum Orden {
    Nivel(f32),
    Silencio(bool),
}

pub struct Volumen(Sender<Orden>);

const LECTURA: isize = 2;

fn avisar(ventana: isize, mensaje: u32, nivel: f32, silencio: bool, lectura: bool) {
    let l = silencio as isize | if lectura { LECTURA } else { 0 };
    unsafe {
        let _ = PostMessageW(Some(HWND(ventana as *mut _)), mensaje, WPARAM((nivel.clamp(0., 1.) * 1000.).round() as usize), LPARAM(l));
    }
}

pub fn leer(wp: WPARAM, lp: LPARAM) -> (f32, bool, bool) {
    (wp.0.min(1000) as f32 / 1000., lp.0 & 1 != 0, lp.0 & LECTURA != 0)
}

impl Volumen {
    pub fn nuevo(ventana: HWND, mensaje: u32) -> Volumen {
        let (tx, rx) = channel();
        let v = ventana.0 as isize;
        std::thread::spawn(move || atender(rx, v, mensaje));
        Volumen(tx)
    }

    pub fn mandar(&self, o: Orden) {
        let _ = self.0.send(o);
    }
}

#[cfg(not(feature = "wine"))]
fn atender(ordenes: Receiver<Orden>, ventana: isize, mensaje: u32) {
    use windows::core::{implement, Result};
    use windows::Win32::Media::Audio::Endpoints::*;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;

    #[implement(IAudioEndpointVolumeCallback)]
    struct Aviso(isize, u32);

    impl IAudioEndpointVolumeCallback_Impl for Aviso_Impl {
        fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
            if let Some(d) = unsafe { d.as_ref() } {
                avisar(self.0, self.1, d.fMasterVolume, d.bMuted.as_bool(), false);
            }
            Ok(())
        }
    }

    struct Salida {
        id: String,
        control: IAudioEndpointVolume,
        aviso: IAudioEndpointVolumeCallback,
    }

    impl Drop for Salida {
        fn drop(&mut self) {
            unsafe {
                let _ = self.control.UnregisterControlChangeNotify(&self.aviso);
            }
        }
    }

    unsafe fn predeterminada(e: &IMMDeviceEnumerator) -> Result<(IMMDevice, String)> {
        let d = e.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let p = d.GetId()?;
        let id = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        Ok((d, id))
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
        let mut salida: Option<Salida> = None;
        loop {
            match predeterminada(&e) {
                Ok((d, id)) if salida.as_ref().is_none_or(|s| s.id != id) => {
                    salida = None;
                    if let Ok(control) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let aviso: IAudioEndpointVolumeCallback = Aviso(ventana, mensaje).into();
                        if control.RegisterControlChangeNotify(&aviso).is_ok() {
                            let silencio = control.GetMute().is_ok_and(|m| m.as_bool());
                            avisar(ventana, mensaje, control.GetMasterVolumeLevelScalar().unwrap_or(0.), silencio, true);
                            salida = Some(Salida { id, control, aviso });
                        }
                    }
                }
                Ok(_) => {}
                Err(_) => salida = None,
            }
            let mut orden = ordenes.recv_timeout(Duration::from_secs(4));
            loop {
                match (&orden, &salida) {
                    (Err(RecvTimeoutError::Disconnected), _) => return,
                    (Ok(Orden::Nivel(n)), Some(s)) => {
                        let _ = s.control.SetMasterVolumeLevelScalar(n.clamp(0., 1.), std::ptr::null());
                    }
                    (Ok(Orden::Silencio(si)), Some(s)) => {
                        let _ = s.control.SetMute(*si, std::ptr::null());
                    }
                    _ => {}
                }
                match ordenes.try_recv() {
                    Ok(o) => orden = Ok(o),
                    Err(_) => break,
                }
            }
        }
    }
}

#[cfg(feature = "wine")]
fn atender(ordenes: Receiver<Orden>, ventana: isize, mensaje: u32) {
    let mut v = (0.4, false);
    let mut texto = std::fs::read_to_string("C:\\volumen.txt").unwrap_or_default();
    avisar(ventana, mensaje, v.0, v.1, true);
    loop {
        match ordenes.recv_timeout(Duration::from_millis(100)) {
            Ok(Orden::Nivel(n)) => v.0 = n,
            Ok(Orden::Silencio(si)) => v.1 = si,
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                let t = std::fs::read_to_string("C:\\volumen.txt").unwrap_or_default();
                if t == texto {
                    continue;
                }
                if let Ok(n) = t.trim().parse::<f32>() {
                    v.0 = n / 100.;
                }
                texto = t;
            }
        }
        avisar(ventana, mensaje, v.0, v.1, false);
    }
}
