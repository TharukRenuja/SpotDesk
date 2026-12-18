//! Widgets shared by every view: covers, cards, track rows, menus, sliders.

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Sense, Stroke, Ui, UiBuilder, Vec2,
    pos2, vec2,
};

use crate::api::models::*;
use crate::app::App;
use crate::i18n::{Locale, gettext, ngettext, pgettext};
use crate::model::{Action, Dialog, DragEntry, DragTrack, Page, RowContext, RowPick};
use crate::theme::{self, Icon, Palette};
use crate::util;

pub const CARD_WIDTH: f32 = 172.0;
/// The cover inside a card, within its 12 point padding.
pub const CARD_ART: f32 = CARD_WIDTH - 24.0;
pub const CARD_GAP: f32 = 14.0;
pub const PAGE_PADDING: f32 = 24.0;

/// Draws an image (or a placeholder) in a square.
pub fn cover(
    ui: &mut Ui,
    palette: &Palette,
    url: Option<&str>,
    size: f32,
    radius: f32,
    fallback: Icon,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_cover(ui, palette, url, rect, radius, fallback, None);
    rect
}

#[derive(Default)]
pub(super) struct CoverSources<'a> {
    pub requested: Option<&'a str>,
    pub previous: Option<&'a str>,
    pub softened: Option<&'a egui::TextureHandle>,
    pub thumbnail: Option<&'a str>,
    pub align_thumbnail: bool,
}

pub fn paint_cover(
    ui: &Ui,
    palette: &Palette,
    url: Option<&str>,
    rect: Rect,
    radius: f32,
    fallback: Icon,
    art: Option<&crate::images::ArtLoader>,
) {
    paint_cover_with_thumbnail(
        ui,
        palette,
        CoverSources {
            requested: url,
            ..Default::default()
        },
        rect,
        radius,
        fallback,
        art,
    );
}

/// Paints the requested cover, keeping a softened thumbnail visible until it
/// is ready.
pub(super) fn paint_cover_with_thumbnail(
    ui: &Ui,
    palette: &Palette,
    sources: CoverSources<'_>,
    rect: Rect,
    radius: f32,
    fallback: Icon,
    art: Option<&crate::images::ArtLoader>,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let corner = CornerRadius::same(radius.min(127.0) as u8);
    let round = radius >= rect.width() / 2.0;
    let at = |url| CoverAt {
        url,
        rect,
        corner,
        round,
    };
    // A copy at this size, or while it is made, the nearest copy of the
    // same artwork already on the GPU.
    let loaded = sources.requested.is_some_and(|url| {
        paint_cover_url(ui, at(url), art, false) || paint_nearest_copy(ui, at(url), art)
    }) || sources
        .previous
        .is_some_and(|url| paint_ready_cover_url(ui, at(url), art))
        || sources.softened.is_some_and(|texture| {
            paint_cover_texture(
                ui,
                egui::load::SizedTexture::from_handle(texture),
                rect,
                corner,
                round,
                sources.align_thumbnail,
            );
            true
        })
        || sources
            .thumbnail
            .is_some_and(|url| paint_cover_url(ui, at(url), art, sources.align_thumbnail));
    if !loaded {
        let painter = ui.painter();
        let fill = if palette.dark {
            palette.surface_hover
        } else {
            palette.surface_active
        };
        if radius >= rect.width() / 2.0 - 0.5 {
            painter.circle_filled(rect.center(), rect.width() / 2.0, fill);
        } else {
            painter.rect_filled(rect, corner, fill);
        }
        let icon_size = (rect.width() * 0.42).clamp(12.0, 64.0);
        theme::paint_icon(ui, fallback, rect, icon_size, palette.dim);
    }
}

/// A cover to paint: its artwork, where it goes, and its corners.
#[derive(Clone, Copy)]
struct CoverAt<'a> {
    url: &'a str,
    rect: Rect,
    corner: CornerRadius,
    round: bool,
}

/// Paints `cover`'s artwork only if it needs no wait on the network: a
/// copy made from bytes already loaded, or one already on the GPU.
fn paint_ready_cover_url(
    ui: &Ui,
    cover: CoverAt<'_>,
    art: Option<&crate::images::ArtLoader>,
) -> bool {
    art.is_some_and(|art| art.is_ready(cover.url)) && paint_cover_url(ui, cover, art, false)
        || paint_nearest_copy(ui, cover, art)
}

/// The size of the copy of a cover drawn at `rect`.
fn cover_copy_pixels(ui: &Ui, rect: Rect) -> u32 {
    crate::images::cover_pixels(rect.width().max(rect.height()) * ui.ctx().pixels_per_point())
}

/// Paints the copy of `cover`'s artwork already on the GPU that is nearest
/// the size it is drawn at, without asking for one to be made. The artwork
/// loader's bytes may be on their way back from the disk for another size
/// meanwhile; the copy is the texture egui already holds.
fn paint_nearest_copy(ui: &Ui, cover: CoverAt<'_>, art: Option<&crate::images::ArtLoader>) -> bool {
    let Some(art) = art else {
        return false;
    };
    let Some(uri) = art.nearest_copy(cover.url, cover_copy_pixels(ui, cover.rect)) else {
        return false;
    };
    let image = egui::Image::new(uri.as_str())
        .texture_options(crate::images::COVER_TEXTURE)
        .show_loading_spinner(false);
    let Ok(egui::load::TexturePoll::Ready { texture }) =
        image.load_for_size(ui.ctx(), cover.rect.size())
    else {
        return false;
    };
    art.touch(cover.url);
    let [width, height] = [texture.size.x, texture.size.y].map(|side| side.round() as usize);
    art.note_texture(cover.url, &uri, width, height);
    paint_cover_texture(ui, texture, cover.rect, cover.corner, cover.round, false);
    true
}

/// How long after it was last the playing song's the last song's cover may
/// stand in for the next one's: long enough for a cover to load, short enough
/// that one which cannot be had, or a song after a gap, shows the placeholder.
const PLAYING_COVER_HOLD: f64 = 2.0;

/// The playing song's cover last shown whole in one place, and the input
/// time it was last the one asked for there.
#[derive(Clone)]
struct ShownCover {
    url: std::sync::Arc<str>,
    seen: f64,
}

/// The cover that stands in for `url`'s while it loads: the last one shown,
/// if it was another song's and it was the one asked for a moment ago.
fn stand_in(
    shown: Option<&ShownCover>,
    url: Option<&str>,
    now: f64,
) -> Option<std::sync::Arc<str>> {
    let shown = shown?;
    (url.is_some_and(|url| *shown.url != *url) && now - shown.seen < PLAYING_COVER_HOLD)
        .then(|| std::sync::Arc::clone(&shown.url))
}

/// Paints the playing song's cover. A new song's cover still being made
/// keeps the last song's in its place for a moment, so a change of song
/// does not pass through the placeholder. `key` tells apart the places that
/// show it.
pub fn playing_cover(
    ui: &Ui,
    palette: &Palette,
    art: &crate::images::ArtLoader,
    key: &str,
    url: Option<&str>,
    rect: Rect,
    radius: f32,
) {
    let id = egui::Id::new(("playing-cover", key));
    let now = ui.input(|input| input.time);
    let shown = ui.ctx().data(|data| data.get_temp::<ShownCover>(id));
    let previous = stand_in(shown.as_ref(), url, now);
    paint_cover_with_thumbnail(
        ui,
        palette,
        CoverSources {
            requested: url,
            previous: previous.as_deref(),
            ..Default::default()
        },
        rect,
        radius,
        Icon::Music,
        Some(art),
    );
    // Remembered while its own cover has a copy, from the frame it shows.
    if let Some(url) = url
        && art.has_copy(url)
    {
        let url = match shown {
            Some(shown) if *shown.url == *url => shown.url,
            _ => std::sync::Arc::from(url),
        };
        ui.ctx()
            .data_mut(|data| data.insert_temp(id, ShownCover { url, seen: now }));
    }
}

/// Paints `cover`'s artwork from a copy scaled on the CPU to the pixels it
/// covers, so the GPU holds no more than the screen shows and fine detail
/// survives. Artwork that is not fetched over the network is drawn as it is.
fn paint_cover_url(
    ui: &Ui,
    cover: CoverAt<'_>,
    art: Option<&crate::images::ArtLoader>,
    shift_thumbnail: bool,
) -> bool {
    let CoverAt {
        url,
        rect,
        corner,
        round,
    } = cover;
    if let Some(art) = art {
        art.touch(url);
    }
    let scaled = (url.starts_with("https://") || url.starts_with("http://"))
        .then(|| crate::images::scaled_uri(url, cover_copy_pixels(ui, rect)));
    let uri = scaled.as_deref().unwrap_or(url);
    let image = egui::Image::new(uri)
        .texture_options(crate::images::COVER_TEXTURE)
        .show_loading_spinner(false);
    let Ok(egui::load::TexturePoll::Ready { texture }) = image.load_for_size(ui.ctx(), rect.size())
    else {
        return false;
    };
    match art {
        Some(art) => {
            let [width, height] =
                [texture.size.x, texture.size.y].map(|side| side.round() as usize);
            // Only on the frame this copy's texture first appears: the same
            // artwork can be wanted at another size, a row's and a page
            // header's, and releasing the bytes on every frame of the one
            // already made would snatch them from the other each time they
            // came back from the disk, so it never got made.
            if art.note_texture(url, uri, width, height) {
                art.release_bytes(url);
                crate::images::forget_decoded(ui.ctx(), uri);
            }
        }
        // Nothing tracks this cover's copies, so let go of the decoded one
        // as soon as egui holds the texture.
        None => crate::images::forget_decoded(ui.ctx(), uri),
    }
    paint_cover_texture(ui, texture, rect, corner, round, shift_thumbnail);
    true
}

fn paint_cover_texture(
    ui: &Ui,
    texture: egui::load::SizedTexture,
    rect: Rect,
    corner: CornerRadius,
    round: bool,
    shift_thumbnail: bool,
) {
    let image_aspect = texture.size.x / texture.size.y;
    let rect_aspect = rect.width() / rect.height();
    let mut uv = if image_aspect > rect_aspect {
        let visible_width = rect_aspect / image_aspect;
        let inset = (1.0 - visible_width) / 2.0;
        Rect::from_min_max(pos2(inset, 0.0), pos2(1.0 - inset, 1.0))
    } else {
        let visible_height = image_aspect / rect_aspect;
        let inset = (1.0 - visible_height) / 2.0;
        Rect::from_min_max(pos2(0.0, inset), pos2(1.0, 1.0 - inset))
    };
    if shift_thumbnail {
        // Spotify's larger rendition lands about one thumbnail texel down
        // and right. Crop the preview's last row and column so it starts in
        // that same position and holds still when the full cover replaces it.
        uv.max -= uv.size() / 64.0;
    }
    if round {
        ui.painter().add(round_cover_mesh(texture.id, rect, uv));
        return;
    }
    egui::Image::new(texture)
        .uv(uv)
        .corner_radius(corner)
        .paint_at(ui, rect);
}

fn round_cover_mesh(texture: egui::TextureId, rect: Rect, uv: Rect) -> egui::Mesh {
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.center(),
        uv: uv.center(),
        color: Color32::WHITE,
    });
    const SEGMENTS: u32 = 128;
    for i in 0..=SEGMENTS {
        let angle = std::f32::consts::TAU * i as f32 / SEGMENTS as f32;
        let direction = vec2(angle.cos(), angle.sin());
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rect.center() + direction * rect.size() / 2.0,
            uv: uv.center() + direction * uv.size() / 2.0,
            color: Color32::WHITE,
        });
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    mesh
}

/// A soft drop shadow under a cover or card.
pub fn paint_shadow(ui: &Ui, palette: &Palette, rect: Rect, radius: f32) {
    if !palette.dark {
        return;
    }
    let shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    ui.painter()
        .add(shadow.as_shape(rect, CornerRadius::same(radius as u8)));
}

/// Fills `rect` with a vertical gradient from `top` to `bottom`.
pub fn paint_vertical_gradient(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    ui.painter().add(vertical_gradient(rect, top, bottom));
}

/// A gradient shape whose bounds can be set after laying out its content.
pub fn vertical_gradient(rect: Rect, top: Color32, bottom: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
}

/// Lays out only the rows that intersect the visible area of the enclosing
/// scroll view. Every row must occupy exactly `row_height`.
pub fn virtual_rows(
    ui: &mut Ui,
    count: usize,
    row_height: f32,
    mut row: impl FnMut(&mut Ui, usize),
) {
    if count == 0 {
        return;
    }
    let previous_spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let clip = ui.clip_rect();
    let start_y = ui.cursor().top();
    let width = ui.available_width();
    // Retain a neighbour on either side so Tab can focus it and scroll it in.
    let first = (((clip.top() - start_y) / row_height).floor().max(0.0) as usize)
        .min(count)
        .saturating_sub(1);
    let last = (((clip.bottom() - start_y) / row_height).ceil().max(0.0) as usize + 1).min(count);
    if first > 0 {
        ui.allocate_space(vec2(width, first as f32 * row_height));
    }
    for index in first..last {
        row(ui, index);
    }
    if last < count {
        ui.allocate_space(vec2(width, (count - last) as f32 * row_height));
    }
    ui.spacing_mut().item_spacing = previous_spacing;
}

/// A wrapping grid of cards, laid out row by row so only visible cards are
/// measured and painted.
pub fn virtual_wrapped_cards(ui: &mut Ui, count: usize, mut card: impl FnMut(&mut Ui, usize, f32)) {
    if count == 0 {
        return;
    }
    let spacing = CARD_GAP / 2.0;
    let row_width = ui.available_width().max(1.0);
    let cards_per_row = ((row_width + spacing) / (CARD_WIDTH + spacing))
        .floor()
        .max(1.0) as usize;
    let card_width =
        ((row_width - spacing * (cards_per_row - 1) as f32) / cards_per_row as f32).floor();
    let card_height = card_row_height(ui, card_width);
    let row_count = count.div_ceil(cards_per_row);
    // CARD_GAP is already in the row height. Do not also inherit item_spacing.y.
    let previous_spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let grid_id = ui.unique_id().with("virtual-card");
    virtual_rows(ui, row_count, card_height + CARD_GAP, |ui, row| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(spacing, CARD_GAP);
            let start = row * cards_per_row;
            let end = (start + cards_per_row).min(count);
            for index in start..end {
                ui.scope_builder(UiBuilder::new().id(grid_id.with(index)), |ui| {
                    card(ui, index, card_width);
                });
            }
        });
        ui.allocate_space(vec2(row_width, CARD_GAP));
    });
    ui.spacing_mut().item_spacing = previous_spacing;
}

/// Asks for the next page when the user scrolls near the end of a list.
pub fn load_more_when_near_end(ui: &Ui, app: &mut App, page: Page, can_load: bool) {
    if can_load && list_near_end(ui) {
        app.actions.push(Action::LoadMore(page));
    }
}

pub(super) fn list_near_end(ui: &Ui) -> bool {
    ui.cursor().top() - ui.clip_rect().bottom() < 900.0
}

/// One entry in a popup menu. Closes the menu when chosen.
pub fn menu_item(ui: &mut Ui, palette: &Palette, icon: Option<Icon>, label: &str) -> bool {
    menu_item_enabled(ui, palette, icon, label, true)
}

pub fn menu_item_enabled(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
) -> bool {
    menu_item_response(ui, palette, icon, label, enabled, false).1
}

/// A menu item that may be highlighted as the keyboard's choice, as the
/// pointer would highlight it. Returns its response and whether it was
/// clicked.
fn menu_item_response(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
    highlighted: bool,
) -> (egui::Response, bool) {
    let metrics = palette.style;
    let icon_size = metrics.icon_size;
    let padding = theme::Style::padding(metrics.menu_item_padding);
    let height = metrics
        .menu_item_height
        .max(theme::regular(13.5).size + padding.y * 2.0)
        .max(icon_size + padding.y * 2.0);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, height),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        if (response.hovered() || highlighted) && enabled {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(metrics.menu_item_radius),
                palette.surface_hover,
            );
        }
        let color = if enabled { palette.text } else { palette.dim };
        let mut x = rect.left() + padding.x;
        if let Some(icon) = icon {
            let icon_rect = Rect::from_center_size(
                pos2(x + icon_size / 2.0, rect.center().y),
                Vec2::splat(icon_size),
            );
            icon.image(
                if enabled {
                    palette.secondary
                } else {
                    palette.dim
                },
                icon_size,
            )
            .paint_at(ui, icon_rect);
            x += icon_size + 10.0;
        }
        // A playlist can be named a paragraph; the label ends at the menu's
        // edge instead of running past it.
        let galley = crate::bidi::layout(
            ui.painter(),
            label,
            theme::regular(13.5),
            color,
            (rect.right() - padding.x - x).max(0.0),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        let text_rect = Rect::from_min_max(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            pos2(
                rect.right() - padding.x,
                rect.center().y + galley.size().y / 2.0,
            ),
        );
        ui.painter()
            .galley(crate::bidi::galley_pos(text_rect, &galley), galley, color);
    }
    response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled && ui.is_enabled(), label);
        if highlighted {
            info.selected = Some(true);
        }
        info
    });
    theme::focus_ring(ui, &response);
    if enabled {
        crate::autoscroll::row(ui, &response);
    }
    let clicked = enabled && response.clicked();
    if clicked {
        ui.close();
    }
    (response, clicked)
}

/// One entry in a popup menu that opens a child submenu.
pub fn menu_submenu<R>(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    submenu(ui, palette, icon, label, None, add_contents)
}

/// A submenu that holds a field to type in. A click inside it focuses the
/// field or scrolls its list instead of closing the menu; its entries still
/// close the menu when chosen.
fn menu_submenu_with_field<R>(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    submenu(
        ui,
        palette,
        icon,
        label,
        Some(egui::PopupCloseBehavior::CloseOnClickOutside),
        add_contents,
    )
}

fn submenu_content_width(bounds: Rect, parent: Rect) -> f32 {
    let side = (bounds.right() - parent.right()).max(parent.left() - bounds.left());
    (side - 24.0).clamp(1.0, 220.0)
}

fn submenu<R>(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    close_behavior: Option<egui::PopupCloseBehavior>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let is_in_menu = egui::menu::is_in_menu(ui);
    let submenu_id = egui::menu::SubMenu::id_from_widget_id(response.id);
    let is_open = if is_in_menu {
        egui::menu::MenuState::from_ui(ui, |state, _| state.open_item == Some(submenu_id))
    } else {
        egui::Popup::menu(&response).is_open()
    };

    if ui.is_rect_visible(rect) {
        if response.hovered() || is_open {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), palette.surface_hover);
        }
        let color = palette.text;
        let mut x = rect.left() + 10.0;
        if let Some(icon) = icon {
            let icon_rect =
                Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0));
            icon.image(palette.secondary, 16.0).paint_at(ui, icon_rect);
            x += 26.0;
        }

        let arrow_galley = crate::bidi::layout(
            ui.painter(),
            egui::menu::SubMenuButton::RIGHT_ARROW,
            theme::regular(11.0),
            palette.secondary,
            16.0,
            1,
            None,
        );
        let arrow_width = arrow_galley.size().x;
        let arrow_rect = Rect::from_min_max(
            pos2(
                rect.right() - 10.0 - arrow_width,
                rect.center().y - arrow_galley.size().y / 2.0,
            ),
            pos2(
                rect.right() - 10.0,
                rect.center().y + arrow_galley.size().y / 2.0,
            ),
        );
        ui.painter().galley(
            crate::bidi::galley_pos(arrow_rect, &arrow_galley),
            arrow_galley,
            palette.secondary,
        );

        let max_text_width = (rect.right() - 10.0 - arrow_width - 6.0 - x).max(0.0);
        let galley = crate::bidi::layout(
            ui.painter(),
            label,
            theme::regular(13.5),
            color,
            max_text_width,
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        let text_rect = Rect::from_min_max(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            pos2(
                rect.right() - 10.0 - arrow_width - 6.0,
                rect.center().y + galley.size().y / 2.0,
            ),
        );
        ui.painter()
            .galley(crate::bidi::galley_pos(text_rect, &galley), galley, color);
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    theme::focus_ring(ui, &response);
    let mut config = egui::menu::MenuConfig::find(ui);
    if let Some(close_behavior) = close_behavior {
        config = config.close_behavior(close_behavior);
    }
    let child_width = submenu_content_width(ui.ctx().content_rect(), rect);
    let contents = |ui: &mut Ui| {
        ui.set_width(child_width);
        add_contents(ui)
    };
    if is_in_menu {
        egui::menu::SubMenu::new()
            .config(config)
            .show(ui, &response, contents)
    } else {
        egui::Popup::menu(&response)
            .align(egui::RectAlign::RIGHT_START)
            .align_alternatives(&[egui::RectAlign::LEFT_START])
            .gap(8.0)
            .width(child_width)
            .close_behavior(config.close_behavior)
            .style(config.style.clone())
            .info(
                egui::UiStackInfo::new(egui::UiKind::Menu)
                    .with_tag_value(egui::menu::MenuConfig::MENU_CONFIG_TAG, config),
            )
            .show(contents)
    }
}

pub fn menu_separator(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(
        rect.x_range().shrink(6.0),
        rect.center().y,
        Stroke::new(1.0, palette.outline),
    );
}

/// The frame every popup menu uses.
pub fn menu_frame(palette: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(palette.style.border_width, palette.outline))
        .corner_radius(CornerRadius::same(palette.style.menu_radius))
        .inner_margin(egui::Margin::same(palette.style.menu_padding))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: palette.style.shadow_blur.unwrap_or(20),
            spread: 0,
            color: palette.shadow,
        })
}

/// Context menu for actions on selected tracks.
///
/// Tracks stay in table order rather than selection order.
pub fn picked_menu(
    ui: &mut Ui,
    app: &mut App,
    songs: &[PlayableItem],
    positions: &[u32],
    editable_playlist: Option<&(String, Option<String>)>,
) {
    let palette = app.palette;
    let locale = app.locale;
    ui.set_width(CONTEXT_MENU_WIDTH);
    let count = songs.len();
    let uris: Vec<String> = songs.iter().map(|item| item.uri().to_string()).collect();
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(
                ngettext(
                    locale,
                    // Translators: Keep {count} exactly as written. It becomes the number of selected songs.
                    "{count} song",
                    "{count} songs",
                    count as u32,
                )
                .replace("{count}", &count.to_string()),
            )
            .font(theme::medium(12.0))
            .color(palette.secondary),
        );
    });
    ui.add_space(4.0);
    menu_separator(ui, &palette);
    add_to_playlist_menu(ui, app, songs);
    // Set one explicit saved state for the full selection.
    let all_saved = uris.iter().all(|uri| app.is_saved(uri).unwrap_or(false));
    let (icon, text) = if all_saved {
        (
            Icon::HeartFilled,
            gettext(locale, "Remove from Liked Songs"),
        )
    } else {
        (Icon::Heart, gettext(locale, "Save to Liked Songs"))
    };
    if menu_item(ui, &palette, Some(icon), &text) {
        app.actions.push(Action::SetSavedMany {
            uris: uris.clone(),
            saved: !all_saved,
        });
    }
    // Local files queue only on this computer's player (#1002); the
    // others in the selection still go.
    let queueable = songs.iter().any(|item| app.can_queue(item.uri()));

    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::ListEnd),
        &gettext(locale, "Add to queue"),
        queueable,
    ) {
        app.actions.push(Action::QueueMany {
            songs: songs
                .iter()
                .map(|item| (item.uri().to_string(), item.name().to_string()))
                .collect(),
        });
    }
    // One entry covers the whole selection on both the unsorted context and
    // a sorted or filtered view. The caller only passes a playlist when
    // every picked row shares it.
    if let Some((playlist_id, _)) = editable_playlist
        && menu_item(
            ui,
            &palette,
            Some(Icon::Minus),
            &gettext(locale, "Remove from this playlist"),
        )
    {
        app.actions.push(Action::RemoveFromPlaylist {
            playlist_id: playlist_id.clone(),
            uris: uris.clone(),
            positions: positions.to_vec(),
        });
    }
}

