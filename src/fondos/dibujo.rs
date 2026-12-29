//! Draws scenes with effects on the GPU.

use super::efectos::{ajena, Archivos, Efecto, Imagen, Objeto, Orden, Pase, Plano, ANTES, ESCENA, REFLEJO};
use super::escena::{self, Descodificar, Textura};
use super::espacio::{self, mallas, mult, Luces, Modelo, Mundo, Vista, M4};
use super::opciones::{encajar, Encaje, Opciones};
use super::pantalla::{monitores, Pantalla};
use super::particulas::{Ahora, Hoja, Mezcla, Nube, Vertice};
use super::registro::apuntar;
use super::sombreador::{self, traducir, Combos, Etapa, Uniforme};
use super::video::Musica;
use super::web::Medidor;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::{s, w, Result, HRESULT, PCSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

const FPS: u32 = 60;
const SOLO_EN_SU_MASCARA: [&str; 5] = ["waterwaves", "waterripple", "waterflow", "foliagesway", "pulse"];
const TANDA: usize = 8192;
const MAX_HOJA: usize = 4096 * 4096;

const PEGAR: &str = "
Texture2D t : register(t0); SamplerState m : register(s0);
struct P { float4 p : SV_Position; float4 uv : A; float4 c : B; float f : C; };
P vertices(float2 p : POSITION, float4 uv : TEXCOORD, float4 c : COLOR, float f : MEZCLA, float z : HONDO) { P s; s.p = float4(p, z, 1); s.uv = uv; s.c = c; s.f = f; return s; }
float4 pixeles(P e) : SV_Target { return lerp(t.Sample(m, e.uv.xy), t.Sample(m, e.uv.zw), e.f) * e.c; }
";

const CLARO: &str = "float4 pixeles(P e) : SV_Target { float3 c = 0; for (int i = 0; i < 4; i++) c += t.Sample(m, e.uv.xy + LADO * float2(i % 2 * 2 - 1, i / 2 * 2 - 1)).rgb / 4; return float4(c * saturate(dot(c, float3(0.3, 0.59, 0.11)) - DESDE) * CUANTO, 1); }";
const DIFUMINAR: &str = "float4 pixeles(P e) : SV_Target { float3 c = 0; float s = 0; for (int i = -8; i <= 8; i++) { float k = exp(-i * i / 24.0); s += k; c += t.Sample(m, e.uv.xy + LADO * i).rgb * k; } return float4(c / s, 1); }";

type Compilar = unsafe extern "system" fn(*const u8, usize, PCSTR, *const D3D_SHADER_MACRO, *const u8, PCSTR, PCSTR, u32, u32, *mut Option<ID3DBlob>, *mut Option<ID3DBlob>) -> HRESULT;

struct Compilador {
    dll: HMODULE,
    f: Compilar,
}

impl Compilador {
    unsafe fn nuevo() -> Option<Compilador> {
        let dll = LoadLibraryExW(w!("d3dcompiler_47.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        match GetProcAddress(dll, s!("D3DCompile")) {
            Some(f) => Some(Compilador { dll, f: std::mem::transmute::<unsafe extern "system" fn() -> isize, Compilar>(f) }),
            None => {
                let _ = FreeLibrary(dll);
                None
            }
        }
    }

    unsafe fn compilar(&self, texto: &str, entrada: PCSTR, modelo: PCSTR) -> std::result::Result<Vec<u8>, String> {
        const MARCAS: u32 = 1 << 15 | 1 << 12;
        let bytes = |b: ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(), b.GetBufferSize()).to_vec();
        let (mut sale, mut quejas) = (None, None);
        let r = (self.f)(texto.as_ptr(), texto.len(), PCSTR::null(), std::ptr::null(), std::ptr::null(), entrada, modelo, MARCAS, 0, &mut sale, &mut quejas);
        match sale {
            Some(b) if r.is_ok() => Ok(bytes(b)),
            _ => {
                let q = quejas.map(|q| String::from_utf8_lossy(&bytes(q)).into_owned()).unwrap_or_default();
                Err(q.lines().find(|l| l.contains("error")).unwrap_or("sin detalles").chars().take(200).collect())
            }
        }
    }
}

impl Drop for Compilador {
    fn drop(&mut self) {
        unsafe {
            let _ = FreeLibrary(self.dll);
        }
    }
}

struct Lienzo {
    t: ID3D11Texture2D,
    destino: ID3D11RenderTargetView,
    vista: ID3D11ShaderResourceView,
    w: u32,
    h: u32,
    muestreo: usize,
    formato: u32,
}

struct Imagenes {
    vista: ID3D11ShaderResourceView,
    w: u32,
    h: u32,
    muestreo: usize,
    hoja: Hoja,
    segundos: Vec<f32>,
    zona: Option<[f32; 4]>,
    formato: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Uso {
    Imagen,
    Particula,
    Mascara,
    Corriente,
    Otro,
}

struct Programa {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    entrada: ID3D11InputLayout,
}

struct Datos {
    bufer: ID3D11Buffer,
    valores: Vec<f32>,
    vivos: Vec<(Vivo, Uniforme)>,
    puesto: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Vivo {
    Tiempo,
    Paso,
    Raton,
    RatonAntes,
    Mirada,
    Sonido(usize),
    Vista,
    Modelo(M4),
    Ojo,
}

enum Lectura {
    Capa,
    Lienzo(usize),
    Fija(Rc<Imagenes>),
    Vista(ID3D11ShaderResourceView),
}

type Ajena = (ID3D11ShaderResourceView, (u32, u32));

struct PaseListo {
    programa: Rc<Programa>,
    datos: [Option<Datos>; 2],
    lecturas: Vec<(usize, Lectura)>,
    destino: Option<usize>,
    esquinas: ID3D11Buffer,
    zona: Option<RECT>,
}

impl PaseListo {
    fn poca(&self, l: &Lienzo) -> Option<RECT> {
        self.zona.filter(|z| ((z.right - z.left) as i64 * (z.bottom - z.top) as i64) * 2 < l.w as i64 * l.h as i64)
    }
}

enum Paso {
    Dibujar(PaseListo),
    Copiar(usize, usize),
    Cambiar(usize, usize),
}

enum Base {
    Fija,
    Cuadros(Rc<Imagenes>),
    Copia,
    Propia(PaseListo),
}

struct CapaLista {
    base: Base,
    lienzos: Vec<Lienzo>,
    otros: Vec<Lienzo>,
    pasos: Vec<Paso>,
    esquinas: [Vertice; 4],
    suma: bool,
    oculta: bool,
    mezcla: Option<ID3D11PixelShader>,
    raton: [f32; 2],
}

impl CapaLista {
    fn queda(&self) -> usize {
        let mut en = self.lienzos.len() - 1;
        for p in &self.pasos {
            if let Paso::Dibujar(p @ PaseListo { destino: None, .. }) = p {
                en = match (p.poca(&self.lienzos[0]).is_some(), en) {
                    (true, 2) => 0,
                    (true, n) => n,
                    (false, 0) => 1,
                    _ => 0,
                };
            }
        }
        en
    }

    fn dentro(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [a, b, _, d] = self.esquinas.each_ref().map(|v| v.sitio);
        let (u, v, p) = ([b[0] - a[0], b[1] - a[1]], [d[0] - a[0], d[1] - a[1]], [x - a[0], y - a[1]]);
        let k = u[0] * v[1] - u[1] * v[0];
        if k.abs() < 1e-9 { [0.5; 2] } else { [(p[0] * v[1] - p[1] * v[0]) / k, (u[0] * p[1] - u[1] * p[0]) / k] }
    }
}

enum Cosa {
    Capa(Box<CapaLista>),
    Nube(Nube),
    Pieza(Pieza),
    Brillo(Rc<Imagenes>, [f32; 3], f32, bool),
}

struct MallaLista {
    vertices: ID3D11Buffer,
    indices: ID3D11Buffer,
    cuantos: u32,
    forma: u32,
    materiales: Vec<String>,
}

struct Pieza {
    mallas: Rc<Vec<MallaLista>>,
    cual: usize,
    pase: PaseListo,
    mezcla: usize,
    sin_mirar: bool,
    sin_tapar: bool,
    dos_caras: bool,
    refleja: bool,
    sitio: [f32; 3],
    mira_escena: bool,
}

struct Espacio {
    mundo: Mundo,
    lienzo: Hondo,
    reflejo: Option<(Lienzo, Hondo)>,
    fondos: [ID3D11DepthStencilState; 4],
    caras: [ID3D11RasterizerState; 2],
    vista: Vista,
}

struct Hondo {
    t: ID3D11Texture2D,
    destino: ID3D11RenderTargetView,
    hondo: ID3D11DepthStencilView,
    muestras: u32,
    w: u32,
    h: u32,
}

struct Puesto {
    matriz: M4,
    forma: u32,
    luces: Rc<Luces>,
}

struct Resplandor {
    ps: [ID3D11PixelShader; 3],
    lienzos: [Lienzo; 2],
}

struct Taller {
    d3d: ID3D11Device,
    ctx: ID3D11DeviceContext,
    compilador: Compilador,
    imagenes: HashMap<(String, Uso), Option<Rc<Imagenes>>>,
    programas: HashMap<(String, String, u32), Option<Rc<Programa>>>,
    pegar: Programa,
    muestreos: [ID3D11SamplerState; 4],
    esquinas: ID3D11Buffer,
    escena: Ajena,
    ajenas: HashMap<i64, Ajena>,
    juntas: HashMap<i32, Option<ID3D11PixelShader>>,
    en_puntos: HashMap<(u32, u32), ID3D11Buffer>,
    modelos: HashMap<String, Option<Rc<Vec<MallaLista>>>>,
    reflejo: Option<Ajena>,
    puesto: Option<Puesto>,
}

unsafe fn cuadrado(d3d: &ID3D11Device, w: f32, h: f32) -> Option<ID3D11Buffer> {
    let (x, y) = (w / 2., h / 2.);
    let c: [[f32; 5]; 4] = [[-x, y, 0., 0., 0.], [x, y, 0., 1., 0.], [-x, -y, 0., 0., 1.], [x, -y, 0., 1., 1.]];
    bufer(d3d, size_of_val(&c), D3D11_BIND_VERTEX_BUFFER, false, Some(c.as_ptr().cast()))
}

pub struct Escenario {
    ctx: ID3D11DeviceContext,
    pegar: Programa,
    muestreos: [ID3D11SamplerState; 4],
    vertices: ID3D11Buffer,
    indices: ID3D11Buffer,
    mezclas: [Option<ID3D11BlendState>; 3],
    recorte: ID3D11RasterizerState,
    texturas: HashMap<String, Rc<Imagenes>>,
    lienzo: Lienzo,
    debajo: Option<Lienzo>,
    deforman: HashMap<String, Option<ID3D11PixelShader>>,
    mirada: [f32; 2],
    resplandor: Option<Resplandor>,
    musica: Vec<Musica>,
    escena: (f32, f32),
    fondo: [f32; 3],
    cosas: Vec<Cosa>,
    tiempo: f32,
    cuenta: Option<(u32, Instant, Duration)>,
    cronometro: Option<Cronometro>,
    antes: Instant,
    siguiente: Instant,
    cada: Duration,
    medidor: Option<Medidor>,
    v: Vec<Vertice>,
    espacio: Option<Espacio>,
    negro: Option<Lienzo>,
}

unsafe fn hacer<T>(f: impl FnOnce(*mut Option<T>) -> Result<()>) -> Option<T> {
    let mut v = None;
    f(&mut v).ok()?;
    v
}

fn formato(nombre: &str) -> (DXGI_FORMAT, u32) {
    match nombre {
        "r8" => (DXGI_FORMAT_R8_UNORM, 9),
        "rg88" => (DXGI_FORMAT_R8G8_UNORM, 8),
        "r16f" => (DXGI_FORMAT_R16_FLOAT, 13),
        "rg1616f" => (DXGI_FORMAT_R16G16_FLOAT, 11),
        "rgba16161616f" => (DXGI_FORMAT_R16G16B16A16_FLOAT, 0),
        _ => (DXGI_FORMAT_B8G8R8A8_UNORM, 0),
    }
}

unsafe fn lienzo(d3d: &ID3D11Device, w: u32, h: u32) -> Option<Lienzo> {
    lienzo_de(d3d, w, h, "")
}

unsafe fn lienzo_de(d3d: &ID3D11Device, w: u32, h: u32, nombre: &str) -> Option<Lienzo> {
    let (tipo, formato) = formato(nombre);
    let d = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: tipo,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
        ..Default::default()
    };
    let t = hacer(|v| d3d.CreateTexture2D(&d, None, Some(v)))?;
    let destino = hacer(|v| d3d.CreateRenderTargetView(&t, None, Some(v)))?;
    let vista = hacer(|v| d3d.CreateShaderResourceView(&t, None, Some(v)))?;
    if let Ok(ctx) = d3d.GetImmediateContext() {
        ctx.ClearRenderTargetView(&destino, &[0.; 4]);
    }
    Some(Lienzo { t, destino, vista, w, h, muestreo: 2, formato })
}

unsafe fn bufer(d3d: &ID3D11Device, bytes: usize, para: D3D11_BIND_FLAG, viva: bool, datos: Option<*const std::ffi::c_void>) -> Option<ID3D11Buffer> {
    let d = D3D11_BUFFER_DESC {
        ByteWidth: bytes as u32,
        Usage: if viva { D3D11_USAGE_DYNAMIC } else { D3D11_USAGE_DEFAULT },
        BindFlags: para.0 as u32,
        CPUAccessFlags: if viva { D3D11_CPU_ACCESS_WRITE.0 as u32 } else { 0 },
        ..Default::default()
    };
    let i = datos.map(|p| D3D11_SUBRESOURCE_DATA { pSysMem: p, ..Default::default() });
    hacer(|v| d3d.CreateBuffer(&d, i.as_ref().map(|i| i as *const _), Some(v)))
}

unsafe fn hondo(d3d: &ID3D11Device, l: &Lienzo, suave: bool) -> Option<Hondo> {
    const PROFUNDIDAD: DXGI_FORMAT = DXGI_FORMAT_D32_FLOAT;
    let puede = |n: u32| [DXGI_FORMAT_B8G8R8A8_UNORM, PROFUNDIDAD].iter().all(|f| d3d.CheckMultisampleQualityLevels(*f, n).is_ok_and(|c| c > 0));
    let muestras = if suave && puede(4) { 4 } else { 1 };
    let hacer_uno = |formato: DXGI_FORMAT, para: D3D11_BIND_FLAG| {
        let d = D3D11_TEXTURE2D_DESC { Width: l.w, Height: l.h, MipLevels: 1, ArraySize: 1, Format: formato, SampleDesc: DXGI_SAMPLE_DESC { Count: muestras, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: para.0 as u32, ..Default::default() };
        hacer::<ID3D11Texture2D>(|v| d3d.CreateTexture2D(&d, None, Some(v)))
    };
    let (t, z) = (hacer_uno(DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET)?, hacer_uno(PROFUNDIDAD, D3D11_BIND_DEPTH_STENCIL)?);
    Some(Hondo { destino: hacer(|v| d3d.CreateRenderTargetView(&t, None, Some(v)))?, hondo: hacer(|v| d3d.CreateDepthStencilView(&z, None, Some(v)))?, t, muestras, w: l.w, h: l.h })
}

impl Espacio {
    unsafe fn nuevo(d3d: &ID3D11Device, mundo: Mundo, l: &Lienzo, reflejo: Option<Lienzo>) -> Option<Espacio> {
        let mut fondos = vec![];
        for i in 0..4 {
            let d = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: (i & 1 == 0).into(),
                DepthWriteMask: if i & 2 != 0 { D3D11_DEPTH_WRITE_MASK_ZERO } else { D3D11_DEPTH_WRITE_MASK_ALL },
                DepthFunc: D3D11_COMPARISON_LESS_EQUAL,
                ..Default::default()
            };
            fondos.push(hacer(|v| d3d.CreateDepthStencilState(&d, Some(v)))?);
        }
        let cara = |c: D3D11_CULL_MODE| {
            let d = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: c, FrontCounterClockwise: true.into(), DepthClipEnable: true.into(), ScissorEnable: true.into(), MultisampleEnable: true.into(), ..Default::default() };
            hacer(|v| d3d.CreateRasterizerState(&d, Some(v)))
        };
        let vista = mundo.camara.en(0., l.w as f32 / l.h as f32);
        Some(Espacio {
            lienzo: hondo(d3d, l, true)?,
            reflejo: match reflejo {
                Some(r) => Some((hondo(d3d, &r, false)?, r)).map(|(h, r)| (r, h)),
                None => None,
            },
            fondos: fondos.try_into().ok()?,
            caras: [cara(D3D11_CULL_BACK)?, cara(D3D11_CULL_NONE)?],
            vista,
            mundo,
        })
    }
}

fn campos_de(forma: u32) -> [D3D11_INPUT_ELEMENT_DESC; 4] {
    let en = |parte: u32| if forma & parte != 0 { espacio::desde(forma, parte) as u32 } else { 0 };
    let doble = forma & espacio::DOBLE != 0;
    [
        campo(s!("POSITION"), DXGI_FORMAT_R32G32B32_FLOAT, 0),
        campo(s!("NORMAL"), DXGI_FORMAT_R32G32B32_FLOAT, en(espacio::NORMAL)),
        campo(s!("TANGENT"), if forma & espacio::TANGENTE != 0 { DXGI_FORMAT_R32G32B32A32_FLOAT } else { DXGI_FORMAT_R32G32B32_FLOAT }, en(espacio::TANGENTE)),
        campo(s!("TEXCOORD"), if doble { DXGI_FORMAT_R32G32B32A32_FLOAT } else { DXGI_FORMAT_R32G32_FLOAT }, en(if doble { espacio::DOBLE } else { espacio::PUNTO })),
    ]
}

const fn campo(nombre: PCSTR, formato: DXGI_FORMAT, desde: u32) -> D3D11_INPUT_ELEMENT_DESC {
    D3D11_INPUT_ELEMENT_DESC { SemanticName: nombre, SemanticIndex: 0, Format: formato, InputSlot: 0, AlignedByteOffset: desde, InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA, InstanceDataStepRate: 0 }
}

unsafe fn programa(d3d: &ID3D11Device, vs: &[u8], ps: &[u8], campos: &[D3D11_INPUT_ELEMENT_DESC]) -> Option<Programa> {
    Some(Programa {
        entrada: hacer(|v| d3d.CreateInputLayout(campos, vs, Some(v)))?,
        vs: hacer(|v| d3d.CreateVertexShader(vs, None, Some(v)))?,
        ps: hacer(|v| d3d.CreatePixelShader(ps, None, Some(v)))?,
    })
}

fn zona_util(px: &[u8], w: usize, h: usize, quieto: impl Fn(&[u8]) -> bool) -> [f32; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (y, fila) in px.chunks_exact(w * 4).enumerate() {
        let mut p = fila.chunks_exact(4);
        if let Some(a) = p.position(|c| !quieto(c)) {
            let b = w - 1 - fila.rchunks_exact(4).position(|c| !quieto(c)).unwrap_or(0);
            (x0, x1, y0, y1) = (x0.min(a), x1.max(b), y0.min(y), y);
        }
    }
    if x0 > x1 {
        return [0.; 4];
    }
    let (w, h) = (w as f32, h as f32);
    [(x0 as f32 - 2.) / w, (y0 as f32 - 2.) / h, (x1 as f32 + 3.) / w, (y1 as f32 + 3.) / h].map(|v| v.clamp(0., 1.))
}

impl Taller {
    unsafe fn nuevo(d3d: &ID3D11Device, ctx: &ID3D11DeviceContext, escena: &Lienzo) -> Option<Taller> {
        let compilador = Compilador::nuevo()?;
        let (vs, ps) = (compilador.compilar(PEGAR, s!("vertices"), s!("vs_4_0")).ok()?, compilador.compilar(PEGAR, s!("pixeles"), s!("ps_4_0")).ok()?);
        let campos = [
            campo(s!("POSITION"), DXGI_FORMAT_R32G32_FLOAT, 0),
            campo(s!("TEXCOORD"), DXGI_FORMAT_R32G32B32A32_FLOAT, 8),
            campo(s!("COLOR"), DXGI_FORMAT_R32G32B32A32_FLOAT, 24),
            campo(s!("MEZCLA"), DXGI_FORMAT_R32_FLOAT, 40),
            campo(s!("HONDO"), DXGI_FORMAT_R32_FLOAT, 44),
        ];
        let mut muestreos = vec![];
        for i in 0..4 {
            let modo = if i & 2 != 0 { D3D11_TEXTURE_ADDRESS_CLAMP } else { D3D11_TEXTURE_ADDRESS_WRAP };
            let d = D3D11_SAMPLER_DESC {
                Filter: if i & 1 != 0 { D3D11_FILTER_MIN_MAG_MIP_POINT } else { D3D11_FILTER_MIN_MAG_MIP_LINEAR },
                AddressU: modo,
                AddressV: modo,
                AddressW: modo,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            muestreos.push(hacer(|v| d3d.CreateSamplerState(&d, Some(v)))?);
        }
        Some(Taller {
            pegar: programa(d3d, &vs, &ps, &campos)?,
            muestreos: muestreos.try_into().ok()?,
            esquinas: cuadrado(d3d, 2., 2.)?,
            en_puntos: HashMap::new(),
            d3d: d3d.clone(),
            ctx: ctx.clone(),
            compilador,
            imagenes: HashMap::new(),
            programas: HashMap::new(),
            escena: (escena.vista.clone(), (escena.w, escena.h)),
            ajenas: HashMap::new(),
            juntas: HashMap::new(),
            modelos: HashMap::new(),
            reflejo: None,
            puesto: None,
        })
    }

    /// Blend modes, with the same math as Wallpaper Engine.
    unsafe fn junta(&mut self, a: &Archivos, modo: i32) -> Option<ID3D11PixelShader> {
        if modo == 0 {
            return None;
        }
        if let Some(p) = self.juntas.get(&modo) {
            return p.clone();
        }
        let incluir = |n: &str| a.texto(&format!("shaders/{n}"));
        let combos = [("BLENDMODE".to_string(), modo)].into_iter().collect();
        let cuentas = sombreador::trozo("#include \"common_blending.h\"", &combos, &incluir).ok_or("falta common_blending.h".to_string());
        let comun = PEGAR.split("float4 pixeles").next().unwrap_or_default();
        let hecho = cuentas.and_then(|c| {
            let t = format!("{comun}Texture2D debajo_ : register(t1);\n{c}\nfloat4 pixeles(P e) : SV_Target {{ float4 c = t.Sample(m, e.uv.xy) * e.c; return float4(ApplyBlending(BLENDMODE, debajo_.Load(int3(e.p.xy, 0)).rgb, c.rgb, c.a), 1); }}");
            self.compilador.compilar(&t, s!("pixeles"), s!("ps_4_0"))
        });
        let p = match hecho {
            Ok(b) => hacer(|v| self.d3d.CreatePixelShader(&b, None, Some(v))),
            Err(e) => {
                apuntar(format!("Mezcla {modo} sin poner: {e}"));
                None
            }
        };
        self.juntas.insert(modo, p.clone());
        p
    }

    unsafe fn deformar(&self, a: &Archivos, formato: u32, cuanto: f32) -> Option<ID3D11PixelShader> {
        let incluir = |n: &str| a.texto(&format!("shaders/{n}"));
        let mut combos = Combos::new();
        if formato != 0 {
            combos.insert("TEX1FORMAT".into(), formato as i32);
        }
        let comun = PEGAR.split("float4 pixeles").next().unwrap_or_default();
        let hecho = sombreador::trozo("#include \"common_fragment.h\"", &combos, &incluir).ok_or("falta common_fragment.h".to_string()).and_then(|c| {
            let t = format!(
                "{comun}Texture2D debajo_ : register(t1);\nTexture2D normal_ : register(t2);\n{c}\nfloat4 pixeles(P e) : SV_Target {{
  float4 c = lerp(t.Sample(m, e.uv.xy), t.Sample(m, e.uv.zw), e.f) * e.c;
  float4 n = DecompressNormalWithMask(normal_.Sample(m, e.uv.xy));
  float2 w, h; debajo_.GetDimensions(w.x, h.x);
  float2 x = ddx(e.uv.xy), y = ddy(e.uv.xy);
  float2 der = normalize(float2(x.x, y.x) + 1e-9), arr = normalize(float2(x.y, y.y) + 1e-9);
  float2 en = e.p.xy / float2(w.x, h.x) + (der * n.x + arr * n.y) * ({cuanto:.5}) * n.a * e.c.a;
  return float4(c.rgb * debajo_.SampleLevel(m, saturate(en), 0).rgb, c.a);
}}"
            );
            self.compilador.compilar(&t, s!("pixeles"), s!("ps_4_0"))
        });
        match hecho {
            Ok(b) => hacer(|v| self.d3d.CreatePixelShader(&b, None, Some(v))),
            Err(e) => {
                apuntar(format!("Partículas que deforman, sin poner: {e}"));
                None
            }
        }
    }

    fn ajena(&self, nombre: &str) -> Option<Ajena> {
        if matches!(nombre, ESCENA | "_rt_MipMappedFrameBuffer") {
            return Some(self.escena.clone());
        }
        if nombre == REFLEJO {
            return self.reflejo.clone();
        }
        self.ajenas.get(&ajena(nombre)?).cloned()
    }

    unsafe fn resplandor(&self, l: &Lienzo, (cuanto, desde): (f32, f32)) -> Option<Resplandor> {
        let (w, h) = ((l.w / 4).max(1), (l.h / 4).max(1));
        let ps = |texto: &str, lado: (f32, f32)| {
            let comun = PEGAR.split("float4 pixeles").next().unwrap_or_default();
            let t = format!("#define LADO float2({:.8}, {:.8})\n#define DESDE {desde:.4}\n#define CUANTO {cuanto:.4}\n{comun}{texto}", lado.0, lado.1);
            let b = self.compilador.compilar(&t, s!("pixeles"), s!("ps_4_0")).map_err(|e| apuntar(format!("Resplandor: {e}"))).ok()?;
            hacer(|v| self.d3d.CreatePixelShader(&b, None, Some(v)))
        };
        let (x, y) = (1. / w as f32, 1. / h as f32);
        Some(Resplandor { ps: [ps(CLARO, (x / 4., y / 4.))?, ps(DIFUMINAR, (x, 0.))?, ps(DIFUMINAR, (0., y))?], lienzos: [lienzo(&self.d3d, w, h)?, lienzo(&self.d3d, w, h)?] })
    }

    unsafe fn subir(&self, px: &[u8], w: usize, h: usize, uso: Uso) -> Option<ID3D11ShaderResourceView> {
        let mascara = uso == Uso::Mascara;
        let bloques = mascara && w % 4 == 0 && h % 4 == 0;
        let (formato, datos, fila) = if mascara {
            let rojo: Vec<u8> = px.chunks_exact(4).map(|p| p[0]).collect();
            if bloques { (DXGI_FORMAT_BC4_UNORM, escena::comprimir(&rojo, w, h), w * 2) } else { (DXGI_FORMAT_R8_UNORM, rojo, w) }
        } else {
            (DXGI_FORMAT_R8G8B8A8_UNORM, vec![], w * 4)
        };
        let datos = if mascara { &datos[..] } else { px };
        let niveles = !mascara;
        let d = D3D11_TEXTURE2D_DESC {
            Width: w as u32,
            Height: h as u32,
            MipLevels: if niveles { 0 } else { 1 },
            ArraySize: 1,
            Format: formato,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | if niveles { D3D11_BIND_RENDER_TARGET.0 } else { 0 }) as u32,
            MiscFlags: if niveles { D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 } else { 0 },
            ..Default::default()
        };
        let t: ID3D11Texture2D = hacer(|v| self.d3d.CreateTexture2D(&d, None, Some(v)))?;
        self.ctx.UpdateSubresource(&t, 0, None, datos.as_ptr().cast(), fila as u32, 0);
        let vista = hacer(|v| self.d3d.CreateShaderResourceView(&t, None, Some(v)))?;
        if niveles {
            self.ctx.GenerateMips(&vista);
        }
        Some(vista)
    }

    unsafe fn preparar(&self, t: &Textura, uso: Uso, abrir: Descodificar) -> Option<Imagenes> {
        let img = t.imagen(0, abrir)?;
        let entera = t.cuadros.len() > 1 && t.cuadros.iter().all(|c| c.imagen == 0) && img.px.len() / 4 <= MAX_HOJA;
        let (w, h) = match t.cuadros.first() {
            _ if entera => (img.fila, img.px.len() / 4 / img.fila),
            Some(c) => (c.zona.w.min(img.fila), c.zona.h.min(img.alto)),
            None => (img.ancho, img.alto),
        };
        let mut px = img.px;
        if w < img.fila {
            for y in 0..h {
                px.copy_within(y * img.fila * 4..(y * img.fila + w) * 4, y * w * 4);
            }
        }
        px.truncate(w * h * 4);
        match (t.formato, uso) {
            (9, Uso::Particula) => px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[255, 255, 255, p[0]])),
            (8, Uso::Otro | Uso::Corriente) => px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[p[0], p[3], 0, 255])),
            _ => {}
        }
        let zona = match uso {
            Uso::Mascara => Some(zona_util(&px, w, h, |c| c[0] == 0)),
            Uso::Corriente => Some(zona_util(&px, w, h, |c| c[0].abs_diff(127) <= 1 && c[1].abs_diff(127) <= 1)),
            _ => None,
        };
        let (fw, fh) = (w as f32, h as f32);
        let cuadros: Vec<[f32; 4]> = if entera { t.cuadros.iter().map(|c| [c.zona.x as f32 / fw, c.zona.y as f32 / fh, c.zona.w as f32 / fw, c.zona.h as f32 / fh]).collect() } else { vec![[0., 0., 1., 1.]] };
        let razon = if entera { t.cuadros[0].zona.h as f32 / t.cuadros[0].zona.w as f32 } else { fh / fw };
        Some(Imagenes {
            vista: self.subir(&px, w, h, uso)?,
            w: w as u32,
            h: h as u32,
            muestreo: (t.marcas & 3) as usize,
            hoja: Hoja { cuadros, razon },
            segundos: if entera { t.cuadros.iter().map(|c| c.segundos.max(0.01)).collect() } else { vec![] },
            zona,
            formato: t.formato,
        })
    }

    unsafe fn imagen(&mut self, a: &Archivos, nombre: &str, uso: Uso, abrir: Descodificar) -> Option<Rc<Imagenes>> {
        let clave = (nombre.to_string(), uso);
        if let Some(i) = self.imagenes.get(&clave) {
            return i.clone();
        }
        let b = a.leer(&format!("materials/{nombre}.tex"));
        let i = b.and_then(|b| self.preparar(&Textura::leer(&b)?, uso, abrir)).map(Rc::new);
        if i.is_none() {
            apuntar(format!("Falta la textura {nombre}"));
        }
        self.imagenes.insert(clave, i.clone());
        i
    }

    unsafe fn datos(&self, e: &Etapa, p: &Pase, medidas: &[(usize, [f32; 4])], tam: (u32, u32), esquinas: &[Vertice; 4], puntos: bool) -> Option<Option<Datos>> {
        if e.filas == 0 {
            return Some(None);
        }
        let mut valores = vec![0f32; e.filas * 4];
        let mut vivos = vec![];
        for u in &e.uniformes {
            let (w, h) = (tam.0 as f32, tam.1 as f32);
            let ajuste = u.ajuste.as_ref().and_then(|a| p.ajustes.get(a).or_else(|| p.ajustes.iter().find(|(k, _)| k.eq_ignore_ascii_case(a)).map(|x| x.1)));
            let v = match u.nombre.as_str() {
                _ if ajuste.is_some_and(|a| !a.is_empty()) => ajuste.cloned().unwrap_or_default(),
                "g_Time" | "g_Frametime" | "g_PointerPosition" | "g_PointerPositionLast" | "g_ParallaxPosition" => {
                    let que = match u.nombre.as_str() {
                        "g_Time" => Vivo::Tiempo,
                        "g_Frametime" => Vivo::Paso,
                        "g_PointerPosition" => Vivo::Raton,
                        "g_PointerPositionLast" => Vivo::RatonAntes,
                        _ => Vivo::Mirada,
                    };
                    vivos.push((que, u.clone()));
                    continue;
                }
                "g_ViewProjectionMatrix" | "g_ModelViewProjectionMatrix" | "g_EyePosition" if self.puesto.is_some() => {
                    let modelo = self.puesto.as_ref().map_or(espacio::IGUAL, |p| p.matriz);
                    vivos.push((if u.nombre == "g_EyePosition" { Vivo::Ojo } else if u.nombre == "g_ViewProjectionMatrix" { Vivo::Vista } else { Vivo::Modelo(modelo) }, u.clone()));
                    continue;
                }
                "g_EffectModelViewProjectionMatrix" => {
                    let [a, b, c, d] = esquinas.each_ref().map(|v| v.sitio);
                    let (mw, mh) = if puntos { (w, h) } else { (2., 2.) };
                    let fila = |i: usize| [(b[i] - a[i]) / mw, (a[i] - d[i]) / mh, 0., (a[i] + c[i]) / 2.];
                    [fila(0), fila(1), [0., 0., 1., 0.], [0., 0., 0., 1.]].concat()
                }
                n if n.starts_with("g_AudioSpectrum") => {
                    let cuantas = n.trim_start_matches("g_AudioSpectrum").trim_end_matches(|c: char| c.is_alphabetic()).parse().unwrap_or(16);
                    vivos.push((Vivo::Sonido(cuantas), u.clone()));
                    continue;
                }
                n if n.starts_with("g_Texture") && n.ends_with("Resolution") => {
                    let i = n["g_Texture".len()..].trim_end_matches("Resolution").parse().unwrap_or(0);
                    medidas.iter().find(|m| m.0 == i).map_or(vec![1.; 4], |m| m.1.to_vec())
                }
                "g_Texture0Rotation" => vec![1., 0., 0., 1.],
                "g_TextureReductionScale" => vec![1.],
                "g_ModelViewProjectionMatrix" => vec![2. / w, 0., 0., 0., 0., 2. / h, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.],
                "g_ModelViewProjectionMatrixInverse" => vec![w / 2., 0., 0., 0., 0., h / 2., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.],
                "g_TexelSize" => vec![1. / w, 1. / h],
                "g_TexelSizeHalf" => vec![0.5 / w, 0.5 / h],
                "g_Screen" => vec![w, h, w / h],
                n if n.starts_with("g_Light") && self.puesto.is_some() => {
                    let luces = self.puesto.as_ref().map(|p| p.luces.clone()).unwrap_or_default();
                    let mut v = match n {
                        "g_LightsPosition" => luces.puntos.iter().flat_map(|p| p.0).collect(),
                        "g_LightsColorRadius" => luces.puntos.iter().flat_map(|p| p.1).collect(),
                        "g_LightAmbientColor" => luces.ambiente.to_vec(),
                        "g_LightSkylightColor" => luces.cielo.to_vec(),
                        _ => u.defecto.clone(),
                    };
                    if n == "g_LightsColorRadius" {
                        while v.len() < espacio::LUCES * 4 {
                            v.extend([0., 0., 0., 1.]);
                        }
                    }
                    v.resize(v.len().max(u.filas * u.ancho), 0.);
                    v
                }
                "g_ModelMatrix" if self.puesto.is_some() => {
                    let m = self.puesto.as_ref().map_or(espacio::IGUAL, |p| p.matriz);
                    (0..u.filas).flat_map(|f| (0..u.ancho).map(move |c| m[f * 4 + c])).collect()
                }
                "g_Alpha" | "g_UserAlpha" | "g_Brightness" | "g_Color" | "g_Color4" if u.defecto.is_empty() => vec![1.; 4],
                _ => u.defecto.clone(),
            };
            for f in 0..u.filas {
                for c in 0..u.ancho {
                    let identidad = u.filas >= 3 && u.ancho >= 3 && f % u.ancho == c;
                    let uno = if v.len() == 1 { v[0] } else { v.get(f * u.ancho + c).copied().unwrap_or(0.) };
                    valores[(u.fila + f) * 4 + c] = if v.is_empty() { identidad as i32 as f32 } else { uno };
                }
            }
        }
        Some(Some(Datos { bufer: bufer(&self.d3d, valores.len() * 4, D3D11_BIND_CONSTANT_BUFFER, false, None)?, valores, vivos, puesto: false }))
    }

    unsafe fn pase(&mut self, a: &Archivos, p: &Pase, tam: (u32, u32), de: &dyn Fn(&str) -> Option<(Lectura, (u32, u32), u32)>, esquinas: &[Vertice; 4], abrir: Descodificar) -> std::result::Result<PaseListo, String> {
        let leer = |n: &str, que: &str| a.texto(&format!("shaders/{n}.{que}")).ok_or(format!("falta {n}.{que}"));
        let (vert, frag) = (leer(&p.sombreador, "vert")?, leer(&p.sombreador, "frag")?);
        let incluir = |n: &str| a.texto(&format!("shaders/{n}"));
        let puestas: Vec<usize> = p.texturas.keys().chain(p.enlaces.keys()).copied().collect();
        let mut combos: Combos = p.combos.clone();
        let antes = traducir(&vert, &frag, &combos, &puestas, &incluir).ok_or("no se entiende")?;
        let uso = |modo: &Option<String>| match modo.as_deref() {
            Some("opacitymask") => Uso::Mascara,
            Some("flowmask") => Uso::Corriente,
            _ => Uso::Otro,
        };
        let mut lecturas = vec![];
        let mut medidas = vec![];
        let mut zona: Option<[f32; 4]> = None;
        for t in &antes.texturas {
            let i = t.indice;
            let nombre = p.enlaces.get(&i).or(t.defecto.as_ref().filter(|_| !p.texturas.contains_key(&i)));
            if let Some((l, m, formato)) = nombre.and_then(|n| de(n).or_else(|| self.ajena(n).map(|a| (Lectura::Vista(a.0), a.1, 0)))) {
                if formato != 0 {
                    combos.insert(format!("TEX{i}FORMAT"), formato as i32);
                }
                medidas.push((i, [m.0, m.1, m.0, m.1].map(|v| v as f32)));
                lecturas.push((i, l));
                continue;
            }
            let uso = uso(&t.modo);
            let puesta = p.texturas.get(&i);
            let mut img = puesta.and_then(|n| self.imagen(a, n, uso, abrir));
            if img.is_none() {
                img = t.defecto.as_ref().filter(|d| !d.starts_with("_rt_")).and_then(|n| self.imagen(a, n, uso, abrir));
            }
            let Some(img) = img else { continue };
            if puesta.is_some() && SOLO_EN_SU_MASCARA.iter().any(|n| p.sombreador.ends_with(n)) {
                zona = zona.or(img.zona);
            }
            if img.formato != 0 {
                combos.insert(format!("TEX{i}FORMAT"), img.formato as i32);
            }
            medidas.push((i, [img.w, img.h, img.w, img.h].map(|v| v as f32)));
            lecturas.push((i, Lectura::Fija(img)));
        }
        let t = if combos == p.combos { antes } else { traducir(&vert, &frag, &combos, &puestas, &incluir).ok_or("no se entiende")? };
        let programa = self.programa(&t.vertices.hlsl, &t.pixeles.hlsl)?;
        let puntos = t.vertices.hlsl.lines().filter(|l| l.split("//").next().is_some_and(|l| l.contains("g_ModelViewProjectionMatrix"))).count() > 1;
        let cuadro = match self.en_puntos.get(&tam) {
            _ if !puntos => self.esquinas.clone(),
            Some(b) => b.clone(),
            None => {
                let b = cuadrado(&self.d3d, tam.0 as f32, tam.1 as f32).ok_or("sin memoria")?;
                self.en_puntos.insert(tam, b.clone());
                b
            }
        };
        let datos = |e| self.datos(e, p, &medidas, tam, esquinas, puntos).ok_or("sin memoria");
        let datos = [datos(&t.vertices)?, datos(&t.pixeles)?];
        let zona = zona.map(|z| {
            let (w, h) = (tam.0 as f32, tam.1 as f32);
            RECT { left: (z[0] * w).floor() as i32, top: (z[1] * h).floor() as i32, right: (z[2] * w).ceil() as i32, bottom: (z[3] * h).ceil() as i32 }
        });
        Ok(PaseListo { programa, datos, lecturas, destino: None, zona, esquinas: cuadro })
    }

    unsafe fn programa(&mut self, vs: &str, ps: &str) -> std::result::Result<Rc<Programa>, String> {
        let forma = self.puesto.as_ref().map_or(0, |p| p.forma);
        let clave = (vs.to_string(), ps.to_string(), forma);
        if let Some(p) = self.programas.get(&clave) {
            return p.clone().ok_or("ya fallaba".into());
        }
        let hecho = (|| {
            let v = self.compilador.compilar(vs, s!("principal"), s!("vs_4_0"))?;
            let p = self.compilador.compilar(ps, s!("principal"), s!("ps_4_0"))?;
            let campos = [campo(s!("POSITION"), DXGI_FORMAT_R32G32B32_FLOAT, 0), campo(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, 12)];
            let de_modelo = campos_de(forma);
            programa(&self.d3d, &v, &p, if forma != 0 { &de_modelo } else { &campos }).map(Rc::new).ok_or("la gráfica no lo admite".to_string())
        })();
        self.programas.insert(clave, hecho.as_ref().ok().cloned());
        hecho
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn efecto(&mut self, a: &Archivos, e: &Efecto, id: i64, tam: (u32, u32), otros: &mut Vec<Lienzo>, esquinas: &[Vertice; 4], abrir: Descodificar) -> std::result::Result<Vec<Paso>, String> {
        let desde = otros.len();
        for h in &e.lienzos {
            let (w, h_) = h.tam.de(tam);
            let mut l = lienzo_de(&self.d3d, w, h_, &h.formato).ok_or("sin memoria")?;
            l.muestreo = if h.repite { 0 } else { 2 };
            otros.push(l);
        }
        let cual = |n: &str| e.lienzos.iter().position(|l| l.nombre == n).map(|i| desde + i);
        let mut pasos = vec![];
        for o in &e.ordenes {
            match o {
                Orden::Copiar { de, a } => pasos.push(Paso::Copiar(cual(de).ok_or("copia de nada")?, cual(a).ok_or("copia a nada")?)),
                Orden::Cambiar { de, a } => pasos.push(Paso::Cambiar(cual(de).ok_or("cambio de nada")?, cual(a).ok_or("cambio a nada")?)),
                Orden::Dibujar(p) => {
                    let destino = match &p.destino {
                        Some(d) => Some(cual(d).ok_or("dibujo en nada")?),
                        None => None,
                    };
                    let medida = destino.map_or(tam, |d| (otros[d].w, otros[d].h));
                    let de = |n: &str| if matches!(n, ANTES | "prev") || ajena(n) == Some(id) { Some((Lectura::Capa, tam, 0)) } else { cual(n).map(|i| (Lectura::Lienzo(i), (otros[i].w, otros[i].h), otros[i].formato)) };
                    let mut listo = self.pase(a, p, medida, &de, esquinas, abrir).map_err(|e| format!("{}: {e}", p.sombreador))?;
                    listo.destino = destino;
                    pasos.push(Paso::Dibujar(listo));
                }
            }
        }
        Ok(pasos)
    }

    unsafe fn mallas(&mut self, a: &Archivos, nombre: &str) -> Option<Rc<Vec<MallaLista>>> {
        if let Some(m) = self.modelos.get(nombre) {
            return m.clone();
        }
        let hecho = (|| {
            let b = a.leer(nombre)?;
            let subir = |b: &[u8], para| bufer(&self.d3d, b.len(), para, false, Some(b.as_ptr().cast()));
            let una = |m: espacio::Malla| Some(MallaLista { vertices: subir(m.vertices, D3D11_BIND_VERTEX_BUFFER)?, indices: subir(m.indices, D3D11_BIND_INDEX_BUFFER)?, cuantos: m.indices.len() as u32 / 2, forma: m.forma, materiales: m.materiales });
            mallas(&b)?.into_iter().map(una).collect::<Option<Vec<_>>>().map(Rc::new)
        })();
        if hecho.is_none() {
            apuntar(format!("Modelo que no se entiende: {nombre}"));
        }
        self.modelos.insert(nombre.to_string(), hecho.clone());
        hecho
    }

    unsafe fn modelo(&mut self, a: &Archivos, m: &Modelo, luces: &Rc<Luces>, tam: (u32, u32), abrir: Descodificar) -> Vec<Pieza> {
        let mut sale = vec![];
        let Some(mallas) = self.mallas(a, &m.archivo) else { return sale };
        let nada = entero([0., 0., 1., 1.]);
        for (cual, malla) in mallas.iter().enumerate() {
            let Some(nombre) = malla.materiales.get(m.piel).or(malla.materiales.first()) else { continue };
            let material = a.json(nombre);
            let Some(v) = material.as_ref().and_then(|m| m.get("passes")?.get(0)) else {
                apuntar(format!("Falta el material {nombre}"));
                continue;
            };
            let mut p = Pase::default();
            p.poner(v, a);
            let dice = |k: &str, que: &str| v.get(k).and_then(|t| t.as_str()) == Some(que);
            self.puesto = Some(Puesto { matriz: m.matriz, forma: malla.forma, luces: luces.clone() });
            let listo = self.pase(a, &p, tam, &|_| None, &nada, abrir);
            self.puesto = None;
            match listo {
                Ok(pase) => sale.push(Pieza {
                    mallas: mallas.clone(),
                    cual,
                    pase,
                    mezcla: if dice("blending", "additive") { 2 } else if dice("blending", "translucent") { 1 } else { 0 },
                    sin_mirar: dice("depthtest", "disabled"),
                    sin_tapar: dice("depthwrite", "disabled"),
                    dos_caras: dice("cullmode", "nocull"),
                    refleja: m.refleja,
                    sitio: [m.matriz[3], m.matriz[7], m.matriz[11]],
                    mira_escena: p.enlaces.values().any(|n| n == ESCENA),
                }),
                Err(e) => apuntar(format!("Pieza sin poner: {}: {e}", p.sombreador)),
            }
        }
        sale
    }

    unsafe fn capa(&mut self, a: &Archivos, i: &Imagen, escena: (f32, f32), escala: f32, abrir: Descodificar) -> Option<CapaLista> {
        let c = &i.capa;
        let mut base = None;
        let mut propia = None;
        let mut natural = (c.medida.0.abs(), c.medida.1.abs());
        if let Some(p) = &i.propio {
            let mut tam = (0, 0);
            for n in p.texturas.values() {
                if tam.0 > 0 && tam.0 as f32 >= natural.0 {
                    break;
                }
                let i = self.imagen(a, n, Uso::Otro, abrir);
                if tam.0 == 0 && i.is_none() {
                    return None;
                }
                tam = i.map_or(tam, |i| (tam.0.max(i.w), tam.1.max(i.h)));
            }
            if tam.0 > 0 {
                natural = (tam.0 as f32, tam.1 as f32);
            }
            propia = Some(p);
        } else if let Some(t) = &c.textura {
            let img = self.preparar(t, Uso::Imagen, abrir)?;
            natural = (img.w as f32, img.h as f32);
            if let (true, Some(z)) = (img.hoja.cuadros.len() > 1, img.hoja.cuadros.first()) {
                natural = (natural.0 * z[2], natural.1 * z[3]);
            }
            base = Some(Rc::new(img));
        } else if !i.copia {
            natural = (4., 4.);
            base = Some(Rc::new(Imagenes { vista: self.subir(&[255; 64], 4, 4, Uso::Otro)?, w: 4, h: 4, muestreo: 2, hoja: Hoja { cuadros: vec![[0., 0., 1., 1.]], razon: 1. }, segundos: vec![], zona: None, formato: 0 }));
        }
        let lado = |natural: f32, m: f32| (natural.min(m.abs() * escala).round() as u32).clamp(1, 8192);
        let tam = (lado(natural.0, c.medida.0), lado(natural.1, c.medida.1));
        let (s, k) = c.giro.sin_cos();
        let v = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y): (f32, f32)| {
            let (dx, dy) = (x * c.medida.0, y * c.medida.1);
            let (px, py) = (c.centro.0 + dx * k + dy * s, c.centro.1 - dx * s + dy * k);
            let uv = [x + 0.5, y + 0.5];
            Vertice { sitio: [px / escena.0 * 2. - 1., 1. - py / escena.1 * 2.], uv: [uv[0], uv[1], uv[0], uv[1]], color: c.tinte, mezcla: 0., hondo: 0. }
        });
        let mut otros = vec![];
        let mut pasos = vec![];
        for e in &i.efectos {
            match self.efecto(a, e, i.id, tam, &mut otros, &v, abrir) {
                Ok(p) => pasos.extend(p),
                Err(e) => apuntar(format!("Efecto sin poner: {e}")),
            }
        }
        pasos.retain(|p| !matches!(p, Paso::Dibujar(PaseListo { zona: Some(z), .. }) if z.right <= z.left || z.bottom <= z.top));
        if i.copia && pasos.is_empty() {
            return None;
        }
        let base = match (propia, base) {
            (Some(p), _) => match self.pase(a, p, tam, &|_| None, &v, abrir) {
                Ok(p) => Base::Propia(p),
                Err(e) => {
                    apuntar(format!("Imagen sin su sombreador: {}: {e}", p.sombreador));
                    let t = c.textura.as_ref()?;
                    Base::Cuadros(Rc::new(self.preparar(t, Uso::Imagen, abrir)?))
                }
            },
            (_, Some(b)) => Base::Cuadros(b),
            _ => Base::Copia,
        };
        let mut lienzos = vec![];
        for _ in 0..if pasos.is_empty() { 1 } else { 3 } {
            lienzos.push(lienzo(&self.d3d, tam.0, tam.1)?);
        }
        let l = CapaLista { base, lienzos, otros, pasos, esquinas: v, suma: c.suma, oculta: i.oculta, mezcla: self.junta(a, i.mezcla), raton: [0.5; 2] };
        let fin = &l.lienzos[l.queda()];
        self.ajenas.insert(i.id, (fin.vista.clone(), (fin.w, fin.h)));
        Some(l)
    }
}

