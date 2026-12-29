//! The part of `xamlOM.h` (Windows SDK) needed to inspect and change a live XAML window.
#![allow(clippy::missing_safety_doc)]

use std::ffi::c_void;
use windows::core::{interface, IUnknown, IUnknown_Vtbl, BSTR, HRESULT, PCWSTR};

pub type Texto = *const u16;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Relacion {
    pub madre: u64,
    pub hija: u64,
    pub puesto: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Origen {
    pub archivo: Texto,
    pub linea: u32,
    pub columna: u32,
    pub letra: u32,
    pub huella: Texto,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Elemento {
    pub id: u64,
    pub origen: Origen,
    pub tipo: Texto,
    pub nombre: Texto,
    pub hijas: u32,
}

#[repr(C)]
pub struct Propiedad {
    pub indice: u32,
    pub tipo: Texto,
    pub de: Texto,
    pub tipo_valor: Texto,
    pub tipo_parte: Texto,
    pub valor: Texto,
    pub tapada: i32,
    pub marcas: i64,
    pub nombre: Texto,
    pub cadena: u32,
}

#[interface("AA7A8931-80E4-4FEC-8F3B-553F87B4966E")]
pub unsafe trait IVisualTreeServiceCallback: IUnknown {
    pub unsafe fn OnVisualTreeChange(&self, relacion: Relacion, elemento: Elemento, cambio: i32) -> HRESULT;
}

#[interface("BAD9EB88-AE77-4397-B948-5FA2DB0A19EA")]
pub unsafe trait IVisualTreeServiceCallback2: IVisualTreeServiceCallback {
    pub unsafe fn OnElementStateChanged(&self, elemento: u64, estado: i32, contexto: PCWSTR) -> HRESULT;
}

#[interface("A593B11A-D17F-48BB-8F66-83910731C8A5")]
pub unsafe trait IVisualTreeService: IUnknown {
    pub unsafe fn AdviseVisualTreeChange(&self, aviso: *mut c_void) -> HRESULT;
    pub unsafe fn UnadviseVisualTreeChange(&self, aviso: *mut c_void) -> HRESULT;
    pub unsafe fn GetEnums(&self, n: *mut u32, v: *mut *mut c_void) -> HRESULT;
    pub unsafe fn CreateInstance(&self, tipo: core::mem::ManuallyDrop<BSTR>, valor: core::mem::ManuallyDrop<BSTR>, id: *mut u64) -> HRESULT;
    pub unsafe fn GetPropertyValuesChain(&self, id: u64, fuentes: *mut u32, f: *mut *mut c_void, n: *mut u32, v: *mut *mut Propiedad) -> HRESULT;
    pub unsafe fn SetProperty(&self, id: u64, valor: u64, indice: u32) -> HRESULT;
    pub unsafe fn ClearProperty(&self, id: u64, indice: u32) -> HRESULT;
    pub unsafe fn GetCollectionCount(&self, id: u64, n: *mut u32) -> HRESULT;
    pub unsafe fn GetCollectionElements(&self, id: u64, desde: u32, n: *mut u32, v: *mut *mut c_void) -> HRESULT;
    pub unsafe fn AddChild(&self, madre: u64, hija: u64, puesto: u32) -> HRESULT;
    pub unsafe fn RemoveChild(&self, madre: u64, puesto: u32) -> HRESULT;
    pub unsafe fn ClearChildren(&self, madre: u64) -> HRESULT;
}

#[interface("130F5136-EC43-4F61-89C7-9801A36D2E95")]
pub unsafe trait IVisualTreeService2: IVisualTreeService {
    pub unsafe fn GetPropertyIndex(&self, id: u64, nombre: PCWSTR, indice: *mut u32) -> HRESULT;
    pub unsafe fn GetProperty(&self, id: u64, indice: u32, valor: *mut u64) -> HRESULT;
    pub unsafe fn ReplaceResource(&self, diccionario: u64, clave: u64, valor: u64) -> HRESULT;
    pub unsafe fn RenderTargetBitmap(&self, id: u64, opciones: i32, w: u32, h: u32, v: *mut *mut c_void) -> HRESULT;
}

#[interface("18C9E2B6-3F43-4116-9F2B-FF935D7770D2")]
pub unsafe trait IXamlDiagnostics: IUnknown {
    pub unsafe fn GetDispatcher(&self, v: *mut *mut c_void) -> HRESULT;
    pub unsafe fn GetUiLayer(&self, v: *mut *mut c_void) -> HRESULT;
    pub unsafe fn GetApplication(&self, v: *mut *mut c_void) -> HRESULT;
    pub unsafe fn GetIInspectableFromHandle(&self, id: u64, v: *mut *mut c_void) -> HRESULT;
    pub unsafe fn GetHandleFromIInspectable(&self, v: *mut c_void, id: *mut u64) -> HRESULT;
    pub unsafe fn HitTest(&self, r: windows::Win32::Foundation::RECT, n: *mut u32, v: *mut *mut u64) -> HRESULT;
    pub unsafe fn RegisterInstance(&self, v: *mut c_void, id: *mut u64) -> HRESULT;
    pub unsafe fn GetInitializationData(&self, v: *mut Texto) -> HRESULT;
}

pub fn leer(t: Texto) -> String {
    if t.is_null() {
        return String::new();
    }
    unsafe {
        let n = (0..512).take_while(|i| *t.add(*i) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(t, n))
    }
}
