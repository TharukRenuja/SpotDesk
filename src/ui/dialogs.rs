//! Modal dialogs: playlist details, confirmations, shortcuts.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Stroke};

use crate::app::App;
use crate::i18n::{Locale, gettext, ngettext};
use crate::model::{Action, Dialog};
use crate::theme;

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(dialog) = app.dialog.clone() else {
        return;
    };
    if let Dialog::CoverArt {
        url,
        shown,
        title,
        round,
    } = &dialog
    {
        cover_art(app, ctx, url, shown.as_deref(), title, *round);
        return;
    }
    if let Dialog::Credits { uri, data, .. } = &dialog {
        credits(app, ctx, uri, data);
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    let frame = Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(palette.style.border_width, palette.outline))
        .corner_radius(CornerRadius::same(
            palette.style.dialog_radius.unwrap_or(theme::RADIUS + 4),
        ))
        .inner_margin(Margin::same(palette.style.dialog_padding.unwrap_or(24)))
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: palette.style.shadow_blur.unwrap_or(40),
            spread: 0,
            color: palette.shadow,
        });
    let response = egui::Modal::new(egui::Id::new("dialog"))
        .frame(frame)
        .backdrop_color(egui::Color32::from_black_alpha(if palette.dark {
            150
        } else {
            80
        }))
        .show(ctx, |ui| {
            ui.set_width(420.0);
            match dialog {
                Dialog::CreateFolder { mut name } => {
                    theme::text(ui, "New folder", theme::bold(20.0), palette.text);
                    let input = text_field(ui, &palette, locale, "folder-name", &mut name, "Folder name", true);
                    if let Some(Dialog::CreateFolder { name: saved }) = &mut app.dialog { *saved = name.clone(); }
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() { app.actions.push(Action::CloseDialog); }
                        if ui.add_enabled_ui(!name.trim().is_empty() && !app.library.busy, |ui| theme::pill_button(ui, &palette, "Create", true)).inner.clicked()
                            || (!app.library.busy && !name.trim().is_empty() && input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                        {
                            app.actions.push(Action::Library(crate::model::LibraryAction::CreateFolder(name.trim().to_owned())));
                        }
                    });
                }
                Dialog::JoinInvitation { invitation, preview, account, serial: _, error } => {
                    let title = match invitation {
                        crate::link::Invitation::Blend { .. } => gettext(locale, "Join a Blend"),
                        crate::link::Invitation::Collaboration { .. } => gettext(locale, "Join collaborative playlist"),
                    };
                    theme::text(ui, title, theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    let name = app.user.as_ref().filter(|user| user.id == account)
                        .and_then(|user| user.display_name.as_deref()).unwrap_or(&account);
                    if let Some(inviter) = preview.as_ref().and_then(|preview| preview.inviter.as_deref()) {
                        ui.label(gettext(locale, "{name} is inviting you to a Blend.").replace("{name}", inviter));
                    }
                    ui.label(gettext(locale, "Accepting this invitation adds the shared playlist to this account's library."));
                    ui.label(gettext(locale, "Join using {account}?").replace("{account}", name));
                    if preview.is_none() {
                        ui.horizontal(|ui| { ui.spinner(); ui.label(gettext(locale, "Loading invitation…")); });
                    }
                    if let Some(error) = error { ui.colored_label(palette.danger, error); }
                    let joining = app.invitation_join.is_some();
                    if joining {
                        ui.horizontal(|ui| { ui.spinner(); ui.label(gettext(locale, "Joining…")); });
                    }
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() { app.actions.push(Action::CloseDialog); }
                        if ui.add_enabled_ui(!joining && preview.is_some() && app.user.as_ref().is_some_and(|user| user.id == account), |ui| {
                            theme::pill_button(ui, &palette, &gettext(locale, "Join"), true)
                        }).inner.clicked() { app.actions.push(Action::JoinInvitation); }
                    });
                }
                Dialog::CreateBlend => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(8.0);
                        let (row, _) =
                            ui.allocate_exact_size(egui::vec2(220.0, 108.0), egui::Sense::hover());
                        let avatar = egui::Rect::from_min_size(row.min, egui::Vec2::splat(104.0));
                        super::widgets::paint_cover(
                            ui,
                            &palette,
                            app.user
                                .as_ref()
                                .and_then(|user| user.images.first())
                                .map(|image| image.url.as_str()),
                            avatar,
                            52.0,
                            theme::Icon::User,
                            Some(app.backend.art()),
                        );
                        let other = egui::Rect::from_min_size(
                            egui::pos2(avatar.right() + 12.0, avatar.top()),
                            egui::Vec2::splat(104.0),
                        );
                        ui.painter()
                            .circle_filled(other.center(), 52.0, palette.surface_hover);
                        theme::paint_icon(ui, theme::Icon::Plus, other, 44.0, palette.secondary);
                        ui.add_space(20.0);
                        theme::text(ui, "Invite friends", theme::bold(24.0), palette.text);
                        ui.label("Create a Blend with friends to see how your music tastes match up.");
                        ui.add_space(20.0);
                        if let crate::model::Loadable::Loaded(link) = &app.library.blend_invite {
                            let elapsed = app.library.blend_copied_at.map(|at| at.elapsed());
                            let copied =
                                elapsed.is_some_and(|elapsed| elapsed < std::time::Duration::from_secs(2));
                            Frame::new()
                                .fill(palette.surface)
                                .corner_radius(palette.style.input_radius.unwrap_or(6))
                                .inner_margin(Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    egui::Sides::new().shrink_left().show(
                                        ui,
                                        |ui| {
                                            let mut text = link.as_str();
                                            let response = ui.add(
                                                egui::TextEdit::singleline(&mut text)
                                                    .font(theme::regular(13.0))
                                                    .frame(egui::Frame::NONE)
                                                    .desired_width(f32::INFINITY),
                                            );
                                            ui.ctx().accesskit_node_builder(response.id, |node| {
                                                node.set_label("Blend invitation link")
                                            });
                                        },
                                        |ui| {
                                            if theme::circle_button(
                                                ui,
                                                if copied {
                                                    theme::Icon::Check
                                                } else {
                                                    theme::Icon::Copy
                                                },
                                                28.0,
                                                if copied {
                                                    palette.accent
                                                } else {
                                                    palette.surface_hover
                                                },
                                                if copied {
                                                    palette.accent_hover
                                                } else {
                                                    palette.surface_hover
                                                },
                                                if copied {
                                                    palette.on_accent
                                                } else {
                                                    palette.text
                                                },
                                                if copied { "Copied" } else { "Copy link" },
                                            )
                                            .clicked()
                                            {
                                                app.actions.push(Action::Library(
                                                    crate::model::LibraryAction::BlendInvite,
                                                ));
                                            }
                                        },
                                    );
                                });
                            if copied && let Some(elapsed) = elapsed {
                                ui.ctx().request_repaint_after(
                                    std::time::Duration::from_secs(2).saturating_sub(elapsed),
                                );
                            }
                        } else if ui
                            .add_enabled_ui(!app.library.busy, |ui| {
                                theme::pill_button(ui, &palette, "Invite", true)
                            })
                            .inner
                            .clicked()
                        {
                            app.actions
                                .push(Action::Library(crate::model::LibraryAction::BlendInvite));
                        }
                        if app.library.busy {
                            theme::spinner(ui, 20.0, palette.accent);
                        }
                        if let crate::model::Loadable::Failed(error) = &app.library.blend_invite {
                            ui.colored_label(palette.danger, error);
                        }
                        ui.add_space(8.0);
                    });
                }
                Dialog::UpdateSoloist { id, key } => {
                    theme::text(ui, "Restart Native playback?", theme::bold(20.0), palette.text);
                    ui.label("Updating the key restarts playback for this account. You may need to allow the connection and select SpotDesk in Spotify again to link it.");
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() { app.actions.push(Action::CloseDialog); }
                        if theme::pill_button(ui, &palette, "Confirm and restart", true).clicked() {
                            app.actions.push(Action::SaveAccountPlayback { id: id.clone(), native: None, key: Some(Some(key.clone())) });
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::RemoveSoloist { id, name } => {
                    theme::text(ui, "Remove Soloist integration?", theme::bold(20.0), palette.text);
                    ui.label(format!("Remove the saved Soloist key for {name}? Playback will fall back to Engine mode."));
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() { app.actions.push(Action::CloseDialog); }
                        if theme::pill_button_outline(ui, &palette, "Remove", Some(theme::Icon::Trash), palette.danger).clicked() {
                            app.actions.push(Action::SaveAccountPlayback { id: id.clone(), native: Some(false), key: Some(None) });
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::ConfirmEndJam => {
                    theme::text(ui, gettext(locale, "End this Jam?"), theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(gettext(locale, "Everyone listening will be disconnected and will have to join a new Jam."))
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() { app.actions.push(Action::CloseDialog); }
                        if theme::pill_button_outline(ui, &palette, &gettext(locale, "End Jam"), None, palette.danger).clicked() {
                            app.actions.push(Action::CloseDialog);
                            app.actions.push(Action::Jam(crate::model::JamAction::End));
                        }
                    });
                }
                Dialog::ConfirmSignOut { id, name } => {
                    theme::text(ui, "Sign out?", theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    ui.label(format!("Remove {name} from saved accounts on this device? You can sign in again later."));
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, "Cancel", false).clicked() { app.actions.push(Action::CloseDialog); }
                        if theme::pill_button_outline(ui, &palette, "Sign out", Some(theme::Icon::LogOut), palette.danger).clicked() {
                            app.actions.push(Action::CloseDialog);
                            app.actions.push(Action::RemoveAccount(id.clone()));
                        }
                    });
                }
                // Drawn by cover_art above.
                Dialog::CoverArt { .. } => {}
                Dialog::Credits { .. } => {}
                Dialog::EpisodeDescription(episode) => {
                    theme::text(ui, &episode.name, theme::bold(20.0), palette.text);
                    if let Some(show) = &episode.show { theme::subtle(ui, &palette, &show.name); }
                    ui.add_space(12.0);
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        let description = crate::util::strip_html(&episode.description);
                        theme::text(ui, if description.trim().is_empty() { gettext(locale, "No description available").into_owned() } else { description }, theme::regular(14.0), palette.text);
                    });
                    if theme::pill_button(ui, &palette, &gettext(locale, "Close"), false).clicked() { app.actions.push(Action::CloseDialog); }
                }
                Dialog::PersonalAppIntro => {
                    theme::text(ui, gettext(locale, "Spotify sign-in"), theme::bold(20.0), palette.text);
                    ui.add_space(12.0);
                    ui.label(gettext(locale, "SpotDesk manages sign-in through SpotCore. A personal Spotify application is no longer required."));
                    if theme::pill_button(ui, &palette, &gettext(locale, "Close"), false).clicked() {
                        app.actions.push(Action::CloseDialog);
                    }
                }
                Dialog::CreatePlaylist { .. } => create_playlist(app, ui),
                Dialog::EditPlaylist { .. } => edit_playlist(app, ui),
                Dialog::EditProfile { .. } => edit_profile(app, ui),
                Dialog::ConfirmDeletePlaylist { id, name, owned } => {
                    theme::text(
                        ui,
                        if owned {
                            gettext(locale, "Delete playlist?")
                        } else {
                            gettext(locale, "Remove from Your Library?")
                        },
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    let body = if owned {
                        // Translators: {name} is a playlist name.
                        gettext(locale, "Delete “{name}”? You can recover it from Spotify for 90 days.")
                    } else {
                        // Translators: {name} is a playlist name.
                        gettext(locale, "“{name}” will no longer appear in Your Library.")
                    }
                    .replace("{name}", &name);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(
                            ui,
                            &palette,
                            &if owned {
                                gettext(locale, "Delete")
                            } else {
                                gettext(locale, "Remove")
                            },
                            true,
                        )
                        .clicked()
                        {
                            app.actions.push(Action::DeletePlaylist(id.clone()));
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::ConfirmPlaylistDuplicates {
                    playlist_id,
                    playlist_name,
                    items,
                    position,
                    duplicate_uris,
                } => {
                    let multiple = items.len() > 1;
                    theme::text(
                        ui,
                        if multiple {
                            gettext(locale, "Songs already in this playlist")
                        } else {
                            gettext(locale, "Song already in this playlist")
                        },
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    let body = duplicate_message(locale, &playlist_name, &items, &duplicate_uris);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Add anyway"), true).clicked() {
                            app.actions.push(Action::ConfirmAddToPlaylist {
                                playlist_id: playlist_id.clone(),
                                playlist_name: playlist_name.clone(),
                                items: items.clone(),
                                position,
                            });
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::Shortcuts => {
                    theme::text(ui, gettext(locale, "Keyboard shortcuts"), theme::bold(20.0), palette.text);
                    ui.add_space(12.0);
                    // `theme::text` truncates, which in a grid makes each cell
                    // claim almost no width and turns "Ctrl+Shift+A" into
                    // "Ctrl…". A shortcut is unusable when abbreviated, so
                    // these cells are sized to their content.
                    let cell = |ui: &mut egui::Ui, text: &str, font: egui::FontId, color| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(text).font(font).color(color))
                                .extend()
                                .selectable(false),
                        );
                    };
                    // The list is longer than a small screen is tall, so it
                    // scrolls inside the dialog rather than running off the
                    // bottom with the Done button beyond reach.
                    let room = ui.ctx().content_rect().height() - 190.0;
                    crate::autoscroll::show(
                        ui,
                        egui::ScrollArea::vertical()
                        .max_height(room.max(120.0))
                        .auto_shrink([false, true]),
                        egui::Vec2b::new(false, true),
                        |ui| {
                            egui::Grid::new("shortcuts")
                                .num_columns(2)
                                .spacing([24.0, 8.0])
                                .show(ui, |ui| {
                                    for (keys, description) in super::keys::shortcuts(locale) {
                                        cell(ui, &keys, theme::semibold(13.0), palette.text);
                                        cell(
                                            ui,
                                            &description,
                                            theme::regular(13.5),
                                            palette.secondary,
                                        );
                                        ui.end_row();
                                    }
                                });
                        },
                    );
                    ui.add_space(16.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Done"), true).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::PremiumNeeded => {
                    theme::text(
                        ui,
                        gettext(locale, "This account cannot play music here"),
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(gettext(
                                locale,
                                "Playback needs Spotify Premium. Free accounts can browse and search, but cannot play music through SpotDesk.",
                            ))
                            .font(theme::regular(14.0))
                            .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "OK"), true).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
            }
        });
    app.dialog_rect = Some(response.response.rect);
    if response.should_close() {
        app.actions.push(Action::CloseDialog);
    }
}

