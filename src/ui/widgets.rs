//! Controles con aspecto de macOS: semáforos de ventana, interruptores, control segmentado,
//! botón píldora y tarjetas. Cada uno publica su rol y nombre para lectores de pantalla.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Margin, Rect, Response, RichText,
    Role, Sense, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::style::{CARD_RADIUS, PILL_RADIUS, Palette};

const LIGHT_DIAMETER: f32 = 12.0;
const LIGHT_GAP: f32 = 8.0;
const LIGHT_RED: Color32 = Color32::from_rgb(0xFF, 0x5F, 0x57);
const LIGHT_YELLOW: Color32 = Color32::from_rgb(0xFE, 0xBC, 0x2E);
const LIGHT_GREEN: Color32 = Color32::from_rgb(0x28, 0xC8, 0x40);
const LIGHT_GLYPH: Color32 = Color32::from_rgb(0x4D, 0x00, 0x00);
const SWITCH_SIZE: Vec2 = vec2(40.0, 24.0);
const ICON_SIZE: f32 = 30.0;

/// Botón de la barra de título que se pulsó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Close,
    Minimize,
    Maximize,
}

/// Los tres círculos de cerrar, minimizar y maximizar. Los símbolos aparecen al pasar el mouse
/// por encima del grupo, como en macOS.
pub fn traffic_lights(ui: &mut Ui, labels: [&str; 3]) -> Option<WindowAction> {
    let width = LIGHT_DIAMETER * 3.0 + LIGHT_GAP * 2.0;
    let (group, _) = ui.allocate_exact_size(vec2(width, LIGHT_DIAMETER), Sense::hover());
    let group_hovered = ui.rect_contains_pointer(group.expand(4.0));
    let lights = [
        (WindowAction::Close, LIGHT_RED, "×"),
        (WindowAction::Minimize, LIGHT_YELLOW, "−"),
        (WindowAction::Maximize, LIGHT_GREEN, "+"),
    ];
    let mut clicked = None;
    for (i, ((action, color, glyph), label)) in lights.into_iter().zip(labels).enumerate() {
        #[allow(clippy::cast_precision_loss)] // i < 3
        let x = group.left() + (LIGHT_DIAMETER + LIGHT_GAP) * i as f32;
        let rect = Rect::from_min_size(pos2(x, group.top()), Vec2::splat(LIGHT_DIAMETER));
        let response = ui
            .interact(rect, ui.scope_id().with(("light", i)), Sense::click())
            .on_hover_text(label);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        let painter = ui.painter();
        painter.circle_filled(rect.center(), LIGHT_DIAMETER / 2.0, color);
        painter.circle_stroke(
            rect.center(),
            LIGHT_DIAMETER / 2.0 - 0.25,
            Stroke::new(0.5, Color32::from_black_alpha(40)),
        );
        if group_hovered {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                glyph,
                FontId::proportional(11.0),
                LIGHT_GLYPH,
            );
        }
        if response.clicked() {
            clicked = Some(action);
        }
    }
    clicked
}

/// Interruptor tipo iOS. Devuelve la respuesta, con `changed()` cuando se alterna.
pub fn switch(ui: &mut Ui, on: &mut bool, enabled: bool, label: &str, p: &Palette) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(SWITCH_SIZE, Sense::click());
    let response_enabled = enabled && ui.is_enabled();
    if response_enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let state = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, response_enabled, state, label));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(response.id, *on);
        let track = lerp_color(p.switch_off, p.accent, t);
        let alpha = if response_enabled { 1.0 } else { 0.4 };
        let radius = rect.height() / 2.0;
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            CornerRadius::same(PILL_RADIUS),
            track.gamma_multiply(alpha),
        );
        let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        let center = pos2(knob_x, rect.center().y);
        painter.circle_filled(
            center + vec2(0.0, 1.0),
            radius - 2.0,
            Color32::from_black_alpha(40),
        );
        painter.circle_filled(center, radius - 2.0, Color32::WHITE.gamma_multiply(alpha));
    }
    response
}

