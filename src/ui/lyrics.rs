//! The words of the playing track, in a side panel that follows the song.

use egui::{Align, Color32, Frame, Layout, Margin, Rect, Sense, UiBuilder, pos2, vec2};

use crate::app::App;
use crate::i18n::{gettext, pgettext};
use crate::model::{Action, Loadable};
use crate::theme::{self, Icon};

use super::widgets;

fn non_lyric_audio(app: &App) -> bool {
    app.advertisement_playing()
        || app.now_playing().is_some_and(|now| {
            now.is_ad
                || now.is_episode
                || now.uri.starts_with("spotify:episode:")
                || now.uri.starts_with("spotify:chapter:")
        })
}

fn no_lyrics_heading(app: &App) -> std::borrow::Cow<'static, str> {
    if app.advertisement_playing() {
        gettext(app.locale, "Advertisement")
    } else {
        gettext(app.locale, "No lyrics")
    }
}

fn no_lyrics_detail(app: &App) -> std::borrow::Cow<'static, str> {
    if app.advertisement_playing() {
        return gettext(app.locale, "Lyrics aren’t available during ads.");
    }
    match app.now_playing() {
        Some(now) if now.uri.starts_with("spotify:chapter:") => {
            gettext(app.locale, "Lyrics aren’t available for audiobooks.")
        }
        Some(now) if now.uri.starts_with("spotify:episode:") => {
            gettext(app.locale, "Lyrics aren’t available for podcast episodes.")
        }
        Some(now) if now.is_episode => gettext(
            app.locale,
            "Lyrics aren’t available for podcasts or audiobooks.",
        ),
        _ => gettext(app.locale, "No lyrics found for this track."),
    }
}

fn centered_empty_state(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    icon: Icon,
    title: &str,
    body: &str,
) {
    let height = ui.available_height();
    ui.allocate_ui_with_layout(ui.available_size(), Layout::top_down(Align::Center), |ui| {
        ui.add_space(((height - 110.0) / 2.0).max(0.0));
        theme::icon(ui, icon, 40.0, palette.dim);
        ui.add_space(8.0);
        theme::text(ui, title, theme::semibold(16.0), palette.text);
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(body)
                    .font(theme::regular(13.5))
                    .color(palette.secondary),
            )
            .wrap(),
        );
    });
}

fn centered_loading(ui: &mut egui::Ui, palette: &theme::Palette) {
    let height = ui.available_height();
    ui.allocate_ui_with_layout(ui.available_size(), Layout::top_down(Align::Center), |ui| {
        ui.add_space(((height - 36.0) / 2.0).max(0.0));
        theme::spinner(ui, 36.0, palette.accent);
    });
}

const LINE_SIZE: f32 = 19.0;
const LINE_GAP: f32 = 10.0;

/// How much bigger the line being sung is in full screen.
const SUNG_LINE_GROWTH: f32 = 1.15;

fn show_sung_line(
    ui: &egui::Ui,
    line: Rect,
    force: bool,
    animation: Option<egui::style::ScrollAnimation>,
) {
    // Content-relative geometry stays stable while scrolling, but changes on wrapping or resizing.
    let geometry = [
        line.center().y - ui.min_rect().top(),
        line.height(),
        ui.clip_rect().height(),
        ui.available_width(),
    ];
    let key = ui.id().with("sung-line-geometry");
    let changed = ui.ctx().data_mut(|data| {
        let changed = data.get_temp::<[f32; 4]>(key).is_none_or(|previous| {
            previous
                .iter()
                .zip(geometry)
                .any(|(before, after)| (*before - after).abs() > 0.5)
        });
        data.insert_temp(key, geometry);
        changed
    });
    if !force && !changed {
        return;
    }
    match animation {
        Some(animation) => ui.scroll_to_rect_animation(line, Some(Align::Center), animation),
        None => ui.scroll_to_rect(line, Some(Align::Center)),
    }
}
/// How long a line takes to light up or fade.
const LIGHT_UP_SECONDS: f32 = 0.22;

fn blend(from: egui::Color32, to: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    egui::Color32::from(egui::Rgba::from(from) * (1.0 - t) + egui::Rgba::from(to) * t)
}

