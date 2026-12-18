//! The left panel: navigation and Your Library.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Rect, Sense, Vec2, pos2, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::i18n::{Locale, gettext};
use crate::model::{Action, Dialog, DragEntry, DragTrack, LibraryCreator, Loadable, Page};
use crate::settings::{LIKED_SONGS_KEY, LibraryShelf as Filter, LibrarySort};
use crate::theme::{self, Icon, Palette};

pub(crate) const RAIL_WIDTH: f32 = 72.0;
const DEFAULT_ROW_HEIGHT: f32 = 60.0;
const COMPACT_ROW_HEIGHT: f32 = 32.0;
const LIBRARY_SEARCH_IDLE_SECONDS: f64 = 5.0;

struct Entry {
    image: Option<String>,
    grid_image: Option<String>,
    name: String,
    subtitle: String,
    grid_subtitle: String,
    page: Page,
    uri: String,
    round: bool,
    liked: bool,
    /// The account's own playlist: the one it may rename and delete.
    owned: bool,
    /// A playlist the account may drop songs on.
    editable: bool,
    playlist_index: Option<usize>,
    /// Folder id, inline expansion state (`None` enters the folder), and playlist count.
    folder: Option<(String, Option<bool>, usize)>,
    /// How deep inside folders the row sits, for the indent.
    depth: u8,
    added_at: Option<i64>,
}

impl Entry {
    fn accessible_label(&self, locale: Locale) -> String {
        if let Some((_, Some(collapsed), _)) = &self.folder {
            locale.folder_state_label(&self.name, *collapsed)
        } else if self.folder.is_some() {
            format!("{}, {}", self.name, gettext(locale, "Folder"))
        } else {
            self.name.clone()
        }
    }

    fn ordering_key(&self) -> &str {
        if self.liked {
            LIKED_SONGS_KEY
        } else {
            &self.uri
        }
    }
}

/// The context a library row plays, matching the cover play button and the
/// right-click menu. Liked Songs has no URI of its own and plays the
/// account's collection instead.
fn entry_play_uri(app: &App, entry: &Entry) -> Option<String> {
    if entry.liked {
        app.user
            .as_ref()
            .map(|user| format!("spotify:user:{}:collection", user.id))
    } else if entry.uri.is_empty() {
        None
    } else {
        Some(entry.uri.clone())
    }
}

fn entry_is_playing_context(entry: &Entry, context: Option<&str>) -> bool {
    if entry.liked {
        context.is_some_and(|context| context.ends_with(":collection"))
    } else {
        !entry.uri.is_empty() && context == Some(entry.uri.as_str())
    }
}

fn cover_play_button(
    app: &mut App,
    ui: &mut egui::Ui,
    entry: &Entry,
    index: usize,
    cover_rect: Rect,
    parent: &egui::Response,
    current_context: bool,
) -> bool {
    if !app.can_play_from(None) {
        return false;
    }
    let Some(uri) = entry_play_uri(app, entry) else {
        return false;
    };
    // The control pauses only while this context is actually playing; a
    // paused one keeps the play glyph, but pressing it resumes in place
    // instead of restarting the context.
    let playing = current_context && app.believed_playing();
    let play = ui.interact(
        cover_rect,
        ui.id().with(("library-cover-play", index)),
        Sense::click(),
    );
    let play_hover = play.hovered();
    if play_hover || parent.hovered() {
        let radius = if entry.round {
            (cover_rect.width() / 2.0).min(127.0) as u8
        } else {
            6
        };
        ui.painter().rect_filled(
            cover_rect,
            CornerRadius::same(radius),
            egui::Color32::from_black_alpha(120),
        );
        let icon = if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let icon_size = (cover_rect.width() * 0.24).clamp(18.0, 26.0);
        icon.image(
            if play_hover {
                app.palette.accent
            } else {
                app.palette.on_image()
            },
            icon_size,
        )
        .paint_at(
            ui,
            Rect::from_center_size(
                cover_rect.center() + theme::play_glyph_offset(icon, icon_size),
                Vec2::splat(icon_size),
            ),
        );
    }
    if !play.clicked() {
        return false;
    }
    // The first click of a double click plays; the second must not play again.
    if !play.double_clicked() {
        if current_context {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri,
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    true
}

fn grid_play_rect(cover_rect: Rect) -> Rect {
    let size = (cover_rect.width() * 0.3).clamp(32.0, 44.0);
    let inset = LIBRARY_ITEM_PADDING + size / 2.0;
    Rect::from_center_size(
        pos2(cover_rect.right() - inset, cover_rect.bottom() - inset),
        Vec2::splat(size),
    )
}

fn grid_pin_rect(cover_rect: Rect) -> Rect {
    Rect::from_center_size(cover_rect.left_top() + Vec2::splat(12.0), Vec2::splat(20.0))
}

fn grid_play_button(
    app: &mut App,
    ui: &mut egui::Ui,
    entry: &Entry,
    cover_rect: Rect,
    parent: &egui::Response,
    playing_here: bool,
) -> bool {
    if !app.can_play_from(None) {
        return false;
    }
    let Some(uri) = entry_play_uri(app, entry) else {
        return false;
    };
    let rect = grid_play_rect(cover_rect);
    let size = rect.width();
    let button = ui.interact(rect, ui.id().with("library-grid-play"), Sense::click());
    let playing = playing_here && app.believed_playing();
    let label = if playing {
        // Translators: The play button on a Library card. {name} is the playlist, album, artist, or podcast.
        gettext(app.locale, "Pause {name}")
    } else {
        // Translators: The play button on a Library card. {name} is the playlist, album, artist, or podcast.
        gettext(app.locale, "Play {name}")
    }
    .replace("{name}", &entry.name);
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label.clone())
    });
    if parent.hovered() || playing_here || button.has_focus() {
        let fill = if button.hovered() {
            app.palette.accent_hover
        } else {
            app.palette.accent
        };
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 4],
                blur: 12,
                spread: 0,
                color: egui::Color32::from_black_alpha(90),
            }
            .as_shape(rect, egui::CornerRadius::same(127)),
        );
        ui.painter().circle_filled(rect.center(), size / 2.0, fill);
        let icon = if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let icon_size = size * 0.42;
        icon.image(app.palette.on_accent, icon_size).paint_at(
            ui,
            Rect::from_center_size(
                rect.center() + theme::play_glyph_offset(icon, icon_size),
                Vec2::splat(icon_size),
            ),
        );
    }
    if !button.clicked() {
        return false;
    }
    if playing_here {
        app.actions.push(Action::TogglePlay);
    } else {
        app.actions.push(Action::PlayContext {
            uri,
            offset_uri: None,
            offset_index: None,
        });
    }
    true
}

fn playlist_folder_target(ctx: &egui::Context, entries: &[Entry], index: usize) -> bool {
    entries
        .get(index)
        .is_some_and(|entry| entry.folder.is_some())
        && egui::DragAndDrop::payload::<DragEntry>(ctx)
            .is_some_and(|drag| drag.uri.starts_with("spotify:playlist:"))
}

fn finish_entry_interaction(
    app: &mut App,
    ui: &mut egui::Ui,
    response: &egui::Response,
    entry: &Entry,
    cover_took_click: bool,
    custom_order: bool,
    drop_allowed: bool,
) {
    if response.hovered()
        && let Some(image) = &entry.image
    {
        app.actions.push(Action::PrepareTint(image.clone()));
    }
    if !entry.ordering_key().is_empty() && response.drag_started_by(egui::PointerButton::Primary) {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            DragEntry {
                uri: entry.ordering_key().to_string(),
                title: entry.name.clone(),
                image: entry.image.clone(),
            },
        );
    }
    if drop_allowed && let Some((folder, _, _)) = &entry.folder {
        let playlist_hover = response
            .dnd_hover_payload::<DragEntry>()
            .is_some_and(|drag| drag.uri.starts_with("spotify:playlist:"));
        if playlist_hover && !app.library.busy {
            ui.painter().rect_stroke(
                response.rect.shrink(2.0),
                6.0,
                egui::Stroke::new(2.0, app.palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        if playlist_hover && let Some(drag) = response.dnd_release_payload::<DragEntry>() {
            app.actions
                .push(Action::Library(crate::model::LibraryAction::MovePlaylist {
                    uri: drag.uri.clone(),
                    folder: Some(folder.clone()),
                }));
        }
    }
    if drop_allowed
        && (entry.liked || entry.editable)
        && egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx())
        && let Some(track) = response.dnd_release_payload::<DragTrack>()
    {
        if entry.liked {
            app.actions.push(Action::SetSavedMany {
                uris: track
                    .items
                    .iter()
                    .map(|item| item.uri().to_string())
                    .collect(),
                saved: true,
            });
        } else if let Page::Playlist(id) = &entry.page {
            app.actions.push(Action::AddToPlaylist {
                playlist_id: id.clone(),
                playlist_name: entry.name.clone(),
                items: track.items.clone(),
            });
        }
    }
    theme::focus_ring(ui, response);
    if response.clicked() && !cover_took_click {
        if let Some((folder_id, collapsed, _)) = &entry.folder {
            app.actions.push(if collapsed.is_some() {
                Action::ToggleLibraryFolder(folder_id.clone())
            } else {
                Action::OpenLibraryFolder(Some(folder_id.clone()))
            });
        } else {
            app.actions.push(Action::Open(entry.page.clone()));
        }
    }
    if !app.library_expanded
        && !app.settings.sidebar_grid
        && response.double_clicked()
        && entry.folder.is_none()
        && !cover_took_click
        && let Some(uri) = entry_play_uri(app, entry)
    {
        app.actions.push(Action::PlayContext {
            uri,
            offset_uri: None,
            offset_index: None,
        });
    }
    entry_menu(app, response, entry, custom_order);
    crate::autoscroll::row(ui, response);
}

fn liked_entry(app: &App) -> Entry {
    let subtitle = match app.library.liked.total {
        Some(total) => app.locale.liked_song_count(total),
        None => gettext(app.locale, "Playlist").into_owned(),
    };
    let grid_subtitle = app
        .library
        .liked
        .total
        .map_or_else(String::new, |total| app.locale.song_count(total));
    Entry {
        image: None,
        grid_image: None,
        name: gettext(app.locale, "Liked Songs").into_owned(),
        subtitle,
        grid_subtitle,
        page: Page::LikedSongs,
        uri: String::new(),
        round: false,
        liked: true,
        owned: false,
        editable: false,
        playlist_index: None,
        folder: None,
        depth: 0,
        added_at: None,
    }
}

pub(crate) fn selected_sort(app: &App, shelf: Filter) -> LibrarySort {
    if let Some(sort) = app.settings.library_sort.get(&shelf).copied()
        && sort.supports(shelf)
    {
        return sort;
    }
    if shelf != Filter::Playlists {
        LibrarySort::Library
    } else if !app.settings.sidebar_order.is_empty() {
        LibrarySort::Local
    } else if app
        .rootlist
        .iter()
        .any(|row| matches!(row, crate::player::RootlistEntry::FolderStart { .. }))
    {
        LibrarySort::Spotify
    } else {
        LibrarySort::RecentlyPlayed
    }
}

/// Offer only the sort modes supported by this shelf and queue the selected change.
fn sort_menu(app: &mut App, ui: &mut egui::Ui, shelf: Filter, selected: LibrarySort) {
    let locale = app.locale;
    let labels = [
        (LibrarySort::Library, gettext(locale, "Library order")),
        (
            LibrarySort::RecentlyPlayed,
            gettext(locale, "Recently played"),
        ),
        (LibrarySort::Name, gettext(locale, "Alphabetical")),
        (
            LibrarySort::RecentlyAdded,
            gettext(locale, "Recently added"),
        ),
        (LibrarySort::Local, gettext(locale, "Local custom order")),
        (LibrarySort::Spotify, gettext(locale, "Original order")),
    ];
    let label = &labels
        .iter()
        .find(|(sort, _)| *sort == selected)
        .expect("sort label")
        .1;
    let response = theme::soft_button(ui, &app.palette, Some(Icon::ChevronDown), label, false);
    egui::Popup::menu(&response)
        .frame(super::widgets::menu_frame(&app.palette))
        .show(|ui| {
            let width = labels
                .iter()
                .map(|(_, label)| {
                    ui.painter()
                        .layout_no_wrap(label.to_string(), theme::regular(13.5), app.palette.text)
                        .size()
                        .x
                })
                .fold(140.0_f32, f32::max)
                + 52.0;
            ui.set_width(width.min(ui.ctx().content_rect().width() - 24.0));
            for (sort, label) in &labels {
                if (app.library_expanded
                    && app.expanded_library_filter.is_none()
                    && !matches!(sort, LibrarySort::RecentlyPlayed | LibrarySort::Name))
                    || !sort.supports(shelf)
                    || (*sort == LibrarySort::Library && shelf == Filter::Playlists)
                    || (*sort == LibrarySort::Local && app.settings.sidebar_order.is_empty())
                {
                    continue;
                }
                if super::widgets::menu_item(
                    ui,
                    &app.palette,
                    (*sort == selected).then_some(Icon::Check),
                    label,
                ) {
                    app.actions
                        .push(Action::SetLibrarySort { shelf, sort: *sort });
                }
            }
        });
}

fn saved_time(value: Option<&str>) -> Option<i64> {
    value
        .and_then(|text| text.parse::<jiff::Timestamp>().ok())
        .map(|time| time.as_millisecond())
}

/// Build the ranks once per frame, keeping the first occurrence just as
/// `position` did. Searching the whole order from a sort comparator makes
/// scrolling a large library quadratic even when only visible rows are drawn.
fn first_ranks<'a>(
    keys: impl Iterator<Item = &'a str>,
) -> std::collections::HashMap<&'a str, usize> {
    let mut ranks = std::collections::HashMap::new();
    for (rank, key) in keys.enumerate() {
        ranks.entry(key).or_insert(rank);
    }
    ranks
}

/// Applies the selected library order, then places pins first in their saved
/// order. New playlists precede a saved local arrangement, and pinned playlists
/// are shown at the top level rather than inside their folders.
fn order_entries(app: &App, shelf: Filter, sort: LibrarySort, entries: &mut [Entry]) {
    let pins = app.settings.library_pins();
    let pin_ranks = first_ranks(pins.iter().map(String::as_str));
    match sort {
        LibrarySort::Name => {
            // Each row sorts under the folders that hold it: its key is the
            // path of names down to it, so a folder's rows follow the folder
            // in name order and the folders sort among their siblings.
            let mut folders: Vec<(String, String)> = Vec::new();
            let paths: Vec<Vec<(String, String)>> = entries
                .iter()
                .map(|entry| {
                    folders.truncate(entry.depth as usize);
                    let key = (
                        entry.name.to_lowercase(),
                        match &entry.folder {
                            Some((id, _, _)) => id.clone(),
                            None => entry.uri.clone(),
                        },
                    );
                    let mut path = folders.clone();
                    path.push(key.clone());
                    if entry.folder.is_some() {
                        folders.push(key);
                    }
                    path
                })
                .collect();
            let mut order: Vec<usize> = (0..entries.len()).collect();
            order.sort_by(|a, b| paths[*a].cmp(&paths[*b]));
            permute(entries, &order);
        }
        LibrarySort::RecentlyPlayed => {
            let ranks = first_ranks(app.recent_contexts.iter().map(String::as_str));
            let liked_uri = app
                .user_id()
                .map(|id| format!("spotify:user:{id}:collection"));
            entries.sort_by_cached_key(|entry| {
                let key = if entry.liked {
                    liked_uri.as_deref()
                } else {
                    Some(entry.uri.as_str())
                };
                (
                    pin_ranks
                        .get(entry.ordering_key())
                        .copied()
                        .unwrap_or(usize::MAX),
                    key.and_then(|key| ranks.get(key))
                        .copied()
                        .unwrap_or(usize::MAX),
                )
            });
        }
        LibrarySort::RecentlyAdded => entries
            .sort_by_key(|entry| (entry.added_at.is_none(), std::cmp::Reverse(entry.added_at))),
        LibrarySort::Local => {
            let ranks = first_ranks(app.settings.sidebar_order.iter().map(String::as_str));
            entries.sort_by_cached_key(|entry| match ranks.get(entry.ordering_key()) {
                Some(&rank) => (1, rank),
                None => (0, entry.playlist_index.unwrap_or(0)),
            });
        }
        LibrarySort::Spotify if !entries.iter().any(|entry| entry.folder.is_some()) => {
            let ranks = first_ranks(app.rootlist.iter().filter_map(|row| match row {
                crate::player::RootlistEntry::Playlist(uri) => Some(uri.as_str()),
                _ => None,
            }));
            entries.sort_by_cached_key(|entry| {
                (
                    entry.liked,
                    ranks.get(entry.uri.as_str()).copied().unwrap_or(usize::MAX),
                )
            });
        }
        LibrarySort::Spotify => entries.sort_by_key(|entry| entry.liked),
        LibrarySort::Library => {}
    }
    if sort != LibrarySort::RecentlyPlayed && !pin_ranks.is_empty() {
        entries.sort_by_cached_key(|entry| {
            pin_ranks
                .get(entry.ordering_key())
                .copied()
                .unwrap_or(usize::MAX)
        });
    }
    if shelf == Filter::Playlists {
        for entry in entries {
            if app.settings.pinned_contexts.contains(&entry.uri) {
                entry.depth = 0;
            }
        }
    }
}

/// Puts `entries[order[i]]` at position `i`.
fn permute<T>(entries: &mut [T], order: &[usize]) {
    let mut place: Vec<usize> = vec![0; order.len()];
    for (to, &from) in order.iter().enumerate() {
        place[from] = to;
    }
    for start in 0..entries.len() {
        while place[start] != start {
            let to = place[start];
            entries.swap(start, to);
            place.swap(start, to);
        }
    }
}

#[derive(Clone, Copy)]
enum LibraryPresentation {
    Rail,
    Sidebar,
    Expanded,
}

