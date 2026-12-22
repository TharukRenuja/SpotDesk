//! The playback queue, as a page or as a side panel.

use std::sync::Arc;

use egui::{Align, Frame, Layout, Margin, Rect, UiBuilder};

use crate::api::models::{PlayableItem, Queue};
use crate::app::App;
use crate::i18n::{Locale, gettext};
use crate::model::{Action, DragTrack, Loadable, QueueTab, RowContext};
use crate::player::RepeatMode;
use crate::theme::{self, Icon};

use super::widgets::{self, TrackRow};

fn panel_palette(app: &App) -> crate::theme::Palette {
    app.palette
}

fn tabs(
    ui: &mut egui::Ui,
    palette: &crate::theme::Palette,
    locale: Locale,
    current: QueueTab,
) -> Option<QueueTab> {
    ui.scope_builder(
        egui::UiBuilder::new().id(ui.id().with("queue-tabs")),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                if theme::soft_button(
                    ui,
                    palette,
                    None,
                    &gettext(locale, "Queue"),
                    current == QueueTab::Queue,
                )
                .clicked()
                    && current != QueueTab::Queue
                {
                    return Some(QueueTab::Queue);
                }
                if theme::soft_button_outline(
                    ui,
                    palette,
                    &gettext(locale, "Recent"),
                    current == QueueTab::Recents,
                )
                .clicked()
                    && current != QueueTab::Recents
                {
                    return Some(QueueTab::Recents);
                }
                None
            })
            .inner
        },
    )
    .inner
}

pub fn page(app: &mut App, ui: &mut egui::Ui) {
    let palette = panel_palette(app);
    ui.add_space(8.0);
    // The queue refreshes on track changes, additions, and while visible.
    let offer_save = !app.playback_restoring && !app.queue_playlist_uris().is_empty();
    ui.horizontal(|ui| {
        theme::text(
            ui,
            gettext(app.locale, "Queue"),
            theme::bold(28.0),
            palette.text,
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if save_button(ui, &palette, offer_save, app.locale) {
                app.actions.push(Action::SaveQueueAsPlaylist);
            }
        });
    });
    ui.add_space(12.0);
    contents(app, ui, false);
}

pub fn side_panel(app: &mut App, ui: &mut egui::Ui) {
    let palette = panel_palette(app);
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
    let open = app.show_queue_panel;
    let response = super::animated_panel(ui, panel, super::RIGHT_PANEL_ID, open, |ui| {
        let window_controls = super::window_controls_reservation(
            ui.ctx(),
            app.show_queue_panel,
            app.show_lyrics_panel,
            ui.available_width(),
        );
        ui.add_space(window_controls.queue_top);
        // Measure buttons first and give the remaining width to the chips.
        // Without `shrink_left`, wrapped chips can overlap the close button.
        let tab = app.queue_tab;
        let offer_save = !app.playback_restoring
            && tab == QueueTab::Queue
            && !app.queue_playlist_uris().is_empty();
        let mut picked = None;
        let mut close = false;
        let mut save = false;
        egui::Sides::new().shrink_left().show(
            ui,
            |ui| {
                ui.add_space(4.0);
                picked = tabs(ui, &palette, app.locale, tab);
            },
            |ui| {
                close = theme::icon_button(
                    ui,
                    Icon::X,
                    18.0,
                    palette.secondary,
                    palette.text,
                    &gettext(app.locale, "Close"),
                )
                .clicked();
                save = save_button(ui, &palette, offer_save, app.locale);
            },
        );
        if let Some(tab) = picked {
            app.actions.push(Action::SetQueueTab(tab));
        }
        if close {
            app.actions.push(Action::ToggleQueuePanel);
        }
        if save {
            app.actions.push(Action::SaveQueueAsPlaylist);
        }
        ui.add_space(8.0);
        // Lazy load recents when tab becomes visible.
        if app.queue_tab == QueueTab::Recents
            && !app.recents.loading
            && !app.recents.complete
            && app.recents.items.is_empty()
            && app.recents.error.is_none()
        {
            app.actions.push(Action::LoadMoreRecents);
        }
        crate::autoscroll::show(
            ui,
            egui::ScrollArea::vertical()
                .id_salt("queue-panel-scroll")
                .auto_shrink([false, false])
                // Keep rows and headings clear of the scroll bar.
                .content_margin(egui::Margin {
                    left: 0,
                    right: 12,
                    top: 0,
                    bottom: 0,
                }),
            egui::Vec2b::new(false, true),
            |ui| match app.queue_tab {
                QueueTab::Queue => {
                    super::jam::header(app, ui);
                    contents(app, ui, true);
                }
                QueueTab::Recents => recents_contents(app, ui),
            },
        );
    });
    let Some(response) = response else {
        return;
    };
    let width = response.response.rect.width();
    // Adopt the drawn width only from the person's own drag. The panel
    // also draws clamped copies of widths chosen elsewhere (the
    // fullscreen column shares this setting below the panel minimum),
    // and those must never overwrite the remembered width.
    if super::panel_fully_open(ui.ctx(), super::RIGHT_PANEL_ID, open)
        && (width - app.settings.queue_width).abs() > 1.0
        && super::panel_dragged(ui.ctx(), super::RIGHT_PANEL_ID)
    {
        app.settings.queue_width = width;
        app.actions.push(Action::SettingsChanged);
    }
}

