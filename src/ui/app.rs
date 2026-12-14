//! Estado y dibujo de la ventana principal. Aquí no hay lógica de limpieza: solo se presenta
//! lo que devuelve el núcleo y se le delegan las acciones.

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use eframe::egui::{
    self, Align, Color32, FontFamily, Layout, Margin, RichText, Sense, ViewportCommand,
};
use impeque::category::{Category, CategoryId};
use impeque::format::format_bytes;
use impeque::i18n::{Lang, Texts};
use impeque::settings::{MIN_AGE_CHOICES, Settings, Theme};
use impeque::walker::CleanReport;
use impeque::{platform, registry};

use super::style::{self, Palette};
use super::widgets::{self, WindowAction};
use super::worker::{self, FailureKind, Job, Outcome, WorkerEvent};

const TITLE_BAR_HEIGHT: f32 = 44.0;
const TITLE_BAR_PADDING: f32 = 14.0;
const TITLE_GAP: f32 = 18.0;
const CONTENT_MARGIN: i8 = 20;
const SMALL_GAP: f32 = 6.0;
const LARGE_GAP: f32 = 16.0;
const HERO_FIGURE_SIZE: f32 = 34.0;
const HERO_TITLE_SIZE: f32 = 22.0;
const HERO_BUTTONS_HEIGHT: f32 = 34.0;
const ROW_TEXT_INDENT: f32 = 42.0;
const CONFIRM_WIDTH: f32 = 360.0;

/// Estado de una fila (categoría) de la lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowStatus {
    Idle,
    Busy,
    Done(Outcome),
    Failed(FailureKind),
}

struct Row {
    category: Arc<dyn Category>,
    selected: bool,
    status: RowStatus,
}

/// Aviso puntual que se muestra en la barra inferior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notice {
    RelaunchFailed,
}

/// La aplicación.
pub struct CleanerApp {
    settings: Settings,
    rows: Vec<Row>,
    elevated: bool,
    worker: Option<(Job, Receiver<WorkerEvent>)>,
    confirm_open: bool,
    notice: Option<Notice>,
}