fn credits(
    app: &mut App,
    ctx: &egui::Context,
    uri: &str,
    data: &crate::model::Loadable<serde_json::Value>,
) {
    let palette = app.palette;
    let locale = app.locale;
    let track = data.get().and_then(|body| body.pointer("/data/trackUnion"));
    let body_height = (ctx.content_rect().height() - 210.0).clamp(64.0, 480.0);
    let response = egui::Modal::new(egui::Id::new("track-credits"))
        .frame(
            Frame::new()
                .fill(palette.overlay)
                .corner_radius(8)
                .inner_margin(24),
        )
        .backdrop_color(egui::Color32::from_black_alpha(if palette.dark {
            150
        } else {
            80
        }))
        .show(ctx, |ui| {
            ui.set_width(420.0_f32.min((ctx.content_rect().width() - 64.0).max(200.0)));
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.vertical(|ui| {
                        theme::text(
                            ui,
                            gettext(locale, "Credits"),
                            theme::bold(24.0),
                            palette.text,
                        );
                        if let Some(name) = track.and_then(|track| track["name"].as_str()) {
                            theme::text(ui, name, theme::semibold(14.0), palette.text);
                        }
                    });
                },
                |ui| {
                    if theme::icon_button(
                        ui,
                        theme::Icon::X,
                        20.0,
                        palette.secondary,
                        palette.text,
                        &gettext(locale, "Close"),
                    )
                    .clicked()
                    {
                        app.actions.push(Action::CloseDialog);
                    }
                },
            );
            ui.add_space(16.0);
            ui.separator();
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .id_salt(("credits-body", uri))
                .max_height(body_height)
                // The modal's sizing pass can offer a shorter viewport.
                // Measure up to the cap, then shrink for short credit lists.
                .min_scrolled_height(body_height)
                .auto_shrink([false, true])
                .show(ui, |ui| match data {
                    crate::model::Loadable::Loaded(_) => {
                        let mut groups: Vec<(&str, Vec<&serde_json::Value>)> = Vec::new();
                        for person in track
                            .and_then(|track| track.pointer("/creditsTrait/contributors/items"))
                            .and_then(serde_json::Value::as_array)
                            .into_iter()
                            .flatten()
                        {
                            let role = person
                                .pointer("/roleGroup/name")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or("Contributors");
                            if let Some((_, people)) =
                                groups.iter_mut().find(|(name, _)| *name == role)
                            {
                                people.push(person);
                            } else {
                                groups.push((role, vec![person]));
                            }
                        }
                        if groups.is_empty() {
                            theme::subtle(ui, &palette, &gettext(locale, "No credits available"));
                        }
                        for (group, people) in groups {
                            ui.add_space(8.0);
                            theme::text(ui, group, theme::bold(19.0), palette.text);
                            ui.add_space(8.0);
                            for person in people {
                                let artist = person["uri"]
                                    .as_str()
                                    .filter(|uri| crate::util::uri_kind(uri) == Some("artist"));
                                let followed = artist.and_then(|artist| app.is_saved(artist));
                                let mut open_artist = false;
                                let mut toggle_follow = false;
                                egui::Sides::new().shrink_left().wrap().show(
                                    ui,
                                    |ui| {
                                        ui.vertical(|ui| {
                                            let name = person["name"].as_str().unwrap_or_default();
                                            open_artist = ui
                                                .add(
                                                    egui::Label::new(
                                                        egui::RichText::new(name)
                                                            .font(theme::regular(15.0))
                                                            .color(palette.text),
                                                    )
                                                    .wrap()
                                                    .sense(if artist.is_some() {
                                                        egui::Sense::click()
                                                    } else {
                                                        egui::Sense::hover()
                                                    }),
                                                )
                                                .clicked();
                                            if let Some(role) = person["role"].as_str() {
                                                theme::text(
                                                    ui,
                                                    role,
                                                    theme::regular(13.0),
                                                    palette.secondary,
                                                );
                                            }
                                        });
                                    },
                                    |ui| {
                                        if artist.is_some() {
                                            toggle_follow = ui
                                                .add_enabled_ui(followed.is_some(), |ui| {
                                                    theme::follow_button(
                                                        ui,
                                                        &palette,
                                                        &gettext(
                                                            locale,
                                                            if followed == Some(true) {
                                                                "Following"
                                                            } else {
                                                                "Follow"
                                                            },
                                                        ),
                                                    )
                                                })
                                                .inner
                                                .clicked();
                                        }
                                    },
                                );
                                if let Some(artist) = artist {
                                    if open_artist {
                                        app.actions.push(Action::OpenLink(artist.to_owned()));
                                    }
                                    if toggle_follow {
                                        app.actions.push(Action::ToggleSaved(artist.to_owned()));
                                    }
                                }
                                ui.add_space(8.0);
                            }
                            ui.add_space(8.0);
                        }
                        let sources: Vec<_> = track
                            .and_then(|track| track.pointer("/creditsTrait/sources/items"))
                            .and_then(serde_json::Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|source| source["name"].as_str())
                            .collect();
                        if !sources.is_empty() {
                            theme::text(
                                ui,
                                gettext(locale, "Sources"),
                                theme::semibold(14.0),
                                palette.text,
                            );
                            for source in sources {
                                theme::text(ui, source, theme::regular(13.0), palette.secondary);
                            }
                        }
                    }
                    crate::model::Loadable::Failed(error) => {
                        theme::subtle(ui, &palette, error);
                        if theme::pill_button(ui, &palette, &gettext(locale, "Retry"), false)
                            .clicked()
                        {
                            app.actions.push(Action::OpenCredits(uri.to_owned()));
                        }
                    }
                    _ => {
                        ui.spinner();
                    }
                });
        });
    if response.should_close() {
        app.actions.push(Action::CloseDialog);
    }
}