pub fn side_panel(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let fit = super::yielding_panel(
        ui.ctx(),
        super::RIGHT_PANEL_ID,
        theme::SIDE_PANEL_MIN_WIDTH..=560.0,
        app.settings.queue_width,
        ui.available_width() - super::topbar::least_width(ui.ctx()),
    );
    let panel = egui::Panel::right(super::RIGHT_PANEL_ID)
        .resizable(true)
        .default_size(app.settings.queue_width)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(12, 12)),
        );
    let open = app.show_lyrics_panel;
    let response = super::animated_panel(ui, panel, super::RIGHT_PANEL_ID, open, |ui| {
        let window_controls = super::window_controls_reservation(
            ui.ctx(),
            app.show_queue_panel,
            app.show_lyrics_panel,
            ui.available_width(),
        );
        ui.add_space(window_controls.lyrics_top);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            theme::text(
                ui,
                gettext(app.locale, "Lyrics"),
                theme::bold(18.0),
                palette.text,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::icon_button(
                    ui,
                    Icon::X,
                    18.0,
                    palette.secondary,
                    palette.text,
                    &gettext(app.locale, "Close"),
                )
                .clicked()
                {
                    app.actions.push(Action::ToggleLyricsPanel);
                }
                if theme::icon_button(
                    ui,
                    Icon::Expand,
                    18.0,
                    palette.secondary,
                    palette.text,
                    &gettext(app.locale, "Full screen lyrics"),
                )
                .clicked()
                {
                    app.actions.push(Action::SetLyricsFullscreen(true));
                }
                let loaded = matches!(&app.lyrics, Loadable::Loaded(Some(_)));
                if loaded
                    && !app.lyrics_following
                    && theme::pill_button(
                        ui,
                        &palette,
                        &pgettext(app.locale, "lyrics", "Follow"),
                        false,
                    )
                    .clicked()
                {
                    app.lyrics_following = true;
                    app.lyrics_line_shown = None;
                }
            });
        });
        ui.add_space(8.0);
        contents(app, ui);
    });
    let Some(response) = response else {
        return;
    };
    let current_width = response.response.rect.width();
    if super::panel_fully_open(ui.ctx(), super::RIGHT_PANEL_ID, open)
        && (app.settings.queue_width - current_width).abs() > 1.0
        && super::panel_width_chosen(ui.ctx(), super::RIGHT_PANEL_ID, &fit)
    {
        app.settings.queue_width = current_width;
        app.actions.push(Action::SettingsChanged);
    }
}

fn contents(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    if non_lyric_audio(app) {
        centered_empty_state(
            ui,
            &palette,
            Icon::Mic,
            &no_lyrics_heading(app),
            &no_lyrics_detail(app),
        );
        return;
    }
    let Some(now) = app.now_playing() else {
        centered_empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(app.locale, "Nothing playing"),
            &gettext(app.locale, "Play a song to see its lyrics."),
        );
        return;
    };
    let lyrics = match &app.lyrics {
        Loadable::NotLoaded | Loadable::Loading => {
            if !app.network_reachable {
                centered_empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(app.locale, "You're offline"),
                    &gettext(
                        app.locale,
                        "SpotDesk will reconnect automatically when your connection returns.",
                    ),
                );
            } else {
                centered_loading(ui, &palette);
            }
            return;
        }
        Loadable::Failed(error) => {
            if !app.network_reachable {
                centered_empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(app.locale, "You're offline"),
                    &gettext(
                        app.locale,
                        "SpotDesk will reconnect automatically when your connection returns.",
                    ),
                );
                return;
            }
            let message = gettext(
                app.locale,
                // Translators: Keep {error} unchanged. It is the original failure detail.
                "Couldn't fetch the lyrics: {error}",
            )
            .replace("{error}", error);
            ui.add_space(8.0);
            theme::text(ui, message, theme::regular(13.0), palette.secondary);
            ui.add_space(8.0);
            if theme::pill_button(ui, &palette, &gettext(app.locale, "Try again"), false).clicked()
            {
                app.request_lyrics();
            }
            return;
        }
        Loadable::Loaded(None) => {
            centered_empty_state(
                ui,
                &palette,
                Icon::Mic,
                &no_lyrics_heading(app),
                &no_lyrics_detail(app),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) if lyrics.instrumental => {
            centered_empty_state(
                ui,
                &palette,
                Icon::Music,
                &gettext(app.locale, "Instrumental"),
                &gettext(app.locale, "This track is instrumental."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) => lyrics.clone(),
    };

    let active = lyrics.active_line(now.position_ms);
    let follow = app.lyrics_following && app.lyrics_line_shown != Some(active);
    // The line being sung is bold and in the accent colour; every other
    // line is quiet, regular text, the same before and after it has been
    // sung. A line takes 220 ms to light up or fade, as in omarchy-lyrics.
    let quiet = palette.text.gamma_multiply(0.45);
    let scroll = crate::autoscroll::show(
        ui,
        egui::ScrollArea::vertical()
            .id_salt("lyrics-scroll")
            .auto_shrink([false, false]),
        egui::Vec2b::new(false, true),
        |ui| {
            // Before the first line there is nothing to highlight, so the
            // panel sits at the top rather than wherever it was left.
            if follow && lyrics.synced && active.is_none() {
                let top = ui.cursor().min;
                ui.scroll_to_rect(
                    egui::Rect::from_min_size(top, egui::vec2(1.0, 1.0)),
                    Some(Align::Min),
                );
            }
            ui.add_space(12.0);
            for (index, line) in lyrics.lines.iter().enumerate() {
                let is_active = active == Some(index);
                let lit = ui.ctx().animate_bool_with_time(
                    egui::Id::new("lyric-line").with(index),
                    is_active,
                    crate::motion::seconds(ui.ctx(), LIGHT_UP_SECONDS),
                );
                let color = blend(quiet, palette.accent, lit);
                let font = if lit > 0.5 {
                    theme::bold(LINE_SIZE)
                } else {
                    theme::regular(LINE_SIZE)
                };
                // A timed line with no words is the band playing on.
                let text = if line.text.is_empty() && lyrics.synced {
                    "\u{266a}"
                } else {
                    line.text.as_str()
                };
                let sense = if lyrics.synced {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let response = if crate::bidi::is_rtl(text) {
                    let galley = crate::bidi::layout(
                        ui.painter(),
                        text,
                        font,
                        color,
                        ui.available_width(),
                        usize::MAX,
                        None,
                    );
                    ui.add(egui::Label::new(galley).sense(sense))
                } else {
                    ui.add(
                        egui::Label::new(egui::RichText::new(text).font(font).color(color))
                            .sense(sense),
                    )
                };
                crate::autoscroll::row(ui, &response);
                let rect = response.rect;
                if lyrics.synced
                    && response.clicked()
                    && let Some(at_ms) = line.at_ms
                {
                    app.actions.push(Action::Seek(at_ms));
                    app.lyrics_following = true;
                }
                if is_active && app.lyrics_following {
                    show_sung_line(ui, rect, follow, None);
                }
                ui.add_space(LINE_GAP);
            }
            // Words without timing can only be followed by the clock: sit
            // at the part of the text the song is probably at.
            if app.lyrics_following && !lyrics.synced && now.duration_ms > 0 {
                let fraction =
                    (f64::from(now.position_ms) / f64::from(now.duration_ms)).clamp(0.0, 1.0);
                let content = ui.min_rect();
                let y = content.top() + content.height() * fraction as f32;
                ui.scroll_to_rect(
                    egui::Rect::from_min_max(
                        egui::pos2(content.left(), y),
                        egui::pos2(content.right(), y + 1.0),
                    ),
                    Some(Align::Center),
                );
            }
            ui.add_space(12.0);
        },
    );
    crate::autoscroll::lyrics(ui, scroll.id);
    // Scrolling by hand means the reader wants to look elsewhere; the
    // Follow button in the header picks the song back up.
    if ui.rect_contains_pointer(scroll.inner_rect)
        && ui.input(|input| input.smooth_scroll_delta.y != 0.0)
    {
        app.lyrics_following = false;
    }
    app.lyrics_line_shown = Some(active);
}

pub fn fullscreen(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(app.palette.window))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            background(app, ui, rect);

            let top = theme::titlebar_inset(ui.ctx()) + 24.0;
            if app.now_playing().is_some()
                && rect.width() >= COVER_BESIDE_MIN_WIDTH
                && fullscreen_body_rect(rect, top).height() >= 420.0
            {
                super::player_bar::fullscreen_corners(app, ui, rect, 48.0);
                with_cover(app, ui, rect, top);
                return;
            }
            let width = fullscreen_content_width(rect.width());
            super::player_bar::fullscreen_corners(app, ui, rect, (rect.width() - width) / 2.0);
            let region = Rect::from_min_max(
                pos2(rect.center().x - width / 2.0, rect.top() + top),
                pos2(rect.center().x + width / 2.0, rect.bottom() - 96.0),
            );
            let mut content = ui.new_child(UiBuilder::new().max_rect(region));
            fullscreen_header(app, &mut content);
            content.add_space(20.0);
            track_heading(app, &mut content);
            content.add_space(8.0);
            let (controls, _) = content.allocate_exact_size(vec2(width, 88.0), Sense::hover());
            super::player_bar::fullscreen_transport(app, &mut content, controls);
            content.add_space(8.0);
            fullscreen_contents(app, &mut content);
        });
}

