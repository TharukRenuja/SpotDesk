//! Window layout: panels, overlays, keyboard shortcuts.

use std::sync::Arc;

pub mod artist;
pub mod collection;
pub(crate) mod devices;
mod dialogs;
pub(crate) mod friends;
pub mod home;
mod jam;
mod keys;
pub mod library;
pub mod login;
mod lyrics;
pub(crate) use lyrics::clear_fullscreen_layout;
pub mod new_releases;
pub mod player_bar;
mod prerelease;
pub mod profile;
pub mod queue;
pub mod radio;
pub mod search;
pub mod settings;
pub mod show;
pub mod sidebar;
pub mod skin_cards;
mod soloist;
mod stats;
pub mod topbar;
mod update;
pub mod widgets;
pub mod winamp;

use egui::{Align2, Color32, Context, CornerRadius, Frame, Id, Margin, Rect, Stroke, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::backend::AuthStatus;
use crate::i18n::gettext;
use crate::model::{Action, Loadable, Page, ToastKind};
use crate::theme::{self, Icon};

pub(crate) fn cancel_stale_drag(ctx: &Context) {
    // A missed release leaves egui's drag snapshot blocking every scroll area.
    // Keep the release frame intact so drop targets can consume their payload.
    if ctx.input(|input| !input.pointer.any_down() && !input.pointer.any_released()) {
        ctx.stop_dragging();
        egui::DragAndDrop::clear_payload(ctx);
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let ctx = &ctx;
    keys::handle(app, ctx);
    for path in winamp::dropped_skins(ctx) {
        app.actions.push(Action::InstallSkin(path));
    }
    let cached_account = app.user.is_some()
        && (matches!(app.auth, AuthStatus::Starting | AuthStatus::Connecting)
            || (app.playback_restoring && matches!(app.auth, AuthStatus::Failed(_))))
        && app.setup == login::Setup::Done;
    let signed_in = (app.is_connected() && app.user.is_some()) || cached_account;
    let connecting = matches!(app.auth, AuthStatus::Connecting | AuthStatus::Starting)
        || (app.is_connected() && app.user.is_none());
    if !signed_in {
        player_bar::end_tint_session(ctx);
        let choosing_saved_account = app.welcome_account_login && !app.saved_accounts.is_empty();
        if !choosing_saved_account
            && ((app.setup != login::Setup::SignIn && connecting)
                || (app.setup == login::Setup::Done && matches!(app.auth, AuthStatus::Failed(_))))
        {
            login::restoring(app, ui);
        } else {
            login::show(app, ui, connecting);
        }
        dialogs::show(app, ctx);
        login::add_account_modal(app, ctx);
        update::show(app, ctx);
        toasts(app, ctx, 20.0);
        caption_buttons(ui, &app.palette, app.locale);
        fastframe_titlebar::resize(ui);
        return;
    }
    if app.setup == login::Setup::SignIn {
        login::show(app, ui, false);
        caption_buttons(ui, &app.palette, app.locale);
        fastframe_titlebar::resize(ui);
        return;
    }
    let soloist_view = app.soloist_view();
    if matches!(
        app.setup,
        login::Setup::Soloist | login::Setup::Web | login::Setup::Personalize | login::Setup::Ready
    ) {
        login::setup(app, ui);
        caption_buttons(ui, &app.palette, app.locale);
        fastframe_titlebar::resize(ui);
        return;
    }
    if !cached_account
        && app.setup != login::Setup::Done
        && soloist_view != crate::app::SoloistView::App
    {
        player_bar::end_tint_session(ctx);
        if soloist_view == crate::app::SoloistView::Loading {
            login::show(app, ui, true);
        } else {
            soloist::onboarding(app, ui);
        }
        toasts(app, ctx, 20.0);
        caption_buttons(ui, &app.palette, app.locale);
        fastframe_titlebar::resize(ui);
        return;
    }

    if titlebar_spans_window(cfg!(target_os = "macos"), fastframe_titlebar::enabled()) {
        fastframe_titlebar::drag(
            ui,
            Rect::from_min_size(
                ui.max_rect().min,
                vec2(
                    ui.max_rect().width(),
                    theme::top_bar_height() + theme::titlebar_inset(ui.ctx()),
                ),
            ),
        );
    }
    if app.lyrics_fullscreen.is_some() {
        player_bar::end_tint_session(ctx);
        lyrics::fullscreen(app, ui);
    } else {
        player_bar::show(app, ui);
        sidebar::show(app, ui);
        right_panel(app, ui);
        central(app, ui);
    }
    keep_room_for_panels(app, ctx);
    devices::popup(app, ctx);
    dialogs::show(app, ctx);
    login::add_account_modal(app, ctx);
    jam::join_sheet(app, ctx);
    update::show(app, ctx);
    widgets::drag_ghost(ctx, &app.palette, app.locale);
    toasts(app, ctx, theme::PLAYER_BAR_HEIGHT + 16.0);
    caption_buttons(ui, &app.palette, app.locale);
    fastframe_titlebar::resize(ui);
}

fn panel_openness(ctx: &Context, name: &str, open: bool) -> f32 {
    ctx.animate_bool_responsive(Id::new(name).with("animation"), open)
}

fn panel_fully_open(ctx: &Context, name: &str, open: bool) -> bool {
    open && panel_openness(ctx, name, open) == 1.0
}

pub(crate) const RIGHT_PANEL_ID: &str = "right-panel";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RightPanel {
    Queue,
    Lyrics,
    Friends,
}

impl RightPanel {
    fn requested(queue: bool, lyrics: bool, friends: bool) -> Option<Self> {
        if queue {
            Some(Self::Queue)
        } else if lyrics {
            Some(Self::Lyrics)
        } else if friends {
            Some(Self::Friends)
        } else {
            None
        }
    }
}

fn right_panel(app: &mut App, ui: &mut egui::Ui) {
    let id = Id::new("right-panel-content");
    let requested = RightPanel::requested(
        app.show_queue_panel,
        app.show_lyrics_panel,
        app.show_friends_panel,
    );
    // Retain outgoing content for the closing slide. Switching content reuses the same panel.
    let visible = requested.or_else(|| ui.ctx().data(|data| data.get_temp::<RightPanel>(id)));
    if let Some(visible) = visible {
        ui.ctx().data_mut(|data| data.insert_temp(id, visible));
        match visible {
            RightPanel::Queue => queue::side_panel(app, ui),
            RightPanel::Lyrics => lyrics::side_panel(app, ui),
            RightPanel::Friends => friends::side_panel(app, ui),
        }
    } else {
        panel_openness(ui.ctx(), RIGHT_PANEL_ID, false);
    }
}

/// Use egui's clipped slide, keeping normal resize behavior at rest.
fn animated_panel<R>(
    ui: &mut egui::Ui,
    panel: egui::Panel,
    name: &str,
    open: bool,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    if panel_fully_open(ui.ctx(), name, open) {
        Some(panel.show(ui, contents))
    } else {
        let mut visible = open;
        panel
            .resizable(false)
            .drag_to_open(false)
            .show_collapsible(ui, &mut visible, |ui| {
                ui.add_enabled_ui(open, contents).inner
            })
    }
}

/// The main window's narrowest width with these panels open: their least
/// widths and the page's.
fn main_min_width(page: f32, sidebar: bool, right_panel: bool) -> f32 {
    let sidebar = if sidebar { SIDEBAR_MIN_WIDTH } else { 0.0 };
    let right = if right_panel {
        theme::SIDE_PANEL_MIN_WIDTH
    } else {
        0.0
    };
    (sidebar + right + page).max(crate::window::MAIN_MIN_SIZE[0])
}

/// The sidebar's narrowest width.
pub(crate) const SIDEBAR_MIN_WIDTH: f32 = 210.0;

/// Raise the window's minimum width while the Queue or Lyrics panel is open,
/// so even at its narrowest the page beside the panels keeps the room its
/// top bar needs (#624), and lower it again once they close. Window managers
/// that tile ignore the minimum; the panels still give way there.
///
/// Full-screen lyrics draw no sidebar or side panel (an open queue becomes a
/// column inside them), so they ask for no room for them. A screen narrower
/// than the panels' minimum, such as a portrait monitor, then holds the
/// full-screen window without a minimum wider than itself (#783).
fn keep_room_for_panels(app: &App, ctx: &Context) {
    if crate::window::fixed_size() {
        return;
    }
    let panels = app.lyrics_fullscreen.is_none();
    let rail = if panels && !app.settings.sidebar_visible && !app.library_expanded {
        sidebar::RAIL_WIDTH
    } else {
        0.0
    };
    let width = main_min_width(
        topbar::least_width(ctx) + rail,
        panels && app.settings.sidebar_visible && !app.library_expanded,
        panels && (app.show_queue_panel || app.show_lyrics_panel || app.show_friends_panel),
    )
    .round();
    let id = Id::new("main-min-width");
    let sent = ctx.data(|data| data.get_temp::<f32>(id));
    // The window starts at MAIN_MIN_SIZE, so there is nothing to send until
    // the panels need more.
    if sent.unwrap_or(crate::window::MAIN_MIN_SIZE[0]) != width {
        ctx.data_mut(|data| data.insert_temp(id, width));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(vec2(
            width,
            crate::window::MAIN_MIN_SIZE[1],
        )));
    }
}

/// How a resizable side panel fits beside the page.
pub(crate) struct PanelFit {
    /// The widths the panel may take this frame.
    pub range: std::ops::RangeInclusive<f32>,
    /// Whether the room the page needs holds the panel under the width the
    /// person chose for it.
    pub yielding: bool,
}

/// Fit a side panel between `range` and the page beside it. The panel gives
/// up width, down to its minimum, so the page keeps `room_for_page`, the
/// least its top bar needs (#624). The width chosen for the panel stays in
/// the settings and comes back once the window widens again.
///
/// `room` is what the panel and everything after it share.
pub(crate) fn yielding_panel(
    ctx: &Context,
    id: &str,
    range: std::ops::RangeInclusive<f32>,
    chosen: f32,
    room: f32,
) -> PanelFit {
    let (min, max) = range.into_inner();
    let max = max.min(room).max(min);
    let width = chosen.clamp(min, max);
    // egui remembers the width the panel last drew at. While nobody drags
    // its handle, hand it back the chosen width, either way: a resize made
    // elsewhere (the fullscreen queue column shares the queue width) shows
    // here too, and the panel never writes a stale width back over it.
    let id = Id::new(id);
    if !ctx.is_being_dragged(id.with("__resize"))
        && let Some(mut state) = egui::containers::panel::PanelState::load(ctx, id)
        && (state.outer_rect.width() - width).abs() > 0.5
    {
        state.outer_rect.set_width(width);
        ctx.data_mut(|data| data.insert_persisted(id, state));
    }
    PanelFit {
        range: min..=max,
        yielding: max < chosen - 0.5,
    }
}

/// Whether the person is dragging this panel's resize handle right now.
pub(crate) fn panel_dragged(ctx: &Context, id: &str) -> bool {
    ctx.is_being_dragged(Id::new(id).with("__resize"))
}

/// Whether a panel's new width is one the person chose: it moved while not
/// held back by the page, or by their own drag.
pub(crate) fn panel_width_chosen(ctx: &Context, id: &str, fit: &PanelFit) -> bool {
    !fit.yielding || panel_dragged(ctx, id)
}

/// Keeps the most recent loading preview of each metadata type available to
/// the loaded hero as an artwork fallback. The fixed typed slot bounds this to
/// one playlist, album, artist, and show instead of scanning known metadata on
/// every loaded frame.
fn loading_preview<T>(
    ctx: &Context,
    key: &str,
    details: &Loadable<T>,
    known: impl FnOnce() -> Option<T>,
) -> Option<Arc<T>>
where
    T: Send + Sync + 'static,
{
    let memory_id = Id::new("collection-loading-preview");
    let key = Id::new(key);
    if details.get().is_some() {
        ctx.data(|data| data.get_temp::<(Id, Arc<T>)>(memory_id))
            .filter(|(stored_key, _)| *stored_key == key)
            .map(|(_, preview)| preview)
    } else {
        let preview = known().map(Arc::new);
        ctx.data_mut(|data| match &preview {
            Some(preview) => {
                data.insert_temp(memory_id, (key, Arc::clone(preview)));
            }
            None => data.remove::<(Id, Arc<T>)>(memory_id),
        });
        preview
    }
}

fn page_tint(app: &mut App) -> Option<Color32> {
    let page = app.page().clone();
    let image = match &page {
        Page::Playlist(id) => app
            .playlist_pages
            .get(id)
            .and_then(|page| page.playlist.get())
            .or_else(|| app.known_playlist(id))
            .and_then(|playlist| pick_image(&playlist.images, 64))
            .map(str::to_string),
        Page::Album(id) => app
            .album_pages
            .get(id)
            .and_then(|page| page.album.get())
            .or_else(|| app.known_album(id))
            .and_then(|album| pick_image(&album.images, 64))
            .map(str::to_string),
        Page::Artist(id) | Page::ArtistDiscography(id) => app
            .artist_pages
            .get(id)
            .and_then(|page| page.artist.get())
            .or_else(|| app.known_artist(id))
            .and_then(|artist| pick_image(&artist.images, 64))
            .map(str::to_string),
        Page::Profile(id) | Page::ProfileSection(id, _) => app
            .profiles
            .get(id)
            .and_then(|entry| entry.state.get())
            .and_then(|profile| profile.image.clone()),
        Page::Show(id) => app
            .show_pages
            .get(id)
            .and_then(|page| page.show.get())
            .or_else(|| app.known_show(id))
            .and_then(|show| pick_image(&show.images, 64))
            .map(str::to_string),
        Page::Radio(seed) => pick_image(&app.radio_images(seed), 64).map(str::to_string),
        Page::LikedSongs => {
            return app
                .settings
                .accent_from_art
                .then_some(Color32::from_rgb(0x50, 0x38, 0xc8));
        }
        _ => None,
    };
    if !app.settings.accent_from_art && image.is_some() {
        return None;
    }
    match image {
        Some(url) => app.tint_for(Some(&url)).or_else(|| app.now_playing_tint()),
        None => app.now_playing_tint(),
    }
}

fn central(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let tint = page_tint(app);
    egui::CentralPanel::default()
        .frame(Frame::new().fill(palette.window))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let page = app.page().clone();
            let overview = matches!(
                page,
                Page::Home | Page::Search | Page::Settings | Page::Queue
            );
            // The wash belongs to the page's hero, so it scrolls away with
            // it. The page's offset is known once it has been laid out, so
            // the previous frame's serves.
            let scrolled_id = Id::new(("page-scrolled", page.encode()));
            let scrolled = ui
                .ctx()
                .data(|data| data.get_temp::<f32>(scrolled_id))
                .unwrap_or(0.0);
            let countdown = matches!(&page, Page::Album(id)
                if app.album_pages.get(id).is_some_and(|page| page.prerelease.is_some()));
            // Countdown pages own their hero gradient. The generic artwork wash
            // otherwise leaves an unrelated color band behind the search bar.
            if !countdown && let Some((top, bottom)) = header_wash(&palette, overview, tint) {
                widgets::paint_vertical_gradient(ui, header_rect(rect, scrolled), top, bottom);
            }
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            // egui fades a scrolled page's edge into the panel's plain
            // colour, which shows as a pale band over a cover's tint; the
            // page keeps a flat edge under the header.
            ui.spacing_mut().scroll.fade.strength = 0.0;
            topbar::show(app, ui);
            if app.library_expanded {
                Frame::new().inner_margin(16.0).show(ui, |ui| {
                    sidebar::expanded(app, ui);
                });
                return;
            }
            // One banner at a time: a song that will not play matters more
            // than a slow app, which waits its turn.
            if app.dialog.is_none() && page != Page::Settings {
                if app.soloist_waiting() {
                    soloist::banner(app, ui);
                } else if app.audio_key_banner {
                    audio_key_banner(app, ui);
                } else if app.slow_banner {
                    slow_banner(app, ui);
                }
            }
            if page == Page::Settings {
                Frame::new()
                    .inner_margin(Margin {
                        left: widgets::PAGE_PADDING as i8,
                        right: widgets::PAGE_PADDING as i8,
                        top: 4,
                        bottom: 0,
                    })
                    .show(ui, |ui| settings::header(app, ui));
            }
            let page_key = page.encode();
            let mut area = egui::ScrollArea::vertical()
                .id_salt(("page", &page_key))
                .auto_shrink([false, false]);
            if matches!(
                page,
                Page::Home
                    | Page::NewReleases
                    | Page::Search
                    | Page::Browse(_)
                    | Page::Albums
                    | Page::Artists
                    | Page::Podcasts
                    | Page::Artist(_)
                    | Page::Profile(_)
                    | Page::Settings
            ) {
                area = area
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            }
            if let Some((_, offset)) = app.restore_scroll.take().filter(|(at, _)| *at == page_key) {
                area = area.vertical_scroll_offset(offset);
            }
            let scroll = crate::autoscroll::show(ui, area, egui::Vec2b::new(false, true), |ui| {
                Frame::new()
                    .inner_margin(Margin {
                        left: widgets::PAGE_PADDING as i8,
                        right: widgets::PAGE_PADDING as i8,
                        top: 4,
                        bottom: 48,
                    })
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.ctx().data_mut(|data| {
                            data.remove::<f32>(egui::Id::new("collection-sticky-top"))
                        });
                        match page {
                            Page::Home => home::show(app, ui),
                            Page::TopSongs => stats::show(app, ui),
                            Page::NewReleases => new_releases::page(app, ui),
                            Page::Search => search::show(app, ui),
                            Page::Browse(_) => search::browse_page(app, ui),
                            Page::LikedSongs => collection::liked(app, ui),
                            Page::Albums | Page::Artists | Page::Podcasts | Page::Episodes => {
                                library::show(app, ui, page)
                            }
                            Page::Playlist(id) => collection::playlist(app, ui, &id),
                            Page::Album(id) => collection::album(app, ui, &id),
                            Page::Artist(id) => artist::show(app, ui, &id),
                            Page::Profile(id) => profile::show(app, ui, &id),
                            Page::ProfileSection(id, section) => {
                                profile::show_section(app, ui, &id, section)
                            }
                            Page::ArtistDiscography(id) => artist::show_discography(app, ui, &id),
                            Page::Show(id) => show::show(app, ui, &id),
                            Page::Radio(seed) => radio::radio(app, ui, &seed),
                            Page::Queue => queue::page(app, ui),
                            Page::Settings => settings::body(app, ui),
                        }
                    });
                if app.dialog.is_none() && !app.show_devices {
                    keys::scroll_page(ui);
                }
            });
            app.page_scroll = Some((page_key, scroll.state.offset.y));
            ui.ctx()
                .data_mut(|data| data.insert_temp(scrolled_id, scroll.state.offset.y));
        });
}

