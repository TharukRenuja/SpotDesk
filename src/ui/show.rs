//! Podcast pages and episode rows.

use std::sync::Arc;

use egui::{CornerRadius, Layout, Rect, Sense, UiBuilder, Vec2, pos2, vec2};

use crate::api::models::{Episode, PlayableItem, Show, pick_image};
use crate::app::App;
use crate::i18n::{gettext, ngettext};
use crate::model::{Action, Loadable, Page, RowContext};
use crate::theme::{self, Icon};
use crate::util;

use super::collection::{Hero, HeroArt, hero, hero_images};
use super::widgets;

pub fn episode_row_height(ui: &egui::Ui) -> f32 {
    let title = ui.fonts_mut(|fonts| fonts.row_height(&theme::semibold(15.0)));
    let body = ui.fonts_mut(|fonts| fonts.row_height(&theme::regular(12.5)));
    // Padding, title, byline, two description lines, and a separate control row.
    (24.0 + title + 4.0 + body + 8.0 + body * 2.0 + 12.0 + 32.0).max(152.0)
}
/// The cover of an episode row.
const EPISODE_ART: f32 = 96.0;

pub fn show(app: &mut App, ui: &mut egui::Ui, id: &str) {
    if !app.show_pages.contains_key(id) {
        app.ensure_loaded(Page::Show(id.to_string()));
    }
    let Some(page) = app.show_pages.remove(id) else {
        return;
    };
    let preview = super::loading_preview(ui.ctx(), id, &page.show, || app.known_show(id).cloned());
    let palette = app.palette;
    let locale = app.locale;
    if page
        .show
        .get()
        .is_some_and(|show| !app.show_available(show))
    {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(locale, "Content unavailable"),
            &gettext(
                locale,
                "Spotify does not offer this content for this account.",
            ),
        );
        app.show_pages.insert(id.to_owned(), page);
        return;
    }
    match &page.show {
        Loadable::Loaded(show) => {
            show_hero(app, ui, show, preview.as_deref());
            show_actions(app, ui, show, page.episodes.items.first());
            if !show.description.is_empty() {
                theme::section_title(ui, &palette, &gettext(locale, "About"));
                ui.add_space(4.0);
                let description = util::strip_html(&show.description);
                let galley = crate::bidi::layout(
                    ui.painter(),
                    &description,
                    theme::regular(13.5),
                    palette.secondary,
                    ui.available_width(),
                    usize::MAX,
                    None,
                );
                ui.add(egui::Label::new(galley));
                ui.add_space(16.0);
            }
            theme::section_title(
                ui,
                &palette,
                &if show.is_audiobook {
                    gettext(locale, "Chapters")
                } else {
                    gettext(locale, "All episodes")
                },
            );
            ui.add_space(6.0);
            let episodes = page.episodes.items.clone();
            let show_image = pick_image(&show.images, app.art_px(EPISODE_ART)).map(str::to_string);
            if episodes.is_empty() && !app.network_reachable {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(locale, "You're offline"),
                    &gettext(
                        locale,
                        "SpotDesk will reconnect automatically when your connection returns.",
                    ),
                );
            } else {
                let render_episodes = |ui: &mut egui::Ui, app: &mut App| {
                    let row_height = episode_row_height(ui);
                    widgets::virtual_rows(ui, episodes.len(), row_height, |ui, index| {
                        episode_row(app, ui, &episodes[index], show_image.as_deref());
                    });
                };
                if !app.network_reachable {
                    ui.add_enabled_ui(false, |ui| {
                        ui.multiply_opacity(0.55);
                        render_episodes(ui, app);
                    });
                } else {
                    render_episodes(ui, app);
                }
                if page.episodes.loading {
                    widgets::loading_row(ui, &palette, app.locale);
                }
                if let Some(error) = &page.episodes.error {
                    let error = error.clone();
                    widgets::error_row(ui, app, &error, Some(Page::Show(id.to_string())));
                }
                widgets::load_more_when_near_end(
                    ui,
                    app,
                    Page::Show(id.to_string()),
                    page.episodes.can_load_more(),
                );
            }
        }
        Loadable::Loading | Loadable::NotLoaded => {
            if let Some(show) = &preview {
                show_hero(app, ui, show, None);
            } else {
                ui.add_space(40.0);
            }
            if !app.network_reachable {
                widgets::empty_state(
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
                if let Some(show) = &preview {
                    ui.add_enabled_ui(false, |ui| {
                        show_actions(app, ui, show, None);
                    });
                }
                widgets::skeleton_rows(ui, &palette, app.locale, 6);
            }
        }
        Loadable::Failed(error) => {
            let error = error.clone();
            if let Some(show) = &preview {
                show_hero(app, ui, show, None);
            } else {
                ui.add_space(40.0);
            }
            if !app.network_reachable {
                widgets::empty_state(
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
                if let Some(show) = &preview {
                    ui.add_enabled_ui(false, |ui| {
                        show_actions(app, ui, show, None);
                    });
                }
                widgets::error_row(ui, app, &error, Some(Page::Show(id.to_string())));
            }
        }
    }
    app.show_pages.insert(id.to_string(), page);
}