/// Fullscreen queue column width bounds, shared with the lyrics layout
/// so both agree without duplicating numbers.
pub(crate) const FULLSCREEN_COLUMN_MIN: f32 = 240.0;
pub(crate) const FULLSCREEN_COLUMN_MAX: f32 = 380.0;

/// The column width a drag gesture works from: the drawn width, not the
/// saved one. The saved side-panel width can sit outside this column's
/// range, and starting there would swallow the first movement back
/// inside it.
pub(crate) fn fullscreen_column_drag_width(saved: f32, delta_x: f32) -> f32 {
    let drawn = saved.clamp(FULLSCREEN_COLUMN_MIN, FULLSCREEN_COLUMN_MAX);
    (drawn - delta_x).clamp(FULLSCREEN_COLUMN_MIN, FULLSCREEN_COLUMN_MAX)
}

/// The queue as the right column of lyrics fullscreen: the same rows as
/// the side panel, without the resizable panel chrome. The caller provides
/// the rect; everything here draws inside it.
pub fn fullscreen_column(app: &mut App, ui: &mut egui::Ui) {
    let palette = panel_palette(app);
    ui.spacing_mut().scroll.fade.strength = 0.0;
    // Drag strip on the column's left edge: same persisted width the side
    // panel uses, so both follow each resize. Explicit id, stable across
    // frames for the whole drag gesture.
    let strip = egui::Rect::from_min_size(
        egui::pos2(ui.max_rect().left() - 4.0, ui.max_rect().top()),
        egui::vec2(8.0, ui.max_rect().height()),
    );
    let grip = ui.interact(
        strip,
        egui::Id::new("queue-column-resize"),
        egui::Sense::drag(),
    );
    if grip.hovered() || grip.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
    }
    // Gutter between the divider and the content, mirroring the side
    // panel's frame margin, so headings never touch the edge.
    let mut inner = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
        egui::pos2(ui.max_rect().left() + 12.0, ui.max_rect().top()),
        ui.max_rect().max,
    )));
    let ui = &mut inner;
    // The handle stays invisible until hovered, then fades a slim edge in:
    // the theme text color, so it reads white on dark and black on bright.
    let show = ui.ctx().animate_value_with_time(
        egui::Id::new("queue-column-edge"),
        if grip.hovered() || grip.dragged() {
            1.0
        } else {
            0.0
        },
        0.15,
    );
    if show > 0.0 {
        ui.painter().vline(
            strip.center().x,
            strip.y_range(),
            egui::Stroke::new(1.0, palette.text.linear_multiply(show)),
        );
    }
    if grip.dragged() {
        let width = fullscreen_column_drag_width(app.settings.queue_width, grip.drag_delta().x);
        if (width - app.settings.queue_width).abs() > 0.5 {
            app.settings.queue_width = width;
            app.actions.push(Action::SettingsChanged);
        }
    }
    let tab = app.queue_tab;
    let offer_save = tab == QueueTab::Queue && !app.queue_playlist_uris().is_empty();
    let mut picked = None;
    let mut close = false;
    let mut save = false;
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.add_space(4.0);
            picked = tabs(ui, &palette, app.locale, tab);
        },
        |ui| {
            close = theme::icon_button(
                ui,
                Icon::X,
                18.0,
                palette.secondary,
                palette.text,
                &gettext(app.locale, "Close"),
            )
            .clicked();
            save = save_button(ui, &palette, offer_save, app.locale);
        },
    );
    if let Some(tab) = picked {
        app.actions.push(Action::SetQueueTab(tab));
    }
    if close {
        app.actions.push(Action::ToggleQueuePanel);
    }
    if save {
        app.actions.push(Action::SaveQueueAsPlaylist);
    }
    ui.add_space(8.0);
    // Lazy load recents when tab becomes visible.
    if app.queue_tab == QueueTab::Recents
        && !app.recents.loading
        && !app.recents.complete
        && app.recents.items.is_empty()
        && app.recents.error.is_none()
    {
        app.actions.push(Action::LoadMoreRecents);
    }
    crate::autoscroll::show(
        ui,
        egui::ScrollArea::vertical()
            .id_salt("queue-fullscreen-scroll")
            .auto_shrink([false, false])
            // Keep rows and headings clear of the scroll bar.
            .content_margin(egui::Margin {
                left: 0,
                right: 12,
                top: 0,
                bottom: 0,
            }),
        egui::Vec2b::new(false, true),
        |ui| match app.queue_tab {
            QueueTab::Queue => {
                super::jam::header(app, ui);
                contents(app, ui, true);
            }
            QueueTab::Recents => recents_contents(app, ui),
        },
    );
}

