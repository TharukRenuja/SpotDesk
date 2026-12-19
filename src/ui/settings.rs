//! The Settings page.

use egui::{Align, CornerRadius, Frame, Layout, Vec2, vec2};

use crate::app::App;
use crate::i18n::{gettext, ngettext, pgettext};
use crate::model::Action;
use crate::settings::{LanguageChoice, ThemeChoice};
use crate::theme::{self, Icon, Palette};
use crate::winamp::SkinKind;

use super::widgets;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    General,
    Accounts,
    Appearance,
    MiniPlayer,
    Playback,
    About,
}

impl Category {
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Accounts,
        Self::Appearance,
        Self::MiniPlayer,
        Self::Playback,
        Self::About,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Accounts => "Accounts",
            Self::Appearance => "Appearance",
            Self::MiniPlayer => "Mini Player",
            Self::Playback => "Playback & Storage",
            Self::About => "Updates & About",
        }
    }
    fn includes(self, selected: Self, search: &str) -> bool {
        !search.is_empty() || self == selected
    }
}

fn appearance_category(index: usize) -> Category {
    match index {
        1 | 3 | 4 | 6 | 7 | 16 => Category::General,
        _ => Category::Appearance,
    }
}

fn selected_category(ctx: &egui::Context) -> Category {
    ctx.data(|data| data.get_temp(egui::Id::new("settings-category")))
        .unwrap_or_default()
}

pub fn select_category(ctx: &egui::Context, category: Category) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("settings-category"), category));
    clear_search(ctx);
}

const PLAYBACK_DIRTY_ID: &str = "playback-settings-dirty";
pub(crate) const PERSONAL_APP_FOCUS_ID: &str = "focus-personal-app-setup";
const SETTINGS_FILTER_ID: &str = "settings-filter";

use super::skin_cards::{self, Card};
use crate::skin_previews::BUILT_IN;

/// Whether a settings row matches the filter query (case-insensitive).
/// An empty query matches everything, so the page reads exactly as
/// before when the search field is empty.
pub(crate) fn row_matches(needle: &str, title: &str, description: &str) -> bool {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    title.to_lowercase().contains(&needle) || description.to_lowercase().contains(&needle)
}

/// Text shared by section selection and the rendered row. Conditional rows
/// participate only on the platforms and account states where they exist.
pub(super) struct RowText<'a> {
    title: std::borrow::Cow<'a, str>,
    description: std::borrow::Cow<'a, str>,
    available: bool,
    path: Option<String>,
    keywords: &'static str,
}

impl<'a> RowText<'a> {
    pub(super) fn new(
        title: impl Into<std::borrow::Cow<'a, str>>,
        description: impl Into<std::borrow::Cow<'a, str>>,
    ) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            available: true,
            path: None,
            keywords: "",
        }
    }

    pub(super) fn when(mut self, available: bool) -> Self {
        self.available = available;
        self
    }

    fn with_keywords(mut self, keywords: &'static str) -> Self {
        self.keywords = keywords;
        self
    }

    fn with_path(mut self, path: String) -> Self {
        self.description = self.description.replace(&path, &short_path(&path)).into();
        self.path = Some(path);
        self
    }

    fn matches(&self, needle: &str, section: &str) -> bool {
        self.available
            && (needle.is_empty()
                || section.to_lowercase().contains(needle)
                || row_matches(needle, &self.title, &self.description)
                || self.keywords.contains(needle)
                || self
                    .path
                    .as_ref()
                    .is_some_and(|path| path.to_lowercase().contains(needle)))
    }
}

fn short_path(path: &str) -> String {
    if path.chars().count() <= 40 {
        path.to_owned()
    } else {
        format!("{}...", path.chars().take(37).collect::<String>())
    }
}

fn section_matches(needle: &str, title: &str, rows: &[RowText<'_>]) -> bool {
    let needle = needle.trim().to_lowercase();
    rows.iter().any(|row| row.matches(&needle, title))
}

pub(super) fn filtered_row(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    control: impl FnOnce(&mut egui::Ui),
) {
    if row.matches(needle, section) {
        let response = ui
            .scope(|ui| {
                widgets::setting_row(ui, palette, &row.title, &row.description, control);
            })
            .response;
        if let Some(path) = &row.path {
            response.on_hover_text(path);
        }
    }
}

/// `filtered_row` for a control that needs `control_width` points.
fn filtered_row_sized(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    control_width: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    if row.matches(needle, section) {
        widgets::setting_row_sized(
            ui,
            palette,
            &row.title,
            &row.description,
            control_width,
            control,
        );
    }
}

/// Fills a settings slider's rail up to the handle with the accent. The
/// rail keeps the theme's colours and rounding: egui carries that fill past
/// the handle's centre by the widgets' corner radius, so a pill radius here
/// would show the accent beyond the handle.
fn slider_rail_style(style: &mut egui::Style, palette: &Palette) {
    style.visuals.selection.bg_fill = palette.accent;
    style.visuals.slider_trailing_fill = true;
}

/// Shapes a settings slider's value box like the pill-shaped buttons in the
/// other settings rows.
fn slider_value_style(style: &mut egui::Style, palette: &Palette) {
    style.visuals.widgets.inactive.bg_fill = palette.surface;
    style.visuals.widgets.hovered.bg_fill = palette.surface_hover;
    style.visuals.widgets.active.bg_fill = palette.surface_active;
    let pill = CornerRadius::same(14);
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = pill;
    }
    style
        .text_styles
        .insert(egui::TextStyle::Button, theme::medium(13.0));
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
}

/// A settings slider with its value box beside it, where egui's own slider
/// would put it. The two are drawn apart so each keeps its own rounding;
/// `slider` and `value` set up each part for `number` over `range`.
fn setting_slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    palette: &Palette,
    number: &mut N,
    range: std::ops::RangeInclusive<N>,
    slider: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>,
    value: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>,
) -> egui::Response {
    ui.horizontal(|ui| {
        let moved = ui
            .scope(|ui| {
                slider_rail_style(ui.style_mut(), palette);
                ui.add(slider(egui::Slider::new(number, range.clone())).show_value(false))
            })
            .inner;
        let typed = ui
            .scope(|ui| {
                slider_value_style(ui.style_mut(), palette);
                ui.add(value(egui::DragValue::new(number).range(range)))
            })
            .inner;
        moved | typed
    })
    .inner
}

/// Forget the search text, so a flow that lands on a specific row (like
/// the Personal App setup) always finds that row visible and focusable.
pub(crate) fn clear_search(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<String>(egui::Id::new(SETTINGS_FILTER_ID)));
}

/// A frame-rate dial: 30, 60, the screen's rate once known, the current rate
/// and Uncapped. Returns the rate a move lands on.
fn frame_rate_dial(
    ui: &mut egui::Ui,
    palette: &Palette,
    locale: crate::i18n::Locale,
    screen_hz: u32,
    fps: u32,
) -> Option<u32> {
    // The dial stops at the rates worth having and passes
    // through nothing in between, the way a gear lever does.
    let stops = crate::vis::fps_stops(screen_hz, fps);
    let last = stops.len().saturating_sub(1);
    let mut at = stops.iter().position(|rate| *rate == fps).unwrap_or(1);
    let labels: Vec<String> = stops
        .iter()
        .map(|rate| crate::vis::fps_label(locale, *rate, screen_hz))
        .collect();
    let shown = labels.clone();
    let typed = stops.clone();
    let changed = setting_slider(
        ui,
        palette,
        &mut at,
        0..=last,
        |slider| slider.step_by(1.0),
        // A drag moves one stop every twenty points.
        |value| {
            value
                .speed(0.05)
                .custom_formatter(move |value, _| {
                    shown
                        .get((value.round().max(0.0) as usize).min(shown.len() - 1))
                        .cloned()
                        .unwrap_or_default()
                })
                .custom_parser(move |text| {
                    // A rate typed in lands on the nearest stop, since
                    // the stops are all this dial can hold.
                    let text = text.trim().to_lowercase();
                    if text.starts_with("un") {
                        return Some(typed.len().saturating_sub(1) as f64);
                    }
                    let wanted: u32 = text
                        .trim_end_matches("fps")
                        .trim()
                        .split(',')
                        .next()?
                        .trim()
                        .parse()
                        .ok()?;
                    typed
                        .iter()
                        .enumerate()
                        .filter(|(_, rate)| **rate > 0)
                        .min_by_key(|(_, rate)| rate.abs_diff(wanted))
                        .map(|(index, _)| index as f64)
                })
        },
    )
    .changed();
    if changed {
        stops.get(at).copied()
    } else {
        None
    }
}

/// A settings caption that wraps to the available width.
fn setting_caption(ui: &mut egui::Ui, palette: &Palette, text: &str) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(theme::regular(12.5))
                .color(palette.secondary),
        )
        .wrap(),
    );
}