impl CleanerApp {
    /// Crea la aplicación restaurando las preferencias guardadas; la primera vez, toma el
    /// idioma de Windows.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_else(|| {
                Settings::first_run(Lang::from_windows_langid(platform::ui_language_id()))
            });
        let fs: Arc<dyn impeque::fs::FileSystem> = Arc::new(platform::WindowsFileSystem);
        let categories = registry::build(
            &platform::known_paths(),
            &fs,
            Arc::new(platform::WindowsRecycleBin),
        );
        let elevated = platform::is_elevated();
        let rows = categories
            .into_iter()
            .map(|category| {
                let info = category.info();
                Row {
                    selected: info.enabled_by_default && (!info.requires_admin || elevated),
                    category,
                    status: RowStatus::Idle,
                }
            })
            .collect();
        style::install(&cc.egui_ctx);
        apply_look(&cc.egui_ctx, settings);
        Self {
            settings,
            rows,
            elevated,
            worker: None,
            confirm_open: false,
            notice: None,
        }
    }

    fn texts(&self) -> &'static Texts {
        self.settings.lang.texts()
    }

    fn is_busy(&self) -> bool {
        self.worker.is_some()
    }

    fn is_available(&self, row: &Row) -> bool {
        !row.category.info().requires_admin || self.elevated
    }

    fn selected_indices(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.selected && self.is_available(row))
            .map(|(index, _)| index)
            .collect()
    }

    /// Filas seleccionadas cuyo último análisis terminó bien: son las únicas que se limpian.
    /// Una categoría que falló (carpeta inexistente, sin permisos) no bloquea a las demás.
    fn cleanable_indices(&self) -> Vec<usize> {
        self.selected_indices()
            .into_iter()
            .filter(|&i| matches!(self.rows[i].status, RowStatus::Done(Outcome::Scanned(_))))
            .collect()
    }

    /// Bytes encontrados en el último análisis de las filas que se van a limpiar.
    fn selected_found_bytes(&self) -> Option<u64> {
        let indices = self.cleanable_indices();
        let total = indices
            .iter()
            .map(|&i| match self.rows[i].status {
                RowStatus::Done(Outcome::Scanned(s)) => s.bytes,
                _ => 0,
            })
            .sum();
        (!indices.is_empty()).then_some(total)
    }

    fn start(&mut self, job: Job, ctx: &egui::Context) {
        let indices = match job {
            Job::Scan => self.selected_indices(),
            Job::Clean => self.cleanable_indices(),
        };
        let targets: Vec<(usize, Arc<dyn Category>)> = indices
            .into_iter()
            .map(|i| (i, Arc::clone(&self.rows[i].category)))
            .collect();
        if targets.is_empty() {
            return;
        }
        self.notice = None;
        let rx = worker::spawn(job, targets, self.settings.clean_options(), ctx.clone());
        self.worker = Some((job, rx));
    }

    fn poll_worker(&mut self) {
        let Some((_, rx)) = &self.worker else { return };
        let events: Vec<WorkerEvent> = rx.try_iter().collect();
        for event in events {
            match event {
                WorkerEvent::Started(i) => self.rows[i].status = RowStatus::Busy,
                WorkerEvent::Finished(i, Ok(outcome)) => {
                    self.rows[i].status = RowStatus::Done(outcome);
                }
                WorkerEvent::Finished(i, Err(kind)) => {
                    self.rows[i].status = RowStatus::Failed(kind);
                }
                WorkerEvent::Done => self.worker = None,
            }
        }
    }

    fn relaunch_as_admin(&mut self, ctx: &egui::Context) {
        match platform::relaunch_as_admin() {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => {
                log::warn!("no se pudo relanzar como administrador: {e}");
                self.notice = Some(Notice::RelaunchFailed);
            }
        }
    }

    /// Total liberado en la última limpieza, si la hubo (o si hay una en curso).
    fn freed_bytes(&self) -> Option<u64> {
        let freed: u64 = self
            .rows
            .iter()
            .filter_map(|row| match row.status {
                RowStatus::Done(Outcome::Cleaned(r)) => Some(r.freed_bytes),
                _ => None,
            })
            .sum();
        (freed > 0 || matches!(&self.worker, Some((Job::Clean, _)))).then_some(freed)
    }

    fn palette(&self) -> &'static Palette {
        style::palette(self.settings.theme)
    }

    // ---- Barra de título -------------------------------------------------------------------

    fn title_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.texts();
        let p = self.palette();
        let bar = ui.max_rect();
        // El fondo se registra primero para que los controles de encima tengan prioridad.
        let background = ui.interact(bar, ui.scope_id().with("drag"), Sense::click_and_drag());
        if background.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if background.double_clicked() {
            toggle_maximized(ui.ctx());
        }
        ui.horizontal_centered(|ui| {
            ui.add_space(TITLE_BAR_PADDING);
            let labels = [t.window_close, t.window_minimize, t.window_maximize];
            match widgets::traffic_lights(ui, labels) {
                Some(WindowAction::Close) => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                Some(WindowAction::Minimize) => {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                Some(WindowAction::Maximize) => toggle_maximized(ui.ctx()),
                None => {}
            }
            ui.add_space(TITLE_GAP);
            ui.label(
                RichText::new(t.app_title)
                    .family(FontFamily::Name(style::SEMIBOLD.into()))
                    .size(13.5)
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(TITLE_BAR_PADDING);
                self.look_controls(ui, t, p);
            });
        });
    }

    fn look_controls(&mut self, ui: &mut egui::Ui, t: &Texts, p: &Palette) {
        let before = self.settings;
        // De derecha a izquierda: primero el idioma, después el tema.
        let langs: Vec<(Lang, &str)> = Lang::ALL.iter().map(|l| (*l, l.code())).collect();
        widgets::segmented(ui, &mut self.settings.lang, &langs, p);
        ui.add_space(SMALL_GAP);
        let themes = [(Theme::Light, t.theme_light), (Theme::Dark, t.theme_dark)];
        widgets::segmented(ui, &mut self.settings.theme, &themes, p);
        if before != self.settings {
            apply_look(ui.ctx(), self.settings);
        }
    }

    // ---- Tarjeta principal -----------------------------------------------------------------

    fn hero(&mut self, ui: &mut egui::Ui) {
        let t = self.texts();
        let p = self.palette();
        widgets::card(p)
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.hero_text(ui, t, p);
                ui.add_space(SMALL_GAP);
                let row = egui::vec2(ui.available_width(), HERO_BUTTONS_HEIGHT);
                ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                    self.hero_buttons(ui, t, p);
                });
            });
    }

    fn hero_text(&self, ui: &mut egui::Ui, t: &Texts, p: &Palette) {
        let lang = self.settings.lang;
        let semibold = |text: String, size: f32, color: Color32| {
            RichText::new(text)
                .family(FontFamily::Name(style::SEMIBOLD.into()))
                .size(size)
                .color(color)
        };
        // Con un resultado se destaca la cifra; antes de analizar, una invitación a hacerlo.
        let figure = self
            .freed_bytes()
            .map(|b| (t.space_freed, b, p.success))
            .or_else(|| self.selected_found_bytes().map(|b| (t.can_free, b, p.text)));
        if let Some((caption, bytes, color)) = figure {
            ui.label(RichText::new(caption).color(p.secondary));
            ui.label(semibold(format_bytes(bytes, lang), HERO_FIGURE_SIZE, color));
        } else {
            ui.label(semibold(t.hero_ready.to_owned(), HERO_TITLE_SIZE, p.text));
            ui.label(RichText::new(t.hero_ready_hint).color(p.secondary));
        }
        let busy_text = match &self.worker {
            Some((Job::Scan, _)) => t.analyzing,
            Some((Job::Clean, _)) => t.cleaning,
            None => return,
        };
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new(busy_text).color(p.secondary));
        });
    }

    fn hero_buttons(&mut self, ui: &mut egui::Ui, t: &Texts, p: &Palette) {
        let can_clean = !self.is_busy() && self.selected_found_bytes().is_some_and(|b| b > 0);
        if widgets::primary_button(ui, t.clean, can_clean, p).clicked() {
            self.confirm_open = true;
        }
        let can_scan = !self.is_busy() && !self.selected_indices().is_empty();
        let scan = widgets::secondary_button(ui, t.analyze, can_scan, p)
            .on_disabled_hover_text(t.nothing_selected);
        if scan.clicked() {
            self.start(Job::Scan, ui.ctx());
        }
    }

    // ---- Lista de categorías ---------------------------------------------------------------

    fn category_list(&mut self, ui: &mut egui::Ui) {
        let t = self.texts();
        let p = self.palette();
        section_heading(ui, t.categories_heading, p);
        let busy = self.is_busy();
        let elevated = self.elevated;
        let lang = self.settings.lang;
        let count = self.rows.len();
        widgets::card(p)
            .inner_margin(Margin::symmetric(14, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (i, row) in self.rows.iter_mut().enumerate() {
                    category_row(ui, row, t, p, lang, !busy, elevated);
                    if i + 1 < count {
                        widgets::inset_separator(ui, ROW_TEXT_INDENT, p);
                    }
                }
            });
    }

    fn options_card(&mut self, ui: &mut egui::Ui) {
        let t = self.texts();
        let p = self.palette();
        let enabled = !self.is_busy();
        widgets::card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let label = ui.label(t.min_age_label).on_hover_text(t.min_age_hint);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        egui::ComboBox::from_id_salt("min_age")
                            .selected_text((t.hours)(u64::from(self.settings.min_age_hours)))
                            .show_ui(ui, |ui| {
                                for hours in MIN_AGE_CHOICES {
                                    ui.selectable_value(
                                        &mut self.settings.min_age_hours,
                                        hours,
                                        (t.hours)(u64::from(hours)),
                                    );
                                }
                            })
                            .response
                            .labelled_by(label.id);
                    });
                });
            });
        });
    }

    // ---- Pie -------------------------------------------------------------------------------

    fn footer(&mut self, ui: &mut egui::Ui) {
        let t = self.texts();
        let p = self.palette();
        ui.add_space(SMALL_GAP);
        if let Some(Notice::RelaunchFailed) = self.notice {
            ui.colored_label(p.warning, RichText::new(t.relaunch_failed).small());
        }
        ui.horizontal(|ui| {
            if self.elevated {
                ui.label(RichText::new(t.running_as_admin).small().color(p.secondary));
                return;
            }
            ui.label(RichText::new(t.admin_hint).small().color(p.secondary));
            let link = egui::Button::new(RichText::new(t.relaunch_admin).small().color(p.accent))
                .frame(false);
            if ui.add_enabled(!self.is_busy(), link).clicked() {
                self.relaunch_as_admin(ui.ctx());
            }
        });
        ui.add_space(SMALL_GAP);
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_open {
            return;
        }
        let t = self.texts();
        let p = self.palette();
        let total = format_bytes(self.selected_found_bytes().unwrap_or(0), self.settings.lang);
        let mut decision = None;
        let frame = widgets::card(p)
            .inner_margin(Margin::same(22))
            .shadow(ctx.global_style().visuals.window_shadow);
        let response = egui::Modal::new(egui::Id::unique("confirm_clean"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_max_width(CONFIRM_WIDTH);
                ui.label(
                    RichText::new(t.confirm_title)
                        .family(FontFamily::Name(style::SEMIBOLD.into()))
                        .size(16.0),
                );
                ui.add_space(SMALL_GAP);
                ui.label(RichText::new((t.confirm_body)(&total)).color(p.secondary));
                ui.add_space(LARGE_GAP);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::primary_button(ui, t.confirm_yes, true, p).clicked() {
                        decision = Some(true);
                    }
                    if widgets::secondary_button(ui, t.confirm_no, true, p).clicked() {
                        decision = Some(false);
                    }
                });
            });
        if response.should_close() && decision.is_none() {
            decision = Some(false);
        }
        if let Some(accepted) = decision {
            self.confirm_open = false;
            if accepted {
                self.start(Job::Clean, ctx);
            }
        }
    }
}

