//! Spotify affinity rankings and the listening history available to this account.

use std::sync::Arc;

use super::widgets::{self, TrackRow};
use crate::api::models::{PlayableItem, Track};
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{
    Action, Loadable, Page, RowContext, SortColumn, StatsOptions, StatsSort, StatsTab, TableSort,
    TopPeriod,
};
use crate::theme::{self, Icon};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let mut options = app.home.stats.options.clone();
    let labels = [
        (StatsTab::Songs, gettext(app.locale, "Top songs")),
        (StatsTab::Artists, gettext(app.locale, "Top artists")),
        (StatsTab::History, gettext(app.locale, "Recents")),
    ];
    let tabs_width = labels
        .iter()
        .map(|(_, label)| {
            crate::bidi::layout_line(
                ui.painter(),
                label.as_ref(),
                theme::semibold(13.0),
                palette.text,
            )
            .size()
            .x + palette.style.button_padding[0] * 2.0
        })
        .sum::<f32>()
        + ui.spacing().item_spacing.x * 2.0;
    let title_width = crate::bidi::layout_line(
        ui.painter(),
        gettext(app.locale, "History & Stats"),
        theme::bold(30.0),
        palette.text,
    )
    .size()
    .x;
    let inline_tabs = ui.available_width() >= title_width + tabs_width + 24.0;
    if inline_tabs {
        ui.horizontal(|ui| {
            title(app, ui);
            ui.add_space((ui.available_width() - tabs_width).max(0.0));
            tabs(app, ui, &mut options, &labels);
        });
    } else {
        title(app, ui);
    }
    let caption = if options.tab == StatsTab::History {
        gettext(app.locale, "Recent listening and activity from Spotify.")
    } else {
        gettext(app.locale, "Spotify affinity rankings, not play counts.")
    };
    theme::text(
        ui,
        caption.as_ref(),
        theme::regular(12.5),
        palette.secondary,
    )
    .on_hover_text(caption.as_ref());
    if !inline_tabs {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| tabs(app, ui, &mut options, &labels));
    }
    if options.tab != app.home.stats.options.tab {
        options.sort = StatsSort::Rank;
        options.descending = false;
    }
    if options.tab != StatsTab::History {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 34.0;
            filters(app, ui, &mut options);
            search_and_sort(app, ui, &mut options);
        });
    }
    if options != app.home.stats.options {
        app.actions.push(Action::SetStatsOptions(options.clone()));
    }
    ui.add_space(if options.tab == StatsTab::History {
        6.0
    } else {
        12.0
    });
    match options.tab {
        StatsTab::Songs => songs(app, ui, &options),
        StatsTab::Artists => artists(app, ui, &options),
        StatsTab::History => history(app, ui),
    }
}

fn title(app: &App, ui: &mut egui::Ui) {
    theme::text(
        ui,
        gettext(app.locale, "History & Stats"),
        theme::bold(30.0),
        app.palette.text,
    );
}

fn tabs(
    app: &App,
    ui: &mut egui::Ui,
    options: &mut StatsOptions,
    labels: &[(StatsTab, std::borrow::Cow<'_, str>)],
) {
    for (tab, label) in labels {
        if theme::pill_button(ui, &app.palette, label, options.tab == *tab).clicked() {
            options.tab = *tab;
        }
    }
}

fn filters(app: &mut App, ui: &mut egui::Ui, options: &mut StatsOptions) {
    let mut period = app.home.top_period;
    egui::ComboBox::from_id_salt("stats-period")
        .selected_text(period.label(app.locale))
        .show_ui(ui, |ui| {
            for choice in TopPeriod::ALL {
                ui.selectable_value(&mut period, choice, choice.label(app.locale));
            }
        });
    if period != app.home.top_period {
        app.actions.push(Action::SetTopPeriod(period));
    }
    let label = gettext(app.locale, "Liked songs only");
    let mut chip_palette = app.palette;
    let text_height = crate::bidi::layout_line(
        ui.painter(),
        label.as_ref(),
        theme::medium(13.0),
        chip_palette.text,
    )
    .size()
    .y;
    chip_palette.style.chip_padding[1] =
        chip_palette.style.chip_padding[1].max((34.0 - text_height) / 2.0);
    if options.tab != StatsTab::Artists
        && theme::soft_button(ui, &chip_palette, None, &label, options.liked_only).clicked()
    {
        options.liked_only = !options.liked_only;
    }
}

fn search_and_sort(app: &App, ui: &mut egui::Ui, options: &mut StatsOptions) {
    let palette = app.palette;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        sort_menu(app, ui, options);
        let hint = if options.tab == StatsTab::Artists {
            gettext(app.locale, "Search artists")
        } else {
            gettext(app.locale, "Search songs, artists or albums")
        };
        widgets::collapsing_filter_labeled(
            ui,
            &palette,
            app.locale,
            egui::Id::new("stats-filter"),
            &mut options.query,
            &hint,
        );
    });
}

