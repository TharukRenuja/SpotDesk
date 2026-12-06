//! The Search page.

use std::sync::Arc;

use egui::{Align, CornerRadius, Layout, Rect, Sense, Vec2, pos2, vec2};

use crate::api::models::{Artist, ArtistRef, PlayableItem, SearchResults, pick_image};
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Loadable, Page, RowContext, SearchFilter};
use crate::theme::{self, Icon};

use super::widgets::{self, TrackRow};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    if app.search.committed.is_empty() && app.search.typed_at.is_none() {
        recent(app, ui);
        discover(app, ui);
        return;
    }
    ui.add_space(4.0);
    let labels: Vec<_> = SearchFilter::ALL
        .iter()
        .filter(|filter| {
            app.podcasts_available()
                || !matches!(filter, SearchFilter::Podcasts | SearchFilter::Episodes)
        })
        .map(|f| (*f, f.label(app.locale)))
        .collect();
    let options: Vec<(SearchFilter, &str)> = labels
        .iter()
        .map(|(filter, label)| (*filter, label.as_ref()))
        .collect();
    if let Some(filter) = widgets::chips(ui, &palette, &options, app.search.filter) {
        app.actions.push(Action::SetSearchFilter(filter));
    }
    ui.add_space(12.0);
    let pending = app.search.catalogue_pending || app.search.playlists_pending;
    if pending {
        widgets::loading_row(ui, &palette, app.locale);
    }
    if let Some(error) = app.search.error.clone() {
        widgets::error_row(ui, app, &error, None);
    }
    let results = match &app.search.results {
        Loadable::Loaded(results) => results.clone(),
        Loadable::Loading | Loadable::NotLoaded => {
            if !pending {
                widgets::skeleton_rows(ui, &palette, app.locale, 6);
            }
            return;
        }
        Loadable::Failed(error) => {
            let error = error.clone();
            if app.search.error.is_none() {
                widgets::error_row(ui, app, &error, None);
            }
            return;
        }
    };
    if results.is_empty() && (pending || app.search.error.is_some()) {
        return;
    }
    if results.is_empty() {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            // Translators: {query} is the text the user searched for.
            &gettext(app.locale, "No results for “{query}”")
                .replace("{query}", &app.search.committed),
            &gettext(app.locale, "Check the spelling, or try fewer words."),
        );
        return;
    }
    match app.search.filter {
        SearchFilter::All => all(app, ui, &results),
        SearchFilter::Songs => songs(app, ui, &results, usize::MAX),
        SearchFilter::Artists => artists_grid(app, ui, &results),
        SearchFilter::Albums => albums_grid(app, ui, &results),
        SearchFilter::Playlists => playlists_grid(app, ui, &results),
        SearchFilter::Podcasts => shows_grid(app, ui, &results),
        SearchFilter::Episodes => episodes(app, ui, &results, usize::MAX),
    }
}

fn recent(app: &mut App, ui: &mut egui::Ui) {
    if app.settings.search_history.is_empty() {
        return;
    }
    let palette = app.palette;
    let state_id = ui.make_persistent_id("recent-search-navigation");
    let (offset, maximum, viewport) = ui.ctx().data_mut(|data| {
        data.get_temp::<(f32, f32, f32)>(state_id)
            .unwrap_or((0.0, 0.0, 200.0))
    });
    let mut step = 0.0;
    ui.horizontal(|ui| {
        theme::section_title(ui, &palette, &gettext(app.locale, "Recent searches"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled_ui(offset < maximum - 0.5, |ui| {
                    theme::icon_button(
                        ui,
                        Icon::ChevronRight,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &gettext(app.locale, "Scroll right"),
                    )
                })
                .inner
                .clicked()
            {
                step = viewport * 0.8;
            }
            if ui
                .add_enabled_ui(offset > 0.5, |ui| {
                    theme::icon_button(
                        ui,
                        Icon::ChevronLeft,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &gettext(app.locale, "Scroll left"),
                    )
                })
                .inner
                .clicked()
            {
                step = -viewport * 0.8;
            }
        });
    });
    let mut area = egui::ScrollArea::horizontal()
        .id_salt("recent-searches")
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    if step != 0.0 {
        area = area.horizontal_scroll_offset((offset + step).clamp(0.0, maximum));
    }
    let history = app.settings.search_history.clone();
    let row = ui
        .scope(|ui| {
            crate::autoscroll::show(ui, area, egui::Vec2b::new(true, false), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for query in &history {
                        let (response, forget) =
                            theme::soft_button_dismiss(ui, &palette, Icon::Clock, query);
                        if forget {
                            app.actions.push(Action::ForgetSearch(query.clone()));
                        } else if response.clicked() {
                            app.actions.push(Action::Search(query.clone()));
                        }
                    }
                });
            })
        })
        .inner;
    let maximum_now = (row.content_size.x - row.inner_rect.width()).max(0.0);
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            state_id,
            (row.state.offset.x, maximum_now, row.inner_rect.width()),
        )
    });
    if (maximum_now - maximum).abs() > 0.5 {
        ui.ctx().request_repaint();
    }
    ui.add_space(20.0);
}