/// The widest the lyrics get beside the cover, so lines stay easy to read.
const LYRICS_BESIDE_WIDTH: f32 = 640.0;

/// The narrowest window that shows the cover beside the lyrics; narrower
/// ones keep a single column with a small cover in the heading.
const COVER_BESIDE_MIN_WIDTH: f32 = 900.0;

/// Full screen with the cover large: beside the lyrics when there are
/// words to follow, and alone in the middle when there are none, a calm
/// view of what is playing.
struct FullscreenColumns {
    cover: Rect,
    lyrics: Option<Rect>,
    queue: Option<Rect>,
}
fn fullscreen_body_rect(viewport: Rect, top: f32) -> Rect {
    let band = (top + 64.0).max(88.0);
    Rect::from_min_max(
        pos2(viewport.left() + 48.0, viewport.top() + band),
        pos2(viewport.right() - 48.0, viewport.bottom() - band),
    )
}
fn fullscreen_columns(
    viewport: Rect,
    top: f32,
    queue_width: Option<f32>,
    words: bool,
) -> FullscreenColumns {
    let body = fullscreen_body_rect(viewport, top);
    let gap = 32.0;
    let queue_width = queue_width.map(|width| {
        width.clamp(
            super::queue::FULLSCREEN_COLUMN_MIN,
            super::queue::FULLSCREEN_COLUMN_MAX,
        )
    });
    let queue_space = queue_width.map_or(0.0, |width| width + gap);
    let available = body.width() - queue_space;
    let extra = if words { 180.0 } else { 240.0 };
    let side = if words {
        (available * 0.4)
            .max(220.0)
            .min(body.height() - extra)
            .min(520.0)
    } else {
        (body.height() - extra).min(available).min(560.0)
    }
    .max(80.0);
    let lyrics_width = words.then(|| (available - side - gap).clamp(80.0, LYRICS_BESIDE_WIDTH));
    let width = side + lyrics_width.map_or(0.0, |width| width + gap) + queue_space;
    let left = body.center().x - width / 2.0;
    let cover = Rect::from_center_size(
        pos2(left + side / 2.0, body.center().y),
        vec2(side, side + extra),
    );
    let lyrics = lyrics_width.map(|width| {
        Rect::from_min_size(
            pos2(cover.right() + gap, body.top()),
            vec2(width, body.height()),
        )
    });
    let queue = queue_width.map(|width| {
        Rect::from_min_size(
            pos2(
                left + side + lyrics_width.map_or(0.0, |width| width + gap) + gap,
                body.top(),
            ),
            vec2(width, body.height()),
        )
    });
    FullscreenColumns {
        cover,
        lyrics,
        queue,
    }
}