/// One kind of skin inside the mini player's section: a title that stands
/// out, and what belongs to it underneath.
fn skin_part(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    collection: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> bool {
    ui.scope_builder(
        egui::UiBuilder::new().id(ui.make_persistent_id(("skin-part", title))),
        |ui| {
            let mut open = false;
            egui::Sides::new().height(32.0).shrink_left().show(
                ui,
                |ui| {
                    ui.horizontal(|ui| {
                        let (bar, _) =
                            ui.allocate_exact_size(vec2(4.0, 22.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(bar, CornerRadius::same(2), palette.accent);
                        theme::text(ui, title, theme::bold(18.0), palette.text);
                    });
                },
                |ui| {
                    open = theme::soft_button(ui, palette, Some(Icon::Globe), collection, false)
                        .clicked();
                },
            );
            ui.add_space(2.0);
            add_contents(ui);
            ui.add_space(14.0);
            open
        },
    )
    .inner
}

fn section(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.add_space(10.0);
    theme::text(ui, title, theme::bold(18.0), palette.text);
    ui.add_space(8.0);
    add_contents(ui);
    ui.add_space(8.0);
}

/// What the local files row says: the folder and how many songs it holds,
/// or what a folder is for.
fn local_files_detail(app: &App) -> String {
    let locale = app.locale;
    let Some(folder) = app.settings.local_files_folder() else {
        return gettext(
            locale,
            "Choose a folder for local tracks in your playlists.",
        )
        .into_owned();
    };
    let folder = folder.display().to_string();
    match &app.local_files {
        Some((_, uris)) => ngettext(
            locale,
            // Translators: {count} is a number of songs, {folder} a folder on this computer.
            "{count} song in {folder}",
            "{count} songs in {folder}",
            uris.len() as u32,
        )
        .replace("{count}", &uris.len().to_string())
        .replace("{folder}", &folder),
        // Translators: {folder} is a folder on this computer.
        None => gettext(locale, "Looking for songs in {folder}…").replace("{folder}", &folder),
    }
}

/// Soloist supplies audio, while this separate Spotify approval supplies
/// library features. Reuse the existing grant without changing players.
pub(super) fn spotify_access_control(app: &mut App, ui: &mut egui::Ui) {
    use crate::backend::LocalPlayback;
    let locale = app.locale;
    let palette = app.palette;
    let (status, busy, action) = match &app.local_playback {
        LocalPlayback::Ready { .. } => (gettext(locale, "Connected"), false, None),
        LocalPlayback::Authorizing => (
            gettext(locale, "Finish authorizing in your browser."),
            true,
            None,
        ),
        LocalPlayback::Connecting => (gettext(locale, "Connecting to Spotify…"), true, None),
        LocalPlayback::WaitingForNetwork => (gettext(locale, "Waiting for network…"), true, None),
        LocalPlayback::Unavailable => ("".into(), false, Some(gettext(locale, "Authorize"))),
        LocalPlayback::Failed(_) => ("".into(), false, Some(gettext(locale, "Try again"))),
    };
    if let Some(action) = action {
        let mut response = theme::pill_button(ui, &palette, &action, true);
        if let LocalPlayback::Failed(error) = &app.local_playback {
            response = response.on_hover_text(error);
        }
        if response.clicked() {
            app.actions.push(Action::EnablePlayback);
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            if busy {
                ui.add(egui::Spinner::new().size(14.0).color(palette.secondary));
            }
            let galley = crate::bidi::layout(
                ui.painter(),
                &status,
                theme::regular(13.0),
                if matches!(app.local_playback, LocalPlayback::Ready { .. }) {
                    palette.success()
                } else {
                    palette.secondary
                },
                ui.available_width(),
                usize::MAX,
                None,
            );
            ui.add(egui::Label::new(galley));
        });
    }
}

fn accent_color_plane(
    ui: &mut egui::Ui,
    size: Vec2,
    color_at: impl Fn(f32, f32) -> egui::Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let mut mesh = egui::Mesh::default();
    const STEPS: u32 = 16;
    for y in 0..=STEPS {
        for x in 0..=STEPS {
            let (x, y) = (x as f32 / STEPS as f32, y as f32 / STEPS as f32);
            mesh.colored_vertex(
                rect.min + vec2(x * rect.width(), y * rect.height()),
                color_at(x, y),
            );
        }
    }
    for y in 0..STEPS {
        for x in 0..STEPS {
            let i = y * (STEPS + 1) + x;
            mesh.add_triangle(i, i + 1, i + STEPS + 1);
            mesh.add_triangle(i + 1, i + STEPS + 2, i + STEPS + 1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    theme::focus_ring(ui, &response);
    response
}

fn accent_spectrum(
    ui: &mut egui::Ui,
    locale: crate::i18n::Locale,
    color: &mut egui::Color32,
    id: egui::Id,
) -> bool {
    let mut hsv = ui
        .data_mut(|data| data.get_temp::<(egui::Color32, egui::ecolor::Hsva)>(id))
        .filter(|(previous, _)| *previous == *color)
        .map(|(_, hsv)| hsv)
        .unwrap_or_else(|| egui::ecolor::Hsva::from(*color));
    let before = hsv;
    let width = ui.available_width();
    let spectrum = accent_color_plane(ui, vec2(width, width * 0.65), |s, y| {
        egui::Color32::from(egui::ecolor::Hsva {
            h: hsv.h,
            s,
            v: 1.0 - y,
            a: 1.0,
        })
    });
    spectrum.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Slider,
            ui.is_enabled(),
            gettext(locale, "Color spectrum"),
        )
    });
    if (spectrum.dragged() || spectrum.clicked())
        && let Some(pos) = spectrum.interact_pointer_pos()
    {
        hsv.s = ((pos.x - spectrum.rect.left()) / spectrum.rect.width()).clamp(0.0, 1.0);
        hsv.v = (1.0 - (pos.y - spectrum.rect.top()) / spectrum.rect.height()).clamp(0.0, 1.0);
    }
    if spectrum.has_focus() {
        ui.input(|input| {
            hsv.s = (hsv.s
                + 0.01
                    * (i32::from(input.key_pressed(egui::Key::ArrowRight))
                        - i32::from(input.key_pressed(egui::Key::ArrowLeft)))
                        as f32)
                .clamp(0.0, 1.0);
            hsv.v = (hsv.v
                + 0.01
                    * (i32::from(input.key_pressed(egui::Key::ArrowUp))
                        - i32::from(input.key_pressed(egui::Key::ArrowDown)))
                        as f32)
                .clamp(0.0, 1.0);
        });
    }
    let marker = spectrum.rect.min
        + vec2(
            hsv.s * spectrum.rect.width(),
            (1.0 - hsv.v) * spectrum.rect.height(),
        );
    ui.painter()
        .circle_stroke(marker, 4.0, egui::Stroke::new(2.0, egui::Color32::BLACK));
    ui.painter()
        .circle_stroke(marker, 3.0, egui::Stroke::new(1.0, egui::Color32::WHITE));
    let hue = accent_color_plane(ui, vec2(width, 16.0), |h, _| {
        egui::Color32::from(egui::ecolor::Hsva {
            h,
            s: 1.0,
            v: 1.0,
            a: 1.0,
        })
    });
    hue.widget_info(|| {
        egui::WidgetInfo::slider(ui.is_enabled(), f64::from(hsv.h), gettext(locale, "Hue"))
    });
    if (hue.dragged() || hue.clicked())
        && let Some(pos) = hue.interact_pointer_pos()
    {
        hsv.h = ((pos.x - hue.rect.left()) / hue.rect.width()).clamp(0.0, 1.0);
    }
    if hue.has_focus() {
        ui.input(|input| {
            hsv.h = (hsv.h
                + 0.01
                    * (i32::from(input.key_pressed(egui::Key::ArrowRight))
                        - i32::from(input.key_pressed(egui::Key::ArrowLeft)))
                        as f32)
                .clamp(0.0, 1.0);
        });
    }
    let x = hue.rect.left() + hsv.h * hue.rect.width();
    ui.painter().line_segment(
        [
            egui::pos2(x, hue.rect.top()),
            egui::pos2(x, hue.rect.bottom()),
        ],
        egui::Stroke::new(2.0, egui::Color32::WHITE),
    );
    *color = hsv.into();
    ui.data_mut(|data| data.insert_temp(id, (*color, hsv)));
    hsv != before
}

pub(super) fn appearance_theme_picker(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    let selected = app
        .settings
        .custom_theme
        .as_deref()
        .map(|filename| theme::display_name(filename).into())
        .unwrap_or_else(|| gettext(locale, "SpotDesk"));
    let response = egui::ComboBox::from_id_salt("appearance_theme")
        .selected_text(selected.as_ref())
        .width(200.0_f32.min(ui.available_width()))
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(app.settings.custom_theme.is_none(), "SpotDesk")
                .clicked()
            {
                app.actions.push(Action::SetTheme(app.settings.theme));
            }
            if app.custom_themes.picker_themes().next().is_some() {
                ui.separator();
            }
            for theme in app.custom_themes.picker_themes() {
                if ui
                    .selectable_label(
                        app.settings.custom_theme.as_deref() == Some(theme.filename.as_str()),
                        theme::display_name(&theme.filename),
                    )
                    .clicked()
                {
                    app.actions
                        .push(Action::SetCustomTheme(theme.filename.clone()));
                }
            }
        });
    response.response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(
            egui::WidgetType::ComboBox,
            ui.is_enabled(),
            gettext(locale, "Theme").as_ref(),
        );
        info.current_text_value = Some(selected.to_string());
        info
    });
}

const CHOICE_PILL_GAP: f32 = 6.0;
const ACCENT_SWATCH_SIZE: f32 = 26.0;

fn choice_pills_width<T>(ui: &egui::Ui, choices: &[(T, std::borrow::Cow<'_, str>)]) -> f32 {
    choices
        .iter()
        .map(|(_, label)| theme::soft_button_width(ui, label))
        .sum::<f32>()
        + CHOICE_PILL_GAP * choices.len().saturating_sub(1) as f32
}

fn choice_pills<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    palette: &Palette,
    choices: &[(T, std::borrow::Cow<'_, str>)],
    current: T,
) -> T {
    let width = choice_pills_width(ui, choices);
    let mut selected = current;
    let mut choose = |ui: &mut egui::Ui, (value, label): &(T, std::borrow::Cow<'_, str>)| {
        let active = *value == current;
        let response = theme::soft_button(ui, palette, None, label, active);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                ui.is_enabled(),
                active,
                label.as_ref(),
            )
        });
        if response.clicked() {
            selected = *value;
        }
    };
    if width <= ui.available_width() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = CHOICE_PILL_GAP;
            for choice in choices.iter().rev() {
                choose(ui, choice);
            }
        });
    } else {
        ui.with_layout(Layout::top_down(Align::Max), |ui| {
            ui.spacing_mut().item_spacing.y = CHOICE_PILL_GAP;
            for choice in choices {
                choose(ui, choice);
            }
        });
    }
    selected
}

fn accent_picker(app: &mut App, ui: &mut egui::Ui, lyrics: bool, palette: crate::theme::Palette) {
    let locale = app.locale;
    let picker_label = if lyrics {
        gettext(locale, "Choose lyrics accent colour")
    } else {
        gettext(locale, "Choose accent color")
    };
    let [r, g, b, _] = palette.primary().to_array();
    let original = if lyrics {
        app.settings.lyrics_custom_accent
    } else {
        app.settings.custom_accent
    }
    .unwrap_or([r, g, b]);
    let mut color = egui::Color32::from_rgb(original[0], original[1], original[2]);
    let (rect, response) =
        ui.allocate_exact_size(egui::Vec2::splat(ACCENT_SWATCH_SIZE), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            picker_label.as_ref(),
        )
    });
    ui.painter().circle_filled(rect.center(), 11.0, color);
    ui.painter().circle_stroke(
        rect.center(),
        11.0,
        egui::Stroke::new(1.0, palette.secondary),
    );
    theme::focus_ring(ui, &response);
    let hex_id = ui.make_persistent_id(if lyrics {
        "lyrics-custom-accent-hex"
    } else {
        "custom-accent-hex"
    });
    egui::Popup::menu(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(260.0)
        .show(|ui| {
            let picked = accent_spectrum(ui, locale, &mut color, hex_id.with("spectrum"));
            if picked {
                ui.data_mut(|data| data.remove::<String>(hex_id));
            }
            let mut text = ui
                .data_mut(|data| data.get_temp::<String>(hex_id))
                .unwrap_or_else(|| format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b()));
            let edit = ui
                .horizontal(|ui| {
                    let label = ui.label(gettext(locale, "Color"));
                    ui.add(
                        egui::TextEdit::singleline(&mut text)
                            .id(hex_id)
                            .desired_width(ui.available_width())
                            .char_limit(7)
                            .hint_text("#ffffff"),
                    )
                    .labelled_by(label.id)
                })
                .inner;
            let done = edit.lost_focus()
                || (edit.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
            if done {
                if let Some([r, g, b]) = crate::settings::parse_accent_hex(&text) {
                    color = egui::Color32::from_rgb(r, g, b);
                }
                ui.data_mut(|data| data.remove::<String>(hex_id));
            } else {
                ui.data_mut(|data| data.insert_temp(hex_id, text));
            }
        });
    if [color.r(), color.g(), color.b()] != original {
        let rgb = [color.r(), color.g(), color.b()];
        app.actions.push(if lyrics {
            Action::SetLyricsCustomAccent(rgb)
        } else {
            Action::SetCustomAccent(rgb)
        });
    }
    response.on_hover_text(picker_label);
}

fn quality_label(
    locale: crate::i18n::Locale,
    quality: spotcore::AudioQuality,
) -> std::borrow::Cow<'static, str> {
    use spotcore::AudioQuality::*;
    match quality {
        Auto => gettext(locale, "Automatic"),
        Low => gettext(locale, "Low"),
        Normal => gettext(locale, "Normal"),
        High => gettext(locale, "High"),
        VeryHigh => gettext(locale, "Very high"),
        Lossless => gettext(locale, "Lossless"),
        HiRes => gettext(locale, "Hi-Res Lossless"),
        _ => gettext(locale, "Unknown"),
    }
}

fn equalizer_preset_label(
    locale: crate::i18n::Locale,
    preset: spotcore::web::EqualizerPreset,
) -> std::borrow::Cow<'static, str> {
    use spotcore::web::EqualizerPreset::*;
    match preset {
        Flat => gettext(locale, "Flat"),
        Acoustic => gettext(locale, "Acoustic"),
        BassBooster => gettext(locale, "Bass booster"),
        BassReducer => gettext(locale, "Bass reducer"),
        Classical => gettext(locale, "Classical"),
        Dance => gettext(locale, "Dance"),
        Deep => gettext(locale, "Deep"),
        Electronic => gettext(locale, "Electronic"),
        HipHop => gettext(locale, "HipHop"),
        Jazz => gettext(locale, "Jazz"),
        Latin => gettext(locale, "Latin"),
        Loudness => gettext(locale, "Loudness"),
        Lounge => gettext(locale, "Lounge"),
        Piano => gettext(locale, "Piano"),
        Pop => gettext(locale, "Pop"),
        Rnb => gettext(locale, "RnB"),
        Rock => gettext(locale, "Rock"),
        SmallSpeakers => gettext(locale, "Small speakers"),
        SpokenWord => gettext(locale, "Spoken word"),
        TrebleBooster => gettext(locale, "Treble booster"),
        TrebleReducer => gettext(locale, "Treble reducer"),
        VocalBooster => gettext(locale, "Vocal booster"),
    }
}