/// Where the "Why?" link of the slow-app banner leads.
/// Where the "Why?" link of the audio-key banner leads.
pub const AUDIO_KEY_GUIDE: &str =
    "https://github.com/TharukRenuja/SpotDesk/blob/main/docs/troubleshooting.md#audio-key-refused";

/// A strip under the top bar suggesting a personal app, after Spotify
/// told the shared app, which only listeners signed in before 0.14.2 still
/// use, that it sent too many requests. It stays put while the
/// page scrolls, and goes when it is closed.
fn slow_banner(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(locale, "Spotify is taking longer than usual."),
        &gettext(
            locale,
            "Wait a moment, then try again. A personal Spotify application is not required.",
        ),
        false,
        vec![],
        Some(Action::CloseSlowBanner),
    );
}

/// A strip under the top bar after Spotify refused the key that decrypts a
/// song on this computer, offering another Spotify device, which fetches
/// its own audio, and the guide's explanation.
fn audio_key_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(
            locale,
            "Spotify won't let this computer play this song right now.",
        ),
        &gettext(
            locale,
            "Spotify refused the key that unlocks the audio. SpotDesk can't fix that, but it sometimes clears up on its own. You can still play on your phone or another Spotify device.",
        ),
        false,
        vec![
            (
                gettext(locale, "Play on another device"),
                Action::PlayOnAnotherDevice,
            ),
            (
                gettext(locale, "Why?"),
                Action::OpenUrl(AUDIO_KEY_GUIDE.into()),
            ),
        ],
        Some(Action::CloseAudioKeyBanner),
    );
}