fn with_cover(app: &mut App, ui: &mut egui::Ui, rect: Rect, top: f32) {
    let mut header = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
        pos2(rect.left() + 48.0, rect.top() + top),
        pos2(rect.right() - 48.0, rect.bottom()),
    )));
    fullscreen_header(app, &mut header);
    let words = !non_lyric_audio(app)
        && matches!(&app.lyrics, Loadable::Loaded(Some(lyrics)) if !lyrics.instrumental);
    let columns = fullscreen_columns(
        rect,
        top,
        app.fullscreen_queue_open
            .then_some(app.settings.queue_width),
        words,
    );
    if let Some(queue) = columns.queue {
        let mut queue_ui = ui.new_child(UiBuilder::new().max_rect(queue));
        super::queue::fullscreen_column(app, &mut queue_ui);
    }
    let column = columns.cover;
    big_cover(
        app,
        ui,
        column,
        if words { Align::Min } else { Align::Center },
    );
    if let Some(lyrics) = columns.lyrics {
        let mut content = ui.new_child(UiBuilder::new().max_rect(lyrics));
        fullscreen_contents(app, &mut content);
        return;
    }
    if matches!(app.lyrics, Loadable::NotLoaded | Loadable::Loading) && !non_lyric_audio(app) {
        let rect = Rect::from_center_size(
            pos2(column.center().x, column.bottom() - 28.0),
            vec2(36.0, 36.0),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        theme::spinner(&mut child, 36.0, app.palette.accent);
        return;
    }
    // Why there are no words, quietly, under the song, or that they
    // are still being fetched.
    let (heading, detail) = if non_lyric_audio(app) {
        (no_lyrics_heading(app), no_lyrics_detail(app))
    } else {
        match &app.lyrics {
            Loadable::Loaded(Some(_)) => (
                gettext(app.locale, "Instrumental"),
                gettext(app.locale, "This track is instrumental."),
            ),
            Loadable::Loaded(None) => (no_lyrics_heading(app), no_lyrics_detail(app)),
            Loadable::Failed(error) => (
                gettext(
                    app.locale,
                    // Translators: Keep {error} unchanged. It is the original failure detail.
                    "Couldn't fetch the lyrics: {error}",
                )
                .replace("{error}", error)
                .into(),
                Default::default(),
            ),
            Loadable::NotLoaded | Loadable::Loading => (Default::default(), Default::default()),
        }
    };
    let heading = ui.painter().text(
        pos2(column.center().x, column.bottom() - 56.0),
        egui::Align2::CENTER_TOP,
        heading,
        theme::semibold(13.0),
        Color32::from_gray(200),
    );
    if !non_lyric_audio(app) && matches!(app.lyrics, Loadable::Failed(_)) {
        let retry = Rect::from_center_size(
            pos2(column.center().x, heading.bottom() + 24.0),
            vec2(column.width(), 32.0),
        );
        let mut retry_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(retry)
                .layout(Layout::top_down(Align::Center)),
        );
        let label = gettext(app.locale, "Try again");
        if theme::pill_button(&mut retry_ui, &app.palette, &label, false).clicked() {
            app.actions.push(Action::RetryLyrics);
        }
        return;
    }
    ui.painter().text(
        pos2(column.center().x, heading.bottom() + 4.0),
        egui::Align2::CENTER_TOP,
        detail,
        theme::regular(13.0),
        Color32::from_gray(170),
    );
}

fn cover_transport_rect(column: Rect) -> Rect {
    Rect::from_min_size(
        pos2(column.left(), column.top() + column.width() + 90.0),
        vec2(column.width(), 88.0),
    )
}

/// The playing song's cover filling the top of `column`, with its title and
/// artists beneath, aligned to its left edge or centred.
fn big_cover(app: &mut App, ui: &mut egui::Ui, column: Rect, align: Align) {
    let Some(now) = app.now_playing() else {
        return;
    };
    let side = column.width();
    let cover = Rect::from_min_size(column.min, vec2(side, side));
    let radius = 10.0;
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 18],
            blur: 48,
            spread: 0,
            color: app.palette.shadow,
        }
        .as_shape(cover, radius),
    );
    widgets::playing_cover(
        ui,
        &app.palette,
        app.backend.art(),
        "fullscreen-lyrics",
        now.art_url.as_deref().or(now.art_small.as_deref()),
        cover,
        radius,
    );
    let words = Rect::from_min_max(pos2(column.left(), cover.bottom() + 18.0), column.max);
    let mut text = ui.new_child(
        UiBuilder::new()
            .max_rect(words)
            .layout(Layout::top_down(align)),
    );
    text.spacing_mut().item_spacing.y = 4.0;
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.title)
                .font(theme::semibold(22.0))
                .color(app.palette.text),
        )
        .truncate(),
    );
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.subtitle)
                .font(theme::regular(14.0))
                .color(app.palette.secondary),
        )
        .truncate(),
    );
    let controls = cover_transport_rect(column);
    super::player_bar::fullscreen_transport(app, ui, controls);
}