impl eframe::App for CleanerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_worker();
        let p = self.palette();
        let plain = egui::Frame::new().fill(p.window);
        egui::Panel::top("titlebar")
            .frame(plain)
            .exact_size(TITLE_BAR_HEIGHT)
            .show(ui, |ui| self.title_bar(ui));
        egui::Panel::bottom("footer")
            .frame(plain.inner_margin(Margin::symmetric(CONTENT_MARGIN, 4)))
            .show(ui, |ui| self.footer(ui));
        egui::CentralPanel::default()
            .frame(plain.inner_margin(Margin::symmetric(CONTENT_MARGIN, 8)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.hero(ui);
                    ui.add_space(LARGE_GAP);
                    self.category_list(ui);
                    ui.add_space(LARGE_GAP);
                    self.options_card(ui);
                });
            });
        let ctx = ui.ctx().clone();
        self.confirm_dialog(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.settings);
    }
}

fn apply_look(ctx: &egui::Context, settings: Settings) {
    ctx.set_theme(match settings.theme {
        Theme::Dark => egui::ThemePreference::Dark,
        Theme::Light => egui::ThemePreference::Light,
    });
    ctx.send_viewport_cmd(ViewportCommand::Title(
        settings.lang.texts().app_title.to_owned(),
    ));
}