/// A notice under the top bar: a bold line, with a spinner while `busy`, a
/// sentence or two, its buttons with the main one first, and a close button
/// unless the notice goes by itself.
fn banner(
    app: &mut App,
    ui: &mut egui::Ui,
    title: &str,
    text: &str,
    busy: bool,
    buttons: Vec<(std::borrow::Cow<'static, str>, Action)>,
    close: Option<Action>,
) {
    use crate::i18n::gettext;
    let palette = app.palette;
    let locale = app.locale;
    Frame::new()
        .outer_margin(Margin {
            left: widgets::PAGE_PADDING as i8,
            right: widgets::PAGE_PADDING as i8,
            top: 0,
            bottom: 8,
        })
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .inner_margin(Margin {
            left: 16,
            right: 6,
            top: 12,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if let Some(close) = close
                    && theme::icon_button(
                        ui,
                        Icon::X,
                        16.0,
                        palette.secondary,
                        palette.text,
                        &gettext(locale, "Close banner"),
                    )
                    .clicked()
                {
                    app.actions.push(close);
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    ui.horizontal(|ui| {
                        if busy {
                            theme::spinner(ui, 14.0, palette.accent);
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title)
                                    .font(theme::bold(14.0))
                                    .color(palette.text),
                            )
                            .wrap(),
                        );
                    });
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    if !buttons.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (index, (label, action)) in buttons.into_iter().enumerate() {
                                if theme::pill_button(ui, &palette, &label, index == 0).clicked() {
                                    app.actions.push(action);
                                }
                            }
                        });
                    }
                });
            });
        });
}