fn add_to_playlist_menu(ui: &mut Ui, app: &mut App, items: &[PlayableItem]) {
    let query_id = ui.make_persistent_id("add-to-playlist-query");
    let palette = app.palette;
    let opened = menu_submenu_with_field(
        ui,
        &palette,
        Some(Icon::ListPlus),
        &gettext(app.locale, "Add to playlist"),
        |ui| {
            let frame = ui.ctx().cumulative_frame_nr();
            let previous = ui
                .data(|data| data.get_temp::<(u64, String)>(query_id))
                .filter(|(last_frame, _)| frame.saturating_sub(*last_frame) <= 1);
            let fresh = previous.is_none();
            let mut query = previous.map(|(_, query)| query).unwrap_or_default();
            let field = playlist_picker(ui, app, items, &mut query);
            if fresh {
                field.request_focus();
            }
            ui.data_mut(|data| data.insert_temp(query_id, (frame, query)));
        },
    );
    if opened.is_none() {
        ui.data_mut(|data| data.remove::<(u64, String)>(query_id));
    }
}

/// Shared by single-item and selection menus. Filtering is local and keeps
/// the existing playlist edit permissions and library order.
pub(crate) fn playlist_picker(
    ui: &mut Ui,
    app: &mut App,
    items: &[PlayableItem],
    query: &mut String,
) -> egui::Response {
    let palette = app.palette;
    let locale = app.locale;
    ui.set_width(ui.available_width().min(220.0));
    let width = ui.available_width();
    let field_id = ui.make_persistent_id("playlist-filter");
    let highlight_id = ui.make_persistent_id("playlist-highlight");
    let playlists = app.editable_playlists();
    let matching = |query: &str| {
        let needle = query.trim().to_lowercase();
        playlists
            .iter()
            .filter(move |(_, name)| name.to_lowercase().contains(&needle))
            .count()
    };
    // The keyboard's choice among the matches, for the filter it was made
    // under. Typing chooses the first match; Up and Down move the choice
    // and Enter adds to it. The keys are taken before the field sees them.
    // Like the filter itself, the choice lasts while the menu is drawn.
    let frame = ui.ctx().cumulative_frame_nr();
    let (mut highlighted, chosen_for) = ui
        .data(|data| data.get_temp::<(u64, Option<usize>, String)>(highlight_id))
        .filter(|(last_frame, _, _)| frame.saturating_sub(*last_frame) <= 1)
        .map(|(_, highlighted, query)| (highlighted, query))
        .unwrap_or_default();
    let mut moved = false;
    let mut enter = false;
    if ui.memory(|memory| memory.has_focus(field_id)) {
        let count = matching(query);
        let (down, up, pressed) = ui.input_mut(|input| {
            (
                input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                highlighted.is_some_and(|index| index < count)
                    && input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )
        });
        enter = pressed;
        if count > 0 && down + up > 0 {
            moved = true;
            let last = count - 1;
            let mut index = highlighted.map(|index| index.min(last));
            for _ in 0..down {
                index = Some(index.map_or(0, |index| (index + 1).min(last)));
            }
            for _ in 0..up {
                index = Some(index.map_or(last, |index| index.saturating_sub(1)));
            }
            highlighted = index;
        }
    }
    let field = search_field(
        ui,
        &palette,
        locale,
        field_id,
        query,
        &gettext(locale, "Filter playlists"),
        width,
    );
    if *query != chosen_for {
        highlighted = (!query.trim().is_empty()).then_some(0);
    }
    ui.add_space(4.0);
    if menu_item(
        ui,
        &palette,
        Some(Icon::Plus),
        &gettext(locale, "New playlist"),
    ) {
        app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
            description: String::new(),
            cover: Default::default(),
            name: String::new(),
            public: false,
            add_uris: items.iter().map(|item| item.uri().to_string()).collect(),
        }));
    }
    menu_separator(ui, &palette);
    let needle = query.trim().to_lowercase();
    let matches: Vec<_> = playlists
        .iter()
        .filter(|(_, name)| name.to_lowercase().contains(&needle))
        .collect();
    highlighted = highlighted.filter(|index| *index < matches.len());
    ui.data_mut(|data| data.insert_temp(highlight_id, (frame, highlighted, query.clone())));
    if enter && let Some((id, name)) = highlighted.and_then(|index| matches.get(index)) {
        app.actions.push(Action::AddToPlaylist {
            playlist_id: id.clone(),
            playlist_name: name.clone(),
            items: items.to_vec(),
        });
        ui.close();
    }
    if matches.is_empty() {
        theme::subtle(
            ui,
            &palette,
            &if needle.is_empty() {
                gettext(locale, "No editable playlists")
            } else {
                gettext(locale, "No matching playlists")
            },
        );
    }
    // The popup lays out within last frame's size, so a list a filter has
    // shrunk would stay that short once the filter is cleared. Asking for
    // the full height lets it grow back; it still shrinks to fit its rows.
    let list_height = 320.0;
    crate::autoscroll::show(
        ui,
        egui::ScrollArea::vertical()
            .id_salt("filtered-playlists")
            .max_height(list_height)
            .min_scrolled_height(list_height),
        egui::Vec2b::new(false, true),
        |ui| {
            for (index, (id, name)) in matches.into_iter().enumerate() {
                ui.push_id(id, |ui| {
                    let chosen = highlighted == Some(index);
                    let (row, clicked) =
                        menu_item_response(ui, &palette, Some(Icon::ListMusic), name, true, chosen);
                    if chosen && moved {
                        row.scroll_to_me(None);
                    }
                    if clicked {
                        app.actions.push(Action::AddToPlaylist {
                            playlist_id: id.clone(),
                            playlist_name: name.clone(),
                            items: items.to_vec(),
                        });
                    }
                });
            }
        },
    );
    field
}

pub fn item_menu(
    ui: &mut Ui,
    app: &mut App,
    item: &PlayableItem,
    context: Option<&RowContext>,
    index: Option<usize>,
) {
    item_menu_at(ui, app, item, context, index, None);
}

/// [`item_menu`] for a playlist row at `position`, so removing it removes
/// that copy of a song the list holds more than once.
pub(crate) fn item_menu_at(
    ui: &mut Ui,
    app: &mut App,
    item: &PlayableItem,
    context: Option<&RowContext>,
    index: Option<usize>,
    position: Option<u32>,
) {
    if item.is_ad() || app.is_ad_uri(item.uri()) {
        ui.add_enabled(false, egui::Label::new("Ads by Spotify"));
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    ui.set_width(CONTEXT_MENU_WIDTH);
    let uri = item.uri().to_string();
    let label = item.name().to_string();
    if item.is_track() {
        add_to_playlist_menu(ui, app, std::slice::from_ref(item));
        let saved = app.is_saved(&uri).unwrap_or(false);
        let (icon, text) = if saved {
            (
                Icon::HeartFilled,
                gettext(locale, "Remove from Liked Songs"),
            )
        } else {
            (Icon::Heart, gettext(locale, "Save to Liked Songs"))
        };
        if menu_item(ui, &palette, Some(icon), &text) {
            app.actions.push(Action::ToggleSaved(uri.clone()));
        }
    } else {
        add_to_playlist_menu(ui, app, std::slice::from_ref(item));
        let saved = app.is_saved(&uri).unwrap_or(false);
        let label = if saved {
            gettext(locale, "Remove from Your Episodes")
        } else {
            gettext(locale, "Save to Your Episodes")
        };
        if menu_item(
            ui,
            &palette,
            Some(if saved {
                Icon::CircleCheck
            } else {
                Icon::CirclePlus
            }),
            &label,
        ) {
            app.actions.push(Action::ToggleSaved(uri.clone()));
        }
    }
    // A local file queues only on this computer's player (#1002).
    let queueable = app.can_queue(&uri);

    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::ListEnd),
        &gettext(locale, "Add to queue"),
        queueable,
    ) {
        app.actions.push(Action::AddToQueue {
            uri: uri.clone(),
            label: label.clone(),
        });
    }
    // Exact occurrence IDs also let context rows be removed safely.
    if let (Some(RowContext::Queue), Some(index)) = (context, index)
        && app.can_remove_from_queue(index)
        && menu_item(
            ui,
            &palette,
            Some(Icon::Minus),
            &gettext(locale, "Remove from queue"),
        )
    {
        app.actions.push(Action::RemoveFromQueue {
            rows: vec![(index, uri.clone())],
        });
    }
    start_jam_item(ui, app, &uri);
    if item.is_track() {
        if app
            .library
            .playlist_menu
            .get(&uri)
            .is_none_or(|(at, _, _)| at.elapsed().as_secs() >= 30)
        {
            app.actions.push(Action::ReadPlaylistMenu(uri.clone()));
        }
        let excluded = app
            .library
            .playlist_menu
            .get(&uri)
            .and_then(|(_, _, state)| state.get())
            .and_then(|state| state.excluded);
        let label = match excluded {
            Some(true) => gettext(locale, "Include in your taste profile"),
            Some(false) => gettext(locale, "Exclude from your taste profile"),
            None => gettext(locale, "Taste profile unavailable"),
        };
        if menu_item_enabled(
            ui,
            &palette,
            Some(Icon::Music),
            &label,
            excluded.is_some() && !app.library.busy,
        ) && let Some(excluded) = excluded
        {
            app.actions
                .push(Action::Library(crate::model::LibraryAction::SetTaste {
                    uri: uri.clone(),
                    excluded: !excluded,
                }));
            ui.close();
        }
    }
    // Removal names the row's song and position, so it stays available on
    // a sorted or filtered view. Moves are positional, so they stay on the unsorted
    // context only, where screen positions match server positions.
    let editable = match context {
        Some(RowContext::Context {
            editable_playlist: Some((playlist_id, _)),
            ..
        }) => Some((playlist_id, true)),
        Some(RowContext::View {
            editable_playlist: Some((playlist_id, _)),
            ..
        }) => Some((playlist_id, false)),
        _ => None,
    };
    if let Some((playlist_id, can_move)) = editable {
        if can_move && let Some(index) = index {
            if index > 0
                && menu_item(
                    ui,
                    &palette,
                    Some(Icon::ChevronUp),
                    &gettext(locale, "Move up"),
                )
            {
                app.actions.push(Action::MoveInPlaylist {
                    playlist_id: playlist_id.clone(),
                    from: index as u32,
                    to: index as u32 - 1,
                });
            }
            if menu_item(
                ui,
                &palette,
                Some(Icon::ChevronDown),
                &gettext(locale, "Move down"),
            ) {
                app.actions.push(Action::MoveInPlaylist {
                    playlist_id: playlist_id.clone(),
                    from: index as u32,
                    to: index as u32 + 2,
                });
            }
        }
        if menu_item(
            ui,
            &palette,
            Some(Icon::Minus),
            &gettext(locale, "Remove from this playlist"),
        ) {
            app.actions.push(Action::RemoveFromPlaylist {
                playlist_id: playlist_id.clone(),
                uris: vec![uri.clone()],
                positions: position.into_iter().collect(),
            });
        }
    }
    // Spotify's own mixes hide a song for this listener without removing
    // it from anyone's copy (#779).
    let hide_in = match context {
        Some(RowContext::Context { uri, .. }) => Some(uri),
        Some(RowContext::View { context_uri, .. }) => Some(context_uri),
        _ => None,
    }
    .filter(|playlist| item.is_track() && app.can_hide_in(playlist))
    .cloned();
    if let Some(playlist_uri) = hide_in {
        let hidden = app.hidden_in(&playlist_uri, &uri);
        let (icon, text) = if hidden {
            (Icon::Eye, gettext(locale, "Show in this playlist"))
        } else {
            (Icon::EyeOff, gettext(locale, "Hide in this playlist"))
        };
        if menu_item(ui, &palette, Some(icon), &text) {
            app.actions.push(Action::SetHiddenInPlaylist {
                playlist_uri,
                track_uri: uri.clone(),
                hidden: !hidden,
            });
        }
    }
    menu_separator(ui, &palette);
    match item {
        PlayableItem::Track(track) => {
            if menu_item(
                ui,
                &palette,
                Some(Icon::Radio),
                &gettext(locale, "Go to song radio"),
            ) {
                app.actions.push(Action::OpenSongRadio {
                    uri: uri.clone(),
                    track: Box::new(track.clone()),
                });
            }
            let artists: Vec<&ArtistRef> = track
                .artists
                .iter()
                .filter(|artist| artist.id.is_some())
                .collect();
            if artists.len() == 1 {
                if menu_item(
                    ui,
                    &palette,
                    Some(Icon::User),
                    &gettext(locale, "Go to artist"),
                ) {
                    app.actions.push(Action::Open(Page::Artist(
                        artists[0].id.clone().unwrap_or_default(),
                    )));
                }
            } else if artists.len() > 1 {
                let label = gettext(locale, "Go to artist");
                menu_submenu(ui, &palette, Some(Icon::User), &label, |ui| {
                    ui.set_width(ui.available_width().min(220.0));
                    for artist in &artists {
                        if menu_item(ui, &palette, Some(Icon::User), &artist.name) {
                            app.actions.push(Action::Open(Page::Artist(
                                artist.id.clone().unwrap_or_default(),
                            )));
                        }
                    }
                });
            }
            if let Some(album) = &track.album
                && !album.id.is_empty()
                && menu_item(
                    ui,
                    &palette,
                    Some(Icon::Disc),
                    &gettext(locale, "Go to album"),
                )
            {
                app.actions
                    .push(Action::Open(Page::Album(album.id.clone())));
            }
            if menu_item(
                ui,
                &palette,
                Some(Icon::ListMusic),
                &gettext(locale, "View credits"),
            ) {
                app.actions.push(Action::OpenCredits(uri.clone()));
            }
        }
        PlayableItem::Episode(episode) => {
            if menu_item(
                ui,
                &palette,
                Some(Icon::Info),
                &gettext(locale, "See Episode Description"),
            ) {
                app.actions.push(Action::ShowDialog(
                    crate::model::Dialog::EpisodeDescription(Box::new(episode.clone())),
                ));
            }
        }
    }
    menu_separator(ui, &palette);
    share_menu(ui, app, &uri, Some(item));
}

fn share_menu(ui: &mut Ui, app: &mut App, uri: &str, item: Option<&PlayableItem>) {
    let palette = app.palette;
    let locale = app.locale;
    if menu_item(ui, &palette, Some(Icon::Share), &gettext(locale, "Share")) {
        app.actions.push(Action::CopyLink(uri.to_owned()));
    }
    if let Some(PlayableItem::Track(track)) = item {
        let artists = track.artist_names();
        let has_title = !track.name.is_empty();
        let has_artists = !artists.is_empty();
        if has_title || has_artists {
            menu_submenu(
                ui,
                &palette,
                Some(Icon::Copy),
                &gettext(locale, "Copy details"),
                |ui| {
                    ui.set_width(ui.available_width().min(220.0));
                    if has_title && menu_item(ui, &palette, None, &gettext(locale, "Song title")) {
                        app.actions.push(Action::CopyText(track.name.clone()));
                    }
                    if has_artists && menu_item(ui, &palette, None, &gettext(locale, "Artist")) {
                        app.actions.push(Action::CopyText(artists.clone()));
                    }
                    if has_title
                        && has_artists
                        && menu_item(
                            ui,
                            &palette,
                            None,
                            &gettext(locale, "Artist and song title"),
                        )
                    {
                        app.actions
                            .push(Action::CopyText(format!("{artists} - {}", track.name)));
                    }
                },
            );
        }
    }
}

fn start_jam_item(ui: &mut Ui, app: &mut App, uri: &str) {
    if app
        .user
        .as_ref()
        .is_some_and(|user| user.product.as_deref() == Some("premium"))
        && app.jam.session.is_none()
        && matches!(
            util::uri_kind(uri),
            Some("track" | "playlist" | "album" | "artist")
        )
        && menu_item_enabled(
            ui,
            &app.palette,
            Some(Icon::Jam),
            "Start a Jam",
            !app.jam.busy,
        )
    {
        app.actions
            .push(Action::Jam(crate::model::JamAction::StartFrom(
                uri.to_owned(),
            )));
    }
}

const CONTEXT_MENU_WIDTH: f32 = 260.0;

pub fn owned_playlist_items(ui: &mut Ui, app: &mut App, playlist: &Playlist) {
    let palette = app.palette;
    let locale = app.locale;
    ui.set_width(CONTEXT_MENU_WIDTH);
    if menu_item(
        ui,
        &palette,
        Some(Icon::Pencil),
        &gettext(locale, "Edit details"),
    ) {
        app.actions.push(Action::ShowDialog(Dialog::EditPlaylist {
            cover: Default::default(),
            id: playlist.id.clone(),
            name: playlist.name.clone(),
            description: playlist
                .description
                .clone()
                .map(|d| util::strip_html(&d))
                .unwrap_or_default(),
            public: playlist.public,
        }));
    }
    if util::station_uri(&playlist.uri).is_some()
        && menu_item(
            ui,
            &palette,
            Some(Icon::Radio),
            &gettext(locale, "Go to playlist radio"),
        )
    {
        app.actions
            .push(Action::Open(Page::Radio(playlist.uri.clone())));
    }
    start_jam_item(ui, app, &playlist.uri);
    playlist_personal_items(ui, app, &playlist.uri, true, playlist.public);
    share_menu(ui, app, &playlist.uri, None);
    menu_separator(ui, &palette);
    if menu_item(ui, &palette, Some(Icon::Trash), &gettext(locale, "Delete")) {
        app.actions
            .push(Action::ShowDialog(Dialog::ConfirmDeletePlaylist {
                id: playlist.id.clone(),
                name: playlist.name.clone(),
                owned: true,
            }));
    }
}

fn playlist_personal_items(
    ui: &mut Ui,
    app: &mut App,
    uri: &str,
    owned: bool,
    public: Option<bool>,
) {
    let palette = app.palette;
    ui.set_width(CONTEXT_MENU_WIDTH);
    if app
        .library
        .playlist_menu
        .get(uri)
        .is_none_or(|(at, _, _)| at.elapsed().as_secs() >= 30)
    {
        app.actions.push(Action::ReadPlaylistMenu(uri.to_owned()));
    }
    let state = app
        .library
        .playlist_menu
        .get(uri)
        .filter(|(at, _, _)| at.elapsed().as_secs() < 30)
        .and_then(|(_, _, state)| state.get());
    let enabled = state.is_some() && !app.library.busy && !app.playlist_busy;
    let public = state.and_then(|state| state.public).or(public);
    let published = state.and_then(|state| state.published);
    let excluded = state.and_then(|state| state.excluded);
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::Music),
        match excluded {
            Some(true) => "Include in your taste profile",
            Some(false) => "Exclude from your taste profile",
            None if state.is_some() => "Taste profile unavailable",
            None => "Reading taste profile…",
        },
        excluded.is_some() && enabled,
    ) && let Some(excluded) = excluded
    {
        app.actions
            .push(Action::Library(crate::model::LibraryAction::SetTaste {
                uri: uri.to_owned(),
                excluded: !excluded,
            }));
    }
    if owned {
        if let Some(public) = public {
            if menu_item_enabled(
                ui,
                &palette,
                Some(if public { Icon::Lock } else { Icon::Globe }),
                if public {
                    "Make private"
                } else {
                    "Make public"
                },
                enabled,
            ) {
                app.actions
                    .push(Action::Library(crate::model::LibraryAction::SetAccess {
                        uri: uri.to_owned(),
                        public: !public,
                    }));
            }
        } else {
            menu_item_enabled(
                ui,
                &palette,
                Some(Icon::Globe),
                if state.is_some() {
                    "Visibility unavailable"
                } else {
                    "Reading visibility…"
                },
                false,
            );
        }
    }
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::User),
        match published {
            Some(true) => "Remove from profile",
            Some(false) => "Add to profile",
            None if state.is_some() => "Profile state unavailable",
            None => "Reading profile state…",
        },
        published.is_some() && enabled,
    ) && let Some(published) = published
    {
        app.actions
            .push(Action::Library(crate::model::LibraryAction::SetProfile {
                uri: uri.to_owned(),
                published: !published,
            }));
    }
    move_playlist_to_folder(ui, app, uri);
}

pub(crate) fn move_playlist_to_folder(ui: &mut Ui, app: &mut App, uri: &str) {
    let palette = app.palette;
    let folders: Vec<_> = app
        .rootlist
        .iter()
        .filter_map(|row| match row {
            crate::player::RootlistEntry::FolderStart { id, name } => {
                Some((id.clone(), name.clone()))
            }
            _ => None,
        })
        .collect();
    if !folders.is_empty() {
        let query_id = ui.make_persistent_id("move-to-folder-query");
        let opened =
            menu_submenu_with_field(ui, &palette, Some(Icon::Folder), "Move to folder", |ui| {
                ui.set_width(ui.available_width().min(220.0));
                let frame = ui.ctx().cumulative_frame_nr();
                let previous = ui
                    .data(|data| data.get_temp::<(u64, String)>(query_id))
                    .filter(|(last, _)| frame.saturating_sub(*last) <= 1);
                let fresh = previous.is_none();
                let mut query = previous.map(|(_, query)| query).unwrap_or_default();
                let field = search_field(
                    ui,
                    &palette,
                    app.locale,
                    ui.make_persistent_id("folder-filter"),
                    &mut query,
                    &gettext(app.locale, "Filter folders"),
                    ui.available_width(),
                );
                if fresh {
                    field.request_focus();
                }
                menu_separator(ui, &palette);
                if menu_item_enabled(
                    ui,
                    &palette,
                    Some(Icon::Library),
                    "Your Library",
                    !app.library.busy,
                ) {
                    app.actions
                        .push(Action::Library(crate::model::LibraryAction::MovePlaylist {
                            uri: uri.to_owned(),
                            folder: None,
                        }));
                }
                let needle = query.trim().to_lowercase();
                let matching: Vec<_> = folders
                    .iter()
                    .filter(|(_, name)| name.to_lowercase().contains(&needle))
                    .collect();
                if matching.is_empty() {
                    theme::text(
                        ui,
                        "No folders found",
                        theme::regular(13.0),
                        palette.secondary,
                    );
                }
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        for (id, name) in matching {
                            if menu_item_enabled(
                                ui,
                                &palette,
                                Some(Icon::Folder),
                                name,
                                !app.library.busy,
                            ) {
                                app.actions.push(Action::Library(
                                    crate::model::LibraryAction::MovePlaylist {
                                        uri: uri.to_owned(),
                                        folder: Some(id.clone()),
                                    },
                                ));
                            }
                        }
                    });
                ui.data_mut(|data| data.insert_temp(query_id, (frame, query)));
            });
        if opened.is_none() {
            ui.data_mut(|data| data.remove::<(u64, String)>(query_id));
        }
    }
}