/// Transparent objects that write depth are drawn from far to near.
fn por_lejania(cosas: &mut [Cosa], ojo: [f32; 3]) {
    let lejos = |c: &Cosa| match c {
        Cosa::Pieza(p) if p.mezcla == 1 && !p.sin_tapar && !p.sin_mirar => Some(p.sitio.iter().zip(ojo).map(|(s, o)| (s - o).powi(2)).sum::<f32>()),
        _ => None,
    };
    for tramo in cosas.split_mut(|c| matches!(c, Cosa::Capa(_))) {
        let v: Vec<usize> = (0..tramo.len()).filter(|i| lejos(&tramo[*i]).is_some()).collect();
        for _ in 0..v.len() {
            for w in v.windows(2) {
                if lejos(&tramo[w[0]]) < lejos(&tramo[w[1]]) {
                    tramo.swap(w[0], w[1]);
                }
            }
        }
    }
}

fn orden(p: &Plano) -> Vec<usize> {
    fn ir(p: &Plano, n: usize, vistos: &mut Vec<bool>, sale: &mut Vec<usize>) {
        if std::mem::replace(&mut vistos[n], true) {
            return;
        }
        if let Objeto::Imagen(i) = &p.objetos[n] {
            for id in i.usa() {
                if let Some(o) = p.objetos.iter().position(|o| matches!(o, Objeto::Imagen(i) if i.id == id)) {
                    ir(p, o, vistos, sale);
                }
            }
        }
        sale.push(n);
    }
    let (mut vistos, mut sale) = (vec![false; p.objetos.len()], vec![]);
    (0..p.objetos.len()).for_each(|n| ir(p, n, &mut vistos, &mut sale));
    sale
}