/// The gradient behind a page's header, top to bottom: the art's colour
/// blended into the window, stronger on a cover's own page than on an
/// overview, or else the palette's `tint` fading out, whose alpha is its
/// strength. `None` leaves the plain window.
fn header_wash(
    palette: &theme::Palette,
    overview: bool,
    art: Option<Color32>,
) -> Option<(Color32, Color32)> {
    if let Some(art) = art {
        if palette.window.a() < 255 {
            let strength = if overview { 0.12 } else { 0.24 };
            return Some((art.linear_multiply(strength), Color32::TRANSPARENT));
        }
        let strength = if overview { 0.45 } else { 0.85 };
        return Some((blend(palette.window, art, strength), palette.window));
    }
    (palette.tint.a() > 0).then_some((palette.tint, Color32::TRANSPARENT))
}

/// Where the header's wash is painted: the top of the panel, moved up by
/// how far the page has scrolled, so it leaves with the hero.
fn header_rect(panel: Rect, scrolled: f32) -> Rect {
    Rect::from_min_size(
        panel.min - vec2(0.0, scrolled.max(0.0)),
        vec2(panel.width(), 340.0),
    )
}

/// Without a native title bar, the top of every panel drags the window, not
/// only the page's top bar.
const fn titlebar_spans_window(on_macos: bool, custom_titlebar: bool) -> bool {
    on_macos || custom_titlebar
}

