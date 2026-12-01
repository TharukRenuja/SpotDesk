//! Jam controls share the existing queue sidebar.
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Dialog, JamAction};
use crate::theme::{self, Icon};

pub fn header(app: &mut App, ui: &mut egui::Ui) {
    if app.jam.session.is_none() {
        return;
    }
    let palette = app.palette;
    let members = app.jam.members();
    let guest = app.jam.is_guest();
    let title = if guest {
        app.jam
            .owner()
            .map(|host| gettext(app.locale, "{name}’s Jam").replace("{name}", host.name()))
            .unwrap_or_else(|| gettext(app.locale, "Jam").into_owned())
    } else {
        app.user
            .as_ref()
            .and_then(|user| user.display_name.as_deref())
            .map(|name| gettext(app.locale, "{name}’s Jam").replace("{name}", name))
            .unwrap_or_else(|| gettext(app.locale, "Your Jam").into_owned())
    };
    let mut allow_control = !app.jam.queue_only().unwrap_or(false);
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            theme::text(ui, title, theme::bold(24.0), palette.text);
        },
        |ui| {
            if app.jam.busy {
                theme::spinner(ui, 16.0, palette.accent);
            }
        },
    );
    ui.horizontal(|ui| {
        if guest {
            if ui
                .add_enabled_ui(!app.jam.mutation_pending(), |ui| {
                    theme::pill_button_danger(ui, &palette, &gettext(app.locale, "Leave"))
                })
                .inner
                .clicked()
            {
                app.actions.push(Action::Jam(JamAction::Leave));
            }
        } else {
            if ui
                .add_enabled_ui(
                    !app.jam.mutation_pending() || app.jam.invite.is_some(),
                    |ui| theme::pill_button(ui, &palette, &gettext(app.locale, "Invite"), false),
                )
                .inner
                .clicked()
            {
                app.actions.push(Action::Jam(JamAction::Invite));
            }
            if ui
                .add_enabled_ui(!app.jam.mutation_pending(), |ui| {
                    theme::pill_button_danger(ui, &palette, &gettext(app.locale, "End"))
                })
                .inner
                .clicked()
            {
                app.actions.push(Action::ShowDialog(Dialog::ConfirmEndJam));
            }
        }
        if !members.is_empty() && avatar_group(app, ui, &members) {
            app.actions.push(Action::JamMembers);
        }
    });
    ui.add_space(8.0);
    if !app.jam.card_dismissed {
        let width = ui.available_width();
        let mut copy_rect = None;
        let mut arrow_rect = None;
        let card = egui::Frame::new()
            .fill(palette.surface)
            .inner_margin(12)
            .corner_radius(8)
            .show(ui, |ui| {
                ui.set_width((width - 24.0).max(0.0));
                let mut toggle_from_arrow = false;
                let mut toggle_from_close = false;
                egui::Sides::new().height(30.0).shrink_left().show(
                    ui,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let icon = if app.jam.show_invite {
                                Icon::ChevronUp
                            } else {
                                Icon::ChevronDown
                            };
                            let arrow = theme::icon_button(
                                ui,
                                icon,
                                16.0,
                                palette.secondary,
                                palette.text,
                                &gettext(app.locale, "Expand or collapse Jam details"),
                            );
                            arrow_rect = Some(arrow.rect);
                            if arrow.clicked() {
                                toggle_from_arrow = true;
                            }
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(
                                        gettext(
                                            app.locale,
                                            if guest || app.jam.show_members {
                                                "Participants"
                                            } else {
                                                "Invite friends"
                                            },
                                        )
                                        .as_ref(),
                                    )
                                    .font(theme::bold(13.0))
                                    .color(palette.text),
                                )
                                .wrap(),
                            );
                        });
                    },
                    |ui| {
                        if !guest
                            && !app.jam.show_members
                            && let Some(link) = &app.jam.invite
                        {
                            let mut compact = palette;
                            compact.style.button_padding = [12.0, 5.0];
                            let copy = theme::pill_button_icon(
                                ui,
                                &compact,
                                &gettext(app.locale, "Copy link"),
                                true,
                                Some(Icon::Copy),
                            );
                            copy_rect = Some(copy.rect);
                            if copy.clicked() {
                                ui.ctx().copy_text(link.clone());
                            }
                        } else if app.jam.show_invite && (guest || app.jam.show_members) {
                            let close = theme::icon_button(
                                ui,
                                Icon::X,
                                16.0,
                                palette.secondary,
                                palette.text,
                                &gettext(app.locale, "Close"),
                            );
                            copy_rect = Some(close.rect);
                            if close.clicked() {
                                toggle_from_close = true;
                            }
                        }
                    },
                );
                if toggle_from_close {
                    app.actions.push(Action::JamCloseCard);
                } else if toggle_from_arrow {
                    app.actions.push(Action::JamToggleCard);
                }
                if app.jam.show_invite && (guest || app.jam.show_members) {
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .id_salt("jam-members")
                        .max_height(260.0)
                        .show(ui, |ui| {
                            if members.is_empty() {
                                theme::text(
                                    ui,
                                    gettext(app.locale, "No participant details available")
                                        .as_ref(),
                                    theme::regular(13.0),
                                    palette.secondary,
                                );
                            }
                            let remove_label = gettext(app.locale, "Remove");
                            let row_height = (ui
                                .painter()
                                .layout_no_wrap(
                                    remove_label.to_string(),
                                    theme::semibold(13.0),
                                    palette.text,
                                )
                                .size()
                                .y
                                + palette.style.button_padding[1] * 2.0)
                                .max(32.0);
                            for member in &members {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), row_height),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::Vec2::splat(24.0),
                                            egui::Sense::hover(),
                                        );
                                        super::widgets::paint_cover(
                                            ui,
                                            &palette,
                                            member.image(),
                                            rect,
                                            12.0,
                                            Icon::User,
                                            Some(app.backend.art()),
                                        );
                                        let removable =
                                            app.jam.session.as_ref().is_some_and(|session| {
                                                crate::model::jam_can_remove(
                                                    session,
                                                    member.removal_id(),
                                                )
                                            });
                                        egui::Sides::new().height(row_height).shrink_left().show(
                                            ui,
                                            |ui| {
                                                theme::text(
                                                    ui,
                                                    member.name(),
                                                    theme::regular(14.0),
                                                    palette.text,
                                                );
                                            },
                                            |ui| {
                                                if removable
                                                    && ui
                                                        .add_enabled_ui(
                                                            !app.jam.mutation_pending(),
                                                            |ui| {
                                                                theme::pill_button(
                                                                    ui,
                                                                    &palette,
                                                                    &remove_label,
                                                                    false,
                                                                )
                                                            },
                                                        )
                                                        .inner
                                                        .clicked()
                                                {
                                                    app.actions.push(Action::Jam(
                                                        JamAction::RemoveMember(
                                                            member.removal_id().to_owned(),
                                                        ),
                                                    ));
                                                }
                                            },
                                        );
                                    },
                                );
                                ui.add_space(4.0);
                            }
                        });
                } else if app.jam.show_invite && !guest {
                    ui.add_space(8.0);
                    ui.vertical_centered(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    gettext(
                                        app.locale,
                                        "Share the link or scan the QR code in Spotify.",
                                    )
                                    .as_ref(),
                                )
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                            )
                            .wrap(),
                        );
                        ui.add_space(10.0);
                        if let Some(code) = &app.jam.qr {
                            qr(ui, code);
                        }
                    });
                }
            });
        if !app.jam.show_invite
            && ui.input(|input| input.pointer.primary_clicked())
            && let Some(position) = ui.input(|input| input.pointer.interact_pos())
            && card.response.rect.contains(position)
            && !copy_rect.is_some_and(|rect| rect.contains(position))
            && !arrow_rect.is_some_and(|rect| rect.contains(position))
        {
            app.actions.push(Action::JamToggleCard);
        }
        ui.add_space(12.0);
    }
    if !guest {
        ui.add_enabled_ui(!app.jam.mutation_pending(), |ui| {
            let label = gettext(app.locale, "Let others change what’s playing");
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(label.as_ref())
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                },
                |ui| {
                    if super::widgets::switch(ui, &palette, &label, &mut allow_control).changed() {
                        app.actions
                            .push(Action::Jam(JamAction::QueueOnly(!allow_control)));
                    }
                },
            );
        });
    }
    // Spotify reports UNAVAILABLE when the host's speaker takes no volume
    // changes, and the official client hides the switch then.
    if !guest && let Some(mut allow_volume) = app.jam.volume_control() {
        ui.add_space(6.0);
        ui.add_enabled_ui(!app.jam.mutation_pending(), |ui| {
            let label = gettext(app.locale, "Let others change the volume");
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(label.as_ref())
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                },
                |ui| {
                    if super::widgets::switch(ui, &palette, &label, &mut allow_volume).changed() {
                        app.actions
                            .push(Action::Jam(JamAction::VolumeControl(!allow_volume)));
                    }
                },
            );
        });
    }
    ui.add_space(6.0);
}

