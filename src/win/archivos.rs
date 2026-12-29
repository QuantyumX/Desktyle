//! Files and Shell: reading the desktop, opening, moving and context menus.

use super::util::{ancho, z};
use crate::idioma::{t, tf};
use crate::reglas::Elemento;
use std::cell::RefCell;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::core::{Interface, Result, GUID, HSTRING, PCSTR, PSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const PAPELERA: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";

const VIRTUALES: &[(&str, &str, bool)] = &[
    (PAPELERA, "Papelera", true),
    ("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "Este equipo", false),
    ("::{59031A47-3F72-44A7-89C5-5595FE6B30EE}", "Mis archivos", false),
    ("::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", "Red", false),
    ("::{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}", "Panel de control", false),
];

pub fn conocida(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let r = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        r
    }
}

pub fn escritorio() -> PathBuf {
    conocida(&FOLDERID_Desktop).unwrap_or_default()
}

pub fn escritorio_publico() -> PathBuf {
    conocida(&FOLDERID_PublicDesktop).unwrap_or_default()
}

pub fn musica() -> PathBuf {
    conocida(&FOLDERID_Music).unwrap_or_default()
}

pub fn datos() -> PathBuf {
    conocida(&FOLDERID_RoamingAppData).unwrap_or_default().join("Desktyle")
}

fn virtual_visible(clsid: &str, de_serie: bool) -> bool {
    let sub = ancho("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\HideDesktopIcons\\NewStartPanel");
    let mut v = 0u32;
    let mut n = 4u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &sub, &ancho(&clsid[2..]), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n))
    };
    if r.is_ok() { v == 0 } else { de_serie }
}

fn es_juego(ruta: &Path, atributos: u32) -> bool {
    const SOLO_EN_LA_NUBE: u32 = 0x0040_0000;
    let ext = ruta.extension().map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    if (ext != "lnk" && ext != "url") || atributos & SOLO_EN_LA_NUBE != 0 {
        return false;
    }
    let Ok(mut d) = std::fs::read(ruta) else { return false };
    d.truncate(16 * 1024);
    let t: String = d.iter().filter(|b| **b != 0).map(|b| b.to_ascii_lowercase() as char).collect();
    ["steam://rungameid", "steamapps\\common", "com.epicgames.launcher://apps", "uplay://launch", "goggalaxy://", "battlenet://",
     "riot games\\", "xboxgames\\", "gog galaxy\\games", "epic games\\", "\\.minecraft", "minecraft launcher", "lunarclient", "roblox"]
        .iter()
        .any(|s| t.contains(s) && !t.contains("epic games\\launcher"))
}

pub fn leer(dir: &Path, prefijo: &str) -> std::io::Result<Vec<Elemento>> {
    const OCULTO_O_SISTEMA: u32 = 2 | 4;
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir)?.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.file_attributes() & OCULTO_O_SISTEMA != 0 {
            continue;
        }
        let archivo = e.file_name().to_string_lossy().into_owned();
        let minus = archivo.to_lowercase();
        let nombre = if minus.ends_with(".lnk") || minus.ends_with(".url") { archivo[..archivo.len() - 4].into() } else { archivo.clone() };
        v.push(Elemento {
            clave: format!("{prefijo}{archivo}"),
            ruta: e.path().to_string_lossy().into_owned(),
            nombre,
            carpeta: m.is_dir(),
            juego: es_juego(&e.path(), m.file_attributes()),
            modificado: m.last_write_time(),
            archivo,
        });
    }
    Ok(v)
}

pub fn leer_carpeta(dir: &str) -> std::io::Result<Vec<Elemento>> {
    leer(Path::new(dir), "")
}