pub fn expanded(app: &mut App, ui: &mut egui::Ui) {
    contents(app, ui, None, LibraryPresentation::Expanded);
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let room = ui.available_width();
    let rail_open = !app.settings.sidebar_visible && !app.library_expanded;
    let normal_open = app.settings.sidebar_visible && !app.library_expanded;
    let rail = egui::Panel::left("library-rail")
        .resizable(false)
        .default_size(RAIL_WIDTH)
        .size_range(RAIL_WIDTH..=RAIL_WIDTH)
        .show_separator_line(false)
        .frame(Frame::new().fill(app.palette.panel).inner_margin(Margin {
            left: 8,
            right: 8,
            top: (12.0
                + theme::titlebar_inset(ui.ctx())
                + super::linux_left_controls_inset(ui.ctx())) as i8,
            bottom: 8,
        }));
    super::animated_panel(ui, rail, "library-rail", rail_open, |ui| {
        contents(app, ui, None, LibraryPresentation::Rail)
    });
    let palette = app.palette;
    let expanded_art = has_expanded_art(app);
    let floating_art = app.settings.sidebar_grid && expanded_art;
    // The traffic lights float over the top-left of the sidebar now, so the
    // first nav row has to start below them.
    let top = 12
        + theme::titlebar_inset(ui.ctx()) as i8
        + super::linux_left_controls_inset(ui.ctx()) as i8;
    let beside = if app.show_queue_panel || app.show_lyrics_panel || app.show_friends_panel {
        theme::SIDE_PANEL_MIN_WIDTH
    } else {
        0.0
    };
    let fit = super::yielding_panel(
        ui.ctx(),
        "sidebar",
        super::SIDEBAR_MIN_WIDTH..=600.0,
        app.settings.sidebar_width,
        room - super::topbar::least_width(ui.ctx()) - beside,
    );
    let panel = egui::Panel::left("sidebar")
        .resizable(true)
        .default_size(app.settings.sidebar_width)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.panel).inner_margin(Margin {
            left: 12,
            right: 8,
            top,
            bottom: if expanded_art { 0 } else { 8 },
        }));
    let response = super::animated_panel(ui, panel, "sidebar", normal_open, |ui| {
        let art_rect = expanded_art.then(|| expanded_art_rect(ui));
        if let Some(rect) = art_rect.filter(|_| !floating_art) {
            reserve_expanded_art(ui, rect);
        }
        contents(
            app,
            ui,
            art_rect.filter(|_| floating_art),
            LibraryPresentation::Sidebar,
        );
        if let Some(rect) = art_rect {
            if floating_art {
                paint_grid_art_mask(app, ui, rect);
            }
            paint_expanded_art(app, ui, rect);
        }
    });
    let Some(response) = response else {
        return;
    };
    let width = response.response.rect.width();
    if super::panel_fully_open(ui.ctx(), "sidebar", normal_open)
        && (width - app.settings.sidebar_width).abs() > 1.0
        && super::panel_width_chosen(ui.ctx(), "sidebar", &fit)
    {
        app.settings.sidebar_width = width;
        app.actions.push(Action::SettingsChanged);
    }
}

fn expanded_art_rect(ui: &egui::Ui) -> Rect {
    let side = expanded_art_side(ui);
    Rect::from_min_size(
        pos2(
            ui.max_rect().left(),
            ui.max_rect().bottom() - EXPANDED_ART_GAP - side,
        ),
        Vec2::splat(side),
    )
}

fn reserve_expanded_art(ui: &mut egui::Ui, rect: Rect) {
    egui::Panel::bottom("sidebar-art-space")
        .exact_size(rect.height() + EXPANDED_ART_GAP)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new())
        .show(ui, |_| {});
}

/// In grid mode content continues behind the shared fixed artwork.
fn paint_grid_art_mask(app: &App, ui: &egui::Ui, rect: Rect) {
    let bottom_fade_rect = Rect::from_min_max(
        pos2(ui.max_rect().left(), rect.bottom() - 64.0),
        pos2(ui.max_rect().right(), rect.bottom()),
    );
    super::widgets::paint_vertical_gradient(
        ui,
        bottom_fade_rect,
        egui::Color32::TRANSPARENT,
        app.palette.panel,
    );
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(ui.max_rect().left(), rect.bottom()),
            ui.max_rect().right_bottom(),
        ),
        0.0,
        app.palette.panel,
    );
}

fn has_expanded_art(app: &App) -> bool {
    app.settings.art_expanded
        && app
            .now_playing()
            .is_some_and(|now| now.art_url.is_some() || now.art_small.is_some())
}

fn expanded_art_side(ui: &egui::Ui) -> f32 {
    ui.max_rect()
        .width()
        .min(ui.max_rect().height() * 0.45)
        .max(80.0)
}

fn paint_expanded_art(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let Some(now) = app.now_playing() else {
        return;
    };
    let Some(url) = now.art_url.clone().or_else(|| now.art_small.clone()) else {
        return;
    };
    let album_id = now.album_id.clone();
    let show_id = now.show_id.clone();
    let palette = app.palette;
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 0],
            blur: 28,
            spread: 0,
            color: egui::Color32::from_black_alpha(if palette.dark { 120 } else { 40 }),
        }
        .as_shape(rect, egui::CornerRadius::same(8)),
    );
    super::widgets::playing_cover(
        ui,
        &palette,
        app.backend.art(),
        "sidebar-art",
        Some(&url),
        rect,
        8.0,
    );
    let art = ui.interact(rect, egui::Id::new("sidebar-art"), Sense::click());
    let chevron_rect = Rect::from_center_size(
        pos2(rect.right() - 16.0, rect.top() + 16.0),
        Vec2::splat(20.0),
    );
    let over_chevron = ui.rect_contains_pointer(chevron_rect);
    if art.hovered() || over_chevron {
        let chevron = ui.interact(
            chevron_rect,
            egui::Id::new("sidebar-art-collapse"),
            Sense::click(),
        );
        ui.painter().circle_filled(
            chevron_rect.center(),
            10.0,
            palette.panel.gamma_multiply(0.9),
        );
        Icon::ChevronDown.image(palette.text, 14.0).paint_at(
            ui,
            Rect::from_center_size(chevron_rect.center(), Vec2::splat(14.0)),
        );
        if chevron.clicked() {
            app.settings.art_expanded = false;
            app.actions.push(Action::SettingsChanged);
        }
    }
    if art.clicked() && !over_chevron {
        if let Some(id) = album_id {
            app.actions.push(Action::Open(Page::Album(id)));
        } else if let Some(id) = show_id {
            app.actions.push(Action::Open(Page::Show(id)));
        }
    }
}

/// Project the playlist shelf without changing its saved order or pins.
/// The Spotify order keeps the folder tree; ownership filtering then hides
/// playlists the account does not own and folders left empty, with counts
/// reflecting the visible rows. Text search stays flat so matches in
/// collapsed folders remain reachable. Liked Songs belongs to the account.
fn playlist_rows(app: &App, sort: LibrarySort, needle: &str, entries: &mut Vec<Entry>) {
    playlist_rows_with_creator(
        app,
        sort,
        needle,
        if app.settings.library_by_you {
            LibraryCreator::You
        } else {
            LibraryCreator::All
        },
        entries,
    );
}

fn playlist_rows_with_creator(
    app: &App,
    sort: LibrarySort,
    needle: &str,
    creator: LibraryCreator,
    entries: &mut Vec<Entry>,
) {
    let liked = liked_entry(app);
    if creator != LibraryCreator::Spotify
        && (needle.is_empty() || liked.name.to_lowercase().contains(needle))
    {
        entries.push(liked);
    }
    let user_id = app.user_id().filter(|id| !id.is_empty());
    // Name keeps playlists inside their folders, as Spotify does, and sorts
    // each folder on its own (#651).
    let folders = match sort {
        LibrarySort::Spotify => true,
        LibrarySort::Name => app
            .rootlist
            .iter()
            .any(|row| matches!(row, crate::player::RootlistEntry::FolderStart { .. })),
        _ => false,
    };
    if folders && needle.is_empty() {
        folder_rows_with_creator(app, user_id.unwrap_or(""), creator, entries);
    } else if let Some(playlists) = app.library.playlists.get() {
        for (index, playlist) in playlists.iter().enumerate() {
            if !app.discovery_uri_available(&playlist.uri) {
                continue;
            }
            if !creator_matches(playlist, user_id, creator) {
                continue;
            }
            if !needle.is_empty() && !playlist.name.to_lowercase().contains(needle) {
                continue;
            }
            entries.push(playlist_entry(
                app.locale,
                playlist,
                index,
                user_id.unwrap_or(""),
                app.can_edit_playlist(playlist),
                0,
                EntryArt::of(app),
            ));
        }
    }
}

/// Playlist rows in account order, including collapsible folders (#95).
/// With the By You filter only owned playlists are shown; folders left
/// empty are hidden and their counts reflect the visible rows.
#[cfg(all(test, feature = "demo"))]
fn folder_rows(app: &App, user_id: &str, entries: &mut Vec<Entry>) {
    folder_rows_with_creator(
        app,
        user_id,
        if app.settings.library_by_you {
            LibraryCreator::You
        } else {
            LibraryCreator::All
        },
        entries,
    );
}

fn creator_matches(
    playlist: &crate::api::models::Playlist,
    user_id: Option<&str>,
    creator: LibraryCreator,
) -> bool {
    match creator {
        LibraryCreator::All => true,
        LibraryCreator::You => user_id.is_some_and(|id| playlist.owned_by(id)),
        LibraryCreator::Spotify => playlist.owner.id.as_deref() == Some("spotify"),
    }
}

fn folder_rows_with_creator(
    app: &App,
    user_id: &str,
    creator: LibraryCreator,
    entries: &mut Vec<Entry>,
) {
    use crate::player::RootlistEntry;
    let Some(playlists) = app.library.playlists.get() else {
        return;
    };
    let by_uri: std::collections::HashMap<&str, (usize, &crate::api::models::Playlist)> = playlists
        .iter()
        .enumerate()
        .map(|(index, playlist)| (playlist.uri.as_str(), (index, playlist)))
        .collect();
    let by_you = creator != LibraryCreator::All;
    let owner = app.user_id().filter(|id| !id.is_empty());
    let visible =
        |playlist: &crate::api::models::Playlist| creator_matches(playlist, owner, creator);
    let mut depth = 0u8;
    // Rows inside a rolled-up folder stay off the list; the stack knows
    // how deep the rolled-up one sits.
    let mut hidden_from: Option<u8> = None;
    // Folders emptied by the ownership filter are skipped with their whole
    // subtree; the depth below remembers where the skipped folder started.
    let mut skipped_from: Option<u8> = None;
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for row in &app.rootlist {
        match row {
            RootlistEntry::FolderStart { id, name } => {
                if skipped_from.is_some() || hidden_from.is_some() {
                    depth += 1;
                    continue;
                }
                let count = if by_you {
                    folder_visible_playlists(&app.rootlist, &by_uri, &visible, id)
                } else {
                    folder_playlists(&app.rootlist, id)
                };
                if by_you && count == 0 {
                    skipped_from = Some(depth);
                    depth += 1;
                    continue;
                }
                let collapsed = app.collapsed_folders.contains(id);
                entries.push(Entry {
                    image: None,
                    grid_image: None,
                    name: if name.is_empty() {
                        gettext(app.locale, "Folder").into_owned()
                    } else {
                        name.clone()
                    },
                    subtitle: app.locale.folder_playlist_count(count as u32),
                    grid_subtitle: app.locale.playlist_count(count as u32),
                    page: Page::Home,
                    uri: String::new(),
                    round: false,
                    liked: false,
                    owned: false,
                    editable: false,
                    playlist_index: None,
                    folder: Some((id.clone(), Some(collapsed), count)),
                    depth,
                    added_at: None,
                });
                if collapsed {
                    hidden_from = Some(depth);
                }
                depth += 1;
            }
            RootlistEntry::FolderEnd => {
                depth = depth.saturating_sub(1);
                if skipped_from == Some(depth) {
                    skipped_from = None;
                }
                if hidden_from == Some(depth) {
                    hidden_from = None;
                }
            }
            RootlistEntry::Playlist(uri) => {
                if !app.discovery_uri_available(uri) {
                    continue;
                }
                if skipped_from.is_some() {
                    continue;
                }
                let Some((index, playlist)) = by_uri.get(uri.as_str()) else {
                    continue;
                };
                if !visible(playlist) {
                    continue;
                }
                if !seen.insert(uri.as_str()) {
                    continue;
                }
                if hidden_from.is_some() && !app.settings.pinned_contexts.contains(uri) {
                    continue;
                }
                entries.push(playlist_entry(
                    app.locale,
                    playlist,
                    *index,
                    user_id,
                    app.can_edit_playlist(playlist),
                    depth,
                    EntryArt::of(app),
                ));
            }
        }
    }
    // Playlists the rootlist has not met yet, the newly followed, wait at
    // the end rather than vanish.
    for (index, playlist) in playlists.iter().enumerate() {
        if !visible(playlist) {
            continue;
        }
        if !seen.contains(playlist.uri.as_str()) {
            entries.push(playlist_entry(
                app.locale,
                playlist,
                index,
                user_id,
                app.can_edit_playlist(playlist),
                0,
                EntryArt::of(app),
            ));
        }
    }
}

/// Project the playlist shelf without changing its saved order or pins.
/// Browsing shows immediate children; search includes descendants. Ownership
/// filtering hides empty folders. Liked Songs belongs at the library root.
fn folder_contents_with_creator(
    app: &App,
    needle: &str,
    creator: LibraryCreator,
    entries: &mut Vec<Entry>,
) {
    let liked = liked_entry(app);
    if app.library_navigation.folder.is_none()
        && creator != LibraryCreator::Spotify
        && (needle.is_empty() || liked.name.to_lowercase().contains(needle))
    {
        entries.push(liked);
    }
    folder_level_rows_with_creator(app, app.user_id().unwrap_or(""), creator, needle, entries);
}

fn folder_level_rows_with_creator(
    app: &App,
    user_id: &str,
    creator: LibraryCreator,
    needle: &str,
    entries: &mut Vec<Entry>,
) {
    use crate::player::RootlistEntry;
    let Some(playlists) = app.library.playlists.get() else {
        return;
    };
    let by_uri: std::collections::HashMap<&str, (usize, &crate::api::models::Playlist)> = playlists
        .iter()
        .enumerate()
        .map(|(index, playlist)| (playlist.uri.as_str(), (index, playlist)))
        .collect();
    let visible = |playlist: &crate::api::models::Playlist| {
        creator_matches(playlist, app.user_id().filter(|id| !id.is_empty()), creator)
    };
    let current = app.library_navigation.folder.as_deref();
    let mut path: Vec<&str> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for row in &app.rootlist {
        let in_scope = if needle.is_empty() {
            path.last().copied() == current
        } else {
            current.is_none_or(|id| path.contains(&id))
        };
        match row {
            RootlistEntry::FolderStart { id, name } => {
                if in_scope && (needle.is_empty() || name.to_lowercase().contains(needle)) {
                    let count = if creator == LibraryCreator::All {
                        folder_playlists(&app.rootlist, id)
                    } else {
                        folder_visible_playlists(&app.rootlist, &by_uri, &visible, id)
                    };
                    if creator == LibraryCreator::All || count > 0 {
                        entries.push(Entry {
                            image: None,
                            grid_image: None,
                            name: if name.is_empty() {
                                gettext(app.locale, "Folder").into_owned()
                            } else {
                                name.clone()
                            },
                            subtitle: app.locale.folder_playlist_count(count as u32),
                            grid_subtitle: app.locale.playlist_count(count as u32),
                            page: Page::Home,
                            uri: String::new(),
                            round: false,
                            liked: false,
                            owned: false,
                            editable: false,
                            playlist_index: None,
                            folder: Some((id.clone(), None, count)),
                            depth: 0,
                            added_at: None,
                        });
                    }
                }
                path.push(id);
            }
            RootlistEntry::FolderEnd => {
                path.pop();
            }
            RootlistEntry::Playlist(uri) => {
                if !seen.insert(uri.as_str()) {
                    continue;
                }
                let pinned_at_root =
                    current.is_none() && app.settings.pinned_contexts.contains(uri);
                if !in_scope && !pinned_at_root {
                    continue;
                }
                if let Some((index, playlist)) = by_uri.get(uri.as_str())
                    && visible(playlist)
                    && app.discovery_uri_available(uri)
                    && (needle.is_empty() || playlist.name.to_lowercase().contains(needle))
                {
                    entries.push(playlist_entry(
                        app.locale,
                        playlist,
                        *index,
                        user_id,
                        app.can_edit_playlist(playlist),
                        0,
                        EntryArt::of(app),
                    ));
                }
            }
        }
    }
    // Unlisted, newly followed playlists have no known folder yet.
    if current.is_none() {
        for (index, playlist) in playlists.iter().enumerate() {
            if !seen.contains(playlist.uri.as_str())
                && visible(playlist)
                && app.discovery_uri_available(&playlist.uri)
                && (needle.is_empty() || playlist.name.to_lowercase().contains(needle))
            {
                entries.push(playlist_entry(
                    app.locale,
                    playlist,
                    index,
                    user_id,
                    app.can_edit_playlist(playlist),
                    0,
                    EntryArt::of(app),
                ));
            }
        }
    }
}

/// How many playlists a folder holds that pass the ownership filter,
/// nested ones included. Counts occurrences like `folder_playlists`.
fn folder_visible_playlists(
    rootlist: &[crate::player::RootlistEntry],
    by_uri: &std::collections::HashMap<&str, (usize, &crate::api::models::Playlist)>,
    visible: &impl Fn(&crate::api::models::Playlist) -> bool,
    id: &str,
) -> usize {
    use crate::player::RootlistEntry;
    let mut counting = false;
    let mut depth = 0usize;
    let mut count = 0;
    for row in rootlist {
        match row {
            RootlistEntry::FolderStart { id: this, .. } => {
                if counting {
                    depth += 1;
                } else if this == id {
                    counting = true;
                    depth = 1;
                }
            }
            RootlistEntry::FolderEnd if counting => {
                depth -= 1;
                if depth == 0 {
                    return count;
                }
            }
            RootlistEntry::Playlist(uri)
                if counting
                    && by_uri
                        .get(uri.as_str())
                        .is_some_and(|(_, playlist)| visible(playlist)) =>
            {
                count += 1;
            }
            _ => {}
        }
    }
    count
}

/// How many playlists a folder holds, nested ones included.
fn folder_playlists(rootlist: &[crate::player::RootlistEntry], id: &str) -> usize {
    use crate::player::RootlistEntry;
    let mut counting = false;
    let mut depth = 0usize;
    let mut count = 0;
    for row in rootlist {
        match row {
            RootlistEntry::FolderStart { id: this, .. } => {
                if counting {
                    depth += 1;
                } else if this == id {
                    counting = true;
                    depth = 1;
                }
            }
            RootlistEntry::FolderEnd if counting => {
                depth -= 1;
                if depth == 0 {
                    return count;
                }
            }
            RootlistEntry::Playlist(_) if counting => count += 1,
            _ => {}
        }
    }
    count
}