fn buttons(ui: &mut egui::Ui, add_buttons: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        add_buttons,
    );
}

fn duplicate_message(
    locale: Locale,
    playlist_name: &str,
    items: &[crate::api::models::PlayableItem],
    duplicate_uris: &[String],
) -> String {
    let mut seen = std::collections::HashSet::new();
    let names: Vec<&str> = items
        .iter()
        .filter(|item| duplicate_uris.iter().any(|uri| uri == item.uri()))
        .map(crate::api::models::PlayableItem::name)
        .filter(|name| seen.insert(*name))
        .collect();
    let one_item = items.len() == 1;
    let message = match names.as_slice() {
        [] if one_item => {
            // Translators: {playlist} is a playlist name.
            gettext(
                locale,
                "This song is already in “{playlist}”. Add it again?",
            )
        }
        [] => {
            // Translators: {playlist} is a playlist name.
            gettext(
                locale,
                "This song is already in “{playlist}”. Add them anyway?",
            )
        }
        [name] if one_item => {
            // Translators: {name} is a song name and {playlist} a playlist name.
            gettext(locale, "“{name}” is already in “{playlist}”. Add it again?")
                .replace("{name}", name)
                .into()
        }
        [name] => {
            // Translators: {name} is a song name and {playlist} a playlist name.
            gettext(
                locale,
                "“{name}” is already in “{playlist}”. Add them anyway?",
            )
            .replace("{name}", name)
            .into()
        }
        [first, second] => {
            // Translators: {first} and {second} are song names, {playlist} a playlist name.
            gettext(
                locale,
                "“{first}” and “{second}” are already in “{playlist}”. Add them anyway?",
            )
            .replace("{first}", first)
            .replace("{second}", second)
            .into()
        }
        [first, second, rest @ ..] => ngettext(
            locale,
            // Translators: {first} and {second} are song names, {count} is how many more songs are already in the playlist, and {playlist} is a playlist name.
            "“{first}”, “{second}”, and {count} more are already in “{playlist}”. Add them anyway?",
            "“{first}”, “{second}”, and {count} more are already in “{playlist}”. Add them anyway?",
            rest.len() as u32,
        )
        .replace("{first}", first)
        .replace("{second}", second)
        .replace("{count}", &rest.len().to_string())
        .into(),
    };
    message.replace("{playlist}", playlist_name)
}