/// Saves the current and upcoming queue as a playlist.
fn save_button(
    ui: &mut egui::Ui,
    palette: &crate::theme::Palette,
    offer: bool,
    locale: Locale,
) -> bool {
    offer
        && theme::icon_button(
            ui,
            Icon::ListPlus,
            18.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "Save as a playlist"),
        )
        .clicked()
}

/// A song was dropped on the queue this frame: the primary button was
/// released while a drag was over the given rect.
fn queue_drop(ui: &egui::Ui, rect: egui::Rect) -> Option<Arc<DragTrack>> {
    if ui.rect_contains_pointer(rect)
        && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
    {
        egui::DragAndDrop::take_payload::<DragTrack>(ui.ctx())
    } else {
        None
    }
}

/// Space below the now-playing row and below Playing next, before the next
/// section's heading.
const SECTION_GAP: f32 = 14.0;

fn upcoming_heading(app: &mut App, ui: &mut egui::Ui, label: &str, first: bool) {
    let palette = panel_palette(app);
    ui.horizontal(|ui| {
        theme::text(ui, label, theme::semibold(14.0), palette.text);
        if first {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let available = app.can_clear_upcoming_queue();
                let tooltip = if app.jam.follows_host() && !app.jam.controls_allowed() {
                    gettext(app.locale, "The host controls what’s playing.")
                } else {
                    gettext(app.locale, "Waiting for the queue to finish updating.")
                };
                if ui
                    .add_enabled(
                        available,
                        egui::Button::new(
                            egui::RichText::new(gettext(app.locale, "Clear queue"))
                                .font(theme::medium(13.0))
                                .color(palette.secondary),
                        )
                        .frame(false),
                    )
                    .on_disabled_hover_text(tooltip)
                    .clicked()
                {
                    app.actions.push(Action::ClearUpcomingQueue);
                }
            });
        }
    });
}