fn fullscreen_content_width(viewport_width: f32) -> f32 {
    let available = (viewport_width - 48.0).max(0.0);
    (viewport_width * 0.72).clamp(400.0, 960.0).min(available)
}

fn preferred_backdrop_art(small: Option<String>, large: Option<String>) -> Option<String> {
    large.or(small)
}

/// How bright the brightest of the picture may stay behind the words, so a
/// white preset reads like the dimmed art does.
#[cfg(test)]
const BACKDROP_GLOW: f32 = 0.2;
/// The dimming's limits: even a dark preset's sparks stay this far under the
/// white of the words, and a bright one is never lost altogether.
#[cfg(test)]
const BACKDROP_DIM: std::ops::RangeInclusive<f32> = 0.2..=0.32;

/// How much of the picture's brightness to keep, for one this bright.
#[cfg(test)]
fn backdrop_dim(glow: f32) -> f32 {
    (BACKDROP_GLOW / glow.max(0.01)).clamp(*BACKDROP_DIM.start(), *BACKDROP_DIM.end())
}

fn background(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    theme::apply_local(ui, &app.palette);

    let art = app
        .now_playing()
        .and_then(|now| preferred_backdrop_art(now.art_small, now.art_url));
    let painter = ui.painter().with_clip_rect(rect);
    if let Some(texture) = app
        .lyrics_backdrop
        .texture(ui.ctx(), app.backend.art(), art.as_deref())
    {
        painter.image(
            texture.id(),
            rect,
            cover_uv(rect.size(), texture.size_vec2()),
            if app.palette.dark {
                Color32::from_gray(180)
            } else {
                Color32::WHITE
            },
        );
    }
    let veil = if app.palette.dark {
        Color32::from_black_alpha(120)
    } else {
        Color32::from_white_alpha(theme::LYRICS_LIGHT_VEIL_ALPHA)
    };
    painter.rect_filled(rect, 0.0, veil);
    widgets::paint_vertical_gradient(
        ui,
        rect,
        Color32::TRANSPARENT,
        if app.palette.dark {
            Color32::from_black_alpha(95)
        } else {
            Color32::from_white_alpha(45)
        },
    );
}

fn cover_uv(view: egui::Vec2, image: egui::Vec2) -> Rect {
    let ratio = (view.x / view.y.max(1.0)) / (image.x / image.y.max(1.0));
    let size = if ratio > 1.0 {
        vec2(1.0, 1.0 / ratio)
    } else {
        vec2(ratio, 1.0)
    };
    Rect::from_center_size(pos2(0.5, 0.5), size)
}

fn fullscreen_header(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.horizontal(|ui| {
        theme::text(ui, "SpotDesk", theme::bold(18.0), palette.text);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::icon_button(
                ui,
                Icon::Shrink,
                18.0,
                palette.text,
                palette.text,
                &gettext(app.locale, "Leave full screen (Esc)"),
            )
            .clicked()
            {
                app.actions.push(Action::SetLyricsFullscreen(false));
            }
            super::player_bar::queue_control(app, ui);
            let loaded = matches!(&app.lyrics, Loadable::Loaded(Some(_)));
            if loaded
                && !app.lyrics_following
                && theme::pill_button(
                    ui,
                    &palette,
                    &pgettext(app.locale, "lyrics", "Follow"),
                    false,
                )
                .clicked()
            {
                app.actions.push(Action::FollowLyrics);
            }
            super::player_bar::fullscreen_speed(app, ui);
        });
    });
}

fn track_heading(app: &mut App, ui: &mut egui::Ui) {
    if let Some(now) = app.now_playing() {
        ui.horizontal(|ui| {
            let size = 52.0;
            let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
            widgets::playing_cover(
                ui,
                &app.palette,
                app.backend.art(),
                "lyrics-heading",
                app.small_art(&now, size),
                rect,
                4.0,
            );
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.title)
                            .font(theme::semibold(22.0))
                            .color(app.palette.text),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.subtitle)
                            .font(theme::regular(13.0))
                            .color(app.palette.secondary),
                    )
                    .truncate(),
                );
            });
        });
    }
}