/// The artwork widths a row and a grid card ask for on this display.
#[derive(Clone, Copy)]
struct EntryArt {
    row: u32,
    grid: u32,
}

impl EntryArt {
    fn of(app: &App) -> Self {
        Self {
            row: app.art_px(ROW_ART),
            grid: app.art_px(super::widgets::CARD_ART),
        }
    }
}

fn playlist_entry(
    locale: Locale,
    playlist: &crate::api::models::Playlist,
    index: usize,
    user_id: &str,
    editable: bool,
    depth: u8,
    art: EntryArt,
) -> Entry {
    Entry {
        image: pick_image(&playlist.images, art.row).map(str::to_string),
        grid_image: pick_image(&playlist.images, art.grid).map(str::to_string),
        name: playlist.name.clone(),
        // Translators: {owner} is the name of the playlist's owner.
        subtitle: gettext(locale, "Playlist • {owner}").replace("{owner}", playlist.owner_name()),
        grid_subtitle: playlist.owner_name().to_string(),
        page: Page::Playlist(playlist.id.clone()),
        uri: playlist.uri.clone(),
        round: false,
        liked: false,
        owned: playlist.owned_by(user_id),
        editable,
        playlist_index: Some(index),
        folder: None,
        depth,
        added_at: None,
    }
}

fn nav_row(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
    active: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let color = if active || response.hovered() {
            palette.text
        } else {
            palette.secondary
        };
        let icon_rect =
            Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(22.0));
        icon.image(color, 22.0).paint_at(ui, icon_rect);
        ui.painter().text(
            pos2(rect.left() + 46.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            theme::bold(15.0),
            color,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), active, label)
    });
    theme::focus_ring(ui, &response);
    response
}

fn library_search_activity(ui: &egui::Ui, response: &egui::Response, row: Rect) -> bool {
    // Focus queries also lock the context, so read them before the input callback.
    let focused = response.has_focus();
    response.changed()
        || response.context_menu_opened()
        || ui.input(|input| {
            (input.pointer.any_pressed()
                && input
                    .pointer
                    .interact_pos()
                    .is_some_and(|pos| row.contains(pos)))
                || (focused
                    && input.events.iter().any(|event| {
                        matches!(
                            event,
                            egui::Event::Key { pressed: true, .. }
                                | egui::Event::Text(_)
                                | egui::Event::Paste(_)
                        )
                    }))
        })
}

fn library_round_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
    size: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    ui.painter().circle_filled(
        rect.center(),
        size / 2.0,
        if response.hovered() {
            palette.surface_hover
        } else {
            palette.surface
        },
    );
    let icon_size = size * 0.55;
    icon.image(palette.text, icon_size).paint_at(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(icon_size)),
    );
    theme::focus_ring(ui, &response);
    response.on_hover_text(label)
}

fn rail_control(ui: &mut egui::Ui, palette: &Palette, icon: Icon, label: &str) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(((ui.available_width() - 40.0) / 2.0).max(0.0));
        library_round_button(ui, palette, icon, label, 40.0)
    })
    .inner
}

/// The same creation menu in the cover rail, sidebar and expanded header.
fn create_control(app: &mut App, ui: &mut egui::Ui, presentation: LibraryPresentation) {
    let rail = matches!(presentation, LibraryPresentation::Rail);
    let expanded = matches!(presentation, LibraryPresentation::Expanded);
    let palette = app.palette;
    let create = if expanded {
        theme::soft_button(
            ui,
            &palette,
            Some(Icon::Plus),
            &gettext(app.locale, "Create"),
            false,
        )
    } else if rail {
        rail_control(ui, &palette, Icon::Plus, &gettext(app.locale, "Create"))
    } else {
        theme::icon_button(
            ui,
            Icon::Plus,
            16.0,
            palette.secondary,
            palette.text,
            "Create",
        )
    };
    egui::Popup::menu(&create)
        .frame(super::widgets::menu_frame(&palette))
        .show(|ui| {
            ui.set_width(160.0);
            if super::widgets::menu_item_enabled(
                ui,
                &palette,
                Some(Icon::ListMusic),
                "Playlist",
                !app.playlist_busy,
            ) {
                app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
                    name: String::new(),
                    description: String::new(),
                    cover: Default::default(),
                    public: false,
                    add_uris: Vec::new(),
                }));
            }
            if super::widgets::menu_item(ui, &palette, Some(Icon::Users), "Blend") {
                app.actions.push(Action::ShowDialog(Dialog::CreateBlend));
            }
            if super::widgets::menu_item(ui, &palette, Some(Icon::Folder), "Folder") {
                app.actions.push(Action::ShowDialog(Dialog::CreateFolder {
                    name: "New folder".into(),
                }));
            }
            if app
                .user
                .as_ref()
                .is_some_and(|user| user.product.as_deref() == Some("premium"))
                && app.jam.session.is_none()
                && super::widgets::menu_item_enabled(
                    ui,
                    &palette,
                    Some(Icon::Jam),
                    "Jam",
                    !app.jam.busy,
                )
            {
                app.actions
                    .push(Action::Jam(crate::model::JamAction::Start));
            }
        });
}

fn library_heading(app: &mut App, ui: &mut egui::Ui, expanded: bool) {
    let palette = app.palette;
    if expanded && app.library_navigation.folder.is_some() {
        folder_navigation_header(app, ui, LibraryPresentation::Expanded);
        return;
    }
    if expanded {
        theme::text(
            ui,
            gettext(app.locale, "Your Library"),
            theme::bold(18.0),
            palette.text,
        );
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
        let label = gettext(app.locale, "Collapse Your Library");
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label.as_ref())
        });
        let reveal = ui.ctx().animate_bool_with_time(
            ui.id().with("library-collapse-hover"),
            response.hovered() || response.has_focus(),
            crate::motion::seconds(ui.ctx(), 0.16),
        );
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(22.0));
        Icon::Library
            .image(palette.secondary.gamma_multiply(1.0 - reveal), 22.0)
            .paint_at(ui, icon_rect);
        Icon::LibraryCollapse
            .image(palette.text.gamma_multiply(reveal), 22.0)
            .paint_at(ui, icon_rect);
        theme::focus_ring(ui, &response);
        if response.on_hover_text(label).clicked() {
            app.actions.push(Action::ToggleSidebar);
        }
        let (title_rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width().max(0.0), 32.0), Sense::hover());
        let title = if title_rect.width() >= 95.0 {
            gettext(app.locale, "Your Library")
        } else {
            gettext(app.locale, "Library")
        };
        crate::bidi::paint_line(
            &ui.painter()
                .with_clip_rect(title_rect.intersect(ui.clip_rect())),
            title_rect.left(),
            title_rect.right(),
            title_rect.center().y,
            &title,
            theme::bold(15.0),
            palette.text,
        );
    });
}

fn library_header(app: &mut App, ui: &mut egui::Ui, expanded: bool) -> bool {
    let palette = app.palette;
    let mut search_requested = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if theme::icon_button(
                ui,
                if expanded {
                    Icon::LibraryRestore
                } else {
                    Icon::LibraryExpand
                },
                18.0,
                palette.secondary,
                palette.text,
                &if expanded {
                    gettext(app.locale, "Restore Your Library")
                } else {
                    gettext(app.locale, "Expand Your Library")
                },
            )
            .clicked()
            {
                app.actions.push(Action::ToggleLibraryExpanded);
            }
            if !expanded {
                library_view_toggle(app, ui);
            }
            create_control(
                app,
                ui,
                if expanded {
                    LibraryPresentation::Expanded
                } else {
                    LibraryPresentation::Sidebar
                },
            );
            let has_query = !app.library.filter.is_empty();
            if !expanded
                && theme::icon_button(
                    ui,
                    if has_query { Icon::X } else { Icon::Search },
                    16.0,
                    if has_query {
                        palette.accent
                    } else {
                        palette.secondary
                    },
                    palette.text,
                    &if has_query {
                        gettext(app.locale, "Clear library search")
                    } else {
                        gettext(app.locale, "Search Your Library")
                    },
                )
                .clicked()
            {
                if has_query {
                    app.library.filter.clear();
                }
                search_requested = true;
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                library_heading(app, ui, expanded)
            });
        });
    });
    search_requested
}

fn library_view_toggle(app: &mut App, ui: &mut egui::Ui) {
    let grid = app.settings.sidebar_grid;
    let (icon, label) = if grid {
        (Icon::LayoutList, gettext(app.locale, "Show as list"))
    } else {
        (Icon::LayoutGrid, gettext(app.locale, "Show as grid"))
    };
    if theme::icon_button(
        ui,
        icon,
        16.0,
        app.palette.secondary,
        app.palette.text,
        &label,
    )
    .clicked()
    {
        app.actions.push(Action::SetLibraryGrid(!grid));
    }
}

fn shelf_available(app: &App, shelf: Filter) -> bool {
    match shelf {
        Filter::Podcasts => app.podcasts_available(),
        Filter::Audiobooks => app.audiobooks_available(),
        _ => true,
    }
}

fn expanded_sort(app: &App, shelf: Filter) -> LibrarySort {
    let sort = selected_sort(app, shelf);
    if app.library_expanded
        && app.expanded_library_filter.is_none()
        && !matches!(sort, LibrarySort::RecentlyPlayed | LibrarySort::Name)
    {
        LibrarySort::RecentlyPlayed
    } else {
        sort
    }
}

fn expanded_library_search(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let id = egui::Id::new("expanded-library-show-search");
    let now = ui.input(|input| input.time);
    let mut open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    let mut last_input = ui
        .data(|data| data.get_temp::<f64>(id.with("last-input")))
        .unwrap_or(now);
    let reveal = ui.ctx().animate_bool_with_time(
        id.with("animation"),
        open,
        crate::motion::seconds(ui.ctx(), 0.18),
    );
    if open || reveal > 0.01 {
        let target = (ui.available_width() * 0.6).clamp(100.0, 300.0);
        let width = egui::lerp(80.0..=target, reveal);
        let response = super::widgets::compact_search_field(
            ui,
            &palette,
            app.locale,
            egui::Id::new("expanded-library-search"),
            &mut app.library_navigation.search,
            &gettext(
                app.locale,
                if app.library_navigation.folder.is_some() {
                    "Search in this folder"
                } else {
                    "Search in Your Library"
                },
            ),
            width,
        );
        if open && reveal < 1.0 {
            response.request_focus();
        }
        if library_search_activity(ui, &response, response.rect.expand2(vec2(34.0, 2.0))) {
            last_input = now;
        }
        if app.library_navigation.search.is_empty() {
            let rect = Rect::from_center_size(
                pos2(response.rect.right() + 13.0, response.rect.center().y),
                Vec2::splat(27.0),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            if theme::icon_button(
                &mut child,
                Icon::X,
                15.0,
                palette.secondary,
                palette.text,
                &gettext(app.locale, "Close library search"),
            )
            .clicked()
            {
                open = false;
            }
        }
        if now - last_input >= LIBRARY_SEARCH_IDLE_SECONDS
            || (response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)))
        {
            open = false;
        }
        if !open {
            response.surrender_focus();
        }
    } else if theme::icon_button(
        ui,
        Icon::Search,
        16.0,
        if app.library_navigation.search.is_empty() {
            palette.secondary
        } else {
            palette.accent
        },
        palette.text,
        &gettext(app.locale, "Search Your Library"),
    )
    .clicked()
    {
        open = true;
        last_input = now;
        ui.ctx().request_repaint();
    }
    ui.data_mut(|data| {
        data.insert_temp(id, open);
        data.insert_temp(id.with("last-input"), last_input);
    });
    if open {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(
                (LIBRARY_SEARCH_IDLE_SECONDS - (now - last_input)).max(0.01),
            ));
    }
}

fn creator_group(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let parent = gettext(app.locale, "Playlists");
    let child = if app.expanded_library_creator == LibraryCreator::You {
        gettext(app.locale, "By You")
    } else {
        gettext(app.locale, "By Spotify")
    };
    let font = theme::medium(13.0);
    let parent_galley =
        crate::bidi::layout_line(ui.painter(), parent.as_ref(), font.clone(), palette.window);
    let child_galley = crate::bidi::layout_line(ui.painter(), child.as_ref(), font, palette.window);
    let padding = vec2(palette.style.chip_padding[0], palette.style.chip_padding[1]);
    let parent_width = parent_galley.size().x + padding.x * 2.0;
    let child_width = child_galley.size().x + padding.x * 2.0;
    let height = parent_galley.size().y.max(child_galley.size().y) + padding.y * 2.0;
    let (rect, _) =
        ui.allocate_exact_size(vec2(parent_width + child_width, height), Sense::hover());
    let left = Rect::from_min_size(rect.min, vec2(parent_width, height));
    let right = Rect::from_min_max(pos2(left.right(), rect.top()), rect.max);
    let parent_response = ui.interact(left, ui.id().with("creator-group-parent"), Sense::click());
    let child_response = ui.interact(right, ui.id().with("creator-group-child"), Sense::click());
    parent_response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), parent.as_ref())
    });
    child_response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), child.as_ref())
    });
    let radius = palette
        .style
        .chip_radius
        .map(f32::from)
        .unwrap_or(height / 2.0);
    let background = palette.text.lerp_to_gamma(
        palette.window,
        if child_response.hovered() { 0.10 } else { 0.20 },
    );
    ui.painter().rect_filled(rect, radius, background);
    ui.painter().rect_filled(left, radius, palette.text);
    ui.painter().galley(
        left.center() - parent_galley.size() / 2.0,
        parent_galley,
        palette.window,
    );
    ui.painter().galley(
        right.center() - child_galley.size() / 2.0,
        child_galley,
        palette.window,
    );
    theme::focus_ring(ui, &parent_response);
    theme::focus_ring(ui, &child_response);
    if parent_response.clicked() || child_response.clicked() {
        app.actions.push(Action::SetExpandedLibraryFilter {
            shelf: Some(Filter::Playlists),
            creator: LibraryCreator::All,
        });
    }
}

fn expanded_filter_row(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let shelf = app.expanded_library_filter.unwrap_or_default();
            let sort = expanded_sort(app, shelf);
            sort_menu(app, ui, shelf, sort);
            expanded_library_search(app, ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                super::widgets::chip_row_immediate(
                    ui,
                    ui.make_persistent_id("expanded-library-chips"),
                    palette.window,
                    |ui| {
                        if app.expanded_library_filter.is_some()
                            && library_round_button(
                                ui,
                                &palette,
                                Icon::X,
                                &gettext(locale, "Show all library items"),
                                30.0,
                            )
                            .clicked()
                        {
                            app.actions.push(Action::SetExpandedLibraryFilter {
                                shelf: None,
                                creator: LibraryCreator::All,
                            });
                        }
                        if app.expanded_library_creator != LibraryCreator::All {
                            ui.spacing_mut().item_spacing.x = 0.0;
                        }
                        let grouped = app.expanded_library_filter == Some(Filter::Playlists)
                            && app.expanded_library_creator != LibraryCreator::All;
                        if grouped {
                            creator_group(app, ui);
                        }
                        for (shelf, label) in [
                            (Filter::Playlists, gettext(locale, "Playlists")),
                            (Filter::Albums, gettext(locale, "Albums")),
                            (Filter::Artists, gettext(locale, "Artists")),
                            (Filter::Podcasts, gettext(locale, "Podcasts")),
                            (Filter::Audiobooks, gettext(locale, "Audiobooks")),
                        ] {
                            if grouped
                                || !shelf_available(app, shelf)
                                || app
                                    .expanded_library_filter
                                    .is_some_and(|selected| selected != shelf)
                            {
                                continue;
                            }
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                &label,
                                app.expanded_library_filter == Some(shelf),
                            )
                            .clicked()
                            {
                                app.actions.push(Action::SetExpandedLibraryFilter {
                                    shelf: Some(shelf),
                                    creator: LibraryCreator::All,
                                });
                            }
                        }
                        if !grouped && app.expanded_library_filter == Some(Filter::Playlists) {
                            for (creator, label) in [
                                (LibraryCreator::You, gettext(locale, "By You")),
                                (LibraryCreator::Spotify, gettext(locale, "By Spotify")),
                            ] {
                                let current = app.expanded_library_creator;
                                if current != LibraryCreator::All && current != creator {
                                    continue;
                                }
                                if theme::soft_button(
                                    ui,
                                    &palette,
                                    None,
                                    &label,
                                    current == creator,
                                )
                                .clicked()
                                {
                                    app.actions.push(Action::SetExpandedLibraryFilter {
                                        shelf: Some(Filter::Playlists),
                                        creator: if current == creator {
                                            LibraryCreator::All
                                        } else {
                                            creator
                                        },
                                    });
                                }
                            }
                        }
                    },
                );
            });
        });
    });
}

fn library_scroll_salt<'a>(
    app: &'a App,
    filter: Filter,
    sort: LibrarySort,
    needle: &'a str,
    presentation: LibraryPresentation,
) -> impl egui::AsIdSalt + 'a {
    (
        "sidebar-list",
        app.user_id(),
        if matches!(presentation, LibraryPresentation::Sidebar) {
            None
        } else {
            app.library_navigation.folder.as_deref()
        },
        format!("{filter:?}-{sort:?}"),
        needle,
        (
            matches!(presentation, LibraryPresentation::Rail),
            matches!(presentation, LibraryPresentation::Expanded),
            app.settings.sidebar_grid,
            app.settings.sidebar_compact,
        ),
    )
}