pub fn collection_shortcuts(ui: &mut Ui, app: &mut App, uri: &str) {
    if uri.ends_with(":collection") || uri == "spotify:collection:tracks" {
        return;
    }
    let palette = app.palette;
    if util::uri_kind(uri) == Some("playlist") {
        let more = theme::icon_button(
            ui,
            Icon::Ellipsis,
            22.0,
            palette.secondary,
            palette.text,
            &gettext(app.locale, "More"),
        );
        egui::Popup::menu(&more)
            .frame(menu_frame(&palette))
            .show(|ui| {
                context_management_items(ui, app, uri, "", None);
            });
        return;
    }
    let radio_label = match util::uri_kind(uri) {
        Some("playlist") => Some("Go to playlist radio"),
        Some("album") => Some("Go to album radio"),
        Some("artist") => Some("Go to artist radio"),
        _ => None,
    };
    if radio_label.is_some()
        && app
            .user
            .as_ref()
            .is_some_and(|user| user.product.as_deref() == Some("premium"))
        && app.jam.session.is_none()
    {
        let more = theme::icon_button(
            ui,
            Icon::Ellipsis,
            22.0,
            palette.secondary,
            palette.text,
            &gettext(app.locale, "More"),
        );
        egui::Popup::menu(&more)
            .frame(menu_frame(&palette))
            .show(|ui| {
                ui.set_width(220.0);
                if let Some(label) = radio_label
                    && util::station_uri(uri).is_some()
                    && menu_item(ui, &palette, Some(Icon::Radio), &gettext(app.locale, label))
                {
                    app.actions.push(Action::Open(Page::Radio(uri.to_owned())));
                }
                start_jam_item(ui, app, uri);
                share_menu(ui, app, uri, None);
            });
        return;
    }
    if let Some(label) = radio_label.filter(|_| util::station_uri(uri).is_some())
        && theme::icon_button(
            ui,
            Icon::Radio,
            22.0,
            palette.secondary,
            palette.text,
            &gettext(app.locale, label),
        )
        .clicked()
    {
        app.actions.push(Action::Open(Page::Radio(uri.to_string())));
    }
    share_shortcut(ui, app, uri);
}

pub fn share_shortcut(ui: &mut Ui, app: &mut App, uri: &str) {
    let palette = app.palette;
    if theme::icon_button(
        ui,
        Icon::Share,
        22.0,
        palette.secondary,
        palette.text,
        &gettext(app.locale, "Copy link"),
    )
    .clicked()
    {
        app.actions.push(Action::CopyLink(uri.to_string()));
    }
}

pub fn playlist_options(ui: &mut Ui, app: &mut App, playlist: &Playlist) {
    let palette = app.palette;
    let more = theme::icon_button(
        ui,
        Icon::Ellipsis,
        22.0,
        palette.secondary,
        palette.text,
        &gettext(app.locale, "More"),
    );
    egui::Popup::menu(&more)
        .frame(menu_frame(&palette))
        .show(|ui| owned_playlist_items(ui, app, playlist));
}

/// Menu for a context (playlist, album, artist, show).
pub fn context_menu_items(
    ui: &mut Ui,
    app: &mut App,
    uri: &str,
    name: &str,
    owned_playlist: Option<&Playlist>,
) {
    let palette = app.palette;
    let locale = app.locale;
    let kind = util::uri_kind(uri).unwrap_or("");
    ui.set_width(CONTEXT_MENU_WIDTH);
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::Play),
        &gettext(locale, "Play"),
        app.can_play_from(None),
    ) {
        app.actions.push(Action::PlayContext {
            uri: uri.to_string(),
            offset_uri: None,
            offset_index: None,
        });
    }
    if kind != "artist"
        && menu_item_enabled(
            ui,
            &palette,
            Some(Icon::Shuffle),
            &gettext(locale, "Shuffle play"),
            app.can_play_from(None),
        )
    {
        app.actions.push(Action::ShufflePlay(uri.to_string()));
    }
    context_management_items(ui, app, uri, name, owned_playlist);
}

fn context_management_items(
    ui: &mut Ui,
    app: &mut App,
    uri: &str,
    name: &str,
    owned_playlist: Option<&Playlist>,
) {
    let palette = app.palette;
    let locale = app.locale;
    let kind = util::uri_kind(uri).unwrap_or("");
    ui.set_width(CONTEXT_MENU_WIDTH);
    if kind == "album"
        && menu_item(
            ui,
            &palette,
            Some(Icon::ListEnd),
            &gettext(locale, "Add to queue"),
        )
    {
        app.actions.push(Action::AddToQueue {
            uri: uri.to_string(),
            label: name.to_string(),
        });
    }
    let saved = app.is_saved(uri).unwrap_or(false);
    let (icon, text) = match (kind, saved) {
        ("artist", true) => (Icon::CircleX, pgettext(locale, "artist", "Unfollow")),
        ("artist", false) => (Icon::CirclePlus, pgettext(locale, "artist", "Follow")),
        (_, true) => (Icon::CircleX, gettext(locale, "Remove from Your Library")),
        (_, false) => (Icon::CirclePlus, gettext(locale, "Add to Your Library")),
    };
    if owned_playlist.is_none() && menu_item(ui, &palette, Some(icon), &text) {
        app.actions.push(Action::ToggleSaved(uri.to_string()));
    }
    if let Some(playlist) = owned_playlist {
        owned_playlist_items(ui, app, playlist);
        return;
    }
    menu_separator(ui, &palette);
    let radio = match kind {
        "playlist" => Some(gettext(locale, "Go to playlist radio")),
        "album" => Some(gettext(locale, "Go to album radio")),
        "artist" => Some(gettext(locale, "Go to artist radio")),
        _ => None,
    };
    if let Some(label) = radio
        && util::station_uri(uri).is_some()
        && menu_item(ui, &palette, Some(Icon::Radio), &label)
    {
        app.actions.push(Action::Open(Page::Radio(uri.to_string())));
    }
    start_jam_item(ui, app, uri);
    if kind == "playlist" {
        playlist_personal_items(ui, app, uri, false, None);
    }
    menu_separator(ui, &palette);
    share_menu(ui, app, uri, None);
}

/// Whether a row can start playback through Spotify. Unknown availability
/// remains playable, while local files and missing entries cannot be requested.
pub(crate) fn row_playable(item: &PlayableItem) -> bool {
    !item.uri().is_empty()
        && !item.uri().starts_with("spotify:local:")
        && !matches!(item, PlayableItem::Track(track)
            if track.is_local || track.is_playable == Some(false))
}

/// Describes one row of a track table.
pub struct TrackRow<'a> {
    pub index: usize,
    pub number: Option<usize>,
    pub item: &'a PlayableItem,
    pub context: &'a RowContext,
    pub show_cover: bool,
    pub show_album: bool,
    pub added_at: Option<&'a str>,
    pub show_added: bool,
    /// Who put the song here, on playlists made together.
    pub added_by: Option<&'a str>,
    pub show_added_by: bool,
    /// Spotify's play count for the song, on album pages and an artist's
    /// popular songs once the counts arrived.
    pub show_plays: bool,
    pub compact: bool,
    /// One line for the name and the artists in a shorter row without the
    /// cover: the compact track list. `compact` stays the queue's narrow row.
    pub thin: bool,
    /// Vertical offset while rows part around the slot a dragged row
    /// would land in; 0.0 everywhere else.
    pub shift: f32,
    /// Whether this row is one of the picked-out ones.
    pub picked: bool,
    /// Every picked-out song in this table, in the order they sit in it, so
    /// the menu can update a destination playlist before Spotify answers.
    /// Empty where a list does not offer picking.
    pub picked_songs: &'a [PlayableItem],
    /// The playlist position of each of `picked_songs`, when the list is a
    /// playlist that knows them; empty otherwise.
    pub picked_positions: &'a [u32],
    /// This row's position in its playlist, whatever the view's order.
    pub position: Option<u32>,
}

/// Draw each credited artist separately so its Spotify id remains clickable.
pub(crate) fn artist_links(
    ui: &mut Ui,
    app: &mut App,
    artists: &[ArtistRef],
    font: egui::FontId,
    color: Color32,
) -> bool {
    let spacing = ui.spacing().item_spacing;
    let mut clicked = false;
    ui.spacing_mut().item_spacing.x = 0.0;
    for (index, artist) in artists.iter().enumerate() {
        if index > 0 {
            theme::text(ui, ", ", font.clone(), color);
        }
        // egui advances the cursor with the spacing of the widget just
        // drawn. The final artist needs the surrounding gap before the
        // next metadata separator, while commas between artists stay snug.
        if index + 1 == artists.len() {
            ui.spacing_mut().item_spacing = spacing;
        }
        if let Some(id) = &artist.id {
            if theme::link(ui, &artist.name, font.clone(), color).clicked() {
                app.actions.push(Action::Open(Page::Artist(id.clone())));
                clicked = true;
            }
        } else {
            theme::text(ui, &artist.name, font.clone(), color);
        }
    }
    ui.spacing_mut().item_spacing = spacing;
    clicked
}

/// Column widths of the track table, computed from the available width.
struct Columns {
    number: f32,
    cover: f32,
    album: f32,
    added_by: f32,
    added: f32,
    plays: f32,
    heart: f32,
    duration: f32,
    more: f32,
}

/// The play count column's width, in rows and in the header alike.
const PLAYS_WIDTH: f32 = 120.0;

/// Whether a list `width` wide has room for play counts.
fn plays_fit(width: f32) -> bool {
    width > 560.0
}

fn metadata_widths(
    width: f32,
    album: bool,
    added: bool,
    added_by: bool,
    plays: bool,
) -> (f32, f32, f32, f32) {
    let added = if added && width > 760.0 { 120.0 } else { 0.0 };
    let added_by = if added_by && width > 760.0 {
        130.0
    } else {
        0.0
    };
    let plays = if plays && plays_fit(width) {
        PLAYS_WIDTH
    } else {
        0.0
    };
    let flexible = (width - 44.0 - 52.0 - 136.0 - added - added_by - plays).max(0.0);
    let album = if album && width > 560.0 {
        flexible * 0.48
    } else {
        0.0
    };
    (album, added, added_by, plays)
}

fn columns(width: f32, row: &TrackRow<'_>) -> Columns {
    let (album, added, added_by, plays) = metadata_widths(
        width,
        row.show_album,
        row.show_added,
        row.show_added_by,
        row.show_plays && !row.compact,
    );
    Columns {
        number: if row.compact { 0.0 } else { 44.0 },
        cover: if row.show_cover {
            if row.compact { 44.0 } else { 52.0 }
        } else {
            0.0
        },
        album,
        added_by,
        added,
        plays,
        heart: if row.compact { 0.0 } else { 36.0 },
        duration: if row.compact {
            44.0 + if row.item.queue_added_by().is_some() {
                32.0
            } else {
                0.0
            }
        } else {
            56.0
        },
        more: if row.compact { 0.0 } else { 36.0 },
    }
}

/// Draws one song in a list.
///
/// Returns the selection behavior for a row-body click. The caller supplies
/// the display index because sorting and filtering change row positions.
pub fn track_row(ui: &mut Ui, app: &mut App, row: TrackRow<'_>) -> Option<RowPick> {
    track_row_response(ui, app, row).1
}

/// Also exposes the row body so a collection can navigate between whole songs.
pub(crate) fn track_row_response(
    ui: &mut Ui,
    app: &mut App,
    row: TrackRow<'_>,
) -> (egui::Response, Option<RowPick>) {
    // Virtual lists reuse the visible slots as they scroll. Keep focus and
    // accessibility actions attached to the song and its occurrence instead.
    // Now playing and Next up can both contain the same song at index zero.
    // Their actions have different meanings, so they must not share an ID.
    let id = ui.unique_id().with((
        "track-row",
        std::mem::discriminant(row.context),
        row.item.uri(),
        // Playback can omit unavailable rows; the displayed occurrence keeps
        // a distinct identity even when playback positions are compacted.
        row.number
            .map(|number| number.saturating_sub(1))
            .unwrap_or(row.index),
    ));
    ui.scope_builder(UiBuilder::new().id(id), |ui| {
        track_row_contents(ui, app, row)
    })
    .inner
}

fn track_row_contents(
    ui: &mut Ui,
    app: &mut App,
    row: TrackRow<'_>,
) -> (egui::Response, Option<RowPick>) {
    let palette = app.palette;
    let row_height = if row.thin {
        theme::THIN_ROW_HEIGHT
    } else if row.compact {
        theme::COMPACT_ROW_HEIGHT
    } else {
        theme::ROW_HEIGHT
    };
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, row_height), Sense::click_and_drag());
    let rect = rect.translate(vec2(0.0, row.shift));
    let unavailable = !app.row_playable(row.item);
    let playback_allowed = app.can_play_from(Some(row.context));
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            ui.is_enabled() && !unavailable,
            row.picked,
            gettext(
                app.locale,
                // Translators: {title} is a song or episode name, {subtitle} its artists or podcast.
                if playback_allowed {
                    "Play {title}, {subtitle}"
                } else {
                    "{title}, {subtitle}"
                },
            )
            .replace("{title}", row.item.name())
            .replace("{subtitle}", &row.item.subtitle()),
        )
    });
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if !ui.is_rect_visible(rect) && !response.has_focus() && !response.clicked() {
        return (response, None);
    }
    // Start a sidebar drag only after egui's drag threshold.
    if ui.is_enabled()
        && (row.item.is_track() || matches!(row.context, RowContext::Queue))
        && response.drag_started_by(egui::PointerButton::Primary)
    {
        let items = dragged_items(row.item, row.picked, row.picked_songs);
        let source_playlist = match row.context {
            RowContext::Context {
                editable_playlist: Some((id, _)),
                ..
            } => Some(id.clone()),
            _ => None,
        };
        // Keep queue origin even when editing is disabled, so a rejected move
        // cannot be mistaken for adding another copy.
        let from = (items.len() == 1)
            .then(|| match row.context {
                RowContext::Context {
                    editable_playlist: Some((id, _)),
                    ..
                } => Some((id.clone(), row.index as u32)),
                RowContext::Queue => Some(("queue".to_string(), row.index as u32)),
                _ => None,
            })
            .flatten();
        let preview = items.first().unwrap_or(row.item);
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            DragTrack {
                title: preview.name().to_string(),
                image: app.item_image(preview, 64),
                items,
                from,
                source_playlist,
            },
        );
    }
    // A queue row is a position, not the song itself: the same song can
    // sit in the queue while it plays (a repeat wrapping around, a song
    // queued twice), and only the Now playing row is the playing one.
    // A song started from one of its copies in this list marks that copy
    // alone: the others are other places in the list.
    let played_copy = app.row_is_played_copy(row.context, row.index, row.item.uri());
    let is_current = !matches!(row.context, RowContext::Queue)
        && played_copy
        && app
            .current_track_uri()
            .is_some_and(|uri| uri == row.item.uri());
    let pending = played_copy && app.play_pending(row.item.uri());
    let playing = is_current && app.believed_playing();
    let hovered = ui.is_enabled() && (ui.rect_contains_pointer(rect) || response.has_focus());
    if row.picked {
        // Keep the existing translucent selection, using a neutral palette
        // color so selecting a song does not mark it as playing.
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            palette
                .secondary
                .gamma_multiply(if hovered { 0.30 } else { 0.20 }),
        );
    } else if hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            palette
                .surface_hover
                .gamma_multiply(if palette.dark { 0.7 } else { 1.0 }),
        );
    }
    // The row highlight also shows keyboard focus. Do not add an outline
    // when a mouse click gives the row focus for arrow-key navigation.
    let cols = columns(width, &row);
    let painter = ui.painter().clone();
    let mut x = rect.left() + 8.0;

    // Number / play.
    if cols.number > 0.0 {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.number, row_height));
        if pending {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(cell)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            theme::spinner(&mut child, 16.0, palette.accent);
        } else if hovered && !unavailable && playback_allowed {
            let icon = if playing {
                Icon::PauseFilled
            } else {
                Icon::PlayFilled
            };
            theme::paint_icon(ui, icon, cell, 14.0, palette.text);
        } else if playing {
            theme::paint_icon(ui, Icon::AudioLines, cell, 16.0, palette.accent);
        } else {
            let color = if is_current {
                palette.accent
            } else {
                palette.secondary
            };
            let label = row.number.unwrap_or(row.index + 1).to_string();
            painter.text(
                cell.center(),
                egui::Align2::CENTER_CENTER,
                label,
                theme::regular(14.0),
                color,
            );
        }
        x += cols.number;
    }
    // Cover.
    if cols.cover > 0.0 {
        let size = if row.compact { 36.0 } else { 40.0 };
        let cover_rect = Rect::from_center_size(
            pos2(x + size / 2.0 + 2.0, rect.center().y),
            Vec2::splat(size),
        );
        paint_cover(
            ui,
            &palette,
            app.item_image(row.item, app.art_px(size)).as_deref(),
            cover_rect,
            4.0,
            if row.item.is_track() {
                Icon::Music
            } else {
                Icon::Mic
            },
            Some(app.backend.art()),
        );
        // Without a number column the cover carries the play control:
        // hover shows it, a click uses it, and what plays shows there.
        if cols.number == 0.0 {
            let scrim = |alpha: u8| {
                painter.rect_filled(
                    cover_rect,
                    CornerRadius::same(4),
                    Color32::from_black_alpha(alpha),
                );
            };
            if pending {
                scrim(140);
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .max_rect(cover_rect)
                        .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                );
                theme::spinner(&mut child, 16.0, palette.on_image());
            } else if hovered && !unavailable && playback_allowed {
                scrim(140);
                let icon = if playing {
                    Icon::PauseFilled
                } else {
                    Icon::PlayFilled
                };
                theme::paint_icon(ui, icon, cover_rect, 16.0, palette.on_image());
            } else if playing {
                scrim(110);
                theme::paint_icon(ui, Icon::AudioLines, cover_rect, 16.0, palette.accent);
            }
        }
        x += cols.cover;
    }
    let right_fixed = cols.heart + cols.duration + cols.more + 8.0;
    let text_right =
        rect.right() - right_fixed - cols.plays - cols.added - cols.added_by - cols.album;
    let title_rect = Rect::from_min_max(
        pos2(x, rect.top()),
        pos2((text_right - 12.0).max(x), rect.bottom()),
    );

    // Title and artists.
    let title_color = if unavailable {
        palette.dim
    } else if is_current {
        palette.accent
    } else {
        palette.text
    };
    let subtitle_color = if hovered {
        palette.text
    } else {
        palette.secondary
    };
    if row.thin {
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(title_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.set_clip_rect(title_rect.intersect(ui.clip_rect()));
        child.spacing_mut().item_spacing = vec2(6.0, 0.0);
        theme::text(
            &mut child,
            row.item.name(),
            theme::medium(14.0),
            title_color,
        );
        match row.item {
            PlayableItem::Track(track) => {
                if track.explicit {
                    explicit_badge(&mut child, &palette);
                }
                theme::text(
                    &mut child,
                    "•",
                    theme::regular(12.0),
                    palette.secondary.gamma_multiply(0.6),
                );
                artist_links(
                    &mut child,
                    app,
                    &track.artists,
                    theme::regular(13.0),
                    subtitle_color,
                );
            }
            PlayableItem::Episode(episode) => {
                let subtitle = episode
                    .show
                    .as_ref()
                    .map(|show| show.name.clone())
                    .unwrap_or_default();
                if !subtitle.is_empty() {
                    theme::text(
                        &mut child,
                        "•",
                        theme::regular(12.0),
                        palette.secondary.gamma_multiply(0.6),
                    );
                    let show_id = episode.show.as_ref().map(|show| show.id.clone());
                    let response =
                        theme::link(&mut child, subtitle, theme::regular(13.0), subtitle_color);
                    if response.clicked()
                        && let Some(id) = show_id
                    {
                        app.actions.push(Action::Open(Page::Show(id)));
                    }
                }
            }
        }
    } else {
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(title_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        child.set_clip_rect(title_rect.intersect(ui.clip_rect()));
        child.spacing_mut().item_spacing = vec2(6.0, 1.0);
        child.spacing_mut().interact_size.y = 16.0;
        let vertical_pad = ((row_height - 37.0) / 2.0).max(4.0);
        child.add_space(vertical_pad);
        child.horizontal(|ui| {
            ui.set_max_width(title_rect.width());
            theme::text(ui, row.item.name(), theme::medium(14.5), title_color);
        });
        child.horizontal(|ui| {
            ui.set_max_width(title_rect.width());
            match row.item {
                PlayableItem::Track(track) => {
                    if track.explicit {
                        explicit_badge(ui, &palette);
                    }
                    artist_links(
                        ui,
                        app,
                        &track.artists,
                        theme::regular(12.5),
                        subtitle_color,
                    );
                }
                PlayableItem::Episode(episode) => {
                    let subtitle = episode
                        .show
                        .as_ref()
                        .map(|show| show.name.clone())
                        .unwrap_or_default();
                    let show_id = episode.show.as_ref().map(|show| show.id.clone());
                    let response = theme::link(ui, subtitle, theme::regular(12.5), subtitle_color);
                    if response.clicked()
                        && let Some(id) = show_id
                    {
                        app.actions.push(Action::Open(Page::Show(id)));
                    }
                }
            }
        });
    }
    x = text_right;

    // Album.
    if cols.album > 0.0 {
        if let PlayableItem::Track(track) = row.item
            && let Some(album) = &track.album
        {
            let album_rect = Rect::from_min_max(
                pos2(x, rect.top()),
                pos2(x + cols.album - 12.0, rect.bottom()),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(album_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            child.set_clip_rect(album_rect.intersect(ui.clip_rect()));
            let response = theme::link(
                &mut child,
                album.name.clone(),
                theme::regular(13.0),
                subtitle_color,
            );
            if response.clicked() && !album.id.is_empty() {
                app.actions
                    .push(Action::Open(Page::Album(album.id.clone())));
            }
        }
        x += cols.album;
    }
    // Added by.
    if cols.added_by > 0.0 {
        if let Some(adder) = row.added_by {
            let cell = Rect::from_min_max(
                pos2(x, rect.top()),
                pos2(x + cols.added_by - 12.0, rect.bottom()),
            );
            let clipped = painter.with_clip_rect(cell.intersect(ui.clip_rect()));
            crate::bidi::paint_line(
                &clipped,
                cell.left(),
                cell.right(),
                cell.center().y,
                adder,
                theme::regular(13.0),
                palette.secondary,
            );
        }
        x += cols.added_by;
    }
    // Date added.
    if cols.added > 0.0 {
        // Spotify stamps the epoch on dates it never recorded; an empty
        // cell is truer than January 1970.
        if let Some(added) = row
            .added_at
            .filter(|added| !added.starts_with("1970-01-01"))
        {
            let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.added, row_height));
            let now = jiff::Timestamp::now();
            let label = util::format_relative_date(app.locale, added, now);
            crate::bidi::paint_line(
                &painter,
                cell.left(),
                cell.right() - 12.0,
                cell.center().y,
                &label,
                theme::regular(13.0),
                palette.secondary,
            );
            // Relative labels cross a boundary while the table is idle, so
            // keep the visible value in step with the clock.
            if util::is_relative_date(added, now) {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(1));
            }
        }
        x += cols.added;
    }
    // Plays.
    if cols.plays > 0.0 {
        if let Some(plays) = app.play_counts.get(row.item.uri()) {
            let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.plays, row_height));
            painter.text(
                pos2(cell.left(), cell.center().y),
                egui::Align2::LEFT_CENTER,
                util::format_count(*plays),
                theme::regular(13.0),
                palette.secondary,
            );
        }
        x += cols.plays;
    }

    // Heart.
    if cols.heart > 0.0 {
        let saved = app.is_saved(row.item.uri());
        let heart_rect = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.heart, row_height));
        if row.item.is_track() {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(heart_rect)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            if !hovered
                && saved != Some(true)
                && !child.memory(|memory| memory.has_focus(child.next_auto_id()))
            {
                child.set_opacity(0.0);
            }
            // A liked heart stays green under the pointer.
            let (icon, color, hover) = if saved == Some(true) {
                (Icon::HeartFilled, palette.accent, palette.accent_hover)
            } else {
                (Icon::Heart, palette.secondary, palette.text)
            };
            let tooltip = if saved == Some(true) {
                gettext(app.locale, "Remove from Liked Songs")
            } else {
                gettext(app.locale, "Save to Liked Songs")
            };
            if theme::icon_button(&mut child, icon, 16.0, color, hover, &tooltip).clicked() {
                app.actions
                    .push(Action::ToggleSaved(row.item.uri().to_string()));
            }
        }
        x += cols.heart;
    }

    // Duration.
    let duration_rect = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.duration, row_height));
    if row.compact
        && app.jam.session.is_some()
        && let Some(author) = row.item.queue_added_by()
        && let Some(member) = app
            .jam
            .members()
            .into_iter()
            .find(|member| member.matches_account(author))
    {
        let avatar = Rect::from_center_size(
            pos2(duration_rect.left() + 14.0, duration_rect.center().y),
            Vec2::splat(24.0),
        );
        paint_cover(
            ui,
            &palette,
            member.image(),
            avatar,
            12.0,
            Icon::User,
            Some(app.backend.art()),
        );
        ui.interact(
            avatar,
            response.id.with("queue-contributor"),
            Sense::hover(),
        )
        .on_hover_text(gettext(app.locale, "Added by {name}").replace("{name}", member.name()));
    }
    painter.text(
        pos2(duration_rect.right() - 6.0, duration_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        util::format_duration_ms(row.item.duration_ms()),
        theme::regular(13.0),
        palette.secondary,
    );
    x += cols.duration;

    // More.
    // The row's menu stays alive while it is open: when the button existed
    // only on a hovered row, the pointer's trip to the menu could leave
    // the row and close it before anything was clicked.
    let menu_id = ui.id().with(("row-menu", row.index));
    if cols.more > 0.0 {
        let more_rect = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.more, row_height));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(more_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if !hovered
            && !egui::Popup::is_id_open(ui.ctx(), menu_id)
            && !child.memory(|memory| memory.has_focus(child.next_auto_id()))
        {
            child.set_opacity(0.0);
        }
        let more = theme::icon_button(
            &mut child,
            Icon::Ellipsis,
            18.0,
            palette.secondary,
            palette.text,
            &gettext(app.locale, "More"),
        );
        egui::Popup::menu(&more)
            .id(menu_id)
            .frame(menu_frame(&palette))
            .show(|ui| {
                item_menu_at(
                    ui,
                    app,
                    row.item,
                    Some(row.context),
                    Some(row.index),
                    row.position,
                )
            });
    }

    // Row interactions.
    let mut pick = None;
    let accessible_click = response.clicked() && response.interact_pointer_pos().is_none();
    if ui.is_enabled()
        && (response.double_clicked() || accessible_click)
        && !unavailable
        && playback_allowed
    {
        app.actions.push(Action::PlayFromRow {
            context: row.context.clone(),
            uri: row.item.uri().to_string(),
            index: row.index as u32,
        });
    } else if ui.is_enabled() && response.clicked() {
        // The cell that holds the play control: the number column when
        // there is one, the cover when there is not.
        let control = if cols.number > 0.0 {
            Some(vec2(cols.number, row_height))
        } else if cols.cover > 0.0 {
            Some(vec2(cols.cover, row_height))
        } else {
            None
        };
        let on_control = control.is_some_and(|size| {
            let control_rect = Rect::from_min_size(pos2(rect.left() + 8.0, rect.top()), size);
            response
                .interact_pointer_pos()
                .is_some_and(|pos| control_rect.contains(pos))
        });
        if on_control && !unavailable && playback_allowed {
            if is_current {
                app.actions.push(Action::TogglePlay);
            } else {
                app.actions.push(Action::PlayFromRow {
                    context: row.context.clone(),
                    uri: row.item.uri().to_string(),
                    index: row.index as u32,
                });
            }
        } else if !on_control {
            // The body of the row, which plays nothing on a single click.
            response.request_focus();
            let modifiers = ui.input(|input| input.modifiers);
            pick = Some(if modifiers.shift {
                RowPick::Range
            } else if modifiers.command {
                RowPick::Toggle
            } else {
                RowPick::Only
            });
        }
    }
    egui::Popup::context_menu(&response)
        .frame(menu_frame(&palette))
        .show(|ui| {
            // Right-clicking one of several picked rows acts on all of
            // them; on anything else it is the ordinary single-song menu,
            // including a picked row that is the only one picked.
            if row.picked && row.picked_songs.len() > 1 {
                // Every picked row shares this table's context, so one
                // editable playlist covers the whole selection, including
                // a sorted or filtered view where removal stays URI-based.
                let editable = match row.context {
                    RowContext::Context {
                        editable_playlist: Some(playlist),
                        ..
                    }
                    | RowContext::View {
                        editable_playlist: Some(playlist),
                        ..
                    } => Some(playlist),
                    _ => None,
                };
                picked_menu(ui, app, row.picked_songs, row.picked_positions, editable);
            } else {
                item_menu_at(
                    ui,
                    app,
                    row.item,
                    Some(row.context),
                    Some(row.index),
                    row.position,
                );
            }
        });
    crate::autoscroll::row(ui, &response);
    (response, pick)
}