fn fullscreen_contents(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    if non_lyric_audio(app) {
        centered_empty_state(
            ui,
            &palette,
            Icon::Mic,
            &no_lyrics_heading(app),
            &no_lyrics_detail(app),
        );
        return;
    }
    let Some(now) = app.now_playing() else {
        centered_empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(app.locale, "Nothing playing"),
            &gettext(app.locale, "Play a song to see its lyrics."),
        );
        return;
    };
    let lyrics = match &app.lyrics {
        Loadable::NotLoaded | Loadable::Loading => {
            centered_loading(ui, &palette);
            return;
        }
        Loadable::Failed(error) => {
            let message = gettext(
                app.locale,
                // Translators: Keep {error} unchanged. It is the original failure detail.
                "Couldn't fetch the lyrics: {error}",
            )
            .replace("{error}", error);
            ui.add_space(8.0);
            theme::text(ui, message, theme::regular(13.0), palette.text);
            ui.add_space(8.0);
            if theme::pill_button(ui, &palette, &gettext(app.locale, "Try again"), false).clicked()
            {
                app.actions.push(Action::RetryLyrics);
            }
            return;
        }
        Loadable::Loaded(None) => {
            centered_empty_state(
                ui,
                &palette,
                Icon::Mic,
                &no_lyrics_heading(app),
                &no_lyrics_detail(app),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) if lyrics.instrumental => {
            centered_empty_state(
                ui,
                &palette,
                Icon::Music,
                &gettext(app.locale, "Instrumental"),
                &gettext(app.locale, "This track is instrumental."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) => lyrics.clone(),
    };

    let cache_id = egui::Id::new("fullscreen-quiet-lyrics");
    let mut quiet_cache = ui
        .data_mut(|data| data.remove_temp::<QuietLyrics>(cache_id))
        .unwrap_or_default();
    let changed_track = quiet_cache.track != now.uri;
    if changed_track {
        quiet_cache.track = now.uri.clone();
        quiet_cache.lines.clear();
    }
    quiet_cache.lines.resize(lyrics.lines.len(), None);
    let active = lyrics.active_line(now.position_ms);
    // A Follow click resets the remembered line after drawing. Other frames
    // record the shown line before any line-click action restores following.
    if !app
        .actions
        .iter()
        .any(|action| matches!(action, Action::FollowLyrics))
    {
        app.actions.push(Action::LyricsLineShown(active));
    }
    let viewport = ui.available_rect_before_wrap();
    let manual_scroll = ui.rect_contains_pointer(viewport)
        && ui.input(|input| {
            input.smooth_scroll_delta.y != 0.0
                || (input.pointer.primary_down() && input.pointer.delta().y != 0.0)
        });
    let following = app.lyrics_following && !manual_scroll;
    let follow = following && app.lyrics_line_shown != Some(active);
    let animation = crate::motion::scroll(ui.ctx(), 0.45);
    let size = (ui.available_width() * 0.046).clamp(28.0, 42.0);
    // Each line wraps
    // for its full size all along, so growing can't rewrap its words.
    // A line takes 300 ms to light up or fade.
    // A moving picture asks more of the quiet lines than a still one.
    let quiet = palette.text.gamma_multiply(0.42);
    let accent = app.fullscreen_lyrics_accent();
    ui.spacing_mut().scroll.fade.strength = 0.0;
    egui::ScrollArea::vertical()
        .id_salt(("fullscreen-lyrics-scroll", &now.uri))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Before the first line there is nothing to highlight, so the
            // panel sits at the top rather than wherever it was left.
            if follow && lyrics.synced && active.is_none() {
                let top = ui.cursor().min;
                ui.scroll_to_rect_animation(
                    egui::Rect::from_min_size(top, egui::vec2(1.0, 1.0)),
                    Some(Align::Min),
                    animation,
                );
            }
            let (padding, below) = (12.0_f32, 12.0_f32);
            ui.add_space(padding);
            for (index, line) in lyrics.lines.iter().enumerate() {
                let is_active = active == Some(index);
                let lit = ui.ctx().animate_bool_with_time(
                    egui::Id::new("lyric-line").with(("fullscreen", index)),
                    is_active,
                    if changed_track {
                        0.0
                    } else {
                        crate::motion::seconds(ui.ctx(), 0.3)
                    },
                );
                let color = if lyrics.synced {
                    blend(quiet, accent, lit)
                } else {
                    palette.text
                };
                let grown = if lyrics.synced {
                    1.0 + (SUNG_LINE_GROWTH - 1.0) * lit
                } else {
                    1.0
                };
                // A timed line with no words is the band playing on.
                let text = if line.text.is_empty() && lyrics.synced {
                    "\u{266a}"
                } else {
                    line.text.as_str()
                };
                // Untimed words have nowhere to jump to, but a click on them
                // is still on a line, so it must not reach the backdrop.
                let sense = Sense::click();
                let galley = fullscreen_line_galley(
                    ui.painter(),
                    text,
                    size,
                    color,
                    ui.available_width(),
                    grown,
                    &mut quiet_cache.lines[index],
                );
                let center = ui.cursor().top() + galley.size().y * 0.5;
                let edge = ((center - viewport.top()).min(viewport.bottom() - center)
                    / (size * 2.0))
                    .clamp(0.0, 1.0);
                let response = ui
                    .scope(|ui| {
                        ui.multiply_opacity(edge * edge * (3.0 - 2.0 * edge));
                        ui.add(egui::Label::new(galley).sense(sense))
                    })
                    .inner;
                let rect = response.rect;
                if lyrics.synced
                    && response.clicked()
                    && let Some(at_ms) = line.at_ms
                {
                    app.actions.push(Action::Seek(at_ms));
                    app.actions.push(Action::FollowLyrics);
                }
                if is_active && following {
                    show_sung_line(ui, rect, follow, Some(animation));
                }
                ui.add_space(27.0);
            }
            // Words without timing can only be followed by the clock: sit
            // at the part of the text the song is probably at.
            if following && !lyrics.synced && now.duration_ms > 0 {
                let fraction =
                    (f64::from(now.position_ms) / f64::from(now.duration_ms)).clamp(0.0, 1.0);
                let content = ui.min_rect();
                let y = content.top() + content.height() * fraction as f32;
                ui.scroll_to_rect_animation(
                    egui::Rect::from_min_max(
                        egui::pos2(content.left(), y),
                        egui::pos2(content.right(), y + 1.0),
                    ),
                    Some(Align::Center),
                    animation,
                );
            }
            ui.add_space(below);
        });
    ui.data_mut(|data| data.insert_temp(cache_id, quiet_cache));
    // Scrolling by hand means the reader wants to look elsewhere; the
    // Follow button in the header picks the song back up.
    if manual_scroll && app.lyrics_following {
        app.actions.push(Action::PauseLyricsFollow);
    }
    if now.playing
        && lyrics.synced
        && let Some(next) = lyrics
            .lines
            .iter()
            .filter_map(|line| line.at_ms)
            .find(|at| *at > now.position_ms)
    {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(u64::from(
                next - now.position_ms,
            )));
    }
}