fn contents(app: &mut App, ui: &mut egui::Ui, compact: bool) {
    if app.playback_restoring {
        ui.disable();
    }
    let palette = panel_palette(app);
    // Exact occurrence edits follow the active receiver or shared Jam.
    let reorderable = app.queue_occurrences_reorderable();
    if !reorderable && let Some(track) = queue_drop(ui, ui.clip_rect()) {
        if track
            .from
            .as_ref()
            .is_some_and(|(origin, _)| origin == "queue")
        {
            app.actions.push(Action::ToastWarning(
                gettext(
                    app.locale,
                    "Reordering this queue is not supported on the current playback device.",
                )
                .into_owned(),
            ));
        } else {
            app.actions.push(Action::QueueMany {
                songs: track
                    .items
                    .iter()
                    .map(|item| (item.uri().to_string(), item.name().to_string()))
                    .collect(),
            });
        }
    }
    match &app.queue {
        Loadable::Loaded(_) => {}
        Loadable::Loading | Loadable::NotLoaded => {
            widgets::panel_state(
                ui,
                &palette,
                None,
                &gettext(app.locale, "Loading…"),
                "",
                None,
            );
            return;
        }
        Loadable::Failed(_) if app.native_queue_preview().is_some() => {}
        Loadable::Failed(error) => {
            let error = if error.contains("incomplete Connect")
                || error.contains("queue row changed")
            {
                gettext(app.locale, "Spotify's queue is reconnecting. It will refresh automatically; you can also retry now.").into_owned()
            } else {
                error.clone()
            };
            if widgets::panel_state(
                ui,
                &palette,
                Some(Icon::CircleAlert),
                &gettext(app.locale, "Couldn’t load queue"),
                &widgets::sanitize_error_message(&error, app.locale),
                Some(&gettext(app.locale, "Retry")),
            ) {
                app.actions.push(Action::Reload(crate::model::Page::Queue));
            }
            return;
        }
    };
    let now = app.now_playing();
    // Prefer the player's current track because the Web API can lag after a
    // skip.
    let mut current: Option<PlayableItem> = match &now {
        Some(now) => app
            .queue
            .get()
            .and_then(|queue| queue.currently_playing.clone())
            .filter(|item| item.uri() == now.uri)
            .or_else(|| app.now_playing_item()),
        None => app
            .queue
            .get()
            .and_then(|queue| queue.currently_playing.clone()),
    };
    if let (Some(PlayableItem::Track(current)), Some(PlayableItem::Track(full))) =
        (&mut current, app.now_playing_item())
        && current.uri == full.uri
    {
        current.fill_blank_from(&full);
        if full.is_ad() {
            current.artists.clone_from(&full.artists);
        }
    }
    // Where the songs come from, above the song itself. A radio has no
    // page, so its name is plain text.
    if let Some(from) = app.playing_from().filter(|_| current.is_some()) {
        ui.horizontal(|ui| {
            theme::text(
                ui,
                gettext(app.locale, "Playing from"),
                theme::regular(13.0),
                palette.secondary,
            );
            match from.page {
                Some(page) => {
                    if theme::link(ui, from.name, theme::semibold(13.0), palette.text).clicked() {
                        app.actions.push(Action::Open(page));
                    }
                }
                None => {
                    theme::text(ui, from.name, theme::semibold(13.0), palette.text);
                }
            }
        });
        ui.add_space(10.0);
    }
    if let Some(current) = current.as_ref() {
        theme::text(
            ui,
            gettext(app.locale, "Now playing"),
            theme::semibold(14.0),
            palette.text,
        );
        ui.add_space(4.0);
        let context = RowContext::Uris(Arc::from([current.uri().to_string()]));
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index: 0,
                number: Some(1),
                item: current,
                context: &context,
                show_cover: true,
                show_album: !compact,
                added_at: None,
                show_added: false,
                added_by: None,
                show_added_by: false,
                show_plays: false,
                compact,
                thin: false,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                picked_positions: &[],
                position: None,
            },
        );
        ui.add_space(SECTION_GAP);
    }
    if let Some(preview) = app.native_queue_preview() {
        theme::text(
            ui,
            gettext(app.locale, "Upcoming on this computer"),
            theme::semibold(14.0),
            palette.text,
        );
        ui.label(gettext(
            app.locale,
            "Spotify Connect is catching up. Queue editing will return when it syncs.",
        ));
        ui.add_space(6.0);
        for row in &preview.rows {
            let text = if row.manual {
                // Translators: {track} is a title in the local playback queue.
                gettext(app.locale, "Queued · {track}").replace("{track}", &row.name)
            } else {
                row.name.clone()
            };
            ui.label(text);
        }
        if preview.rows.is_empty() {
            ui.label(gettext(
                app.locale,
                "No upcoming tracks reported by this player.",
            ));
        }
        return;
    }
    if app.queue_refresh_failed() {
        if widgets::panel_state(
            ui,
            &palette,
            Some(Icon::CircleAlert),
            &gettext(app.locale, "Upcoming tracks unavailable"),
            &gettext(
                app.locale,
                "Spotify’s queue hasn’t refreshed yet. SpotDesk will retry automatically.",
            ),
            Some(&gettext(app.locale, "Retry")),
        ) {
            app.actions.push(Action::RefreshQueue);
        }
        return;
    }
    let queue = app.queue.get().expect("queue is loaded");
    if queue.queue.is_empty() {
        // Nothing queued at all yet: the only slot a drop could land on is
        // the first one.
        if reorderable && let Some(track) = queue_drop(ui, ui.clip_rect()) {
            app.actions.push(Action::InsertInQueue {
                items: track.items.clone(),
                position: 0,
            });
        }
        widgets::panel_state(
            ui,
            &palette,
            Some(Icon::ListVideo),
            &gettext(app.locale, "Nothing queued"),
            &gettext(app.locale, "Queued songs appear here."),
            None,
        );
        return;
    }
    let row_height = if compact {
        theme::COMPACT_ROW_HEIGHT
    } else {
        theme::ROW_HEIGHT
    };
    let queue_len = visible_queue_len(
        queue,
        app.queued_rows_len(),
        current.as_ref(),
        now.as_ref().map_or(RepeatMode::Off, |now| now.repeat),
    );
    // The user's own songs get their own section on top; the playing
    // context's rows follow under the usual heading. One numbering runs
    // through both, because that is the order things play.
    let queued_len = app.queued_rows_len().min(queue_len);
    if queued_len > 0 {
        let heading = gettext(app.locale, "Playing next");
        upcoming_heading(app, ui, &heading, true);
        ui.add_space(4.0);
        if reorderable && egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx()) {
            widgets::scroll_during_drag(ui);
        }
        let gap = ui.spacing().item_spacing.y;
        // Calculate the nearest drop slot from fixed row height because
        // virtualized rows are not all available during drawing.
        let list_top = ui.cursor().top();
        // Bound the hit test to Playing next's own rows and the space below
        // them, where the append-at-the-end slot sits. The scroll area's
        // clip rect also covers Next up below, which has its own drop target.
        let section_rect = egui::Rect::from_min_max(
            egui::pos2(ui.clip_rect().left(), list_top),
            egui::pos2(
                ui.clip_rect().right(),
                list_top + queued_len as f32 * (row_height + gap) + SECTION_GAP,
            ),
        );
        let move_slot = reorderable
            .then(|| {
                egui::DragAndDrop::payload::<DragTrack>(ui.ctx())?;
                if !ui.rect_contains_pointer(section_rect) {
                    return None;
                }
                let pos = ui
                    .ctx()
                    .pointer_latest_pos()
                    .filter(|pos| section_rect.contains(*pos))?;
                let row = (pos.y - list_top) / (row_height + gap);
                (row >= 0.0).then(|| (row.round() as usize).min(queued_len))
            })
            .flatten();
        widgets::virtual_rows(ui, queued_len, row_height + gap, |ui, index| {
            let width = ui.available_width();
            let shift = ui.ctx().animate_value_with_time(
                ui.id().with(("queue-move-shift", index)),
                match move_slot {
                    Some(slot) if index < slot => -4.0,
                    Some(_) => 4.0,
                    None => 0.0,
                },
                crate::motion::seconds(ui.ctx(), 0.12),
            );
            queue_row(app, ui, index, compact, shift);
            ui.allocate_space(egui::vec2(width, gap));
        });
        if let Some(slot) = move_slot {
            let y = list_top + slot as f32 * (row_height + gap);
            ui.painter().hline(
                ui.max_rect().x_range().shrink(8.0),
                y,
                egui::Stroke::new(2.0, palette.accent),
            );
            if ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                && let Some(track) = egui::DragAndDrop::take_payload::<DragTrack>(ui.ctx())
            {
                match track.from.as_ref() {
                    Some((origin, from)) if origin == "queue" => {
                        let from = if let Some(dragged) = track
                            .items
                            .first()
                            .filter(|item| item.queue_uid().is_some())
                        {
                            let Some(index) = app.queue_occurrence_index(dragged) else {
                                app.actions.push(Action::ToastWarning(gettext(app.locale, "The queue changed during the drag. Try again after it refreshes.").into_owned()));
                                return;
                            };
                            index
                        } else {
                            *from as usize
                        };
                        if app.can_edit_queue_occurrence(from)
                            && app
                                .queue
                                .get()
                                .and_then(|queue| queue.queue.get(from))
                                .is_some_and(|item| {
                                    track.items.first().is_some_and(|dragged| {
                                        dragged.uri() == item.uri()
                                            && dragged.queue_uid() == item.queue_uid()
                                    })
                                })
                        {
                            app.actions.push(Action::MoveQueueOccurrence {
                                from,
                                to: slot,
                                manual: true,
                            });
                        } else if track
                            .items
                            .first()
                            .and_then(|item| item.queue_uid())
                            .is_none()
                        {
                            let uri = track.items[0].uri();
                            // Playback can advance mid-drag and shift queue
                            // indices; trust the recorded one only if it still
                            // names the dragged song, otherwise find where that
                            // song actually sits now. Not there at all means it
                            // left the queue, so there is nothing left to move.
                            let from =
                                if app.manual_queue.get(from).map(String::as_str) == Some(uri) {
                                    Some(from)
                                } else {
                                    app.manual_queue.iter().position(|queued| queued == uri)
                                };
                            // A row dropped back on its own edges moves nothing.
                            if let Some(from) = from
                                && slot != from
                                && slot != from + 1
                            {
                                app.actions.push(Action::MoveInQueue { from, to: slot });
                            }
                        }
                    }
                    _ => {
                        app.actions.push(Action::InsertInQueue {
                            items: track.items.clone(),
                            position: slot,
                        });
                    }
                }
            }
        }
        ui.add_space(SECTION_GAP);
    }
    let mut context_rows = None;
    if queue_len > queued_len {
        let heading = gettext(app.locale, "Next up");
        upcoming_heading(app, ui, &heading, queued_len == 0);
        ui.add_space(4.0);
        let top = ui.cursor().top();
        let section = egui::Rect::from_min_max(
            egui::pos2(ui.clip_rect().left(), top),
            egui::pos2(
                ui.clip_rect().right(),
                top + (queue_len - queued_len) as f32 * row_height + SECTION_GAP,
            ),
        );
        context_rows = Some(section);
        let slot = if reorderable {
            egui::DragAndDrop::payload::<DragTrack>(ui.ctx()).and_then(|drag| {
                if let Some((origin, _)) = &drag.from
                    && origin == "queue"
                {
                    let from = drag
                        .items
                        .first()
                        .and_then(|item| app.queue_occurrence_index(item))?;
                    if !app.can_edit_queue_occurrence(from) {
                        return None;
                    }
                }
                if !ui.rect_contains_pointer(section) {
                    return None;
                }
                let pointer = ui
                    .ctx()
                    .pointer_latest_pos()
                    .filter(|pos| section.contains(*pos))?;
                let slot = queued_len
                    + (((pointer.y - top) / row_height).round() as usize)
                        .min(queue_len - queued_len);
                app.can_edit_queue_occurrence(slot.min(queue_len - 1))
                    .then_some(slot)
            })
        } else {
            None
        };
        if slot.is_some() {
            widgets::scroll_during_drag(ui);
        }
        widgets::virtual_rows(ui, queue_len - queued_len, row_height, |ui, index| {
            queue_row(
                app,
                ui,
                queued_len + index,
                compact,
                if slot.is_some_and(|slot| queued_len + index >= slot) {
                    4.0
                } else {
                    0.0
                },
            );
        });
        if let Some(slot) = slot {
            ui.painter().hline(
                ui.max_rect().x_range().shrink(8.0),
                top + (slot - queued_len) as f32 * row_height,
                egui::Stroke::new(2.0, palette.accent),
            );
            if ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                && let Some(drag) = egui::DragAndDrop::take_payload::<DragTrack>(ui.ctx())
            {
                if let Some((origin, _)) = &drag.from
                    && origin == "queue"
                {
                    if let Some(from) = drag
                        .items
                        .first()
                        .and_then(|item| app.queue_occurrence_index(item))
                        && app.can_edit_queue_occurrence(from)
                    {
                        app.actions.push(Action::MoveQueueOccurrence {
                            from,
                            to: slot,
                            manual: false,
                        });
                    } else {
                        app.actions.push(Action::ToastWarning(
                            gettext(
                                app.locale,
                                "The queue changed during the drag. Try again after it refreshes.",
                            )
                            .into_owned(),
                        ));
                    }
                } else {
                    app.actions.push(Action::InsertInContextQueue {
                        items: drag.items.clone(),
                        position: slot,
                    });
                }
            }
        }
    }
    // Headers and spare space still accept an ordinary Add to queue drop.
    if reorderable
        && !ui
            .ctx()
            .pointer_latest_pos()
            .is_some_and(|pos| context_rows.is_some_and(|rect| rect.contains(pos)))
        && let Some(drag) = queue_drop(ui, ui.clip_rect())
        && drag
            .from
            .as_ref()
            .is_none_or(|(origin, _)| origin != "queue")
    {
        app.actions.push(Action::InsertInQueue {
            items: drag.items.clone(),
            position: queued_len,
        });
    }
}