fn folder_navigation_header(app: &mut App, ui: &mut egui::Ui, presentation: LibraryPresentation) {
    let Some(folder) = app.library_navigation.folder.as_deref() else {
        return;
    };
    let Some(path) = crate::player::library_folder_path(&app.rootlist, folder) else {
        return;
    };
    let path: Vec<_> = path
        .into_iter()
        .map(|(id, name)| {
            (
                id.to_owned(),
                if name.is_empty() {
                    gettext(app.locale, "Folder").into_owned()
                } else {
                    name.to_owned()
                },
            )
        })
        .collect();
    let parent = path.iter().rev().nth(1).map(|(id, _)| id.clone());
    let palette = app.palette;
    if matches!(presentation, LibraryPresentation::Rail) {
        if rail_control(ui, &palette, Icon::ArrowLeft, &gettext(app.locale, "Back")).clicked() {
            app.actions.push(Action::OpenLibraryFolder(parent));
        }
        ui.add_space(6.0);
    } else {
        if theme::icon_button(
            ui,
            Icon::ArrowLeft,
            18.0,
            palette.secondary,
            palette.text,
            &gettext(app.locale, "Back"),
        )
        .clicked()
        {
            app.actions.push(Action::OpenLibraryFolder(parent));
        }
        let height = ui
            .spacing()
            .interact_size
            .y
            .max(ui.fonts_mut(|fonts| fonts.row_height(&theme::bold(18.0))));
        let area = egui::ScrollArea::horizontal()
            .id_salt((
                "folder-breadcrumbs",
                app.user_id(),
                &app.library_navigation.folder,
            ))
            .max_height(height)
            .min_scrolled_height(height)
            .content_margin(Margin::ZERO)
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
        crate::autoscroll::show(ui, area, egui::Vec2b::new(true, false), |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if theme::link(
                    ui,
                    gettext(app.locale, "Your Library").as_ref(),
                    theme::bold(18.0),
                    palette.secondary,
                )
                .clicked()
                {
                    app.actions.push(Action::OpenLibraryFolder(None));
                }
                for (index, (id, name)) in path.iter().enumerate() {
                    ui.add(Icon::ChevronRight.image(palette.secondary, 14.0));
                    if index + 1 == path.len() {
                        theme::text(ui, name, theme::bold(18.0), palette.text);
                    } else if theme::link(ui, name, theme::regular(18.0), palette.secondary)
                        .clicked()
                    {
                        app.actions
                            .push(Action::OpenLibraryFolder(Some(id.clone())));
                    }
                }
            });
        });
    }
}

fn contents(
    app: &mut App,
    ui: &mut egui::Ui,
    grid_art: Option<Rect>,
    presentation: LibraryPresentation,
) {
    if app
        .library_navigation
        .folder
        .as_deref()
        .is_some_and(|id| crate::player::library_folder_path(&app.rootlist, id).is_none())
    {
        app.library_navigation.navigate(None);
    }
    let collapsed = matches!(presentation, LibraryPresentation::Rail);
    let expanded = matches!(presentation, LibraryPresentation::Expanded);
    let palette = app.palette;
    let page = app.page().clone();
    let locale = app.locale;
    if !collapsed && !expanded {
        ui.add_space(4.0);
        if nav_row(
            ui,
            &palette,
            Icon::House,
            &gettext(locale, "Home"),
            page == Page::Home,
        )
        .clicked()
        {
            app.actions.push(Action::Open(Page::Home));
        }
        if nav_row(
            ui,
            &palette,
            Icon::Search,
            &gettext(locale, "Search"),
            matches!(page, Page::Search | Page::Browse(_)),
        )
        .clicked()
        {
            app.actions.push(Action::FocusSearch);
        }
        ui.add_space(10.0);
        ui.painter().hline(
            ui.max_rect().x_range().shrink(4.0),
            ui.cursor().top(),
            egui::Stroke::new(1.0, palette.outline),
        );
        ui.add_space(10.0);
    }
    let filter_id = egui::Id::new("sidebar-filter");
    #[cfg(feature = "demo")]
    if let Some(filter) = app.demo_sidebar_filter.take() {
        ui.data_mut(|data| data.insert_temp(filter_id, filter));
    }
    let sidebar_filter = ui.data(|data| data.get_temp::<Filter>(filter_id));
    let mut selected = if expanded {
        app.expanded_library_filter
    } else if collapsed && app.library_navigation.folder.is_some() {
        Some(Filter::Playlists)
    } else {
        sidebar_filter
    };
    selected = selected.filter(|shelf| shelf_available(app, *shelf));
    if collapsed {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                gettext(locale, "Open Your Library"),
            )
        });
        let reveal = ui.ctx().animate_bool_with_time(
            ui.id().with("library-open-hover"),
            response.hovered() || response.has_focus(),
            crate::motion::seconds(ui.ctx(), 0.16),
        );
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(22.0));
        Icon::Library
            .image(palette.secondary.gamma_multiply(1.0 - reveal), 22.0)
            .paint_at(ui, icon_rect);
        Icon::LibraryOpen
            .image(palette.text.gamma_multiply(reveal), 22.0)
            .paint_at(ui, icon_rect);
        theme::focus_ring(ui, &response);
        if response
            .on_hover_text(gettext(locale, "Open Your Library"))
            .clicked()
        {
            app.actions.push(Action::ToggleSidebar);
        }
        create_control(app, ui, LibraryPresentation::Rail);
        ui.add_space(8.0);
    } else if expanded {
        library_header(app, ui, expanded);
        ui.add_space(8.0);
        expanded_filter_row(app, ui);
        ui.add_space(8.0);
    } else {
        let show_search_id = egui::Id::new("sidebar-show-search");
        let mut show_search = ui
            .data(|data| data.get_temp::<bool>(show_search_id))
            .unwrap_or(false);

        let now = ui.input(|input| input.time);
        let activity_id = show_search_id.with("last-input");
        let mut last_input = ui
            .data(|data| data.get_temp::<f64>(activity_id))
            .unwrap_or(now);
        let expansion =
            ui.ctx()
                .animate_bool_with_time(show_search_id.with("animation"), show_search, 0.18);
        if show_search || expansion > 0.01 {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let width = egui::lerp(70.0..=row.width(), expansion);
            let rect = Rect::from_center_size(row.center(), vec2(width, row.height()));
            let mut search = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            search.set_clip_rect(rect.intersect(ui.clip_rect()));
            let response = super::widgets::compact_search_field(
                &mut search,
                &palette,
                locale,
                egui::Id::new("sidebar-search"),
                &mut app.library.filter,
                &gettext(locale, "Search in Your Library"),
                width,
            );
            if show_search && expansion < 1.0 {
                response.request_focus();
            }
            if library_search_activity(ui, &response, row) {
                last_input = now;
            }
            if app.library.filter.is_empty() {
                let close = Rect::from_center_size(
                    pos2(rect.right() - 17.0, rect.center().y),
                    Vec2::splat(28.0),
                );
                let mut button = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(close)
                        .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                );
                if theme::icon_button(
                    &mut button,
                    Icon::X,
                    15.0,
                    palette.secondary,
                    palette.text,
                    "Close library search",
                )
                .clicked()
                {
                    show_search = false;
                }
            }
            if show_search
                && (now - last_input >= LIBRARY_SEARCH_IDLE_SECONDS
                    || (response.has_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Escape))))
            {
                show_search = false;
            }
            if !show_search {
                response.surrender_focus();
            }
        } else {
            if library_header(app, ui, expanded) {
                show_search = true;
                last_input = now;
            }
        }
        ui.add_space(6.0);

        super::widgets::chip_row_immediate(
            ui,
            ui.make_persistent_id("library-chips"),
            palette.panel,
            |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (value, label) in [
                    (Filter::Playlists, gettext(locale, "Playlists")),
                    (Filter::Albums, gettext(locale, "Albums")),
                    (Filter::Artists, gettext(locale, "Artists")),
                    (Filter::Podcasts, gettext(locale, "Podcasts")),
                    (Filter::Audiobooks, gettext(locale, "Audiobooks")),
                ] {
                    if !shelf_available(app, value) {
                        continue;
                    }
                    let active = selected == Some(value);
                    let response = theme::soft_button(ui, &palette, None, &label, active);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            active,
                            &*label,
                        )
                    });
                    if response.clicked() {
                        selected = (!active).then_some(value);
                    }
                }
            },
        );
        if let Some(filter) = selected {
            let sort = selected_sort(app, filter);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                sort_menu(app, ui, filter, sort);
                if filter == Filter::Playlists {
                    // Translators: Library filter for playlists created by the signed-in user.
                    let label = gettext(locale, "By You");
                    let by_you = app.settings.library_by_you;
                    let response = theme::soft_button(ui, &palette, None, &label, by_you);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            by_you,
                            &*label,
                        )
                    });
                    if response.clicked() {
                        app.actions.push(Action::SetLibraryByYou(!by_you));
                    }
                }
            });
        }
        ui.data_mut(|data| {
            if let Some(filter) = selected {
                data.insert_temp(filter_id, filter);
            } else {
                data.remove::<Filter>(filter_id);
            }
            data.insert_temp(show_search_id, show_search);
            data.insert_temp(activity_id, last_input);
        });
        if show_search {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    (LIBRARY_SEARCH_IDLE_SECONDS - (now - last_input)).max(0.01),
                ));
        }
        ui.add_space(6.0);
    }
    if collapsed {
        folder_navigation_header(app, ui, presentation);
    }
    let filter = selected.unwrap_or_default();
    let mixed = !expanded && selected.is_none();
    let all = selected.is_none();
    let sort = if mixed {
        LibrarySort::RecentlyPlayed
    } else if expanded {
        expanded_sort(app, filter)
    } else {
        selected_sort(app, filter)
    };
    let shelves = if all {
        [
            Filter::Playlists,
            Filter::Albums,
            Filter::Artists,
            Filter::Podcasts,
            Filter::Audiobooks,
        ]
        .into_iter()
        .filter(|shelf| shelf_available(app, *shelf))
        .collect::<Vec<_>>()
    } else {
        vec![filter]
    };

    let needle = if expanded || collapsed {
        &app.library_navigation.search
    } else {
        &app.library.filter
    }
    .trim()
    .to_lowercase();
    // Browsing the mixed sidebar only needs the first page until the user
    // scrolls. Search still needs the full library to find matches.
    let page_on_scroll = mixed && needle.is_empty();
    let eager_pages = !page_on_scroll && sort != LibrarySort::Library;
    for filter in shelves.iter().copied() {
        match filter {
            Filter::Playlists => {}
            Filter::Albums => {
                if !app.library.albums.loading
                    && app.library.albums.error.is_none()
                    && (!app.library.albums.loaded_once
                        || (eager_pages && app.library.albums.can_load_more()))
                {
                    app.actions.push(Action::LoadMore(Page::Albums));
                }
            }
            Filter::Artists => {
                if !app.library.artists.loading
                    && app.library.artists.error.is_none()
                    && (!app.library.artists.loaded_once
                        || (eager_pages && app.library.artists.can_load_more()))
                {
                    app.actions.push(Action::LoadMore(Page::Artists));
                }
            }
            Filter::Audiobooks => {
                if !app.library.audiobooks.loading
                    && app.library.audiobooks.error.is_none()
                    && app.library.audiobooks.can_load_more()
                    && (!page_on_scroll || !app.library.audiobooks.loaded_once)
                {
                    app.actions.push(Action::LoadMoreAudiobooks);
                }
            }
            Filter::Podcasts => {
                if !app.library.shows.loading
                    && app.library.shows.error.is_none()
                    && (!app.library.shows.loaded_once
                        || (eager_pages && app.library.shows.can_load_more()))
                {
                    app.actions.push(Action::LoadMore(Page::Podcasts));
                }
            }
        }
    }

    let mut entries: Vec<Entry> = Vec::new();
    let art = EntryArt::of(app);
    let mut loading = false;
    let mut error: Option<String> = None;
    let mut more_pages = Vec::new();
    let mut more_audiobooks = false;
    let mut mixed_shelves = Vec::new();
    for filter in shelves {
        let start = entries.len();
        let mut shelf_loading = false;
        let mut shelf_error = None;
        let mut more_page = None;
        match filter {
            Filter::Playlists => {
                if mixed && !collapsed {
                    playlist_rows_with_creator(
                        app,
                        sort,
                        &needle,
                        LibraryCreator::All,
                        &mut entries,
                    );
                } else if expanded {
                    folder_contents_with_creator(
                        app,
                        &needle,
                        app.expanded_library_creator,
                        &mut entries,
                    );
                } else if collapsed {
                    folder_contents_with_creator(
                        app,
                        &needle,
                        if sidebar_filter == Some(Filter::Playlists) && app.settings.library_by_you
                        {
                            LibraryCreator::You
                        } else {
                            LibraryCreator::All
                        },
                        &mut entries,
                    );
                } else {
                    playlist_rows(app, sort, &needle, &mut entries);
                }
                match &app.library.playlists {
                    Loadable::Loaded(_) => {}
                    Loadable::Loading | Loadable::NotLoaded => shelf_loading = true,
                    Loadable::Failed(message) => shelf_error = Some(message.clone()),
                }
            }
            Filter::Albums => {
                for saved in &app.library.albums.items {
                    let album = &saved.album;
                    if !needle.is_empty()
                        && !album.name.to_lowercase().contains(&needle)
                        && !album
                            .artists
                            .iter()
                            .any(|a| a.name.to_lowercase().contains(&needle))
                    {
                        continue;
                    }
                    let artists = crate::api::models::join_names(
                        album.artists.iter().map(|artist| artist.name.as_str()),
                    );
                    entries.push(Entry {
                        image: pick_image(&album.images, art.row).map(str::to_string),
                        grid_image: pick_image(&album.images, art.grid).map(str::to_string),
                        name: album.name.clone(),
                        subtitle: if artists.is_empty() {
                            app.album_kind_label(album).into_owned()
                        } else {
                            format!("{} • {artists}", app.album_kind_label(album))
                        },
                        grid_subtitle: artists,
                        page: Page::Album(album.id.clone()),
                        uri: album.uri.clone(),
                        round: false,
                        liked: false,
                        owned: false,
                        editable: false,
                        playlist_index: None,
                        folder: None,
                        depth: 0,
                        added_at: saved_time(saved.added_at.as_deref()),
                    });
                }
                shelf_loading = app.library.albums.loading && app.library.albums.items.is_empty();
                shelf_error = app.library.albums.error.clone();
                if app.library.albums.error.is_none() && app.library.albums.can_load_more() {
                    more_page = Some(Page::Albums);
                }
            }
            Filter::Artists => {
                for artist in &app.library.artists.items {
                    if !needle.is_empty() && !artist.name.to_lowercase().contains(&needle) {
                        continue;
                    }
                    entries.push(Entry {
                        image: pick_image(&artist.images, art.row).map(str::to_string),
                        grid_image: pick_image(&artist.images, art.grid).map(str::to_string),
                        name: artist.name.clone(),
                        subtitle: gettext(locale, "Artist").into_owned(),
                        grid_subtitle: String::new(),
                        page: Page::Artist(artist.id.clone()),
                        uri: artist.uri.clone(),
                        round: true,
                        liked: false,
                        owned: false,
                        editable: false,
                        playlist_index: None,
                        folder: None,
                        depth: 0,
                        added_at: None,
                    });
                }
                shelf_loading = app.library.artists.loading && app.library.artists.items.is_empty();
                shelf_error = app.library.artists.error.clone();
                if app.library.artists.error.is_none() && app.library.artists.can_load_more() {
                    more_page = Some(Page::Artists);
                }
            }
            Filter::Podcasts | Filter::Audiobooks => {
                let list = if filter == Filter::Audiobooks {
                    &app.library.audiobooks
                } else {
                    &app.library.shows
                };
                for saved in &list.items {
                    let show = &saved.show;
                    if !app.show_available(show) {
                        continue;
                    }
                    // Keep books in their own library filter.
                    if filter == Filter::Podcasts
                        && (show.is_audiobook || app.audiobook_shows.contains(&show.uri))
                    {
                        continue;
                    }
                    if !needle.is_empty() && !show.name.to_lowercase().contains(&needle) {
                        continue;
                    }
                    entries.push(Entry {
                        image: pick_image(&show.images, art.row).map(str::to_string),
                        grid_image: pick_image(&show.images, art.grid).map(str::to_string),
                        name: show.name.clone(),
                        // Translators: {publisher} is the publisher's name.
                        subtitle: if filter == Filter::Podcasts && show.publisher.trim().is_empty()
                        {
                            gettext(locale, "Podcast").into_owned()
                        } else if filter == Filter::Audiobooks {
                            gettext(locale, "Audiobook • {publisher}")
                                .replace("{publisher}", &show.publisher)
                        } else {
                            gettext(locale, "Podcast • {publisher}")
                                .replace("{publisher}", &show.publisher)
                        },
                        grid_subtitle: show.publisher.clone(),
                        page: if filter == Filter::Audiobooks {
                            Page::Show(show.uri.clone())
                        } else if crate::util::is_saved_episodes(&show.uri) {
                            Page::Episodes
                        } else {
                            Page::Show(show.id.clone())
                        },
                        uri: show.uri.clone(),
                        round: false,
                        liked: false,
                        owned: false,
                        editable: false,
                        playlist_index: None,
                        folder: None,
                        depth: 0,
                        added_at: saved_time(saved.added_at.as_deref()),
                    });
                }
                shelf_loading = list.loading && list.items.is_empty();
                shelf_error = list.error.clone();
                if list.error.is_none() && list.can_load_more() && filter == Filter::Podcasts {
                    more_page = Some(Page::Podcasts);
                }
                if filter == Filter::Audiobooks {
                    more_audiobooks = page_on_scroll
                        && list.loaded_once
                        && list.error.is_none()
                        && list.can_load_more();
                }
            }
        }

        if mixed && entries.len() > start {
            mixed_shelves.push(start..entries.len());
        }
        loading |= shelf_loading;
        if error.is_none() {
            error = shelf_error;
        }
        if let Some(page) = more_page {
            more_pages.push(page);
        }
    }

    if mixed_shelves.len() > 1 {
        // Recently Played is stable. Interleave the shelves so entries
        // without a history rank don't fall behind every saved playlist.
        let mut order = Vec::with_capacity(entries.len());
        while !mixed_shelves.is_empty() {
            mixed_shelves.retain_mut(|shelf| {
                order.extend(shelf.next());
                shelf.start < shelf.end
            });
        }
        permute(&mut entries, &order);
    }
    order_entries(app, filter, sort, &mut entries);
    let custom_order = !mixed && filter == Filter::Playlists && sort == LibrarySort::Local;
    let pins = app.settings.library_pins();
    let pinned_rows = entries
        .iter()
        .take_while(|entry| pins.iter().any(|key| key == entry.ordering_key()))
        .count();
    let playing_context = app.playing_context_uri();
    let context_playing = app.believed_playing();
    let current_page = app.page().clone();
    let request_more = |ui: &egui::Ui, app: &mut App| {
        if super::widgets::list_near_end(ui) {
            app.actions
                .extend(more_pages.iter().cloned().map(Action::LoadMore));
            if more_audiobooks {
                app.actions.push(Action::LoadMoreAudiobooks);
            }
        }
    };
    crate::autoscroll::show(
        ui,
        egui::ScrollArea::vertical()
            .id_salt(library_scroll_salt(
                app,
                filter,
                sort,
                &needle,
                presentation,
            ))
            .scroll_bar_visibility(if collapsed {
                egui::scroll_area::ScrollBarVisibility::AlwaysHidden
            } else {
                egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
            })
            .auto_shrink([false, false]),
        egui::Vec2b::new(false, true),
        |ui| {
            if egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx())
                || egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx())
            {
                super::widgets::scroll_during_drag(ui);
            }
            if loading {
                super::widgets::loading_row(ui, &palette, app.locale);
            }
            if let Some(error) = &error {
                super::widgets::error_row(ui, app, error, None);
            }
            if entries.is_empty() && !loading && error.is_none() {
                ui.add_space(12.0);
                theme::subtle(
                    ui,
                    &palette,
                    &if needle.is_empty() {
                        gettext(app.locale, "Nothing here yet.")
                    } else {
                        gettext(app.locale, "No matches.")
                    },
                );
            }
            if collapsed {
                library_rail(app, ui, &entries, custom_order);
                request_more(ui, app);
                return;
            }
            if expanded || app.settings.sidebar_grid {
                library_grid(
                    app,
                    ui,
                    &entries,
                    filter,
                    custom_order,
                    pinned_rows,
                    grid_art,
                );
                request_more(ui, app);
                ui.add_space(grid_art.map_or(0.0, |rect| ui.max_rect().bottom() - rect.top()));
                return;
            }

            let compact = app.settings.sidebar_compact;
            let row_height = if compact {
                COMPACT_ROW_HEIGHT
            } else {
                DEFAULT_ROW_HEIGHT
            };
            // Calculate drop positions from fixed row height because rows shift
            // before drawing.
            let list_top = ui.cursor().top();
            let pointer = ui.ctx().pointer_latest_pos().filter(|pos| {
                ui.clip_rect().contains(*pos) && ui.rect_contains_pointer(ui.clip_rect())
            });
            // Tracks may drop on Liked Songs or playlists that take songs
            // from this account.
            let dragging_song = egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx());
            let drop_target = dragging_song
                .then_some(pointer)
                .flatten()
                .map(|pos| ((pos.y - list_top) / row_height).floor())
                .filter(|row| *row >= 0.0 && *row < entries.len() as f32)
                .map(|row| row as usize)
                .filter(|row| entries[*row].liked || entries[*row].editable);
            // Sidebar entries, including Liked Songs, drop between rows.
            let reordering = egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx());
            let reorder_slot = reordering
                .then_some(pointer)
                .flatten()
                .filter(|pos| {
                    let index = ((pos.y - list_top) / row_height).floor().max(0.0) as usize;
                    !playlist_folder_target(ui.ctx(), &entries, index)
                })
                .map(|pos| {
                    (((pos.y - list_top) / row_height).round().max(0.0) as usize).min(entries.len())
                });
            super::widgets::virtual_rows(ui, entries.len(), row_height, |ui, index| {
                let entry = &entries[index];
                let droppable = entry.liked || entry.editable;
                let drop_hover = drop_target == Some(index);
                let active = entry.folder.is_none() && entry.page == current_page;
                // Liked Songs has no URI of its own here; Spotify plays it
                // as the account's collection context.
                let current = entry_is_playing_context(entry, playing_context.as_deref());
                let playing = context_playing && current;
                let pinned = pins.iter().any(|key| key == entry.ordering_key());
                let (_, rect) = ui.allocate_space(vec2(ui.available_width(), row_height));
                let id = ui.id().with((
                    "library-row",
                    &entry.uri,
                    entry.liked,
                    entry.folder.as_ref().map(|(id, _, _)| id),
                ));
                let response = ui.interact(rect, id, Sense::click_and_drag());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        active,
                        entry.accessible_label(app.locale),
                    )
                });
                // Animate rows around the current track or entry drop target.
                let shift = ui.ctx().animate_value_with_time(
                    ui.id().with(("drop-shift", index)),
                    if let Some(slot) = reorder_slot {
                        if index < slot { -4.0 } else { 4.0 }
                    } else {
                        match drop_target {
                            Some(target) if index < target => -4.0,
                            Some(target) if index > target => 4.0,
                            _ => 0.0,
                        }
                    },
                    crate::motion::seconds(ui.ctx(), 0.12),
                );
                let rect = rect.translate(vec2(0.0, shift));
                // Set when the cover play button takes a click, so a double
                // click on it does not also play from the row.
                let mut cover_took_click = false;
                if ui.is_rect_visible(rect) {
                    if active {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(6), palette.surface);
                    } else if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.surface_hover.gamma_multiply(0.6),
                        );
                    }
                    if drop_hover {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.accent.gamma_multiply(0.18),
                        );
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(6),
                            egui::Stroke::new(1.5, palette.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let name_color = if playing {
                        palette.accent
                    } else {
                        palette.text
                    };
                    let indent = f32::from(entry.depth) * 14.0;
                    if let Some((_, collapsed, _)) = &entry.folder {
                        let chevron = if collapsed.unwrap_or(true) {
                            Icon::ChevronRight
                        } else {
                            Icon::ChevronDown
                        };
                        let left = rect.left() + LIBRARY_ITEM_PADDING + indent;
                        chevron.image(palette.secondary, 16.0).paint_at(
                            ui,
                            Rect::from_center_size(
                                pos2(left + 8.0, rect.center().y),
                                Vec2::splat(16.0),
                            ),
                        );
                        Icon::Folder.image(palette.secondary, 20.0).paint_at(
                            ui,
                            Rect::from_center_size(
                                pos2(left + 30.0, rect.center().y),
                                Vec2::splat(20.0),
                            ),
                        );
                        let text_left = left + 46.0;
                        let text_right = rect.right() - LIBRARY_ITEM_PADDING;
                        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
                            pos2(text_left, rect.top()),
                            pos2(text_right, rect.bottom()),
                        ));
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y - if compact { 0.0 } else { 9.0 },
                            &entry.name,
                            theme::medium(if compact { 13.5 } else { 14.0 }),
                            name_color,
                        );
                        if !compact {
                            crate::bidi::paint_line(
                                &painter,
                                text_left,
                                text_right,
                                rect.center().y + 10.0,
                                &entry.subtitle,
                                theme::regular(12.5),
                                palette.secondary,
                            );
                        }
                    } else if compact {
                        let text_left = rect.left() + LIBRARY_ITEM_PADDING + indent;
                        let text_right = rect.right()
                            - if playing || pinned {
                                28.0
                            } else {
                                LIBRARY_ITEM_PADDING
                            };
                        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
                            pos2(text_left, rect.top()),
                            pos2(text_right, rect.bottom()),
                        ));
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y,
                            &entry.name,
                            theme::medium(13.5),
                            name_color,
                        );
                    } else {
                        let cover_rect = Rect::from_center_size(
                            pos2(
                                rect.left() + LIBRARY_ITEM_PADDING + indent + 22.0,
                                rect.center().y,
                            ),
                            Vec2::splat(ROW_ART),
                        );
                        if entry.liked {
                            liked_cover(ui, cover_rect, 6.0);
                        } else {
                            super::widgets::paint_cover(
                                ui,
                                &palette,
                                entry.image.as_deref(),
                                cover_rect,
                                if entry.round { 22.0 } else { 6.0 },
                                if entry.round { Icon::User } else { Icon::Music },
                                Some(app.backend.art()),
                            );
                        }
                        let text_left = cover_rect.right() + 12.0;
                        let text_right = rect.right()
                            - if playing || pinned {
                                28.0
                            } else {
                                LIBRARY_ITEM_PADDING
                            };
                        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
                            pos2(text_left, rect.top()),
                            pos2(text_right, rect.bottom()),
                        ));
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y - 9.0,
                            &entry.name,
                            theme::medium(14.0),
                            name_color,
                        );
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y + 10.0,
                            &entry.subtitle,
                            theme::regular(12.5),
                            palette.secondary,
                        );
                        // Hovering the art offers to play right from here.
                        cover_took_click = cover_play_button(
                            app, ui, entry, index, cover_rect, &response, current,
                        );
                    }
                    if playing {
                        let icon_rect = Rect::from_center_size(
                            pos2(rect.right() - 16.0, rect.center().y),
                            Vec2::splat(16.0),
                        );
                        Icon::Volume2
                            .image(palette.accent, 16.0)
                            .paint_at(ui, icon_rect);
                    } else if pinned {
                        let icon_rect = Rect::from_center_size(
                            pos2(rect.right() - 16.0, rect.center().y),
                            Vec2::splat(13.0),
                        );
                        Icon::Pin
                            .image(palette.secondary, 13.0)
                            .paint_at(ui, icon_rect);
                    }
                    // Rows that cannot take the song step back a little.
                    if dragging_song && !droppable {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.panel.gamma_multiply(0.5),
                        );
                    }
                }
                finish_entry_interaction(
                    app,
                    ui,
                    &response,
                    entry,
                    cover_took_click,
                    custom_order,
                    true,
                );
            });
            if let Some(slot) = reorder_slot {
                // A line in the gap the rows opened, so the eye lands
                // where the row will.
                let y = list_top + slot as f32 * row_height;
                ui.painter().hline(
                    ui.max_rect().x_range().shrink(6.0),
                    y,
                    egui::Stroke::new(2.0, palette.accent),
                );
                if ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                    && let Some(drag) = egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx())
                {
                    if filter == Filter::Playlists {
                        drop_playlist_row(app, &entries, pinned_rows, slot, &drag.uri);
                    } else {
                        drop_row(app, &entries, pinned_rows, slot, &drag.uri);
                    }
                }
            }
            request_more(ui, app);
        },
    );
}