fn show_hero(app: &mut App, ui: &mut egui::Ui, show: &Show, preview: Option<&Show>) {
    let locale = app.locale;
    let mut byline = vec![(show.publisher.clone(), None)];
    if let Some(total) = show.total_episodes {
        byline.push((
            if show.is_audiobook {
                ngettext(locale, "{count} chapter", "{count} chapters", total)
            } else {
                ngettext(locale, "{count} episode", "{count} episodes", total)
            }
            .replace("{count}", &total.to_string()),
            None,
        ));
    }
    let images = hero_images(
        &show.images,
        preview.map(|show| show.images.as_slice()),
        false,
        HeroArt::of(app),
    );
    hero(
        app,
        ui,
        Hero {
            images,
            liked: false,
            kind: if show.is_audiobook {
                gettext(locale, "Audiobook")
            } else {
                gettext(locale, "Podcast")
            },
            title: &show.name,
            description: None,
            byline,
            byline_tooltip: None,
            avatar: None,
            round: false,
        },
    );
}

fn show_actions(app: &mut App, ui: &mut egui::Ui, show: &Show, latest: Option<&Episode>) {
    let palette = app.palette;
    let locale = app.locale;
    let saved = app.is_saved(&show.uri).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        if let Some(latest) = latest {
            if app.play_pending(&latest.uri) {
                theme::circle_spinner(
                    ui,
                    56.0,
                    palette.primary(),
                    palette.on_primary(),
                    &gettext(locale, "Starting…"),
                );
            } else if ui
                .add_enabled_ui(app.can_play_from(None), |ui| {
                    theme::circle_button(
                        ui,
                        Icon::PlayFilled,
                        56.0,
                        palette.primary(),
                        palette.primary_hover(),
                        palette.on_primary(),
                        &gettext(locale, "Play latest episode"),
                    )
                })
                .inner
                .clicked()
            {
                app.actions.push(Action::PlayEpisode {
                    uri: latest.uri.clone(),
                    resume_ms: latest.resume_ms(),
                });
            }
        }
        let (icon, color, tooltip) = if saved {
            (
                Icon::CircleCheck,
                palette.accent,
                gettext(locale, "Remove from Your Library"),
            )
        } else {
            (
                Icon::CirclePlus,
                palette.secondary,
                gettext(locale, "Follow podcast"),
            )
        };
        if theme::icon_button(ui, icon, 26.0, color, palette.text, &tooltip).clicked() {
            app.actions.push(Action::ToggleSaved(show.uri.clone()));
        }
        widgets::collection_shortcuts(ui, app, &show.uri);
    });
    ui.add_space(16.0);
}

/// One episode with its description, date, length, and progress.
pub fn episode_row(
    app: &mut App,
    ui: &mut egui::Ui,
    episode: &Episode,
    fallback_image: Option<&str>,
) {
    episode_row_context(app, ui, episode, fallback_image, None, None, None);
}