pub fn leer_escritorio() -> Vec<Elemento> {
    let mut v: Vec<Elemento> = VIRTUALES
        .iter()
        .filter(|(id, _, serie)| virtual_visible(id, *serie))
        .map(|(id, n, _)| Elemento { clave: id.to_string(), ruta: id.to_string(), nombre: t(n).to_string(), archivo: n.to_string(), ..Default::default() })
        .collect();
    v.extend(leer(&escritorio(), "").unwrap_or_default());
    v.extend(leer(&escritorio_publico(), "publico:").unwrap_or_default());
    v
}

struct Pidl(*mut ITEMIDLIST);
impl Pidl {
    fn de(ruta: &str) -> Result<Pidl> {
        let mut p = std::ptr::null_mut();
        unsafe { SHParseDisplayName(&HSTRING::from(ruta), None, &mut p, 0, None)? };
        Ok(Pidl(p))
    }
}
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as *const _)) }
    }
}

pub fn administrador_de_tareas() {
    unsafe {
        ShellExecuteW(None, windows::core::w!("open"), windows::core::w!("taskmgr.exe"), None, None, SW_SHOWNORMAL);
    }
}

pub fn herramienta(exe: &str, con: &str) {
    use windows::core::HSTRING;
    let mut b = [0u16; 260];
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut b)) } as usize;
    let ruta = format!("{}\\{exe}", String::from_utf16_lossy(&b[..n.min(260)]));
    unsafe {
        ShellExecuteW(None, windows::core::w!("open"), &HSTRING::from(ruta), &HSTRING::from(con), None, SW_SHOWNORMAL);
    }
}

pub fn abrir_como_administrador(ruta: &str) {
    unsafe {
        ShellExecuteW(None, windows::core::w!("runas"), &windows::core::HSTRING::from(ruta), None, None, SW_SHOWNORMAL);
    }
}

pub fn abrir_web(url: &str) {
    if url.starts_with("https://") {
        unsafe {
            ShellExecuteW(None, windows::core::w!("open"), &windows::core::HSTRING::from(url), None, None, SW_SHOWNORMAL);
        }
    }
}

pub fn abrir(ruta: &str) {
    unsafe {
        let r = Pidl::de(ruta).and_then(|p| {
            let dir = z(&Path::new(ruta).parent().unwrap_or(Path::new("")).to_string_lossy());
            let mut i = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_IDLIST,
                lpIDList: p.0 as *mut _,
                lpDirectory: windows::core::PCWSTR(dir.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            ShellExecuteExW(&mut i)
        });
        if r.is_err() && !ruta.starts_with("::") && !ruta.starts_with("shell:") && !Path::new(ruta).exists() {
            super::util::aviso("Desktyle", &tf("No se encuentra:\n{}", &[&ruta]));
        }
    }
}

fn objeto<T: Interface>(rutas: &[String], tipo: &GUID) -> Result<T> {
    let pidls = rutas.iter().map(|r| Pidl::de(r)).collect::<Result<Vec<_>>>()?;
    let misma_carpeta = rutas.windows(2).all(|w| Path::new(&w[0]).parent() == Path::new(&w[1]).parent());
    unsafe {
        if misma_carpeta && !pidls.is_empty() {
            let mut hijos = Vec::new();
            let mut carpeta: Option<IShellFolder> = None;
            for p in &pidls {
                let mut hijo = std::ptr::null_mut();
                carpeta = Some(SHBindToParent(p.0, Some(&mut hijo))?);
                hijos.push(hijo as *const ITEMIDLIST);
            }
            if let Some(c) = carpeta {
                return c.GetUIObjectOf(HWND::default(), &hijos, None);
            }
        }
        let v: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| p.0 as *const _).collect();
        SHCreateShellItemArrayFromIDLists(&v)?.BindToHandler(None, tipo)
    }
}