pub(crate) fn clear_fullscreen_layout(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<QuietLyrics>(egui::Id::new("fullscreen-quiet-lyrics")));
}

type QuietLine = Option<(std::sync::Arc<egui::Galley>, std::sync::Arc<egui::Galley>)>;

#[derive(Clone, Default)]
struct QuietLyrics {
    track: String,
    lines: Vec<QuietLine>,
}

fn fullscreen_line_galley(
    painter: &egui::Painter,
    text: &str,
    size: f32,
    color: Color32,
    width: f32,
    growth: f32,
    quiet: &mut QuietLine,
) -> std::sync::Arc<egui::Galley> {
    // Rasterize once at full size; animation scales the mesh, not the font cache key.
    let galley = crate::bidi::layout(
        painter,
        text,
        theme::bold(size * SUNG_LINE_GROWTH),
        color,
        width,
        usize::MAX,
        None,
    );
    if growth == SUNG_LINE_GROWTH {
        return galley;
    }
    if growth == 1.0
        && let Some((source, scaled)) = quiet
        && std::sync::Arc::ptr_eq(source, &galley)
    {
        return scaled.clone();
    }
    let source = galley.clone();
    let mut shape = egui::epaint::TextShape::new(egui::Pos2::ZERO, galley, color);
    shape.transform(egui::emath::TSTransform::from_scaling(
        growth / SUNG_LINE_GROWTH,
    ));
    if growth == 1.0 {
        *quiet = Some((source, shape.galley.clone()));
    }
    shape.galley
}