pub fn episode_row_context(
    app: &mut App,
    ui: &mut egui::Ui,
    episode: &Episode,
    fallback_image: Option<&str>,
    context: Option<&RowContext>,
    index: Option<usize>,
    position: Option<u32>,
) {
    let palette = app.palette;
    let locale = app.locale;
    let row_height = episode_row_height(ui);
    let title_height = ui.fonts_mut(|fonts| fonts.row_height(&theme::semibold(15.0)));
    let body_height = ui.fonts_mut(|fonts| fonts.row_height(&theme::regular(12.5)));
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), row_height), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let hovered = ui.rect_contains_pointer(rect);
    if hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            palette
                .surface_hover
                .gamma_multiply(if palette.dark { 0.7 } else { 1.0 }),
        );
    }
    let inner = rect.shrink2(vec2(12.0, 12.0));
    let cover_rect = Rect::from_min_size(inner.min, Vec2::splat(EPISODE_ART));
    let image = pick_image(&episode.images, app.art_px(EPISODE_ART)).or(fallback_image);
    widgets::paint_cover(
        ui,
        &palette,
        image,
        cover_rect,
        6.0,
        Icon::Mic,
        Some(app.backend.art()),
    );
    let text_left = cover_rect.right() + 16.0;
    let text_rect = Rect::from_min_max(
        pos2(text_left, inner.top()),
        pos2(inner.right() - 40.0, inner.bottom()),
    );
    let painter = ui.painter().with_clip_rect(text_rect);
    let now_playing = app.now_playing();
    let is_current = now_playing
        .as_ref()
        .is_some_and(|now| now.uri == episode.uri);
    let title_color = if is_current {
        palette.accent
    } else {
        palette.text
    };
    crate::bidi::paint_line(
        &painter,
        text_left,
        text_rect.right(),
        text_rect.top() + title_height / 2.0,
        &episode.name,
        theme::semibold(15.0),
        title_color,
    );
    let has_show = episode
        .show
        .as_ref()
        .is_some_and(|show| !show.name.is_empty());
    if let Some(show) = episode.show.as_ref().filter(|show| !show.name.is_empty()) {
        crate::bidi::paint_line(
            &painter,
            text_left,
            text_rect.right(),
            text_rect.top() + title_height + 4.0 + body_height / 2.0,
            &format!(
                "{} • {}",
                if show.is_audiobook && episode.uri == show.uri {
                    gettext(locale, "Audiobook")
                } else if show.is_audiobook {
                    gettext(locale, "Chapter")
                } else {
                    gettext(locale, "Episode")
                },
                if show.is_audiobook && !show.publisher.is_empty() {
                    &show.publisher
                } else {
                    &show.name
                }
            ),
            theme::regular(12.5),
            palette.secondary,
        );
    }
    if let Some(show) = episode.show.as_ref().filter(|show| !show.id.is_empty()) {
        let show_rect = Rect::from_min_size(
            pos2(text_left, text_rect.top() + title_height + 4.0),
            vec2(text_rect.width(), body_height),
        );
        let show_link = ui.interact(show_rect, response.id.with("show"), Sense::click());
        show_link.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &show.name)
        });
        theme::focus_ring(ui, &show_link);
        if show_link
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            app.actions
                .push(Action::Open(Page::Show(if show.is_audiobook {
                    show.uri.clone()
                } else {
                    show.id.clone()
                })));
        }
    }
    let description = util::strip_html(&episode.description);
    let description_galley = crate::bidi::layout(
        ui.painter(),
        &description,
        theme::regular(12.5),
        palette.secondary,
        text_rect.width(),
        2,
        None,
    );
    let description_rect = Rect::from_min_size(
        pos2(
            text_left,
            text_rect.top() + title_height + if has_show { 4.0 + body_height } else { 0.0 } + 8.0,
        ),
        vec2(text_rect.width(), body_height * 2.0),
    );
    ui.painter().with_clip_rect(description_rect).galley(
        crate::bidi::galley_pos(description_rect, &description_galley),
        description_galley,
        palette.secondary,
    );

    // Footer: play, date, duration, progress.
    let footer_y = inner.bottom() - 16.0;
    let button = Rect::from_center_size(pos2(text_left + 16.0, footer_y), Vec2::splat(32.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(button)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    let playing_here = is_current && now_playing.as_ref().is_some_and(|now| now.playing);
    let icon = if playing_here {
        Icon::PauseFilled
    } else {
        Icon::PlayFilled
    };
    if app.play_pending(&episode.uri) {
        theme::circle_spinner(
            &mut child,
            32.0,
            palette.text,
            palette.window,
            &gettext(locale, "Starting…"),
        );
    } else if child
        .add_enabled_ui(app.can_play_from(None), |ui| {
            theme::circle_button(
                ui,
                icon,
                32.0,
                palette.text,
                if palette.dark {
                    palette.on_image()
                } else {
                    palette.text
                },
                palette.window,
                &gettext(locale, "Play"),
            )
        })
        .inner
        .clicked()
    {
        if is_current {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayEpisode {
                uri: episode.uri.clone(),
                resume_ms: episode.resume_ms(),
            });
        }
    }
    let mut meta = Vec::new();
    if let Some(date) = &episode.release_date {
        meta.push(util::format_date(app.locale, date));
    }
    let resume = episode.resume_point.as_ref();
    let remaining = resume
        .filter(|resume| {
            episode.duration_ms > 0 && !resume.fully_played && resume.resume_position_ms > 0
        })
        .map(|resume| {
            episode
                .duration_ms
                .saturating_sub(resume.resume_position_ms)
        });
    match remaining {
        Some(left) => meta.push(
            // Translators: {duration} is the time left in an episode, such as "12 min".
            gettext(locale, "{duration} left")
                .replace("{duration}", &util::format_episode_ms(app.locale, left)),
        ),
        None if episode.duration_ms > 0 => {
            meta.push(util::format_episode_ms(app.locale, episode.duration_ms))
        }
        None => meta.push(gettext(locale, "Duration unavailable").into_owned()),
    }
    let meta_text = meta.join(" • ");
    let meta_galley =
        ui.painter()
            .layout_no_wrap(meta_text, theme::regular(12.5), palette.secondary);
    let meta_pos = pos2(button.right() + 12.0, footer_y - meta_galley.size().y / 2.0);
    ui.painter()
        .galley(meta_pos, meta_galley.clone(), palette.secondary);
    let mut x = meta_pos.x + meta_galley.size().x + 10.0;
    if let Some(resume) = resume {
        if resume.fully_played {
            let check = Rect::from_center_size(pos2(x + 8.0, footer_y), Vec2::splat(14.0));
            Icon::CircleCheck
                .image(palette.accent, 14.0)
                .paint_at(ui, check);
            ui.painter().text(
                pos2(x + 20.0, footer_y),
                egui::Align2::LEFT_CENTER,
                gettext(locale, "Played"),
                theme::regular(12.0),
                palette.secondary,
            );
        } else if resume.resume_position_ms > 0 && episode.duration_ms > 0 {
            let bar = Rect::from_min_size(pos2(x, footer_y - 2.0), vec2(72.0, 4.0));
            ui.painter().rect_filled(bar, 2.0, palette.surface_active);
            let fraction = resume.resume_position_ms as f32 / episode.duration_ms as f32;
            let filled =
                Rect::from_min_size(bar.min, vec2(bar.width() * fraction.clamp(0.0, 1.0), 4.0));
            ui.painter().rect_filled(filled, 2.0, palette.accent);
            x += 80.0;
        }
    }
    let _ = x;
    // More menu.
    let more_rect = Rect::from_center_size(pos2(inner.right() - 16.0, footer_y), Vec2::splat(32.0));
    let mut more_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(more_rect)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    let more = theme::icon_button(
        &mut more_ui,
        Icon::Ellipsis,
        18.0,
        palette.secondary,
        palette.text,
        &gettext(locale, "More"),
    );
    let item = PlayableItem::Episode(episode.clone());
    egui::Popup::menu(&more)
        .frame(widgets::menu_frame(&palette))
        .show(|ui| widgets::item_menu_at(ui, app, &item, context, index, position));
    egui::Popup::context_menu(&response)
        .frame(widgets::menu_frame(&palette))
        .show(|ui| widgets::item_menu_at(ui, app, &item, context, index, position));
    if response.double_clicked() {
        app.actions.push(Action::PlayEpisode {
            uri: episode.uri.clone(),
            resume_ms: episode.resume_ms(),
        });
    }
    let _ = RowContext::Uris(Arc::from([]));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app() -> App {
        let root = std::env::temp_dir().join(format!(
            "spotifast-show-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            crate::settings::Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        )
    }

    #[test]
    fn episode_descriptions_stay_above_controls_at_larger_font_sizes() {
        for scale in [1.0, 1.5, 2.0] {
            for width in [420.0, 760.0] {
                let ctx = egui::Context::default();
                theme::install(&ctx);
                let mut app = test_app();
                app.palette.style.font_scale = scale;
                theme::apply(&ctx, &app.palette);
                let episode = Episode {
                    uri: "spotify:episode:spacing".into(),
                    name: "An episode title".into(),
                    description: "A detailed episode description with enough words to occupy both lines at narrow widths and with larger fonts.".into(),
                    show: Some(Show { name: "A podcast".into(), ..Default::default() }),
                    ..Default::default()
                };
                let mut height = 0.0;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(width, 500.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        height = episode_row_height(ui);
                        episode_row(&mut app, ui, &episode, None);
                    },
                );
                output.textures_delta.clear();
                let description_bottom = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text)
                            if text
                                .galley
                                .text()
                                .starts_with("A detailed episode description") =>
                        {
                            Some(text.pos.y + text.galley.size().y)
                        }
                        _ => None,
                    })
                    .expect("description is rendered");
                let controls_top = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Circle(circle) if circle.radius == 16.0 => {
                            Some(circle.center.y - circle.radius)
                        }
                        _ => None,
                    })
                    .max_by(f32::total_cmp)
                    .expect("play control is rendered");
                assert!(height >= 152.0);
                assert!(
                    controls_top - description_bottom >= 11.0,
                    "description crowds controls at scale {scale}, width {width}"
                );
                theme::apply(&ctx, &theme::Palette::dark());
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn podcast_header_offers_share_without_radio_more_or_refresh() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install(&ctx);
        let mut app = test_app();
        let show = Show {
            id: "sh1".into(),
            uri: "spotify:show:sh1".into(),
            name: "Podcast".into(),
            ..Default::default()
        };
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 520.0))),
                ..Default::default()
            },
            |ui| show_actions(&mut app, ui, &show, None),
        );
        output.textures_delta.clear();
        let labels: Vec<_> = output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label())
            .collect();
        assert!(labels.contains(&"Copy link"));
        for label in [
            "More",
            "Refresh",
            "Go to playlist radio",
            "Go to artist radio",
        ] {
            assert!(!labels.contains(&label));
        }
        app.backend.shutdown();
    }
}