/// Scroll the enclosing list while a held drag approaches its visible edges.
/// Call only from a list that accepts the current payload.
pub(crate) fn scroll_during_drag(ui: &Ui) {
    scroll_during_drag_in(ui, ui.clip_rect());
}

pub(crate) fn scroll_during_drag_in(ui: &Ui, viewport: Rect) {
    let Some(pos) = ui.ctx().pointer_hover_pos() else {
        return;
    };
    if !ui.is_enabled()
        || !ui.ctx().rect_contains_pointer(ui.layer_id(), viewport)
        || !ui.input(|input| input.focused && input.pointer.primary_down())
    {
        return;
    }
    let edge = 48.0_f32.min(viewport.height() / 2.0);
    if edge <= 0.0 {
        return;
    }
    let strength = if pos.y < viewport.top() + edge {
        (viewport.top() + edge - pos.y) / edge
    } else if pos.y > viewport.bottom() - edge {
        -(pos.y - viewport.bottom() + edge) / edge
    } else {
        return;
    };
    // Logical pixels per second, independent of display scale and frame rate.
    // No animation tail: moving away from the edge or dropping stops at once.
    let delta = strength * 900.0 * ui.input(|input| input.stable_dt.min(0.05));
    ui.scroll_with_delta_animation(vec2(0.0, delta), egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
}

fn dragged_items(
    item: &PlayableItem,
    picked: bool,
    picked_songs: &[PlayableItem],
) -> Vec<PlayableItem> {
    if picked && !picked_songs.is_empty() {
        picked_songs.to_vec()
    } else {
        vec![item.clone()]
    }
}

fn drag_label(locale: Locale, track: &DragTrack) -> String {
    match track.items.as_slice() {
        [] => track.title.clone(),
        [item] => item.name().to_string(),
        [first, rest @ ..] => ngettext(
            locale,
            // Translators: The label beside the pointer while songs are dragged. {name} is the first song's name and {count} how many more songs are dragged with it.
            "{name} + {count} more",
            "{name} + {count} more",
            rest.len() as u32,
        )
        .replace("{name}", first.name())
        .replace("{count}", &rest.len().to_string()),
    }
}

/// The chip that rides the pointer while a song is being dragged.
pub fn drag_ghost(ctx: &egui::Context, palette: &Palette, locale: Locale) {
    // A song and a sidebar row ride the pointer the same way.
    let chip = egui::DragAndDrop::payload::<DragTrack>(ctx)
        .map(|track| (drag_label(locale, &track), track.image.clone()))
        .or_else(|| {
            egui::DragAndDrop::payload::<DragEntry>(ctx)
                .map(|entry| (entry.title.clone(), entry.image.clone()))
        });
    let Some((title, image)) = chip else {
        return;
    };
    // The payload lives through the release frame; the chip should not.
    if !ctx.input(|input| input.pointer.any_down()) {
        return;
    }
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    egui::Area::new(egui::Id::new("drag-ghost"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos + vec2(16.0, 6.0))
        .show(ctx, |ui| {
            ui.set_opacity(0.9);
            egui::Frame::new()
                .fill(palette.overlay)
                .stroke(Stroke::new(1.0, palette.outline))
                .corner_radius(CornerRadius::same(theme::RADIUS))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: palette.shadow,
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_max_width(280.0);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        cover(ui, palette, image.as_deref(), 24.0, 4.0, Icon::Music);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&title)
                                    .font(theme::medium(13.0))
                                    .color(palette.text),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    });
                });
        });
}

pub fn explicit_badge(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2), palette.secondary);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "E",
        theme::bold(9.5),
        palette.window,
    );
}

/// The header row above a track table.
/// The column headings above a track table. Answers with the heading that
/// was clicked, so the table can sort by it.
// The column switches and the language are independent inputs of one
// drawing call; a struct would exist only to carry them here.
#[expect(clippy::fn_params_excessive_bools, clippy::too_many_arguments)]
pub fn table_header(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    show_album: bool,
    show_added: bool,
    show_added_by: bool,
    show_plays: bool,
    show_cover: bool,
    sort: Option<crate::model::TableSort>,
) -> Option<crate::model::SortColumn> {
    let pinned_top = ui
        .ctx()
        .data_mut(|data| data.get_temp::<f32>(egui::Id::new("collection-sticky-top")));
    let mut sticky_ui;
    let ui = if let Some(top) = pinned_top.filter(|top| ui.cursor().top() < *top) {
        let rect = Rect::from_min_size(
            pos2(ui.max_rect().left(), top),
            vec2(ui.available_width(), 34.0),
        );
        ui.allocate_space(vec2(rect.width(), 34.0));
        let header_clip = ui.clip_rect();
        let mut content_clip = header_clip;
        content_clip.min.y = content_clip.min.y.max(rect.bottom());
        ui.set_clip_rect(content_clip);
        sticky_ui = ui.new_child(
            UiBuilder::new()
                .id_salt("sticky-table-header")
                .layer_id(egui::LayerId::new(
                    egui::Order::Middle,
                    egui::Id::new("collection-sticky"),
                ))
                .max_rect(rect),
        );
        sticky_ui.set_clip_rect(header_clip);
        sticky_ui
            .painter()
            .rect_filled(rect, 0.0, palette.sticky_background());
        sticky_ui.interact(
            rect,
            egui::Id::new("sticky-table-background"),
            Sense::click(),
        );
        &mut sticky_ui
    } else {
        ui
    };
    use crate::model::SortColumn;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    let font = theme::regular(12.0);
    let color = palette.secondary;
    let mut clicked = None;
    let mut heading = |ui: &mut Ui, x: f32, text: &str, column: SortColumn| {
        let active = sort.filter(|sort| sort.column == column);
        let galley =
            ui.painter()
                .layout_no_wrap(text.to_string(), font.clone(), egui::Color32::PLACEHOLDER);
        let size = galley.size();
        let arrow_room = if active.is_some() { 13.0 } else { 0.0 };
        let top_left = pos2(x, rect.center().y - size.y / 2.0);
        let head =
            Rect::from_min_size(top_left, size + vec2(arrow_room, 0.0)).expand2(vec2(4.0, 8.0));
        let response = ui.interact(head, ui.id().with(("table-header", text)), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                gettext(
                    locale,
                    // Translators: {column} is a column heading of a song list, such as Title.
                    "Sort by {column}",
                )
                .replace("{column}", text),
            )
        });
        theme::focus_ring(ui, &response);
        let color = if active.is_some() {
            palette.accent
        } else if response.hovered() {
            palette.text
        } else {
            color
        };
        ui.painter().galley(top_left, galley, color);
        if let Some(sort) = active {
            // Drawn, not typed: an arrow glyph relies on the loaded fonts
            // and rendered as a hollow box on some machines.
            let center = pos2(top_left.x + size.x + 8.0, rect.center().y);
            let (wing, tip) = if sort.ascending {
                (2.8, -3.2)
            } else {
                (-2.8, 3.2)
            };
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    center + vec2(-4.0, wing),
                    center + vec2(4.0, wing),
                    center + vec2(0.0, tip),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
        if response.clicked() {
            clicked = Some(column);
        }
    };
    let mut number_clicked = false;
    let mut x = rect.left() + 8.0;
    {
        let number = Rect::from_center_size(pos2(x + 22.0, rect.center().y), vec2(30.0, 22.0));
        // With no sort chosen the list already plays its own order, and
        // the # says so: lit, arrow pointing down the list.
        let natural = sort.is_none();
        let active = sort.filter(|sort| sort.column == SortColumn::Index);
        let response = ui.interact(number, ui.id().with("table-header-number"), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                gettext(locale, "Sort by playlist order"),
            )
        });
        theme::focus_ring(ui, &response);
        let number_color = if natural || active.is_some() {
            palette.accent
        } else if response.hovered() {
            palette.text
        } else {
            color
        };
        ui.painter().text(
            number.center(),
            egui::Align2::CENTER_CENTER,
            "#",
            font.clone(),
            number_color,
        );
        if let Some(ascending) = active
            .map(|sort| sort.ascending)
            .or(natural.then_some(true))
        {
            let center = pos2(number.center().x + 12.0, rect.center().y);
            let (wing, tip) = if ascending { (2.8, -3.2) } else { (-2.8, 3.2) };
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    center + vec2(-4.0, wing),
                    center + vec2(4.0, wing),
                    center + vec2(0.0, tip),
                ],
                number_color,
                egui::Stroke::NONE,
            ));
        }
        if response
            .on_hover_text(gettext(locale, "Original order, reversed"))
            .clicked()
        {
            number_clicked = true;
        }
    }
    x += 44.0;
    if show_cover {
        x += 52.0;
    }
    heading(
        ui,
        x,
        &pgettext(locale, "column heading", "TITLE"),
        SortColumn::Title,
    );
    let (album_width, added_width, added_by_width, plays_width) =
        metadata_widths(width, show_album, show_added, show_added_by, show_plays);
    let right_fixed = 36.0 + 56.0 + 36.0 + 8.0;
    let mut cx =
        rect.right() - right_fixed - plays_width - added_width - added_by_width - album_width;
    if album_width > 0.0 {
        heading(
            ui,
            cx,
            &pgettext(locale, "column heading", "ALBUM"),
            SortColumn::Album,
        );
        cx += album_width;
    }
    if added_by_width > 0.0 {
        heading(
            ui,
            cx,
            &pgettext(locale, "column heading", "ADDED BY"),
            SortColumn::AddedBy,
        );
        cx += added_by_width;
    }
    if added_width > 0.0 {
        heading(
            ui,
            cx,
            &pgettext(locale, "column heading", "DATE ADDED"),
            SortColumn::Added,
        );
        cx += added_width;
    }
    if plays_width > 0.0 {
        heading(
            ui,
            cx,
            &pgettext(locale, "column heading", "PLAYS"),
            SortColumn::Plays,
        );
    }
    if number_clicked {
        clicked = Some(SortColumn::Index);
    }
    let clock = Rect::from_center_size(
        pos2(rect.right() - 36.0 - 56.0 / 2.0 - 6.0, rect.center().y),
        Vec2::splat(15.0),
    );
    let duration_active = sort.is_some_and(|sort| sort.column == SortColumn::Duration);
    let response = ui.interact(
        clock.expand(8.0),
        ui.id().with("table-header-duration"),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            gettext(locale, "Sort by duration"),
        )
    });
    theme::focus_ring(ui, &response);
    let clock_color = if duration_active {
        palette.accent
    } else if response.hovered() {
        palette.text
    } else {
        color
    };
    Icon::Clock.image(clock_color, 15.0).paint_at(ui, clock);
    if let Some(sort) = sort.filter(|sort| sort.column == SortColumn::Duration) {
        let center = pos2(clock.right() + 9.0, rect.center().y);
        let (wing, tip) = if sort.ascending {
            (2.8, -3.2)
        } else {
            (-2.8, 3.2)
        };
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                center + vec2(-4.0, wing),
                center + vec2(4.0, wing),
                center + vec2(0.0, tip),
            ],
            clock_color,
            egui::Stroke::NONE,
        ));
    }
    if response
        .on_hover_text(gettext(locale, "Sort by duration"))
        .clicked()
    {
        clicked = Some(SortColumn::Duration);
    }
    ui.painter().hline(
        rect.intersect(ui.clip_rect()).x_range().shrink(8.0),
        rect.bottom() - 0.5,
        Stroke::new(1.0, palette.outline),
    );
    ui.add_space(6.0);
    clicked
}

/// Lays out text limited to `max_rows` lines, ending with an ellipsis.
pub fn ellipsized(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
    max_rows: usize,
) -> std::sync::Arc<egui::Galley> {
    crate::bidi::layout(
        ui.painter(),
        text,
        font,
        color,
        width,
        max_rows,
        Some(crate::bidi::ELLIPSIS),
    )
}

pub struct CardResponse {
    /// Give attached menus an item-based ID: hovering a Play button can shift
    /// later cards' automatic response IDs.
    pub response: egui::Response,
    pub clicked: bool,
    pub play: bool,
}

/// The cover a [`card`] shows: its shape and what its play control does.
#[derive(Clone, Copy, Default)]
pub struct CardCover {
    /// A circular cover, as an artist's portrait.
    pub circular: bool,
    /// Hover offers a play control; cards that only navigate leave it off.
    pub playable: bool,
    /// The card's context is the one playing, so the control pauses.
    pub playing: bool,
}

impl CardCover {
    /// A square cover that plays on hover.
    pub fn square(playing: bool) -> Self {
        Self {
            playable: true,
            playing,
            ..Self::default()
        }
    }

    /// A circular artist portrait that plays on hover.
    pub fn portrait(playing: bool) -> Self {
        Self {
            circular: true,
            ..Self::square(playing)
        }
    }
}

/// Fixed height of a [`card`] row for virtualised grids.
fn card_row_height(ui: &mut Ui, width: f32) -> f32 {
    const PAD: f32 = 12.0;
    const TITLE_GAP: f32 = 10.0;
    const SUBTITLE_GAP: f32 = 2.0;
    const BOTTOM_PAD: f32 = 8.0;
    let image_size = (width - 2.0 * PAD).max(1.0);
    let title_font = theme::semibold(14.0);
    let subtitle_font = theme::regular(12.5);
    let (title_row, subtitle_row) = ui.fonts_mut(|fonts| {
        (
            fonts.row_height(&title_font),
            fonts.row_height(&subtitle_font),
        )
    });
    PAD + image_size + TITLE_GAP + title_row + SUBTITLE_GAP + 2.0 * subtitle_row + BOTTOM_PAD
}

/// A cover-and-title card for grids and shelves.
pub fn card(
    ui: &mut Ui,
    app: &mut App,
    image: Option<&str>,
    title: &str,
    subtitle: &str,
    cover: CardCover,
) -> CardResponse {
    sized_card(ui, app, image, title, subtitle, cover, CARD_WIDTH)
}

pub fn sized_card(
    ui: &mut Ui,
    app: &mut App,
    image: Option<&str>,
    title: &str,
    subtitle: &str,
    cover: CardCover,
    width: f32,
) -> CardResponse {
    let CardCover {
        circular,
        playable,
        playing,
    } = cover;
    let palette = app.palette;
    const PAD: f32 = 12.0;
    const TITLE_GAP: f32 = 10.0;
    const SUBTITLE_GAP: f32 = 2.0;
    const BOTTOM_PAD: f32 = 8.0;
    let image_size = (width - 2.0 * PAD).max(1.0);
    let text_width = image_size;
    let title_font = theme::semibold(14.0);
    let subtitle_font = theme::regular(12.5);
    // Every card reserves the title row and two subtitle rows, whatever its
    // own subtitle needs: a two-line subtitle then sits inside the hover
    // background, and a shelf that mixes one- and two-line subtitles keeps
    // its covers on one line instead of centring cards of different heights.
    let (title_row, subtitle_row) = ui.fonts_mut(|fonts| {
        (
            fonts.row_height(&title_font),
            fonts.row_height(&subtitle_font),
        )
    });
    let height =
        PAD + image_size + TITLE_GAP + title_row + SUBTITLE_GAP + 2.0 * subtitle_row + BOTTOM_PAD;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            format!("{title}, {subtitle}"),
        )
    });
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let mut play = false;
    if ui.is_rect_visible(rect) {
        let hovered = ui.rect_contains_pointer(rect);
        if hovered {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(theme::RADIUS),
                palette
                    .surface_hover
                    .gamma_multiply(if palette.dark { 0.8 } else { 1.0 }),
            );
        }
        let image_rect = Rect::from_min_size(rect.min + vec2(PAD, PAD), Vec2::splat(image_size));
        let radius = if circular { image_size / 2.0 } else { 6.0 };
        paint_shadow(ui, &palette, image_rect, radius);
        paint_cover(
            ui,
            &palette,
            image,
            image_rect,
            radius,
            if circular { Icon::User } else { Icon::Music },
            Some(app.backend.art()),
        );
        let text_left = rect.left() + PAD;
        let title_galley = ellipsized(ui, title, title_font, palette.text, text_width, 1);
        let title_rect = Rect::from_min_size(
            pos2(text_left, image_rect.bottom() + TITLE_GAP),
            vec2(text_width, title_row),
        );
        let title_pos = match title_galley.job.halign {
            Align::RIGHT => pos2(title_rect.right(), title_rect.top()),
            Align::Center => pos2(title_rect.center().x, title_rect.top()),
            _ => title_rect.min,
        };
        ui.painter().galley(title_pos, title_galley, palette.text);
        let subtitle_galley = ellipsized(
            ui,
            subtitle,
            subtitle_font,
            palette.secondary,
            text_width,
            2,
        );
        let subtitle_rect = Rect::from_min_size(
            pos2(text_left, title_rect.bottom() + SUBTITLE_GAP),
            vec2(text_width, 2.0 * subtitle_row),
        );
        let subtitle_pos = match subtitle_galley.job.halign {
            Align::RIGHT => pos2(subtitle_rect.right(), subtitle_rect.top()),
            Align::Center => pos2(subtitle_rect.center().x, subtitle_rect.top()),
            _ => subtitle_rect.min,
        };
        ui.painter()
            .galley(subtitle_pos, subtitle_galley, palette.secondary);

        if playable && hovered && app.can_play_from(None) {
            let button_rect = Rect::from_center_size(
                pos2(image_rect.right() - 26.0, image_rect.bottom() - 26.0),
                Vec2::splat(44.0),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(button_rect)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            play = theme::circle_button(
                &mut child,
                if playing {
                    Icon::PauseFilled
                } else {
                    Icon::PlayFilled
                },
                44.0,
                palette.primary(),
                palette.primary_hover(),
                palette.on_primary(),
                &gettext(app.locale, if playing { "Pause" } else { "Play" }),
            )
            .clicked();
        }
    }
    crate::autoscroll::row(ui, &response);
    theme::focus_ring(ui, &response);
    CardResponse {
        clicked: response.clicked() && !play,
        response,
        play,
    }
}

/// A horizontal shelf of cards with a title.
pub fn shelf(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    title: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    shelf_row(ui, palette, id, title, ShelfHeader::Title, add_contents);
}

pub fn subtitled_shelf(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    title: &str,
    subtitle: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    shelf_row(
        ui,
        palette,
        id,
        title,
        ShelfHeader::Subtitle(subtitle),
        add_contents,
    );
}

pub fn linked_shelf(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    title: &str,
    show_all: &str,
    add_contents: impl FnOnce(&mut Ui),
) -> bool {
    shelf_row(
        ui,
        palette,
        id,
        title,
        ShelfHeader::Link(Some(show_all)),
        add_contents,
    )
}

pub fn caption_shelf(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    caption: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    shelf_row(ui, palette, id, caption, ShelfHeader::Caption, add_contents);
}

pub fn discovery_shelf(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    title: &str,
    show_all: Option<&str>,
    add_contents: impl FnOnce(&mut Ui),
) -> bool {
    let header = if show_all.is_some() {
        ShelfHeader::Link(show_all)
    } else {
        ShelfHeader::Title
    };
    shelf_row(ui, palette, id, title, header, add_contents)
}