fn discovery_card_width(available: f32, minimum: f32, gap: f32) -> f32 {
    let columns = ((available + gap) / (minimum + gap)).floor().max(1.0);
    ((available - (columns - 1.0) * gap) / columns).max(1.0)
}

pub(super) fn discovery_image(images: &[spotcore::Image], target: u32) -> Option<&str> {
    images
        .iter()
        .filter(|image| !image.url.trim().is_empty())
        .min_by_key(|image| {
            let width = image.width.unwrap_or(u32::MAX);
            if width >= target {
                (0, width)
            } else {
                (1, u32::MAX - width)
            }
        })
        .map(|image| image.url.as_str())
}

fn category_colors(
    hex: Option<&str>,
    palette: &crate::theme::Palette,
) -> (egui::Color32, egui::Color32) {
    let Some(hex) = hex
        .map(|value| value.trim_start_matches('#'))
        .filter(|value| value.len() == 6)
    else {
        return (palette.surface, palette.text);
    };
    let Ok(rgb) = u32::from_str_radix(hex, 16) else {
        return (palette.surface, palette.text);
    };
    let color = egui::Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
    let linear = |channel: u8| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance =
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b());
    (
        color,
        if luminance > 0.179 {
            egui::Color32::BLACK
        } else {
            egui::Color32::WHITE
        },
    )
}

fn discover(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    theme::section_title(ui, &palette, &gettext(app.locale, "Browse all"));
    ui.add_space(12.0);
    let categories = match &app.search.browse_categories {
        Loadable::Loaded(categories) => Arc::clone(categories),
        Loadable::NotLoaded => {
            if app.network_reachable && app.is_connected() {
                app.actions.push(Action::LoadBrowseCategories);
            } else {
                theme::subtle(
                    ui,
                    &palette,
                    &gettext(app.locale, "Connect to Spotify to discover music."),
                );
            }
            return;
        }
        Loadable::Loading => {
            widgets::loading_row(ui, &palette, app.locale);
            return;
        }
        Loadable::Failed(error) => {
            let error = error.clone();
            widgets::error_row(ui, app, &error, None);
            if theme::soft_button(ui, &app.palette, None, &gettext(app.locale, "Retry"), false)
                .clicked()
            {
                app.actions.push(Action::LoadBrowseCategories);
            }
            return;
        }
    };
    let width = ui.available_width();
    let card_width = discovery_card_width(width, 220.0, 12.0);
    let height = (card_width * 0.6).clamp(110.0, 160.0);
    let columns = ((width + 12.0) / (220.0 + 12.0)).floor().max(1.0) as usize;
    egui::Grid::new("browse-categories")
        .num_columns(columns)
        .min_col_width(card_width)
        .max_col_width(card_width)
        .spacing(vec2(12.0, 12.0))
        .show(ui, |ui| {
            let mut visible = 0;

            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for category in categories.iter() {
                if category.name.is_empty() || !app.discovery_uri_available(&category.uri) {
                    continue;
                }
                if visible > 0 && visible % columns == 0 {
                    ui.end_row();
                }
                visible += 1;
                let (rect, response) =
                    ui.allocate_exact_size(vec2(card_width, height), Sense::click());
                let (fill, text_color) =
                    category_colors(category.background_color.as_deref(), &palette);
                ui.painter().rect_filled(rect, 8.0, fill);
                let side = (height * 0.52).min(80.0);
                let image = Rect::from_min_size(
                    pos2(rect.right() - side - 10.0, rect.bottom() - side - 10.0),
                    Vec2::splat(side),
                );
                let artwork = discovery_image(
                    &category.images,
                    (side * ui.ctx().pixels_per_point()).ceil() as u32,
                );
                widgets::paint_cover(
                    ui,
                    &palette,
                    artwork,
                    image,
                    5.0,
                    Icon::Disc,
                    Some(app.backend.art()),
                );
                let galley = crate::bidi::layout(
                    ui.painter(),
                    &category.name,
                    theme::bold(20.0),
                    text_color,
                    (rect.width() - 24.0).max(1.0),
                    2,
                    Some(crate::bidi::ELLIPSIS),
                );
                ui.painter()
                    .galley(rect.min + vec2(12.0, 12.0), galley, text_color);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        &category.name,
                    )
                });
                theme::focus_ring(ui, &response);
                if response.on_hover_text(&category.name).clicked() {
                    app.actions
                        .push(Action::BrowseCategory(Some(category.uri.clone())));
                }
            }
        });
}