fn select_sort(options: &mut StatsOptions, sort: StatsSort) {
    options.descending = options.sort == sort && !options.descending;
    options.sort = sort;
}

fn sort_menu(app: &App, ui: &mut egui::Ui, options: &mut StatsOptions) {
    let palette = app.palette;
    let response = theme::icon_button(
        ui,
        Icon::ListFilter,
        18.0,
        palette.secondary,
        palette.text,
        &gettext(app.locale, "Sort"),
    );
    let response = response.union(
        ui.add(
            egui::Label::new(sort_label(options.sort, options.tab, app.locale))
                .sense(egui::Sense::click()),
        ),
    );
    let (anchor, width) = super::collection::sort_menu_geometry(ui.clip_rect(), response.rect);
    egui::Popup::menu(&response)
        .anchor(anchor)
        .align(egui::RectAlign::BOTTOM_END)
        .align_alternatives(&[])
        .width(width)
        .frame(widgets::menu_frame(&palette))
        .show(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 2.0;
            for sort in [
                StatsSort::Rank,
                StatsSort::Title,
                StatsSort::Artist,
                StatsSort::Album,
                StatsSort::Duration,
            ] {
                if options.tab == StatsTab::Artists
                    && !matches!(sort, StatsSort::Rank | StatsSort::Title)
                {
                    continue;
                }
                let selected = options.sort == sort;
                let label = sort_label(sort, options.tab, app.locale);
                let (rect, item) =
                    ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::click());
                if item.hovered() {
                    ui.painter().rect_filled(rect, 6.0, palette.surface_hover);
                }
                let color = if selected {
                    palette.accent
                } else {
                    palette.text
                };
                let galley = crate::bidi::layout(
                    ui.painter(),
                    &label,
                    theme::regular(13.0),
                    color,
                    (width - 38.0).max(0.0),
                    1,
                    Some(crate::bidi::ELLIPSIS),
                );
                ui.painter().galley(
                    egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
                    galley,
                    color,
                );
                let ascending = if options.tab == StatsTab::History && sort == StatsSort::Rank {
                    options.descending
                } else {
                    !options.descending
                };
                if selected {
                    theme::paint_icon(
                        ui,
                        if ascending {
                            Icon::ChevronUp
                        } else {
                            Icon::ChevronDown
                        },
                        egui::Rect::from_center_size(
                            egui::pos2(rect.right() - 12.0, rect.center().y),
                            egui::Vec2::splat(16.0),
                        ),
                        16.0,
                        palette.accent,
                    );
                }
                item.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        selected,
                        if selected {
                            format!(
                                "{} ({})",
                                label,
                                gettext(
                                    app.locale,
                                    if ascending { "Ascending" } else { "Descending" }
                                )
                            )
                        } else {
                            label.to_string()
                        },
                    )
                });
                theme::focus_ring(ui, &item);
                if item.clicked() {
                    select_sort(options, sort);
                    ui.close();
                }
            }
        });
}

fn sort_label(
    sort: StatsSort,
    tab: StatsTab,
    locale: crate::i18n::Locale,
) -> std::borrow::Cow<'static, str> {
    match sort {
        StatsSort::Rank if tab == StatsTab::History => gettext(locale, "By date"),
        StatsSort::Rank => gettext(locale, "By Rank"),
        StatsSort::Title => gettext(locale, "Name"),
        StatsSort::Artist => gettext(locale, "Artist"),
        StatsSort::Album => gettext(locale, "Album"),
        StatsSort::Duration => gettext(locale, "Duration"),
    }
}