fn library_rail(app: &mut App, ui: &mut egui::Ui, entries: &[Entry], custom_order: bool) {
    let palette = app.palette;
    super::widgets::virtual_rows(ui, entries.len(), 56.0, |ui, index| {
        let entry = &entries[index];
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click_and_drag());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                entry.accessible_label(app.locale),
            )
        });
        let cover = Rect::from_center_size(rect.center(), Vec2::splat(48.0));
        if response.hovered() || (entry.folder.is_none() && entry.page == *app.page()) {
            ui.painter().rect_filled(rect, 6.0, palette.surface_hover);
        }
        if entry.liked {
            liked_cover(ui, cover, 6.0);
        } else {
            super::widgets::paint_cover(
                ui,
                &palette,
                entry.image.as_deref(),
                cover,
                if entry.round { 24.0 } else { 6.0 },
                if entry.folder.is_some() {
                    Icon::Folder
                } else if entry.round {
                    Icon::User
                } else {
                    Icon::Music
                },
                Some(app.backend.art()),
            );
        }
        let response = response.on_hover_ui(|ui| {
            ui.label(&entry.name);
            if !entry.subtitle.is_empty() {
                ui.label(egui::RichText::new(&entry.subtitle).color(palette.secondary));
            }
        });
        finish_entry_interaction(app, ui, &response, entry, false, custom_order, true);
    });
}

const EXPANDED_ART_GAP: f32 = 10.0;
const LIBRARY_ITEM_PADDING: f32 = 8.0;
/// The cover of a list row.
const ROW_ART: f32 = 44.0;
const GRID_MIN_CARD_WIDTH: f32 = 108.0;
const GRID_MAX_COLUMNS: usize = 4;
const GRID_TEXT_HEIGHT: f32 = 44.0;

#[derive(Clone, Copy)]
struct GridLayout {
    columns: usize,
    card_width: f32,
    card_height: f32,
    row_height: f32,
}

fn grid_layout(width: f32) -> GridLayout {
    grid_layout_with_limit(width, GRID_MAX_COLUMNS)
}

fn grid_layout_with_limit(width: f32, max_columns: usize) -> GridLayout {
    let columns = ((width / GRID_MIN_CARD_WIDTH).floor() as usize).clamp(2, max_columns);
    let card_width = (width / columns as f32).max(1.0);
    let card_height = card_width + GRID_TEXT_HEIGHT;
    GridLayout {
        columns,
        card_width,
        card_height,
        row_height: card_height,
    }
}

fn paint_grid_text(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
) {
    let galley = crate::bidi::layout(
        ui.painter(),
        text,
        font,
        color,
        rect.width(),
        1,
        Some(crate::bidi::ELLIPSIS),
    );
    ui.painter()
        .galley(crate::bidi::galley_pos(rect, &galley), galley, color);
}

fn grid_reorder_slot(
    pointer: egui::Pos2,
    origin: egui::Pos2,
    layout: GridLayout,
    count: usize,
) -> usize {
    let row = ((pointer.y - origin.y) / layout.row_height)
        .floor()
        .max(0.0) as usize;
    let column = ((pointer.x - origin.x) / layout.card_width)
        .floor()
        .max(0.0)
        .min((layout.columns - 1) as f32) as usize;
    let after = pointer.x - origin.x - column as f32 * layout.card_width > layout.card_width / 2.0;
    (row * layout.columns + column + usize::from(after)).min(count)
}

fn library_grid(
    app: &mut App,
    ui: &mut egui::Ui,
    entries: &[Entry],
    filter: Filter,
    custom_order: bool,
    pinned_rows: usize,
    grid_art: Option<Rect>,
) {
    if entries.is_empty() {
        return;
    }
    let palette = app.palette;
    let pins = app.settings.library_pins();
    let playing_context = app.playing_context_uri();
    let context_playing = app.believed_playing();
    let current_page = app.page().clone();
    let layout = if app.library_expanded {
        grid_layout_with_limit(ui.available_width(), usize::MAX)
    } else {
        grid_layout(ui.available_width())
    };
    let origin = ui.cursor().min;
    let pointer = ui.ctx().pointer_latest_pos().filter(|pos| {
        ui.clip_rect().contains(*pos)
            && ui.rect_contains_pointer(ui.clip_rect())
            && !grid_art.is_some_and(|art| art.contains(*pos))
    });
    let dragging_song = egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx());
    let reordering = egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx());
    let reorder_slot = reordering
        .then_some(pointer)
        .flatten()
        .filter(|pointer| {
            let row = ((pointer.y - origin.y) / layout.row_height)
                .floor()
                .max(0.0) as usize;
            let column = ((pointer.x - origin.x) / layout.card_width)
                .floor()
                .max(0.0) as usize;
            !playlist_folder_target(ui.ctx(), entries, row * layout.columns + column)
        })
        .map(|pointer| grid_reorder_slot(pointer, origin, layout, entries.len()));
    let row_count = entries.len().div_ceil(layout.columns);
    let grid_id = ui.id().with("library-grid");

    super::widgets::virtual_rows(ui, row_count, layout.row_height, |ui, row| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let start = row * layout.columns;
            let end = (start + layout.columns).min(entries.len());
            for index in start..end {
                let entry = &entries[index];
                let entry_id = (
                    entry.ordering_key(),
                    entry.liked,
                    entry.folder.as_ref().map(|(id, _, _)| id.as_str()),
                );
                ui.scope_builder(egui::UiBuilder::new().id(grid_id.with(entry_id)), |ui| {
                    let active = entry.folder.is_none() && entry.page == current_page;
                    let playing_here = entry_is_playing_context(entry, playing_context.as_deref());
                    let playing = context_playing && playing_here;
                    let pinned = pins.iter().any(|key| key == entry.ordering_key());
                    let droppable = entry.liked || entry.editable;
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(layout.card_width, layout.card_height),
                        Sense::click_and_drag(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            active,
                            entry.accessible_label(app.locale),
                        )
                    });
                    let cover_rect = Rect::from_min_size(
                        rect.min + Vec2::splat(LIBRARY_ITEM_PADDING),
                        Vec2::splat(layout.card_width - LIBRARY_ITEM_PADDING * 2.0),
                    );
                    let mut cover_took_click = false;
                    if ui.is_rect_visible(rect) {
                        if active {
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(6), palette.surface);
                        } else if response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(6),
                                palette.surface_hover.gamma_multiply(0.6),
                            );
                        }
                        if entry.liked {
                            liked_cover(ui, cover_rect, 6.0);
                        } else if entry.folder.is_some() {
                            ui.painter().rect_filled(
                                cover_rect,
                                CornerRadius::same(6),
                                palette.surface,
                            );
                            Icon::Folder
                                .image(palette.secondary, layout.card_width * 0.3)
                                .paint_at(
                                    ui,
                                    Rect::from_center_size(
                                        cover_rect.center(),
                                        Vec2::splat(layout.card_width * 0.3),
                                    ),
                                );
                        } else {
                            super::widgets::paint_cover(
                                ui,
                                &palette,
                                entry.grid_image.as_deref().or(entry.image.as_deref()),
                                cover_rect,
                                if entry.round {
                                    layout.card_width / 2.0
                                } else {
                                    6.0
                                },
                                if entry.round { Icon::User } else { Icon::Music },
                                Some(app.backend.art()),
                            );
                        }

                        cover_took_click =
                            grid_play_button(app, ui, entry, cover_rect, &response, playing_here);

                        let text_left = rect.left() + LIBRARY_ITEM_PADDING;
                        let text_width = (rect.width() - LIBRARY_ITEM_PADDING * 2.0).max(0.0);
                        paint_grid_text(
                            ui,
                            Rect::from_min_size(
                                pos2(text_left, cover_rect.bottom() + 4.0),
                                vec2(text_width, 18.0),
                            ),
                            &entry.name,
                            theme::medium(13.5),
                            if playing {
                                palette.accent
                            } else {
                                palette.text
                            },
                        );
                        paint_grid_text(
                            ui,
                            Rect::from_min_size(
                                pos2(text_left, cover_rect.bottom() + 23.0),
                                vec2(text_width, 17.0),
                            ),
                            &entry.grid_subtitle,
                            theme::regular(12.0),
                            palette.secondary,
                        );

                        if pinned {
                            let pin_rect = grid_pin_rect(cover_rect);
                            ui.painter().circle_filled(
                                pin_rect.center(),
                                pin_rect.width() / 2.0,
                                egui::Color32::from_black_alpha(170),
                            );
                            Icon::Pin.image(palette.on_image(), 12.0).paint_at(
                                ui,
                                Rect::from_center_size(pin_rect.center(), Vec2::splat(12.0)),
                            );
                        }
                        if dragging_song && !droppable {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(6),
                                palette.panel.gamma_multiply(0.5),
                            );
                        } else if dragging_song
                            && droppable
                            && pointer.is_some_and(|pos| rect.contains(pos))
                        {
                            ui.painter().rect_stroke(
                                cover_rect,
                                CornerRadius::same(6),
                                egui::Stroke::new(2.0, palette.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if reorder_slot == Some(index) {
                            ui.painter().vline(
                                rect.left(),
                                rect.y_range(),
                                egui::Stroke::new(2.0, palette.accent),
                            );
                        }
                        if index + 1 == entries.len() && reorder_slot == Some(entries.len()) {
                            ui.painter().vline(
                                rect.right(),
                                rect.y_range(),
                                egui::Stroke::new(2.0, palette.accent),
                            );
                        }
                    }

                    finish_entry_interaction(
                        app,
                        ui,
                        &response,
                        entry,
                        cover_took_click,
                        custom_order,
                        pointer.is_some(),
                    );
                });
            }
        });
    });

    if let Some(slot) = reorder_slot
        && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(drag) = egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx())
    {
        if filter == Filter::Playlists {
            drop_playlist_row(app, entries, pinned_rows, slot, &drag.uri);
        } else {
            drop_row(app, entries, pinned_rows, slot, &drag.uri);
        }
    }
}