pub fn browse_page(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let page = app.search.browse_page.get().cloned();
    let title = page
        .as_ref()
        .and_then(|page| page.title.as_deref())
        .or_else(|| {
            app.search
                .browse_categories
                .get()
                .and_then(|categories| {
                    categories
                        .iter()
                        .find(|category| Some(&category.uri) == app.search.browse_uri.as_ref())
                })
                .map(|category| category.name.as_str())
        })
        .or_else(|| {
            app.home.feed.get().and_then(|feed| {
                feed.shelves
                    .items
                    .iter()
                    .find(|shelf| shelf.uri.as_ref() == app.search.browse_uri.as_ref())
                    .and_then(|shelf| shelf.title.as_deref())
            })
        })
        .unwrap_or("Discover");
    theme::text(ui, title, theme::bold(30.0), palette.text);
    ui.add_space(12.0);
    if let Some(error) = app.search.browse_error.clone() {
        widgets::error_row(ui, app, &error, None);
        if theme::soft_button(ui, &app.palette, None, &gettext(app.locale, "Retry"), false)
            .clicked()
        {
            app.actions.push(Action::LoadMoreBrowse);
        }
    }
    if app.search.browse_loading {
        widgets::loading_row(ui, &palette, app.locale);
    }
    let Some(page) = page else {
        if matches!(app.search.browse_page, Loadable::NotLoaded) && app.network_reachable {
            app.actions.push(Action::LoadMoreBrowse);
        }
        return;
    };
    if page.uri.starts_with("spotify:section:") {
        let items: Vec<_> = page
            .shelves
            .items
            .iter()
            .flat_map(|shelf| &shelf.items.items)
            .filter(|item| discovery_item_available(app, item))
            .collect();
        let height = widgets::card_row_height(ui);
        widgets::virtual_wrapped_cards(ui, items.len(), height, |ui, index| {
            discovery_card(app, ui, items[index], widgets::CARD_WIDTH);
        });
        if page.shelves.next_offset.is_some()
            && !app.search.browse_loading
            && app.search.browse_error.is_none()
            && (theme::soft_button(
                ui,
                &app.palette,
                None,
                &gettext(app.locale, "Load more"),
                false,
            )
            .clicked()
                || ui.cursor().top() - ui.clip_rect().bottom() < 900.0)
        {
            app.actions.push(Action::LoadMoreBrowse);
        }
        return;
    }
    for (shelf_index, shelf) in page.shelves.items.iter().enumerate() {
        let items: Vec<_> = shelf
            .items
            .items
            .iter()
            .filter(|item| discovery_item_available(app, item))
            .collect();
        if items.is_empty() {
            continue;
        }
        let width = widgets::CARD_WIDTH;
        let shelf_id = format!(
            "browse-{}-{shelf_index}",
            app.search.browse_uri.as_deref().unwrap_or("root")
        );
        widgets::shelf(
            ui,
            &palette,
            &shelf_id,
            shelf.title.as_deref().unwrap_or("Discover"),
            |ui| {
                for item in items {
                    discovery_card(app, ui, item, width);
                }
            },
        );
    }
    if page.shelves.next_offset.is_some()
        && !app.search.browse_loading
        && app.search.browse_error.is_none()
        && ui.is_rect_visible(ui.available_rect_before_wrap())
    {
        app.actions.push(Action::LoadMoreBrowse);
    }
}

pub(crate) fn discovery_item_available(app: &App, item: &spotcore::MediaItem) -> bool {
    if crate::home_feed::is_audiobook(item) {
        return app.audiobooks_available();
    }
    app.discovery_uri_available(&item.uri)
        && (!item.uri.starts_with("spotify:episode:") || app.podcasts_available())
        && matches!(
            item.kind,
            spotcore::MediaKind::Track
                | spotcore::MediaKind::Album
                | spotcore::MediaKind::Artist
                | spotcore::MediaKind::Playlist
                | spotcore::MediaKind::Show
                | spotcore::MediaKind::Episode
        )
}