/// The dialog a deliberately opened Jam invite shows: who hosts, who is already in, and where
/// this account's audio plays. A Free account only listens on the host's
/// device, so that target is the only one it can pick.
pub fn join_sheet(app: &mut App, ctx: &egui::Context) {
    let Some(preview) = app.jam.preview.clone() else {
        return;
    };
    let palette = app.palette;
    let locale = app.locale;
    let busy = app.jam.mutation_pending();
    let premium = app
        .user
        .as_ref()
        .is_some_and(|user| user.product.as_deref() == Some("premium"));
    let inactive = !preview.active && preview.error.is_none();
    let mut chosen = preview.listen_on_device && premium;
    let mut join = false;
    let mut dismiss = false;
    let width = (ctx.content_rect().width() - 40.0).clamp(120.0, 400.0);
    let modal = egui::Modal::new(egui::Id::new("jam-join"))
        .frame(egui::Frame::NONE)
        .backdrop_color(egui::Color32::from_black_alpha(if palette.dark { 150 } else { 80 }))
        .show(ctx, |ui| {
            egui::Frame::new().fill(palette.overlay)
                .stroke(egui::Stroke::new(palette.style.border_width, palette.outline))
                .corner_radius(12).inner_margin(16).show(ui, |ui| {
                    ui.set_width((width - 32.0).max(0.0));
                    invite_body(ui, ctx, |ui| {
                            if inactive {
                                theme::text(ui, gettext(locale, "This invite isn’t active"), theme::bold(20.0), palette.text);
                                ui.add_space(8.0);
                                wrapping_text(ui, gettext(locale, "The Jam may have ended, or the invite has expired. Ask the host for a new one.").into_owned(), theme::regular(13.0), palette.secondary);
                            } else {
                                theme::text(ui, gettext(locale, "You’re invited to"), theme::regular(13.0), palette.secondary);
                                let title = if preview.host.is_empty() { gettext(locale, "Jam").into_owned() } else { gettext(locale, "{name}’s Jam").replace("{name}", &preview.host) };
                                wrapping_text(ui, title, theme::bold(22.0), palette.text);
                                ui.add_space(12.0);
                                egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 4)).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        member_stack(app, ui, &preview.members);
                                        theme::text(ui, if preview.members.is_empty() { gettext(locale, "Listener details unavailable").into_owned() } else { gettext(locale, "{count} listening").replace("{count}", &preview.members.len().to_string()) }, theme::regular(13.0), palette.secondary);
                                    });
                                });
                                ui.add_space(8.0);
                                if target_row(ui, app, "jam-target-own", &gettext(locale, "On SpotDesk"), chosen, !premium) { chosen = true; }
                                ui.add_space(6.0);
                                if target_row(ui, app, "jam-target-host", &gettext(locale, "On Host’s Device"), !chosen, false) { chosen = false; }
                                if let Some(error) = &preview.error {
                                    ui.add_space(8.0);
                                    wrapping_text(ui, error.clone(), theme::regular(12.5), palette.danger);
                                }
                            }
                        });
                            ui.add_space(12.0);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if !inactive {
                                    let label = gettext(locale, if busy { "Joining…" } else { "Join Jam" });
                                    if ui.add_enabled_ui(!busy, |ui| theme::pill_button(ui, &palette, &label, true)).inner.clicked() { join = true; }
                                }
                                if ui.add_enabled_ui(!busy, |ui| theme::pill_button(ui, &palette, &gettext(locale, "Not Now"), false)).inner.clicked() { dismiss = true; }
                            });
                });
        });
    if !busy && modal.should_close() {
        dismiss = true;
    }
    if join {
        app.actions.push(Action::Jam(JamAction::Join {
            token: preview.token,
            listen_on_device: chosen,
        }));
    } else if dismiss {
        app.actions.push(Action::DismissJamInvite);
    }
    if chosen != preview.listen_on_device {
        app.actions.push(Action::JamChooseTarget(chosen));
    }
}

