//! The Spotify Connect device picker.

use egui::{Align, CornerRadius, Layout, Rect, Sense, pos2, vec2};

use crate::api::models::Device;
use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::theme::{self, Icon};

pub const BUTTON_RECT_ID: &str = "devices-button-rect";

enum OutputRow {
    Device(Device),
    Receiver(crate::zeroconf::Receiver),
}

impl OutputRow {
    /// Spotify's transfer identity, used to keep the active output first.
    fn identity(&self) -> Option<&str> {
        match self {
            Self::Device(device) => device.id.as_deref(),
            Self::Receiver(receiver) => receiver.device_id.as_deref(),
        }
    }

    /// The display label used only after selection history ties.
    fn name(&self) -> &str {
        match self {
            Self::Device(device) => &device.name,
            Self::Receiver(receiver) => &receiver.name,
        }
    }

    /// A stable UI identity even while nearby rows are inserted or reordered.
    fn widget_key(&self) -> String {
        match self {
            Self::Device(device) => format!("connect:{:?}:{}", device.id, device.name),
            Self::Receiver(receiver) => format!(
                "receiver:{}:{}:{}",
                receiver.cast, receiver.address, receiver.port
            ),
        }
    }

    /// Cast preference identity is distinct from its name-derived transfer ID.
    fn preference_key(&self) -> Option<String> {
        match self {
            Self::Device(device) => device.id.clone(),
            Self::Receiver(receiver) => receiver.preference_key(),
        }
    }
}

/// Active output first, then account-scoped frequency, recency and stable ties.
fn rank_outputs(
    rows: &mut [OutputRow],
    history: &crate::device_history::DeviceHistory,
    account: Option<&str>,
    active: Option<&str>,
) {
    rows.sort_by_cached_key(|row| {
        (
            row.identity().is_none_or(|id| Some(id) != active),
            history.rank(account, row.preference_key().as_deref()),
            row.name().to_lowercase(),
            row.widget_key(),
        )
    });
}

fn receiver_is_listed(receiver: &crate::zeroconf::Receiver, devices: &[Device]) -> bool {
    devices
        .iter()
        .any(|device| match receiver.device_id.as_deref() {
            Some(id) => device.id.as_deref() == Some(id),
            None => device.name == receiver.name,
        })
}

fn name_devices(devices: &mut [Device], receivers: &[crate::zeroconf::Receiver]) {
    for device in devices {
        if device.id.is_some()
            && let Some(receiver) = receivers
                .iter()
                .find(|receiver| receiver.device_id == device.id)
        {
            device.name.clone_from(&receiver.name);
        }
    }
}

pub fn device_icon(kind: &str) -> Icon {
    match kind.to_ascii_lowercase().as_str() {
        "computer" => Icon::Laptop,
        "smartphone" => Icon::Smartphone,
        "tablet" => Icon::Tablet,
        "tv" => Icon::Tv,
        "game_console" => Icon::Gamepad,
        "automobile" => Icon::Car,
        "cast_video" | "cast_audio" | "castaudio" | "castvideo" => Icon::Cast,
        "smartwatch" => Icon::Watch,
        "avr" | "stb" | "audio_dongle" => Icon::Monitor,
        _ => Icon::Speaker,
    }
}