#[derive(Clone, Copy)]
enum ShelfHeader<'a> {
    Title,
    Subtitle(&'a str),
    Link(Option<&'a str>),
    Caption,
}

fn shelf_row(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    title: &str,
    header: ShelfHeader<'_>,
    add_contents: impl FnOnce(&mut Ui),
) -> bool {
    let caption = matches!(header, ShelfHeader::Caption);
    let linked = matches!(header, ShelfHeader::Link(_));
    let show_all = match header {
        ShelfHeader::Link(label) => label,
        _ => None,
    };
    ui.add_space(if caption { 0.0 } else { 8.0 });
    let state_id = ui.make_persistent_id((id, "navigation"));
    let (offset, maximum, viewport) = ui.data(|data| {
        data.get_temp::<(f32, f32, f32)>(state_id)
            .unwrap_or_default()
    });
    let mut step = 0.0;
    let mut clicked = false;
    ui.horizontal(|ui| {
        if caption {
            let width = (ui.available_width() - if maximum > 0.5 { 76.0 } else { 0.0 }).max(0.0);
            ui.allocate_ui_with_layout(
                vec2(width, 22.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .font(theme::regular(12.5))
                                .color(palette.secondary),
                        )
                        .truncate()
                        .halign(egui::Align::Min),
                    )
                    .on_hover_text(title);
                },
            );
        } else if linked {
            clicked = theme::link(ui, title, theme::bold(17.0), palette.text).clicked();
        } else {
            theme::section_title(ui, palette, title);
        }
        if maximum > 0.5 || show_all.is_some() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if maximum > 0.5 {
                    for (icon, enabled, direction, label) in [
                        (
                            Icon::ChevronRight,
                            offset < maximum - 0.5,
                            1.0,
                            "Scroll right",
                        ),
                        (Icon::ChevronLeft, offset > 0.5, -1.0, "Scroll left"),
                    ] {
                        if ui
                            .add_enabled_ui(enabled, |ui| {
                                theme::icon_button(
                                    ui,
                                    icon,
                                    18.0,
                                    palette.secondary,
                                    palette.text,
                                    label,
                                )
                            })
                            .inner
                            .clicked()
                        {
                            step = viewport * 0.8 * direction;
                        }
                    }
                }
                if let Some(label) = show_all
                    && theme::link(ui, label, theme::regular(12.5), palette.secondary).clicked()
                {
                    clicked = true;
                }
            });
        }
    });
    if let ShelfHeader::Subtitle(subtitle) = header {
        theme::subtle(ui, palette, subtitle);
    }
    ui.add_space(4.0);
    let mut area = egui::ScrollArea::horizontal()
        .id_salt(id)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, true]);
    if step != 0.0 {
        area = area.horizontal_scroll_offset((offset + step).clamp(0.0, maximum));
    }
    let output = ui
        .scope(|ui| {
            crate::autoscroll::shelf(ui, area, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = CARD_GAP / 2.0;
                    add_contents(ui);
                });
            })
        })
        .inner;
    let maximum_now = (output.content_size.x - output.inner_rect.width()).max(0.0);
    let mut state = output.state;
    if ui.rect_contains_pointer(output.inner_rect) && !ui.ctx().text_edit_focused() {
        let direction = ui.input(|input| {
            i32::from(input.key_pressed(egui::Key::ArrowRight))
                - i32::from(input.key_pressed(egui::Key::ArrowLeft))
        });
        if direction != 0 {
            state.offset.x = (state.offset.x + direction as f32 * output.inner_rect.width() * 0.8)
                .clamp(0.0, maximum_now);
            state.store(ui.ctx(), output.id);
            ui.ctx().request_repaint();
        }
    }
    ui.data_mut(|data| {
        data.insert_temp(
            state_id,
            (state.offset.x, maximum_now, output.inner_rect.width()),
        )
    });
    if (maximum - maximum_now).abs() > 0.5 || (offset - state.offset.x).abs() > 0.5 {
        ui.ctx().request_repaint();
    }
    ui.add_space(12.0);
    clicked
}

/// The colour of a skeleton's shapes: the surface a loaded row or card
/// draws on, so the page keeps its look while it loads.
fn skeleton_fill(palette: &Palette) -> egui::Color32 {
    palette
        .surface_hover
        .gamma_multiply(if palette.dark { 0.9 } else { 1.0 })
}

/// How wide a skeleton's text bar is, as a share of its room: varied by
/// row so the placeholder reads as a list rather than a grid.
fn skeleton_share(index: usize, line: usize) -> f32 {
    const SHARES: [f32; 5] = [0.62, 0.48, 0.71, 0.55, 0.4];
    SHARES[(index * 2 + line) % SHARES.len()] * if line == 0 { 1.0 } else { 0.7 }
}

/// Placeholder rows shaped like the songs a page is loading, in place of a
/// spinner (#674): a cover and two lines each. They are drawn once and do
/// not move, so loading asks for no frames. Screen readers hear Loading….
pub fn skeleton_rows(ui: &mut Ui, palette: &Palette, locale: Locale, count: usize) {
    let fill = skeleton_fill(palette);
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::ROW_HEIGHT * count as f32),
        Sense::hover(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Label, true, gettext(locale, "Loading…"))
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    for index in 0..count {
        let top = rect.top() + theme::ROW_HEIGHT * index as f32;
        let cover = Rect::from_min_size(
            pos2(rect.left() + 12.0, top + (theme::ROW_HEIGHT - 40.0) / 2.0),
            Vec2::splat(40.0),
        );
        painter.rect_filled(cover, CornerRadius::same(4), fill);
        let room = (rect.right() - cover.right() - 32.0).clamp(0.0, 420.0);
        for (line, (y, height)) in [(top + 18.0, 10.0), (top + 34.0, 8.0)]
            .into_iter()
            .enumerate()
        {
            let bar = Rect::from_min_size(
                pos2(cover.right() + 14.0, y),
                vec2(room * skeleton_share(index, line), height),
            );
            painter.rect_filled(bar, CornerRadius::same(4), fill);
        }
    }
}

/// Placeholder cards for a shelf that is loading, the size of the cards it
/// will show, round for artists. Like [`skeleton_rows`], they do not move.
pub fn skeleton_cards(ui: &mut Ui, palette: &Palette, locale: Locale, count: usize, round: bool) {
    const PAD: f32 = 12.0;
    let height = PAD + CARD_ART + 10.0 + 14.0 + 6.0 + 10.0 + PAD;
    skeleton_cards_sized(ui, palette, locale, count, round, height);
}

/// Fills a previous card grid's height with placeholders. Each row uses at
/// least the loaded card height, including its two subtitle lines, and shares
/// any extra room (such as the old Load more button) across the rows.
pub fn skeleton_cards_filling(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    count: usize,
    round: bool,
    min_height: f32,
) {
    let spacing = CARD_GAP / 2.0;
    let columns = ((ui.available_width() + spacing) / (CARD_WIDTH + spacing))
        .floor()
        .max(1.0) as usize;
    let rows = count.max(1).div_ceil(columns);
    let height = ((min_height - CARD_GAP * rows.saturating_sub(1) as f32) / rows as f32)
        .max(card_row_height(ui, CARD_WIDTH));
    skeleton_cards_sized(ui, palette, locale, count, round, height);
}

/// Draws skeleton covers and text at an explicitly chosen row height.
fn skeleton_cards_sized(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    count: usize,
    round: bool,
    height: f32,
) {
    let fill = skeleton_fill(palette);
    const PAD: f32 = 12.0;
    for index in 0..count {
        let (rect, response) = ui.allocate_exact_size(vec2(CARD_WIDTH, height), Sense::hover());
        if index == 0 {
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Label,
                    true,
                    gettext(locale, "Loading…"),
                )
            });
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let painter = ui.painter();
        let art = Rect::from_min_size(rect.min + vec2(PAD, PAD), Vec2::splat(CARD_ART));
        let radius = if round { CARD_ART / 2.0 } else { 6.0 };
        painter.rect_filled(art, CornerRadius::same(radius as u8), fill);
        let title = Rect::from_min_size(
            pos2(art.left(), art.bottom() + 12.0),
            vec2(CARD_ART * skeleton_share(index, 0), 12.0),
        );
        painter.rect_filled(title, CornerRadius::same(4), fill);
        let subtitle = Rect::from_min_size(
            pos2(art.left(), title.bottom() + 8.0),
            vec2(CARD_ART * skeleton_share(index, 1), 9.0),
        );
        painter.rect_filled(subtitle, CornerRadius::same(4), fill);
    }
}

pub fn loading_row(ui: &mut Ui, palette: &Palette, locale: Locale) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        theme::spinner(ui, 18.0, palette.accent);
        theme::subtle(ui, palette, &gettext(locale, "Loading…"));
    });
}

pub fn sanitize_error_message<'a>(message: &'a str, locale: Locale) -> std::borrow::Cow<'a, str> {
    if message.contains("http://")
        || message.contains("https://")
        || message.contains("error sending request for url")
        || message.contains("dns error")
        || message.contains("connection closed")
    {
        gettext(locale, "Network connection error. Check your connection.")
    } else {
        std::borrow::Cow::Borrowed(message)
    }
}

pub fn error_row(ui: &mut Ui, app: &mut App, message: &str, retry: Option<Page>) {
    let palette = app.palette;
    let sanitized = sanitize_error_message(message, app.locale);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        theme::icon(ui, Icon::CircleAlert, 16.0, palette.danger);
        theme::text(
            ui,
            sanitized.as_ref(),
            theme::regular(13.0),
            palette.secondary,
        );
        if let Some(page) = retry
            && theme::soft_button(
                ui,
                &palette,
                Some(Icon::Refresh),
                &gettext(app.locale, "Retry"),
                false,
            )
            .clicked()
        {
            app.actions.push(Action::Reload(page));
        }
    });
}

pub fn panel_state(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    title: &str,
    body: &str,
    retry: Option<&str>,
) -> bool {
    let available = vec2(
        ui.available_width(),
        (ui.clip_rect().bottom().min(ui.max_rect().bottom()) - ui.cursor().top()).max(0.0),
    );
    let width = (available.x - 16.0).max(1.0);
    let layout = |text: &str, font, color| {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
        job.halign = Align::Center;
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let title = layout(title, theme::semibold(16.0), palette.text);
    let body = layout(body, theme::regular(13.5), palette.secondary);
    let height = 40.0
        + 8.0
        + title.size().y
        + if body.is_empty() {
            0.0
        } else {
            2.0 + body.size().y
        }
        + if retry.is_some() { 44.0 } else { 0.0 };
    ui.allocate_ui_with_layout(available, Layout::top_down(Align::Center), |ui| {
        ui.add_space(((available.y - height) / 2.0).max(0.0));
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(icon) = icon {
            theme::icon(
                ui,
                icon,
                40.0,
                if matches!(icon, Icon::CircleAlert) {
                    palette.danger
                } else {
                    palette.dim
                },
            );
        } else {
            theme::spinner(ui, 36.0, palette.accent);
        }
        ui.add_space(8.0);
        ui.add(egui::Label::new(title));
        if !body.is_empty() {
            ui.add_space(2.0);
            ui.add(egui::Label::new(body));
        }
        if let Some(label) = retry {
            ui.add_space(8.0);
            return theme::soft_button(ui, palette, Some(Icon::Refresh), label, false).clicked();
        }
        false
    })
    .inner
}

pub fn empty_state(ui: &mut Ui, palette: &Palette, icon: Icon, title: &str, body: &str) {
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        theme::icon(ui, icon, 40.0, palette.dim);
        ui.add_space(8.0);
        theme::text(ui, title, theme::semibold(16.0), palette.text);
        ui.add_space(2.0);
        theme::text(ui, body, theme::regular(13.5), palette.secondary);
    });
}

pub enum SliderEvent {
    None,
    Dragging(f32),
    Committed(f32),
}

/// Whole notches the wheel turned over `response` since last asked, up
/// being positive. A mouse's detent is one event, however many lines the
/// system multiplies it into (Windows says three by default, #103); a
/// free-spinning wheel's fractional lines and a trackpad's points add up
/// to the same steps, fifty points to a notch.
pub fn wheel_notches(ui: &Ui, response: &egui::Response) -> i32 {
    const NOTCH: f32 = 50.0;
    if !response.hovered() {
        return 0;
    }
    let (lines, points) = ui.input(|input| {
        let mut lines = 0.0f32;
        let mut points = 0.0f32;
        for event in &input.events {
            if let egui::Event::MouseWheel { unit, delta, .. } = event {
                match unit {
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                        lines += if delta.y.abs() >= 1.0 {
                            delta.y.signum()
                        } else {
                            delta.y
                        };
                    }
                    egui::MouseWheelUnit::Point => points += delta.y,
                }
            }
        }
        (lines, points)
    });
    let id = response.id.with("wheel");
    let total = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0) + points + lines * NOTCH;
    let notches = (total / NOTCH).trunc();
    ui.data_mut(|data| data.insert_temp(id, total - notches * NOTCH));
    notches as i32
}

/// A thin horizontal slider whose handle appears on hover, for seeking and
/// volume. `value` is 0..=1.
pub fn thin_slider(
    ui: &mut Ui,
    palette: &Palette,
    id: egui::Id,
    label: &str,
    value: f32,
    width: f32,
    wheel_step: Option<f32>,
) -> SliderEvent {
    slider_track(ui, palette, id, label, value, vec2(width, 4.0), wheel_step)
}

/// A slider with an explicit track width and thickness.
pub fn slider_track(
    ui: &mut Ui,
    palette: &Palette,
    id: egui::Id,
    label: &str,
    value: f32,
    track_size: egui::Vec2,
    wheel_step: Option<f32>,
) -> SliderEvent {
    let (_, rect) = ui.allocate_space(vec2(track_size.x, 16.0));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let dragging_value = ui.data(|data| data.get_temp::<f32>(id));
    let pointer_value = response
        .interact_pointer_pos()
        .map(|pos| ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0));
    let mut event = SliderEvent::None;
    // Preview on press, before egui's click-or-drag movement threshold.
    if (response.is_pointer_button_down_on() || response.drag_started() || response.dragged())
        && let Some(v) = pointer_value
    {
        ui.data_mut(|data| data.insert_temp(id, v));
        event = SliderEvent::Dragging(v);
    }
    if response.drag_stopped() {
        let v = dragging_value.or(pointer_value).unwrap_or(value);
        ui.data_mut(|data| data.remove::<f32>(id));
        event = SliderEvent::Committed(v);
    } else if response.clicked()
        && let Some(v) = pointer_value
    {
        ui.data_mut(|data| data.remove::<f32>(id));
        event = SliderEvent::Committed(v);
    }
    if let Some(step) = wheel_step
        && response.enabled()
    {
        let notches = wheel_notches(ui, &response);
        if notches != 0 {
            event = SliderEvent::Committed((value + step * notches as f32).clamp(0.0, 1.0));
        }
    }
    let step = wheel_step.unwrap_or(0.01);
    let focused = response.has_focus();
    if focused {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
    }
    if response.enabled() {
        ui.input(|input| {
            use egui::accesskit::{Action, ActionData};
            let mut change = input.num_accesskit_action_requests(response.id, Action::Increment)
                as i32
                - input.num_accesskit_action_requests(response.id, Action::Decrement) as i32;
            if focused {
                change += input.num_presses(egui::Key::ArrowRight) as i32
                    - input.num_presses(egui::Key::ArrowLeft) as i32;
            }
            if change != 0 {
                event = SliderEvent::Committed((value + change as f32 * step).clamp(0.0, 1.0));
            }
            for request in input.accesskit_action_requests(response.id, Action::SetValue) {
                if let Some(ActionData::NumericValue(value)) = request.data
                    && value.is_finite()
                {
                    event = SliderEvent::Committed((value / 100.0).clamp(0.0, 1.0) as f32);
                }
            }
        });
    }
    let shown = match &event {
        SliderEvent::Dragging(v) => *v,
        SliderEvent::Committed(v) => *v,
        SliderEvent::None => dragging_value.unwrap_or(value),
    };
    response
        .widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), f64::from(shown) * 100.0, label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        use egui::accesskit::Action;
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(100.0);
        node.set_numeric_value_step(f64::from(step) * 100.0);
        node.add_action(Action::SetValue);
        if shown > 0.0 {
            node.add_action(Action::Decrement);
        }
        if shown < 1.0 {
            node.add_action(Action::Increment);
        }
    });
    if ui.is_rect_visible(rect) {
        let active = response.hovered()
            || response.has_focus()
            || response.dragged()
            || dragging_value.is_some();
        let bar = Rect::from_center_size(rect.center(), vec2(rect.width(), track_size.y));
        let track_color = if palette.dark {
            Color32::from_white_alpha(50)
        } else {
            Color32::from_black_alpha(40)
        };
        ui.painter()
            .rect_filled(bar, track_size.y / 2.0, track_color);
        let filled = Rect::from_min_max(
            bar.min,
            pos2(bar.left() + bar.width() * shown.clamp(0.0, 1.0), bar.max.y),
        );
        let fill = if active { palette.accent } else { palette.text };
        ui.painter().rect_filled(filled, track_size.y / 2.0, fill);
        if active {
            ui.painter()
                .circle_filled(pos2(filled.right(), bar.center().y), 6.0, palette.text);
        }
    }
    event
}

/// A tab-like chip row: returns the newly selected index, if any.
pub fn chips<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    options: &[(T, &str)],
    current: T,
) -> Option<T> {
    let mut selected = None;
    let id = ui.next_auto_id();
    chip_row(ui, id, palette.window, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (value, label) in options {
            let chip = theme::soft_button(ui, palette, None, label, *value == current);
            if chip.clicked() {
                chip.scroll_to_me(None);
                selected = Some(*value);
            }
        }
    });
    selected
}

/// Chips for a list of any length, such as installed skins: they wrap onto as
/// many rows as they need, so every choice is in sight.
pub fn wrapped_chips<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    options: &[(T, &str)],
    current: T,
) -> Option<T> {
    let mut selected = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (value, label) in options {
            if theme::soft_button(ui, palette, None, label, *value == current).clicked() {
                selected = Some(*value);
            }
        }
    });
    selected
}

/// How wide the fade over a chip row's clipped edge is.
const CHIP_FADE: f32 = 24.0;

fn chip_scroll_directions(offset: f32, maximum: f32) -> (bool, bool) {
    (offset > 0.5 && maximum > 0.5, offset < maximum - 0.5)
}

/// One row of chips that scrolls when it overflows. It draws no scroll bar,
/// which has no room of its own and would lie over the chips: the clipped
/// chip and a fade into `fill` say there is more. The arrow keys and the
/// chevrons and a wheel gesture started over the row move it sideways.
pub fn chip_row(
    ui: &mut Ui,
    id: egui::Id,
    fill: egui::Color32,
    add_contents: impl FnOnce(&mut Ui),
) {
    chip_row_inner(ui, id, fill, add_contents);
}

pub fn chip_row_immediate(
    ui: &mut Ui,
    id: egui::Id,
    fill: egui::Color32,
    add_contents: impl FnOnce(&mut Ui),
) {
    chip_row_inner(ui, id, fill, add_contents);
}

fn chip_row_inner(
    ui: &mut Ui,
    id: egui::Id,
    fill: egui::Color32,
    add_contents: impl FnOnce(&mut Ui),
) {
    let navigation = id.with("navigation");
    let (offset, maximum) =
        ui.data(|data| data.get_temp::<(f32, f32)>(navigation).unwrap_or_default());
    let edge = 14.0 + theme::ICON_BUTTON_PAD;
    let height_id = id.with("height");
    let height = ui
        .data(|data| data.get_temp::<f32>(height_id))
        .unwrap_or(32.0)
        .max(edge);
    let (frame, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let (left, right) = chip_scroll_directions(offset, maximum);
    let gap = ui.spacing().item_spacing.x;
    let mut viewport = frame;
    if left {
        viewport.min.x += edge + gap;
    }
    if right {
        viewport.max.x -= edge + gap;
    }
    viewport.max.x = viewport.max.x.max(viewport.min.x);
    let mut content = ui.new_child(
        UiBuilder::new()
            .id(id.with("contents"))
            .max_rect(viewport)
            .layout(Layout::left_to_right(Align::Center)),
    );
    content.set_clip_rect(ui.clip_rect().intersect(viewport));
    let area = egui::ScrollArea::horizontal()
        .id_salt(id)
        .animated(false)
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    let contents = |ui: &mut Ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), add_contents);
    };
    let row = crate::autoscroll::show(&mut content, area, egui::Vec2b::new(true, false), contents);
    let mut step = 0.0;
    let color = ui.visuals().text_color();
    for (visible, icon, x, direction, label) in [
        (left, Icon::ChevronLeft, frame.left(), -1.0, "Scroll left"),
        (
            right,
            Icon::ChevronRight,
            frame.right() - edge,
            1.0,
            "Scroll right",
        ),
    ] {
        if visible {
            let rect =
                Rect::from_min_size(pos2(x, frame.center().y - edge / 2.0), Vec2::splat(edge));
            let mut control = ui.new_child(
                UiBuilder::new()
                    .id(id.with(label))
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            if theme::icon_button(&mut control, icon, 14.0, color, color, label).clicked() {
                step = direction * 120.0;
            }
        }
    }
    let next_height = row.content_size.y.max(edge);
    ui.data_mut(|data| data.insert_temp(height_id, next_height));
    if (next_height - height).abs() > 0.5 {
        ui.ctx().request_repaint();
    }
    let maximum_now = (row.content_size.x - row.inner_rect.width()).max(0.0);
    let mut state = row.state;
    if step != 0.0 {
        state.offset.x = (state.offset.x + step).clamp(0.0, maximum_now);
        state.store(ui.ctx(), row.id);
    }
    if ui.rect_contains_pointer(frame) && !ui.ctx().text_edit_focused() {
        let direction = ui.input(|input| {
            i32::from(input.key_pressed(egui::Key::ArrowRight))
                - i32::from(input.key_pressed(egui::Key::ArrowLeft))
        });
        if direction != 0 {
            state.offset.x = (state.offset.x + direction as f32 * 120.0).clamp(0.0, maximum_now);
            state.store(ui.ctx(), row.id);
        }
    }
    ui.data_mut(|data| data.insert_temp(navigation, (state.offset.x, maximum_now)));
    if (maximum_now - maximum).abs() > 0.5 || (state.offset.x - offset).abs() > 0.5 {
        ui.ctx().request_repaint();
    }
    let rect = row.inner_rect;
    let hidden = row.content_size.x - row.state.offset.x - rect.width();
    if hidden > 0.5 {
        let fade = Rect::from_min_max(pos2(rect.right() - CHIP_FADE, rect.top()), rect.max);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(fade.left_top(), egui::Color32::TRANSPARENT);
        mesh.colored_vertex(fade.right_top(), fill);
        mesh.colored_vertex(fade.right_bottom(), fill);
        mesh.colored_vertex(fade.left_bottom(), egui::Color32::TRANSPARENT);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
    }
}

/// A text input with the native clipboard actions and a selection-aware menu.
pub fn text_edit(ui: &mut Ui, locale: Locale, edit: egui::TextEdit<'_>) -> egui::Response {
    let mut output = edit.show(ui);
    let response = &output.response;
    let selection_id = response.id.with("edit-menu-selection");
    // egui moves the caret on any mouse-button press and clears a selection
    // when a popup takes focus. Keep the field's previous selection while its
    // edit menu is opening or open.
    let keep_selection = response.context_menu_opened()
        || response.secondary_clicked()
        || (response.contains_pointer()
            && ui.input(|input| input.pointer.button_pressed(egui::PointerButton::Secondary)));
    if keep_selection {
        if let Some(range) = ui.data(|data| data.get_temp::<egui::text::CCursorRange>(selection_id))
        {
            output.state.cursor.set_char_range(Some(range));
            output.state.clone().store(ui.ctx(), response.id);
        }
    } else if let Some(range) = output.state.cursor.char_range() {
        ui.data_mut(|data| data.insert_temp(selection_id, range));
    }
    let selected = output
        .state
        .cursor
        .char_range()
        .is_some_and(|range| !range.is_empty());
    response.context_menu(|ui| {
        for (label, enabled, command) in [
            (
                gettext(locale, "Cut"),
                selected,
                egui::ViewportCommand::RequestCut,
            ),
            (
                gettext(locale, "Copy"),
                selected,
                egui::ViewportCommand::RequestCopy,
            ),
            (
                gettext(locale, "Paste"),
                true,
                egui::ViewportCommand::RequestPaste,
            ),
        ] {
            if ui
                .add_enabled(enabled, egui::Button::new(label.as_ref()))
                .clicked()
            {
                // Menu clicks take focus. Restore this field before the native
                // integration delivers the clipboard event on the next frame.
                response.request_focus();
                ui.ctx().send_viewport_cmd(command);
                ui.close();
            }
        }
        ui.separator();
        if ui.button(gettext(locale, "Select all").as_ref()).clicked() {
            let end = output.galley.job.text.chars().count();
            output
                .state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(end),
                )));
            output.state.clone().store(ui.ctx(), response.id);
            response.request_focus();
            ui.close();
        }
    });
    output.response.response
}