fn native_equalizer(app: &mut App, ui: &mut egui::Ui) {
    use spotcore::web::EqualizerPreset;
    let palette = app.palette;
    let locale = app.locale;
    let info = app.equalizer.state.get().cloned();
    let busy = app.equalizer.state.is_loading() || app.equalizer.pending.is_some();
    let editable = app.local_ready && info.is_some() && !busy;
    let mut enabled = info.as_ref().is_some_and(|info| info.enabled);
    let selected = app.equalizer.selected.unwrap_or_else(|| {
        info.as_ref()
            .and_then(|info| EqualizerPreset::from_gains(info.gains))
    });
    let mut preset = selected;
    widgets::setting_row_sized_label(
        ui,
        &palette,
        &gettext(
            locale,
            "Choose a preset or drag the points to adjust the sound.",
        ),
        240.0,
        |ui| {
            ui.horizontal(|ui| {
                theme::text(
                    ui,
                    gettext(locale, "Equalizer"),
                    theme::medium(14.0),
                    palette.text,
                );
                if busy {
                    ui.add(egui::Spinner::new().size(12.0));
                }
            });
        },
        |ui| {
            ui.add_enabled_ui(editable, |ui| {
                if widgets::switch(ui, &palette, &gettext(locale, "Equalizer"), &mut enabled)
                    .changed()
                {
                    app.actions.push(Action::SetEqualizerEnabled(enabled));
                }
                ui.add_enabled_ui(enabled, |ui| {
                    egui::ComboBox::from_id_salt("native-eq-preset")
                        .width(170.0)
                        .selected_text(
                            preset
                                .map(|p| equalizer_preset_label(locale, p))
                                .unwrap_or_else(|| gettext(locale, "Manual")),
                        )
                        .show_ui(ui, |ui| {
                            for choice in EqualizerPreset::ALL {
                                if ui
                                    .selectable_label(
                                        preset == Some(choice),
                                        equalizer_preset_label(locale, choice),
                                    )
                                    .clicked()
                                {
                                    preset = Some(choice);
                                    app.actions.push(Action::SetEqualizerPreset(choice));
                                }
                            }
                        })
                        .response
                        .on_hover_text(gettext(locale, "Presets"));
                });
            });
        },
    );
    if let Some(info) = info.filter(|_| enabled) {
        Frame::new()
            .fill(palette.surface)
            .corner_radius(8)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                const BANDS: [&str; 6] =
                    ["60 Hz", "150 Hz", "400 Hz", "1 kHz", "2.4 kHz", "15 kHz"];
                let drag_id = ui.id().with(("native-eq-bands", app.user_id()));
                let mut gains =
                    if ui.input(|input| input.pointer.any_down() || input.pointer.any_released()) {
                        ui.data(|data| data.get_temp::<[f64; 6]>(drag_id))
                            .unwrap_or(info.gains)
                    } else {
                        ui.data_mut(|data| {
                            data.remove::<[f64; 6]>(drag_id);
                        });
                        info.gains
                    };
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 180.0), egui::Sense::hover());
                let graph = rect.shrink2(vec2(28.0, 24.0));
                for fraction in [0.0, 0.5, 1.0] {
                    ui.painter().hline(
                        graph.x_range(),
                        egui::lerp(graph.top()..=graph.bottom(), fraction),
                        egui::Stroke::new(1.0, palette.outline),
                    );
                }
                ui.painter().text(
                    graph.left_top(),
                    egui::Align2::LEFT_TOP,
                    "+12 dB",
                    theme::regular(10.0),
                    palette.secondary,
                );
                ui.painter().text(
                    graph.left_bottom(),
                    egui::Align2::LEFT_BOTTOM,
                    "−12 dB",
                    theme::regular(10.0),
                    palette.secondary,
                );
                let mut commit = false;
                let mut dragging = false;
                for (index, label) in BANDS.iter().enumerate() {
                    let x = egui::lerp(graph.left()..=graph.right(), index as f32 / 5.0);
                    let y = graph.center().y - gains[index] as f32 / 12.0 * graph.height() / 2.0;
                    ui.painter()
                        .vline(x, graph.y_range(), egui::Stroke::new(1.0, palette.outline));
                    ui.painter().text(
                        egui::pos2(x, rect.bottom()),
                        egui::Align2::CENTER_BOTTOM,
                        label,
                        theme::regular(11.5),
                        palette.secondary,
                    );
                    let point = egui::pos2(x, y);
                    let response = ui.interact(
                        egui::Rect::from_center_size(point, vec2(24.0, 24.0)),
                        drag_id.with(index),
                        if editable {
                            egui::Sense::click_and_drag()
                        } else {
                            egui::Sense::hover()
                        },
                    );
                    if response.clicked() || response.drag_started() {
                        response.request_focus();
                    }
                    if response.dragged()
                        && let Some(pointer) = response.interact_pointer_pos()
                    {
                        gains[index] = ((graph.center().y - pointer.y) / (graph.height() / 2.0)
                            * 12.0)
                            .clamp(-12.0, 12.0) as f64;
                        dragging = true;
                    }
                    if editable && response.has_focus() {
                        let step = ui.input(|input| {
                            i32::from(input.key_pressed(egui::Key::ArrowUp))
                                - i32::from(input.key_pressed(egui::Key::ArrowDown))
                        });
                        if step != 0 {
                            gains[index] =
                                (gains[index] + f64::from(step) * 0.5).clamp(-12.0, 12.0);
                            commit = true;
                        }
                    }
                    commit |= response.drag_stopped();
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Slider,
                            editable,
                            format!("{label}: {:.1} dB", gains[index]),
                        )
                    });
                    theme::focus_ring(ui, &response);
                    response.on_hover_text(format!("{label}: {:.1} dB", gains[index]));
                }
                let points: Vec<_> = gains
                    .iter()
                    .enumerate()
                    .map(|(index, gain)| {
                        egui::pos2(
                            egui::lerp(graph.left()..=graph.right(), index as f32 / 5.0),
                            graph.center().y - *gain as f32 / 12.0 * graph.height() / 2.0,
                        )
                    })
                    .collect();
                ui.painter().add(egui::Shape::line(
                    points.clone(),
                    egui::Stroke::new(2.0, palette.text),
                ));
                for point in points {
                    ui.painter().circle_filled(point, 4.0, palette.text);
                }
                if dragging {
                    ui.data_mut(|data| data.insert_temp(drag_id, gains));
                }
                if commit && editable {
                    ui.data_mut(|data| {
                        data.remove::<[f64; 6]>(drag_id);
                    });
                    app.actions.push(Action::SetEqualizerGains(gains));
                }
            });
    }
    if let crate::model::Loadable::Failed(error) = &app.equalizer.state {
        theme::subtle(ui, &palette, error);
        if theme::soft_button(ui, &app.palette, None, &gettext(locale, "Retry"), false).clicked() {
            app.actions.push(Action::LoadEqualizer);
        }
    }
    if app.local_ready && matches!(app.equalizer.state, crate::model::Loadable::NotLoaded) {
        app.actions.push(Action::LoadEqualizer);
    }
}

fn streaming_quality(app: &mut App, ui: &mut egui::Ui) {
    use crate::model::Loadable;
    let palette = app.palette;
    let locale = app.locale;
    let premium = app
        .user
        .as_ref()
        .is_some_and(|user| user.product.as_deref() == Some("premium"));
    let info = app.streaming_quality.state.get();
    let reported = info.and_then(|info| info.reported);
    let options = info
        .and_then(|info| info.available.as_deref())
        .unwrap_or_else(|| crate::model::streaming_quality_options(premium));
    let supported = info.is_some_and(|info| !app.sdk_native || info.available.is_some());
    let mut selected = app.streaming_quality.pending.or(reported);
    let busy = app.streaming_quality.refreshing
        || matches!(app.streaming_quality.state, Loadable::Loading)
        || app.streaming_quality.pending.is_some();
    widgets::setting_row_sized(
        ui,
        &palette,
        &gettext(locale, "Streaming quality"),
        &if app.sdk_native {
            gettext(
                locale,
                "Choose from the quality preferences supported by this account and player. Spotify determines the actual audio quality.",
            )
        } else {
            gettext(
                locale,
                "Saved for this account's Engine player and restored when it reconnects. Spotify determines the actual audio quality.",
            )
        },
        210.0,
        |ui| {
            egui::ComboBox::from_id_salt("streaming-quality")
                .selected_text(
                    selected
                        .map(|quality| quality_label(locale, quality))
                        .unwrap_or_else(|| gettext(locale, "Not reported")),
                )
                .width(170.0_f32.min(ui.available_width()))
                .show_ui(ui, |ui| {
                    for &quality in options {
                        ui.add_enabled_ui(app.local_ready && !busy && supported, |ui| {
                            ui.selectable_value(
                                &mut selected,
                                Some(quality),
                                quality_label(locale, quality),
                            );
                        });
                    }
                });
            if busy {
                ui.add(egui::Spinner::new().size(18.0));
            } else if ui
                .add_enabled_ui(
                    app.local_ready && !matches!(app.streaming_quality.state, Loadable::NotLoaded),
                    |ui| {
                        theme::icon_button(
                            ui,
                            Icon::Refresh,
                            16.0,
                            palette.secondary,
                            palette.text,
                            "Refresh quality",
                        )
                    },
                )
                .inner
                .clicked()
            {
                app.actions.push(Action::LoadStreamingQuality);
            }
        },
    );
    if selected != app.streaming_quality.pending.or(reported)
        && let Some(quality) = selected
    {
        app.actions.push(Action::SetStreamingQuality(quality));
    }
    if let Loadable::Failed(error) = &app.streaming_quality.state {
        theme::subtle(ui, &palette, error);
    }
    if app.local_ready && !busy {
        if matches!(app.streaming_quality.state, Loadable::NotLoaded) {
            app.actions.push(Action::LoadStreamingQuality);
        }
    } else if !app.local_ready {
        theme::subtle(
            ui,
            &palette,
            "Connect the player to change streaming quality.",
        );
    }
}

pub(super) fn header(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    ui.add_space(8.0);
    let selected_category = selected_category(ui.ctx());
    #[cfg(feature = "demo")]
    if let Some(filter) = app.winamp.demo_settings_filter.take() {
        ui.data_mut(|data| data.insert_temp(egui::Id::new(SETTINGS_FILTER_ID), filter));
    }
    let mut filter = ui
        .data(|data| data.get_temp::<String>(egui::Id::new(SETTINGS_FILTER_ID)))
        .unwrap_or_default();
    ui.horizontal(|ui| {
        theme::text(
            ui,
            gettext(locale, "Settings"),
            theme::bold(28.0),
            palette.text,
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            widgets::collapsing_filter_labeled(
                ui,
                &palette,
                locale,
                egui::Id::new("settings-search-field"),
                &mut filter,
                &gettext(locale, "Search settings"),
            );
        });
    });
    ui.add_space(10.0);
    widgets::chip_row_immediate(
        ui,
        ui.make_persistent_id("settings-categories"),
        palette.panel,
        |ui| {
            for category in Category::ALL {
                if theme::soft_button(
                    ui,
                    &palette,
                    None,
                    if category == Category::MiniPlayer {
                        gettext(locale, "Mini Player")
                    } else {
                        gettext(locale, category.title())
                    }
                    .as_ref(),
                    selected_category == category,
                )
                .clicked()
                {
                    app.actions.push(Action::SettingsCategory(category));
                }
            }
        },
    );
    ui.add_space(4.0);
    ui.data_mut(|data| data.insert_temp(egui::Id::new(SETTINGS_FILTER_ID), filter));
}

#[cfg(any(test, feature = "demo"))]
pub fn show(app: &mut App, ui: &mut egui::Ui) {
    header(app, ui);
    body(app, ui);
}