pub(crate) fn discovery_card(
    app: &mut App,
    ui: &mut egui::Ui,
    item: &spotcore::MediaItem,
    width: f32,
) {
    let subtitle = match item.kind {
        spotcore::MediaKind::Artist => "Artist",
        spotcore::MediaKind::Album => "Album",
        spotcore::MediaKind::Playlist => "Playlist",
        spotcore::MediaKind::Show if crate::home_feed::is_audiobook(item) => "Audiobook",
        spotcore::MediaKind::Show => "Podcast",
        spotcore::MediaKind::Episode if item.uri.starts_with("spotify:chapter:") => "Chapter",
        spotcore::MediaKind::Episode => "Episode",
        _ => "Song",
    };
    let playable = matches!(
        item.kind,
        spotcore::MediaKind::Track
            | spotcore::MediaKind::Episode
            | spotcore::MediaKind::Playlist
            | spotcore::MediaKind::Album
            | spotcore::MediaKind::Artist
    );
    let playing =
        app.playing_context_uri().as_deref() == Some(item.uri.as_str()) && app.believed_playing();
    let kind_label = gettext(app.locale, subtitle);
    let description = item
        .raw
        .get("description")
        .and_then(|value| {
            value
                .as_str()
                .or_else(|| value.get("text").and_then(serde_json::Value::as_str))
        })
        .filter(|text| !text.trim().is_empty())
        .map(crate::util::strip_html);
    let authors = if crate::home_feed::is_audiobook(item) {
        crate::spotcore::audiobook_authors(&item.raw)
    } else {
        String::new()
    };
    let narrators = item
        .raw
        .get("narratorsV2")
        .or_else(|| item.raw.get("narrators"))
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|person| person.get("name").and_then(serde_json::Value::as_str))
        .collect::<Vec<_>>()
        .join(", ");
    let book_detail = if authors.is_empty() {
        None
    } else if narrators.is_empty() {
        Some(authors)
    } else {
        Some(format!("{authors} · {narrators}"))
    };
    let subtitle = book_detail
        .as_deref()
        .or(description.as_deref())
        .unwrap_or(&kind_label);
    let artwork = discovery_image(
        &item.images,
        ((width - 24.0).max(1.0) * ui.ctx().pixels_per_point()).ceil() as u32,
    );
    let card = widgets::sized_card(
        ui,
        app,
        artwork,
        &item.name,
        subtitle,
        widgets::CardCover {
            circular: item.kind == spotcore::MediaKind::Artist,
            playable,
            playing,
        },
        width,
    );
    if card.play {
        match item.kind {
            spotcore::MediaKind::Episode => app.actions.push(Action::PlayEpisode {
                uri: item.uri.clone(),
                resume_ms: None,
            }),
            spotcore::MediaKind::Track => app.actions.push(Action::PlayUris {
                uris: vec![item.uri.clone()],
                index: 0,
            }),
            _ => app.actions.push(Action::PlayContext {
                uri: item.uri.clone(),
                offset_uri: None,
                offset_index: None,
            }),
        }
    } else if card.clicked {
        if item.uri.starts_with("spotify:genre:") || item.uri.starts_with("spotify:page:") {
            app.actions
                .push(Action::BrowseCategory(Some(item.uri.clone())));
        } else {
            app.actions.push(Action::OpenLink(item.uri.clone()));
        }
    }
    card.response.context_menu(|ui| {
        widgets::context_menu_items(ui, app, &item.uri, &item.name, None);
    });
}