/// A text field with a leading search icon.
/// A right-anchored search toggle whose field grows to its left.
pub fn collapsing_filter(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &mut String,
) -> egui::Response {
    collapsing_filter_labeled(ui, palette, locale, id, text, &gettext(locale, "Filter"))
}

pub fn collapsing_filter_labeled(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &mut String,
    label: &str,
) -> egui::Response {
    const IDLE_SECONDS: f64 = 5.0;
    let open_id = id.with("expanded");
    let activity_id = id.with("last-input");
    let now = ui.input(|input| input.time);
    let mut expanded = ui
        .ctx()
        .data_mut(|data| data.get_temp::<bool>(open_id).unwrap_or(false));
    let mut last_input = ui
        .ctx()
        .data_mut(|data| data.get_temp::<f64>(activity_id).unwrap_or(now));
    let width = if expanded {
        220.0_f32.min(ui.available_width()).max(30.0)
    } else {
        30.0
    };
    let (rect, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    if expanded {
        ui.painter().rect_filled(
            rect,
            palette.style.search_radius.map(f32::from).unwrap_or(17.0),
            palette.surface,
        );
    }
    let icon_rect = Rect::from_center_size(
        pos2(rect.right() - 15.0, rect.center().y),
        Vec2::splat(30.0),
    );
    let mut icon_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(icon_rect)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    let has_query = !text.is_empty();
    let clear_label = gettext(locale, "Clear");
    let icon_response = theme::icon_button(
        &mut icon_ui,
        if has_query { Icon::X } else { Icon::Search },
        18.0,
        if text.is_empty() {
            palette.secondary
        } else {
            palette.accent
        },
        palette.text,
        if has_query {
            clear_label.as_ref()
        } else {
            label
        },
    );
    if icon_response.clicked() {
        if has_query {
            text.clear();
            expanded = true;
        } else {
            expanded = !expanded;
        }
        last_input = now;
        if expanded {
            ui.memory_mut(|memory| memory.request_focus(id));
        } else {
            ui.memory_mut(|memory| memory.surrender_focus(id));
        }
        ui.ctx().request_repaint();
    }
    if expanded && width > 60.0 {
        let field_rect = Rect::from_min_max(
            pos2(rect.left() + 12.0, rect.top() + 1.0),
            pos2(icon_rect.left() - 4.0, rect.bottom() - 1.0),
        );
        let mut field_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(field_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let mut layouter = |ui: &Ui, buffer: &dyn egui::TextBuffer, _width: f32| {
            let mut galley = ui
                .painter()
                .layout_job(egui::text::LayoutJob::simple_singleline(
                    buffer.as_str().to_owned(),
                    theme::regular(14.0),
                    palette.text,
                ));
            crate::bidi::reorder(&mut galley);
            galley
        };
        let response = text_edit(
            &mut field_ui,
            locale,
            egui::TextEdit::singleline(text)
                .id(id)
                .hint_text(label)
                .font(theme::regular(14.0))
                .text_color(palette.text)
                .frame(egui::Frame::NONE)
                .desired_width(field_rect.width())
                .vertical_align(Align::Center)
                .layouter(&mut layouter),
        );
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(label));
        if response.changed()
            || response.clicked()
            || response.context_menu_opened()
            || (response.has_focus()
                && ui.input(|input| {
                    input.events.iter().any(|event| {
                        matches!(
                            event,
                            egui::Event::Key { pressed: true, .. }
                                | egui::Event::Text(_)
                                | egui::Event::Paste(_)
                        )
                    })
                }))
        {
            last_input = now;
        }
    }
    if expanded
        && (ui.input(|input| input.key_pressed(egui::Key::Escape))
            || now - last_input >= IDLE_SECONDS)
    {
        expanded = false;
        ui.memory_mut(|memory| memory.surrender_focus(id));
        ui.ctx().request_repaint();
    }
    if expanded {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(
                (IDLE_SECONDS - (now - last_input)).max(0.01),
            ));
    }
    ui.ctx().data_mut(|data| {
        data.insert_temp(open_id, expanded);
        data.insert_temp(activity_id, last_input);
    });
    icon_response
}

pub fn search_field(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &mut String,
    hint: &str,
    width: f32,
) -> egui::Response {
    let height = 34.0_f32.max(theme::regular(14.0).size + palette.style.control_padding[1] * 2.0);
    search_field_sized(ui, palette, locale, id, text, hint, (width, 14.0, height))
}

pub fn compact_search_field(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &mut String,
    hint: &str,
    width: f32,
) -> egui::Response {
    let height = 30.0_f32.max(theme::regular(13.0).size + palette.style.chip_padding[1] * 2.0);
    search_field_sized(ui, palette, locale, id, text, hint, (width, 13.0, height))
}

fn search_field_sized(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &mut String,
    hint: &str,
    metrics: (f32, f32, f32),
) -> egui::Response {
    let (width, font_size, height) = metrics;
    let radius = palette
        .style
        .search_radius
        .map(f32::from)
        .unwrap_or(height / 2.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let has_focus = ui.memory(|memory| memory.has_focus(id));
    let fill = if has_focus {
        palette.surface_hover
    } else {
        palette.surface
    };
    ui.painter().rect_filled(rect, radius, fill);
    if has_focus {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(palette.style.focus_width, palette.focus()),
            egui::StrokeKind::Inside,
        );
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0));
    Icon::Search
        .image(palette.secondary, 16.0)
        .paint_at(ui, icon_rect);
    let field_rect = Rect::from_min_max(
        pos2(rect.left() + 34.0, rect.top() + 1.0),
        pos2(rect.right() - 30.0, rect.bottom() - 1.0),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(field_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    // A right-to-left query is shown in reading order. The glyphs stay in
    // the buffer's order, flagged by direction, so the caret follows them.
    let text_color = palette.text;
    let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, _wrap_width: f32| {
        let mut galley = ui
            .painter()
            .layout_job(egui::text::LayoutJob::simple_singleline(
                buffer.as_str().to_owned(),
                theme::regular(font_size),
                text_color,
            ));
        crate::bidi::reorder(&mut galley);
        galley
    };
    let response = text_edit(
        &mut child,
        locale,
        egui::TextEdit::singleline(text)
            .id(id)
            .hint_text(egui::RichText::new(hint).color(palette.dim))
            .font(theme::regular(font_size))
            .text_color(palette.text)
            .frame(egui::Frame::NONE)
            .desired_width(field_rect.width())
            .vertical_align(Align::Center)
            .layouter(&mut layouter),
    );
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(hint));
    if !text.is_empty() {
        // The box must fit what `theme::icon_button` allocates around the
        // glyph; a smaller child makes egui clamp its centered layout to
        // the child's top edge, dropping the glyph below the midline.
        let clear_size = 15.0;
        let clear_rect = Rect::from_center_size(
            pos2(rect.right() - 17.0, rect.center().y),
            Vec2::splat(clear_size + theme::ICON_BUTTON_PAD),
        );
        let mut clear = ui.new_child(
            UiBuilder::new()
                .max_rect(clear_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if theme::icon_button(
            &mut clear,
            Icon::X,
            clear_size,
            palette.secondary,
            palette.text,
            &gettext(locale, "Clear"),
        )
        .clicked()
        {
            text.clear();
            ui.memory_mut(|memory| memory.request_focus(id));
        }
    }
    response
}

/// A toggle drawn as a switch.
pub fn switch(ui: &mut Ui, palette: &Palette, label: &str, on: &mut bool) -> egui::Response {
    let size = vec2(40.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(response.id, *on);
        let fill = egui::lerp(
            egui::Rgba::from(palette.surface_active)..=egui::Rgba::from(palette.accent),
            t,
        );
        let radius = palette
            .style
            .button_radius
            .map(f32::from)
            .unwrap_or(rect.height() / 2.0)
            .min(rect.height() / 2.0);
        ui.painter().rect_filled(rect, radius, Color32::from(fill));
        if palette.style.button_radius.is_some() {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(palette.style.border_width, palette.outline),
                egui::StrokeKind::Inside,
            );
        }
        let knob_x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
        let knob = Rect::from_center_size(pos2(knob_x, rect.center().y), Vec2::splat(16.0));
        ui.painter()
            .rect_filled(knob, radius.min(8.0), palette.control_knob());
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, label)
    });
    theme::focus_ring(ui, &response);
    response
}

/// The author's website, linked from the credit line.
pub const AUTHOR_URL: &str = "https://paolino.me";

/// "Built with love by Carmine Paolino", with the name linking to
/// [`AUTHOR_URL`]. Returns whether the name was clicked.
pub fn credit(ui: &mut Ui, palette: &Palette, locale: Locale) -> bool {
    // Translators: {name} is replaced by the author's name, shown as a link.
    let sentence = gettext(locale, "Built with love by {name}");
    let (before, after) = sentence.split_once("{name}").unwrap_or((&sentence, ""));
    let mut clicked = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        theme::text(ui, "\u{2665}  ", theme::regular(13.0), palette.danger);
        theme::text(ui, before, theme::regular(13.0), palette.secondary);
        clicked = theme::link(ui, "Carmine Paolino", theme::medium(13.0), palette.text)
            .on_hover_text(AUTHOR_URL)
            .clicked();
        if !after.is_empty() {
            theme::text(ui, after, theme::regular(13.0), palette.secondary);
        }
    });
    clicked
}

/// The width a settings row keeps for its control: switches, fields and
/// buttons fit in it.
const SETTING_CONTROL_WIDTH: f32 = 260.0;

/// The narrowest a settings row's text may get beside its control before
/// the control moves below it.
const SETTING_TEXT_MIN_WIDTH: f32 = 140.0;

/// A labelled row in a settings section.
pub fn setting_row(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    description: &str,
    control: impl FnOnce(&mut Ui),
) {
    setting_row_sized(ui, palette, label, description, 0.0, control);
}

/// A settings row that only says something: with nothing to lay out beside
/// or under the text, a narrow window leaves no gap where a control would go.
pub fn setting_note(ui: &mut Ui, palette: &Palette, label: &str, description: &str) {
    theme::text(ui, label, theme::medium(14.0), palette.text);
    ui.add(
        egui::Label::new(
            egui::RichText::new(description)
                .font(theme::regular(12.5))
                .color(palette.secondary),
        )
        .wrap(),
    );
    ui.add_space(10.0);
}

/// A settings row whose control needs `control_width` points, such as a
/// row of choices. Its text wraps before a control wider than usual, and
/// in a window too narrow for both, any control goes on its own line below
/// the text. The width comes from the caller, not from the last frame, so
/// the layout never has to settle.
pub fn setting_row_sized(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    description: &str,
    control_width: f32,
    control: impl FnOnce(&mut Ui),
) {
    setting_row_sized_label(
        ui,
        palette,
        description,
        control_width,
        |ui| {
            theme::text(ui, label, theme::medium(14.0), palette.text);
        },
        control,
    );
}

/// A settings row whose label can include an inline status indicator.
pub fn setting_row_sized_label(
    ui: &mut Ui,
    palette: &Palette,
    description: &str,
    control_width: f32,
    label: impl FnOnce(&mut Ui),
    control: impl FnOnce(&mut Ui),
) {
    let reserved = (control_width + 16.0).max(SETTING_CONTROL_WIDTH);
    let text = |ui: &mut Ui| {
        label(ui);
        if !description.is_empty() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(description)
                        .font(theme::regular(12.5))
                        .color(palette.secondary),
                )
                .wrap(),
            );
        }
    };
    if ui.available_width() - reserved < SETTING_TEXT_MIN_WIDTH {
        ui.vertical(|ui| {
            text(ui);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), control);
            });
        });
    } else {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                // A frame can arrive before the window has its size (a
                // fullscreen request on Wayland answers a frame late), so
                // never go negative.
                ui.set_width((ui.available_width() - reserved).max(0.0));
                text(ui);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), control);
        });
    }
    ui.add_space(10.0);
}

/// A labelled text field: the caption sits above the box.
pub fn labeled_field(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    label: &str,
    value: &mut String,
    hint: &str,
    password: bool,
) -> egui::Response {
    let response = ui
        .vertical(|ui| {
            theme::text(ui, label, theme::medium(13.0), palette.text);
            ui.add_space(6.0);
            Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    text_edit(
                        ui,
                        locale,
                        egui::TextEdit::singleline(value)
                            .hint_text(egui::RichText::new(hint).color(palette.dim))
                            .font(theme::regular(14.0))
                            .password(password)
                            .frame(egui::Frame::NONE)
                            .desired_width(ui.available_width()),
                    )
                })
                .inner
        })
        .inner;
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(label));
    response
}

/// Host, port, username, and password in two columns.
pub fn proxy_manual_form(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    host: &mut String,
    port: &mut String,
    username: &mut String,
    password: &mut String,
) -> bool {
    let mut changed = false;
    let mut address_changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let half = ((ui.available_width() - 12.0) / 2.0).max(80.0);
        ui.vertical(|ui| {
            ui.set_width(half);
            if labeled_field(
                ui,
                palette,
                locale,
                &gettext(locale, "Host"),
                host,
                "127.0.0.1",
                false,
            )
            .changed()
            {
                changed = true;
                address_changed = true;
            }
        });
        ui.vertical(|ui| {
            ui.set_width(half);
            if labeled_field(
                ui,
                palette,
                locale,
                &gettext(locale, "Port"),
                port,
                "1080",
                false,
            )
            .changed()
            {
                changed = true;
                address_changed = true;
            }
        });
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let half = ((ui.available_width() - 12.0) / 2.0).max(80.0);
        ui.vertical(|ui| {
            ui.set_width(half);
            let label = gettext(locale, "Username");
            if labeled_field(ui, palette, locale, &label, username, &label, false).changed() {
                changed = true;
                address_changed = true;
            }
        });
        ui.vertical(|ui| {
            ui.set_width(half);
            if address_changed {
                password.clear();
            }
            let label = gettext(locale, "Password");
            if labeled_field(ui, palette, locale, &label, password, &label, true).changed() {
                changed = true;
            }
        });
    });
    changed
}

pub fn proxy_scope_note(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    mode: crate::settings::ProxyMode,
) {
    let note = match mode {
        crate::settings::ProxyMode::Http => gettext(
            locale,
            "Proxy login applies to Web requests. Local playback uses this proxy only without a login.",
        ),
        crate::settings::ProxyMode::Socks => gettext(
            locale,
            "Spotify hostnames are resolved by the proxy. Local playback connects directly.",
        ),
        crate::settings::ProxyMode::Off | crate::settings::ProxyMode::System => return,
    };
    ui.add(
        egui::Label::new(
            egui::RichText::new(note)
                .font(theme::regular(13.0))
                .color(palette.secondary),
        )
        .wrap(),
    );
}