struct Momento {
    tiempo: f32,
    paso: f32,
    raton: [f32; 2],
    raton_antes: [f32; 2],
    mirada: [f32; 2],
    sonido: [f32; 16],
    vista: Option<Vista>,
}

impl Escenario {
    pub fn abrir(o: &Opciones, d3d: &ID3D11Device, ctx: &ID3D11DeviceContext, abrir: Descodificar) -> Option<Escenario> {
        let ruta = std::path::Path::new(&o.archivo);
        let b = escena::abrir(ruta)?;
        let a = Archivos::abrir(&b, ruta)?;
        let mut p = Plano::leer(&a, &ruta.file_stem()?.to_string_lossy())?;
        if !p.tiene_efectos() || (o.sin_efectos && !p.en_3d()) {
            return None;
        }
        if let (true, Some(m)) = (p.sin_medida(), monitores().iter().max_by_key(|m| m.w * m.h)) {
            p.medir(m.w.clamp(1, 8192) as usize, m.h.clamp(1, 8192) as usize);
        }
        let inicio = Instant::now();
        apuntar(format!("Escena de {}x{} con {} partes, archivos comunes: {}", p.ancho, p.alto, p.objetos.len(), a.hay_comunes()));
        let e = unsafe { Self::montar(o, &a, &mut p, d3d, ctx, abrir) };
        match &e {
            Some(e) => {
                let efectos: usize = e.cosas.iter().map(|c| if let Cosa::Capa(c) = c { c.pasos.len() } else { 0 }).sum();
                apuntar(format!("Escena lista en {} ms: {} partes, {efectos} pasos y {:.1} millones de puntos por imagen, a {}x{}", inicio.elapsed().as_millis(), e.cosas.len(), e.puntos() as f32 / 1e6, e.lienzo.w, e.lienzo.h));
            }
            None => apuntar("La escena se queda quieta: no se puede dibujar con efectos".into()),
        }
        e
    }