fn toggle_maximized(ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
}

fn section_heading(ui: &mut egui::Ui, text: &str, p: &Palette) {
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(text.to_uppercase())
                .size(11.5)
                .color(p.secondary),
        );
    });
}

/// Una fila: ícono, nombre y estado debajo, e interruptor a la derecha.
fn category_row(
    ui: &mut egui::Ui,
    row: &mut Row,
    t: &Texts,
    p: &Palette,
    lang: Lang,
    idle: bool,
    elevated: bool,
) {
    let info = row.category.info();
    let available = !info.requires_admin || elevated;
    let text = t.category(info.id);
    let (glyph, color) = category_look(info.id);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        widgets::category_icon(ui, glyph, color, available);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let name_color = if available { p.text } else { p.secondary };
            ui.label(RichText::new(text.name).color(name_color))
                .on_hover_text(text.description);
            if available {
                status_label(ui, t, p, lang, row.status);
            } else {
                ui.label(
                    RichText::new(t.needs_admin_badge)
                        .small()
                        .color(p.secondary),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            widgets::switch(ui, &mut row.selected, idle && available, text.name, p)
                .on_hover_text(text.description);
        });
    });
    ui.add_space(6.0);
}

const fn category_look(id: CategoryId) -> (&'static str, Color32) {
    match id {
        CategoryId::UserTemp => ("\u{E8B7}", Color32::from_rgb(0x0A, 0x84, 0xFF)),
        CategoryId::WindowsTemp => ("\u{E770}", Color32::from_rgb(0x5E, 0x5C, 0xE6)),
        CategoryId::RecycleBin => ("\u{E74D}", Color32::from_rgb(0x8E, 0x8E, 0x93)),
        CategoryId::Thumbnails => ("\u{E91B}", Color32::from_rgb(0xFF, 0x9F, 0x0A)),
        CategoryId::Prefetch => ("\u{E945}", Color32::from_rgb(0x30, 0xB0, 0xC7)),
    }
}

fn status_label(ui: &mut egui::Ui, t: &Texts, p: &Palette, lang: Lang, status: RowStatus) {
    let small = |text: String, color: Color32| RichText::new(text).small().color(color);
    match status {
        RowStatus::Idle => {
            ui.label(small(t.not_analyzed.to_owned(), p.secondary));
        }
        RowStatus::Busy => {
            ui.add(egui::Spinner::new().size(12.0));
        }
        RowStatus::Done(Outcome::Scanned(s)) => {
            ui.label(small(
                (t.found)(s.files, &format_bytes(s.bytes, lang)),
                p.secondary,
            ));
        }
        RowStatus::Done(Outcome::Cleaned(report)) => {
            let text = (t.freed)(
                report.removed_files,
                &format_bytes(report.freed_bytes, lang),
            );
            ui.label(small(text, p.success))
                .on_hover_text(report_details(t, report));
        }
        RowStatus::Failed(kind) => {
            ui.label(small(failure_text(t, kind).to_owned(), p.warning));
        }
    }
}

fn report_details(t: &Texts, report: CleanReport) -> String {
    [
        (t.skipped_in_use)(report.skipped_in_use),
        (t.skipped_links)(report.skipped_links),
        (t.errors)(report.errors),
    ]
    .join("\n")
}

const fn failure_text(t: &Texts, kind: FailureKind) -> &'static str {
    match kind {
        FailureKind::RootUnavailable => t.error_root_unavailable,
        FailureKind::UnsafeRoot => t.error_unsafe_root,
        FailureKind::RecycleBin => t.error_recycle_bin,
    }
}