fn track_matches(track: &Track, options: &StatsOptions, saved: bool) -> bool {
    let artists = track
        .artists
        .iter()
        .map(|artist| artist.name.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let album = track.album.as_ref().map_or("", |album| album.name.as_str());
    let text = format!("{} {artists} {album}", track.name).to_lowercase();
    !track.is_ad
        && (!options.liked_only || saved)
        && text.contains(&options.query.trim().to_lowercase())
}

fn sort_tracks(rows: &mut [(usize, Track, Option<String>)], sort: StatsSort, descending: bool) {
    rows.sort_by(|a, b| match sort {
        StatsSort::Rank => a.0.cmp(&b.0),
        StatsSort::Title => a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()),
        StatsSort::Artist => {
            a.1.artists
                .first()
                .map(|artist| artist.name.to_lowercase())
                .cmp(&b.1.artists.first().map(|artist| artist.name.to_lowercase()))
        }
        StatsSort::Album => {
            a.1.album
                .as_ref()
                .map(|album| album.name.to_lowercase())
                .cmp(&b.1.album.as_ref().map(|album| album.name.to_lowercase()))
        }
        StatsSort::Duration => a.1.duration_ms.cmp(&b.1.duration_ms),
    });
    if descending {
        rows.reverse();
    }
}

fn rows(
    app: &mut App,
    ui: &mut egui::Ui,
    rows: &[(usize, Track, Option<String>)],
    options: &StatsOptions,
) {
    let palette = app.palette;
    let uris: Arc<[String]> = rows
        .iter()
        .map(|row| row.1.uri.clone())
        .collect::<Vec<_>>()
        .into();
    if rows.is_empty() {
        theme::text(
            ui,
            gettext(app.locale, "No matching songs"),
            theme::regular(14.0),
            palette.secondary,
        );
        return;
    }
    let column = match options.sort {
        StatsSort::Rank => SortColumn::Index,
        StatsSort::Title => SortColumn::Title,
        StatsSort::Artist => SortColumn::Artist,
        StatsSort::Album => SortColumn::Album,
        StatsSort::Duration => SortColumn::Duration,
    };
    if let Some(column) = widgets::table_header(
        ui,
        &palette,
        app.locale,
        true,
        false,
        false,
        false,
        true,
        Some(TableSort {
            column,
            ascending: !options.descending,
        }),
    ) {
        let mut next = options.clone();
        let sort = match column {
            SortColumn::Title => StatsSort::Title,
            SortColumn::Artist => StatsSort::Artist,
            SortColumn::Album => StatsSort::Album,
            SortColumn::Duration => StatsSort::Duration,
            _ => StatsSort::Rank,
        };
        select_sort(&mut next, sort);
        app.actions.push(Action::SetStatsOptions(next));
    }
    let context = RowContext::Uris(uris);
    let history = options.tab == StatsTab::History;
    // Group headers share the row height so the same virtualized list handles long histories.
    let mut display = Vec::new();
    let mut previous = None;
    for (index, row) in rows.iter().enumerate() {
        if history && options.sort == StatsSort::Rank {
            let date = row
                .2
                .as_deref()
                .and_then(local_date)
                .map(|date| date.to_string());
            if previous != date || index == 0 {
                display.push((None, date.clone()));
                previous = date;
            }
        }
        display.push((Some(index), None));
    }
    widgets::virtual_rows(ui, display.len(), theme::ROW_HEIGHT, |ui, index| {
        let Some(index) = display[index].0 else {
            theme::section_title(
                ui,
                &palette,
                display[index].1.as_deref().unwrap_or("Unknown date"),
            );
            return;
        };
        let (rank, track, at) = &rows[index];
        let item = PlayableItem::Track(track.clone());
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index,
                number: (!history).then_some(rank + 1),
                item: &item,
                context: &context,
                show_cover: true,
                show_album: true,
                added_at: at.as_deref(),
                show_added: false,
                added_by: None,
                show_added_by: false,
                show_plays: false,
                compact: false,
                thin: false,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                picked_positions: &[],
                position: None,
            },
        );
    });
}

fn songs(app: &mut App, ui: &mut egui::Ui, options: &StatsOptions) {
    match app.home.top_songs.clone() {
        Loadable::Loaded(tracks) => {
            let mut filtered: Vec<_> = tracks
                .into_iter()
                .enumerate()
                .filter(|(_, track)| {
                    track_matches(track, options, app.is_saved(&track.uri) == Some(true))
                })
                .map(|(rank, track)| (rank, track, None))
                .collect();
            sort_tracks(&mut filtered, options.sort, options.descending);
            rows(app, ui, &filtered, options);
        }
        Loadable::Failed(error) => {
            widgets::error_row(ui, app, &error, Some(Page::TopSongs));
        }
        _ => {
            widgets::loading_row(ui, &app.palette, app.locale);
        }
    }
}