fn visible_queue_len(
    queue: &Queue,
    queued_len: usize,
    current: Option<&PlayableItem>,
    repeat: RepeatMode,
) -> usize {
    // A one-song loop can fill the context's lookahead with the current
    // song. Keep explicitly queued occurrences, even of that same song.
    let manual = queued_len
        .max(queue.manual_count.unwrap_or(0))
        .min(queue.queue.len());
    if repeat != RepeatMode::Off
        && let Some(current) = current
        && queue.queue[manual..]
            .iter()
            .all(|item| item.uri() == current.uri())
    {
        return manual;
    }
    queue.queue.len()
}

fn recents_contents(app: &mut App, ui: &mut egui::Ui) {
    let palette = panel_palette(app);
    // Share the rows to avoid borrow issues while drawing. The rows are both
    // histories as one: what was played here, which Spotify is never told
    // about, and what Spotify knows of every other device.
    let items = Arc::clone(&app.recents_view);
    let loading = app.recents.loading;
    let error = app.recents.error.clone();
    let complete = app.recents.complete;
    let loaded_once = app.recents.loaded_once;

    if items.is_empty() {
        if loading || (!loaded_once && error.is_none()) {
            widgets::panel_state(
                ui,
                &palette,
                None,
                &gettext(app.locale, "Loading…"),
                "",
                None,
            );
        } else if let Some(error) = error {
            if widgets::panel_state(
                ui,
                &palette,
                Some(Icon::CircleAlert),
                &gettext(app.locale, "Couldn’t load recent plays"),
                &widgets::sanitize_error_message(&error, app.locale),
                Some(&gettext(app.locale, "Retry")),
            ) {
                app.actions.push(Action::ReloadRecents);
            }
        } else {
            widgets::panel_state(
                ui,
                &palette,
                Some(Icon::Clock),
                &gettext(app.locale, "No recent plays"),
                &gettext(app.locale, "Played songs appear here."),
                None,
            );
        }
        return;
    }

    // Show error inline if we have items but also an error on next page.
    if let Some(err) = error {
        ui.horizontal(|ui| {
            theme::icon(ui, Icon::CircleAlert, 14.0, palette.danger);
            theme::text(ui, &err, theme::regular(12.0), palette.secondary);
            if theme::soft_button(
                ui,
                &palette,
                Some(Icon::Refresh),
                &gettext(app.locale, "Retry"),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::LoadMoreRecents);
            }
        });
        ui.add_space(6.0);
    }

    let row_height = theme::COMPACT_ROW_HEIGHT;
    // Build PlayableItems on the fly; virtual_rows needs stable index.
    widgets::virtual_rows(ui, items.len(), row_height, |ui, index| {
        let entry = &items[index];
        // Need owned PlayableItem for track_row; clone track.
        let item = PlayableItem::Track(entry.track.clone());
        let context = RowContext::Uris(Arc::from([entry.track.uri.clone()]));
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
                added_at: entry.played_at.as_deref(),
                show_added: false,
                added_by: None,
                show_added_by: false,
                show_plays: false,
                compact: true,
                thin: false,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                picked_positions: &[],
                position: None,
            },
        );
    });

    // Footer: loading more or load more trigger
    if loading {
        ui.add_space(8.0);
        widgets::loading_row(ui, &palette, app.locale);
    } else if !complete {
        ui.add_space(8.0);
        // Auto-load when near end, plus manual button as fallback.
        let can_load = app.recents.can_load_more();
        // Check if scroll is near end (same heuristic as widgets::load_more_when_near_end)
        let clip = ui.clip_rect();
        let cursor = ui.cursor().top();
        if can_load && cursor - clip.bottom() < 900.0 {
            app.actions.push(Action::LoadMoreRecents);
        }
        if theme::soft_button(
            ui,
            &palette,
            Some(Icon::Refresh),
            &gettext(app.locale, "Load more"),
            false,
        )
        .clicked()
        {
            app.actions.push(Action::LoadMoreRecents);
        }
    }
}

