//! Interfaz gráfica con eframe/egui.

mod app;
mod style;
mod widgets;
mod worker;

use eframe::egui;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use eframe::{Renderer, wgpu};
use impeque::renderer::{self, Backend};
use std::sync::Arc;

pub use app::CleanerApp;

/// Identificador de la aplicación; también nombra la carpeta de preferencias en `%APPDATA%`.
pub use impeque::app_data::APP_ID;

const ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");
const WINDOW_SIZE: [f32; 2] = [640.0, 660.0];
const MIN_WINDOW_SIZE: [f32; 2] = [560.0, 520.0];
/// Lado máximo de textura que pide egui: cubre una ventana maximizada en pantallas 4K/8K.
const MAX_TEXTURE_SIZE: u32 = 8192;
/// Descriptores para texturas y buffers. DX12 reserva un heap de este tamaño al crear el
/// dispositivo; el valor de serie (1.000.000) es para juegos, y egui usa unos pocos.
const MAX_BINDINGS: u32 = 4096;
/// Bloques de memoria de GPU: desde el mínimo que admite el asignador (4 MiB) hasta 16 MiB.
const MEMORY_BLOCK_SIZE: std::ops::Range<u64> = 4 << 20..16 << 20;

/// Abre la ventana principal y bloquea hasta que se cierra.
///
/// Dibuja con OpenGL si la sonda encuentra un driver que sirva (es lo más liviano) y si no con
/// DirectX 12. La sonda va primero porque eframe, ante algunas fallas de OpenGL, termina el
/// proceso en vez de devolver un error. Si aun así OpenGL devuelve un error al arrancar, se
/// reintenta con DirectX 12: eframe reutiliza el bucle de eventos, así que se puede.
///
/// # Errors
/// Si no se pudo crear la ventana con ninguno de los dos motores.
pub fn run() -> eframe::Result {
    let probe = impeque::platform::probe_opengl();
    let backend = renderer::choose(probe.as_ref());
    match &probe {
        Some(info) => log::info!("OpenGL {} ({}): {backend:?}", info.version, info.renderer),
        None => log::info!("OpenGL no responde: {backend:?}"),
    }
    match backend {
        Backend::Direct3D12 => run_with(Renderer::Wgpu),
        Backend::OpenGl => match run_with(Renderer::Glow) {
            Err(e) if is_opengl_init_error(&e) => {
                log::warn!("OpenGL falló al arrancar ({e}); se usa DirectX 12");
                run_with(Renderer::Wgpu)
            }
            other => other,
        },
    }
}

fn run_with(renderer: Renderer) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: viewport(),
        renderer,
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        APP_ID,
        options,
        Box::new(|cc| Ok(Box::new(CleanerApp::new(cc)))),
    )
}

/// Errores de arranque de OpenGL que eframe sí devuelve (los demás no justifican reintentar).
fn is_opengl_init_error(e: &eframe::Error) -> bool {
    matches!(
        e,
        eframe::Error::Glutin(_) | eframe::Error::NoGlutinConfigs(..) | eframe::Error::OpenGL(_)
    )
}

fn viewport() -> egui::ViewportBuilder {
    let viewport = egui::ViewportBuilder::default()
        .with_title(impeque::i18n::Lang::default().texts().app_title)
        .with_inner_size(WINDOW_SIZE)
        .with_min_inner_size(MIN_WINDOW_SIZE)
        // Sin marco de Windows: la barra de título (con los semáforos) la dibuja la app.
        .with_decorations(false);
    match eframe::icon_data::from_png_bytes(ICON_PNG) {
        Ok(icon) => viewport.with_icon(icon),
        Err(e) => {
            log::warn!("ícono inválido: {e}");
            viewport
        }
    }
}

/// Respaldo: wgpu con DirectX 12 (incluido en Windows); si no hay GPU usable, wgpu recurre a WARP, el
/// rasterizador por software de Windows. Se pide bajo consumo para no despertar una GPU
/// dedicada solo para dibujar una ventana sencilla, y se compila solo el backend DX12: con los
/// de serie, wgpu carga también los drivers de Vulkan y OpenGL al arrancar.
fn wgpu_options() -> WgpuConfiguration {
    let mut setup = WgpuSetupCreateNew {
        power_preference: wgpu::PowerPreference::LowPower,
        ..WgpuSetupCreateNew::without_display_handle()
    };
    setup.instance_descriptor.backends = wgpu::Backends::DX12;
    // La ventana dibuja poco: se prioriza memoria sobre rendimiento al reservar bloques.
    setup.device_descriptor = Arc::new(|_adapter| wgpu::DeviceDescriptor {
        label: Some("impeque"),
        required_limits: wgpu::Limits {
            max_texture_dimension_2d: MAX_TEXTURE_SIZE,
            max_non_sampler_bindings: MAX_BINDINGS,
            ..wgpu::Limits::downlevel_defaults()
        },
        memory_hints: wgpu::MemoryHints::Manual {
            suballocated_device_memory_block_size: MEMORY_BLOCK_SIZE,
        },
        ..Default::default()
    });
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}