pub(super) fn body(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let selected_category = selected_category(ui.ctx());
    let needle = ui
        .data(|data| data.get_temp::<String>(egui::Id::new(SETTINGS_FILTER_ID)))
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    ui.add_space(4.0);
    let dirty_id = egui::Id::new(PLAYBACK_DIRTY_ID);
    let mut playback_dirty = ui
        .data(|data| data.get_temp::<bool>(dirty_id))
        .unwrap_or(false);
    let mut changed = false;
    let mut any_visible = false;
    let open_folder = gettext(locale, "Open folder");
    if !needle.is_empty() {
        theme::text(ui, "Search results", theme::bold(18.0), palette.text);
    }
    if Category::Accounts.includes(selected_category, &needle)
        && row_matches(
            &needle,
            "Accounts",
            "Saved sessions player Soloist key sign out add account",
        )
    {
        any_visible = true;
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            theme::text(ui, "Accounts", theme::bold(18.0), palette.text);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::soft_button(ui, &palette, Some(Icon::Plus), "Add account", false)
                    .clicked()
                {
                    app.actions.push(Action::AddAccount);
                }
            });
        });
        ui.add_space(8.0);
        setting_caption(
            ui,
            &palette,
            &gettext(
                locale,
                "Add or sign out of saved Spotify accounts. Expand an account to change its playback mode or Soloist key.",
            ),
        );
        ui.add_space(8.0);
        super::topbar::saved_accounts(app, ui, true);
        ui.add_space(8.0);
    }

    let (status, detail, action) = match &app.local_playback {
        crate::backend::LocalPlayback::Ready { .. } => (
            pgettext(locale, "playback status", "Ready"),
            gettext(locale, "This computer is a Spotify Connect device."),
            None,
        ),
        crate::backend::LocalPlayback::Authorizing => (
            pgettext(locale, "playback status", "Setting up"),
            gettext(locale, "Finish authorizing in your browser."),
            None,
        ),
        crate::backend::LocalPlayback::Connecting => (
            pgettext(locale, "playback status", "Connecting"),
            gettext(locale, "Connecting to Spotify…"),
            None,
        ),
        crate::backend::LocalPlayback::WaitingForNetwork => (
            pgettext(locale, "playback status", "Waiting for network"),
            gettext(
                locale,
                "Waiting for network connectivity to resume playback.",
            ),
            None,
        ),
        crate::backend::LocalPlayback::Failed(message) => (
            pgettext(locale, "playback status", "Unavailable"),
            message.clone().into(),
            Some(gettext(locale, "Try again")),
        ),
        crate::backend::LocalPlayback::Unavailable => (
            pgettext(locale, "playback status", "Not set up"),
            gettext(
                locale,
                "Sign in with your Spotify session cookie to prepare playback.",
            ),
            Some(gettext(locale, "Enable playback here")),
        ),
    };
    let show_quality = Category::Playback.includes(selected_category, &needle)
        && row_matches(
            &needle,
            "Streaming quality",
            "Playback Engine Native automatic low normal high lossless",
        );
    let show_equalizer = app.sdk_native
        && app
            .user
            .as_ref()
            .is_some_and(|user| user.product.as_deref() == Some("premium"))
        && Category::Playback.includes(selected_category, &needle)
        && row_matches(
            &needle,
            &gettext(locale, "Equalizer"),
            "Native Soloist EQ frequency bands presets bass treble",
        );
    if show_quality || show_equalizer {
        any_visible = true;
        section(ui, &palette, "Playback", |ui| {
            if show_quality {
                streaming_quality(app, ui);
            }
            if show_equalizer {
                native_equalizer(app, ui);
            }
        });
    }

    if !app.sdk_native
        && Category::Playback.includes(selected_category, &needle)
        && row_matches(
            &needle,
            &gettext(locale, "Mute ads"),
            "Web advertisement volume",
        )
    {
        any_visible = true;
        section(ui, &palette, &gettext(locale, "Advertisements"), |ui| {
            widgets::setting_row_sized(
                ui,
                &palette,
                &gettext(locale, "Mute ads"),
                &gettext(
                    locale,
                    "Mutes detected ads and restores your volume when music resumes.",
                ),
                80.0,
                |ui| {
                    let mut enabled = app.settings.mute_ads;
                    if widgets::switch(ui, &palette, &gettext(locale, "Mute ads"), &mut enabled)
                        .changed()
                    {
                        app.actions.push(Action::SetMuteAds(enabled));
                    }
                },
            );
        });
    }

    let built_in = false;
    let visualizers = app.visualizers_available();
    let playback = if built_in {
        gettext(locale, "Playback on this computer")
    } else {
        gettext(locale, "General")
    };
    let normalize_volume = gettext(locale, "Normalize volume");
    let autoplay = gettext(locale, "Autoplay");
    let gapless = gettext(locale, "Gapless playback");
    let keep_playing = gettext(locale, "Keep playing when closed");
    let update_checks = gettext(locale, "Automatic update checks");
    let audio_cache = gettext(locale, "Audio cache");
    let apply_playback = gettext(locale, "Apply and restart playback");
    let apply_playback_note = gettext(locale, "Restart local playback to apply these settings.");
    let download_updates = gettext(locale, "Download updates automatically");
    let show_in_dock = gettext(locale, "Show in Dock");
    let start_with_computer = gettext(locale, "Start with your computer");
    let start_choice = app.start_with_computer();
    let start_detail = start_with_computer_detail(
        locale,
        app.autostart,
        start_choice,
        app.settings.keep_playing_in_background,
    );
    let start_available = app
        .autostart
        .is_some_and(|state| state != fastframe_autostart::State::Unsupported);
    let mut playback_rows = [
        RowText::new(
            // Translators: {status} is a playback state such as Ready or Not set up.
            gettext(locale, "Status: {status}").replace("{status}", &status),
            detail,
        ),
        RowText::new(
            gettext(locale, "Audio quality"),
            gettext(locale, "Higher bitrates use more data and cache space."),
        ),
        RowText::new(
            normalize_volume.clone(),
            gettext(locale, "Keep loud and quiet tracks at a similar level."),
        ),
        RowText::new(
            autoplay.clone(),
            gettext(locale, "When the queue ends, Spotify keeps playing similar songs."),
        ),
        RowText::new(
            gapless.clone(),
            gettext(locale, "Play tracks without silence between them."),
        ),
        RowText::new(
            keep_playing.clone(),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "Closing the window sends SpotDesk to the tray so music can keep playing. Press Ctrl+Q to quit.",
                ),
                // macOS has a menu bar where the others have a tray (#1006).
                &gettext(
                    locale,
                    "Closing the window leaves SpotDesk running in the menu bar so music can keep playing. Press Cmd+Q to quit.",
                ),
            )
            .to_owned(),
        ),
        RowText::new(
            update_checks.clone(),
            gettext(locale, "Checks GitHub daily without sending personal data."),
        ),
        RowText::new(
            gettext(locale, "Output buffer"),
            gettext(
                locale,
                "More buffering can prevent clicks on busy computers. Less buffering makes controls respond sooner.",
            ),
        )
        .when(cfg!(windows)),
        RowText::new(
            audio_cache.clone(),
            gettext(locale, "Save downloaded audio for later playback."),
        ),
        RowText::new(apply_playback.clone(), apply_playback_note.clone()).when(playback_dirty),
        RowText::new(gettext(locale, "Playback settings applied"), "").when(!playback_dirty),
        RowText::new(
            download_updates.clone(),
            gettext(
                locale,
                "Download available updates in the background and install them when you choose to restart.",
            ),
        ),
        RowText::new(
            gettext(locale, "MacBook notch widget"),
            gettext(
                locale,
                "Hover over the notch to see what’s playing and use playback controls.",
            ),
        )
        .when(cfg!(target_os = "macos")),
        RowText::new(gettext(locale, "Local files"), local_files_detail(app)),
        RowText::new(
            show_in_dock.clone(),
            gettext(
                locale,
                "Turn this off to hide SpotDesk from the Dock and Cmd+Tab. Open it from the menu bar.",
            ),
        )
        .when(cfg!(target_os = "macos")),
        // The macOS menu bar already draws its icon black or white to match.
        RowText::new(
            gettext(locale, "Tray icon"),
            gettext(locale, "Choose the icon shown in the system tray. System picks white or black to match your desktop."),
        )
        .when(!cfg!(target_os = "macos")),
        RowText::new(start_with_computer.clone(), start_detail)
            .with_keywords("startup launch login log in autostart tray menu bar")
            .when(start_available),
    ];
    for index in [0, 1, 2, 4, 7, 8, 9, 10, 13] {
        playback_rows[index].available &= built_in;
    }
    // Connection failures stay actionable even without the old engine controls.
    playback_rows[0].available =
        matches!(app.local_playback, crate::backend::LocalPlayback::Failed(_));
    if Category::General.includes(selected_category, &needle)
        && playback_rows
            .iter()
            .enumerate()
            .any(|(index, row)| !matches!(index, 6 | 11) && row.matches(&needle, &playback))
    {
        any_visible = true;
        section(ui, &palette, &playback, |ui| {
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[0], |ui| {
                if let Some(label) = action {
                    if theme::pill_button(ui, &palette, &label, true).clicked() {
                        app.actions.push(Action::EnablePlayback);
                    }
                } else if app.local_ready
                    && theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::Refresh),
                        &gettext(locale, "Reconnect"),
                        false,
                    )
                    .clicked()
                {
                    app.actions.push(Action::RestartEngine);
                }
            });
            // Normal to Very high, left to right when side by side and top
            // to bottom in a column.
            let choices = [
                (96u16, gettext(locale, "Normal · 96 kbps")),
                (160, gettext(locale, "High · 160 kbps")),
                (320, gettext(locale, "Very high · 320 kbps")),
            ];
            let choice_gap = 6.0;
            let choices_width = choices
                .iter()
                .map(|(_, label)| theme::soft_button_width(ui, label))
                .sum::<f32>()
                + choice_gap * (choices.len() - 1) as f32;
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &playback,
                &playback_rows[1],
                choices_width,
                |ui| {
                    let mut choose = |ui: &mut egui::Ui, kbps: u16, label: &str| {
                        if theme::soft_button(
                            ui,
                            &palette,
                            None,
                            label,
                            app.settings.bitrate == kbps,
                        )
                        .clicked()
                            && app.settings.bitrate != kbps
                        {
                            app.settings.bitrate = kbps;
                            changed = true;
                            playback_dirty = true;
                        }
                    };
                    if ui.available_width() >= choices_width {
                        // Laid right to left, so the last choice goes first.
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = choice_gap;
                            for (kbps, label) in choices.iter().rev() {
                                choose(ui, *kbps, label);
                            }
                        });
                    } else {
                        // Too narrow even for a line of their own: a column.
                        ui.with_layout(Layout::top_down(Align::Max), |ui| {
                            ui.spacing_mut().item_spacing.y = choice_gap;
                            for (kbps, label) in &choices {
                                choose(ui, *kbps, label);
                            }
                        });
                    }
                },
            );
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[2], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &normalize_volume,
                    &mut app.settings.normalisation,
                )
                .changed()
                {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[3], |ui| {
                if widgets::switch(ui, &palette, &autoplay, &mut app.settings.autoplay).changed() {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[4], |ui| {
                if widgets::switch(ui, &palette, &gapless, &mut app.settings.gapless).changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[5], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &keep_playing,
                    &mut app.settings.keep_playing_in_background,
                )
                .changed()
                {
                    changed = true;
                }
            });
            // Applied by the app's next pass (App::sync_dock_icon).
            #[cfg(target_os = "macos")]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[14], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &show_in_dock,
                    &mut app.settings.mac_show_in_dock,
                )
                .changed()
                {
                    changed = true;
                }
            });
            {
                use crate::settings::TrayIcon;
                let choices = [
                    (TrayIcon::Automatic, gettext(locale, "System")),
                    (TrayIcon::Colour, pgettext(locale, "tray icon", "Colour")),
                    (TrayIcon::White, pgettext(locale, "tray icon", "White")),
                    (TrayIcon::Black, pgettext(locale, "tray icon", "Black")),
                ];
                let choice_gap = 6.0;
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + choice_gap * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &playback,
                    &playback_rows[15],
                    choices_width,
                    |ui| {
                        let mut choose = |ui: &mut egui::Ui, icon: TrayIcon, label: &str| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.tray_icon == icon,
                            )
                            .clicked()
                                && app.settings.tray_icon != icon
                            {
                                app.settings.tray_icon = icon;
                                changed = true;
                            }
                        };
                        if ui.available_width() >= choices_width {
                            // Laid right to left, so the last choice goes first.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = choice_gap;
                                for (icon, label) in choices.iter().rev() {
                                    choose(ui, *icon, label);
                                }
                            });
                        } else {
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.y = choice_gap;
                                for (icon, label) in &choices {
                                    choose(ui, *icon, label);
                                }
                            });
                        }
                    },
                );
            }
            if start_available {
                start_with_computer_row(
                    app,
                    ui,
                    &palette,
                    &needle,
                    &playback,
                    &playback_rows[16],
                    start_choice,
                );
            }
            #[cfg(target_os = "macos")]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[12], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &gettext(locale, "MacBook notch widget"),
                    &mut app.settings.mac_notch_widget,
                )
                .changed()
                {
                    changed = true;
                }
            });
            #[cfg(windows)]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[7], |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let current = app.settings.audio_buffer_ms;
                    for ms in [50u32, 100, 200] {
                        let label = format!("{ms} ms");
                        if theme::soft_button(ui, &palette, None, &label, current == ms).clicked()
                            && current != ms
                        {
                            app.settings.audio_buffer_ms = ms;
                            changed = true;
                            playback_dirty = true;
                        }
                    }
                });
            });
            let choose_folder = gettext(locale, "Choose folder");
            let remove_folder = gettext(locale, "Remove");
            let has_folder = app.settings.local_files_folder().is_some();
            // Pill buttons are a little wider than soft ones; the open
            // button carries an icon. Narrow windows put them under the text.
            let pill_width = |label: &str| theme::soft_button_width(ui, label) + 16.0;
            let folder_controls_width = pill_width(&choose_folder)
                + if has_folder {
                    pill_width(&remove_folder)
                        + theme::soft_button_width(ui, &open_folder)
                        + 22.0
                        + 12.0
                } else {
                    0.0
                };
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &playback,
                &playback_rows[13],
                folder_controls_width,
                |ui| {
                    // The control area lays out right-to-left: add the rightmost item first.
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if has_folder {
                        if theme::pill_button(ui, &palette, &remove_folder, false).clicked() {
                            app.actions.push(Action::ForgetLocalFilesFolder);
                        }
                        if theme::soft_button(
                            ui,
                            &palette,
                            Some(Icon::ExternalLink),
                            &open_folder,
                            false,
                        )
                        .clicked()
                        {
                            app.actions.push(Action::OpenLocalFilesFolder);
                        }
                    }
                    if theme::pill_button(ui, &palette, &choose_folder, false).clicked() {
                        app.actions.push(Action::ChooseLocalFilesFolder);
                    }
                },
            );
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[8], |ui| {
                // The control area lays out right-to-left: add the rightmost item first.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if widgets::switch(ui, &palette, &audio_cache, &mut app.settings.audio_cache)
                        .changed()
                    {
                        changed = true;
                        playback_dirty = true;
                    }
                    if app.settings.audio_cache {
                        ui.add_space(6.0);
                        for (mb, label) in [(4096u64, "4 GB"), (1024, "1 GB"), (512, "512 MB")] {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.audio_cache_mb == mb,
                            )
                            .clicked()
                                && app.settings.audio_cache_mb != mb
                            {
                                app.settings.audio_cache_mb = mb;
                                changed = true;
                                playback_dirty = true;
                            }
                        }
                    }
                });
            });
            ui.add_space(4.0);
            if playback_dirty {
                ui.horizontal(|ui| {
                    if theme::pill_button(ui, &palette, &apply_playback, true).clicked() {
                        app.actions.push(Action::RestartEngine);
                        playback_dirty = false;
                    }
                    theme::subtle(ui, &palette, &apply_playback_note);
                });
            }
        });
    }

    let theme_title = gettext(locale, "Theme");
    let themes_folder = gettext(locale, "Open themes folder");
    let accent_from_art = gettext(locale, "Tint backgrounds with album art");
    let sidebar_compact = gettext(locale, "Compact library sidebar");
    let tracklist_compact = gettext(locale, "Compact track list");
    let keep_screen_awake = gettext(locale, "Keep screen awake in fullscreen");
    let middle_click = gettext(locale, "Middle-click autoscroll");
    let custom_titlebar = gettext(locale, "Custom title bar");
    let show_custom_titlebar = cfg!(target_os = "linux") || app.windows_controls_visible();
    let player_bar_vis = gettext(locale, "Player bar visualizer");
    let player_bar_vis_click = gettext(locale, "Click player bar to change visualizer");
    let show_mode = app.settings.custom_theme.is_none()
        || app
            .settings
            .custom_theme_modes
            .is_some_and(|modes| modes.both());
    let mut appearance_rows = [
        RowText::new(theme_title.clone(), {
            let detail = theme::catalog_detail(
                &app.custom_themes,
                locale,
                app.settings.custom_theme.as_deref(),
            );
            if !detail.is_empty() {
                detail
            } else if app.custom_themes.follows_omarchy() {
                gettext(locale, "The theme controls the look of SpotDesk. System colour mode uses your Omarchy colours.")
            } else {
                gettext(locale, "Choose a built-in or installed theme to change the look of SpotDesk.")
            }
        }),
        RowText::new(
            gettext(locale, "Language"),
            gettext(locale, "System uses your computer’s language. Text without a translation appears in English."),
        ),
        RowText::new(
            accent_from_art.clone(),
            gettext(locale, "Use colours from the current track’s artwork in page headers and the player background."),
        ),
        RowText::new(
            sidebar_compact.clone(),
            gettext(locale, "Remove cover art from library entries so more fit in the sidebar."),
        ),
        RowText::new(
            tracklist_compact.clone(),
            gettext(locale, "Hide cover art and fit each track on one line so you can see more tracks at once."),
        ),
        RowText::new(
            gettext(locale, "Interface zoom"),
            super::keys::platform_shortcut(
                &gettext(locale, "Change the size of text and controls throughout SpotDesk. Press Ctrl+0 to reset."),
                &gettext(locale, "Change the size of text and controls throughout SpotDesk. Press Cmd+0 to reset."),
            )
            .to_owned(),
        ),
        RowText::new(
            middle_click.clone(),
            gettext(
                locale,
                "Middle-click a list, then move the pointer to scroll.",
            ),
        )
        .when(cfg!(target_os = "linux")),
        RowText::new(
            custom_titlebar.clone(),
            gettext(locale, "Use SpotDesk’s own title bar and window buttons in place of your desktop’s."),
        )
        .when(show_custom_titlebar),
        RowText::new(player_bar_vis.clone(), gettext(locale, "Show a spectrum or waveform behind the player controls during local playback.")),
        RowText::new(
            player_bar_vis_click.clone(),
            gettext(
                locale,
                "Click an empty part of the player bar to switch between visualizer styles.",
            ),
        ),
        RowText::new(
            gettext(locale, "Visualizer frame rate"),
            gettext(locale, "Sets how often the player bar and mini player visualizers update. Lower rates use fewer resources."),
        ),
        RowText::new(gettext(locale, "Colour mode"), gettext(locale, "Choose a light or dark interface. System follows your desktop’s appearance."))
            .with_keywords("light mode dark mode follow system")
            .when(show_mode),
        RowText::new("", "").when(false),
        RowText::new(gettext(locale, "Accent colour"), gettext(locale, "Set the colour used for highlights and controls. Artwork takes it from the current track."))
            .with_keywords("accent color classic green theme custom album art")
            .when(palette.style.allows_accent_override()),
        RowText::new(
            gettext(locale, "Lyrics highlight colour"),
            gettext(locale, "Choose the colour of the active line in fullscreen lyrics. Theme uses the theme’s highlight colour."),
        )
        .with_keywords("fullscreen lyrics accent app accent lyrics highlight color"),
        RowText::new(
            gettext(locale, "Interface font"),
            gettext(locale, "Choose an installed font for SpotDesk’s interface. Changes preview throughout the app."),
        ),
        RowText::new(keep_screen_awake.clone(), gettext(locale, "Prevent the display from turning off automatically while SpotDesk is fullscreen.")),
    ];
    for index in [8, 9, 10] {
        appearance_rows[index].available &= visualizers;
    }
    for (index, row) in appearance_rows.iter_mut().enumerate() {
        let category = appearance_category(index);
        row.available &= category.includes(selected_category, &needle);
    }
    let appearance_needle = if needle == "appearance" { "" } else { &needle };
    let group = gettext(locale, "Theme and colour");
    if [0, 11, 13, 2]
        .iter()
        .any(|&index| appearance_rows[index].matches(appearance_needle, &group))
    {
        any_visible = true;
        section(ui, &palette, &group, |ui| {
            filtered_row_sized(
                ui,
                &palette,
                appearance_needle,
                &group,
                &appearance_rows[0],
                240.0,
                |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        appearance_theme_picker(app, ui);
                        if theme::icon_button(
                            ui,
                            Icon::Folder,
                            16.0,
                            palette.secondary,
                            palette.accent,
                            &themes_folder,
                        )
                        .clicked()
                        {
                            app.actions.push(Action::OpenThemesFolder);
                        }
                    });
                },
            );
            filtered_row_sized(
                ui,
                &palette,
                appearance_needle,
                &group,
                &appearance_rows[11],
                230.0,
                |ui| {
                    let choices = [
                        (ThemeChoice::System, gettext(locale, "System")),
                        (ThemeChoice::Light, gettext(locale, "Light")),
                        (ThemeChoice::Dark, gettext(locale, "Dark")),
                    ];
                    let mode = choice_pills(ui, &palette, &choices, app.settings.theme);
                    if mode != app.settings.theme {
                        app.actions.push(Action::SetThemeMode(mode));
                    }
                },
            );
            {
                use crate::settings::AccentSource;
                let choices = [
                    (AccentSource::Green, gettext(locale, "Classic")),
                    (AccentSource::Theme, gettext(locale, "Theme")),
                    (AccentSource::Artwork, gettext(locale, "Artwork")),
                    (AccentSource::Custom, gettext(locale, "Custom")),
                ];
                let width = choice_pills_width(ui, &choices)
                    + ACCENT_SWATCH_SIZE
                    + ui.spacing().item_spacing.x;
                filtered_row_sized(
                    ui,
                    &palette,
                    appearance_needle,
                    &group,
                    &appearance_rows[13],
                    width,
                    |ui| {
                        let current = app.settings.accent_source;
                        if current == AccentSource::Custom {
                            accent_picker(app, ui, false, palette);
                        }
                        let selected = choice_pills(ui, &palette, &choices, current);
                        if selected != current {
                            app.actions.push(Action::SetAccentSource(selected));
                        }
                    },
                );
            }
            filtered_row(
                ui,
                &palette,
                appearance_needle,
                &group,
                &appearance_rows[2],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &accent_from_art,
                        &mut app.settings.accent_from_art,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
        });
    }
    let group = gettext(locale, "Text and scale");
    if [15, 5]
        .iter()
        .any(|&index| appearance_rows[index].matches(appearance_needle, &group))
    {
        any_visible = true;
        section(ui, &palette, &group, |ui| {
            filtered_row_sized(
                ui,
                &palette,
                appearance_needle,
                &group,
                &appearance_rows[15],
                240.0,
                |ui| {
                    ui.add_enabled_ui(palette.style.allow_font_override, |ui| {
                        font_picker(app, ui, Align::Max, 200.0)
                    })
                    .response
                    .on_disabled_hover_text(gettext(
                        app.locale,
                        "This theme controls the interface font.",
                    ));
                },
            );
            filtered_row(
                ui,
                &palette,
                appearance_needle,
                &group,
                &appearance_rows[5],
                |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let mut zoom = app.settings.zoom;
                        if theme::soft_button(ui, &palette, None, "+", false).clicked() {
                            zoom = (zoom + 0.1).min(2.5);
                        }
                        theme::text(
                            ui,
                            format!("{:.0}%", zoom * 100.0),
                            theme::medium(13.5),
                            palette.text,
                        );
                        if theme::soft_button(ui, &palette, None, "-", false).clicked() {
                            zoom = (zoom - 0.1).max(0.5);
                        }
                        if (zoom - app.settings.zoom).abs() > 0.001 {
                            app.actions.push(Action::SetInterfaceZoom(zoom));
                        }
                    });
                },
            );
        });
    }
    let group = gettext(locale, "Fullscreen lyrics");
    if appearance_rows[14].matches(appearance_needle, &group) {
        any_visible = true;
        section(ui, &palette, &group, |ui| {
            use crate::settings::AccentSource;
            let choices = [
                (AccentSource::Green, gettext(locale, "Default")),
                (AccentSource::Theme, gettext(locale, "Theme")),
                (AccentSource::Artwork, gettext(locale, "Artwork")),
                (AccentSource::Custom, gettext(locale, "Custom")),
            ];
            let width =
                choice_pills_width(ui, &choices) + ACCENT_SWATCH_SIZE + ui.spacing().item_spacing.x;
            filtered_row_sized(
                ui,
                &palette,
                appearance_needle,
                &group,
                &appearance_rows[14],
                width,
                |ui| {
                    let current = if app.settings.lyrics_follow_accent {
                        AccentSource::Theme
                    } else {
                        app.settings.lyrics_accent_source
                    };
                    if current == AccentSource::Custom {
                        accent_picker(app, ui, true, palette);
                    }
                    let selected = choice_pills(ui, &palette, &choices, current);
                    if selected != current {
                        if selected != app.settings.lyrics_accent_source {
                            app.actions.push(Action::SetLyricsAccentSource(selected));
                        }
                        if app.settings.lyrics_follow_accent {
                            app.actions.push(Action::SetLyricsFollowAccent(false));
                        }
                    }
                },
            );
        });
    }
    let group = gettext(locale, "Visualizers");
    if [8, 9, 10]
        .iter()
        .any(|&index| appearance_rows[index].matches(appearance_needle, &group))
    {
        any_visible = true;
        section(ui, &palette, &group, |ui| {
            {
                use crate::settings::PlayerBarVis;
                let choices = [
                    (PlayerBarVis::Off, gettext(locale, "Off")),
                    (PlayerBarVis::Spectrum, gettext(locale, "Spectrum")),
                    (PlayerBarVis::Waveform, gettext(locale, "Waveform")),
                ];
                let choice_gap = 6.0;
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + choice_gap * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    appearance_needle,
                    &group,
                    &appearance_rows[8],
                    choices_width,
                    |ui| {
                        let mut choose = |ui: &mut egui::Ui, mode: PlayerBarVis, label: &str| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.player_bar_vis == mode,
                            )
                            .clicked()
                                && app.settings.player_bar_vis != mode
                            {
                                app.settings.player_bar_vis = mode;
                                changed = true;
                            }
                        };
                        if ui.available_width() >= choices_width {
                            // Laid right to left, so the last choice goes first.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = choice_gap;
                                for (mode, label) in choices.iter().rev() {
                                    choose(ui, *mode, label);
                                }
                            });
                        } else {
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.y = choice_gap;
                                for (mode, label) in &choices {
                                    choose(ui, *mode, label);
                                }
                            });
                        }
                    },
                );
            }
            filtered_row(
                ui,
                &palette,
                appearance_needle,
                &group,
                &appearance_rows[9],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &player_bar_vis_click,
                        &mut app.settings.player_bar_vis_click,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                appearance_needle,
                &group,
                &appearance_rows[10],
                |ui| {
                    if let Some(rate) = frame_rate_dial(
                        ui,
                        &palette,
                        locale,
                        app.visualiser_screen_hz(),
                        app.settings.visualizer_fps,
                    ) {
                        app.settings.visualizer_fps = rate;
                        changed = true;
                    }
                },
            );
        });
    }
    let group = gettext(locale, "Language and library");
    if [1, 3, 4]
        .iter()
        .any(|&index| appearance_rows[index].matches(&needle, &group))
    {
        any_visible = true;
        section(ui, &palette, &group, |ui| {
            filtered_row(ui, &palette, &needle, &group, &appearance_rows[1], |ui| {
                language_picker(app, ui, 200.0)
            });
            filtered_row(ui, &palette, &needle, &group, &appearance_rows[3], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &sidebar_compact,
                    &mut app.settings.sidebar_compact,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &group, &appearance_rows[4], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &tracklist_compact,
                    &mut app.settings.tracklist_compact,
                )
                .changed()
                {
                    changed = true;
                }
            });
        });
    }
    let group = gettext(locale, "Window and interaction");
    if [7, 6, 16]
        .iter()
        .any(|&index| appearance_rows[index].matches(&needle, &group))
    {
        any_visible = true;
        section(ui, &palette, &group, |ui| {
            if show_custom_titlebar {
                filtered_row(ui, &palette, &needle, &group, &appearance_rows[7], |ui| {
                    let mut custom = app.settings.custom_titlebar;
                    if widgets::switch(ui, &palette, &custom_titlebar, &mut custom).changed() {
                        app.actions.push(Action::SetCustomTitlebar(custom));
                    }
                });
            }
            if cfg!(target_os = "linux") {
                filtered_row(ui, &palette, &needle, &group, &appearance_rows[6], |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &middle_click,
                        &mut app.settings.middle_click_autoscroll,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                });
            }
            filtered_row(ui, &palette, &needle, &group, &appearance_rows[16], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &keep_screen_awake,
                    &mut app.settings.keep_screen_awake_fullscreen,
                )
                .changed()
                {
                    changed = true;
                }
            });
        });
    }

    let skins_folder = app.dirs.skins_dir();
    app.winamp.poll_choices();
    app.winamp.refresh_choices(&skins_folder, ui.ctx());
    let mini_player = gettext(locale, "Mini player");
    let always_on_top = gettext(locale, "Always on top");
    let show_in_taskbar = gettext(locale, "Show the mini player in taskbar");
    let random_skin = gettext(locale, "Random skin");
    let winamp_title = gettext(locale, "Winamp");
    let player_title = gettext(locale, "Windows Media Player");
    let names_of = |kind: SkinKind| {
        app.winamp
            .choices
            .iter()
            .filter(|choice| choice.kind == kind)
            .map(|choice| choice.name.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mini_rows = [
        RowText::new(
            gettext(locale, "Open mini player"),
            super::keys::platform_shortcut(
                &gettext(locale, "Switch to a compact player with a classic skin. Press Ctrl+M to return to the main window."),
                &gettext(locale, "Switch to a compact player with a classic skin. Press Cmd+Shift+M to return to the main window."),
            )
            .to_owned(),
        ),
        RowText::new(
            winamp_title.clone(),
            format!(
                "{} {}",
                gettext(locale, "Choose a Winamp skin. Drop a .wsz file onto either window to add one.",),
                names_of(SkinKind::Winamp)
            ),
        ),
        RowText::new(
            player_title.clone(),
            format!(
                "{} {}",
                gettext(locale, "Choose a Windows Media Player skin. Drop a .wmz file onto either window to add one.",),
                names_of(SkinKind::WindowsMediaPlayer)
            ),
        ),
        RowText::new(
            random_skin.clone(),
            gettext(locale, "Choose a different installed skin whenever you open the mini player."),
        ),
        RowText::new(
            gettext(locale, "Size"),
            gettext(locale, "Scale the mini player in whole-number steps to keep the skin sharp."),
        ),
        RowText::new(
            always_on_top.clone(),
            if app.window_level_supported {
                gettext(locale, "Keep the mini player visible above other windows while you work.")
            } else {
                crate::window::on_top_unavailable(locale)
            },
        ),
        RowText::new(
            gettext(locale, "Show in taskbar"),
            gettext(locale, "Hide the mini player’s taskbar button while keeping the tray icon available."),
        )
        .when(app.taskbar_setting_visible()),
        RowText::new(
            gettext(locale, "Skins folder"),
            gettext(locale, "Open the folder that holds your installed Winamp and Windows Media Player skins."),
        ),
    ];
    if Category::MiniPlayer.includes(selected_category, &needle)
        && section_matches(&needle, &mini_player, &mini_rows)
    {
        any_visible = true;
        section(ui, &palette, &mini_player, |ui| {
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[0], |ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Open mini player"), true)
                    .clicked()
                {
                    app.actions.push(Action::ToggleWinampWindow);
                }
            });
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[7], |ui| {
                if theme::soft_button(ui, &palette, Some(Icon::ExternalLink), &open_folder, false)
                    .clicked()
                {
                    app.actions.push(Action::OpenSkinsFolder);
                }
            });
            let choices = app.winamp.choices.clone();
            let generation = app.winamp.choices_generation();
            let listed = app.winamp.choices_known();
            app.winamp.previews.begin(
                ui.ctx(),
                &app.dirs.skin_preview_dir(),
                &choices,
                generation,
                listed,
            );
            let showing = app
                .settings
                .skin
                .as_deref()
                .and_then(|name| choices.iter().position(|choice| choice.name == name));
            if mini_rows[1].matches(&needle, &mini_player) {
                let open = skin_part(
                    ui,
                    &palette,
                    &winamp_title,
                    &gettext(locale, "Skin Museum"),
                    |ui| {
                        let kept: Vec<usize> = (0..choices.len())
                            .filter(|index| choices[*index].kind == SkinKind::Winamp)
                            .collect();
                        let mut cards = vec![Card {
                            key: BUILT_IN,
                            label: "Spotifast",
                        }];
                        cards.extend(kept.iter().map(|index| Card {
                            key: &choices[*index].name,
                            label: choices[*index].label(),
                        }));
                        // With a Windows Media Player skin on, nothing here is.
                        let current = match showing {
                            None => Some(0),
                            Some(index) => {
                                kept.iter().position(|kept| *kept == index).map(|at| at + 1)
                            }
                        };
                        let mut picked = None;
                        widgets::caption_shelf(
                            ui,
                            &palette,
                            "winamp-skins",
                            &gettext(
                                locale,
                                "Choose a Winamp skin. Drop a .wsz file onto either window to add one.",
                            ),
                            |ui| {
                                picked = skin_cards::row(
                                    ui,
                                    &palette,
                                    &mut app.winamp.previews,
                                    &cards,
                                    current,
                                );
                            },
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(gettext(
                                    locale,
                                    "Original skin from Spotifast.",
                                ))
                                .small()
                                .color(palette.secondary),
                            )
                            .wrap(),
                        );
                        if let Some(picked) = picked {
                            app.actions.push(Action::SetSkin(
                                picked
                                    .checked_sub(1)
                                    .map(|at| choices[kept[at]].name.clone()),
                            ));
                        }
                    },
                );
                if open {
                    app.actions
                        .push(Action::OpenUrl("https://skins.webamp.org/".into()));
                }
            }
            if mini_rows[2].matches(&needle, &mini_player) {
                let open = skin_part(
                    ui,
                    &palette,
                    &player_title,
                    &gettext(locale, "Windows Media Player Skins Collection"),
                    |ui| {
                        let kept: Vec<usize> = (0..choices.len())
                            .filter(|index| choices[*index].kind == SkinKind::WindowsMediaPlayer)
                            .collect();
                        ui.add_space(6.0);
                        // What comes with the app is not an installed skin.
                        if kept.iter().all(|index| {
                            crate::skin::SHIPPED.contains(&choices[*index].name.as_str())
                        }) {
                            setting_caption(
                                ui,
                                &palette,
                                &gettext(
                                    locale,
                                    "Installed skins are in {folder}. None of this kind yet.",
                                )
                                .replace("{folder}", &skins_folder.display().to_string()),
                            );
                        }
                        if kept.is_empty() {
                            setting_caption(
                                ui,
                                &palette,
                                &gettext(
                                    locale,
                                    "Choose a Windows Media Player skin. Drop a .wmz file onto either window to add one.",
                                ),
                            );
                        } else {
                            let cards: Vec<Card> = kept
                                .iter()
                                .map(|index| Card {
                                    key: &choices[*index].name,
                                    label: choices[*index].label(),
                                })
                                .collect();
                            let current = showing
                                .and_then(|index| kept.iter().position(|kept| *kept == index));
                            let mut picked = None;
                            widgets::caption_shelf(
                                ui,
                                &palette,
                                "wmp-skins",
                                &gettext(
                                    locale,
                                    "Choose a Windows Media Player skin. Drop a .wmz file onto either window to add one.",
                                ),
                                |ui| {
                                    picked = skin_cards::row(
                                        ui,
                                        &palette,
                                        &mut app.winamp.previews,
                                        &cards,
                                        current,
                                    );
                                },
                            );
                            if let Some(picked) = picked {
                                app.actions.push(Action::SetSkin(Some(
                                    choices[kept[picked]].name.clone(),
                                )));
                            }
                        }
                    },
                );
                if open {
                    app.actions.push(Action::OpenUrl(
                        "https://archive.org/details/windowsmediaplayerskinscollection".into(),
                    ));
                }
            }
            app.winamp.previews.finish();
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[3], |ui| {
                let mut random = app.settings.random_skin;
                if widgets::switch(ui, &palette, &random_skin, &mut random).changed() {
                    app.actions.push(Action::SetRandomSkin(random));
                }
            });
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[4], |ui| {
                let scale = crate::winamp::WinampState::scale(
                    &app.settings,
                    ui.ctx().pixels_per_point(),
                    &app.winamp.skin,
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for candidate in 1..=crate::winamp::MAX_SCALE {
                        let label = format!("{candidate}x");
                        if theme::soft_button(ui, &palette, None, &label, candidate == scale)
                            .clicked()
                            && candidate != scale
                        {
                            app.actions.push(Action::SetSkinScale(candidate as u8));
                        }
                    }
                });
            });
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[5], |ui| {
                ui.add_enabled_ui(app.window_level_supported, |ui| {
                    let mut on_top = app.settings.winamp_on_top && app.window_level_supported;
                    if widgets::switch(ui, &palette, &always_on_top, &mut on_top).changed() {
                        app.actions.push(Action::ToggleWinampOnTop);
                    }
                });
            });
            if app.taskbar_setting_visible() {
                filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[6], |ui| {
                    let mut visible = app.settings.winamp_show_taskbar;
                    let response = widgets::switch(ui, &palette, &show_in_taskbar, &mut visible);
                    if response.changed() {
                        app.actions.push(Action::SetWinampTaskbar(visible));
                    }
                    #[cfg(any(test, feature = "demo"))]
                    if app.demo_windows_controls {
                        let id = egui::Id::new("demo-winamp-taskbar-focus");
                        if !ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false) {
                            response.scroll_to_me(Some(Align::Center));
                            ui.data_mut(|data| data.insert_temp(id, true));
                        }
                    }
                });
            }
        });
    }

    let storage = gettext(locale, "Storage");
    let art_path = app.dirs.art_cache_dir().display().to_string();
    let audio_path = app.dirs.audio_cache_dir().display().to_string();
    let history_file = app
        .user_id()
        .map(|id| app.dirs.account_history_file(id))
        .unwrap_or_else(|| app.dirs.history_file());
    let history_path = history_file.display().to_string();
    let mut storage_rows = [
        RowText::new(
            gettext(locale, "Artwork cache"),
            // Translators: {folder} is the path of a cache folder.
            gettext(locale, "Stores downloaded covers in {folder}. SpotDesk downloads them again as needed after you clear it.").replace("{folder}", &art_path),
        )
        .with_path(art_path),
        RowText::new(
            audio_cache.clone(),
            // Translators: {folder} is the path of a cache folder.
            gettext(locale, "Stored in {folder}").replace("{folder}", &audio_path),
        )
        .with_path(audio_path)
        .when(built_in),
        RowText::new(
            gettext(locale, "Play history"),
            gettext(locale, "SpotDesk keeps a local record of what you play on this device. Clearing it removes that record."),
        )
        .with_path(history_path),
    ];
    if Category::Playback.includes(selected_category, &needle)
        && section_matches(&needle, &storage, &storage_rows)
    {
        any_visible = true;
        app.storage_usage.update(&app.dirs, &history_file, ui.ctx());
        for (row, size) in storage_rows.iter_mut().zip(app.storage_usage.sizes) {
            let size = match size {
                crate::storage::Size::Checking => gettext(locale, "Checking…").into_owned(),
                crate::storage::Size::Bytes(bytes) => crate::storage::format_bytes(bytes),
                crate::storage::Size::Unavailable => gettext(locale, "Unavailable").into_owned(),
            };
            row.title = format!("{} · {size}", row.title).into();
        }
        section(ui, &palette, &storage, |ui| {
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[0], |ui| {
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    &gettext(locale, "Clear artwork cache"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ClearArtCache);
                }
            });
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[1], |ui| {
                let label = if app.clearing_audio_cache {
                    gettext(locale, "Clearing…")
                } else {
                    gettext(locale, "Clear audio")
                };
                if ui
                    .add_enabled_ui(!app.clearing_audio_cache, |ui| {
                        theme::soft_button(ui, &palette, Some(Icon::Trash), &label, false)
                    })
                    .inner
                    .clicked()
                {
                    app.actions.push(Action::ClearAudioCache);
                }
            });
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[2], |ui| {
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    &gettext(locale, "Clear history"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ClearPlayHistory);
                }
            });
        });
    }

    if Category::About.includes(selected_category, &needle)
        && [6, 11]
            .iter()
            .any(|&index| playback_rows[index].matches(&needle, "Updates"))
    {
        any_visible = true;
        section(ui, &palette, "Updates", |ui| {
            filtered_row(ui, &palette, &needle, "Updates", &playback_rows[6], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &update_checks,
                    &mut app.settings.check_for_updates,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, "Updates", &playback_rows[11], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &download_updates,
                    &mut app.settings.download_updates_automatically,
                )
                .changed()
                {
                    changed = true;
                }
            });
        });
    }

    let about = gettext(locale, "About");
    let introduction = gettext(
        locale,
        "SpotDesk is an unofficial, lightweight & customizable Spotify desktop client with no affiliation to Spotify. Browse your library, manage playlists, and make the player your own with themes and mini player skins.",
    );
    let attribution = gettext(
        locale,
        "SpotDesk is an enhanced fork of Spotifast by Carmine Paolino (crmne) and contributors.",
    );
    let made_by = gettext(locale, "Made with ❤️ by Tharuk Renuja.");
    let check_for_updates = gettext(locale, "Check for updates");
    let checking = gettext(locale, "Checking…");
    let source_code = gettext(locale, "Source code");
    let version = concat!("v", env!("CARGO_PKG_VERSION"));
    let about_rows = [
        RowText::new(
            "SpotDesk",
            format!("{version} {introduction} {attribution} {made_by}"),
        ),
        RowText::new(
            format!("{check_for_updates} {checking}"),
            source_code.clone(),
        ),
    ];
    if Category::About.includes(selected_category, &needle)
        && section_matches(&needle, &about, &about_rows)
    {
        any_visible = true;
        section(ui, &palette, &about, |ui| {
            egui::Frame::new()
                .fill(palette.surface)
                .corner_radius(12)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let controls_width = theme::soft_button_width(ui, &check_for_updates)
                        .max(theme::soft_button_width(ui, &checking))
                        + theme::soft_button_width(ui, &source_code)
                        + 2.0 * (palette.style.icon_size * 15.0 / 16.0 + 6.0)
                        + 8.0;
                    let heading = |ui: &mut egui::Ui| {
                        ui.horizontal(|ui| {
                            let (logo, _) =
                                ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                            theme::logo(ui, logo.center(), 40.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                theme::text(ui, "SpotDesk", theme::semibold(15.0), palette.text);
                                theme::text(ui, version, theme::regular(12.0), palette.secondary);
                            });
                        });
                    };
                    let buttons = |ui: &mut egui::Ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let check_label = if app.update_checking {
                            &checking
                        } else {
                            &check_for_updates
                        };
                        if ui
                            .add_enabled_ui(!app.update_checking, |ui| {
                                theme::soft_button(
                                    ui,
                                    &palette,
                                    Some(Icon::Refresh),
                                    check_label,
                                    false,
                                )
                            })
                            .inner
                            .clicked()
                        {
                            app.actions.push(Action::CheckForUpdates);
                        }
                        if theme::soft_button(
                            ui,
                            &palette,
                            Some(Icon::ExternalLink),
                            &source_code,
                            false,
                        )
                        .clicked()
                        {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab(env!("CARGO_PKG_REPOSITORY")));
                        }
                    };
                    if ui.available_width() >= controls_width + 260.0 + 16.0 {
                        egui::Sides::new().shrink_left().show(ui, heading, |ui| {
                            ui.allocate_ui_with_layout(
                                vec2(controls_width, 40.0),
                                Layout::left_to_right(Align::Center),
                                buttons,
                            );
                        });
                    } else {
                        heading(ui);
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(buttons);
                    }
                    ui.add_space(14.0);
                    for text in [&introduction, &attribution] {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text.as_ref())
                                    .font(theme::regular(13.0))
                                    .color(palette.secondary),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                    }
                    // The heart stays red in every theme and colour mode, and takes its
                    // own colour even where the emoji font draws it monochrome.
                    let font = theme::regular(13.0);
                    let plain = egui::TextFormat::simple(font.clone(), palette.secondary);
                    let mut job = egui::text::LayoutJob::default();
                    match heart_parts(&made_by) {
                        Some((before, heart, after)) => {
                            job.append(before, 0.0, plain.clone());
                            job.append(heart, 0.0, egui::TextFormat::simple(font, HEART_RED));
                            job.append(after, 0.0, plain);
                        }
                        None => job.append(made_by.as_ref(), 0.0, plain),
                    }
                    job.wrap = egui::text::TextWrapping::wrap_at_width(ui.available_width());
                    ui.add(egui::Label::new(ui.painter().layout_job(job)));
                });
        });
    }

    if !needle.is_empty() && !any_visible {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            // Translators: {query} is the text typed into the settings search field.
            &gettext(locale, "No settings for “{query}”").replace("{query}", &needle),
            &gettext(locale, "Try fewer words, or check the spelling."),
        );
    }

    ui.data_mut(|data| data.insert_temp(dirty_id, playback_dirty));
    if changed {
        app.actions.push(Action::SettingsChanged);
    }
}