/// A receiver announced on the local network but not yet in the account.
/// Choosing it hands over the account, after which it behaves like any other
/// Spotify Connect device.
fn receiver_row(app: &mut App, ui: &mut egui::Ui, receiver: &crate::zeroconf::Receiver) {
    use egui::{Rect, Sense, Vec2, pos2, vec2};
    let palette = app.palette;
    let blocked = app.jam_requires_host_playback();
    let activating = app.activating_receiver.as_deref() == Some(receiver.name.as_str());
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), 52.0),
        if blocked {
            Sense::hover()
        } else {
            Sense::click()
        },
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            !blocked && ui.is_enabled(),
            &receiver.name,
        )
    });
    let response = if blocked {
        response.on_hover_text(gettext(
            app.locale,
            "Leave the Jam to choose another playback device.",
        ))
    } else {
        response
    };
    if response.hovered() && !activating && !blocked {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(6), palette.surface_hover);
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(22.0));
    let icon = if receiver.cast {
        Icon::Cast
    } else {
        Icon::Speaker
    };
    icon.image(if blocked { palette.dim } else { palette.text }, 22.0)
        .paint_at(ui, icon_rect);
    let painter = ui.painter().with_clip_rect(rect);
    crate::bidi::paint_line(
        &painter,
        rect.left() + 48.0,
        rect.right() - 12.0,
        rect.center().y - 9.0,
        &receiver.name,
        theme::medium(14.0),
        if blocked { palette.dim } else { palette.text },
    );
    painter.text(
        pos2(rect.left() + 48.0, rect.center().y + 10.0),
        egui::Align2::LEFT_CENTER,
        if activating {
            gettext(app.locale, "Connecting…")
        } else {
            gettext(app.locale, "On your network, click to connect")
        },
        theme::regular(12.0),
        if blocked {
            palette.dim
        } else {
            palette.secondary
        },
    );
    if activating {
        let mut spin = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_center_size(
                    pos2(rect.right() - 18.0, rect.center().y),
                    Vec2::splat(20.0),
                ))
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::LeftToRight,
                )),
        );
        theme::spinner(&mut spin, 16.0, palette.accent);
    }
    if response.clicked() && !activating && !blocked {
        app.actions
            .push(Action::ActivateReceiver(Box::new(receiver.clone())));
    }
}

fn popup_anchor(
    viewport: Rect,
    button: Rect,
    width: f32,
    immersive: bool,
) -> (egui::Pos2, egui::Align2) {
    let y = (button.top() - 12.0).max(viewport.top() + 8.0);
    if immersive && button.center().x < viewport.center().x {
        let max_left = (viewport.right() - width - 20.0).max(viewport.left() + 8.0);
        (
            pos2(button.left().clamp(viewport.left() + 8.0, max_left), y),
            egui::Align2::LEFT_BOTTOM,
        )
    } else {
        (pos2(viewport.right() - 8.0, y), egui::Align2::RIGHT_BOTTOM)
    }
}

