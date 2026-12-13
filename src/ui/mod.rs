//! Interfaz grÃ¡fica con eframe/egui.

mod app;
mod style;
mod widgets;
mod worker;

use eframe::egui;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};

pub use app::CleanerApp;

/// Identificador de la aplicaciÃ³n; tambiÃ©n nombra la carpeta de preferencias en `%APPDATA%`.
pub use impeque::app_data::APP_ID;

const ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");
const WINDOW_SIZE: [f32; 2] = [640.0, 660.0];
const MIN_WINDOW_SIZE: [f32; 2] = [560.0, 520.0];

/// Abre la ventana principal y bloquea hasta que se cierra.
///
/// # Errors
/// Si no se pudo crear la ventana ni ningÃºn adaptador grÃ¡fico.
pub fn run() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(impeque::i18n::Lang::default().texts().app_title)
        .with_inner_size(WINDOW_SIZE)
        .with_min_inner_size(MIN_WINDOW_SIZE)
        // Sin marco de Windows: la barra de tÃ­tulo (con los semÃ¡foros) la dibuja la app.
        .with_decorations(false);
    match eframe::icon_data::from_png_bytes(ICON_PNG) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        Err(e) => log::warn!("Ã­cono invÃ¡lido: {e}"),
    }
    let options = eframe::NativeOptions {
        viewport,
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        APP_ID,
        options,
        Box::new(|cc| Ok(Box::new(CleanerApp::new(cc)))),
    )
}

/// wgpu con DirectX 12 (incluido en Windows) como opciÃ³n principal; si no hay GPU usable, wgpu
/// recurre a WARP, el rasterizador por software de Windows. Se pide bajo consumo para no
/// despertar una GPU dedicada solo para dibujar una ventana sencilla.
fn wgpu_options() -> WgpuConfiguration {
    let setup = WgpuSetupCreateNew {
        power_preference: eframe::wgpu::PowerPreference::LowPower,
        ..WgpuSetupCreateNew::without_display_handle()
    };
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}