/// The heart in the made-with line, fixed rather than themed.
const HEART_RED: egui::Color32 = egui::Color32::from_rgb(0xe5, 0x39, 0x46);

/// Splits a sentence around a heart so the heart can take its own colour.
fn heart_parts(text: &str) -> Option<(&str, &str, &str)> {
    let start = text.find('\u{2764}')?;
    let mut end = start + '\u{2764}'.len_utf8();
    if text[end..].starts_with('\u{fe0f}') {
        end += '\u{fe0f}'.len_utf8();
    }
    Some((&text[..start], &text[start..end], &text[end..]))
}

/// The choices for starting with the computer, left to right when side by
/// side and top to bottom in a column.
fn start_with_computer_choices(
    locale: crate::i18n::Locale,
) -> [(
    Option<fastframe_autostart::Start>,
    std::borrow::Cow<'static, str>,
); 3] {
    use fastframe_autostart::Start;
    [
        (None, pgettext(locale, "start with your computer", "Off")),
        (Some(Start::Window), gettext(locale, "Open window")),
        (
            Some(Start::Hidden),
            if cfg!(target_os = "macos") {
                gettext(locale, "Start in menu bar")
            } else {
                gettext(locale, "Start in tray")
            },
        ),
    ]
}

/// What the row says under its title: how to finish a registration the
/// system holds for approval, why a start in the tray opens the window
/// while nothing keeps SpotDesk there, or what the choices do.
fn start_with_computer_detail(
    locale: crate::i18n::Locale,
    state: Option<fastframe_autostart::State>,
    choice: Option<fastframe_autostart::Start>,
    keeps_running: bool,
) -> std::borrow::Cow<'static, str> {
    use fastframe_autostart::{Start, State};
    if matches!(state, Some(State::NeedsApproval(_))) && choice.is_some() {
        gettext(
            locale,
            "Allow SpotDesk in System Settings, General, Login Items.",
        )
    } else if choice == Some(Start::Hidden) && !keeps_running {
        if cfg!(target_os = "macos") {
            gettext(
                locale,
                "Turn on Keep playing when closed to start in the menu bar.",
            )
        } else {
            gettext(
                locale,
                "Turn on Keep playing when closed to start in the tray.",
            )
        }
    } else if cfg!(target_os = "macos") {
        gettext(
            locale,
            "Open SpotDesk when you log in, with its window or quietly in the menu bar.",
        )
    } else {
        gettext(
            locale,
            "Open SpotDesk when you log in, with its window or quietly in the tray.",
        )
    }
}

