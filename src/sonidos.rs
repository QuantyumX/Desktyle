//! Windows sounds that can be changed, and built-in sets.

pub const EVENTOS: [(&str, &str, &str); 12] = [
    (".Default\\Open", "Abrir un programa", "abrir"),
    (".Default\\Close", "Cerrar un programa", "cerrar"),
    (".Default\\Minimize", "Minimizar", "minimizar"),
    (".Default\\Maximize", "Maximizar", "maximizar"),
    (".Default\\RestoreUp", "Restaurar", "restaurar"),
    (".Default\\SystemAsterisk", "Aviso", "aviso"),
    (".Default\\SystemExclamation", "Advertencia", "advertencia"),
    (".Default\\SystemHand", "Error", "error"),
    (".Default\\Notification.Default", "Notificación", "notificacion"),
    ("Explorer\\EmptyRecycleBin", "Vaciar la papelera", "papelera"),
    (".Default\\DeviceConnect", "Conectar un dispositivo", "conectar"),
    (".Default\\DeviceDisconnect", "Desconectar un dispositivo", "desconectar"),
];

pub const JUEGOS: [(&str, &str); 3] = [("suave", "Suave"), ("madera", "Madera"), ("retro", "Retro")];

fn notas(evento: &str) -> &'static [(f32, f32)] {
    match evento {
        "abrir" => &[(523.3, 0.), (784., 0.07)],
        "cerrar" => &[(784., 0.), (523.3, 0.07)],
        "minimizar" => &[(659.3, 0.), (440., 0.05)],
        "maximizar" => &[(440., 0.), (659.3, 0.05)],
        "restaurar" => &[(523.3, 0.), (659.3, 0.05)],
        "aviso" => &[(880., 0.)],
        "advertencia" => &[(587.3, 0.), (587.3, 0.12)],
        "error" => &[(311.1, 0.), (233.1, 0.12)],
        "notificacion" => &[(659.3, 0.), (880., 0.09), (1318.5, 0.18)],
        "papelera" => &[(392., 0.), (293.7, 0.06), (196., 0.12)],
        "conectar" => &[(440., 0.), (587.3, 0.08), (880., 0.16)],
        _ => &[(880., 0.), (587.3, 0.08), (440., 0.16)],
    }
}

pub fn crear(juego: &str, evento: &str) -> Vec<u8> {
    const HZ: f32 = 44_100.;
    let (dura, cae, fuerza) = match juego {
        "madera" => (0.18, 38., 0.5),
        "retro" => (0.12, 14., 0.13),
        _ => (0.55, 9., 0.3),
    };
    let v = notas(evento);
    let n = ((v[v.len() - 1].1 + dura) * HZ) as usize;
    let muestras = (0..n).map(|i| {
        let t = i as f32 / HZ;
        let todo: f32 = v
            .iter()
            .map(|(f, desde)| {
                let t = t - desde;
                if !(0. ..dura).contains(&t) {
                    return 0.;
                }
                let onda = |k: f32| (std::f32::consts::TAU * f * k * t).sin();
                let timbre = match juego {
                    "madera" => onda(1.) + 0.6 * onda(2.76) * (-t * 60.).exp(),
                    "retro" => onda(1.).signum(),
                    _ => onda(1.) + 0.25 * onda(2.) + 0.08 * onda(3.),
                };
                timbre * (t * 400.).min(1.) * (-t * cae).exp() * ((dura - t) * 60.).min(1.)
            })
            .sum();
        ((todo * fuerza).clamp(-1., 1.) * 32_000.) as i16
    });
    let datos: Vec<u8> = muestras.flat_map(i16::to_le_bytes).collect();
    let mut b = b"RIFF".to_vec();
    b.extend((36 + datos.len() as u32).to_le_bytes());
    b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    b.extend(44_100u32.to_le_bytes());
    b.extend(88_200u32.to_le_bytes());
    b.extend(b"\x02\0\x10\0data");
    b.extend((datos.len() as u32).to_le_bytes());
    b.extend(datos);
    b
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todos_suenan_y_acaban_en_silencio() {
        for (j, _) in JUEGOS {
            for (_, _, e) in EVENTOS {
                let b = crear(j, e);
                assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize, b.len() - 8);
                let m: Vec<i16> = b[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
                let pico = m.iter().map(|x| x.unsigned_abs()).max().unwrap();
                assert!((2_000..32_000).contains(&pico), "{j} {e}: {pico}");
                assert!(m[0].abs() < 300 && m[m.len() - 1].abs() < 300, "{j} {e} chasquea");
                assert!(m.len() < 44_100, "{j} {e} es largo");
            }
        }
    }
}