fn entry_menu(app: &mut App, response: &egui::Response, entry: &Entry, custom_order: bool) {
    if !entry.uri.is_empty() {
        let owned_playlist = entry
            .owned
            .then_some(entry.playlist_index)
            .flatten()
            .and_then(|index| {
                app.library
                    .playlists
                    .get()
                    .and_then(|list| list.get(index))
                    .cloned()
            });
        egui::Popup::context_menu(response)
            .frame(super::widgets::menu_frame(&app.palette))
            .show(|ui| {
                super::widgets::context_menu_items(
                    ui,
                    app,
                    &entry.uri,
                    &entry.name,
                    owned_playlist.as_ref(),
                );
                pin_menu(app, ui, entry.ordering_key());
                if custom_order
                    && super::widgets::menu_item(
                        ui,
                        &app.palette,
                        Some(Icon::Clock),
                        &gettext(app.locale, "Sort by recently played"),
                    )
                {
                    app.actions.push(Action::SetLibrarySort {
                        shelf: Filter::Playlists,
                        sort: LibrarySort::RecentlyPlayed,
                    });
                }
            });
    } else if entry.liked {
        egui::Popup::context_menu(response)
            .frame(super::widgets::menu_frame(&app.palette))
            .show(|ui| {
                // The same width as every other menu; without it the menu
                // stretches as wide as the window.
                ui.set_min_width(200.0);
                ui.set_max_width(300.0);
                if super::widgets::menu_item_enabled(
                    ui,
                    &app.palette,
                    Some(Icon::Play),
                    &gettext(app.locale, "Play"),
                    app.can_play_from(None),
                ) && let Some(user) = &app.user
                {
                    app.actions.push(Action::PlayContext {
                        uri: format!("spotify:user:{}:collection", user.id),
                        offset_uri: None,
                        offset_index: None,
                    });
                }
                pin_menu(app, ui, entry.ordering_key());
            });
    }
}

fn pin_menu(app: &mut App, ui: &mut egui::Ui, key: &str) {
    let mut pins = app.settings.library_pins();
    let pinned = pins.iter().any(|held| held == key);
    let label = if pinned {
        gettext(app.locale, "Unpin")
    } else {
        gettext(app.locale, "Pin to top")
    };
    if super::widgets::menu_item(
        ui,
        &app.palette,
        Some(if pinned { Icon::PinOff } else { Icon::Pin }),
        &label,
    ) {
        if pinned {
            pins.retain(|held| held != key);
        } else {
            pins.push(key.to_string());
        }
        app.actions.push(Action::ArrangeLibrary {
            pinned: pins,
            playlist_order: None,
        });
    }
}

/// Drops within the pin block arrange pins. Below it, a drop unpins the
/// moved row and saves the full playlist arrangement at the chosen gap.
fn drop_playlist_row(app: &mut App, entries: &[Entry], pinned_rows: usize, slot: usize, key: &str) {
    if key != LIKED_SONGS_KEY
        && !app
            .library
            .playlists
            .get()
            .is_some_and(|playlists| playlists.iter().any(|playlist| playlist.uri == key))
    {
        return;
    }
    let was_pinned = app.settings.library_pins().iter().any(|held| held == key);
    if slot < pinned_rows || (was_pinned && slot == pinned_rows) {
        drop_row(app, entries, pinned_rows, slot, key);
        return;
    }
    let mut pins = app.settings.library_pins();
    pins.retain(|held| held != key);
    let mut order = full_playlist_order(app);
    let anchor = entries
        .iter()
        .skip(slot)
        .find_map(|entry| {
            if let Some((id, _, _)) = &entry.folder {
                // A drop before a folder precedes its first child
                // when switching to the flat local arrangement.
                let start = app.rootlist.iter().position(|row| matches!(row, crate::player::RootlistEntry::FolderStart { id: found, .. } if found == id))?;
                app.rootlist[start + 1..].iter().find_map(|row| match row {
                    crate::player::RootlistEntry::Playlist(held) if held != key && order.contains(held) => Some(held.as_str()),
                    _ => None,
                })
            } else {
                let held = entry.ordering_key();
                (!held.is_empty() && held != key).then_some(held)
            }
        })
        .map(str::to_string);
    order.retain(|held| held != key);
    let at = anchor
        .and_then(|anchor| order.iter().position(|held| *held == anchor))
        .unwrap_or(order.len());
    order.insert(at, key.to_string());
    app.actions.push(Action::ArrangeLibrary {
        pinned: pins,
        playlist_order: Some(order),
    });
}

/// Every unpinned loaded playlist in the selected shelf order, including
/// rows hidden by a search or folder location. A drag snapshots this
/// whole arrangement before applying its new local position.
fn full_playlist_order(app: &App) -> Vec<String> {
    let Some(playlists) = app.library.playlists.get() else {
        return Vec::new();
    };
    let mut entries: Vec<_> = playlists
        .iter()
        .enumerate()
        .map(|(index, playlist)| {
            playlist_entry(
                app.locale,
                playlist,
                index,
                app.user_id().unwrap_or(""),
                false,
                0,
                EntryArt::of(app),
            )
        })
        .collect();
    entries.push(liked_entry(app));
    order_entries(
        app,
        Filter::Playlists,
        selected_sort(app, Filter::Playlists),
        &mut entries,
    );
    let pins = app.settings.library_pins();
    entries
        .iter()
        .map(|entry| entry.ordering_key().to_string())
        .filter(|key| !pins.contains(key))
        .collect()
}

/// Reorders the pin block without disturbing pins on another shelf.
fn drop_row(app: &mut App, entries: &[Entry], pinned_rows: usize, slot: usize, key: &str) {
    let mut pins = app.settings.library_pins();
    pins.retain(|held| held != key);
    if slot <= pinned_rows {
        let anchor = entries[..pinned_rows]
            .iter()
            .skip(slot)
            .map(Entry::ordering_key)
            .find(|held| *held != key);
        let at = anchor
            .and_then(|anchor| pins.iter().position(|held| held == anchor))
            .unwrap_or(pins.len());
        pins.insert(at, key.to_string());
    }
    app.actions.push(Action::ArrangeLibrary {
        pinned: pins,
        playlist_order: None,
    });
}

/// The purple-to-blue Liked Songs tile.
pub fn liked_cover(ui: &egui::Ui, rect: Rect, radius: f32) {
    let texture_id = egui::Id::new("liked-cover-gradient");
    let texture = ui
        .data(|data| data.get_temp::<egui::TextureHandle>(texture_id))
        .unwrap_or_else(|| {
            let size = 64;
            let lerp = |a: u8, b: u8, t: f32| (a as f32 + (b as f32 - a as f32) * t) as u8;
            let top_left = [0x45, 0x0a, 0xf5];
            let top_right = [0x6a, 0x3a, 0xe8];
            let bottom_left = [0x8e, 0x9f, 0xe5];
            let bottom_right = [0xc4, 0xef, 0xd9];
            let pixels = (0..size)
                .flat_map(|y| {
                    let y = y as f32 / (size - 1) as f32;
                    (0..size).map(move |x| {
                        let x = x as f32 / (size - 1) as f32;
                        egui::Color32::from_rgb(
                            lerp(
                                lerp(top_left[0], top_right[0], x),
                                lerp(bottom_left[0], bottom_right[0], x),
                                y,
                            ),
                            lerp(
                                lerp(top_left[1], top_right[1], x),
                                lerp(bottom_left[1], bottom_right[1], x),
                                y,
                            ),
                            lerp(
                                lerp(top_left[2], top_right[2], x),
                                lerp(bottom_left[2], bottom_right[2], x),
                                y,
                            ),
                        )
                    })
                })
                .collect();
            let texture = ui.ctx().load_texture(
                "liked-cover-gradient",
                egui::ColorImage::new([size, size], pixels),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|data| data.insert_temp(texture_id, texture.clone()));
            texture
        });
    egui::Image::new(&texture)
        .corner_radius(CornerRadius::same(radius.min(127.0) as u8))
        .paint_at(ui, rect);
    let size = rect.width() * 0.45;
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size));
    Icon::HeartFilled
        .image(egui::Color32::WHITE, size)
        .paint_at(ui, icon_rect);
}

#[cfg(all(test, feature = "demo"))]
mod ordering_tests {
    fn projected_location(app: &App, needle: &str) -> Vec<Entry> {
        let mut entries = Vec::new();
        folder_contents_with_creator(app, needle, LibraryCreator::All, &mut entries);
        order_entries(
            app,
            Filter::Playlists,
            selected_sort(app, Filter::Playlists),
            &mut entries,
        );
        entries
    }