/// The room the top bar's own controls need beside the caption buttons: the
/// 760-point minimum with the default 250-point sidebar leaves 510 points.
const TOPBAR_MIN_CONTENT: f32 = 510.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WindowControlsReservation {
    pub topbar_width: f32,
    pub topbar_top: f32,
    pub queue_top: f32,
    pub lyrics_top: f32,
}

/// The caption buttons on the right belong to the outermost header: the
/// queue's or the lyrics' when either panel is open, otherwise the top bar,
/// beside its controls or above them when the page is too narrow.
fn controls_reservation(
    footprint: fastframe_titlebar::Footprint,
    queue: bool,
    lyrics: bool,
    topbar_width: f32,
) -> WindowControlsReservation {
    let mut space = WindowControlsReservation {
        topbar_width: 0.0,
        topbar_top: 0.0,
        queue_top: 0.0,
        lyrics_top: 0.0,
    };
    if footprint.right <= 0.0 {
        return space;
    }
    if queue {
        space.queue_top = footprint.height;
    } else if lyrics {
        space.lyrics_top = footprint.height;
    } else {
        let reserve = footprint.reserve(topbar_width, TOPBAR_MIN_CONTENT);
        space.topbar_width = reserve.inline_width;
        space.topbar_top = reserve.push_down;
    }
    space
}

/// Left-hand Linux controls sit above the sidebar's navigation rows.
pub(super) fn linux_left_controls_inset(ctx: &egui::Context) -> f32 {
    if !cfg!(target_os = "linux") {
        return 0.0;
    }
    let footprint = fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT);
    if footprint.left > 0.0 {
        footprint.height
    } else {
        0.0
    }
}

pub(super) fn window_controls_reservation(
    ctx: &egui::Context,
    queue: bool,
    lyrics: bool,
    topbar_width: f32,
) -> WindowControlsReservation {
    controls_reservation(
        fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT),
        queue,
        lyrics,
        topbar_width,
    )
}

/// Draws the caption buttons over the window's top corners in the palette's
/// colours: Windows' glyphs in the secondary text colour, GNOME's round
/// buttons in the text colour on the hover surface.
fn caption_buttons(ui: &mut egui::Ui, palette: &theme::Palette, locale: crate::i18n::Locale) {
    use crate::i18n::gettext;
    let style = fastframe_titlebar::Style {
        icon: if cfg!(target_os = "linux") {
            palette.text
        } else {
            palette.secondary
        },
        button: palette.surface_hover,
        header_height: theme::CUSTOM_TOP_BAR_HEIGHT,
    };
    // Literal calls, so xgettext extracts each label.
    let minimize = gettext(locale, "Minimize");
    let maximize = gettext(locale, "Maximize");
    let restore = gettext(locale, "Restore");
    let close = gettext(locale, "Close");
    let labels = fastframe_titlebar::Labels {
        minimize: &minimize,
        maximize: &maximize,
        restore: &restore,
        close: &close,
    };
    fastframe_titlebar::controls(ui, &style, &labels);
}

pub fn blend(base: Color32, tint: Color32, amount: f32) -> Color32 {
    let a = egui::Rgba::from(base);
    let b = egui::Rgba::from(tint);
    let mixed = a * (1.0 - amount) + b * amount;
    let mut color = Color32::from(mixed);
    color[3] = 255;
    color
}

fn restoration_notice(
    auth: &crate::backend::AuthStatus,
    playback: &crate::backend::LocalPlayback,
    locale: crate::i18n::Locale,
) -> (String, crate::model::ToastKind) {
    use crate::backend::{AuthStatus, LocalPlayback};
    use crate::model::ToastKind;
    match (auth, playback) {
        (AuthStatus::Failed(_), _) => (
            gettext(locale, "Couldn't restore session. Try again.").into_owned(),
            ToastKind::Error,
        ),
        (AuthStatus::Connected { .. }, LocalPlayback::Failed(_)) => (
            gettext(locale, "Couldn't restore playback. Try again.").into_owned(),
            ToastKind::Error,
        ),
        (AuthStatus::Connected { .. }, _) => (
            gettext(locale, "Restoring playback…").into_owned(),
            ToastKind::Loading,
        ),
        _ => (
            gettext(locale, "Restoring session…").into_owned(),
            ToastKind::Loading,
        ),
    }
}