fn invite_body(ui: &mut egui::Ui, ctx: &egui::Context, content: impl FnOnce(&mut egui::Ui)) {
    if ctx.content_rect().height() < 500.0 {
        egui::ScrollArea::vertical()
            .id_salt("jam-invite-scroll")
            .max_height((ctx.content_rect().height() - 140.0).max(60.0))
            .show(ui, content);
    } else {
        ui.scope(content);
    }
}

fn target_row(
    ui: &mut egui::Ui,
    app: &App,
    id: &str,
    title: &str,
    selected: bool,
    locked: bool,
) -> bool {
    let palette = &app.palette;
    let enabled = !app.jam.mutation_pending() && !locked;
    let width = ui.available_width();
    let shown = egui::Frame::new()
        .fill(if selected {
            palette.surface_active
        } else {
            palette.surface
        })
        .stroke(egui::Stroke::new(
            palette.style.border_width.max(1.0),
            if selected {
                palette.accent
            } else {
                palette.outline
            },
        ))
        .corner_radius(8)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width((width - 24.0).max(0.0));
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    theme::text(ui, title, theme::medium(14.0), palette.text);
                },
                |ui| {
                    if locked {
                        ui.horizontal(|ui| {
                            theme::icon(ui, Icon::Lock, 14.0, palette.secondary);
                            theme::text(
                                ui,
                                gettext(app.locale, "Premium"),
                                theme::regular(12.0),
                                palette.secondary,
                            );
                        });
                    }
                },
            );
        });
    let response = ui.interact(shown.response.rect, ui.id().with(id), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, title));
    theme::focus_ring(ui, &response);
    enabled
        && response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
}

