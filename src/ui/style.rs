//! Aspecto de la ventana: paleta inspirada en macOS, tipografía del sistema y espaciado.
//!
//! Los colores siguen las paletas de sistema de macOS (grupos con fondo de tarjeta sobre un
//! fondo gris, azul de acento, separadores finos). La fuente es Segoe UI, la de Windows: las
//! fuentes de Apple no se pueden redistribuir, y Segoe se lee igual de limpia.

use std::sync::Arc;
use std::{env, fs};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke,
    TextStyle, Theme, Vec2,
};

use impeque::settings::Theme as AppTheme;

/// Familia para títulos y cifras destacadas.
pub const SEMIBOLD: &str = "semibold";
/// Familia de íconos: Segoe Fluent Icons (Windows 11) o Segoe MDL2 Assets (Windows 10).
pub const ICONS: &str = "icons";

/// Radio de las tarjetas (grupos de opciones).
pub const CARD_RADIUS: u8 = 12;
/// Radio de los botones en forma de píldora.
pub const PILL_RADIUS: u8 = 255;

/// Colores de un tema.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// Fondo de la ventana.
    pub window: Color32,
    /// Fondo de las tarjetas.
    pub card: Color32,
    /// Separadores y bordes finos.
    pub separator: Color32,
    /// Texto principal.
    pub text: Color32,
    /// Texto secundario (descripciones, estados).
    pub secondary: Color32,
    /// Acento (botón principal, interruptores encendidos).
    pub accent: Color32,
    /// Texto sobre el acento.
    pub on_accent: Color32,
    /// Fondo de los controles secundarios.
    pub control: Color32,
    /// Interruptor apagado.
    pub switch_off: Color32,
    /// Advertencias.
    pub warning: Color32,
    /// Éxito (espacio liberado).
    pub success: Color32,
}

/// Paleta oscura (tema por defecto).
pub const DARK: Palette = Palette {
    window: Color32::from_rgb(0x1C, 0x1C, 0x1E),
    card: Color32::from_rgb(0x2C, 0x2C, 0x2E),
    separator: Color32::from_rgb(0x3A, 0x3A, 0x3C),
    text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    secondary: Color32::from_rgb(0x98, 0x98, 0x9F),
    accent: Color32::from_rgb(0x0A, 0x84, 0xFF),
    on_accent: Color32::WHITE,
    control: Color32::from_rgb(0x3A, 0x3A, 0x3C),
    switch_off: Color32::from_rgb(0x48, 0x48, 0x4A),
    warning: Color32::from_rgb(0xFF, 0x9F, 0x0A),
    success: Color32::from_rgb(0x30, 0xD1, 0x58),
};

/// Paleta clara.
pub const LIGHT: Palette = Palette {
    window: Color32::from_rgb(0xF2, 0xF2, 0xF7),
    card: Color32::WHITE,
    separator: Color32::from_rgb(0xE5, 0xE5, 0xEA),
    text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
    secondary: Color32::from_rgb(0x6E, 0x6E, 0x73),
    accent: Color32::from_rgb(0x00, 0x7A, 0xFF),
    on_accent: Color32::WHITE,
    control: Color32::from_rgb(0xE5, 0xE5, 0xEA),
    switch_off: Color32::from_rgb(0xD1, 0xD1, 0xD6),
    warning: Color32::from_rgb(0xC9, 0x34, 0x00),
    success: Color32::from_rgb(0x24, 0x8A, 0x3D),
};

/// Paleta del tema elegido.
pub const fn palette(theme: AppTheme) -> &'static Palette {
    match theme {
        AppTheme::Dark => &DARK,
        AppTheme::Light => &LIGHT,
    }
}

/// Instala fuentes y estilos de ambos temas. Se llama una sola vez al crear la ventana.
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_visuals_of(Theme::Dark, visuals(&DARK, egui::Visuals::dark()));
    ctx.set_visuals_of(Theme::Light, visuals(&LIGHT, egui::Visuals::light()));
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(14.0, 6.0);
        style.spacing.interact_size.y = 28.0;
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(20.0, FontFamily::Name(SEMIBOLD.into())),
        );
    });
}

fn visuals(p: &Palette, mut v: egui::Visuals) -> egui::Visuals {
    v.panel_fill = p.window;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.separator);
    v.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(60),
    };
    v.extreme_bg_color = p.card;
    v.faint_bg_color = p.card;
    v.override_text_color = Some(p.text);
    v.weak_text_color = Some(p.secondary);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warning;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.on_accent);
    let radius = CornerRadius::same(8);
    for (w, fill) in [
        (&mut v.widgets.inactive, p.control),
        (&mut v.widgets.hovered, p.control.gamma_multiply(1.15)),
        (&mut v.widgets.active, p.control.gamma_multiply(1.3)),
        (&mut v.widgets.open, p.control),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::NONE;
        w.corner_radius = radius;
        w.fg_stroke = Stroke::new(1.0, p.text);
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.separator);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v
}

/// Usa Segoe UI (incluida en Windows) si está disponible; si no, quedan las fuentes de egui.
/// Las de egui siguen como respaldo para los símbolos que Segoe no trae.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let defaults = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let regular = load_system_font("segoeui.ttf");
    let semibold = load_system_font("seguisb.ttf");
    let icons = load_system_font("SegoeIcons.ttf").or_else(|| load_system_font("segmdl2.ttf"));
    let mut proportional = Vec::new();
    if let Some(data) = regular {
        fonts.font_data.insert("segoe".into(), Arc::new(data));
        proportional.push("segoe".to_owned());
    }
    let mut strong = Vec::new();
    if let Some(data) = semibold {
        fonts.font_data.insert(SEMIBOLD.into(), Arc::new(data));
        strong.push(SEMIBOLD.to_owned());
    }
    strong.extend(proportional.iter().cloned());
    proportional.extend(defaults.iter().cloned());
    let mut icon_family = Vec::new();
    if let Some(data) = icons {
        fonts.font_data.insert(ICONS.into(), Arc::new(data));
        icon_family.push(ICONS.to_owned());
    }
    // La familia tiene que existir aunque falte la fuente: egui no admite familias vacías.
    icon_family.extend(defaults.iter().cloned());
    strong.extend(defaults);
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts
        .families
        .insert(FontFamily::Name(SEMIBOLD.into()), strong);
    fonts
        .families
        .insert(FontFamily::Name(ICONS.into()), icon_family);
    ctx.set_fonts(fonts);
}

fn load_system_font(file: &str) -> Option<FontData> {
    let windir = env::var_os("WINDIR").filter(|v| !v.is_empty())?;
    let path = std::path::PathBuf::from(windir).join("Fonts").join(file);
    match fs::read(&path) {
        Ok(bytes) => Some(FontData::from_owned(bytes)),
        Err(e) => {
            log::info!("fuente {} no disponible: {e}", path.display());
            None
        }
    }
}