    unsafe fn montar(o: &Opciones, a: &Archivos, p: &mut Plano, d3d: &ID3D11Device, ctx: &ID3D11DeviceContext, abrir: Descodificar) -> Option<Escenario> {
        let escena = (p.ancho as f32, p.alto as f32);
        let hace_falta = |w: i32, h: i32| {
            let (x, y) = (w as f32 / escena.0, h as f32 / escena.1);
            if o.encaje == Encaje::Ajustar { x.min(y) } else { x.max(y) }
        };
        let escala = monitores().iter().map(|r| hace_falta(r.w, r.h)).fold(0., f32::max).min(1.);
        let escala = if escala > 0. { escala } else { 1. };
        let lado = |n: f32| ((n * escala).round() as u32).max(1);
        let lienzo_final = lienzo(d3d, lado(escena.0), lado(escena.1))?;
        let mut t = Taller::nuevo(d3d, ctx, &lienzo_final)?;
        let mundo = p.mundo.take();
        let luces = Rc::new(mundo.as_ref().map(|m| Luces { puntos: m.luces.puntos.clone(), ..m.luces }).unwrap_or_default());
        let espejo = p.objetos.iter().any(|o| matches!(o, Objeto::Modelo(m) if m.refleja));
        let reflejo = if espejo { Some(lienzo(d3d, (lienzo_final.w / 2).max(1), (lienzo_final.h / 2).max(1))?) } else { None };
        t.reflejo = reflejo.as_ref().map(|r| (r.vista.clone(), (r.w, r.h)));
        let mut cosas: Vec<Vec<Cosa>> = p.objetos.iter().map(|_| vec![]).collect();
        let mut texturas = HashMap::new();
        let mut deforman = HashMap::new();
        for n in orden(p) {
            match &p.objetos[n] {
                Objeto::Imagen(i) => cosas[n] = t.capa(a, i, escena, escala, abrir).map(|c| Cosa::Capa(Box::new(c))).into_iter().collect(),
                Objeto::Modelo(m) => cosas[n] = t.modelo(a, m, &luces, (lienzo_final.w, lienzo_final.h), abrir).into_iter().map(Cosa::Pieza).collect(),
                Objeto::Brillo { textura, en, medida, con_la_camara } => cosas[n] = t.imagen(a, textura, Uso::Otro, abrir).map(|i| Cosa::Brillo(i, *en, *medida, *con_la_camara)).into_iter().collect(),
                Objeto::Particulas(g, lugar, ajuste) => {
                    let mut nombres = vec![];
                    g.texturas(&mut nombres);
                    for n in nombres {
                        if let Some(i) = t.imagen(a, n, Uso::Particula, abrir) {
                            texturas.insert(n.to_string(), i);
                        }
                    }
                    for (n, k) in g.deformados() {
                        let i = t.imagen(a, n, Uso::Otro, abrir);
                        deforman.entry(n.to_string()).or_insert_with(|| i.as_ref().and_then(|i| t.deformar(a, i.formato, k)));
                        texturas.extend(i.map(|i| (n.to_string(), i)));
                    }
                    let mut nube = Nube::nueva(g.clone(), *lugar, *ajuste, n as u32 + 1);
                    nube.calentar();
                    cosas[n] = vec![Cosa::Nube(nube)];
                }
            }
        }
        let mut cosas: Vec<Cosa> = cosas.into_iter().flatten().collect();
        if let Some(m) = &mundo {
            por_lejania(&mut cosas, m.camara.en(0., 1.6).ojo);
        }
        let imagenes = p.objetos.iter().any(|o| matches!(o, Objeto::Imagen(i) if !i.oculta) || matches!(o, Objeto::Modelo(_)));
        if !cosas.iter().any(|c| matches!(c, Cosa::Capa(c) if !c.oculta) || matches!(c, Cosa::Pieza(_))) && (imagenes || texturas.is_empty()) {
            return None;
        }
        let debajo = if cosas.iter().any(|c| matches!(c, Cosa::Capa(c) if c.mezcla.is_some())) || !deforman.is_empty() { Some(lienzo(d3d, lienzo_final.w, lienzo_final.h)?) } else { None };
        let mezcla = |a: D3D11_BLEND, b: D3D11_BLEND, c: D3D11_BLEND, d: D3D11_BLEND| {
            let mut m = D3D11_BLEND_DESC::default();
            m.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: a,
                DestBlend: b,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: c,
                DestBlendAlpha: d,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            hacer(|v| d3d.CreateBlendState(&m, Some(v)))
        };
        let encima = mezcla(D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_INV_SRC_ALPHA)?;
        let sumando = mezcla(D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_ZERO, D3D11_BLEND_ONE)?;
        let r = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ScissorEnable: true.into(), ..Default::default() };
        let i: Vec<u16> = (0..TANDA as u16).flat_map(|n| [0, 1, 2, 0, 2, 3].map(|k| n * 4 + k)).collect();
        let oye = |p: &PaseListo| p.datos.iter().flatten().any(|d| d.vivos.iter().any(|v| matches!(v.0, Vivo::Sonido(_))));
        let suena = cosas.iter().any(|c| match c {
            Cosa::Capa(c) => c.pasos.iter().any(|p| matches!(p, Paso::Dibujar(p) if oye(p))) || matches!(&c.base, Base::Propia(p) if oye(p)),
            Cosa::Pieza(p) => oye(&p.pase),
            Cosa::Brillo(..) => false,
            Cosa::Nube(n) => n.escucha(),
        });
        let volumen = o.volumen as f32 / 100.;
        let musica = p.sonidos.iter().filter(|_| volumen > 0.).filter_map(|(n, v)| Musica::abrir(&a.leer(n)?, n, v * volumen).ok()).collect();
        let resplandor = p.resplandor.and_then(|r| t.resplandor(&lienzo_final, r));
        let espacio = match mundo {
            Some(m) => Some(Espacio::nuevo(d3d, m, &lienzo_final, reflejo)?),
            None => None,
        };
        let mut e = Escenario {
            negro: if espacio.is_some() { Some(lienzo(d3d, 1, 1)?) } else { None },
            espacio,
            vertices: bufer(d3d, TANDA * 4 * size_of::<Vertice>(), D3D11_BIND_VERTEX_BUFFER, true, None)?,
            indices: bufer(d3d, i.len() * 2, D3D11_BIND_INDEX_BUFFER, false, Some(i.as_ptr().cast()))?,
            mezclas: [None, Some(encima), Some(sumando)],
            recorte: hacer(|v| d3d.CreateRasterizerState(&r, Some(v)))?,
            ctx: ctx.clone(),
            pegar: t.pegar,
            muestreos: t.muestreos,
            texturas,
            resplandor,
            musica,
            lienzo: lienzo_final,
            debajo,
            deforman,
            mirada: [0.5; 2],
            escena,
            fondo: p.fondo,
            cosas,
            tiempo: 0.,
            cuenta: Some((0, Instant::now(), procesador())),
            cronometro: Cronometro::nuevo(d3d),
            antes: Instant::now(),
            siguiente: Instant::now(),
            cada: Duration::from_micros(1_000_000 / if o.fps > 0 { o.fps } else { FPS }.max(1) as u64),
            medidor: suena.then(Medidor::nuevo),
            v: vec![],
        };
        if let Some(n) = &e.negro {
            ctx.ClearRenderTargetView(&n.destino, &[0., 0., 0., 1.]);
        }
        e.fijas();
        Some(e)
    }

    fn puntos(&self) -> u64 {
        let area = |l: &Lienzo| l.w as u64 * l.h as u64;
        let paso = |c: &CapaLista, p: &Paso| match p {
            Paso::Copiar(_, a) => area(&c.otros[*a]),
            Paso::Cambiar(..) => 0,
            Paso::Dibujar(PaseListo { destino: Some(d), .. }) => area(&c.otros[*d]),
            Paso::Dibujar(p) => p.poca(&c.lienzos[0]).map_or(area(&c.lienzos[0]), |z| 2 * (z.right - z.left) as u64 * (z.bottom - z.top) as u64),
        };
        let capa = |c: &CapaLista| area(&self.lienzo) + c.pasos.iter().map(|p| paso(c, p)).sum::<u64>();
        self.cosas.iter().map(|c| if let Cosa::Capa(c) = c { capa(c) } else { 0 }).sum()
    }

    pub fn pausar(&mut self, si: bool) {
        if let Some(c) = &mut self.cuenta {
            *c = (0, Instant::now(), procesador());
        }
        self.musica.iter().for_each(|m| m.pausar(si));
    }

    pub fn espera(&self) -> Duration {
        self.siguiente.saturating_duration_since(Instant::now())
    }

    pub fn medida(&self, e: Encaje, pantalla: (i32, i32)) -> (u32, u32) {
        let (o, p) = ((self.lienzo.w as f32, self.lienzo.h as f32), (pantalla.0 as f32, pantalla.1 as f32));
        let (s, d) = encajar(e, o, p);
        let lado = |s0: f32, s1: f32, d0: f32, d1: f32, o: f32| (((s1 - s0) * o / (d1 - d0)).round() as u32).max(1);
        (lado(s[0], s[2], d[0], d[2], o.0), lado(s[1], s[3], d[1], d[3], o.1))
    }

    pub fn paso(&mut self, pantallas: &[Pantalla], todas: bool) -> bool {
        if !todas && !self.espera().is_zero() {
            return false;
        }
        let paso = std::mem::replace(&mut self.antes, Instant::now()).elapsed().as_secs_f32().min(0.1);
        self.tiempo = (self.tiempo + paso) % 7200.;
        self.siguiente = (self.siguiente + self.cada).max(Instant::now());
        if let Some((n, desde, gastado)) = &mut self.cuenta {
            *n += 1;
            let s = desde.elapsed().as_secs_f32();
            if s > 20. {
                let fps = *n as f32 / s;
                let grafica = unsafe { self.cronometro.take().and_then(|c| c.leer(&self.ctx)) }.map_or(String::new(), |ms| format!(", {ms:.2} ms de gráfica cada una ({:.1} %)", ms * fps / 10.));
                apuntar(format!("{fps:.1} imágenes por segundo, {:.1} % de un procesador{grafica}", (procesador() - *gastado).as_secs_f32() / s * 100.));
                self.cuenta = None;
            }
        }
        unsafe {
            let medida = self.cronometro.as_ref().filter(|_| self.cuenta.is_some_and(|c| c.0 == 120));
            medida.inspect(|c| c.marcar(&self.ctx, true));
            self.componer(paso, pantallas);
            let medida = self.cronometro.as_ref().filter(|_| self.cuenta.is_some_and(|c| c.0 == 120));
            medida.inspect(|c| c.marcar(&self.ctx, false));
            let mut algo = false;
            for p in pantallas.iter().filter(|p| p.visible || todas) {
                let Ok(t) = p.cadena.GetBuffer::<ID3D11Texture2D>(0) else { continue };
                let (tw, th) = p.medida;
                let (cw, ch) = (tw.min(self.lienzo.w), th.min(self.lienzo.h));
                let (sx, sy) = ((self.lienzo.w - cw) / 2, (self.lienzo.h - ch) / 2);
                if cw < tw || ch < th {
                    let d3d = self.ctx.GetDevice();
                    if let Some(v) = d3d.ok().and_then(|d| hacer(|v| d.CreateRenderTargetView(&t, None, Some(v)))) {
                        let v: ID3D11RenderTargetView = v;
                        self.ctx.ClearRenderTargetView(&v, &[0., 0., 0., 1.]);
                    }
                }
                let caja = D3D11_BOX { left: sx, top: sy, front: 0, right: sx + cw, bottom: sy + ch, back: 1 };
                self.ctx.CopySubresourceRegion(&t, 0, (tw - cw) / 2, (th - ch) / 2, 0, &self.lienzo.t, 0, Some(&caja));
                algo |= p.presentar();
            }
            algo
        }
    }

    unsafe fn raton(&self, pantallas: &[Pantalla]) -> Option<[f32; 2]> {
        let mut q = POINT::default();
        GetCursorPos(&mut q).ok()?;
        let p = pantallas.iter().find(|p| (p.r.x..p.r.x + p.r.w).contains(&q.x) && (p.r.y..p.r.y + p.r.h).contains(&q.y))?;
        let en = |q: i32, desde: i32, w: i32, m: u32, l: u32, e: f32| (((q - desde) as f32 / w as f32 - 0.5) * m as f32 / l as f32 + 0.5) * e;
        Some([en(q.x, p.r.x, p.r.w, p.medida.0, self.lienzo.w, self.escena.0), self.escena.1 - en(q.y, p.r.y, p.r.h, p.medida.1, self.lienzo.h, self.escena.1)])
    }

    unsafe fn componer(&mut self, paso: f32, pantallas: &[Pantalla]) {
        let raton = self.raton(pantallas);
        if let Some([x, y]) = raton {
            let k = 1. - (-paso * 6.).exp();
            let (x, y) = (x / self.escena.0, 1. - y / self.escena.1);
            self.mirada = [self.mirada[0] + (x.clamp(0., 1.) - self.mirada[0]) * k, self.mirada[1] + (y.clamp(0., 1.) - self.mirada[1]) * k];
        }
        if let Some(e) = &mut self.espacio {
            e.vista = e.mundo.camara.en(self.tiempo, self.lienzo.w as f32 / self.lienzo.h as f32);
        }
        let vista = self.espacio.as_ref().map(|e| e.vista);
        let mut m = Momento { vista, tiempo: self.tiempo, paso, raton: [0.5; 2], raton_antes: [0.5; 2], mirada: self.mirada, sonido: [0.; 16] };
        if let Some(s) = &mut self.medidor {
            s.medir();
            m.sonido = s.dieciseis();
            #[cfg(feature = "wine")]
            if std::env::var_os("SONIDO").is_some() {
                m.sonido = std::array::from_fn(|i| 0.5 + 0.45 * (i as f32 * 1.3 + self.tiempo).sin());
            }
        }
        self.ctx.RSSetState(&self.recorte);
        self.ctx.ClearRenderTargetView(&self.lienzo.destino, &[self.fondo[0], self.fondo[1], self.fondo[2], 1.]);
        let mut cosas = std::mem::take(&mut self.cosas);
        self.reflejar(&mut cosas, &mut m);
        let mut dentro = false;
        if let Some(e) = &self.espacio {
            self.ctx.ClearDepthStencilView(&e.lienzo.hondo, D3D11_CLEAR_DEPTH.0, 1., 0);
        }
        for c in &mut cosas {
            if self.espacio.is_some() {
                let hondo = !matches!(c, Cosa::Capa(_));
                match (dentro, hondo) {
                    (false, true) => self.entrar(),
                    (true, false) => self.volcar(),
                    _ => {}
                }
                dentro = hondo;
            }
            match c {
                Cosa::Pieza(p) => {
                    if p.mira_escena {
                        self.volcar();
                        self.en_el_mundo();
                    }
                    self.pieza(p, &m);
                }
                Cosa::Brillo(i, en, medida, con_la_camara) => self.brillo(i, *en, *medida, *con_la_camara),
                Cosa::Capa(c) => {
                    let ahora = raton.map_or(c.raton, |[x, y]| c.dentro([x / self.escena.0 * 2. - 1., y / self.escena.1 * 2. - 1.]));
                    (m.raton, m.raton_antes) = (ahora, std::mem::replace(&mut c.raton, ahora));
                    self.capa(c, &m);
                }
                Cosa::Nube(n) => {
                    n.mover(&Ahora { paso, raton, sonido: &m.sonido });
                    self.nube(n);
                }
            }
        }
        self.cosas = cosas;
        if dentro {
            self.volcar();
        }
        if let Some(r) = &self.resplandor {
            let v = entero([0., 0., 1., 1.]);
            let [a, b] = &r.lienzos;
            for (i, de, en) in [(0, &self.lienzo, a), (1, a, b), (2, b, a)] {
                self.en(en, None);
                self.cuadrados_con(&r.ps[i], &v, &de.vista, 2, 0);
            }
            self.en(&self.lienzo, None);
            self.cuadrados(&v, &a.vista, 2, 2);
        }
        if let Some(n) = vista.map(|v| v.apagada).filter(|n| *n > 0.) {
            let mut v = entero([0., 0., 1., 1.]);
            v.iter_mut().for_each(|v| v.color = [0., 0., 0., n]);
            if let Some(l) = &self.negro {
                self.en(&self.lienzo, None);
                self.cuadrados(&v, &l.vista, 2, 1);
            }
        }
        self.ctx.OMSetRenderTargets(None, None);
    }

    unsafe fn reflejar(&self, cosas: &mut [Cosa], m: &mut Momento) {
        let Some(e) = &self.espacio else { return };
        let Some((l, h)) = &e.reflejo else { return };
        self.ctx.ClearRenderTargetView(&h.destino, &[self.fondo[0], self.fondo[1], self.fondo[2], 1.]);
        self.ctx.ClearDepthStencilView(&h.hondo, D3D11_CLEAR_DEPTH.0, 1., 0);
        self.en_hondo(h);
        m.vista = Some(e.vista.espejo());
        for c in cosas {
            if let Cosa::Pieza(p) = c {
                if p.refleja {
                    self.pieza(p, m);
                }
            }
        }
        m.vista = Some(e.vista);
        self.ctx.OMSetRenderTargets(None, None);
        self.ctx.RSSetState(&self.recorte);
        self.ctx.CopyResource(&l.t, &h.t);
    }

    unsafe fn en_hondo(&self, h: &Hondo) {
        self.ctx.PSSetShaderResources(0, Some(&[const { None }; sombreador::MAX_TEXTURAS]));
        self.ctx.OMSetRenderTargets(Some(&[Some(h.destino.clone())]), &h.hondo);
        self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: h.w as f32, Height: h.h as f32, MaxDepth: 1., ..Default::default() }]));
        self.ctx.RSSetScissorRects(Some(&[RECT { left: 0, top: 0, right: h.w as i32, bottom: h.h as i32 }]));
    }

    unsafe fn en_el_mundo(&self) {
        if let Some(e) = &self.espacio {
            self.en_hondo(&e.lienzo);
        }
    }

    unsafe fn entrar(&self) {
        let Some(e) = &self.espacio else { return };
        self.en_el_mundo();
        self.ctx.OMSetDepthStencilState(&e.fondos[3], 0);
        self.cuadrados(&entero([0., 0., 1., 1.]), &self.lienzo.vista, 2, 0);
        self.ctx.PSSetShaderResources(0, Some(&[None]));
    }

    unsafe fn volcar(&self) {
        let Some(e) = &self.espacio else { return };
        self.ctx.OMSetRenderTargets(None, None);
        self.ctx.PSSetShaderResources(0, Some(&[const { None }; sombreador::MAX_TEXTURAS]));
        self.ctx.RSSetState(&self.recorte);
        if e.lienzo.muestras > 1 {
            self.ctx.ResolveSubresource(&self.lienzo.t, 0, &e.lienzo.t, 0, DXGI_FORMAT_B8G8R8A8_UNORM);
        } else {
            self.ctx.CopyResource(&self.lienzo.t, &e.lienzo.t);
        }
    }

    unsafe fn pieza(&self, p: &mut Pieza, m: &Momento) {
        let Some(e) = &self.espacio else { return };
        let Some(malla) = p.mallas.get(p.cual) else { return };
        self.ctx.RSSetState(&e.caras[p.dos_caras as usize]);
        self.ctx.OMSetDepthStencilState(&e.fondos[p.sin_mirar as usize | (p.sin_tapar as usize) << 1], 0);
        self.preparar(&mut p.pase, &self.lienzo.vista, &[], m);
        self.ctx.OMSetBlendState(self.mezclas[p.mezcla].as_ref(), None, u32::MAX);
        self.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        self.ctx.IASetVertexBuffers(0, 1, Some(&Some(malla.vertices.clone())), Some(&(espacio::paso(malla.forma).unwrap_or(20) as u32)), Some(&0));
        self.ctx.IASetIndexBuffer(&malla.indices, DXGI_FORMAT_R16_UINT, 0);
        self.ctx.DrawIndexed(malla.cuantos, 0, 0);
        self.ctx.VSSetShaderResources(0, Some(&[const { None }; sombreador::MAX_TEXTURAS]));
    }

    unsafe fn brillo(&self, i: &Imagenes, en: [f32; 3], medida: f32, con_la_camara: bool) {
        let Some(e) = &self.espacio else { return };
        let v = &e.vista;
        let centro = if con_la_camara { std::array::from_fn(|k| v.ojo[k] + en[k]) } else { en };
        if v.ver(centro)[2] > 1. {
            return;
        }
        let q = entero([0., 0., 1., 1.]).map(|mut q| {
            let [x, y, z] = v.ver(v.de_cara(centro, q.sitio[0] * medida / 2., q.sitio[1] * medida / 2.));
            (q.sitio, q.hondo) = ([x, y], if con_la_camara { 0.99999 } else { z });
            q
        });
        self.ctx.RSSetState(&e.caras[1]);
        self.ctx.OMSetDepthStencilState(&e.fondos[2], 0);
        self.cuadrados(&q, &i.vista, i.muestreo | 2, 2);
    }

    unsafe fn en(&self, l: &Lienzo, zona: Option<RECT>) {
        self.ctx.PSSetShaderResources(0, Some(&[const { None }; sombreador::MAX_TEXTURAS]));
        self.ctx.OMSetRenderTargets(Some(&[Some(l.destino.clone())]), None);
        self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: l.w as f32, Height: l.h as f32, MaxDepth: 1., ..Default::default() }]));
        self.ctx.RSSetScissorRects(Some(&[zona.unwrap_or(RECT { left: 0, top: 0, right: l.w as i32, bottom: l.h as i32 })]));
    }

    unsafe fn cuadrados(&self, v: &[Vertice], textura: &ID3D11ShaderResourceView, muestreo: usize, mezcla: usize) {
        self.cuadrados_con(&self.pegar.ps, v, textura, muestreo, mezcla);
    }

    unsafe fn cuadrados_con(&self, ps: &ID3D11PixelShader, v: &[Vertice], textura: &ID3D11ShaderResourceView, muestreo: usize, mezcla: usize) {
        self.ctx.VSSetShader(&self.pegar.vs, None);
        self.ctx.PSSetShader(ps, None);
        self.ctx.IASetInputLayout(&self.pegar.entrada);
        self.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        self.ctx.IASetVertexBuffers(0, 1, Some(&Some(self.vertices.clone())), Some(&(size_of::<Vertice>() as u32)), Some(&0));
        self.ctx.IASetIndexBuffer(&self.indices, DXGI_FORMAT_R16_UINT, 0);
        self.ctx.PSSetShaderResources(0, Some(&[Some(textura.clone())]));
        self.ctx.PSSetSamplers(0, Some(&[Some(self.muestreos[muestreo].clone())]));
        self.ctx.OMSetBlendState(self.mezclas[mezcla].as_ref(), None, u32::MAX);
        for t in v.chunks(TANDA * 4) {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            if self.ctx.Map(&self.vertices, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).is_err() {
                return;
            }
            std::ptr::copy_nonoverlapping(t.as_ptr(), m.pData.cast(), t.len());
            self.ctx.Unmap(&self.vertices, 0);
            self.ctx.DrawIndexed(t.len() as u32 / 4 * 6, 0, 0);
        }
    }

    unsafe fn fijas(&mut self) {
        let mut cosas = std::mem::take(&mut self.cosas);
        self.ctx.RSSetState(&self.recorte);
        for c in &mut cosas {
            let Cosa::Capa(c) = c else { continue };
            if let Base::Cuadros(i) = &c.base {
                if i.segundos.len() < 2 {
                    self.cuadro(i, 0., &c.lienzos[c.lienzos.len() - 1]);
                    c.base = Base::Fija;
                }
            }
        }
        self.cosas = cosas;
    }

    unsafe fn cuadro(&self, i: &Imagenes, tiempo: f32, l: &Lienzo) {
        let total: f32 = i.segundos.iter().sum();
        let mut t = if total > 0. { tiempo % total } else { 0. };
        let n = i.segundos.iter().position(|s| {
            t -= s;
            t < 0.
        });
        let z = i.hoja.cuadros[n.unwrap_or(0)];
        self.en(l, None);
        self.cuadrados(&entero(z), &i.vista, i.muestreo | 2, 0);
    }

    unsafe fn pase(&self, p: &mut PaseListo, capa: &ID3D11ShaderResourceView, otros: &[Lienzo], m: &Momento) {
        self.preparar(p, capa, otros, m);
        self.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        self.ctx.IASetVertexBuffers(0, 1, Some(&Some(p.esquinas.clone())), Some(&20), Some(&0));
        self.ctx.OMSetBlendState(None, None, u32::MAX);
        self.ctx.Draw(4, 0);
        self.ctx.VSSetShaderResources(0, Some(&[const { None }; sombreador::MAX_TEXTURAS]));
    }

    unsafe fn preparar(&self, p: &mut PaseListo, capa: &ID3D11ShaderResourceView, otros: &[Lienzo], m: &Momento) {
        let mut vistas = [const { None }; sombreador::MAX_TEXTURAS];
        let mut muestreos = [const { None }; sombreador::MAX_TEXTURAS];
        for (i, l) in &p.lecturas {
            let (v, s) = match l {
                Lectura::Capa => (capa, 2),
                Lectura::Lienzo(n) => (&otros[*n].vista, otros[*n].muestreo),
                Lectura::Vista(v) => (v, 2),
                Lectura::Fija(f) => (&f.vista, f.muestreo),
            };
            (vistas[*i], muestreos[*i]) = (Some(v.clone()), Some(self.muestreos[s].clone()));
        }
        for (i, d) in p.datos.iter_mut().enumerate() {
            let Some(d) = d else { continue };
            d.poner(&self.ctx, m);
            let b = [Some(d.bufer.clone())];
            if i == 0 { self.ctx.VSSetConstantBuffers(0, Some(&b)) } else { self.ctx.PSSetConstantBuffers(0, Some(&b)) }
        }
        self.ctx.PSSetShaderResources(0, Some(&vistas));
        self.ctx.PSSetSamplers(0, Some(&muestreos));
        self.ctx.VSSetShaderResources(0, Some(&vistas));
        self.ctx.VSSetSamplers(0, Some(&muestreos));
        self.ctx.VSSetShader(&p.programa.vs, None);
        self.ctx.PSSetShader(&p.programa.ps, None);
        self.ctx.IASetInputLayout(&p.programa.entrada);
    }

    unsafe fn capa(&self, c: &mut CapaLista, m: &Momento) {
        let ultimo = c.lienzos.len() - 1;
        match &mut c.base {
            Base::Fija => {}
            Base::Cuadros(i) => self.cuadro(i, m.tiempo, &c.lienzos[ultimo]),
            Base::Propia(p) => {
                self.en(&c.lienzos[ultimo], None);
                self.pase(p, &self.lienzo.vista, &[], m);
            }
            Base::Copia => {
                let l = &c.lienzos[ultimo];
                let mut v = entero([0., 0., 1., 1.]);
                for (v, e) in v.iter_mut().zip(&c.esquinas) {
                    let (x, y) = (e.sitio[0] / 2. + 0.5, 0.5 - e.sitio[1] / 2.);
                    v.uv = [x, y, x, y];
                }
                self.en(l, None);
                self.cuadrados(&v, &self.lienzo.vista, 2, 0);
            }
        }
        let mut en = ultimo;
        for p in &mut c.pasos {
            match p {
                Paso::Copiar(de, a) => self.ctx.CopyResource(&c.otros[*a].t, &c.otros[*de].t),
                Paso::Cambiar(a, b) => c.otros.swap(*a, *b),
                Paso::Dibujar(p) if p.destino.is_some() => {
                    self.en(&c.otros[p.destino.unwrap_or(0)], None);
                    self.pase(p, &c.lienzos[en].vista, &c.otros, m);
                }
                Paso::Dibujar(p) => {
                    let poca = p.poca(&c.lienzos[0]);
                    if poca.is_some() && en == 2 {
                        self.ctx.CopyResource(&c.lienzos[0].t, &c.lienzos[2].t);
                        en = 0;
                    }
                    let otro = if en == 0 { 1 } else { 0 };
                    self.en(&c.lienzos[otro], poca);
                    self.pase(p, &c.lienzos[en].vista, &c.otros, m);
                    match poca {
                        Some(z) => {
                            let caja = D3D11_BOX { left: z.left as u32, top: z.top as u32, front: 0, right: z.right as u32, bottom: z.bottom as u32, back: 1 };
                            self.ctx.PSSetShaderResources(0, Some(&[const { None }; sombreador::MAX_TEXTURAS]));
                            self.ctx.CopySubresourceRegion(&c.lienzos[en].t, 0, caja.left, caja.top, 0, &c.lienzos[otro].t, 0, Some(&caja));
                        }
                        None => en = otro,
                    }
                }
            }
        }
        if c.oculta {
            return;
        }
        if let (Some(ps), Some(l)) = (&c.mezcla, &self.debajo) {
            self.ctx.OMSetRenderTargets(None, None);
            self.ctx.CopyResource(&l.t, &self.lienzo.t);
            self.en(&self.lienzo, None);
            self.ctx.PSSetShaderResources(1, Some(&[Some(l.vista.clone())]));
            self.cuadrados_con(ps, &c.esquinas, &c.lienzos[en].vista, 2, 0);
            return;
        }
        self.en(&self.lienzo, None);
        self.cuadrados(&c.esquinas, &c.lienzos[en].vista, 2, if c.suma { 2 } else { 1 });
    }

    unsafe fn nube(&mut self, n: &Nube) {
        if let Some(t) = self.texturas.get(&n.grupo.textura) {
            let mut v = std::mem::take(&mut self.v);
            v.clear();
            let vista = self.espacio.as_ref().filter(|e| !e.mundo.camara.es_plana()).map(|e| &e.vista);
            n.vertices(&t.hoja, self.escena, vista, &mut v);
            let mezcla = if n.grupo.mezcla == Mezcla::Suma { 2 } else { 1 };
            match &n.grupo.deforma {
                Some((nombre, _)) => {
                    if let (Some(Some(ps)), Some(normal), Some(l), false) = (self.deforman.get(nombre), self.texturas.get(nombre), &self.debajo, v.is_empty()) {
                        self.ctx.OMSetRenderTargets(None, None);
                        self.ctx.CopyResource(&l.t, &self.lienzo.t);
                        self.en(&self.lienzo, None);
                        self.ctx.PSSetShaderResources(1, Some(&[Some(l.vista.clone()), Some(normal.vista.clone())]));
                        self.cuadrados_con(ps, &v, &t.vista, t.muestreo, mezcla);
                    }
                }
                None => {
                    match &self.espacio {
                        Some(e) => {
                            self.ctx.RSSetState(&e.caras[1]);
                            self.ctx.OMSetDepthStencilState(&e.fondos[if vista.is_some() { 2 } else { 3 }], 0);
                        }
                        None => self.en(&self.lienzo, None),
                    }
                    self.cuadrados(&v, &t.vista, t.muestreo, mezcla);
                }
            }
            self.v = v;
        }
        n.hijos.iter().for_each(|h| self.nube(h));
    }
}