#[cfg(test)]
mod playing_cover_tests {
    #[test]
    fn switches_follow_theme_corners_without_changing_default_rounding() {
        let ctx = egui::Context::default();
        for chosen in [None, Some(0), Some(4), Some(255)] {
            let mut palette = Palette::light();
            palette.style.button_radius = chosen;
            palette.control_knob = Some(Color32::from_rgb(220, 20, 100));
            let mut on = true;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                switch(ui, &palette, "Themed switch", &mut on);
            });
            output.textures_delta.clear();
            let radius = chosen.unwrap_or(11).min(11);
            for (size, rounding) in [
                (vec2(40.0, 22.0), radius),
                (Vec2::splat(16.0), radius.min(8)),
            ] {
                let shape = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect)
                            if rect.rect.size() == size && rect.fill != Color32::TRANSPARENT =>
                        {
                            Some(rect)
                        }
                        _ => None,
                    })
                    .expect("switch track or thumb");
                assert_eq!(shape.corner_radius, egui::CornerRadius::same(rounding));
            }
        }
    }

    use super::*;

    #[test]
    fn submenus_fit_beside_the_parent_at_narrow_and_wide_sizes() {
        for width in [420.0_f32, 600.0, 900.0, 1280.0] {
            let bounds = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 700.0));
            for x in [8.0, (width - 236.0) / 2.0, width - 244.0] {
                let parent = Rect::from_min_size(pos2(x, 100.0), vec2(236.0, 28.0));
                let child = submenu_content_width(bounds, parent);
                assert!(child <= 220.0);
                assert!(
                    child + 24.0
                        <= (bounds.right() - parent.right()).max(parent.left() - bounds.left())
                            + 0.01
                );
            }
        }
    }

    /// The last song's cover stands in for the next one's only right after
    /// the change: not for a song without art, not after a gap, and not for
    /// good when the new cover cannot be had.
    #[test]
    fn the_last_songs_cover_stands_in_only_for_a_moment() {
        let shown = ShownCover {
            url: std::sync::Arc::from("https://i.scdn.co/image/a"),
            seen: 10.0,
        };
        let next = Some("https://i.scdn.co/image/c");
        assert_eq!(
            stand_in(Some(&shown), next, 10.5).as_deref(),
            Some("https://i.scdn.co/image/a")
        );
        assert_eq!(
            stand_in(Some(&shown), None, 10.5),
            None,
            "a song without art"
        );
        assert_eq!(
            stand_in(Some(&shown), Some("https://i.scdn.co/image/a"), 10.5),
            None
        );
        assert_eq!(
            stand_in(Some(&shown), next, 10.0 + PLAYING_COVER_HOLD),
            None,
            "too late"
        );
        assert_eq!(stand_in(None, next, 10.5), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, AppOptions};
    use crate::model::{Action, Loadable, Page};
    use crate::paths::AppDirs;
    use crate::settings::Settings;

    #[test]
    fn panel_state_wraps_and_centers_inside_a_scroll_viewport() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let body = "What the people you follow play on Spotify shows here.";
        let mut viewport = Rect::NOTHING;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(280.0, 700.0))),
                ..Default::default()
            },
            |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        viewport = ui.clip_rect();
                        panel_state(
                            ui,
                            &Palette::dark(),
                            Some(Icon::Users),
                            "No listening activity",
                            body,
                            None,
                        );
                    });
            },
        );
        let mut found = false;
        for shape in &output.shapes {
            if let egui::Shape::Text(text) = &shape.shape
                && text.galley.text() == body
            {
                found = true;
                assert!(text.galley.rows.len() >= 2);
                assert!(text.pos.y > viewport.top() + viewport.height() * 0.4);
                assert!(text.pos.y + text.galley.size().y < viewport.bottom());
                assert!(text.galley.size().x <= viewport.width());
            }
        }
        output.textures_delta.clear();
        assert!(found);
    }

    #[test]
    fn chip_arrows_share_the_chip_center_and_show_only_available_directions() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install(&ctx);
        let palette = Palette::dark();
        let id = egui::Id::new("chip-arrow-layout");
        let mut chip = Rect::NOTHING;
        let mut draw = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(240.0, 200.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(220.0);
                    chip_row(ui, id, palette.panel, |ui| {
                        for index in 0..6 {
                            chip = theme::soft_button(
                                ui,
                                &palette,
                                None,
                                &format!("Category {index}"),
                                false,
                            )
                            .rect;
                        }
                    });
                },
            );
            output.textures_delta.clear();
            (
                output.platform_output.accesskit_update.unwrap(),
                chip.center().y,
            )
        };
        let bounds = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            tree.nodes.iter().find_map(|(_, node)| {
                (node.label() == Some(label))
                    .then(|| node.bounds())
                    .flatten()
            })
        };
        draw(vec![]);
        draw(vec![]);
        let (mut tree, center) = draw(vec![]);
        assert!(bounds(&tree, "Scroll left").is_none());
        let right = bounds(&tree, "Scroll right").unwrap();
        assert!(((right.y0 + right.y1) / 2.0 - f64::from(center)).abs() < 1.0);
        for (label, opposite) in [
            ("Scroll right", "Scroll left"),
            ("Scroll left", "Scroll right"),
        ] {
            for _ in 0..12 {
                let Some(right) = bounds(&tree, label) else {
                    break;
                };
                let pos = pos2(
                    ((right.x0 + right.x1) / 2.0) as f32,
                    ((right.y0 + right.y1) / 2.0) as f32,
                );
                draw(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
                tree = draw(vec![]).0;
            }
            assert!(bounds(&tree, label).is_none());
            let opposite = bounds(&tree, opposite).unwrap();
            assert!(((opposite.y0 + opposite.y1) / 2.0 - f64::from(center)).abs() < 1.0);
        }
        assert_eq!(chip_scroll_directions(0.0, 0.0), (false, false));
        assert_eq!(chip_scroll_directions(120.0, 240.0), (true, true));
    }

    #[test]
    fn overflowing_shelves_and_chips_scroll_with_arrow_keys() {
        for (chips, caption) in [(false, false), (true, false), (false, true)] {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let palette = Palette::dark();
            let id = egui::Id::new("overflow-test");
            let mut navigation = id;
            let mut pointer = egui::Pos2::ZERO;
            for frame in 0..3 {
                let events = if frame == 2 {
                    vec![
                        egui::Event::PointerMoved(pointer),
                        egui::Event::Key {
                            key: egui::Key::ArrowRight,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ]
                } else {
                    vec![]
                };
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(240.0, 300.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(220.0);
                        navigation = if chips {
                            id.with("navigation")
                        } else {
                            ui.make_persistent_id(("overflow-test", "navigation"))
                        };
                        let contents = |ui: &mut Ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(1000.0, 40.0), Sense::hover());
                            pointer = rect.left_top() + vec2(10.0, 10.0);
                        };
                        if chips {
                            chip_row(ui, id, palette.panel, contents);
                        } else if caption {
                            caption_shelf(ui, &palette, "overflow-test", "Skin previews", contents);
                        } else {
                            shelf(ui, &palette, "overflow-test", "Shelf", contents);
                        }
                    },
                );
                output.textures_delta.clear();
            }
            let (offset, maximum) = if chips {
                ctx.data(|data| data.get_temp::<(f32, f32)>(navigation).unwrap())
            } else {
                let (offset, maximum, _) =
                    ctx.data(|data| data.get_temp::<(f32, f32, f32)>(navigation).unwrap());
                (offset, maximum)
            };
            assert!(
                offset > 0.0 && offset <= maximum,
                "chips={chips}, caption={caption}: {offset}/{maximum}"
            );
        }
    }

    #[test]
    fn a_plain_wheel_scrolls_the_settled_shelf_without_moving_the_page() {
        for (caption, lower, page_top) in [
            (false, false, 0.0),
            (false, true, 0.0),
            (true, false, 0.0),
            (true, true, 0.0),
            (false, false, 350.0),
            (false, true, 350.0),
            (true, false, 350.0),
            (true, true, 350.0),
        ] {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let palette = Palette::dark();
            let mut pointer = egui::Pos2::ZERO;
            let mut navigation = egui::Id::new("wheel-test");
            let mut vertical = 0.0;
            for frame in 0..5 {
                let events = if frame == 2 {
                    vec![
                        egui::Event::PointerMoved(pointer),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: vec2(0.0, -120.0),
                            modifiers: egui::Modifiers::NONE,
                            phase: egui::TouchPhase::Move,
                        },
                    ]
                } else if frame == 1 {
                    vec![egui::Event::PointerMoved(pointer)]
                } else {
                    vec![]
                };
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(300.0, 300.0),
                        )),
                        events,
                        time: Some(f64::from(frame) * 0.3),
                        ..Default::default()
                    },
                    |ui| {
                        let page = egui::ScrollArea::vertical()
                            .vertical_scroll_offset(page_top)
                            .show(ui, |ui| {
                                ui.allocate_space(vec2(1.0, page_top));
                                if lower {
                                    shelf(ui, &palette, "first-shelf", "First shelf", |ui| {
                                        ui.allocate_exact_size(vec2(1000.0, 40.0), Sense::hover());
                                    });
                                }
                                navigation = ui.make_persistent_id(("wheel-test", "navigation"));
                                let contents = |ui: &mut Ui| {
                                    let (rect, _) =
                                        ui.allocate_exact_size(vec2(1000.0, 40.0), Sense::hover());
                                    pointer = rect.left_top() + vec2(10.0, 10.0);
                                };
                                if caption {
                                    caption_shelf(
                                        ui,
                                        &palette,
                                        "wheel-test",
                                        "Skin previews",
                                        contents,
                                    );
                                } else {
                                    shelf(ui, &palette, "wheel-test", "Shelf", contents);
                                }
                                ui.allocate_space(vec2(1.0, 1000.0));
                            });
                        vertical = page.state.offset.y;
                    },
                );
                output.textures_delta.clear();
            }
            let (offset, _, _) =
                ctx.data(|data| data.get_temp::<(f32, f32, f32)>(navigation).unwrap());
            assert_eq!(
                vertical, page_top,
                "caption={caption}, lower={lower}, page_top={page_top}: the horizontal row owns this gesture"
            );
            assert!(offset > 0.0, "the plain wheel moves the hovered shelf");
        }
    }

    #[test]
    fn a_plain_wheel_scrolls_a_chip_row_immediately() {
        for immediate in [false, true] {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let palette = Palette::dark();
            let id = egui::Id::new("chip-wheel-test");
            let navigation = id.with("navigation");
            let mut controller = crate::autoscroll::Autoscroll::default();
            let mut pointer = egui::Pos2::ZERO;
            for frame in 0..8 {
                let events = if frame == 2 {
                    vec![
                        egui::Event::PointerMoved(pointer),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: vec2(0.0, -120.0),
                            modifiers: egui::Modifiers::NONE,
                            phase: egui::TouchPhase::Move,
                        },
                    ]
                } else {
                    vec![]
                };
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(240.0, 200.0),
                        )),
                        events,
                        time: Some(frame as f64 / 60.0),
                        focused: true,
                        ..Default::default()
                    },
                    |ui| {
                        controller.begin(&ctx, true);
                        ui.set_width(220.0);
                        let contents = |ui: &mut Ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(1000.0, 32.0), Sense::hover());
                            pointer = rect.left_top() + vec2(10.0, 10.0);
                        };
                        if immediate {
                            chip_row_immediate(ui, id, palette.panel, contents);
                        } else {
                            chip_row(ui, id, palette.panel, contents);
                        }
                        controller.finish(&ctx, true);
                    },
                );
                output.textures_delta.clear();
            }
            let (offset, _): (f32, f32) = ctx.data(|data| data.get_temp(navigation).unwrap());
            assert!(
                offset > 0.0,
                "a new wheel gesture over chips moves the row immediately"
            );
        }
    }

    #[test]
    fn a_plain_wheel_scrolls_chips_after_a_stationary_hover() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let palette = Palette::dark();
        let id = egui::Id::new("chip-wheel-test");
        let navigation = id.with("navigation");
        let mut controller = crate::autoscroll::Autoscroll::default();
        let mut pointer = egui::Pos2::ZERO;
        for frame in 0..12 {
            let events = if frame == 8 {
                vec![
                    egui::Event::PointerMoved(pointer),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0.0, -120.0),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                    },
                ]
            } else if frame == 2 {
                vec![egui::Event::PointerMoved(pointer)]
            } else {
                vec![]
            };
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(240.0, 200.0))),
                    events,
                    time: Some(frame as f64 / 10.0),
                    focused: true,
                    ..Default::default()
                },
                |ui| {
                    controller.begin(&ctx, true);
                    ui.set_width(220.0);
                    let contents = |ui: &mut Ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(1000.0, 32.0), Sense::hover());
                        pointer = rect.left_top() + vec2(10.0, 10.0);
                    };
                    chip_row(ui, id, palette.panel, contents);
                    controller.finish(&ctx, true);
                },
            );
            output.textures_delta.clear();
        }
        let (offset, maximum): (f32, f32) = ctx.data(|data| data.get_temp(navigation).unwrap());
        assert!(
            offset > 0.0 && offset <= maximum,
            "the wheel must move the row: {offset}/{maximum}"
        );
    }

    #[test]
    fn a_middle_click_scrolls_an_overflowing_chip_row_sideways() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let palette = Palette::dark();
        let id = egui::Id::new("chip-autoscroll-test");
        let navigation = id.with("navigation");
        let mut controller = crate::autoscroll::Autoscroll::default();
        let mut pointer = egui::Pos2::ZERO;
        for frame in 0..8 {
            let events = match frame {
                2 => vec![
                    egui::Event::PointerMoved(pointer),
                    egui::Event::PointerButton {
                        pos: pointer,
                        button: egui::PointerButton::Middle,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                3 => vec![egui::Event::PointerButton {
                    pos: pointer,
                    button: egui::PointerButton::Middle,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                4 | 5 => vec![egui::Event::PointerMoved(pointer + vec2(120.0, 0.0))],
                _ => vec![],
            };
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(240.0, 200.0))),
                    events,
                    time: Some(frame as f64 / 60.0),
                    focused: true,
                    ..Default::default()
                },
                |ui| {
                    controller.begin(&ctx, true);
                    ui.set_width(220.0);
                    let contents = |ui: &mut Ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(1000.0, 32.0), Sense::hover());
                        pointer = rect.left_top() + vec2(10.0, 10.0);
                    };
                    chip_row(ui, id, palette.panel, contents);
                    controller.finish(&ctx, true);
                },
            );
            output.textures_delta.clear();
        }
        let (offset, maximum): (f32, f32) = ctx.data(|data| data.get_temp(navigation).unwrap());
        assert_eq!(offset > 0.0, cfg!(any(windows, target_os = "linux")));
        assert!(offset <= maximum, "row offset: {offset}/{maximum}");
    }

    #[test]
    fn a_middle_click_scrolls_regular_and_skin_preview_shelves_sideways() {
        for caption in [false, true] {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let palette = Palette::dark();
            let mut navigation = egui::Id::NULL;
            let mut controller = crate::autoscroll::Autoscroll::default();
            let mut pointer = egui::Pos2::ZERO;
            for frame in 0..8 {
                let events = match frame {
                    2 => vec![
                        egui::Event::PointerMoved(pointer),
                        egui::Event::PointerButton {
                            pos: pointer,
                            button: egui::PointerButton::Middle,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    3 => vec![egui::Event::PointerButton {
                        pos: pointer,
                        button: egui::PointerButton::Middle,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    4 | 5 => vec![egui::Event::PointerMoved(pointer + vec2(120.0, 0.0))],
                    _ => vec![],
                };
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(240.0, 200.0),
                        )),
                        events,
                        time: Some(frame as f64 / 60.0),
                        focused: true,
                        ..Default::default()
                    },
                    |ui| {
                        controller.begin(&ctx, true);
                        ui.set_width(220.0);
                        let contents = |ui: &mut Ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(1000.0, 32.0), Sense::hover());
                            pointer = rect.left_top() + vec2(10.0, 10.0);
                        };
                        navigation = ui.make_persistent_id(("middle-shelf", "navigation"));
                        if caption {
                            caption_shelf(ui, &palette, "middle-shelf", "Skin previews", contents);
                        } else {
                            shelf(ui, &palette, "middle-shelf", "Shelf", contents);
                        }
                        controller.finish(&ctx, true);
                    },
                );
                output.textures_delta.clear();
            }
            let (offset, maximum, _): (f32, f32, f32) =
                ctx.data(|data| data.get_temp(navigation).unwrap());
            assert_eq!(offset > 0.0, cfg!(any(windows, target_os = "linux")));
            assert!(offset <= maximum, "row offset: {offset}/{maximum}");
        }
    }

    #[test]
    fn enlarged_round_artwork_has_circular_geometry_and_cropped_uvs() {
        let rect = Rect::from_min_size(pos2(20.0, 40.0), Vec2::splat(640.0));
        let uv = Rect::from_min_max(pos2(0.25, 0.0), pos2(0.75, 1.0));
        let mesh = round_cover_mesh(egui::TextureId::Managed(0), rect, uv);
        assert_eq!(mesh.indices.len(), 128 * 3);
        assert_eq!(mesh.vertices[0].pos, rect.center());
        for vertex in &mesh.vertices[1..] {
            assert!(((vertex.pos - rect.center()).length() - 320.0).abs() < 0.01);
            assert!(uv.expand(0.001).contains(vertex.uv));
        }
    }

    #[test]
    fn collection_filter_keeps_its_right_anchor_and_query_when_collapsing() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let id = egui::Id::new("collapsing-filter-test");
        let mut query = "saved query".to_string();
        let draw = |query: &mut String, time, events| {
            let mut icon = Rect::NOTHING;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 120.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        icon = collapsing_filter(ui, &Palette::dark(), Locale::English, id, query)
                            .rect;
                    });
                },
            );
            output.textures_delta.clear();
            icon
        };
        let closed = draw(&mut query, 0.0, vec![]);
        ctx.data_mut(|data| {
            data.insert_temp(id.with("expanded"), true);
            data.insert_temp(id.with("last-input"), 0.0_f64);
        });
        let opened = draw(&mut query, 1.0, vec![]);
        assert!((closed.right() - opened.right()).abs() < 0.1);
        draw(&mut query, 6.0, vec![]);
        assert!(!ctx.data_mut(|data| data.get_temp::<bool>(id.with("expanded")).unwrap()));
        assert_eq!(query, "saved query");
        ctx.data_mut(|data| {
            data.insert_temp(id.with("expanded"), true);
            data.insert_temp(id.with("last-input"), 6.0_f64);
        });
        let icon = draw(&mut query, 6.1, vec![]).center();
        draw(
            &mut query,
            6.2,
            vec![
                egui::Event::PointerMoved(icon),
                egui::Event::PointerButton {
                    pos: icon,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        draw(
            &mut query,
            6.3,
            vec![egui::Event::PointerButton {
                pos: icon,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(ctx.data_mut(|data| data.get_temp::<bool>(id.with("expanded")).unwrap()));
        assert!(query.is_empty());
    }

    #[test]
    fn share_copies_each_content_type_link_without_opening_a_submenu() {
        for kind in [
            "track",
            "album",
            "artist",
            "playlist",
            "show",
            "episode",
            "audiobook",
            "chapter",
        ] {
            let mut app = test_app();
            app.backend.set_offline(true);
            let uri = format!("spotify:{kind}:test");
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let mut draw = |events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(600.0, 300.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| share_menu(ui, &mut app, &uri, None),
                );
                output.textures_delta.clear();
                output
            };
            draw(vec![]);
            let output = draw(vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == "Share" => {
                        Some(text.pos + text.galley.rect.center().to_vec2())
                    }
                    _ => None,
                })
                .unwrap();
            draw(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            assert!(
                matches!(app.actions.as_slice(), [Action::CopyLink(value)] if value == &uri),
                "{kind}"
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn folder_picker_filters_destinations_and_emits_a_move() {
        fn texts(shape: &egui::Shape, found: &mut Vec<(String, egui::Pos2)>) {
            match shape {
                egui::Shape::Text(text) => found.push((
                    text.galley.text().to_owned(),
                    text.pos + text.galley.rect.center().to_vec2(),
                )),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts(shape, found)),
                _ => {}
            }
        }
        let mut app = test_app();
        app.backend.set_offline(true);
        app.rootlist = vec![
            crate::player::RootlistEntry::FolderStart {
                id: "jazz".into(),
                name: "Jazz Mixes".into(),
            },
            crate::player::RootlistEntry::FolderEnd,
            crate::player::RootlistEntry::FolderStart {
                id: "rock".into(),
                name: "Rock".into(),
            },
            crate::player::RootlistEntry::FolderEnd,
        ];
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut draw = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(220.0);
                    move_playlist_to_folder(ui, &mut app, "spotify:playlist:test");
                },
            );
            output.textures_delta.clear();
            let mut found = Vec::new();
            for shape in output.shapes {
                texts(&shape.shape, &mut found);
            }
            found
        };
        let click = |pos| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        draw(vec![]);
        let label = draw(vec![])
            .into_iter()
            .find(|(label, _)| label == "Move to folder")
            .unwrap()
            .1;
        draw(click(label));
        draw(vec![]);
        draw(vec![egui::Event::Text("jazz".into())]);
        let filtered = draw(vec![]);
        assert!(filtered.iter().any(|(label, _)| label == "Your Library"));
        assert!(!filtered.iter().any(|(label, _)| label == "Rock"));
        let target = filtered
            .iter()
            .find(|(label, _)| label == "Jazz Mixes")
            .unwrap()
            .1;
        draw(click(target));
        assert!(app.actions.iter().any(|action| matches!(action,
            Action::Library(crate::model::LibraryAction::MovePlaylist { uri, folder })
                if uri == "spotify:playlist:test" && folder.as_deref() == Some("jazz"))));
        app.backend.shutdown();
    }

    #[test]
    fn playlist_play_rows_hover_across_the_same_width_as_personal_options() {
        use egui::accesskit::Role;
        let mut app = test_app();
        app.backend.set_offline(true);
        let playlist = Playlist {
            id: "width".into(),
            uri: "spotify:playlist:width".into(),
            ..Default::default()
        };
        app.library.playlist_menu.insert(
            playlist.uri.clone(),
            (
                std::time::Instant::now(),
                0,
                Loadable::Loaded(crate::model::PlaylistMenuState {
                    public: Some(true),
                    published: Some(false),
                    excluded: Some(false),
                }),
            ),
        );
        for owned in [false, true] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let hover_colour = app.palette.surface_hover;
            let mut draw = |events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(600.0, 800.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        context_menu_items(
                            ui,
                            &mut app,
                            &playlist.uri,
                            "Playlist",
                            owned.then_some(&playlist),
                        )
                    },
                );
                output.textures_delta.clear();
                output
            };
            let output = draw(vec![]);
            let tree = output.platform_output.accesskit_update.as_ref().unwrap();
            let bounds = |label| {
                tree.nodes
                    .iter()
                    .find_map(|(_, node)| {
                        (node.role() == Role::Button && node.label() == Some(label))
                            .then(|| node.bounds())
                            .flatten()
                    })
                    .expect("playlist menu row")
            };
            let later = bounds("Add to profile");
            for label in ["Play", "Shuffle play"] {
                let row = bounds(label);
                assert_eq!(
                    (row.x0, row.x1),
                    (later.x0, later.x1),
                    "{label}, owned={owned}"
                );
            }
            let shuffle = bounds("Shuffle play");
            let pointer = pos2(
                ((shuffle.x0 + shuffle.x1) / 2.0) as f32,
                ((shuffle.y0 + shuffle.y1) / 2.0) as f32,
            );
            let hovered = draw(vec![egui::Event::PointerMoved(pointer)]);
            let highlight = hovered
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.fill == hover_colour && rect.rect.contains(pointer) =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .expect("shuffle hover background");
            assert_eq!(highlight.width(), (later.x1 - later.x0) as f32);
        }
        app.backend.shutdown();
    }

    #[test]
    fn playlist_page_menu_omits_duplicate_playback_actions() {
        let mut app = test_app();
        app.backend.set_offline(true);
        for full_context in [false, true] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                if full_context {
                    context_menu_items(ui, &mut app, "spotify:playlist:menu", "Playlist", None);
                } else {
                    context_management_items(
                        ui,
                        &mut app,
                        "spotify:playlist:menu",
                        "Playlist",
                        None,
                    );
                }
            });
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.unwrap();
            for label in ["Play", "Shuffle play"] {
                assert_eq!(
                    tree.nodes
                        .iter()
                        .any(|(_, node)| node.label() == Some(label)),
                    full_context
                );
            }
            assert!(
                tree.nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Share"))
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn owned_playlist_menu_shows_only_the_opposite_of_each_known_state() {
        fn texts(shape: &egui::Shape, labels: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(text) => labels.push(text.galley.text().to_owned()),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts(shape, labels)),
                _ => {}
            }
        }
        let mut app = test_app();
        app.backend.set_offline(true);
        let playlist = Playlist {
            id: "menu".into(),
            uri: "spotify:playlist:menu".into(),
            ..Default::default()
        };
        for (enabled, owned) in [(true, true), (false, true), (true, false), (false, false)] {
            app.library.playlist_menu.insert(
                playlist.uri.clone(),
                (
                    std::time::Instant::now(),
                    0,
                    Loadable::Loaded(crate::model::PlaylistMenuState {
                        public: Some(enabled),
                        published: Some(enabled),
                        excluded: Some(enabled),
                    }),
                ),
            );
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 700.0))),
                    ..Default::default()
                },
                |ui| {
                    if owned {
                        owned_playlist_items(ui, &mut app, &playlist);
                    } else {
                        context_menu_items(ui, &mut app, &playlist.uri, &playlist.name, None);
                    }
                },
            );
            output.textures_delta.clear();
            let mut labels = Vec::new();
            for shape in output.shapes {
                texts(&shape.shape, &mut labels);
            }
            for (on, off) in [
                ("Make private", "Make public"),
                ("Remove from profile", "Add to profile"),
                (
                    "Include in your taste profile",
                    "Exclude from your taste profile",
                ),
            ] {
                if !owned && on == "Make private" {
                    assert!(!labels.iter().any(|label| label == on || label == off));
                    continue;
                }
                assert!(
                    labels
                        .iter()
                        .any(|label| label == if enabled { on } else { off })
                );
                assert!(
                    !labels
                        .iter()
                        .any(|label| label == if enabled { off } else { on })
                );
            }
            assert!(!labels.iter().any(|label| {
                ["Visibility", "Profile", "Taste profile", "Copy link"].contains(&label.as_str())
            }));
        }
        app.backend.shutdown();
    }

    #[test]
    fn pinned_table_header_uses_page_colour_and_centres_its_separator() {
        let glass = theme::Modes::parse(include_str!("../../assets/themes/Glassy.theme")).unwrap();
        for palette in [Palette::dark(), Palette::light(), glass.dark.unwrap(), {
            let mut light = Palette::light();
            light.window = light.window.linear_multiply(0.75);
            light
        }] {
            for width in [600.0, 1200.0] {
                let ctx = egui::Context::default();
                theme::install(&ctx);
                let clip = Rect::from_min_max(pos2(20.0, 0.0), pos2(width - 20.0, 300.0));
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(width, 300.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(width + 100.0);
                        ui.set_clip_rect(clip);
                        ctx.data_mut(|data| {
                            data.insert_temp(egui::Id::new("collection-sticky-top"), 80.0_f32)
                        });
                        table_header(
                            ui,
                            &palette,
                            Locale::English,
                            true,
                            true,
                            true,
                            false,
                            true,
                            None,
                        );
                        assert!(
                            ui.clip_rect().top() >= 114.0,
                            "scrolling rows are clipped below the pinned header"
                        );
                    },
                );
                output.textures_delta.clear();
                assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                    egui::Shape::Rect(rect) if rect.fill == palette.sticky_background() && rect.rect.height() == 34.0
                )));
                let separator = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::LineSegment { points, stroke }
                            if stroke.color == palette.outline && points[0].y == points[1].y =>
                        {
                            Some(points)
                        }
                        _ => None,
                    })
                    .unwrap();
                assert!(((separator[0].x + separator[1].x) / 2.0 - clip.center().x).abs() < 0.1);
            }
        }
    }

    #[test]
    fn metadata_columns_resize_and_blend_attribution_uses_the_date_slot() {
        let (album, date, adder, _) = metadata_widths(1000.0, true, true, false, false);
        let (wide_album, _, _, _) = metadata_widths(1600.0, true, true, false, false);
        assert!(wide_album > album);
        assert_eq!((date, adder), (120.0, 0.0));
        let (_, date, adder, _) = metadata_widths(1000.0, true, false, true, false);
        assert_eq!((date, adder), (0.0, 130.0));
        assert_eq!(
            metadata_widths(500.0, true, true, true, false),
            (0.0, 0.0, 0.0, 0.0)
        );
    }

    #[test]
    fn missing_dates_keep_the_same_column_widths() {
        let item = PlayableItem::Track(crate::api::models::Track::default());
        let context = RowContext::Uris(std::sync::Arc::from([]));
        let mut row = TrackRow {
            index: 0,
            number: None,
            item: &item,
            context: &context,
            show_cover: true,
            show_album: true,
            added_at: None,
            show_added: true,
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
        };
        let missing = columns(1000.0, &row);
        row.added_at = Some("2026-11-12");
        let dated = columns(1000.0, &row);
        assert_eq!(missing.added, 120.0);
        assert_eq!(missing.added, dated.added);
        assert_eq!(missing.album, dated.album);
    }

    #[test]
    fn editing_a_proxy_endpoint_clears_its_password_but_password_entry_is_preserved() {
        for label in ["Host", "Port", "Username", "Password"] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut fields = [
                "127.0.0.1".to_string(),
                "8080".into(),
                "dummy-user".into(),
                "dummy-password".into(),
            ];
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(600.0, 400.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let [host, port, username, password] = &mut fields;
                        proxy_manual_form(
                            ui,
                            &Palette::dark(),
                            Locale::English,
                            host,
                            port,
                            username,
                            password,
                        );
                    },
                );
                output.textures_delta.clear();
                output
            };
            let tree = frame(vec![]).platform_output.accesskit_update.unwrap();
            let target = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some(label)
                        && matches!(
                            node.role(),
                            egui::accesskit::Role::TextInput | egui::accesskit::Role::PasswordInput
                        )
                })
                .expect("labeled proxy field")
                .0;
            frame(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    target_tree: egui::accesskit::TreeId::ROOT,
                    target_node: target,
                    action: egui::accesskit::Action::Focus,
                    data: None,
                },
            )]);
            frame(vec![egui::Event::Text("x".into())]);
            if label == "Password" {
                assert!(fields[3].contains("dummy-password"));
                assert!(fields[3].contains('x'));
            } else {
                assert!(
                    fields[3].is_empty(),
                    "{label} must clear the previous endpoint's password"
                );
            }
        }
    }

    struct TextMenu {
        ctx: egui::Context,
        text: String,
        multiline: bool,
        response: Option<egui::Response>,
    }

    impl TextMenu {
        fn new(multiline: bool) -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut menu = Self {
                ctx,
                text: "Björk 音楽".into(),
                multiline,
                response: None,
            };
            menu.frame(vec![]);
            menu
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
            let mut output = self.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    self.response = Some(if self.multiline {
                        text_edit(
                            ui,
                            Locale::English,
                            egui::TextEdit::multiline(&mut self.text).id_source("edit"),
                        )
                    } else {
                        search_field(
                            ui,
                            &Palette::dark(),
                            Locale::English,
                            egui::Id::new("edit"),
                            &mut self.text,
                            "Search",
                            300.0,
                        )
                    });
                },
            );
            output.textures_delta.clear();
            output
        }

        fn select(&mut self, start: usize, end: usize) {
            self.response.as_ref().unwrap().request_focus();
            self.frame(vec![]);
            let response = self.response.as_ref().unwrap();
            let mut state = egui::TextEdit::load_state(&self.ctx, response.id).unwrap();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(start),
                    egui::text::CCursor::new(end),
                )));
            state.store(&self.ctx, response.id);
            response.request_focus();
            self.frame(vec![]);
        }

        fn open(&mut self) -> egui::accesskit::TreeUpdate {
            let pos = self.response.as_ref().unwrap().rect.center();
            self.frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            self.frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }]);
            self.frame(vec![]).platform_output.accesskit_update.unwrap()
        }

        fn choose(&mut self, label: &str) -> egui::FullOutput {
            let tree = self.open();
            let (target, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .expect(label);
            assert!(!node.is_disabled(), "{label} is disabled");
            self.frame(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    target_tree: egui::accesskit::TreeId::ROOT,
                    target_node: *target,
                    action: egui::accesskit::Action::Click,
                    data: None,
                },
            )])
        }
    }

    #[test]
    fn text_menu_preserves_selection_and_uses_native_clipboard_events() {
        for multiline in [false, true] {
            let mut menu = TextMenu::new(multiline);
            menu.select(6, 8);
            let output = menu.choose("Copy");
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::RequestCopy)
            );
            // The native integration delivers these events after reading the
            // clipboard. Keep tests independent of the user's real clipboard.
            let output = menu.frame(vec![egui::Event::Copy]);
            assert!(
                output
                    .platform_output
                    .commands
                    .contains(&egui::OutputCommand::CopyText("音楽".into()))
            );
            assert_eq!(menu.text, "Björk 音楽");

            let output = menu.choose("Cut");
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::RequestCut)
            );
            menu.frame(vec![egui::Event::Cut]);
            assert_eq!(menu.text, "Björk ");
            assert!(menu.response.as_ref().unwrap().changed());

            menu.frame(vec![egui::Event::Key {
                key: egui::Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }]);
            assert_eq!(menu.text, "Björk 音楽", "menu edits keep keyboard undo");

            menu.select(0, 5);
            let output = menu.choose("Paste");
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::RequestPaste)
            );
            menu.frame(vec![egui::Event::Paste("新しい".into())]);
            assert_eq!(menu.text, "新しい 音楽");
            assert!(menu.response.as_ref().unwrap().changed());

            menu.choose("Select all");
            menu.frame(vec![egui::Event::Text("replacement".into())]);
            assert_eq!(menu.text, "replacement");
            assert!(menu.response.as_ref().unwrap().has_focus());
        }
    }

    #[test]
    fn text_menu_disables_cut_and_copy_without_a_selection() {
        let mut menu = TextMenu::new(false);
        menu.select(2, 2);
        let tree = menu.open();
        for label in ["Cut", "Copy"] {
            let (_, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap();
            assert!(node.is_disabled(), "{label} needs a selection");
        }
    }

    /// The clear button sits on the search pill's midline. The button
    /// allocates its glyph plus [`theme::ICON_BUTTON_PAD`] on every side,
    /// so the box handed to it must be that wide: in a tighter one egui
    /// clamps the centered layout to the box's top edge and the glyph
    /// lands below the midline.
    #[test]
    fn the_clear_button_sits_on_the_search_pill_midline() {
        use egui::accesskit::Role;
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install(&ctx);
        let mut text = "michael".to_string();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                search_field(
                    ui,
                    &Palette::dark(),
                    Locale::English,
                    egui::Id::new("clear-midline"),
                    &mut text,
                    "Search",
                    300.0,
                );
            },
        );
        output.textures_delta.clear();
        let tree = output
            .platform_output
            .accesskit_update
            .expect("screen-reader tree");
        let midline = |label: &str, role: Role| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label) && node.role() == role)
                .unwrap_or_else(|| panic!("missing {label:?} {role:?}"))
                .1
                .bounds()
                .expect("bounds");
            (bounds.y0 + bounds.y1) / 2.0
        };
        let field = midline("Search", Role::TextInput);
        let clear = midline("Clear", Role::Button);
        assert!(
            (field - clear).abs() < 0.6,
            "the clear button must sit on the search pill's midline: got {clear}, expected {field}"
        );
    }

    fn test_app() -> App {
        let root = std::env::temp_dir().join(format!(
            "spotifast-virtual-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        App::new(
            &crate::backend::Waker::default(),
            AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        )
    }

    fn run_on(
        ctx: &egui::Context,
        size: Vec2,
        clip: Rect,
        events: Vec<egui::Event>,
        mut f: impl FnMut(&mut Ui),
    ) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            ui.set_clip_rect(clip);
            f(ui);
        });
        output.textures_delta.clear();
    }

    #[test]
    fn thin_slider_responds_on_press_and_commits_without_movement() {
        for enabled in [true, false] {
            let ctx = egui::Context::default();
            let id = egui::Id::new("press-slider");
            let size = vec2(300.0, 100.0);
            let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
            let frame = |events| {
                let mut event = SliderEvent::None;
                run_on(&ctx, size, clip, events, |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        event =
                            thin_slider(ui, &Palette::dark(), id, "Volume", 0.2, 100.0, Some(0.05));
                    });
                });
                event
            };
            frame(Vec::new());
            let rect = ctx.read_response(id).unwrap().rect;
            let pos = pos2(rect.left() + rect.width() * 0.75, rect.center().y);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let pressed = frame(vec![egui::Event::PointerMoved(pos), button(true)]);
            if enabled {
                assert!(
                    matches!(pressed, SliderEvent::Dragging(v) if (v - 0.75).abs() < 0.001),
                    "the initial press must preview volume without any mouse movement"
                );
            } else {
                assert!(matches!(pressed, SliderEvent::None));
            }
            let released = frame(vec![button(false)]);
            if enabled {
                assert!(matches!(released, SliderEvent::Committed(v) if (v - 0.75).abs() < 0.001));
                assert!(ctx.data(|data| data.get_temp::<f32>(id)).is_none());
                // A quick click can arrive entirely within one frame.
                let clicked = frame(vec![button(true), button(false)]);
                assert!(matches!(clicked, SliderEvent::Committed(v) if (v - 0.75).abs() < 0.001));
            } else {
                assert!(matches!(released, SliderEvent::None));
            }
        }
    }
    fn run(size: Vec2, clip: Rect, events: Vec<egui::Event>, f: impl FnMut(&mut Ui)) {
        run_on(&egui::Context::default(), size, clip, events, f);
    }

    #[test]
    fn virtual_rows_only_build_visible_indices() {
        let mut painted = Vec::new();
        let size = vec2(400.0, 240.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 10_000, 40.0, |_, index| painted.push(index));
        });
        assert!(
            painted.len() < 20,
            "a long list must not build every row: {} painted",
            painted.len()
        );
        assert!(!painted.is_empty());
        assert_eq!(painted[0], 0);
        assert!(
            painted.windows(2).all(|pair| pair[1] == pair[0] + 1),
            "visible indices must be consecutive"
        );
    }

    #[test]
    fn virtual_rows_keep_full_height_when_scrolled() {
        let mut painted = Vec::new();
        let mut span = 0.0;
        let size = vec2(400.0, 800.0);
        let clip = Rect::from_min_max(pos2(0.0, 400.0), pos2(400.0, 600.0));
        run(size, clip, Vec::new(), |ui| {
            let start = ui.cursor().top();
            virtual_rows(ui, 10_000, 40.0, |ui, index| {
                painted.push(index);
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            });
            span = ui.cursor().top() - start;
        });
        assert!(
            (span - 10_000.0 * 40.0).abs() < 1.0,
            "scroll height must match the full list, got {span}"
        );
        assert!(
            painted.first().copied().unwrap_or(0) >= 8,
            "rows above the clip must be skipped: {painted:?}"
        );
        assert!(
            painted.last().copied().unwrap_or(0) < 20,
            "rows below the clip must be skipped: {painted:?}"
        );
        assert!(painted.len() < 20);
    }

    #[test]
    fn a_click_on_a_visible_virtual_row_still_fires() {
        let ctx = egui::Context::default();
        let size = vec2(400.0, 240.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        let mut row0 = Rect::NOTHING;
        run_on(&ctx, size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 500, 40.0, |ui, index| {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                if index == 0 {
                    row0 = rect;
                }
            });
        });
        let pos = row0.center();
        let mut clicked = None;
        let events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        run_on(&ctx, size, clip, events, |ui| {
            virtual_rows(ui, 500, 40.0, |ui, index| {
                let (_, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                if response.clicked() {
                    clicked = Some(index);
                }
            });
        });
        assert_eq!(clicked, Some(0));
    }

    #[test]
    fn load_more_asks_when_the_list_end_is_near() {
        let mut app = test_app();
        let size = vec2(400.0, 800.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 5, 40.0, |ui, _| {
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            });
            load_more_when_near_end(ui, &mut app, Page::Albums, true);
        });
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::LoadMore(Page::Albums))),
            "a short list must request the next page: {:?}",
            app.actions
        );
    }

    #[test]
    fn load_more_waits_until_a_long_list_is_near_the_end() {
        let mut app = test_app();
        let size = vec2(400.0, 200.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 10_000, 40.0, |_, _| {});
            load_more_when_near_end(ui, &mut app, Page::Albums, true);
        });
        assert!(
            app.actions.is_empty(),
            "the top of a long list must not page: {:?}",
            app.actions
        );

        run(
            size,
            Rect::from_min_max(pos2(0.0, 399_200.0), pos2(400.0, 400_000.0)),
            Vec::new(),
            |ui| {
                virtual_rows(ui, 10_000, 40.0, |_, _| {});
                load_more_when_near_end(ui, &mut app, Page::Albums, true);
            },
        );
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::LoadMore(Page::Albums))),
            "scrolling near the end must page: {:?}",
            app.actions
        );
    }

    #[test]
    fn virtual_rows_keep_the_gap_a_for_loop_would() {
        let size = vec2(400.0, 800.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        let mut loop_span = 0.0;
        let mut virt_span = 0.0;
        run(size, clip, Vec::new(), |ui| {
            let start = ui.cursor().top();
            for _ in 0..8 {
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            }
            loop_span = ui.cursor().top() - start;
        });
        run(size, clip, Vec::new(), |ui| {
            let start = ui.cursor().top();
            let gap = ui.spacing().item_spacing.y;
            virtual_rows(ui, 8, 40.0 + gap, |ui, _| {
                let width = ui.available_width();
                ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
                ui.allocate_space(vec2(width, gap));
            });
            virt_span = ui.cursor().top() - start;
        });
        assert!(
            loop_span > 8.0 * 40.0,
            "a for-loop keeps item spacing: {loop_span}"
        );
        assert!(
            (loop_span - virt_span).abs() < 1.0,
            "playing-next style virtual rows must keep that spacing: loop={loop_span} virtual={virt_span}"
        );
    }

    #[test]
    fn virtual_wrapped_cards_keep_widget_ids_when_the_first_row_changes() {
        use std::collections::HashMap;
        let ctx = egui::Context::default();
        theme::set_interface_font(&ctx, None);
        let size = vec2(400.0, 800.0);
        let mut top_ids = HashMap::new();
        run_on(
            &ctx,
            size,
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 220.0)),
            Vec::new(),
            |ui| {
                virtual_wrapped_cards(ui, 40, |ui, index, _| {
                    let response = ui.button(format!("Card {index}"));
                    top_ids.insert(index, response.id);
                });
            },
        );
        let mut scrolled_ids = HashMap::new();
        run_on(
            &ctx,
            size,
            Rect::from_min_max(pos2(0.0, 400.0), pos2(400.0, 620.0)),
            Vec::new(),
            |ui| {
                virtual_wrapped_cards(ui, 40, |ui, index, _| {
                    let response = ui.button(format!("Card {index}"));
                    scrolled_ids.insert(index, response.id);
                });
            },
        );
        let shared = top_ids
            .keys()
            .find(|index| scrolled_ids.contains_key(index))
            .copied()
            .expect("a card must remain built after the first visible row changes");
        assert_eq!(
            top_ids[&shared], scrolled_ids[&shared],
            "card {shared} must keep its widget id when earlier rows leave the clip"
        );
    }

    #[test]
    fn virtual_wrapped_cards_fill_the_row_at_different_widths() {
        for width in [140.0, 400.0, 960.0] {
            let size = vec2(width, 300.0);
            let ctx = egui::Context::default();
            theme::set_interface_font(&ctx, None);
            run_on(
                &ctx,
                size,
                Rect::from_min_size(pos2(0.0, 0.0), size),
                Vec::new(),
                |ui| {
                    let right = ui.max_rect().right();
                    let mut first_row = Vec::new();
                    virtual_wrapped_cards(ui, 20, |ui, _, width| {
                        let (rect, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
                        if first_row
                            .first()
                            .is_none_or(|first: &Rect| first.top() == rect.top())
                        {
                            first_row.push(rect);
                        }
                    });
                    let unused = right - first_row.last().unwrap().right();
                    assert!(
                        (0.0..first_row.len() as f32).contains(&unused),
                        "{width}: {unused}"
                    );
                },
            );
        }
    }

    #[test]
    fn virtual_wrapped_cards_only_build_visible_rows() {
        let mut painted = Vec::new();
        let size = vec2(400.0, 220.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        let ctx = egui::Context::default();
        theme::set_interface_font(&ctx, None);
        run_on(&ctx, size, clip, Vec::new(), |ui| {
            virtual_wrapped_cards(ui, 200, |_, index, _| painted.push(index));
        });
        assert!(
            painted.len() < 40,
            "a long grid must not build every card: {} painted",
            painted.len()
        );
        assert!(!painted.is_empty());
        assert_eq!(painted[0], 0);
    }

    fn song(uri: &str) -> PlayableItem {
        PlayableItem::Track(Track {
            uri: uri.to_string(),
            ..Default::default()
        })
    }

    #[test]
    fn track_row_selection_preserves_transparency_and_focus_without_an_outline() {
        for mut palette in [Palette::dark(), Palette::light()] {
            // A vivid custom accent must not tint a selected row either.
            palette.accent = Color32::from_rgb(255, 0, 90);
            for (picked, focused) in [(true, false), (true, true), (false, true)] {
                let mut app = test_app();
                app.backend.shutdown();
                app.palette = palette;
                let ctx = egui::Context::default();
                theme::install(&ctx);
                theme::apply(&ctx, &palette);
                let item = song("spotify:track:selected");
                let context = RowContext::Queue;
                let mut rect = Rect::NOTHING;
                let mut id = egui::Id::NULL;
                let mut draw = || {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                egui::Pos2::ZERO,
                                vec2(760.0, 520.0),
                            )),
                            events: vec![egui::Event::PointerGone],
                            ..Default::default()
                        },
                        |ui| {
                            let (response, _) = track_row_response(
                                ui,
                                &mut app,
                                TrackRow {
                                    index: 0,
                                    number: Some(1),
                                    item: &item,
                                    context: &context,
                                    show_cover: false,
                                    show_album: false,
                                    added_at: None,
                                    show_added: false,
                                    added_by: None,
                                    show_added_by: false,
                                    show_plays: false,
                                    compact: false,
                                    thin: false,
                                    shift: 0.0,
                                    picked,
                                    picked_songs: &[],
                                    picked_positions: &[],
                                    position: None,
                                },
                            );
                            rect = response.rect;
                            id = response.id;
                            if focused {
                                response.request_focus();
                            }
                        },
                    );
                    output.textures_delta.clear();
                    output
                };
                draw();
                let output = draw();
                let fills: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::epaint::Shape::Rect(shape) if shape.rect == rect => Some(shape.fill),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    fills,
                    [if picked {
                        palette
                            .secondary
                            .gamma_multiply(if focused { 0.30 } else { 0.20 })
                    } else {
                        palette
                            .surface_hover
                            .gamma_multiply(if palette.dark { 0.7 } else { 1.0 })
                    }]
                );
                if focused {
                    assert!(ctx.memory(|memory| memory.has_focus(id)));
                }
                assert!(
                    output.shapes.iter().all(|shape| match &shape.shape {
                        egui::epaint::Shape::Rect(shape)
                            if shape.rect == rect || shape.rect == rect.expand(2.0) =>
                        {
                            shape.stroke == Stroke::NONE
                                && (shape.rect != rect
                                    || shape.corner_radius == CornerRadius::same(6))
                        }
                        _ => true,
                    }),
                    "row selection and focus must not add a border or change the row shape"
                );
                assert_eq!(rect.height(), theme::ROW_HEIGHT);
                assert!(app.actions.is_empty());
            }
        }
    }

    #[test]
    fn dragging_a_picked_row_carries_the_whole_selection() {
        let first = song("spotify:track:first");
        let second = song("spotify:track:second");
        let dragged = dragged_items(&second, true, &[first.clone(), second.clone()]);
        assert_eq!(
            dragged.iter().map(PlayableItem::uri).collect::<Vec<_>>(),
            [first.uri(), second.uri()],
            "the sidebar receives every selected row in table order"
        );
    }

    #[test]
    fn dragging_multiple_songs_labels_the_first_and_the_rest() {
        let track = DragTrack {
            title: "Fitraten (VDJ Fly LoFi)".into(),
            image: None,
            items: vec![
                PlayableItem::Track(Track {
                    name: "Kora Panna".into(),
                    ..Default::default()
                }),
                PlayableItem::Track(Track {
                    name: "Fitraten (VDJ Fly LoFi)".into(),
                    ..Default::default()
                }),
            ],
            from: None,
            source_playlist: None,
        };
        assert_eq!(drag_label(Locale::English, &track), "Kora Panna + 1 more");
    }

    #[test]
    fn menu_submenu_registers_focus_and_opens_from_keyboard() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let palette = Palette::dark();
        let mut child_rendered = false;
        let mut target_id = None;

        // Frame 1: secondary click to open context menu
        let input1 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
            events: vec![egui::Event::PointerButton {
                pos: pos2(50.0, 50.0),
                button: egui::PointerButton::Secondary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut output1 = ctx.run_ui(input1, |ui| {
            let res = ui.allocate_response(vec2(100.0, 100.0), Sense::click());
            egui::Popup::menu(&res).open(true).show(|ui| {
                let prev_id = ui.next_auto_id();
                target_id = Some(prev_id);
                menu_submenu(ui, &palette, None, "Submenu", |ui| {
                    child_rendered = true;
                    ui.label("Child content");
                });
            });
        });
        output1.textures_delta.clear();

        let target_id = target_id.expect("context menu must be opened and render submenu button");
        assert!(!child_rendered, "submenu child must be closed initially");

        // Request keyboard focus onto the submenu button
        ctx.memory_mut(|mem| mem.request_focus(target_id));

        // Frame 2: trigger activation via Space key
        let input2 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
            events: vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut output2 = ctx.run_ui(input2, |ui| {
            let res = ui.allocate_response(vec2(100.0, 100.0), Sense::click());
            egui::Popup::menu(&res).open(true).show(|ui| {
                menu_submenu(ui, &palette, None, "Submenu", |ui| {
                    child_rendered = true;
                    ui.label("Child content");
                });
            });
        });
        output2.textures_delta.clear();

        assert!(
            child_rendered,
            "menu_submenu must open child contents when Space is pressed while focused"
        );

        // Frame 3: toggle closed with Space, then reopen with Enter
        let input3 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
            events: vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        child_rendered = false;
        let mut output3 = ctx.run_ui(input3, |ui| {
            let res = ui.allocate_response(vec2(100.0, 100.0), Sense::click());
            egui::Popup::menu(&res).open(true).show(|ui| {
                menu_submenu(ui, &palette, None, "Submenu", |ui| {
                    child_rendered = true;
                    ui.label("Child content");
                });
            });
        });
        output3.textures_delta.clear();
        assert!(
            !child_rendered,
            "menu_submenu must close child contents when Space is pressed again"
        );

        // Frame 4: reopen with Enter
        let input4 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
            events: vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        child_rendered = false;
        let mut output4 = ctx.run_ui(input4, |ui| {
            let res = ui.allocate_response(vec2(100.0, 100.0), Sense::click());
            egui::Popup::menu(&res).open(true).show(|ui| {
                menu_submenu(ui, &palette, None, "Submenu", |ui| {
                    child_rendered = true;
                    ui.label("Child content");
                });
            });
        });
        output4.textures_delta.clear();
        assert!(
            child_rendered,
            "menu_submenu must open child contents when Enter is pressed while focused"
        );
    }

    /// Draws a settings row in a window `width` points wide with a control
    /// `control_width` points wide; returns the description's and the
    /// control's bounds.
    fn setting_row_bounds(
        width: f32,
        control_width: f32,
    ) -> (egui::accesskit::Rect, egui::accesskit::Rect) {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        // Long enough to wrap, as a translation of a short English line can be.
        let description = "Höhere Bitraten verbrauchen mehr Daten und Cache-Speicher, \
            besonders unterwegs, und brauchen länger, bis die Wiedergabe beginnt, wenn die \
            Verbindung langsam ist.";
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 600.0),
                )),
                ..Default::default()
            },
            |ui| {
                super::setting_row_sized(
                    ui,
                    &palette,
                    "Audioqualität",
                    description,
                    control_width,
                    |ui| {
                        let _ = ui.add_sized(
                            [control_width.max(40.0), 28.0],
                            egui::Button::new("The control"),
                        );
                    },
                );
            },
        );
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        let bounds = |label: &str| {
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    [node.label(), node.value()]
                        .into_iter()
                        .flatten()
                        .any(|text| text.starts_with(label))
                })
                .and_then(|(_, node)| node.bounds())
                .unwrap_or_else(|| panic!("{label} is drawn"))
        };
        (bounds("Höhere Bitraten"), bounds("The control"))
    }

    /// A settings row whose control is wider than the usual 260 points,
    /// like the audio quality choices, wraps its description before the
    /// control instead of running underneath it.
    #[test]
    fn a_setting_row_wraps_its_description_before_a_wide_control() {
        let (text, control) = setting_row_bounds(1000.0, 600.0);
        assert!(
            text.x1 <= control.x0,
            "the description ends at {} but the control starts at {}",
            text.x1,
            control.x0
        );
    }

    /// #574: in a narrow window a wide control leaves no room beside it,
    /// so it goes below the text rather than squeezing the text into a
    /// column one letter wide.
    #[test]
    fn a_setting_row_puts_a_control_that_leaves_no_room_below_its_text() {
        let (text, control) = setting_row_bounds(560.0, 600.0);
        assert!(
            text.width() >= super::SETTING_TEXT_MIN_WIDTH as f64,
            "the description is only {} points wide",
            text.width()
        );
        assert!(
            control.y0 >= text.y1,
            "the control starts at {} but the description ends at {}",
            control.y0,
            text.y1
        );
    }

    /// Ordinary controls stay beside the text while it has room, as they
    /// always did; only a window too narrow for both moves them below.
    #[test]
    fn an_ordinary_setting_row_keeps_its_control_beside_the_text() {
        let (below, beside) = setting_row_bounds(380.0, 0.0);
        assert!(
            beside.y0 >= below.y1,
            "a window too narrow for both puts the control below: {below:?} {beside:?}"
        );
        let (text, control) = setting_row_bounds(460.0, 0.0);
        // Stacked, the description would run under the control's column.
        assert!(
            text.x1 <= control.x0,
            "the control moved: description {text:?}, control {control:?}"
        );
    }

    /// Covers are painted well below their pixel size, so they are sampled
    /// through mipmaps: without them a 640 pixel cover on a 148 point card
    /// shows stair-stepped edges and grain.
    #[test]
    fn covers_are_uploaded_with_mipmaps() {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(64, 64, image::Rgb([20, 30, 40]))
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        let uri = "bytes://mipmapped-cover.png";
        ctx.include_bytes(uri, encoded.into_inner());
        let palette = theme::Palette::dark();
        let started = std::time::Instant::now();
        while !ctx
            .tex_manager()
            .read()
            .allocated()
            .any(|(_, meta)| meta.name == uri)
        {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(10),
                "the cover never loaded"
            );
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(148.0, 148.0));
                paint_cover(ui, &palette, Some(uri), rect, 6.0, Icon::Disc, None);
            });
            output.textures_delta.clear();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let manager = ctx.tex_manager();
        let manager = manager.read();
        let (_, meta) = manager
            .allocated()
            .find(|(_, meta)| meta.name == uri)
            .unwrap();
        assert_eq!(meta.options, crate::images::COVER_TEXTURE);
        assert_eq!(meta.options.mipmap_mode, Some(egui::TextureFilter::Linear));
    }
}