fn text_field(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    id: &str,
    text: &mut String,
    hint: &str,
    focus: bool,
) -> egui::Response {
    let response = Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            super::widgets::text_edit(
                ui,
                locale,
                egui::TextEdit::singleline(text)
                    .id(egui::Id::new(id))
                    .hint_text(egui::RichText::new(hint).color(palette.dim))
                    .font(theme::regular(14.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    if focus && ui.memory(|memory| memory.focused().is_none()) {
        response.request_focus();
    }
    response
}

fn create_playlist(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let Some(Dialog::CreatePlaylist {
        name,
        description,
        cover,
        public,
        add_uris,
    }) = &mut app.dialog
    else {
        return;
    };
    let busy = app.playlist_busy || cover.request.is_some();
    theme::text(
        ui,
        gettext(locale, "New playlist"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(12.0);
    egui::ScrollArea::vertical()
        .max_height((ui.ctx().content_rect().height() - 190.0).max(100.0))
        .show(ui, |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    let (image, response) =
                        ui.allocate_exact_size(egui::Vec2::splat(96.0), egui::Sense::click());
                    if let Some(selected) = &cover.selection {
                        ui.ctx()
                            .include_bytes(selected.uri.clone(), selected.jpeg.clone());
                        egui::Image::new(selected.uri.clone())
                            .texture_options(crate::images::COVER_TEXTURE)
                            .corner_radius(8)
                            .paint_at(ui, image);
                    } else {
                        ui.painter().rect_filled(image, 8.0, palette.surface_hover);
                        theme::paint_icon(ui, theme::Icon::Music, image, 36.0, palette.secondary);
                    }
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            "Choose playlist cover",
                        )
                    });
                    theme::focus_ring(ui, &response);
                    if response
                        .on_hover_text(gettext(locale, "Change cover"))
                        .clicked()
                    {
                        app.actions
                            .push(Action::ChoosePlaylistCover("new-playlist".into()));
                    }
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        theme::text(
                            ui,
                            gettext(locale, "Name"),
                            theme::medium(13.0),
                            palette.secondary,
                        );
                        text_field(
                            ui,
                            &palette,
                            locale,
                            "playlist-name",
                            name,
                            &gettext(locale, "My playlist"),
                            true,
                        );
                    });
                });
                ui.add_space(12.0);
                Frame::new()
                    .fill(palette.surface)
                    .corner_radius(6)
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        super::widgets::text_edit(
                            ui,
                            locale,
                            egui::TextEdit::multiline(description)
                                .id(egui::Id::new("playlist-description"))
                                .hint_text(gettext(locale, "Optional description"))
                                .font(theme::regular(14.0))
                                .frame(egui::Frame::NONE)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        );
                    });
                ui.add_space(12.0);
                egui::Sides::new().show(
                    ui,
                    |ui| {
                        theme::text(
                            ui,
                            gettext(locale, "Public playlist"),
                            theme::regular(14.0),
                            palette.text,
                        );
                    },
                    |ui| {
                        super::widgets::switch(
                            ui,
                            &palette,
                            &gettext(locale, "Public playlist"),
                            public,
                        );
                    },
                );
            });
            if let Some(error) = &cover.error {
                ui.colored_label(palette.danger, error);
            }
            if !add_uris.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    ngettext(
                        locale,
                        "{count} song will be added.",
                        "{count} songs will be added.",
                        add_uris.len() as u32,
                    )
                    .replace("{count}", &add_uris.len().to_string()),
                );
            }
        });
    ui.add_space(20.0);
    let can_create = !busy && !name.trim().is_empty();
    buttons(ui, |ui| {
        if app.playlist_busy {
            theme::spinner(ui, 18.0, palette.accent);
        } else {
            if ui
                .add_enabled_ui(can_create, |ui| {
                    theme::pill_button(ui, &palette, &gettext(locale, "Create"), true)
                })
                .inner
                .clicked()
            {
                app.actions.push(Action::SubmitCreatePlaylist);
            }
            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                app.actions.push(Action::CloseDialog);
            }
        }
    });
}