fn all(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let locale = app.locale;
    let query = app.search.committed.to_lowercase();
    let top_artist = results
        .artists
        .as_ref()
        .and_then(|page| page.items.first())
        .filter(|artist| {
            artist.name.to_lowercase() == query
                || results.tracks.as_ref().is_none_or(|t| t.items.is_empty())
        });
    let top_art = app.art_px(TOP_RESULT_ART);
    let wide = ui.available_width() > 720.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        let top_width = if wide {
            (ui.available_width() * 0.36).clamp(240.0, 380.0)
        } else {
            ui.available_width()
        };
        ui.vertical(|ui| {
            ui.set_width(top_width);
            theme::section_title(ui, &palette, &gettext(locale, "Top result"));
            ui.add_space(4.0);
            if let Some(artist) = top_artist {
                top_result(
                    app,
                    ui,
                    pick_image(&artist.images, top_art),
                    &artist.name,
                    TopResultSubtitle::Text(&gettext(locale, "Artist")),
                    true,
                    Some(artist.uri.clone()),
                    Page::Artist(artist.id.clone()),
                    |ui, app| {
                        widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None);
                    },
                );
            } else if let Some(track) = results.tracks.as_ref().and_then(|page| page.items.first())
            {
                let page = track
                    .album
                    .as_ref()
                    .map(|album| Page::Album(album.id.clone()))
                    .unwrap_or(Page::Search);
                top_result(
                    app,
                    ui,
                    track.image(top_art),
                    &track.name,
                    TopResultSubtitle::SongArtists(&track.artists),
                    false,
                    Some(track.uri.clone()),
                    page,
                    |ui, app| {
                        widgets::item_menu(
                            ui,
                            app,
                            &PlayableItem::Track(track.clone()),
                            None,
                            None,
                        );
                    },
                );
            } else if let Some(album) = results.albums.as_ref().and_then(|page| page.items.first())
            {
                top_result(
                    app,
                    ui,
                    pick_image(&album.images, top_art),
                    &album.name,
                    TopResultSubtitle::Text(
                        // Translators: {artists} is the album's artist names.
                        &gettext(locale, "Album • {artists}").replace(
                            "{artists}",
                            &crate::api::models::join_names(
                                album.artists.iter().map(|a| a.name.as_str()),
                            ),
                        ),
                    ),
                    false,
                    Some(album.uri.clone()),
                    Page::Album(album.id.clone()),
                    |ui, app| {
                        widgets::context_menu_items(ui, app, &album.uri, &album.name, None);
                    },
                );
            } else if let Some(playlist) = results
                .playlists
                .as_ref()
                .and_then(|page| page.items.first())
            {
                top_result(
                    app,
                    ui,
                    pick_image(&playlist.images, top_art),
                    &playlist.name,
                    TopResultSubtitle::Text(
                        // Translators: {owner} is the name of the playlist's owner.
                        &gettext(locale, "Playlist • {owner}")
                            .replace("{owner}", playlist.owner_name()),
                    ),
                    false,
                    Some(playlist.uri.clone()),
                    Page::Playlist(playlist.id.clone()),
                    |ui, app| {
                        let owned = app.user_id().is_some_and(|id| playlist.owned_by(id));
                        widgets::context_menu_items(
                            ui,
                            app,
                            &playlist.uri,
                            &playlist.name,
                            owned.then_some(playlist),
                        );
                    },
                );
            } else if let Some(show) = results
                .shows
                .as_ref()
                .and_then(|page| page.items.iter().find(|show| app.show_available(show)))
            {
                top_result(
                    app,
                    ui,
                    pick_image(&show.images, top_art),
                    &show.name,
                    TopResultSubtitle::Text(
                        // Translators: {publisher} is the podcast's publisher.
                        &gettext(locale, "Podcast • {publisher}")
                            .replace("{publisher}", &show.publisher),
                    ),
                    false,
                    Some(show.uri.clone()),
                    Page::Show(show.id.clone()),
                    |ui, app| {
                        widgets::context_menu_items(ui, app, &show.uri, &show.name, None);
                    },
                );
            }
        });
        if wide {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                songs(app, ui, results, 4);
            });
        }
    });
    if !wide {
        ui.add_space(12.0);
        songs(app, ui, results, 4);
    }
    ui.add_space(8.0);
    shelf_artists(app, ui, results);
    shelf_albums(app, ui, results);
    shelf_playlists(app, ui, results);
    shelf_shows(app, ui, results);
    if app.podcasts_available()
        && results
            .episodes
            .as_ref()
            .is_some_and(|page| !page.items.is_empty())
    {
        theme::section_title(ui, &palette, &gettext(locale, "Episodes"));
        ui.add_space(4.0);
        episodes(app, ui, results, 4);
    }
}