pub fn arrastrar(ventana: HWND, rutas: &[String]) -> Result<DROPEFFECT> {
    unsafe {
        let d: IDataObject = objeto(rutas, &BHID_DataObject)?;
        let efectos = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
        #[cfg(feature = "wine")]
        {
            let _ = ventana;
            let origen: windows::Win32::System::Ole::IDropSource = pruebas_wine::Origen.into();
            let mut e = DROPEFFECT::default();
            windows::Win32::System::Ole::DoDragDrop(&d, &origen, efectos, &mut e).ok()?;
            Ok(e)
        }
        #[cfg(not(feature = "wine"))]
        SHDoDragDrop(Some(ventana), &d, None, efectos)
    }
}

#[cfg(feature = "wine")]
mod pruebas_wine {
    use windows::core::{implement, BOOL, HRESULT};
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Ole::*;
    use windows::Win32::System::SystemServices::*;

    #[implement(IDropSource)]
    pub struct Origen;

    #[allow(non_snake_case)]
    impl IDropSource_Impl for Origen_Impl {
        fn QueryContinueDrag(&self, escape: BOOL, teclas: MODIFIERKEYS_FLAGS) -> HRESULT {
            if escape.as_bool() {
                DRAGDROP_S_CANCEL
            } else if !teclas.contains(MK_LBUTTON) {
                DRAGDROP_S_DROP
            } else {
                S_OK
            }
        }
        fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }
}

pub fn rutas_de(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(a) = SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(d) else { return vec![] };
        (0..a.GetCount().unwrap_or(0))
            .filter_map(|i| {
                let p = a.GetItemAt(i).ok()?.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok()?;
                let r = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                r
            })
            .collect()
    }
}

pub enum Operacion<'a> {
    Mover(&'a str),
    Copiar(&'a str),
    Reciclar,
    Renombrar(&'a str),
}

/// Uses the Explorer engine: progress, conflicts and Ctrl+Z.
pub fn operar(ventana: HWND, rutas: &[String], op: Operacion) -> bool {
    let lista = |v: &mut dyn Iterator<Item = &str>| v.flat_map(z).chain([0]).collect::<Vec<u16>>();
    let origen = lista(&mut rutas.iter().map(String::as_str));
    let (funcion, destino) = match op {
        Operacion::Mover(d) => (FO_MOVE, d),
        Operacion::Copiar(d) => (FO_COPY, d),
        Operacion::Reciclar => (FO_DELETE, ""),
        Operacion::Renombrar(d) => (FO_RENAME, d),
    };
    let destino = lista(&mut std::iter::once(destino));
    let mut s = SHFILEOPSTRUCTW {
        hwnd: ventana,
        wFunc: funcion,
        pFrom: windows::core::PCWSTR(origen.as_ptr()),
        pTo: windows::core::PCWSTR(destino.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR | FOF_WANTNUKEWARNING).0 as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut s) == 0 && !s.fAnyOperationsAborted.as_bool() }
}

thread_local! {
    static MENU: RefCell<Option<IContextMenu2>> = const { RefCell::new(None) };
}

pub fn mensaje_de_menu(m: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let menu = MENU.with(|c| c.borrow().clone())?;
    unsafe {
        if let Ok(m3) = menu.cast::<IContextMenu3>() {
            let mut r = LRESULT(0);
            return m3.HandleMenuMsg2(m, wp, lp, Some(&mut r)).ok().map(|_| r);
        }
        menu.HandleMenuMsg(m, wp, lp).ok().map(|_| LRESULT(0))
    }
}

pub enum Elegido {
    Nada,
    Renombrar,
    Propia(usize),
}

pub fn menu_contextual(ventana: HWND, rutas: &[String], propias: &[&str]) -> Result<Elegido> {
    const PRIMERO: u32 = 100;
    unsafe {
        let cm: IContextMenu = objeto(rutas, &BHID_SFUIObject)?;
        let m = CreatePopupMenu()?;
        let r = (|| {
            cm.QueryContextMenu(m, 0, PRIMERO, 0x7FFF, CMF_NORMAL | CMF_CANRENAME).ok()?;
            if !propias.is_empty() {
                AppendMenuW(m, MF_SEPARATOR, 0, None)?;
            }
            for (i, t) in propias.iter().enumerate() {
                AppendMenuW(m, MF_STRING, i + 1, &ancho(t))?;
            }
            MENU.with(|c| *c.borrow_mut() = cm.cast().ok());
            let n = super::menu::desplegar(ventana, m);
            MENU.with(|c| *c.borrow_mut() = None);
            if n == 0 {
                return Ok(Elegido::Nada);
            }
            if n < PRIMERO as usize {
                return Ok(Elegido::Propia(n - 1));
            }
            let id = n - PRIMERO as usize;
            let mut verbo = [0u8; 64];
            let _ = cm.GetCommandString(id, GCS_VERBA, None, PSTR(verbo.as_mut_ptr()), verbo.len() as u32);
            if verbo.starts_with(b"rename\0") {
                return Ok(Elegido::Renombrar);
            }
            let info = CMINVOKECOMMANDINFO {
                cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                hwnd: ventana,
                lpVerb: PCSTR(id as *const u8),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            cm.InvokeCommand(&info)?;
            Ok(Elegido::Nada)
        })();
        let _ = DestroyMenu(m);
        r
    }
}

pub fn registro_texto(clave: &str, valor: &str) -> Option<String> {
    use windows::Win32::System::Registry::*;
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(clave), &HSTRING::from(valor), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    r.is_ok().then(|| super::util::de_z(&b)).filter(|t| !t.is_empty())
}

pub fn elegir_fondo(ventana: HWND) -> Option<String> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    let (videos, todos) = (z(t("Vídeos, GIF e imágenes")), z(t("Todos los archivos")));
    let tipos = [
        COMDLG_FILTERSPEC { pszName: PCWSTR(videos.as_ptr()), pszSpec: w!("*.mp4;*.m4v;*.mov;*.wmv;*.avi;*.mkv;*.webm;*.gif;*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.html;*.htm") },
        COMDLG_FILTERSPEC { pszName: PCWSTR(todos.as_ptr()), pszSpec: w!("*.*") },
    ];
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST).ok()?;
        d.SetFileTypes(&tipos).ok()?;
        d.SetTitle(&ancho(t("Elige un fondo"))).ok()?;
        d.Show(Some(ventana)).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let r = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        r
    }
}

