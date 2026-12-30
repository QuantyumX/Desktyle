//! Dock: matches windows to programs and lays out the icons.

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Quien {
    pub id: String,
    pub exe: String,
    /// What a pinned shortcut passes to its program.
    pub con: String,
}

impl Quien {
    pub fn nuevo(id: &str, exe: &str) -> Quien {
        Quien { id: id.trim().to_lowercase(), exe: exe.trim().to_lowercase(), con: String::new() }
    }

    pub fn de_acceso(id: &str, exe: &str, con: &str) -> Quien {
        Quien { con: con.trim().to_lowercase(), ..Quien::nuevo(id, exe) }
    }

    fn instalada(&self) -> bool {
        self.id.contains("_crx_")
    }
}

fn parecido(a: &Quien, b: &Quien) -> u8 {
    let ids = !a.id.is_empty() && !b.id.is_empty();
    if ids && a.id == b.id {
        return 3;
    }
    let mismo_exe = !a.exe.is_empty() && a.exe == b.exe;
    if a.instalada() || b.instalada() || a.exe.ends_with("\\applicationframehost.exe") {
        return 0;
    }
    let empieza = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|r| r.starts_with('.'));
    if ids && mismo_exe && (empieza(&a.id, &b.id) || empieza(&b.id, &a.id)) {
        return 2;
    }
    mismo_exe as u8
}

/// The pinned one starts another program that shows the window, in a folder below its own.
/// Discord starts from `Discord\Update.exe` and runs in `Discord\app-1.0.9\Discord.exe`.
fn lanza(fijado: &Quien, ventana: &Quien) -> bool {
    let Some((carpeta, suyo)) = fijado.exe.rsplit_once('\\') else { return false };
    let Some(dentro) = ventana.exe.strip_prefix(carpeta).and_then(|r| r.strip_prefix('\\')) else { return false };
    let otro = dentro.rsplit('\\').next().unwrap_or_default();
    let nombra = fijado.con.split([' ', '"', '\\', '=']).any(|p| p == otro);
    !otro.is_empty() && !fijado.instalada() && !ventana.instalada() && (nombra || otro.starts_with(suyo.trim_end_matches(".exe")))
}

pub fn agrupar(fijados: &[Quien], ventanas: &[(isize, Quien)], antes: &[Quien]) -> (Vec<Vec<isize>>, Vec<(Quien, Vec<isize>)>) {
    let mut suyas = vec![vec![]; fijados.len()];
    let mut otros: Vec<(Quien, Vec<isize>)> = antes.iter().map(|q| (q.clone(), vec![])).collect();
    let mejor = |v: &mut dyn Iterator<Item = u8>| v.enumerate().filter(|x| x.1 > 0).fold(None, |m: Option<(usize, u8)>, x| if m.is_some_and(|m| m.1 >= x.1) { m } else { Some(x) });
    for (h, q) in ventanas {
        if let Some((i, _)) = mejor(&mut fijados.iter().map(|f| (parecido(f, q) * 2).max(lanza(f, q) as u8))) {
            suyas[i].push(*h);
        } else if let Some((i, _)) = mejor(&mut otros.iter().map(|o| parecido(&o.0, q))) {
            otros[i].1.push(*h);
        } else {
            otros.push((q.clone(), vec![*h]));
        }
    }
    otros.retain(|o| !o.1.is_empty());
    (suyas, otros)
}

#[derive(Clone, Copy, Debug)]
pub struct Medidas {
    pub icono: f32,
    pub grande: f32,
    pub entre: f32,
    pub raya: f32,
}

const ALCANCE: f32 = 2.4;

impl Medidas {
    fn paso(&self, i: usize, raya: Option<usize>) -> f32 {
        let antes = if i == 0 { 0. } else { self.entre };
        antes + if raya == Some(i) { self.raya } else { 0. }
    }

    pub fn total(&self, n: usize, raya: Option<usize>) -> f32 {
        (0..n).map(|i| self.paso(i, raya) + self.icono).sum()
    }

    pub fn margen(&self) -> f32 {
        (self.grande - self.icono).max(0.) * ALCANCE
    }

    pub fn colocar(&self, n: usize, raya: Option<usize>, raton: Option<f32>, fuerza: f32) -> Vec<(f32, f32)> {
        let mut x = -self.total(n, raya) / 2.;
        let quietos: Vec<f32> = (0..n)
            .map(|i| {
                x += self.paso(i, raya);
                x += self.icono;
                x - self.icono
            })
            .collect();
        let Some(r) = raton.filter(|_| fuerza > 0. && self.grande > self.icono && n > 0) else {
            return quietos.into_iter().map(|x| (x, self.icono)).collect();
        };
        let lado = |x: f32| {
            let d = ((r - x - self.icono / 2.).abs() / (ALCANCE * self.icono)).min(1.);
            self.icono + (self.grande - self.icono) * fuerza * (d * std::f32::consts::FRAC_PI_2).cos().powi(2)
        };
        let mut x = 0.;
        let mut v: Vec<(f32, f32)> = (0..n)
            .map(|i| {
                x += self.paso(i, raya);
                let l = lado(quietos[i]);
                x += l;
                (x - l, l)
            })
            .collect();
        let i = quietos.iter().rposition(|q| *q <= r).unwrap_or(0);
        let dentro = r - quietos[i];
        let nuevo = if dentro < 0. {
            v[i].0
        } else if dentro <= self.icono {
            v[i].0 + dentro / self.icono * v[i].1
        } else {
            let hueco = quietos.get(i + 1).map_or(0., |s| s - quietos[i] - self.icono);
            v[i].0 + v[i].1 + (dentro - self.icono).min(hueco)
        };
        let fijo = r.clamp(quietos[0], quietos[n - 1] + self.icono);
        v.iter_mut().for_each(|p| p.0 += fijo - nuevo);
        v
    }