fn start_with_computer_row(
    app: &mut App,
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    current: Option<fastframe_autostart::Start>,
) {
    let choices = start_with_computer_choices(app.locale);
    let gap = 6.0;
    let width = choices
        .iter()
        .map(|(_, label)| theme::soft_button_width(ui, label))
        .sum::<f32>()
        + gap * (choices.len() - 1) as f32;
    filtered_row_sized(ui, palette, needle, section, row, width, |ui| {
        let mut choose =
            |ui: &mut egui::Ui, start: Option<fastframe_autostart::Start>, label: &str| {
                if theme::soft_button(ui, palette, None, label, current == start).clicked()
                    && current != start
                {
                    app.actions.push(Action::SetStartWithComputer(start));
                }
            };
        if ui.available_width() >= width {
            // Laid right to left, so the last choice goes first.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (start, label) in choices.iter().rev() {
                    choose(ui, *start, label);
                }
            });
        } else {
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                ui.spacing_mut().item_spacing.y = gap;
                for (start, label) in &choices {
                    choose(ui, *start, label);
                }
            });
        }
    });
}

/// The interface language: System first, then each language by its own name,
/// so a reader can find theirs whatever language the app is showing.
pub(super) fn language_picker(app: &mut App, ui: &mut egui::Ui, width: f32) {
    let locale = app.locale;
    let system = pgettext(locale, "language", "System");
    let current = app.settings.language;
    let selected = match current {
        LanguageChoice::System => system.clone(),
        LanguageChoice::Locale(chosen) => chosen.native_name().into(),
    };
    let response = egui::ComboBox::from_id_salt("interface_language")
        .selected_text(selected.as_ref())
        .width(width.min(ui.available_width()))
        .truncate()
        // As many languages as a menu holds before it scrolls, not five.
        .height(1000.0)
        .show_ui(ui, |ui| {
            let choices = std::iter::once((LanguageChoice::System, system.clone())).chain(
                crate::i18n::LOCALES
                    .iter()
                    .map(|&each| (LanguageChoice::Locale(each), each.native_name().into())),
            );
            for (choice, label) in choices {
                if ui
                    .selectable_label(current == choice, label.as_ref())
                    .clicked()
                    && current != choice
                {
                    app.actions.push(Action::SetLanguage(choice));
                }
            }
        });
    let name = gettext(locale, "Language");
    response.response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), name.as_ref());
        info.current_text_value = Some(selected.to_string());
        info
    });
}