struct Cronometro {
    fiable: ID3D11Query,
    marcas: [ID3D11Query; 2],
}

impl Cronometro {
    unsafe fn nuevo(d3d: &ID3D11Device) -> Option<Cronometro> {
        let pregunta = |q| {
            let d = D3D11_QUERY_DESC { Query: q, MiscFlags: 0 };
            hacer(|v| d3d.CreateQuery(&d, Some(v)))
        };
        Some(Cronometro { fiable: pregunta(D3D11_QUERY_TIMESTAMP_DISJOINT)?, marcas: [pregunta(D3D11_QUERY_TIMESTAMP)?, pregunta(D3D11_QUERY_TIMESTAMP)?] })
    }

    unsafe fn marcar(&self, ctx: &ID3D11DeviceContext, principio: bool) {
        if principio {
            ctx.Begin(&self.fiable);
            ctx.End(&self.marcas[0]);
        } else {
            ctx.End(&self.marcas[1]);
            ctx.End(&self.fiable);
        }
    }

    unsafe fn leer(&self, ctx: &ID3D11DeviceContext) -> Option<f32> {
        let mut f = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
        ctx.GetData(&self.fiable, Some((&raw mut f).cast()), size_of_val(&f) as u32, 0).ok()?;
        let [a, b] = self.marcas.each_ref().map(|m| {
            let mut n = 0u64;
            ctx.GetData(m, Some((&raw mut n).cast()), 8, 0).ok().map(|_| n)
        });
        let (a, b) = (a?, b?);
        (!f.Disjoint.as_bool() && f.Frequency > 0 && b > a).then(|| (b - a) as f32 / f.Frequency as f32 * 1000.)
    }
}