fn toasts(app: &mut App, ctx: &egui::Context, bottom_offset: f32) {
    if app.toasts.is_empty() && !app.playback_restoring {
        return;
    }
    let failure_on_screen = app.setup == login::Setup::Done
        && app.user.is_none()
        && matches!(app.auth, AuthStatus::Failed(_));
    let picker_on_screen =
        app.user.is_none() && app.welcome_account_login && !app.saved_accounts.is_empty();
    let restoring =
        (app.playback_restoring && !failure_on_screen && !picker_on_screen).then(|| {
            let (message, kind) = restoration_notice(&app.auth, &app.local_playback, app.locale);
            crate::model::Toast {
                message,
                kind,
                created: std::time::Instant::now(),
                action: None,
            }
        });
    let palette = app.palette;
    let width = (ctx.content_rect().width() - 32.0).clamp(120.0, 380.0);
    let mut dismissed = Vec::new();
    let mut hovered = Vec::new();
    let mut actions = Vec::new();
    egui::Area::new(egui::Id::new("toasts"))
        .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -bottom_offset))
        .order(egui::Order::Tooltip)
        .interactable(true)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (index, toast) in app.toasts.iter().chain(restoring.iter()).enumerate() {
                let persistent = index >= app.toasts.len();
                let age = toast.created.elapsed().as_secs_f32();
                let remaining = (toast.lifetime().as_secs_f32() - age).max(0.0);
                let alpha = if persistent || toast.kind == ToastKind::Loading {
                    1.0
                } else if age < 0.15 {
                    age / 0.15
                } else {
                    (remaining / 0.4).min(1.0)
                };
                if !persistent {
                    let delay = if age < 0.15 || remaining < 0.4 {
                        0.033
                    } else {
                        remaining - 0.4
                    };
                    ctx.request_repaint_after(std::time::Duration::from_secs_f32(delay));
                }
                ui.set_opacity(alpha);
                ui.push_id((&toast.message, "notification"), |ui| {
                    let frame = Frame::new()
                        .fill(palette.overlay)
                        .stroke(Stroke::new(1.0, palette.outline))
                        .corner_radius(CornerRadius::same(theme::RADIUS))
                        .inner_margin(Margin::symmetric(14, 10))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 4],
                            blur: 16,
                            spread: 0,
                            color: palette.shadow,
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (icon, color) = match toast.kind {
                                    ToastKind::Loading => (Icon::Info, palette.accent),
                                    ToastKind::Info => (Icon::Info, palette.info()),
                                    ToastKind::Success => (Icon::CircleCheck, palette.success()),
                                    ToastKind::Warning => (Icon::TriangleAlert, palette.warning),
                                    ToastKind::Error => (Icon::CircleAlert, palette.danger),
                                };
                                if toast.kind == ToastKind::Loading {
                                    ui.add(egui::Spinner::new().size(16.0).color(color));
                                } else {
                                    theme::icon(ui, icon, 16.0, color);
                                }
                                let galley = crate::bidi::layout(
                                    ui.painter(),
                                    &toast.message,
                                    theme::medium(13.5),
                                    palette.text,
                                    (width - 90.0).max(30.0),
                                    6,
                                    Some('…'),
                                );
                                let label = ui
                                    .add(egui::Label::new(galley))
                                    .on_hover_text(&toast.message);
                                label.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Label,
                                        ui.is_enabled(),
                                        &toast.message,
                                    )
                                });
                                ui.ctx().accesskit_node_builder(label.id, |node| {
                                    node.set_live(egui::accesskit::Live::Polite)
                                });
                                if !persistent {
                                    let close = theme::icon_button(
                                        ui,
                                        Icon::X,
                                        14.0,
                                        palette.secondary,
                                        palette.text,
                                        &gettext(app.locale, "Dismiss notification"),
                                    );
                                    close.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::WidgetType::Button,
                                            ui.is_enabled(),
                                            gettext(app.locale, "Dismiss notification"),
                                        )
                                    });
                                    if close.clicked() {
                                        dismissed.push(index);
                                    }
                                }
                            });
                            if let Some((label, action)) = &toast.action {
                                if theme::soft_button(ui, &palette, None, label, false).clicked() {
                                    actions.push((**action).clone());
                                    dismissed.push(index);
                                }
                            } else if persistent
                                && toast.kind == ToastKind::Error
                                && theme::soft_button(
                                    ui,
                                    &palette,
                                    None,
                                    &gettext(app.locale, "Retry"),
                                    false,
                                )
                                .clicked()
                            {
                                actions.push(Action::RestartEngine);
                            }
                            if persistent && toast.kind == ToastKind::Error {
                                let diagnostic = match (&app.auth, &app.local_playback) {
                                    (AuthStatus::Failed(error), _) => Some(error),
                                    (_, crate::backend::LocalPlayback::Failed(error)) => {
                                        Some(error)
                                    }
                                    _ => None,
                                };
                                if let Some(error) = diagnostic {
                                    ui.set_max_width((width - 28.0).max(30.0));
                                    egui::CollapsingHeader::new(gettext(
                                        app.locale,
                                        "Technical details",
                                    ))
                                    .show(ui, |ui| {
                                        egui::ScrollArea::vertical().max_height(180.0).show(
                                            ui,
                                            |ui| {
                                                ui.label(error);
                                            },
                                        );
                                    });
                                }
                            }
                        });
                    if !persistent && frame.response.contains_pointer() {
                        hovered.push(index);
                    }
                });
            }
        });
    let now = std::time::Instant::now();
    for index in hovered {
        app.toasts[index].created = now - std::time::Duration::from_millis(150);
    }
    dismissed.sort_unstable();
    dismissed.dedup();
    for index in dismissed.into_iter().rev() {
        app.toasts.remove(index);
    }
    app.actions.extend(actions);
}