pub fn popup(app: &mut App, ctx: &egui::Context) {
    if !app.show_devices {
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    let button = ctx
        .data(|data| data.get_temp::<Rect>(egui::Id::new(BUTTON_RECT_ID)))
        .unwrap_or_else(|| Rect::from_min_size(pos2(400.0, 400.0), vec2(0.0, 0.0)));
    let width = 368.0_f32.min((ctx.content_rect().width() - 32.0).max(0.0));
    let (position, pivot) = popup_anchor(
        ctx.content_rect(),
        button,
        width,
        app.lyrics_fullscreen.is_some(),
    );
    let area = egui::Area::new(egui::Id::new("devices-popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(position)
        .pivot(pivot)
        .show(ctx, |ui| {
            super::widgets::menu_frame(&palette).show(ui, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    theme::text(
                        ui,
                        gettext(locale, "Connect to a device").as_ref(),
                        theme::bold(16.0),
                        palette.text,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if app.devices_loading {
                            theme::spinner(ui, 16.0, palette.accent);
                        } else if theme::icon_button(
                            ui,
                            Icon::Refresh,
                            15.0,
                            palette.secondary,
                            palette.text,
                            &gettext(locale, "Refresh"),
                        )
                        .clicked()
                        {
                            app.actions.push(Action::RefreshDevices);
                        }
                        if app.jam.session.is_none()
                            && app.user.as_ref().is_some_and(|user| user.product.as_deref() == Some("premium"))
                        {
                            ui.add_enabled_ui(!app.jam.mutation_pending(), |ui| {
                                if theme::pill_button_outline(ui, &theme::Palette { text: palette.accent, ..palette }, &gettext(locale, "Start a Jam"), Some(Icon::Jam), palette.accent).clicked() {
                                    app.actions.push(Action::Jam(crate::model::JamAction::Start));
                                }
                            });
                        }
                    });
                });
                ui.add_space(4.0);
                let local_id = app.local_device_id.clone();
                let soloist_id = app.soloist_device_id.clone();
                // Offer one local destination once the managed player is
                // ready. Keep an actually playing built-in engine visible;
                // switching Soloist off in Settings restores its idle row.
                let hide_builtin = soloist_id.is_some() && !app.local.is_active();
                let mut devices: Vec<Device> = app.devices.clone();
                if app.local_ready
                    && let Some(local_id) = &local_id
                    && !devices
                        .iter()
                        .any(|device| device.id.as_deref() == Some(local_id.as_str()))
                {
                    devices.insert(
                        0,
                        Device {
                            id: Some(local_id.clone()),
                            // Named without its suffix; the row below adds it.
                            name: app.settings.device_name.clone(),
                            is_active: app.local.is_active(),
                            is_restricted: false,
                            volume_percent: Some(crate::app::volume_to_percent(app.local.volume)),
                            supports_volume: Some(true),
                            kind: "computer".into(),
                        },
                    );
                }
                let active_id = app.active_output_id().map(str::to_owned);
                // Spotify leaves a Sonos out of its list; it is offered from
                // the network instead and driven over Connect.
                for receiver in &app.receivers {
                    let listed = devices
                        .iter()
                        .any(|device| device.id.is_some() && device.id == receiver.device_id);
                    if !listed
                        && let Some(row) =
                            crate::sonos::device_row(receiver, receiver.device_id == active_id)
                    {
                        devices.push(row);
                    }
                }
                name_devices(&mut devices, &app.receivers);
                let mut seen = std::collections::HashSet::new();
                devices
                    .retain(|device| device.id.as_ref().is_none_or(|id| seen.insert(id.clone())));

                // Receivers on the network that Spotify has not listed yet.
                // They are real speakers the user can see in the official
                // client, so offering them here is the whole point.
                let waiting: Vec<crate::zeroconf::Receiver> = app
                    .receivers
                    .iter()
                    .filter(|receiver| !receiver_is_listed(receiver, &devices))
                    .cloned()
                    .collect();

                let mut rows: Vec<_> = devices
                    .into_iter()
                    .map(OutputRow::Device)
                    .chain(waiting.into_iter().map(OutputRow::Receiver))
                    .collect();
                if hide_builtin {
                    rows.retain(|row| {
                        row.identity().is_none_or(|id| Some(id) != local_id.as_deref())
                    });
                }
                rank_outputs(
                    &mut rows,
                    &app.device_history,
                    app.user_id(),
                    active_id.as_deref(),
                );

                let max_height = (position.y - ctx.content_rect().top() - 62.0).clamp(52.0, 416.0);
                crate::autoscroll::show(
                    ui,
                    egui::ScrollArea::vertical()
                        .id_salt("connect-device-list")
                        // Grow past the Area's remembered height when discovery
                        // adds devices. Short lists still shrink to their contents.
                        .min_scrolled_height(max_height)
                        .max_height(max_height),
                    egui::Vec2b::new(false, true),
                    |ui| {
                        if rows.is_empty() && app.local_ready {
                            ui.add_space(8.0);
                            theme::subtle(
                                ui,
                                &palette,
                                &gettext(
                                    locale,
                                    "No devices found. Open Spotify on another device, then refresh.",
                                ),
                            );
                            ui.add_space(8.0);
                        }

                        for row in &rows {
                            ui.push_id(row.widget_key(), |ui| {
                                let OutputRow::Device(device) = row else {
                                    if let OutputRow::Receiver(receiver) = row {
                                        receiver_row(app, ui, receiver);
                                    }
                                    return;
                                };
                                let is_local = device.id.is_some() && device.id == local_id;
                                let is_soloist = device.id.is_some() && device.id == soloist_id;
                                let active = device.id.is_some() && device.id == active_id;
                                let blocked = app.jam_requires_host_playback() && !active;
                                let name = if is_soloist {
                                    gettext(locale, "This computer").into_owned()
                                } else if is_local {
                                    // Translators: {name} is the name this computer uses in Spotify Connect.
                                    gettext(locale, "{name} (this computer)")
                                        .replace("{name}", &device.name)
                                } else {
                                    device.name.clone()
                                };
                                let (rect, response) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 52.0),
                                    if blocked { Sense::hover() } else { Sense::click() },
                                );
                                response.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::WidgetType::Button, !blocked && ui.is_enabled(), &name)
                                });
                                let response = if blocked {
                                    response.on_hover_text(gettext(locale, "Leave the Jam to choose another playback device."))
                                } else { response };
                                if response.hovered() && !blocked {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(6),
                                        palette.surface_hover,
                                    );
                                }
                                let color = if blocked { palette.dim } else if active && !is_soloist { palette.accent } else { palette.text };
                                let icon_rect = Rect::from_center_size(
                                    pos2(rect.left() + 24.0, rect.center().y),
                                    egui::Vec2::splat(22.0),
                                );
                                (if is_soloist { Icon::Laptop } else { device_icon(&device.kind) })
                                    .image(color, 22.0)
                                    .paint_at(ui, icon_rect);
                                let painter = ui.painter().with_clip_rect(rect);
                                crate::bidi::paint_line(
                                    &painter,
                                    rect.left() + 48.0,
                                    rect.right() - 12.0,
                                    rect.center().y - 9.0,
                                    &name,
                                    theme::medium(14.0),
                                    color,
                                );
                                let status = if is_soloist {
                                    "Soloist".to_owned()
                                } else if active {
                                    gettext(locale, "Listening on this device").into_owned()
                                } else if device.is_restricted {
                                    gettext(locale, "Restricted").into_owned()
                                } else if is_local {
                                    gettext(locale, "Play here").into_owned()
                                } else {
                                    device.kind.replace('_', " ")
                                };
                                painter.text(
                                    pos2(rect.left() + 48.0, rect.center().y + 10.0),
                                    egui::Align2::LEFT_CENTER,
                                    status,
                                    theme::regular(12.0),
                                    if blocked {
                                        palette.dim
                                    } else if active && !is_soloist {
                                        palette.accent
                                    } else {
                                        palette.secondary
                                    },
                                );
                                if active {
                                    let dot = pos2(rect.right() - 16.0, rect.center().y);
                                    if is_soloist {
                                        Icon::Check.image(palette.secondary, 16.0).paint_at(ui,
                                            Rect::from_center_size(dot, egui::Vec2::splat(16.0)));
                                    } else {
                                        ui.painter().circle_filled(dot, 4.0, palette.accent);
                                    }
                                }
                                if response.clicked()
                                    && !blocked
                                    && !active
                                    && let Some(id) = &device.id
                                {
                                    app.actions.push(Action::Transfer(id.clone()));
                                }
                            });
                        }
                    },
                );
            });
        });
    let popup_rect = area.response.rect;
    let clicked_outside = ctx.input(|input| {
        input.pointer.any_pressed()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|pos| !popup_rect.contains(pos) && !button.contains(pos))
    });
    if clicked_outside {
        app.show_devices = false;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fullscreen_connect_popup_follows_the_lower_left_button() {
        let viewport = Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0));
        let button = Rect::from_min_size(pos2(48.0, 1016.0), vec2(30.0, 30.0));
        let (position, pivot) = super::popup_anchor(viewport, button, 368.0, true);
        assert_eq!(position.x, button.left());
        assert!(position.y < button.top());
        assert_eq!(pivot, egui::Align2::LEFT_BOTTOM);
        let (normal, pivot) = super::popup_anchor(viewport, button, 368.0, false);
        assert_eq!(normal.x, viewport.right() - 8.0);
        assert_eq!(pivot, egui::Align2::RIGHT_BOTTOM);
        let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 480.0));
        let (position, _) = super::popup_anchor(small, button, 288.0, true);
        assert!(position.x >= small.left() + 8.0);
        assert!(position.x + 288.0 <= small.right() - 8.0);
    }

    use super::*;

    #[test]
    fn active_then_frequent_outputs_rank_across_both_kinds_of_row() {
        let mut history = crate::device_history::DeviceHistory::default();
        let cast = crate::zeroconf::Receiver {
            name: "Z speaker".into(),
            device_id: Some("cast-id".into()),
            address: "192.0.2.1".parse().unwrap(),
            port: 8009,
            path: "/".into(),
            cast: true,
        };
        history.record("alice", &cast.preference_key().unwrap());
        let mut rows = vec![
            OutputRow::Device(Device {
                id: Some("unknown".into()),
                name: "A phone".into(),
                ..Default::default()
            }),
            OutputRow::Receiver(cast),
            OutputRow::Device(Device {
                id: Some("active".into()),
                name: "Current output".into(),
                ..Default::default()
            }),
        ];
        rank_outputs(&mut rows, &history, Some("alice"), Some("active"));
        assert_eq!(
            rows.iter().map(OutputRow::identity).collect::<Vec<_>>(),
            [Some("active"), Some("cast-id"), Some("unknown")]
        );
        rank_outputs(&mut rows, &history, Some("bob"), Some("active"));
        assert_eq!(
            rows.iter().map(OutputRow::identity).collect::<Vec<_>>(),
            [Some("active"), Some("unknown"), Some("cast-id")]
        );
    }

    #[test]
    fn a_same_named_cast_at_another_address_cannot_inherit_a_preference() {
        let speaker = crate::zeroconf::Receiver {
            name: "Z room".into(),
            device_id: Some("same-name-id".into()),
            address: "192.0.2.1".parse().unwrap(),
            port: 8009,
            path: "/".into(),
            cast: true,
        };
        let other = crate::zeroconf::Receiver {
            address: "192.0.2.2".parse().unwrap(),
            ..speaker.clone()
        };
        let mut history = crate::device_history::DeviceHistory::default();
        history.record("alice", &speaker.preference_key().unwrap());
        history.record("alice", "same-name-id");
        let mut rows = vec![
            OutputRow::Receiver(other),
            OutputRow::Device(Device {
                id: Some("phone".into()),
                name: "A phone".into(),
                ..Default::default()
            }),
            OutputRow::Receiver(speaker),
        ];
        rank_outputs(&mut rows, &history, Some("alice"), None);
        assert!(
            matches!(&rows[0], OutputRow::Receiver(row) if row.address == "192.0.2.1".parse::<std::net::IpAddr>().unwrap())
        );
        assert_eq!(rows[1].identity(), Some("phone"));
    }

    #[test]
    fn a_receivers_identity_matches_even_when_its_advertised_name_differs() {
        let receiver = crate::zeroconf::Receiver {
            name: "SpotifyConnect".into(),
            device_id: Some("living-room".into()),
            address: "127.0.0.1".parse().unwrap(),
            port: 80,
            path: "/".into(),
            cast: false,
        };
        let mut device = Device {
            id: Some("living-room".into()),
            name: "Living Room".into(),
            ..Default::default()
        };
        assert!(receiver_is_listed(&receiver, &[device.clone()]));
        let mut named = [Device {
            name: "unnamed".into(),
            ..device.clone()
        }];
        name_devices(&mut named, std::slice::from_ref(&receiver));
        assert_eq!(named[0].name, receiver.name);
        assert_eq!(
            named[0].id, device.id,
            "renaming preserves the transfer target"
        );
        device.id = Some("other-room".into());
        device.name = receiver.name.clone();
        assert!(
            !receiver_is_listed(&receiver, &[device]),
            "two identities may have the same name"
        );
    }
}