fn artists(app: &mut App, ui: &mut egui::Ui, options: &StatsOptions) {
    match app.home.stats.artists[app.home.top_period.index()].clone() {
        Loadable::Loaded(artists) => {
            let mut artists: Vec<_> = artists
                .into_iter()
                .enumerate()
                .filter(|(_, artist)| {
                    artist
                        .name
                        .to_lowercase()
                        .contains(&options.query.trim().to_lowercase())
                })
                .collect();
            if options.sort == StatsSort::Title {
                artists.sort_by_key(|(_, artist)| artist.name.to_lowercase());
            }
            if options.descending {
                artists.reverse();
            }
            widgets::virtual_wrapped_cards(ui, artists.len(), |ui, index, width| {
                let (rank, artist) = &artists[index];
                let artwork = crate::api::models::pick_image(
                    &artist.images,
                    app.art_px((width - 24.0).max(1.0)),
                );
                let playing = app.playing_context_uri().as_deref() == Some(artist.uri.as_str())
                    && app.believed_playing();
                let card = widgets::sized_card(
                    ui,
                    app,
                    artwork,
                    &artist.name,
                    &format!("#{}", rank + 1),
                    widgets::CardCover {
                        circular: true,
                        playable: true,
                        playing,
                    },
                    width,
                );
                if card.play {
                    app.actions.push(Action::PlayContext {
                        uri: artist.uri.clone(),
                        offset_uri: None,
                        offset_index: None,
                    });
                } else if card.clicked {
                    app.actions
                        .push(Action::Open(Page::Artist(artist.id.clone())));
                }
                card.response.context_menu(|ui| {
                    widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None)
                });
            });
        }
        Loadable::Failed(error) => {
            widgets::error_row(ui, app, &error, None);
            if theme::soft_button(ui, &app.palette, None, &gettext(app.locale, "Retry"), false)
                .clicked()
            {
                app.actions.push(Action::LoadStats);
            }
        }
        _ => {
            widgets::loading_row(ui, &app.palette, app.locale);
        }
    }
}

fn local_date(at: &str) -> Option<jiff::civil::Date> {
    at.parse::<jiff::Timestamp>()
        .ok()
        .map(|timestamp| timestamp.to_zoned(jiff::tz::TimeZone::system()).date())
}

fn history(app: &mut App, ui: &mut egui::Ui) {
    let rows = app.home.stats.recents.items.clone();
    let today = jiff::Zoned::now().date();
    let mut previous = String::new();
    for (index, group) in crate::spotify_recents::groups(&rows)
        .into_iter()
        .enumerate()
    {
        if previous != group.row.date {
            previous.clone_from(&group.row.date);
            let label = if previous == today.to_string() {
                gettext(app.locale, "Today").into_owned()
            } else if today
                .checked_sub(jiff::Span::new().days(1))
                .ok()
                .is_some_and(|day| day.to_string() == previous)
            {
                gettext(app.locale, "Yesterday").into_owned()
            } else {
                previous.clone()
            };
            ui.add_space(if index == 0 { 0.0 } else { 12.0 });
            theme::text(ui, label, theme::bold(23.0), app.palette.text);
            ui.add_space(6.0);
        }
        recent_group(app, ui, &group, index);
    }
    if let Some(error) = app.home.stats.recents.error.clone() {
        widgets::error_row(ui, app, &error, None);
        if theme::pill_button(ui, &app.palette, &gettext(app.locale, "Retry"), false).clicked() {
            app.actions.push(Action::LoadSpotifyRecents);
        }
    }
    if app.home.stats.recents.loading {
        widgets::loading_row(ui, &app.palette, app.locale);
    } else if app.home.stats.recents.next_offset.is_some()
        && app.home.stats.recents.error.is_none()
        && app.network_reachable
        && app.is_connected()
        && ui.cursor().top() < ui.clip_rect().bottom() + 900.0
    {
        app.actions.push(Action::LoadSpotifyRecents);
    }
    if app.home.stats.recents.loaded_once && rows.is_empty() {
        theme::subtle(ui, &app.palette, &gettext(app.locale, "Nothing here yet"));
    }
}