fn edit_profile(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let image = if let Some(Dialog::EditProfile { id, .. }) = &app.dialog {
        app.profiles
            .get(id)
            .and_then(|entry| entry.state.get())
            .and_then(|profile| profile.image.clone())
    } else {
        None
    };
    let Some(Dialog::EditProfile { id, name, cover }) = &mut app.dialog else {
        return;
    };
    let busy = cover.request.is_some() || cover.uploading.is_some();
    theme::text(
        ui,
        gettext(locale, "Edit profile"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(16.0);
    ui.add_enabled_ui(!busy, |ui| {
        ui.horizontal(|ui| {
            if let Some(selected) = &cover.selection {
                ui.ctx()
                    .include_bytes(selected.uri.clone(), selected.jpeg.clone());
            }
            let url = cover
                .selection
                .as_ref()
                .map(|cover| cover.uri.as_str())
                .or(image.as_deref());
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(96.0), egui::Sense::hover());
            super::widgets::paint_cover(
                ui,
                &palette,
                url,
                rect,
                48.0,
                theme::Icon::User,
                Some(app.backend.art()),
            );
            if theme::pill_button(ui, &palette, &gettext(locale, "Change photo"), false).clicked() {
                app.actions
                    .push(Action::ChoosePlaylistCover(format!("profile:{id}")));
            }
        });
        ui.add_space(16.0);
        theme::text(
            ui,
            gettext(locale, "Name"),
            theme::medium(13.0),
            palette.secondary,
        );
        text_field(
            ui,
            &palette,
            locale,
            "profile-name",
            name,
            &gettext(locale, "Display name"),
            true,
        );
    });
    if let Some(error) = &cover.error {
        ui.add_space(8.0);
        ui.add(egui::Label::new(egui::RichText::new(error).color(palette.danger)).wrap());
    }
    ui.add_space(20.0);
    let valid = !name.trim().is_empty() && name.chars().count() <= 32;
    buttons(ui, |ui| {
        if busy {
            theme::spinner(ui, 18.0, palette.accent);
        }
        if ui
            .add_enabled_ui(!busy && valid, |ui| {
                theme::pill_button(ui, &palette, &gettext(locale, "Save"), true)
            })
            .inner
            .clicked()
        {
            app.actions.push(Action::SubmitProfile);
        }
        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
            app.actions.push(Action::CloseDialog);
        }
    });
}