pub fn elegir_archivo(ventana: HWND, titulo: &str, nombre: &str, patron: &str) -> Option<String> {
    dialogo::<IFileOpenDialog>(ventana, &FileOpenDialog, titulo, nombre, patron, None)
}

pub fn guardar_como(ventana: HWND, titulo: &str, propuesto: &str, nombre: &str, extension: &str) -> Option<String> {
    dialogo::<IFileSaveDialog>(ventana, &FileSaveDialog, titulo, nombre, &format!("*.{extension}"), Some((propuesto, extension)))
}

fn dialogo<T: Interface>(ventana: HWND, clase: &GUID, titulo: &str, nombre: &str, patron: &str, guardar: Option<(&str, &str)>) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    let (nombre, patron) = (z(t(nombre)), z(patron));
    unsafe {
        let d: IFileDialog = CoCreateInstance::<_, T>(clase, None, CLSCTX_ALL).ok()?.cast().ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_FORCEFILESYSTEM).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(nombre.as_ptr()), pszSpec: PCWSTR(patron.as_ptr()) }]).ok()?;
        d.SetTitle(&ancho(t(titulo))).ok()?;
        if let Some((propuesto, extension)) = guardar {
            d.SetFileName(&ancho(propuesto)).ok()?;
            d.SetDefaultExtension(&ancho(extension)).ok()?;
        }
        d.Show(Some(ventana)).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let r = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        r
    }
}

pub fn elegir_carpeta(ventana: HWND) -> Option<String> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.SetTitle(&ancho(t("Elige una carpeta"))).ok()?;
        d.Show(Some(ventana)).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let r = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        r
    }
}