#[cfg(test)]
mod window_chrome_tests {
    use super::*;
    use fastframe_titlebar::Footprint;

    /// Windows' three buttons in its 48-point header.
    const BUTTONS: Footprint = Footprint {
        left: 0.0,
        right: 3.0 * 36.0 + 5.0,
        height: theme::CUSTOM_TOP_BAR_HEIGHT,
    };

    #[test]
    fn glass_header_tint_fades_without_repainting_the_window_surface() {
        let modes = theme::Modes::parse(include_str!("../../assets/themes/Glassy.theme")).unwrap();
        for palette in modes.light.into_iter().chain(modes.dark) {
            let art = Color32::from_rgb(110, 50, 230);
            let (hero, bottom) = header_wash(&palette, false, Some(art)).unwrap();
            let (overview, _) = header_wash(&palette, true, Some(art)).unwrap();
            assert_eq!(bottom, Color32::TRANSPARENT);
            assert!(hero.a() > overview.a());
            assert!(
                hero.a() < 70,
                "artwork should tint glass without masking it"
            );
            assert!(
                palette.window.a() >= 184,
                "the main surface keeps sufficient frost"
            );
        }
    }

    #[test]
    fn the_side_panels_drag_a_window_without_a_native_title_bar() {
        assert!(titlebar_spans_window(true, false));
        assert!(titlebar_spans_window(false, true));
        assert!(!titlebar_spans_window(false, false));
    }

    #[test]
    fn caption_space_belongs_to_the_outermost_header() {
        let values = |footprint, queue, lyrics| {
            let space = controls_reservation(footprint, queue, lyrics, f32::INFINITY);
            [
                space.topbar_width,
                space.topbar_top,
                space.queue_top,
                space.lyrics_top,
            ]
        };
        let [width, height] = [BUTTONS.right, BUTTONS.height];
        assert_eq!(values(BUTTONS, false, false), [width, 0.0, 0.0, 0.0]);
        assert_eq!(values(BUTTONS, true, false), [0.0, 0.0, height, 0.0]);
        assert_eq!(values(BUTTONS, false, true), [0.0, 0.0, 0.0, height]);
        assert_eq!(values(BUTTONS, true, true), [0.0, 0.0, height, 0.0]);
        // No buttons on the right: full screen, the native frame, macOS's
        // traffic lights, or a GNOME layout with them all on the left.
        let none = Footprint {
            left: 50.0,
            ..Footprint::default()
        };
        for (queue, lyrics) in [(false, false), (true, false), (false, true)] {
            assert_eq!(values(none, queue, lyrics), [0.0; 4]);
        }
    }