fn procesador() -> Duration {
    let mut t = [FILETIME::default(); 4];
    let [a, b, nucleo, usuario] = &mut t;
    unsafe {
        let _ = GetProcessTimes(GetCurrentProcess(), a, b, nucleo, usuario);
    }
    let n = |f: &FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    Duration::from_nanos((n(nucleo) + n(usuario)) * 100)
}

fn entero(z: [f32; 4]) -> [Vertice; 4] {
    [(0., 0.), (1., 0.), (1., 1.), (0., 1.)].map(|(x, y): (f32, f32)| {
        let (u, v) = (z[0] + z[2] * x, z[1] + z[3] * y);
        Vertice { sitio: [x * 2. - 1., 1. - y * 2.], uv: [u, v, u, v], color: [1.; 4], mezcla: 0., hondo: 0. }
    })
}

impl Datos {
    unsafe fn poner(&mut self, ctx: &ID3D11DeviceContext, m: &Momento) {
        if self.puesto && self.vivos.is_empty() {
            return;
        }
        self.puesto = true;
        for (que, u) in &self.vivos {
            match que {
                Vivo::Tiempo => self.valores[u.fila * 4] = m.tiempo,
                Vivo::Paso => self.valores[u.fila * 4] = m.paso,
                Vivo::Raton => self.valores[u.fila * 4..u.fila * 4 + 2].copy_from_slice(&m.raton),
                Vivo::RatonAntes => self.valores[u.fila * 4..u.fila * 4 + 2].copy_from_slice(&m.raton_antes),
                Vivo::Mirada => self.valores[u.fila * 4..u.fila * 4 + 2].copy_from_slice(&m.mirada),
                Vivo::Vista | Vivo::Modelo(_) => {
                    let vp = m.vista.map_or(espacio::IGUAL, |v| v.vp);
                    let t = if let Vivo::Modelo(modelo) = que { mult(&vp, modelo) } else { vp };
                    let n = (u.filas * 4).min(16);
                    self.valores[u.fila * 4..u.fila * 4 + n].copy_from_slice(&t[..n]);
                }
                Vivo::Ojo => self.valores[u.fila * 4..u.fila * 4 + 3].copy_from_slice(&m.vista.map_or([0.; 3], |v| v.ojo)),
                Vivo::Sonido(n) => (0..u.filas).for_each(|f| self.valores[(u.fila + f) * 4] = m.sonido[(f * 16 / (*n).max(1)).min(15)]),
            }
        }
        ctx.UpdateSubresource(&self.bufer, 0, None, self.valores.as_ptr().cast(), 0, 0);
    }
}