/// One row of the queue, numbered and indexed by its place in the whole
/// queue, whichever section it sits in. `shift` parts rows around the slot
/// a dragged row would land in.
fn queue_row(app: &mut App, ui: &mut egui::Ui, index: usize, compact: bool, shift: f32) {
    let Some(item) = app
        .queue
        .get()
        .and_then(|queue| queue.queue.get(index))
        .cloned()
    else {
        return;
    };
    widgets::track_row(
        ui,
        app,
        TrackRow {
            index,
            number: Some(index + 1),
            item: &item,
            context: &RowContext::Queue,
            show_cover: true,
            show_album: !compact,
            added_at: None,
            show_added: false,
            added_by: None,
            show_added_by: false,
            show_plays: false,
            compact,
            thin: false,
            shift,
            picked: false,
            picked_songs: &[],
            picked_positions: &[],
            position: None,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::Track;

    #[test]
    fn only_repeat_lookahead_is_hidden() {
        let song = PlayableItem::Track(Track {
            uri: "spotify:track:current".into(),
            ..Default::default()
        });
        let mut queue = Queue {
            queue: vec![song.clone(); 5],
            ..Default::default()
        };
        for mode in [RepeatMode::Track, RepeatMode::Context] {
            assert_eq!(visible_queue_len(&queue, 0, Some(&song), mode), 0);
            assert_eq!(visible_queue_len(&queue, 1, Some(&song), mode), 1);
        }
        assert_eq!(
            visible_queue_len(&queue, 0, Some(&song), RepeatMode::Off),
            5
        );

        queue.manual_count = Some(1);
        assert_eq!(
            visible_queue_len(&queue, 0, Some(&song), RepeatMode::Track),
            1
        );
        queue.queue.push(PlayableItem::Track(Track {
            uri: "spotify:track:next".into(),
            ..Default::default()
        }));
        assert_eq!(
            visible_queue_len(&queue, 0, Some(&song), RepeatMode::Context),
            6
        );
    }
}