#[cfg(test)]
mod tests {
    #[test]
    fn fullscreen_growth_reuses_font_atlas_and_scales_line_bounds() {
        let ctx = egui::Context::default();
        crate::theme::set_interface_font(&ctx, None);
        let mut initial_atlas = None;
        for frame in 0..400 {
            let input = egui::RawInput {
                time: Some(frame as f64 / 60.0),
                max_texture_side: Some(2048),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let mut quiet = None;
                let first = super::fullscreen_line_galley(
                    ui.painter(),
                    "Quiet",
                    42.0,
                    egui::Color32::WHITE,
                    240.0,
                    1.0,
                    &mut quiet,
                );
                let second = super::fullscreen_line_galley(
                    ui.painter(),
                    "Quiet",
                    42.0,
                    egui::Color32::WHITE,
                    240.0,
                    1.0,
                    &mut quiet,
                );
                assert!(std::sync::Arc::ptr_eq(&first, &second));
                for text in ["A lyric that wraps across several words", "مرحبا بالعالم"]
                {
                    let growth = 1.0 + 0.15 * frame as f32 / 399.0;
                    let line = super::fullscreen_line_galley(
                        ui.painter(),
                        text,
                        42.0,
                        egui::Color32::WHITE,
                        240.0,
                        growth,
                        &mut None,
                    );
                    let full = super::fullscreen_line_galley(
                        ui.painter(),
                        text,
                        42.0,
                        egui::Color32::WHITE,
                        240.0,
                        super::SUNG_LINE_GROWTH,
                        &mut None,
                    );
                    assert_eq!(line.rows.len(), full.rows.len());
                    assert!(
                        (line.size().y - full.size().y * growth / super::SUNG_LINE_GROWTH).abs()
                            < 0.01
                    );
                    ui.add(egui::Label::new(line).sense(egui::Sense::click()));
                }
            });
            output.textures_delta.clear();
            let atlas = ctx.fonts(|fonts| fonts.font_image_size());
            if frame == 2 {
                initial_atlas = Some(atlas);
            } else if frame > 2 {
                assert_eq!(
                    Some(atlas),
                    initial_atlas,
                    "animation must not allocate new glyphs"
                );
            }
        }
    }

    #[test]
    fn fullscreen_columns_have_balanced_margins_and_tight_gutters() {
        for size in [
            egui::vec2(900.0, 600.0),
            egui::vec2(1280.0, 720.0),
            egui::vec2(1920.0, 1080.0),
        ] {
            let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for queue_width in [None, Some(300.0), Some(380.0)] {
                for words in [false, true] {
                    let columns = super::fullscreen_columns(viewport, 24.0, queue_width, words);
                    let mut last = columns.cover;
                    assert_eq!(last.center().y, viewport.center().y);
                    for column in [columns.lyrics, columns.queue].into_iter().flatten() {
                        assert!((column.left() - last.right() - 32.0).abs() < 0.01);
                        assert_eq!(column.center().y, viewport.center().y);
                        assert!(viewport.contains_rect(column));
                        last = column;
                    }
                    assert!(
                        (columns.cover.left() - (viewport.right() - last.right())).abs() < 0.01
                    );
                    assert!(viewport.contains_rect(columns.cover));
                    let body = super::fullscreen_body_rect(viewport, 24.0);
                    assert_eq!(body.top(), viewport.bottom() - body.bottom());
                }
            }
        }
    }

    #[test]
    fn fullscreen_transport_is_centered_below_the_cover_and_metadata() {
        for side in [166.0, 320.0, 520.0] {
            let column =
                egui::Rect::from_min_size(egui::pos2(48.0, 120.0), egui::vec2(side, side + 180.0));
            let controls = super::cover_transport_rect(column);
            assert_eq!(controls.center().x, column.center().x);
            assert_eq!(controls.top(), column.top() + side + 90.0);
            assert!(column.contains_rect(controls));
        }
    }

    use super::{fullscreen_content_width, preferred_backdrop_art};

    #[test]
    fn active_lines_follow_with_natural_start_and_end_bounds() {
        for active in [0, 4, 8] {
            let ctx = egui::Context::default();
            let mut centers = (0.0_f32, 0.0_f32);
            for frame in 0..5 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(400.0, 300.0),
                        )),
                        time: Some(f64::from(frame) / 60.0),
                        ..Default::default()
                    },
                    |ui| {
                        let mut line_center = 0.0;
                        let scroll = egui::ScrollArea::vertical().animated(false).show(ui, |ui| {
                            let padding = 12.0;
                            ui.add_space(padding);
                            for index in 0..9 {
                                // A wrapped active line has a different height from its neighbors.
                                let height = if index == active { 54.0 } else { 24.0 };
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(200.0, height),
                                    egui::Sense::hover(),
                                );
                                if index == active {
                                    super::show_sung_line(ui, rect, frame == 0, None);
                                    line_center = rect.center().y;
                                }
                                ui.add_space(10.0);
                            }
                            ui.add_space(padding);
                        });
                        centers = (line_center, scroll.inner_rect.center().y);
                    },
                );
                output.textures_delta.clear();
            }
            match active {
                0 => assert!(centers.0 < centers.1, "first line stays near the top"),
                8 => assert!(centers.0 > centers.1, "last line stays near the bottom"),
                _ => assert!(
                    (centers.0 - centers.1).abs() < 1.5,
                    "middle line is centered: {centers:?}"
                ),
            }
        }
    }

    #[test]
    fn fullscreen_backdrop_prefers_large_art_with_small_art_as_fallback() {
        let small = "small".to_string();
        let large = "large".to_string();
        assert_eq!(
            preferred_backdrop_art(Some(small.clone()), Some(large.clone())),
            Some(large.clone())
        );
        assert_eq!(
            preferred_backdrop_art(Some(small.clone()), None),
            Some(small)
        );
        assert_eq!(
            preferred_backdrop_art(None, Some(large.clone())),
            Some(large)
        );
        assert_eq!(preferred_backdrop_art(None, None), None);
    }

    #[test]
    fn fullscreen_content_width_never_inverts_a_narrow_viewport() {
        for viewport_width in [0.0, 24.0, 47.0, 48.0, 64.0, 760.0, 2_000.0] {
            let width = fullscreen_content_width(viewport_width);
            assert!(width >= 0.0);
            assert!(width <= (viewport_width - 48.0).max(0.0));
        }
        assert_eq!(fullscreen_content_width(47.0), 0.0);
        assert_eq!(fullscreen_content_width(2_000.0), 960.0);
    }

    /// A white picture ends up as dark as the dimmed art, and full white
    /// words on it above WCAG's 7:1.
    #[test]
    fn white_is_dimmed_until_the_words_read_on_it() {
        let dim = super::backdrop_dim(1.0);
        let linear = |value: f32| ((value + 0.055) / 1.055).powf(2.4);
        let contrast = 1.05 / (linear(dim) + 0.05);
        assert!(contrast >= 7.0, "{contrast}");
    }

    #[test]
    fn a_dark_picture_is_dimmed_less_but_never_left_alone() {
        assert!(super::backdrop_dim(0.1) > super::backdrop_dim(1.0));
        assert!(super::backdrop_dim(0.0) <= 0.32);
    }
}