    pub fn hueco(&self, n: usize, raya: Option<usize>, fijos: usize, x: f32) -> usize {
        self.colocar(n, raya, None, 0.).iter().take(fijos).filter(|p| p.0 + p.1 / 2. < x).count()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn q(id: &str, exe: &str) -> Quien {
        Quien::nuevo(id, exe)
    }

    #[test]
    fn reparte_las_ventanas() {
        const CHROME: &str = r"C:\Chrome\chrome.exe";
        let fijados = [q("Chrome", CHROME), q("Chrome._crx_abc", CHROME), q("", r"C:\word.exe")];
        let ventanas = [
            (1, q("Chrome._crx_abc", CHROME)),
            (2, q("Chrome.UserData.Profile1", CHROME)),
            (3, q("Chrome._crx_otra", CHROME)),
            (4, q("", r"c:\WORD.exe")),
            (5, q("", r"C:\nuevo.exe")),
            (6, q("Microsoft.Office", r"C:\word.exe")),
        ];
        let (suyas, otros) = agrupar(&fijados, &ventanas, &[q("", r"C:\nuevo.exe"), q("", r"C:\cerrado.exe")]);
        assert_eq!(suyas, [vec![2], vec![1], vec![4, 6]]);
        assert_eq!(otros.iter().map(|o| o.1.clone()).collect::<Vec<_>>(), [vec![5], vec![3]], "el orden de antes, sin los cerrados");
    }

    #[test]
    fn junta_lo_que_abre_otro_programa() {
        let discord = Quien::de_acceso("com.squirrel.Discord.Discord", r"C:\L\Discord\Update.exe", "--processStart Discord.exe");
        let steam = q("", r"C:\Steam\steam.exe");
        let chrome = q("Chrome", r"C:\Chrome\chrome.exe");
        let ventanas = [
            (1, q("", r"C:\L\Discord\app-1.0.9\Discord.exe")),
            (2, q("", r"C:\Steam\bin\cef\steamwebhelper.exe")),
            (3, q("", r"C:\Steam\steamapps\common\Juego\juego.exe")),
            (4, q("", r"C:\L\Otro\app-1.0.9\Discord.exe")),
            (5, q("Chrome._crx_abc", r"C:\Chrome\chrome.exe")),
        ];
        let (suyas, otros) = agrupar(&[discord, steam, chrome], &ventanas, &[]);
        assert_eq!(suyas, [vec![1], vec![2], vec![]]);
        assert_eq!(otros.len(), 3);
    }

    #[test]
    fn no_junta_lo_que_no_conoce() {
        let host = r"C:\Windows\System32\ApplicationFrameHost.exe";
        let (_, otros) = agrupar(&[], &[(1, q("Calc!App", host)), (2, q("Fotos!App", host)), (3, q("", "")), (4, q("Calc!App", host))], &[]);
        assert_eq!(otros.iter().map(|o| o.1.clone()).collect::<Vec<_>>(), [vec![1, 4], vec![2], vec![3]]);
    }

    const M: Medidas = Medidas { icono: 48., grande: 84., entre: 8., raya: 14. };

    #[test]
    fn aumenta_sin_mover_lo_que_hay_bajo_el_raton() {
        let quietos = M.colocar(9, Some(6), None, 1.);
        assert_eq!(quietos[0].0, -M.total(9, Some(6)) / 2.);
        assert_eq!(quietos[6].0 - quietos[5].0, 48. + 8. + 14.);
        for (i, (x, l)) in quietos.iter().enumerate() {
            let v = M.colocar(9, Some(6), Some(x + l / 2.), 1.);
            assert!((v[i].1 - 84.).abs() < 0.01 && (v[i].0 + 42. - x - 24.).abs() < 0.01, "{i}: {v:?}");
            assert!(v.windows(2).all(|p| p[0].0 + p[0].1 + 7.9 < p[1].0), "se pisan");
            let sobra = M.margen() + 0.1;
            assert!(v[0].0 >= quietos[0].0 - sobra && v[8].0 + v[8].1 <= quietos[8].0 + 48. + sobra, "se sale");
        }
        let mut antes = M.colocar(9, Some(6), Some(-300.), 1.);
        for p in -299..300 {
            let v = M.colocar(9, Some(6), Some(p as f32), 1.);
            assert!(v.iter().zip(&antes).all(|(a, b)| (a.0 - b.0).abs() < 4.), "salto en {p}");
            antes = v;
        }
    }

    #[test]
    fn hueco_para_soltar() {
        assert_eq!(M.hueco(3, None, 3, -500.), 0);
        assert_eq!(M.hueco(3, None, 3, 0.1), 2);
        assert_eq!(M.hueco(3, None, 3, 500.), 3);
        assert_eq!(M.hueco(0, None, 0, 5.), 0);
        assert_eq!(M.hueco(6, Some(3), 3, 500.), 3);
        assert_eq!(M.hueco(6, Some(3), 3, -90.), 2);
    }

    #[test]
    fn vacio_no_falla() {
        assert!(M.colocar(0, None, Some(3.), 1.).is_empty());
    }
}