    fn folder_bounds(tree: &egui::accesskit::TreeUpdate, name: &str) -> Rect {
        let id = folder_button(tree, name);
        let bounds = tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        Rect::from_min_max(
            pos2(bounds.x0 as f32, bounds.y0 as f32),
            pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    }

    #[test]
    fn normal_sidebar_folder_tree_is_independent_and_cannot_widen_the_panel() {
        for (index, (compact, grid)) in [(false, false), (true, false), (false, true)]
            .into_iter()
            .enumerate()
        {
            let mut app = nested_library(&format!("normal-folder-tree-{index}"));
            app.settings.sidebar_compact = compact;
            app.settings.sidebar_grid = grid;
            app.collapsed_folders = vec!["outer".into()];
            app.library.filter = "normal search".into();
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            app.apply(Action::OpenLibraryFolder(Some("inner".into())), &ctx);
            app.library_navigation.search = "rail search".into();
            assert_eq!(app.library.filter, "normal search");
            app.library.filter.clear();
            ctx.data_mut(|data| {
                data.insert_temp(egui::Id::new("sidebar-filter"), Filter::Playlists)
            });
            let label = app.locale.folder_state_label("Outer", true);
            let (tree, _) =
                folder_frame(&mut app, &ctx, LibraryPresentation::Sidebar, 240.0, vec![]);
            let target = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label.as_str()))
                .unwrap()
                .0;
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Zebra"))
            );
            folder_frame(
                &mut app,
                &ctx,
                LibraryPresentation::Sidebar,
                240.0,
                vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        target_tree: egui::accesskit::TreeId::ROOT,
                        target_node: target,
                        action: egui::accesskit::Action::Click,
                        data: None,
                    },
                )],
            );
            assert!(!app.collapsed_folders.contains(&"outer".into()));
            assert_eq!(app.library_navigation.folder.as_deref(), Some("inner"));
            assert_eq!(app.library_navigation.search, "rail search");
            let (tree, _) =
                folder_frame(&mut app, &ctx, LibraryPresentation::Sidebar, 240.0, vec![]);
            folder_button(&tree, "Zebra");
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Back"))
            );
            if let crate::player::RootlistEntry::FolderStart { name, .. } = &mut app.rootlist[0] {
                *name = "Long folder name ".repeat(30);
            }
            let mut bounds = Rect::NOTHING;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(240.0, 600.0))),
                    ..Default::default()
                },
                |ui| {
                    contents(&mut app, ui, None, LibraryPresentation::Sidebar);
                    bounds = ui.min_rect();
                },
            );
            output.textures_delta.clear();
            assert!(
                bounds.right() <= 240.5 && bounds.left() >= -0.5,
                "sidebar grew: {bounds:?}"
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn expanded_folder_breadcrumbs_share_the_title_row_and_stay_within_its_width() {
        for width in [360.0, 800.0] {
            let mut app = nested_library(&format!("folder-title-{width}"));
            app.library_expanded = true;
            app.expanded_library_filter = Some(Filter::Playlists);
            if let crate::player::RootlistEntry::FolderStart { name, .. } = &mut app.rootlist[0] {
                *name = "Long ancestor ".repeat(20);
            }
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            app.apply(Action::OpenLibraryFolder(Some("inner".into())), &ctx);
            folder_frame(&mut app, &ctx, LibraryPresentation::Expanded, width, vec![]);
            let (tree, _) =
                folder_frame(&mut app, &ctx, LibraryPresentation::Expanded, width, vec![]);
            let back = folder_bounds(&tree, "Back");
            let create = folder_bounds(&tree, "Create");
            assert!(
                (back.center().y - create.center().y).abs() <= 3.0,
                "title controls use different rows: {back:?} / {create:?}"
            );
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.role() == egui::accesskit::Role::Label
                        && node.value() == Some("Your Library"))
            );
            let mut bounds = Rect::NOTHING;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.0))),
                    ..Default::default()
                },
                |ui| {
                    contents(&mut app, ui, None, LibraryPresentation::Expanded);
                    bounds = ui.min_rect();
                },
            );
            output.textures_delta.clear();
            assert!(
                bounds.right() <= width + 0.5 && bounds.left() >= -0.5,
                "breadcrumb grew: {bounds:?}"
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn rail_folder_back_matches_create_and_has_one_nonoverlapping_tooltip() {
        let mut app = nested_library("folder-back-tooltip");
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install(&ctx);
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        app.apply(Action::OpenLibraryFolder(Some("outer".into())), &ctx);
        folder_frame(&mut app, &ctx, LibraryPresentation::Rail, 72.0, vec![]);
        let (tree, _) = folder_frame(&mut app, &ctx, LibraryPresentation::Rail, 72.0, vec![]);
        let back = folder_bounds(&tree, "Back");
        let create = folder_bounds(&tree, "Create");
        let cover = folder_bounds(&tree, "Zebra");
        assert_eq!(back.size(), vec2(40.0, 40.0));
        assert_eq!(back.size(), create.size());
        assert!(create.bottom() <= back.top() && back.bottom() <= cover.top());
        let mut tooltip_count = 0;
        for frame in 0..6 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(72.0, 600.0))),
                    time: Some(10.0 + f64::from(frame)),
                    events: vec![egui::Event::PointerMoved(back.center())],
                    ..Default::default()
                },
                |ui| contents(&mut app, ui, None, LibraryPresentation::Rail),
            );
            tooltip_count = output.shapes.iter().filter(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Back")).count();
            assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Outer" || text.galley.job.text == "Zebra")));
            output.textures_delta.clear();
        }
        assert_eq!(tooltip_count, 1, "Back must have exactly one tooltip");
        app.backend.shutdown();
    }

    fn nested_library(name: &str) -> App {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app(name);
        app.rootlist = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            Playlist(uri("a")),
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            FolderEnd,
            FolderStart {
                id: "empty".into(),
                name: "Empty".into(),
            },
            FolderEnd,
            Playlist(uri("d")),
        ];
        app
    }

    #[test]
    fn folder_navigation_scopes_every_sort_and_search_without_leaking_pins() {
        let mut app = nested_library("folder-location");
        let ctx = egui::Context::default();
        app.settings.pinned_contexts = vec![uri("d")];
        for sort in [
            LibrarySort::Spotify,
            LibrarySort::Name,
            LibrarySort::RecentlyAdded,
            LibrarySort::RecentlyPlayed,
            LibrarySort::Local,
            LibrarySort::Library,
        ] {
            app.settings.library_sort.insert(Filter::Playlists, sort);
            let root = projected_location(&app, "");
            assert!(root.iter().any(|entry| {
                entry
                    .folder
                    .as_ref()
                    .is_some_and(|folder| folder.0 == "outer")
            }));
            assert!(
                !root
                    .iter()
                    .any(|entry| entry.uri == uri("a") || entry.uri == uri("c"))
            );
            app.apply(Action::OpenLibraryFolder(Some("outer".into())), &ctx);
            let inside = projected_location(&app, "");
            assert_eq!(inside.len(), 2);
            assert!(inside.iter().any(|entry| entry.uri == uri("a")));
            assert!(inside.iter().any(|entry| {
                entry
                    .folder
                    .as_ref()
                    .is_some_and(|folder| folder.0 == "inner")
            }));
            assert!(
                !inside
                    .iter()
                    .any(|entry| entry.liked || entry.uri == uri("d"))
            );
            let matches = projected_location(&app, "alpha");
            assert_eq!(matches.len(), 2, "search includes nested playlists");
            assert!(matches.iter().all(|entry| entry.depth == 0));
            assert!(projected_location(&app, "beta").is_empty());
            assert!(
                projected_location(&app, "inner")
                    .iter()
                    .any(|entry| entry.folder.is_some())
            );
            app.apply(Action::OpenLibraryFolder(Some("empty".into())), &ctx);
            assert!(projected_location(&app, "").is_empty());
            app.apply(Action::OpenLibraryFolder(None), &ctx);
        }
        let tree = app.rootlist.clone();
        app.apply(Action::OpenLibraryFolder(Some("missing".into())), &ctx);
        assert!(app.library_navigation.folder.is_none());
        assert_eq!(app.rootlist, tree);
        app.backend.shutdown();
    }

    #[test]
    fn folder_navigation_restores_queries_and_rejects_unrelated_locations() {
        let mut app = nested_library("folder-queries");
        let ctx = egui::Context::default();
        app.library_navigation.search = "outer".into();
        app.apply(Action::OpenLibraryFolder(Some("outer".into())), &ctx);
        assert!(app.library_navigation.search.is_empty());
        app.library_navigation.search = "alpha".into();
        app.apply(Action::OpenLibraryFolder(Some("inner".into())), &ctx);
        assert!(app.library_navigation.search.is_empty());
        let path = crate::player::library_folder_path(&app.rootlist, "inner").unwrap();
        assert_eq!(path, [("outer", "Outer"), ("inner", "Inner")]);
        app.apply(Action::OpenLibraryFolder(Some("outer".into())), &ctx);
        assert_eq!(app.library_navigation.search, "alpha");
        app.apply(Action::OpenLibraryFolder(None), &ctx);
        assert_eq!(app.library_navigation.search, "outer");
        app.apply(
            Action::SetExpandedLibraryFilter {
                shelf: Some(Filter::Albums),
                creator: LibraryCreator::All,
            },
            &ctx,
        );
        assert!(app.library_navigation.folder.is_none());
        app.backend.shutdown();
    }

    fn folder_frame(
        app: &mut App,
        ctx: &egui::Context,
        presentation: LibraryPresentation,
        width: f32,
        events: Vec<egui::Event>,
    ) -> (egui::accesskit::TreeUpdate, egui::Id) {
        let mut scroll_id = egui::Id::NULL;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.0))),
                events,
                ..Default::default()
            },
            |ui| {
                let sort = if matches!(presentation, LibraryPresentation::Expanded) {
                    expanded_sort(app, Filter::Playlists)
                } else if matches!(presentation, LibraryPresentation::Rail)
                    && app.library_navigation.folder.is_none()
                    && ui.data(|data| {
                        data.get_temp::<Filter>(egui::Id::new("sidebar-filter"))
                            .is_none()
                    })
                {
                    LibrarySort::RecentlyPlayed
                } else {
                    selected_sort(app, Filter::Playlists)
                };
                scroll_id = ui.make_persistent_id(egui::IdSalt::new(library_scroll_salt(
                    app,
                    Filter::Playlists,
                    sort,
                    &app.library_navigation.search.trim().to_lowercase(),
                    presentation,
                )));
                contents(app, ui, None, presentation);
            },
        );
        output.textures_delta.clear();
        for action in std::mem::take(&mut app.actions) {
            app.apply(action, ctx);
        }
        (output.platform_output.accesskit_update.unwrap(), scroll_id)
    }

    fn folder_button(tree: &egui::accesskit::TreeUpdate, name: &str) -> egui::accesskit::NodeId {
        tree.nodes
            .iter()
            .find(|(_, node)| {
                matches!(
                    node.role(),
                    egui::accesskit::Role::Button | egui::accesskit::Role::Link
                ) && node
                    .label()
                    .is_some_and(|label| label == name || label == format!("{name}, Folder"))
            })
            .unwrap_or_else(|| panic!("missing folder navigation button {name:?}"))
            .0
    }

    fn activate_folder_button(tree: &egui::accesskit::TreeUpdate, name: &str) -> Vec<egui::Event> {
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                target_tree: egui::accesskit::TreeId::ROOT,
                target_node: folder_button(tree, name),
                action: egui::accesskit::Action::Click,
                data: None,
            },
        )]
    }

    #[test]
    fn folder_navigation_works_in_rail_and_expanded_views() {
        for (index, (presentation, compact, grid, width)) in [
            (LibraryPresentation::Rail, false, false, 72.0),
            (LibraryPresentation::Expanded, false, false, 800.0),
        ]
        .into_iter()
        .enumerate()
        {
            let mut app = nested_library(&format!("folder-ui-{index}"));
            app.library.albums.items.clear();
            app.library
                .albums
                .items
                .push(crate::api::models::SavedAlbum {
                    album: crate::api::models::Album {
                        id: "rail-album".into(),
                        uri: "spotify:album:rail-album".into(),
                        name: "Rail album".into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });
            app.settings.sidebar_compact = compact;
            app.settings.sidebar_grid = grid;
            app.library_expanded = matches!(presentation, LibraryPresentation::Expanded);
            app.expanded_library_filter = Some(Filter::Playlists);
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            folder_frame(&mut app, &ctx, presentation, width, vec![]);
            let (tree, _) = folder_frame(&mut app, &ctx, presentation, width, vec![]);
            if matches!(presentation, LibraryPresentation::Rail) {
                folder_button(&tree, "Rail album");
            }
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.role() == egui::accesskit::Role::Button
                        && node.label() == Some("Zebra"))
            );
            folder_frame(
                &mut app,
                &ctx,
                presentation,
                width,
                activate_folder_button(&tree, "Outer"),
            );
            assert_eq!(app.library_navigation.folder.as_deref(), Some("outer"));
            let (tree, _) = folder_frame(&mut app, &ctx, presentation, width, vec![]);
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Rail album"))
            );
            folder_frame(
                &mut app,
                &ctx,
                presentation,
                width,
                activate_folder_button(&tree, "Inner"),
            );
            assert_eq!(app.library_navigation.folder.as_deref(), Some("inner"));
            let (tree, _) = folder_frame(&mut app, &ctx, presentation, width, vec![]);
            folder_frame(
                &mut app,
                &ctx,
                presentation,
                width,
                activate_folder_button(&tree, "Alpha"),
            );
            assert_eq!(app.page(), &Page::Playlist("b".into()));
            assert_eq!(app.library_navigation.folder.as_deref(), Some("inner"));
            let (tree, _) = folder_frame(&mut app, &ctx, presentation, width, vec![]);
            folder_frame(
                &mut app,
                &ctx,
                presentation,
                width,
                activate_folder_button(&tree, "Back"),
            );
            assert_eq!(app.library_navigation.folder.as_deref(), Some("outer"));
            let (tree, _) = folder_frame(&mut app, &ctx, presentation, width, vec![]);
            folder_frame(
                &mut app,
                &ctx,
                presentation,
                width,
                activate_folder_button(&tree, "Back"),
            );
            assert!(app.library_navigation.folder.is_none());
            app.apply(Action::OpenLibraryFolder(Some("inner".into())), &ctx);
            if !matches!(presentation, LibraryPresentation::Rail) {
                let (tree, _) = folder_frame(&mut app, &ctx, presentation, width, vec![]);
                folder_frame(
                    &mut app,
                    &ctx,
                    presentation,
                    width,
                    activate_folder_button(&tree, "Your Library"),
                );
                assert!(app.library_navigation.folder.is_none());
            }
            app.apply(Action::OpenLibraryFolder(Some("inner".into())), &ctx);
            app.rootlist.clear();
            folder_frame(&mut app, &ctx, presentation, width, vec![]);
            assert!(
                app.library_navigation.folder.is_none(),
                "removed folders return to the root"
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn folder_navigation_restores_scroll_for_the_same_account_and_layout() {
        let mut app = nested_library("folder-scroll");
        let extra: Vec<_> = (0..80)
            .map(|index| Playlist {
                id: format!("extra-{index}"),
                uri: format!("spotify:playlist:extra-{index}"),
                name: format!("Extra {index}"),
                ..Default::default()
            })
            .collect();
        app.library.playlists.get_mut().unwrap().extend(extra);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install(&ctx);
        let presentation = LibraryPresentation::Rail;
        folder_frame(&mut app, &ctx, presentation, 72.0, vec![]);
        let (_, root_id) = folder_frame(&mut app, &ctx, presentation, 72.0, vec![]);
        let mut root_state = egui::scroll_area::State::load(&ctx, root_id).unwrap();
        root_state.offset.y = 300.0;
        root_state.store(&ctx, root_id);
        folder_frame(&mut app, &ctx, presentation, 72.0, vec![]);
        let before = egui::scroll_area::State::load(&ctx, root_id)
            .unwrap()
            .offset
            .y;
        assert!(before > 200.0);
        app.apply(Action::OpenLibraryFolder(Some("outer".into())), &ctx);
        let (_, inside_id) = folder_frame(&mut app, &ctx, presentation, 72.0, vec![]);
        assert_ne!(root_id, inside_id);
        assert_eq!(
            egui::scroll_area::State::load(&ctx, inside_id)
                .unwrap()
                .offset
                .y,
            0.0
        );
        app.apply(Action::OpenLibraryFolder(None), &ctx);
        let (_, restored_id) = folder_frame(&mut app, &ctx, presentation, 72.0, vec![]);
        assert_eq!(restored_id, root_id);
        assert_eq!(
            egui::scroll_area::State::load(&ctx, restored_id)
                .unwrap()
                .offset
                .y,
            before
        );
        app.user.as_mut().unwrap().id = "other-account".into();
        let (_, other_id) = folder_frame(&mut app, &ctx, presentation, 72.0, vec![]);
        assert_ne!(root_id, other_id);
        assert_eq!(
            egui::scroll_area::State::load(&ctx, other_id)
                .unwrap()
                .offset
                .y,
            0.0
        );
        app.backend.shutdown();
    }

    #[test]
    fn library_sort_trigger_uses_the_theme_chip_geometry() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut app = app("themed-sort");
        for radius in [0, 5] {
            app.palette.style.chip_radius = Some(radius);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                sort_menu(&mut app, ui, Filter::Playlists, LibrarySort::RecentlyPlayed);
            });
            output.textures_delta.clear();
            let trigger = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.fill == app.palette.surface => Some(rect),
                    _ => None,
                })
                .expect("library sort trigger");
            assert_eq!(trigger.corner_radius, egui::CornerRadius::same(radius));
        }
        app.backend.shutdown();
    }

    use super::*;
    #[test]
    fn expanded_library_search_polls_activity_without_locking_the_context_twice() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        for events in [vec![], vec![egui::Event::Text("test".into())]] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let response = ui.text_edit_singleline(&mut text);
                    response.request_focus();
                    let _ = library_search_activity(ui, &response, response.rect);
                },
            );
            output.textures_delta.clear();
        }
        assert_eq!(text, "test");
    }

    #[test]
    fn playlist_drags_target_folders_without_using_local_reorder_slots() {
        let mut app = app("folder-drop-target");
        let mut entries = rows(&app);
        entries[0].folder = Some(("folder".into(), Some(true), 0));
        let ctx = egui::Context::default();
        egui::DragAndDrop::set_payload(
            &ctx,
            DragEntry {
                uri: "spotify:playlist:a".into(),
                title: "A".into(),
                image: None,
            },
        );
        assert!(playlist_folder_target(&ctx, &entries, 0));
        assert!(!playlist_folder_target(&ctx, &entries, 1));
        egui::DragAndDrop::set_payload(
            &ctx,
            DragEntry {
                uri: "spotify:album:a".into(),
                title: "A".into(),
                image: None,
            },
        );
        assert!(!playlist_folder_target(&ctx, &entries, 0));
        app.backend.shutdown();
    }

    use crate::api::models::Playlist;
    use crate::settings::Settings;

    const TEST_ART: EntryArt = EntryArt { row: 64, grid: 300 };

    /// Create an isolated demo application with deliberately nonalphabetical rows
    /// and known recent plays so ordering tests can distinguish each sort mode.
    fn app(name: &str) -> App {
        let root =
            std::env::temp_dir().join(format!("spotifast-order-{name}-{}", std::process::id()));
        let mut app = App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        crate::demo::populate(&mut app);
        app.library.playlists = Loadable::Loaded(
            [
                ("a", "Zebra"),
                ("b", "Alpha"),
                ("c", "alpha"),
                ("d", "Beta"),
            ]
            .into_iter()
            .map(|(id, name)| Playlist {
                id: id.into(),
                name: name.into(),
                uri: format!("spotify:playlist:{id}"),
                ..Default::default()
            })
            .collect(),
        );
        app.recent_contexts = vec![uri("d"), uri("a")];
        app
    }

    /// Drain queued UI actions through the real handler before checking the
    /// resulting saved order, pin state, or filter preference.
    fn apply_actions(app: &mut App) {
        for action in std::mem::take(&mut app.actions) {
            app.apply(action, &egui::Context::default());
        }
    }

    /// Give a fixture playlist the same URI key used by rootlist order and pins.
    fn uri(id: &str) -> String {
        format!("spotify:playlist:{id}")
    }

    /// Project every fixture playlist as a flat row, retaining its library index
    /// and leaving ownership and edit permissions disabled for ordering-only tests.
    fn rows(app: &App) -> Vec<Entry> {
        app.library
            .playlists
            .get()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(index, playlist)| {
                playlist_entry(Locale::English, playlist, index, "", false, 0, TEST_ART)
            })
            .collect()
    }

    /// Extract compact playlist IDs in display order for assertions.
    /// Liked Songs has an empty URI, so its position is represented by an empty ID.
    fn ids(entries: &[Entry]) -> Vec<&str> {
        entries
            .iter()
            .map(|entry| entry.uri.rsplit(':').next().unwrap())
            .collect()
    }

    /// Build a mixed library with two owned playlists, a foreign collaborative
    /// playlist, and an unknown owner, retaining their original library indices.
    fn ownership_app(name: &str) -> App {
        let mut app = app(name);
        let id = app.user_id().unwrap().to_string();
        let playlists = app.library.playlists.get_mut().unwrap();
        playlists[0].owner.id = Some(id.clone());
        playlists[1].owner.id = Some("someone-else".into());
        playlists[1].collaborative = true;
        playlists[2].owner.id = Some(id);
        // The last playlist has no known owner.
        app
    }

    /// Run the production playlist projection and ordering together so assertions
    /// observe the same filtered, sorted, and pinned rows as the sidebar.
    fn projected(app: &App, needle: &str) -> Vec<Entry> {
        let mut entries = Vec::new();
        playlist_rows(
            app,
            selected_sort(app, Filter::Playlists),
            needle,
            &mut entries,
        );
        order_entries(
            app,
            Filter::Playlists,
            selected_sort(app, Filter::Playlists),
            &mut entries,
        );
        entries
    }

    /// Verify that ownership filtering composes with search and pins while
    /// retaining source indices, sort selection, and the saved local arrangement.
    #[test]
    fn by_you_uses_account_ownership_and_composes_with_search_sort_and_pins() {
        let mut app = ownership_app("by-you");
        app.settings.sidebar_order = [uri("b"), uri("c"), uri("a"), uri("d")].to_vec();
        app.settings.pinned_contexts = [uri("b"), uri("a")].to_vec();
        app.apply(Action::SetLibraryByYou(true), &egui::Context::default());
        let entries = projected(&app, "");
        assert!(entries.iter().any(|entry| entry.liked));
        assert_eq!(
            ids(&entries)
                .into_iter()
                .filter(|id| !id.is_empty())
                .collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.uri == uri("c"))
                .unwrap()
                .playlist_index,
            Some(2)
        );
        assert_eq!(ids(&projected(&app, "alpha")), ["c"]);
        assert!(projected(&app, "no match").is_empty());
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(ids(&projected(&app, "alpha")), ["c"]);
        app.settings.pinned_contexts.clear();
        let named = projected(&app, "");
        assert_eq!(
            named
                .iter()
                .filter(|entry| !entry.liked)
                .map(|entry| entry.uri.as_str())
                .collect::<Vec<_>>(),
            [uri("c"), uri("a")]
        );
        app.apply(Action::SetLibraryByYou(false), &egui::Context::default());
        assert_eq!(projected(&app, "").len(), 5);
        assert_eq!(
            app.settings.sidebar_order,
            [uri("b"), uri("c"), uri("a"), uri("d")]
        );
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Name);
        app.backend.shutdown();
    }

    /// Ensure changing accounts reevaluates ownership and that missing or empty
    /// account identities never match playlists whose owners are unknown.
    #[test]
    fn by_you_rechecks_ownership_after_account_changes_and_keeps_missing_owners_out() {
        let mut app = ownership_app("by-you-account");
        app.settings.library_by_you = true;
        app.user.as_mut().unwrap().id = "someone-else".into();
        assert_eq!(ids(&projected(&app, "alpha")), ["b"]);
        app.user = None;
        assert!(projected(&app, "").iter().all(|entry| entry.liked));
        app.library.playlists.get_mut().unwrap()[3].owner.id = Some(String::new());
        assert!(projected(&app, "beta").is_empty());
        app.backend.shutdown();
    }

    /// Ensure the owned view keeps collapsed folders collapsed, hides folders
    /// left empty, and disabling it restores the tree without changing
    /// folder expansion state.
    #[test]
    fn by_you_keeps_collapsed_folders_and_hides_emptied_ones() {
        use crate::player::RootlistEntry;
        let mut app = ownership_app("by-you-folders");
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            RootlistEntry::Playlist(uri("c")),
            RootlistEntry::FolderEnd,
            RootlistEntry::FolderStart {
                id: "empty".into(),
                name: "Empty".into(),
            },
            RootlistEntry::Playlist(uri("b")),
            RootlistEntry::FolderEnd,
        ];
        app.collapsed_folders = vec!["folder".into()];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        assert!(
            projected(&app, "")
                .iter()
                .any(|entry| entry.folder.is_some())
        );
        assert!(
            !projected(&app, "")
                .iter()
                .any(|entry| entry.uri == uri("c"))
        );
        app.settings.library_by_you = true;
        let entries = projected(&app, "");
        let folder = entries
            .iter()
            .find(|entry| {
                entry
                    .folder
                    .as_ref()
                    .is_some_and(|folder| folder.0 == "folder")
            })
            .expect("owned folder stays");
        assert_eq!(folder.folder.as_ref().unwrap().2, 1);
        assert_eq!(folder.depth, 0);
        assert!(!entries.iter().any(|entry| {
            entry
                .folder
                .as_ref()
                .is_some_and(|folder| folder.0 == "empty")
        }));
        // The collapsed folder keeps hiding its owned playlist; the other
        // owned playlist waits at the top level.
        assert!(
            !entries.iter().any(|entry| entry.uri == uri("c")),
            "collapsed folders stay collapsed"
        );
        let top = entries
            .iter()
            .find(|entry| entry.uri == uri("a"))
            .expect("owned top-level playlist stays");
        assert_eq!(top.depth, 0);
        assert!(entries.iter().any(|entry| entry.liked));
        // Expanding reveals the owned playlist inside its folder.
        app.collapsed_folders.clear();
        let expanded = projected(&app, "");
        let inside = expanded
            .iter()
            .find(|entry| entry.uri == uri("c"))
            .expect("owned playlist in its folder");
        assert_eq!(inside.depth, 1);
        app.collapsed_folders = vec!["folder".into()];
        app.settings.library_by_you = false;
        let restored = projected(&app, "");
        assert!(restored.iter().any(|entry| {
            entry
                .folder
                .as_ref()
                .is_some_and(|folder| folder.0 == "empty")
        }));
        assert_eq!(app.collapsed_folders, ["folder"]);
        app.backend.shutdown();
    }

    /// Verify the owned Spotify order keeps folders, uses the first duplicate
    /// rootlist entry, keeps unlisted playlists visible, and applies pins
    /// without rewriting data.
    #[test]
    fn by_you_spotify_order_keeps_folders_first_occurrences_missing_rows_and_pins() {
        use crate::player::RootlistEntry;
        let mut app = ownership_app("by-you-rootlist-index");
        let owner = app.user_id().unwrap().to_string();
        app.library.playlists.get_mut().unwrap()[3].owner.id = Some(owner);
        app.settings.library_by_you = true;
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            RootlistEntry::Playlist(uri("c")),
            RootlistEntry::Playlist(uri("b")),
            RootlistEntry::FolderEnd,
            RootlistEntry::Playlist(uri("a")),
            RootlistEntry::Playlist(uri("c")),
        ];
        let rootlist = app.rootlist.clone();
        let entries = projected(&app, "");
        let folder = entries
            .iter()
            .find(|entry| entry.folder.is_some())
            .expect("folder stays with the filter on");
        assert_eq!(folder.folder.as_ref().unwrap().2, 1);
        assert_eq!(folder.depth, 0);
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.uri == uri("c"))
                .expect("owned playlist stays in its folder")
                .depth,
            1
        );
        assert!(!entries.iter().any(|entry| entry.uri == uri("b")));
        assert_eq!(ids(&entries), ["", "c", "a", "d", ""]);
        app.settings.pinned_contexts = vec![uri("a")];
        assert_eq!(ids(&projected(&app, "")), ["a", "", "c", "d", ""]);
        assert_eq!(app.rootlist, rootlist);
        assert_eq!(
            app.library
                .playlists
                .get()
                .unwrap()
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c", "d"]
        );
        app.backend.shutdown();
    }

    /// Check that pre-filter settings load with By You disabled and an enabled
    /// preference survives serialization without requiring a settings migration.
    #[test]
    fn by_you_defaults_off_in_older_settings_and_round_trips() {
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.library_by_you);
        settings.library_by_you = true;
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(restored.library_by_you);
    }

    #[test]
    fn grid_cards_use_smaller_art_than_page_headers() {
        let images = [64, 300, 640]
            .map(|width| crate::api::models::Image {
                url: width.to_string(),
                width: Some(width),
                height: Some(width),
            })
            .to_vec();
        let playlist = Playlist {
            images: images.clone(),
            ..Default::default()
        };
        let entry = playlist_entry(Locale::English, &playlist, 0, "", false, 0, TEST_ART);
        assert_eq!(entry.image.as_deref(), Some("64"));
        assert_eq!(entry.grid_image.as_deref(), Some("300"));
        assert_eq!(pick_image(&images, 640), Some("640"));
    }

    #[test]
    fn library_grid_adds_columns_as_the_sidebar_grows() {
        let narrow = grid_layout(230.0);
        let medium = grid_layout(360.0);
        let wide = grid_layout(500.0);
        assert_eq!(narrow.columns, 2);
        assert_eq!(medium.columns, 3);
        assert_eq!(wide.columns, 4);
        for (width, layout) in [(230.0, narrow), (360.0, medium), (500.0, wide)] {
            let filled = layout.card_width * layout.columns as f32;
            assert!((filled - width).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn expanded_creator_filters_ignore_the_sidebar_ownership_preference() {
        let mut app = ownership_app("expanded-creators");
        app.settings.library_by_you = true;
        app.library.playlists.get_mut().unwrap()[1].owner.id = Some("spotify".into());
        let mut all = Vec::new();
        playlist_rows_with_creator(
            &app,
            LibrarySort::RecentlyPlayed,
            "",
            LibraryCreator::All,
            &mut all,
        );
        assert_eq!(all.len(), app.library.playlists.get().unwrap().len() + 1);
        let mut spotify = Vec::new();
        playlist_rows_with_creator(
            &app,
            LibrarySort::RecentlyPlayed,
            "",
            LibraryCreator::Spotify,
            &mut spotify,
        );
        assert_eq!(spotify.len(), 1);
        assert_eq!(spotify[0].uri, app.library.playlists.get().unwrap()[1].uri);
        assert!(!spotify[0].liked);
        assert!(app.settings.library_by_you);
        app.backend.shutdown();
    }

    #[test]
    fn expanded_grid_uses_available_width_without_changing_sidebar_cards() {
        assert_eq!(grid_layout(1400.0).columns, GRID_MAX_COLUMNS);
        let expanded = grid_layout_with_limit(1400.0, usize::MAX);
        assert!(expanded.columns > GRID_MAX_COLUMNS);
        assert!(expanded.card_width >= GRID_MIN_CARD_WIDTH);
        assert!((expanded.card_width * expanded.columns as f32 - 1400.0).abs() < 0.01);
    }

    #[test]
    fn grid_pin_and_play_controls_keep_opposite_corners() {
        let cover = Rect::from_min_size(pos2(10.0, 20.0), Vec2::splat(GRID_MIN_CARD_WIDTH));
        let pin = grid_pin_rect(cover);
        let play = grid_play_rect(cover);
        assert!(pin.center().x < cover.center().x && pin.center().y < cover.center().y);
        assert!(play.center().x > cover.center().x && play.center().y > cover.center().y);
        assert!(!pin.intersects(play));
    }

    #[test]
    fn grid_drop_positions_follow_visual_row_order() {
        let layout = grid_layout(360.0);
        let origin = pos2(20.0, 40.0);
        assert_eq!(grid_reorder_slot(pos2(21.0, 41.0), origin, layout, 8), 0);
        assert_eq!(
            grid_reorder_slot(
                pos2(origin.x + layout.card_width, origin.y + 1.0),
                origin,
                layout,
                8,
            ),
            1
        );
        assert_eq!(
            grid_reorder_slot(
                pos2(origin.x + 1.0, origin.y + layout.row_height + 1.0),
                origin,
                layout,
                8,
            ),
            3
        );
    }

    #[test]
    fn name_and_recent_sorts_keep_pins_and_do_not_rewrite_library_data() {
        let mut app = app("sorts");
        let mut entries = rows(&app);
        order_entries(
            &app,
            Filter::Playlists,
            LibrarySort::RecentlyPlayed,
            &mut entries,
        );
        assert_eq!(ids(&entries), ["d", "a", "b", "c"]);
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(ids(&entries), ["b", "c", "d", "a"]);
        app.settings.pinned_contexts = vec![uri("a")];
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(ids(&entries), ["a", "b", "c", "d"]);
        assert_eq!(ids(&rows(&app)), ["a", "b", "c", "d"]);
        app.backend.shutdown();
    }

    /// Duplicate saved keys keep their first rank, while rows absent from
    /// the saved order keep their relative positions without changing source data.
    #[test]
    fn ranked_sorts_keep_first_duplicate_and_stable_order_for_missing_entries() {
        use crate::player::RootlistEntry;

        let mut app = app("ranked-sorts");
        app.settings.liked_songs_pinned = false;
        app.settings.pinned_contexts.clear();
        app.recent_contexts = ["c", "a", "c"].map(uri).to_vec();
        app.settings.sidebar_order = ["c", "a", "c"].map(uri).to_vec();
        app.rootlist = ["c", "a", "c"]
            .map(|id| RootlistEntry::Playlist(uri(id)))
            .to_vec();

        for (sort, expected) in [
            (LibrarySort::RecentlyPlayed, ["c", "a", "b", "d"]),
            (LibrarySort::Local, ["b", "d", "c", "a"]),
            (LibrarySort::Spotify, ["c", "a", "b", "d"]),
        ] {
            let mut entries = rows(&app);
            order_entries(&app, Filter::Playlists, sort, &mut entries);
            assert_eq!(ids(&entries), expected, "{sort:?}");
        }

        app.settings.pinned_contexts = ["c", "a", "c"].map(uri).to_vec();
        let mut entries = rows(&app);
        order_entries(&app, Filter::Playlists, LibrarySort::Library, &mut entries);
        assert_eq!(ids(&entries), ["c", "a", "b", "d"]);
        assert_eq!(ids(&rows(&app)), ["a", "b", "c", "d"]);
        app.backend.shutdown();
    }

    #[test]
    fn switching_sort_and_filtered_drag_preserve_the_full_local_arrangement() {
        let mut app = app("saved");
        app.settings.sidebar_order = ["c", "a", "b", "d"].map(uri).to_vec();
        let saved = app.settings.sidebar_order.clone();
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(full_playlist_order(&app), ["b", "c", "d", "a"].map(uri));
        assert_eq!(app.settings.sidebar_order, saved);
        app.rootlist = vec![crate::player::RootlistEntry::Playlist(uri("d"))];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        assert_eq!(
            full_playlist_order(&app),
            saved,
            "a late rootlist cannot replace the chosen local order"
        );
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        let filtered: Vec<_> = rows(&app)
            .into_iter()
            .filter(|row| row.uri == uri("c") || row.uri == uri("a"))
            .rev()
            .collect();
        drop_playlist_row(&mut app, &filtered, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.sidebar_order, ["b", "a", "c", "d"].map(uri));
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        drop_playlist_row(&mut app, &filtered, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.sidebar_order, ["b", "a", "c", "d"].map(uri));
        assert_eq!(
            selected_sort(&app, Filter::Playlists),
            LibrarySort::Local,
            "recreating a saved arrangement still leaves the automatic sort"
        );
        app.backend.shutdown();
    }

    #[test]
    fn spotify_order_keeps_nested_folders_and_pins_visible_when_collapsed() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folders");
        app.rootlist = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            Playlist(uri("a")),
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("b")),
        ];
        app.collapsed_folders = vec!["inner".into()];
        app.settings.pinned_contexts = vec![uri("b")];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(
            entries
                .iter()
                .map(|row| (row.name.as_str(), row.depth))
                .collect::<Vec<_>>(),
            [
                ("Alpha", 0),
                ("Outer", 0),
                ("Zebra", 1),
                ("Inner", 1),
                ("Beta", 0)
            ]
        );
        app.collapsed_folders.clear();
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(
            entries
                .iter()
                .map(|row| (row.name.as_str(), row.depth))
                .collect::<Vec<_>>(),
            [
                ("Alpha", 0),
                ("Outer", 0),
                ("Zebra", 1),
                ("Inner", 1),
                ("alpha", 2),
                ("Beta", 0)
            ]
        );
        app.backend.shutdown();
    }

    /// Name keeps playlists in their folders, as Spotify does: each folder's
    /// rows follow it in name order, folders sort among their siblings by
    /// name, and a pin still comes out of its folder to the top (#651).
    #[test]
    fn name_order_sorts_within_each_folder() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("name-folders");
        app.settings.liked_songs_pinned = false;
        app.settings.pinned_contexts.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        app.rootlist = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            Playlist(uri("a")),
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            Playlist(uri("c")),
            Playlist(uri("b")),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
        ];
        let rows = |app: &App| {
            projected(app, "")
                .iter()
                .map(|row| (row.name.clone(), row.depth))
                .collect::<Vec<_>>()
        };
        let expected = |rows: &[(&str, u8)]| {
            rows.iter()
                .map(|(name, depth)| (name.to_string(), *depth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rows(&app),
            expected(&[
                ("Beta", 0),
                ("Liked Songs", 0),
                ("Outer", 0),
                ("Inner", 1),
                ("Alpha", 2),
                ("alpha", 2),
                ("Zebra", 1),
            ])
        );
        app.settings.pinned_contexts = vec![uri("b")];
        assert_eq!(
            rows(&app),
            expected(&[
                ("Alpha", 0),
                ("Beta", 0),
                ("Liked Songs", 0),
                ("Outer", 0),
                ("Inner", 1),
                ("alpha", 2),
                ("Zebra", 1),
            ])
        );
        // A search still lists matching playlists flat.
        assert!(projected(&app, "a").iter().all(|row| row.depth == 0));
        app.backend.shutdown();
    }

    #[test]
    fn permute_places_each_entry_at_its_rank() {
        let mut items = ['a', 'b', 'c', 'd', 'e'];
        permute(&mut items, &[3, 0, 4, 1, 2]);
        assert_eq!(items, ['d', 'a', 'e', 'b', 'c']);
    }

    #[test]
    fn dragging_before_a_collapsed_folder_and_unpinning_keep_the_drop_position() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-drop");
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("a")),
        ];
        app.collapsed_folders = vec!["folder".into()];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        drop_playlist_row(&mut app, &entries, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.sidebar_order, ["a", "b", "c", "d"].map(uri));
        app.settings.sidebar_order.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        app.settings.pinned_contexts = vec![uri("a")];
        let mut entries = rows(&app);
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        drop_playlist_row(&mut app, &entries, 1, 2, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.library_pins(), [LIKED_SONGS_KEY]);
        assert_eq!(app.settings.sidebar_order, ["b", "a", "c", "d"].map(uri));
        app.backend.shutdown();
    }

    #[test]
    fn folder_names_and_subtitles_follow_the_locale() {
        use crate::i18n::Locale;
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-locale");
        app.locale = Locale::German;
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: String::new(),
            },
            Playlist(uri("a")),
            Playlist(uri("b")),
            FolderEnd,
        ];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        assert_eq!(entries[0].name, "Ordner");
        assert_eq!(entries[0].subtitle, "Ordner • 2 Playlists");
        assert_eq!(entries[0].grid_subtitle, "2 Playlists");
        app.backend.shutdown();
    }

    #[test]
    fn added_sort_uses_actual_instants_and_keeps_missing_dates_last() {
        let mut app = app("dates");
        let mut entries = rows(&app);
        for (row, value) in entries.iter_mut().zip([
            Some("2026-09-09T09:00:00Z"),
            Some("2026-09-09T10:00:00+02:00"),
            None,
            Some("unknown"),
        ]) {
            row.added_at = saved_time(value);
        }
        entries.swap(0, 1);
        order_entries(
            &app,
            Filter::Albums,
            LibrarySort::RecentlyAdded,
            &mut entries,
        );
        assert_eq!(ids(&entries), ["a", "b", "c", "d"]);
        assert!(!LibrarySort::RecentlyAdded.supports(Filter::Playlists));
        assert!(!LibrarySort::RecentlyAdded.supports(Filter::Artists));
        assert!(LibrarySort::RecentlyAdded.supports(Filter::Podcasts));
        app.backend.shutdown();
    }

    #[test]
    fn preferences_round_trip_and_new_playlists_still_precede_saved_order() {
        let mut app = app("migration");
        app.settings = serde_json::from_str(
            r#"{"sidebar_order":["spotify:playlist:c","spotify:playlist:a","spotify:playlist:b"]}"#,
        )
        .unwrap();
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        assert_eq!(selected_sort(&app, Filter::Albums), LibrarySort::Library);
        assert_eq!(full_playlist_order(&app), ["d", "c", "a", "b"].map(uri));
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.settings
            .library_sort
            .insert(Filter::Albums, LibrarySort::RecentlyAdded);
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(restored, app.settings);
        app.backend.shutdown();
    }

    #[test]
    fn dropping_at_the_end_of_the_pin_block_keeps_the_item_pinned() {
        let mut app = app("pin-boundary");
        app.settings.pinned_contexts = [uri("d"), uri("a")].to_vec();
        let mut entries = rows(&app);
        entries.push(liked_entry(&app));
        order_entries(
            &app,
            Filter::Playlists,
            selected_sort(&app, Filter::Playlists),
            &mut entries,
        );

        drop_playlist_row(&mut app, &entries, 3, 3, LIKED_SONGS_KEY);
        apply_actions(&mut app);

        assert_eq!(
            app.settings.library_pins(),
            [uri("d"), uri("a"), LIKED_SONGS_KEY.into()]
        );
        app.backend.shutdown();
    }

    #[test]
    fn liked_songs_moves_among_pins_and_retains_its_local_position() {
        let mut app = app("liked-position");
        app.settings.pinned_contexts = [uri("d"), uri("a")].to_vec();
        let ordered = |app: &App| {
            let mut entries = rows(app);
            entries.push(liked_entry(app));
            order_entries(
                app,
                Filter::Playlists,
                selected_sort(app, Filter::Playlists),
                &mut entries,
            );
            entries
        };
        let entries = ordered(&app);
        assert_eq!(entries[0].ordering_key(), LIKED_SONGS_KEY);
        drop_playlist_row(&mut app, &entries, 3, 2, LIKED_SONGS_KEY);
        assert_eq!(
            app.settings.library_pins()[0],
            LIKED_SONGS_KEY,
            "the view only emits an action"
        );
        apply_actions(&mut app);
        assert_eq!(
            app.settings.library_pins(),
            [uri("d"), LIKED_SONGS_KEY.into(), uri("a")]
        );
        assert!(app.settings.sidebar_order.is_empty());
        let entries = ordered(&app);
        drop_playlist_row(&mut app, &entries, 3, 4, LIKED_SONGS_KEY);
        apply_actions(&mut app);
        assert!(!app.settings.liked_songs_pinned);
        let saved = [uri("b"), LIKED_SONGS_KEY.into(), uri("c")];
        assert_eq!(full_playlist_order(&app), saved);
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(
            full_playlist_order(&app),
            [uri("b"), uri("c"), LIKED_SONGS_KEY.into()]
        );
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        app.rootlist = vec![crate::player::RootlistEntry::Playlist(uri("c"))];
        app.user.as_mut().unwrap().id = "another-account".into();
        app.settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(
            full_playlist_order(&app),
            saved,
            "restart and account/rootlist changes preserve the local placement"
        );
        let filtered: Vec<_> = ordered(&app)
            .into_iter()
            .filter(|entry| entry.uri == uri("c") || entry.uri == uri("b"))
            .collect();
        drop_playlist_row(&mut app, &filtered, 0, 0, &uri("c"));
        apply_actions(&mut app);
        assert_eq!(
            full_playlist_order(&app),
            [uri("c"), uri("b"), LIKED_SONGS_KEY.into()],
            "a hidden Liked Songs keeps its place in the full arrangement"
        );
        assert!(
            liked_entry(&app).uri.is_empty(),
            "the ordering key is never a Spotify URI"
        );
        app.backend.shutdown();
    }

    #[test]
    fn unpinned_liked_songs_follows_recent_play_and_spotify_order_without_entering_folders() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("liked-sorts");
        app.settings.liked_songs_pinned = false;
        app.recent_contexts = vec![
            uri("a"),
            format!("spotify:user:{}:collection", app.user_id().unwrap()),
            uri("c"),
        ];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::RecentlyPlayed);
        assert_eq!(
            full_playlist_order(&app),
            [
                uri("a"),
                LIKED_SONGS_KEY.into(),
                uri("c"),
                uri("b"),
                uri("d")
            ]
        );
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("a")),
        ];
        app.collapsed_folders = vec!["folder".into()];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        let mut entries = vec![liked_entry(&app)];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert!(entries.last().unwrap().liked);
        assert_eq!(entries.last().unwrap().depth, 0);
        drop_playlist_row(&mut app, &entries, 0, 0, LIKED_SONGS_KEY);
        apply_actions(&mut app);
        assert_eq!(
            full_playlist_order(&app),
            [
                LIKED_SONGS_KEY.into(),
                uri("c"),
                uri("a"),
                uri("b"),
                uri("d")
            ]
        );
        let mut entries = rows(&app);
        entries.push(liked_entry(&app));
        let end = entries.len();
        drop_playlist_row(&mut app, &entries, 0, end, LIKED_SONGS_KEY);
        apply_actions(&mut app);
        assert_eq!(full_playlist_order(&app).last().unwrap(), LIKED_SONGS_KEY);
        app.backend.shutdown();
    }
}