fn edit_playlist(app: &mut App, ui: &mut egui::Ui) {
    let existing_image = if let Some(Dialog::EditPlaylist { id, .. }) = &app.dialog {
        app.library
            .playlists
            .get()
            .and_then(|playlists| playlists.iter().find(|playlist| &playlist.id == id))
            .and_then(|playlist| crate::api::models::pick_image(&playlist.images, 100))
            .map(str::to_owned)
    } else {
        None
    };
    let palette = app.palette;
    let locale = app.locale;
    let busy = app.playlist_busy;
    let Some(Dialog::EditPlaylist {
        cover,
        id,
        name,
        description,
        public,
    }) = &mut app.dialog
    else {
        return;
    };
    theme::text(
        ui,
        gettext(locale, "Edit details"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(12.0);
    egui::ScrollArea::vertical()
        .max_height((ui.ctx().content_rect().height() - 210.0).max(100.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(selected) = &cover.selection {
                    ui.ctx()
                        .include_bytes(selected.uri.clone(), selected.jpeg.clone());
                    ui.add(
                        egui::Image::new(selected.uri.clone())
                            .texture_options(crate::images::COVER_TEXTURE)
                            .fit_to_exact_size(egui::vec2(72.0, 72.0))
                            .alt_text(gettext(locale, "Selected playlist cover")),
                    );
                } else if let Some(url) = &existing_image {
                    ui.add(
                        egui::Image::new(url)
                            .texture_options(crate::images::COVER_TEXTURE)
                            .fit_to_exact_size(egui::vec2(72.0, 72.0))
                            .alt_text(gettext(locale, "Current playlist cover")),
                    );
                }
                ui.vertical(|ui| {
                    if cover.request.is_some() || cover.uploading.is_some() {
                        theme::spinner(ui, 18.0, palette.accent);
                        theme::text(
                            ui,
                            if cover.uploading.is_some() {
                                gettext(locale, "Uploading cover…")
                            } else {
                                gettext(locale, "Choosing cover…")
                            },
                            theme::regular(13.0),
                            palette.secondary,
                        );
                    } else {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Change cover"), false)
                            .clicked()
                        {
                            app.actions.push(Action::ChoosePlaylistCover(id.clone()));
                        }
                    }
                });
            });
            if let Some(error) = &cover.error {
                ui.add(egui::Label::new(egui::RichText::new(error).color(palette.text)).wrap());
            }
            ui.add_space(10.0);
            theme::text(
                ui,
                gettext(locale, "Name"),
                theme::medium(13.0),
                palette.secondary,
            );
            text_field(
                ui,
                &palette,
                locale,
                "edit-name",
                name,
                &gettext(locale, "Playlist name"),
                true,
            );
            ui.add_space(10.0);
            theme::text(
                ui,
                gettext(locale, "Description"),
                theme::medium(13.0),
                palette.secondary,
            );
            Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    super::widgets::text_edit(
                        ui,
                        locale,
                        egui::TextEdit::multiline(description)
                            .id(egui::Id::new("edit-description"))
                            .hint_text(
                                egui::RichText::new(gettext(locale, "Optional description"))
                                    .color(palette.dim),
                            )
                            .font(theme::regular(14.0))
                            .frame(egui::Frame::NONE)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                // Unknown shows as off; only a change of the switch is sent, so
                // a playlist nothing has described keeps whatever it was.
                let mut shown = public.unwrap_or(false);
                if super::widgets::switch(
                    ui,
                    &palette,
                    &gettext(locale, "Public playlist"),
                    &mut shown,
                )
                .changed()
                {
                    *public = Some(shown);
                }
                theme::text(
                    ui,
                    gettext(locale, "Public playlist"),
                    theme::regular(14.0),
                    palette.text,
                );
            });
        });
    ui.add_space(20.0);
    let id = id.clone();
    let busy = busy || cover.uploading.is_some() || cover.request.is_some();
    let name_value = name.trim().to_string();
    let description_value = description.trim().to_string();
    let public_value = *public;
    buttons(ui, |ui| {
        if busy {
            theme::spinner(ui, 18.0, palette.accent);
        } else {
            if theme::pill_button(ui, &palette, &gettext(locale, "Save"), true).clicked()
                && !name_value.is_empty()
            {
                app.actions.push(Action::UpdatePlaylist {
                    id: id.clone(),
                    name: name_value.clone(),
                    description: description_value.clone(),
                    public: public_value,
                });
            }
            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                app.actions.push(Action::CloseDialog);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::duplicate_message;
    use crate::api::models::{PlayableItem, Track};
    use crate::i18n::Locale;

    fn song(uri: &str, name: &str) -> PlayableItem {
        PlayableItem::Track(Track {
            uri: uri.into(),
            name: name.into(),
            ..Default::default()
        })
    }

    #[test]
    fn duplicate_dialog_names_the_song() {
        let items = vec![song("spotify:track:honey", "Honey")];
        let message = duplicate_message(
            Locale::English,
            "The best music ever",
            &items,
            &["spotify:track:honey".into()],
        );

        assert_eq!(
            message,
            "“Honey” is already in “The best music ever”. Add it again?"
        );
    }

    #[test]
    fn duplicate_dialog_names_only_the_duplicates_in_a_selection() {
        let items = vec![
            song("spotify:track:honey", "Honey"),
            song("spotify:track:new", "New song"),
        ];
        let message = duplicate_message(
            Locale::English,
            "The best music ever",
            &items,
            &["spotify:track:honey".into()],
        );

        assert_eq!(
            message,
            "“Honey” is already in “The best music ever”. Add them anyway?"
        );
    }
}

/// A page's header cover, as large as the window allows, over the dimmed
/// page. A click anywhere, on the cover or around it, or Esc closes it.
fn cover_art(
    app: &mut App,
    ctx: &egui::Context,
    url: &str,
    shown: Option<&str>,
    title: &str,
    round: bool,
) {
    let palette = app.palette;
    let side = cover_art_side(ctx.content_rect().size());
    let response = egui::Modal::new(egui::Id::new("cover-art"))
        .frame(Frame::new().shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 40,
            spread: 0,
            color: palette.shadow,
        }))
        .backdrop_color(egui::Color32::from_black_alpha(if palette.dark {
            190
        } else {
            150
        }))
        .show(ctx, |ui| {
            let (rect, cover) =
                ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click());
            cover.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, title));
            super::widgets::paint_cover_with_thumbnail(
                ui,
                &palette,
                super::widgets::CoverSources {
                    requested: Some(url),
                    previous: shown,
                    ..Default::default()
                },
                rect,
                if round { side / 2.0 } else { 8.0 },
                theme::Icon::Music,
                Some(app.backend.art()),
            );
            cover.clicked()
        });
    app.dialog_rect = Some(response.response.rect);
    if response.inner || response.should_close() {
        app.actions.push(Action::CloseDialog);
    }
}

/// The enlarged cover's side: as much of the window as leaves a margin
/// around it, and no larger than Spotify's largest artwork, 640 pixels wide.
fn cover_art_side(window: egui::Vec2) -> f32 {
    (window.x.min(window.y) - 96.0).clamp(120.0, 640.0)
}

#[cfg(test)]
mod cover_art_tests {
    use super::cover_art_side;

    #[test]
    fn the_enlarged_cover_fits_the_window_up_to_spotifys_largest_artwork() {
        assert_eq!(cover_art_side(egui::vec2(1240.0, 800.0)), 640.0);
        assert_eq!(cover_art_side(egui::vec2(760.0, 620.0)), 524.0);
        assert_eq!(cover_art_side(egui::vec2(100.0, 100.0)), 120.0);
    }
}