/// The faces already in the Jam, overlapping as the panel header shows them.
fn member_stack(app: &App, ui: &mut egui::Ui, members: &[crate::model::JamMember]) {
    let shown = members.len().min(4);
    let width = shown as f32 * 16.0 + 8.0 + if members.len() > 4 { 26.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::hover());
    for (index, member) in members.iter().take(shown).enumerate() {
        let avatar = egui::Rect::from_min_size(
            rect.min + egui::vec2(index as f32 * 16.0, 0.0),
            egui::Vec2::splat(24.0),
        );
        ui.painter()
            .circle_filled(avatar.center(), 13.0, app.palette.panel);
        super::widgets::paint_cover(
            ui,
            &app.palette,
            member.image(),
            avatar,
            12.0,
            Icon::User,
            Some(app.backend.art()),
        );
    }
    if members.len() > shown {
        let center = egui::pos2(rect.right() - 10.0, rect.center().y);
        ui.painter()
            .circle_filled(center, 12.0, app.palette.surface_active);
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            format!("+{}", members.len() - shown),
            theme::semibold(10.0),
            app.palette.text,
        );
    }
}

fn wrapping_text(ui: &mut egui::Ui, text: String, font: egui::FontId, color: egui::Color32) {
    ui.add(
        egui::Label::new(egui::RichText::new(text).font(font).color(color))
            .wrap()
            .selectable(false),
    );
}

fn group_width(count: usize) -> f32 {
    28.0 + count.min(3).saturating_sub(1) as f32 * 20.0 + if count > 3 { 28.0 } else { 0.0 }
}

fn avatar_group(app: &App, ui: &mut egui::Ui, members: &[crate::model::JamMember]) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(group_width(members.len()), 32.0),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            gettext(app.locale, "Participants").as_ref(),
        )
    });
    for (index, member) in members.iter().take(3).enumerate() {
        let avatar = egui::Rect::from_min_size(
            rect.min + egui::vec2(index as f32 * 20.0, 2.0),
            egui::Vec2::splat(28.0),
        );
        ui.painter()
            .circle_filled(avatar.center(), 16.0, app.palette.panel);
        super::widgets::paint_cover(
            ui,
            &app.palette,
            member.image(),
            avatar,
            14.0,
            Icon::User,
            Some(app.backend.art()),
        );
    }
    if members.len() > 3 {
        let center = egui::pos2(rect.right() - 14.0, rect.center().y);
        ui.painter().circle_filled(center, 16.0, app.palette.panel);
        ui.painter()
            .circle_filled(center, 14.0, app.palette.surface_active);
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            format!("+{}", members.len() - 3),
            theme::semibold(11.0),
            app.palette.text,
        );
    }
    theme::focus_ring(ui, &response);
    response
        .on_hover_text(gettext(app.locale, "Participants").as_ref())
        .clicked()
}

fn qr(ui: &mut egui::Ui, code: &qrcodegen::QrCode) {
    let modules = code.size();
    let scale = (ui.available_width().min(240.0) / (modules + 8) as f32)
        .floor()
        .max(1.0);
    let edge = scale * (modules + 8) as f32;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(edge, edge), egui::Sense::hover());
    ui.painter().rect_filled(rect, 10.0, egui::Color32::WHITE);
    for y in 0..modules {
        for x in 0..modules {
            if code.get_module(x, y) {
                let start = rect.min + egui::vec2((x + 4) as f32 * scale, (y + 4) as f32 * scale);
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(start, egui::Vec2::splat(scale)),
                    0.0,
                    egui::Color32::BLACK,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn invite_links_fit_a_qr_without_an_external_service() {
        let code = qrcodegen::QrCode::encode_text(
            "https://spotify.link/jam-invite",
            qrcodegen::QrCodeEcc::Medium,
        )
        .unwrap();
        assert!(code.size() >= 21);
        assert!(code.get_module(0, 0));
    }
}