fn recent_menu(app: &mut App, ui: &mut egui::Ui, row: &crate::spotify_recents::Row) {
    if matches!(
        row.item.kind,
        spotcore::MediaKind::Track | spotcore::MediaKind::Episode
    ) {
        let playable = crate::spotcore::convert_media_item_to_playable_item(row.item.clone());
        widgets::item_menu(ui, app, &playable, None, None);
    } else {
        widgets::context_menu_items(ui, app, &row.item.uri, &row.item.name, None);
    }
}

fn recent_play(app: &mut App, row: &crate::spotify_recents::Row) {
    app.actions.push(match row.item.kind {
        spotcore::MediaKind::Track => Action::PlayUris {
            uris: vec![row.item.uri.clone()],
            index: 0,
        },
        spotcore::MediaKind::Episode => Action::PlayEpisode {
            uri: row.item.uri.clone(),
            resume_ms: None,
        },
        _ => Action::PlayContext {
            uri: row.item.uri.clone(),
            offset_uri: None,
            offset_index: None,
        },
    });
}

fn recent_group(
    app: &mut App,
    ui: &mut egui::Ui,
    group: &crate::spotify_recents::Group<'_>,
    index: usize,
) {
    let palette = app.palette;
    let row = group.row;
    let standalone = matches!(
        row.item.kind,
        spotcore::MediaKind::Track | spotcore::MediaKind::Episode
    );
    let count = group.played_count();
    let count_label = crate::i18n::ngettext(
        app.locale,
        "{count} song played",
        "{count} songs played",
        u32::try_from(count).unwrap_or(u32::MAX),
    )
    .replace("{count}", &count.to_string());
    let title = if standalone {
        count_label.as_str()
    } else {
        &row.item.name
    };
    let kind = gettext(
        app.locale,
        match row.item.kind {
            spotcore::MediaKind::Playlist => "Playlist",
            spotcore::MediaKind::Album => "Album",
            spotcore::MediaKind::Artist => "Artist",
            spotcore::MediaKind::Show => {
                if crate::home_feed::is_audiobook(&row.item) {
                    "Audiobook"
                } else {
                    "Podcast"
                }
            }
            _ => "",
        },
    );
    let owner = row
        .item
        .raw
        .pointer("/identityTrait/contributors/items/0/name")
        .and_then(serde_json::Value::as_str);
    let detail = if standalone {
        String::new()
    } else {
        [
            Some(count_label.as_str()),
            Some(kind.as_ref()).filter(|s| !s.is_empty()),
            owner,
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    };
    let id = ui.make_persistent_id((
        "recent-group",
        app.user_id(),
        &row.date,
        index,
        &row.item.uri,
    ));
    let mut open = ui.data_mut(|data| data.get_temp::<bool>(id).unwrap_or(false));
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 76.0), egui::Sense::click());
    if response.hovered() || open {
        ui.painter().rect_filled(rect, 6.0, palette.surface_hover);
    }
    let cover = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 6.0), egui::vec2(64.0, 64.0));
    if row.item.uri == "spotify:collection:tracks" || row.item.uri.ends_with(":collection") {
        super::sidebar::liked_cover(ui, cover, 4.0);
    } else {
        let image = super::search::discovery_image(&row.item.images, app.art_px(64.0));
        widgets::paint_cover(
            ui,
            &palette,
            image,
            cover,
            4.0,
            Icon::Music,
            Some(app.backend.art()),
        );
    }
    let mut play = false;
    if response.hovered() && app.can_play_from(None) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cover).layout(
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        ));
        play = theme::circle_button(
            &mut child,
            Icon::PlayFilled,
            32.0,
            palette.primary(),
            palette.primary_hover(),
            palette.on_primary(),
            &gettext(app.locale, "Play"),
        )
        .clicked();
    }
    let text = egui::Rect::from_min_max(
        egui::pos2(cover.right() + 12.0, rect.top()),
        egui::pos2(rect.right() - 92.0, rect.bottom()),
    );
    crate::bidi::paint_line(
        &ui.painter().with_clip_rect(text),
        text.left(),
        text.right(),
        rect.center().y - if detail.is_empty() { 0.0 } else { 10.0 },
        title,
        theme::semibold(14.5),
        palette.text,
    );
    if !detail.is_empty() {
        crate::bidi::paint_line(
            &ui.painter().with_clip_rect(text),
            text.left(),
            text.right(),
            rect.center().y + 12.0,
            &detail,
            theme::regular(12.5),
            palette.secondary,
        );
    }
    let mut controls = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_max(
                egui::pos2(rect.right() - 80.0, rect.top()),
                rect.max,
            ))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let arrow = theme::icon_button(
        &mut controls,
        if open {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        },
        18.0,
        palette.secondary,
        palette.text,
        &gettext(app.locale, if open { "Collapse" } else { "Expand" }),
    );
    let more = theme::icon_button(
        &mut controls,
        Icon::Ellipsis,
        18.0,
        palette.secondary,
        palette.text,
        &gettext(app.locale, "More"),
    );
    egui::Popup::menu(&more)
        .frame(widgets::menu_frame(&palette))
        .show(|ui| recent_menu(app, ui, row));
    egui::Popup::context_menu(&response)
        .frame(widgets::menu_frame(&palette))
        .show(|ui| recent_menu(app, ui, row));
    if play {
        recent_play(app, row);
    }
    if arrow.clicked() || (response.clicked() && !play && !more.clicked()) {
        open = !open;
        ui.data_mut(|data| data.insert_temp(id, open));
    }
    if open {
        let children: Vec<_> = group.entries().collect();
        let playable: Vec<_> = children
            .iter()
            .filter(|row| {
                matches!(
                    row.item.kind,
                    spotcore::MediaKind::Track | spotcore::MediaKind::Episode
                )
            })
            .copied()
            .collect();
        let context = RowContext::Uris(playable.iter().map(|row| row.item.uri.clone()).collect());
        for (index, row) in playable.iter().enumerate() {
            let item = crate::spotcore::convert_media_item_to_playable_item(row.item.clone());
            widgets::track_row(
                ui,
                app,
                TrackRow {
                    index,
                    number: None,
                    item: &item,
                    context: &context,
                    show_cover: true,
                    show_album: false,
                    added_at: None,
                    show_added: false,
                    added_by: None,
                    show_added_by: false,
                    show_plays: false,
                    compact: false,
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
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_exclude_ads_and_unsaved_without_changing_rank() {
        let track = Track {
            name: "Example".into(),
            explicit: true,
            ..Track::default()
        };
        let mut options = StatsOptions::default();
        assert!(track_matches(&track, &options, false));
        options.liked_only = true;
        assert!(!track_matches(&track, &options, false));
        assert!(track_matches(&track, &options, true));
        assert!(!track_matches(
            &Track {
                is_ad: true,
                ..track
            },
            &options,
            true
        ));
    }
    #[test]
    fn search_covers_artist_and_album_without_a_separate_artist_field() {
        let track = Track {
            name: "Song".into(),
            artists: vec![crate::api::models::ArtistRef {
                name: "Some Artist".into(),
                ..Default::default()
            }],
            album: Some(crate::api::models::Album {
                name: "An Album".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        for query in [" song ", "ARTIST", "album"] {
            let options = StatsOptions {
                query: query.into(),
                ..Default::default()
            };
            assert!(track_matches(&track, &options, false));
        }
        let options = StatsOptions {
            query: "missing".into(),
            ..Default::default()
        };
        assert!(!track_matches(&track, &options, false));
    }

    #[test]
    fn choosing_the_active_sort_reverses_it_and_new_sorts_start_forward() {
        let mut options = StatsOptions::default();
        select_sort(&mut options, StatsSort::Title);
        assert!(!options.descending);
        select_sort(&mut options, StatsSort::Title);
        assert!(options.descending);
        select_sort(&mut options, StatsSort::Title);
        assert!(!options.descending);
        select_sort(&mut options, StatsSort::Rank);
        assert!(!options.descending);
        select_sort(&mut options, StatsSort::Rank);
        assert!(options.descending);
    }

    #[test]
    fn alphabetical_sort_keeps_spotify_rank_attached_to_each_song() {
        let mut tracks = vec![
            (
                0,
                Track {
                    name: "Z".into(),
                    ..Track::default()
                },
                None,
            ),
            (
                1,
                Track {
                    name: "A".into(),
                    ..Track::default()
                },
                None,
            ),
        ];
        sort_tracks(&mut tracks, StatsSort::Title, false);
        assert_eq!(tracks[0].0, 1);
        sort_tracks(&mut tracks, StatsSort::Title, true);
        assert_eq!(tracks[0].0, 0);
        sort_tracks(&mut tracks, StatsSort::Rank, true);
        assert_eq!(tracks[0].0, 1);
        sort_tracks(&mut tracks, StatsSort::Rank, false);
        assert_eq!(tracks[0].0, 0);
    }
}