    #[test]
    fn minimum_windows_window_stacks_caption_space_above_the_topbar() {
        let available = 760.0 - 250.0;
        let space = controls_reservation(BUTTONS, false, false, available);
        assert_eq!(space.topbar_width, 0.0);
        assert_eq!(space.topbar_top, BUTTONS.height);

        let inline =
            controls_reservation(BUTTONS, false, false, TOPBAR_MIN_CONTENT + BUTTONS.right);
        assert_eq!(inline.topbar_width, BUTTONS.right);
        assert_eq!(inline.topbar_top, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_slides_reverse_and_disable_outgoing_controls() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        crate::motion::apply(&ctx, false);
        let draw = |time: f64, open: bool| {
            let mut reserved = 0.0;
            let mut enabled = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))),
                    ..Default::default()
                },
                |ui| {
                    let before = ui.available_width();
                    animated_panel(
                        ui,
                        egui::Panel::left("animated-test")
                            .exact_size(200.0)
                            .show_separator_line(false)
                            .frame(Frame::NONE),
                        "animated-test",
                        open,
                        |ui| {
                            enabled = Some(ui.is_enabled());
                            ui.label("Panel contents");
                        },
                    );
                    reserved = before - ui.available_width();
                },
            );
            output.textures_delta.clear();
            (reserved, enabled)
        };
        assert!((draw(0.0, true).0 - 200.0).abs() < 1.0);
        let closing = draw(1.0 / 60.0, false);
        assert!(closing.0 > 0.0 && closing.0 < 200.0);
        assert_eq!(closing.1, Some(false));
        let reversed = draw(2.0 / 60.0, true);
        assert!(reversed.0 >= closing.0 && reversed.0 <= 200.0);
        for frame in 3..30 {
            draw(f64::from(frame) / 60.0, false);
        }
        assert_eq!(draw(0.5, false).0, 0.0);
        crate::motion::apply(&ctx, true);
        assert!((draw(0.6, true).0 - 200.0).abs() < 1.0);
        assert_eq!(draw(0.7, false).0, 0.0);
    }

    #[test]
    fn switching_right_panel_content_keeps_the_page_width_stable() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        crate::motion::apply(&ctx, false);
        let draw = |time: f64, content: &str| {
            let mut reserved = 0.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))),
                    ..Default::default()
                },
                |ui| {
                    let before = ui.available_width();
                    animated_panel(
                        ui,
                        egui::Panel::right(RIGHT_PANEL_ID)
                            .exact_size(320.0)
                            .show_separator_line(false)
                            .frame(Frame::NONE),
                        RIGHT_PANEL_ID,
                        true,
                        |ui| {
                            ui.label(content);
                        },
                    );
                    reserved = before - ui.available_width();
                },
            );
            output.textures_delta.clear();
            reserved
        };
        for (frame, content) in ["Queue", "Lyrics", "Friends", "Queue"].iter().enumerate() {
            assert!((draw(frame as f64 / 60.0, content) - 320.0).abs() < 1.0);
        }
    }

    #[test]
    fn stale_drag_blocks_scrolling_until_recovered() {
        let ctx = Context::default();
        let draw = |stale: bool, recover: bool| {
            let mut offset = 0.0;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 300.0))),
                events: vec![
                    egui::Event::PointerMoved(egui::pos2(100.0, 100.0)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0.0, -60.0),
                        phase: egui::TouchPhase::Move,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                if stale {
                    ctx.set_dragged_id(Id::new("lost-drag"));
                    egui::DragAndDrop::set_payload(&ctx, "stale");
                }
                if recover {
                    cancel_stale_drag(&ctx);
                }
                offset = egui::ScrollArea::vertical()
                    .show(ui, |ui| {
                        ui.allocate_space(vec2(100.0, 2000.0));
                    })
                    .state
                    .offset
                    .y;
            });
            output.textures_delta.clear();
            offset
        };
        let before = draw(false, false);
        assert_eq!(draw(true, false), before);
        assert!(draw(false, true) > before);
        assert!(ctx.dragged_id().is_none());
        assert!(!egui::DragAndDrop::has_any_payload(&ctx));
    }

    #[test]
    fn drag_recovery_preserves_held_drag_and_release_payload() {
        let ctx = Context::default();
        for pressed in [true, false] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events: vec![egui::Event::PointerButton {
                        pos: egui::pos2(10.0, 10.0),
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |_ui| {
                    if pressed {
                        ctx.set_dragged_id(Id::new("held-drag"));
                        egui::DragAndDrop::set_payload(&ctx, "drop");
                    }
                    cancel_stale_drag(&ctx);
                    assert!(egui::DragAndDrop::has_any_payload(&ctx));
                    if pressed {
                        assert!(ctx.dragged_id().is_some());
                    }
                },
            );
            output.textures_delta.clear();
        }
    }

    #[test]
    fn restoration_notice_distinguishes_session_playback_and_retryable_failure() {
        use crate::backend::{AuthStatus, LocalPlayback};
        let locale = crate::i18n::Locale::English;
        assert_eq!(
            restoration_notice(&AuthStatus::Connecting, &LocalPlayback::Connecting, locale).0,
            "Restoring session…"
        );
        let connected = AuthStatus::Connected {
            username: "listener".into(),
        };
        assert_eq!(
            restoration_notice(&connected, &LocalPlayback::Connecting, locale).0,
            "Restoring playback…"
        );
        let failed = restoration_notice(
            &connected,
            &LocalPlayback::Failed("Unavailable".into()),
            locale,
        );
        assert_eq!(failed.1, crate::model::ToastKind::Error);
        assert_eq!(failed.0, "Couldn't restore playback. Try again.");
        assert!(
            restoration_notice(
                &AuthStatus::Failed("Expired".into()),
                &LocalPlayback::Connecting,
                locale
            )
            .0
            .contains("Couldn't restore session")
        );
    }

    /// A page fades from its cover's colour while art tints the interface,
    /// otherwise from the palette's own wash, and from nothing when the
    /// palette has none.
    #[test]
    fn the_header_fades_from_the_art_or_the_palettes_wash() {
        let mut palette = theme::Palette::dark();
        assert_eq!(header_wash(&palette, false, None), None);

        let art = Color32::from_rgb(0x50, 0x38, 0xc8);
        let (page, _) = header_wash(&palette, false, Some(art)).unwrap();
        let (overview, _) = header_wash(&palette, true, Some(art)).unwrap();
        assert_eq!(page, blend(palette.window, art, 0.85));
        assert_eq!(overview, blend(palette.window, art, 0.45));

        palette.tint = Color32::from_black_alpha(24);
        assert_eq!(
            header_wash(&palette, false, None),
            Some((palette.tint, Color32::TRANSPARENT))
        );
        assert_eq!(
            header_wash(&palette, false, Some(art)).unwrap().0,
            page,
            "art wins over the wash"
        );
    }

    /// The wash sits at the top of an unscrolled page and leaves with the
    /// hero as the page scrolls, instead of staying behind the page.
    #[test]
    fn the_header_wash_scrolls_away_with_the_page() {
        let panel = Rect::from_min_size(egui::pos2(0.0, 80.0), vec2(800.0, 600.0));
        assert_eq!(header_rect(panel, 0.0).min, panel.min);
        assert_eq!(header_rect(panel, 0.0).width(), 800.0);
        assert_eq!(header_rect(panel, 120.0).min.y, panel.min.y - 120.0);
        assert_eq!(header_rect(panel, 120.0).max.y, panel.min.y + 220.0);
        assert!(
            header_rect(panel, 400.0).max.y < panel.min.y,
            "gone once scrolled past"
        );
        assert_eq!(
            header_rect(panel, -5.0).min,
            panel.min,
            "no overscroll bounce"
        );
    }
}