enum TopResultSubtitle<'a> {
    Text(&'a str),
    SongArtists(&'a [ArtistRef]),
}

/// The top result's cover size.
const TOP_RESULT_ART: f32 = 96.0;

#[allow(clippy::too_many_arguments)]
fn top_result(
    app: &mut App,
    ui: &mut egui::Ui,
    image: Option<&str>,
    title: &str,
    subtitle: TopResultSubtitle<'_>,
    round: bool,
    play_uri: Option<String>,
    page: Page,
    menu: impl FnOnce(&mut egui::Ui, &mut App),
) {
    let palette = app.palette;
    let mut subtitle_clicked = false;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 232.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = ui.rect_contains_pointer(rect);
        let fill = if hovered {
            palette.surface_hover
        } else {
            palette.surface
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(theme::RADIUS), fill);
        let image_rect =
            Rect::from_min_size(rect.min + vec2(20.0, 20.0), Vec2::splat(TOP_RESULT_ART));
        widgets::paint_shadow(ui, &palette, image_rect, if round { 48.0 } else { 6.0 });
        widgets::paint_cover(
            ui,
            &palette,
            image,
            image_rect,
            if round { 48.0 } else { 6.0 },
            if round { Icon::User } else { Icon::Music },
            Some(app.backend.art()),
        );
        let text_clip = Rect::from_min_max(
            pos2(rect.left() + 20.0, image_rect.bottom() + 12.0),
            pos2(rect.right() - 20.0, rect.bottom()),
        );
        let painter = ui.painter().with_clip_rect(text_clip);
        crate::bidi::paint_line(
            &painter,
            text_clip.left(),
            text_clip.right(),
            text_clip.top() + 16.0,
            title,
            theme::bold(26.0),
            palette.text,
        );
        match subtitle {
            TopResultSubtitle::SongArtists(artists) => {
                let subtitle_rect = Rect::from_min_max(
                    pos2(text_clip.left(), text_clip.top() + 36.0),
                    pos2(text_clip.right(), text_clip.top() + 56.0),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(subtitle_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                child.set_clip_rect(subtitle_rect.intersect(ui.clip_rect()));
                child.spacing_mut().item_spacing.x = 0.0;
                theme::text(
                    &mut child,
                    // Translators: Precedes the song's artist names, which follow as links.
                    gettext(app.locale, "Song • ").as_ref(),
                    theme::regular(13.5),
                    palette.secondary,
                );
                subtitle_clicked = widgets::artist_links(
                    &mut child,
                    app,
                    artists,
                    theme::regular(13.5),
                    palette.secondary,
                );
            }
            TopResultSubtitle::Text(subtitle) => {
                crate::bidi::paint_line(
                    &painter,
                    text_clip.left(),
                    text_clip.right(),
                    text_clip.top() + 46.0,
                    subtitle,
                    theme::regular(13.5),
                    palette.secondary,
                );
            }
        }
        if hovered
            && app.can_play_from(None)
            && let Some(uri) = &play_uri
        {
            let button = Rect::from_center_size(
                pos2(rect.right() - 44.0, rect.bottom() - 44.0),
                Vec2::splat(48.0),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(button)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            if theme::circle_button(
                &mut child,
                Icon::PlayFilled,
                48.0,
                palette.primary(),
                palette.primary_hover(),
                palette.on_primary(),
                &gettext(app.locale, "Play"),
            )
            .clicked()
            {
                if uri.starts_with("spotify:track:") {
                    app.actions.push(Action::PlayUris {
                        uris: vec![uri.clone()],
                        index: 0,
                    });
                } else {
                    app.actions.push(Action::PlayContext {
                        uri: uri.clone(),
                        offset_uri: None,
                        offset_index: None,
                    });
                }
            }
        }
    }
    if response.clicked() && !subtitle_clicked && page != Page::Search {
        app.actions.push(Action::Open(page));
    }
    egui::Popup::context_menu(&response)
        .frame(widgets::menu_frame(&palette))
        .show(|ui| menu(ui, app));
}

fn songs(app: &mut App, ui: &mut egui::Ui, results: &SearchResults, limit: usize) {
    let palette = app.palette;
    let Some(page) = &results.tracks else {
        return;
    };
    if page.items.is_empty() {
        return;
    }
    theme::section_title(ui, &palette, &gettext(app.locale, "Songs"));
    ui.add_space(4.0);
    let items: Vec<PlayableItem> = page
        .items
        .iter()
        .cloned()
        .map(PlayableItem::Track)
        .collect();
    for (index, item) in items.iter().take(limit).enumerate() {
        // A search result plays on its own, and Spotify continues with what
        // follows it (autoplay), as the Spotify apps do; the other results are
        // not a queue. A one-song list loads as that song's own context.
        let context = RowContext::Uris(Arc::from([item.uri().to_string()]));
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index,
                number: None,
                item,
                context: &context,
                show_cover: true,
                show_album: limit == usize::MAX,
                added_at: None,
                show_added: false,
                added_by: None,
                show_added_by: false,
                show_plays: false,
                compact: limit != usize::MAX,
                thin: false,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                picked_positions: &[],
                position: None,
            },
        );
    }
}

fn artist_card(app: &mut App, ui: &mut egui::Ui, artist: &Artist, width: f32) {
    let context_here = app.playing_context_uri().as_deref() == Some(artist.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card_art = app.art_px((width - 24.0).max(1.0));
    let card = widgets::sized_card(
        ui,
        app,
        pick_image(&artist.images, card_art),
        &artist.name,
        &gettext(app.locale, "Artist"),
        widgets::CardCover::portrait(playing_here),
        width,
    );
    if card.play {
        if context_here {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri: artist.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    if card.clicked {
        app.actions
            .push(Action::Open(Page::Artist(artist.id.clone())));
    }
    egui::Popup::context_menu(&card.response)
        .id(ui.make_persistent_id(("search-artist-menu", &artist.uri)))
        .frame(widgets::menu_frame(&app.palette))
        .show(|ui| {
            widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None);
        });
}

fn shelf_artists(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.artists else { return };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        "search-artists",
        &gettext(app.locale, "Artists"),
        |ui| {
            for artist in &page.items {
                artist_card(app, ui, artist, widgets::CARD_WIDTH);
            }
        },
    );
}

fn result_grid(ui: &mut egui::Ui, count: usize, mut card: impl FnMut(&mut egui::Ui, usize, f32)) {
    let gap = widgets::CARD_GAP / 2.0;
    let width = discovery_card_width(ui.available_width(), widgets::CARD_WIDTH, gap);
    let columns = ((ui.available_width() + gap) / (widgets::CARD_WIDTH + gap))
        .floor()
        .max(1.0) as usize;
    egui::Grid::new(ui.make_persistent_id("search-result-grid"))
        .num_columns(columns)
        .min_col_width(width)
        .max_col_width(width)
        .spacing(vec2(gap, widgets::CARD_GAP))
        .show(ui, |ui| {
            for index in 0..count {
                card(ui, index, width);
                if (index + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
}

fn artists_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.artists else { return };
    result_grid(ui, page.items.len(), |ui, index, width| {
        artist_card(app, ui, &page.items[index], width);
    });
}

fn album_card(app: &mut App, ui: &mut egui::Ui, album: &crate::api::models::Album, width: f32) {
    let subtitle = format!(
        "{} • {}",
        album.year().unwrap_or(""),
        crate::api::models::join_names(album.artists.iter().map(|a| a.name.as_str()))
    );
    let context_here = app.playing_context_uri().as_deref() == Some(album.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card_art = app.art_px((width - 24.0).max(1.0));
    let card = widgets::sized_card(
        ui,
        app,
        pick_image(&album.images, card_art),
        &album.name,
        subtitle.trim_start_matches(" • "),
        widgets::CardCover::square(playing_here),
        width,
    );
    if card.play {
        if context_here {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri: album.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    if card.clicked {
        app.actions
            .push(Action::Open(Page::Album(album.id.clone())));
    }
    egui::Popup::context_menu(&card.response)
        .id(ui.make_persistent_id(("search-album-menu", &album.uri)))
        .frame(widgets::menu_frame(&app.palette))
        .show(|ui| {
            widgets::context_menu_items(ui, app, &album.uri, &album.name, None);
        });
}

fn shelf_albums(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.albums else { return };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        "search-albums",
        &gettext(app.locale, "Albums"),
        |ui| {
            for album in &page.items {
                album_card(app, ui, album, widgets::CARD_WIDTH);
            }
        },
    );
}

fn albums_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.albums else { return };
    result_grid(ui, page.items.len(), |ui, index, width| {
        album_card(app, ui, &page.items[index], width);
    });
}

fn playlist_card(
    app: &mut App,
    ui: &mut egui::Ui,
    playlist: &crate::api::models::Playlist,
    width: f32,
) {
    let context_here = app.playing_context_uri().as_deref() == Some(playlist.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card_art = app.art_px((width - 24.0).max(1.0));
    let card = widgets::sized_card(
        ui,
        app,
        pick_image(&playlist.images, card_art),
        &playlist.name,
        // Translators: {owner} is the name of the playlist's owner.
        &gettext(app.locale, "By {owner}").replace("{owner}", playlist.owner_name()),
        widgets::CardCover::square(playing_here),
        width,
    );
    if card.play {
        if context_here {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri: playlist.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    if card.clicked {
        app.actions
            .push(Action::Open(Page::Playlist(playlist.id.clone())));
    }
    egui::Popup::context_menu(&card.response)
        .id(ui.make_persistent_id(("search-playlist-menu", &playlist.uri)))
        .frame(widgets::menu_frame(&app.palette))
        .show(|ui| {
            let owned = app.user_id().is_some_and(|id| playlist.owned_by(id));
            widgets::context_menu_items(
                ui,
                app,
                &playlist.uri,
                &playlist.name,
                owned.then_some(playlist),
            );
        });
}

fn shelf_playlists(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.playlists else {
        return;
    };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        "search-playlists",
        &gettext(app.locale, "Playlists"),
        |ui| {
            for playlist in &page.items {
                playlist_card(app, ui, playlist, widgets::CARD_WIDTH);
            }
        },
    );
}

fn playlists_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.playlists else {
        return;
    };
    result_grid(ui, page.items.len(), |ui, index, width| {
        playlist_card(app, ui, &page.items[index], width);
    });
}

fn show_card(app: &mut App, ui: &mut egui::Ui, show: &crate::api::models::Show, width: f32) {
    if !app.show_available(show) {
        return;
    }
    let card_art = app.art_px((width - 24.0).max(1.0));
    let card = widgets::sized_card(
        ui,
        app,
        pick_image(&show.images, card_art),
        &show.name,
        &show.publisher,
        widgets::CardCover::default(),
        width,
    );
    if card.clicked {
        app.actions.push(Action::Open(Page::Show(show.id.clone())));
    }
    egui::Popup::context_menu(&card.response)
        .id(ui.make_persistent_id(("search-show-menu", &show.uri)))
        .frame(widgets::menu_frame(&app.palette))
        .show(|ui| {
            widgets::context_menu_items(ui, app, &show.uri, &show.name, None);
        });
}

fn shelf_shows(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    if !app.podcasts_available() {
        return;
    }
    let palette = app.palette;
    let Some(page) = &results.shows else { return };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        "search-shows",
        &gettext(app.locale, "Podcasts"),
        |ui| {
            for show in &page.items {
                show_card(app, ui, show, widgets::CARD_WIDTH);
            }
        },
    );
}

fn shows_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    if !app.podcasts_available() {
        return;
    }
    let Some(page) = &results.shows else { return };
    let items: Vec<_> = page
        .items
        .iter()
        .filter(|show| app.show_available(show))
        .collect();
    result_grid(ui, items.len(), |ui, index, width| {
        show_card(app, ui, items[index], width);
    });
}

fn episodes(app: &mut App, ui: &mut egui::Ui, results: &SearchResults, limit: usize) {
    if !app.podcasts_available() {
        return;
    }
    let Some(page) = &results.episodes else {
        return;
    };
    for episode in page.items.iter().take(limit) {
        super::show::episode_row(app, ui, episode, None);
    }
}

#[allow(dead_code)]
fn align_right(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}

#[cfg(test)]
mod discovery_tests {
    use super::*;

    #[test]
    fn discovery_artwork_uses_sufficient_resolution_instead_of_source_order() {
        let images: Vec<_> = [(64, "thumb"), (640, "large"), (300, "medium"), (1200, "")]
            .into_iter()
            .map(|(size, url)| spotcore::Image {
                url: url.into(),
                width: Some(size),
                height: Some(size),
            })
            .collect();
        assert_eq!(discovery_image(&images, 150), Some("medium"));
        assert_eq!(discovery_image(&images, 400), Some("large"));
        assert_eq!(discovery_image(&images, 1000), Some("large"));
        assert_eq!(discovery_image(&[], 150), None);
    }

    #[test]
    fn discovery_cards_fit_narrow_and_wide_panels() {
        for available in [100.0_f32, 280.0, 420.0, 600.0, 900.0, 1280.0, 1700.0] {
            for (minimum, gap) in [(172.0, 7.0), (220.0, 12.0)] {
                let width = discovery_card_width(available, minimum, gap);
                let columns = ((available + gap) / (minimum + gap)).floor().max(1.0);
                assert!(width <= available);
                assert!((columns * width + (columns - 1.0) * gap - available).abs() < 0.01);
            }
        }
    }

    #[test]
    fn search_result_grid_keeps_every_fitting_column_at_fractional_widths() {
        for available in [280.0_f32, 420.3, 580.7, 600.0, 900.2, 1280.0] {
            let ctx = egui::Context::default();
            let mut rects = Vec::new();
            let columns = ((available + 7.0) / (172.0 + 7.0)).floor().max(1.0) as usize;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                rects.clear();
                ui.set_width(available);
                result_grid(ui, columns * 2, |ui, _, width| {
                    rects.push(ui.allocate_exact_size(vec2(width, 220.0), Sense::hover()).0);
                });
            });
            output.textures_delta.clear();
            assert_eq!(rects[0].top(), rects[columns - 1].top());
            assert!(rects[columns].top() > rects[0].bottom());
            assert!((rects[columns - 1].right() - rects[0].left() - available).abs() < 1.0);
        }
    }

    #[test]
    fn category_text_contrasts_with_spotify_color_and_invalid_colors_fall_back() {
        for palette in [
            crate::theme::Palette::dark(),
            crate::theme::Palette::light(),
        ] {
            assert_eq!(
                category_colors(Some("#ffffff"), &palette),
                (egui::Color32::WHITE, egui::Color32::BLACK)
            );
            assert_eq!(
                category_colors(Some("000000"), &palette),
                (egui::Color32::BLACK, egui::Color32::WHITE)
            );
            for invalid in [None, Some("#xyzxyz"), Some("#fff"), Some("#12345678")] {
                assert_eq!(
                    category_colors(invalid, &palette),
                    (palette.surface, palette.text)
                );
            }
        }
    }
}