fn font_option(
    ui: &mut egui::Ui,
    label: &str,
    font: egui::FontId,
    selected: bool,
) -> egui::Response {
    let response = ui.add(
        egui::Button::selectable(selected, "")
            .left_text(egui::RichText::new(label).font(font))
            .min_size(vec2(ui.available_width(), 30.0))
            .truncate(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, label)
    });
    response
}

pub(super) fn font_picker(app: &mut App, ui: &mut egui::Ui, align: Align, width: f32) {
    ui.with_layout(Layout::top_down(align), |ui| {
        ui.set_width(width.max(240.0).min(ui.available_width()));
        let locale = app.locale;
        let selected = if app.palette.style.allow_font_override {
            app.settings
                .interface_font
                .as_deref()
                .unwrap_or("SpotDesk")
                .to_owned()
        } else {
            gettext(locale, "Theme font").into_owned()
        };
        let families = crate::system_fonts::families(ui.ctx());
        let response = egui::ComboBox::from_id_salt("interface-font")
            .selected_text(&selected)
            .width(width.min(ui.available_width()))
            .truncate()
            .height(500.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                ui.set_width(248.0);
                let default_font = egui::FontId::new(
                    theme::regular(13.0).size,
                    egui::FontFamily::Name("spotdesk-default-font".into()),
                );
                if font_option(
                    ui,
                    "SpotDesk",
                    default_font,
                    app.settings.interface_font.is_none(),
                )
                .clicked()
                {
                    app.actions.push(Action::SetInterfaceFont(None));
                    ui.close();
                }
                ui.separator();
                let search_id = egui::Id::new("interface-font-search");
                let previous_search = ui
                    .data(|data| data.get_temp::<String>(search_id))
                    .unwrap_or_default();
                let mut search = previous_search.clone();
                widgets::compact_search_field(
                    ui,
                    &app.palette,
                    locale,
                    search_id,
                    &mut search,
                    &gettext(locale, "Search fonts"),
                    ui.available_width(),
                );
                ui.data_mut(|data| data.insert_temp(search_id, search.clone()));
                ui.add_space(4.0);
                // Keep the ComboBox's outer scroll area the same size as
                // results disappear and return. Only the font list scrolls.
                let list_height = (ui.ctx().content_rect().height() - 130.0).clamp(40.0, 240.0);
                let mut options = egui::ScrollArea::vertical()
                    .id_salt("installed-font-options")
                    .min_scrolled_height(list_height)
                    .max_height(list_height)
                    .auto_shrink([false, false]);
                if search != previous_search {
                    options = options.vertical_scroll_offset(0.0);
                }
                if let Some(families) = families {
                    let needle = search.trim().to_lowercase();
                    let matching: Vec<_> = families
                        .iter()
                        .filter(|family| family.name.to_lowercase().contains(&needle))
                        .collect();
                    if matching.is_empty() {
                        options.show(ui, |ui| {
                            ui.label(gettext(locale, "No matching fonts."));
                        });
                    } else {
                        options.show_rows(ui, 30.0, matching.len(), |ui, rows| {
                            for index in rows {
                                let family = matching[index];
                                let font = app.interface_font.preview_font(ui.ctx(), &family.name);
                                if font_option(ui, &family.name, font, selected == family.name)
                                    .clicked()
                                {
                                    app.actions
                                        .push(Action::SetInterfaceFont(Some(family.name.clone())));
                                    ui.close();
                                }
                            }
                        });
                    }
                } else {
                    options.show(ui, |ui| {
                        ui.spinner();
                        ui.label(gettext(locale, "Finding installed fonts…"));
                    });
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(100));
                }
            });
        response.response.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(
                egui::WidgetType::ComboBox,
                ui.is_enabled(),
                gettext(locale, "Interface font"),
            );
            info.current_text_value = Some(selected.clone());
            info
        });
        if app.interface_font.loading() {
            ui.label(gettext(locale, "Loading font…"));
        } else if app.interface_font.failed {
            ui.colored_label(
                app.palette.secondary,
                gettext(locale, "Font unavailable. Using the default font."),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn storage_paths_are_bounded_without_losing_search_or_tooltip_text() {
        let path = format!("/home/音楽/{}/history.json", "長".repeat(60));
        let row =
            super::RowText::new("History", format!("Stored in {path}")).with_path(path.clone());
        assert_eq!(row.path.as_deref(), Some(path.as_str()));
        assert!(row.description.ends_with("..."));
        assert_eq!(super::short_path(&path).chars().count(), 40);
        assert!(row.matches("history.json", "Storage"));
        assert_eq!(super::short_path("/short/path"), "/short/path");
    }

    use super::{Category, RowText, appearance_category, row_matches, section_matches};

    #[test]
    fn the_heart_is_split_out_of_the_made_with_line() {
        assert_eq!(
            super::heart_parts("Made with ❤️ by Tharuk Renuja."),
            Some(("Made with ", "❤️", " by Tharuk Renuja."))
        );
        assert_eq!(
            super::heart_parts("Made with ❤ by Tharuk Renuja."),
            Some(("Made with ", "❤", " by Tharuk Renuja."))
        );
        assert_eq!(super::heart_parts("Made by Tharuk Renuja."), None);
    }

    /// macOS has a menu bar where Linux and Windows have a tray, and the
    /// start-up choices say so (#1006).
    #[test]
    fn quality_options_follow_account_and_player_capabilities() {
        use crate::model::streaming_quality_options as options;
        use spotcore::AudioQuality::*;
        assert_eq!(options(false), &[Auto, Low, Normal, High]);
        assert_eq!(options(true), &[Auto, Low, Normal, High, VeryHigh]);
        assert!(!options(true).contains(&Lossless));
        assert!(!options(true).contains(&HiRes));
    }

    #[test]
    fn category_filtering_keeps_search_global_and_groups_layout_rows() {
        assert_eq!(
            Category::ALL.map(Category::title),
            [
                "General",
                "Accounts",
                "Appearance",
                "Mini Player",
                "Playback & Storage",
                "Updates & About"
            ]
        );
        for category in Category::ALL {
            for selected in Category::ALL {
                assert_eq!(category.includes(selected, ""), category == selected);
                assert!(category.includes(selected, "zoom"));
            }
        }
        assert_eq!(appearance_category(1), Category::General);
        assert_eq!(appearance_category(3), Category::General);
        assert_eq!(appearance_category(4), Category::General);
        assert_eq!(appearance_category(5), Category::Appearance);
        for index in [6, 7, 16] {
            assert_eq!(appearance_category(index), Category::General);
        }
        assert!(
            RowText::new("Colour mode", "")
                .with_keywords("dark mode")
                .matches("dark mode", "Appearance")
        );
    }

    #[test]
    fn starting_hidden_names_the_menu_bar_on_macos_and_the_tray_elsewhere() {
        use fastframe_autostart::{Start, State};
        let locale = crate::i18n::Locale::English;
        let [_, _, (_, hidden)] = super::start_with_computer_choices(locale);
        let texts = [
            hidden.into_owned(),
            super::start_with_computer_detail(
                locale,
                Some(State::On(Start::Hidden)),
                Some(Start::Hidden),
                false,
            )
            .into_owned(),
        ];
        for text in texts {
            if cfg!(target_os = "macos") {
                assert!(
                    text.contains("menu bar") && !text.contains("tray"),
                    "{text}"
                );
            } else {
                assert!(
                    text.contains("tray") && !text.contains("menu bar"),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn empty_filter_matches_everything() {
        assert!(row_matches(
            "",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(section_matches(
            "",
            "Playback on this computer",
            &[RowText::new("Status", "Spotify")]
        ));
    }

    #[test]
    fn row_matches_title_or_description_case_insensitively() {
        assert!(row_matches(
            "volume",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(row_matches(
            "VOLUME",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(row_matches(
            "quiet",
            "Normalize volume",
            "Keep loud and quiet tracks level"
        ));
        assert!(!row_matches(
            "theme",
            "Normalize volume",
            "Keep loud tracks level"
        ));
    }

    #[test]
    fn section_matches_title_or_any_row() {
        let rows = [
            RowText::new("Normalize volume", "Keep loud and quiet tracks level"),
            RowText::new("Autoplay", "Keep playing similar songs"),
        ];
        assert!(section_matches(
            "playback",
            "Playback on this computer",
            &rows
        ));
        assert!(section_matches(
            "autoplay",
            "Playback on this computer",
            &rows
        ));
        assert!(section_matches("quiet", "Playback on this computer", &rows));
        assert!(!section_matches(
            "theme",
            "Playback on this computer",
            &rows
        ));
    }

    #[test]
    fn the_slider_fill_stops_under_its_handle() {
        let ctx = egui::Context::default();
        let palette = crate::theme::Palette::dark();
        crate::theme::install(&ctx);
        crate::theme::apply(&ctx, &palette);
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let mut style = (**ui.style()).clone();
            super::slider_rail_style(&mut style, &palette);
            // egui paints the accent fill this far past the handle's centre,
            // and the handle's radius is at least this for a slider of the
            // settings' height.
            let overshoot = f32::from(style.visuals.widgets.inactive.corner_radius.nw);
            let handle = style.spacing.interact_size.y / 2.5;
            assert!(overshoot < handle, "{overshoot} >= {handle}");

            super::slider_value_style(&mut style, &palette);
            assert_eq!(
                style.visuals.widgets.inactive.corner_radius,
                egui::CornerRadius::same(14)
            );
        });
        output.textures_delta.clear();
    }

    #[test]
    fn a_setting_slider_draws_its_rail_and_value_box() {
        let ctx = egui::Context::default();
        let palette = crate::theme::Palette::dark();
        crate::theme::install(&ctx);
        crate::theme::apply(&ctx, &palette);
        let mut value = 42u32;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let response =
                super::setting_slider(ui, &palette, &mut value, 2..=300, |s| s, |v| v.suffix(" s"));
            // The rail and the box sit side by side, so together they are
            // wider than the rail alone.
            assert!(response.rect.width() > ui.spacing().slider_width);
        });
        output.textures_delta.clear();
    }
}