/// Control segmentado (como el de macOS). Devuelve `true` si cambió la selección.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, &str)],
    p: &Palette,
) -> bool {
    let font = FontId::proportional(13.0);
    let pad = vec2(12.0, 4.0);
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, text)| {
            ui.painter()
                .layout_no_wrap((*text).to_owned(), font.clone(), p.text)
                .size()
                .x
                + pad.x * 2.0
        })
        .collect();
    let height = 26.0;
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let (outer, _) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
    ui.painter()
        .rect_filled(outer, CornerRadius::same(7), p.control);
    let mut changed = false;
    let mut x = outer.left() + 2.0;
    for ((option, text), width) in options.iter().zip(widths) {
        let rect = Rect::from_min_size(pos2(x, outer.top() + 2.0), vec2(width, height - 4.0));
        x += width;
        let response = ui.interact(rect, ui.scope_id().with(("segment", *text)), Sense::click());
        let selected = *value == *option;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, *text));
        if response.clicked() && !selected {
            *value = *option;
            changed = true;
        }
        let painter = ui.painter();
        if selected {
            painter.rect_filled(
                rect.translate(vec2(0.0, 0.5)),
                CornerRadius::same(5),
                Color32::from_black_alpha(30),
            );
            painter.rect_filled(rect, CornerRadius::same(5), selected_segment(p));
        } else if response.hovered() {
            painter.rect_filled(rect, CornerRadius::same(5), p.separator);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            *text,
            font.clone(),
            if selected { p.text } else { p.secondary },
        );
    }
    changed
}

fn selected_segment(p: &Palette) -> Color32 {
    // En el tema claro el segmento elegido es blanco; en el oscuro, un gris más claro.
    if p.card == Color32::WHITE {
        Color32::WHITE
    } else {
        Color32::from_rgb(0x63, 0x63, 0x66)
    }
}

/// Botón principal relleno con el color de acento.
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool, p: &Palette) -> Response {
    let button = egui::Button::new(
        RichText::new(text)
            .color(p.on_accent)
            .family(FontFamily::Name(super::style::SEMIBOLD.into()))
            .size(14.0),
    )
    .fill(p.accent)
    .corner_radius(CornerRadius::same(PILL_RADIUS))
    .min_size(vec2(112.0, 34.0));
    ui.add_enabled(enabled, button)
}

/// Botón secundario, gris.
pub fn secondary_button(ui: &mut Ui, text: &str, enabled: bool, p: &Palette) -> Response {
    let button = egui::Button::new(RichText::new(text).color(p.text).size(14.0))
        .fill(p.control)
        .corner_radius(CornerRadius::same(PILL_RADIUS))
        .min_size(vec2(112.0, 34.0));
    ui.add_enabled(enabled, button)
}

/// Tarjeta con fondo, esquinas redondeadas y borde fino.
pub fn card(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.card)
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .stroke(Stroke::new(1.0, p.separator))
        .inner_margin(Margin::symmetric(16, 12))
}

/// Ícono de categoría: un símbolo blanco sobre un cuadrado redondeado de color.
pub fn category_icon(ui: &mut Ui, glyph: &str, color: Color32, enabled: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(ICON_SIZE), Sense::hover());
    let alpha = if enabled { 1.0 } else { 0.45 };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), color.gamma_multiply(alpha));
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(15.0, FontFamily::Name(super::style::ICONS.into())),
        Color32::WHITE.gamma_multiply(alpha),
    );
}

/// Línea separadora fina, con sangría a la izquierda como en las listas de macOS.
pub fn inset_separator(ui: &mut Ui, indent: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(rect.left() + indent, rect.center().y),
            pos2(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0, p.separator),
    );
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| {
        let v = f32::from(x) + (f32::from(y) - f32::from(x)) * t;
        // `t` está en [0, 1], así que `v` queda entre `x` e `y`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let out = v.round().clamp(0.0, 255.0) as u8;
        out
    };
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}
