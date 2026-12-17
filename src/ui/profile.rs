//! Native profiles for the signed-in listener and other Spotify users.
use super::{collection, widgets};
use crate::i18n::{gettext, ngettext};
use crate::{
    app::App,
    model::{Action, Loadable, Page, ProfileSection, RowContext},
    profiles::{Card, Change},
    theme::{self, Icon},
};

impl ProfileSection {
    fn title(self) -> &'static str {
        match self {
            Self::Playlists => "Public playlists",
            Self::Followers => "Followers",
            Self::Following => "Following",
        }
    }

    fn rows(self, profile: &crate::profiles::Profile) -> Option<&[Card]> {
        match self {
            Self::Playlists => profile.playlists.as_deref(),
            Self::Followers => profile.followers.as_deref(),
            Self::Following => profile.follows.as_deref(),
        }
    }
}

fn profile_card(app: &mut App, ui: &mut egui::Ui, row: &Card) {
    let kind = crate::util::uri_kind(&row.uri);
    let card = widgets::card(
        ui,
        app,
        row.image.as_deref(),
        &row.name,
        &gettext(
            app.locale,
            match kind {
                Some("user") => "Profile",
                Some("artist") => "Artist",
                _ => "Playlist",
            },
        ),
        widgets::CardCover {
            circular: matches!(kind, Some("user" | "artist")),
            ..Default::default()
        },
    );
    if card.clicked
        && let Some(page) = Page::from_uri(&row.uri)
    {
        app.actions.push(Action::Open(page));
    }
}

fn shelf(
    app: &mut App,
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    subtitle: Option<&str>,
    rows: Option<&[Card]>,
    destination: Option<Page>,
) {
    let palette = app.palette;
    let locale = app.locale;
    let Some(rows) = rows else {
        theme::section_title(ui, &palette, title);
        theme::subtle(
            ui,
            &palette,
            &gettext(locale, "Spotify did not provide this section."),
        );
        ui.add_space(20.0);
        return;
    };
    if rows.is_empty() {
        theme::section_title(ui, &palette, title);
        theme::subtle(ui, &palette, &gettext(locale, "Nothing to show."));
        ui.add_space(20.0);
        return;
    }
    let cards = |ui: &mut egui::Ui| {
        for row in rows {
            profile_card(app, ui, row);
        }
    };
    if let Some(subtitle) = subtitle {
        widgets::subtitled_shelf(ui, &palette, id, title, subtitle, cards);
    } else if let Some(page) = destination {
        if widgets::linked_shelf(ui, &palette, id, title, &gettext(locale, "Show all"), cards) {
            app.actions.push(Action::Open(page));
        }
    } else {
        widgets::shelf(ui, &palette, id, title, cards);
    }
    ui.add_space(24.0);
}

pub fn show(app: &mut App, ui: &mut egui::Ui, id: &str) {
    let palette = app.palette;
    let locale = app.locale;
    let Some(entry) = app.profiles.get(id) else {
        return;
    };
    let busy = entry.pending.is_some();
    let revision = entry.serial;
    let profile = match &entry.state {
        Loadable::Loaded(profile) => profile.clone(),
        Loadable::Failed(error) => {
            let error = error.clone();
            widgets::error_row(ui, app, &error, Some(Page::Profile(id.into())));
            return;
        }
        _ if !app.network_reachable => {
            widgets::error_row(
                ui,
                app,
                &gettext(
                    locale,
                    "You're offline. Connect to Spotify to load this profile.",
                ),
                Some(Page::Profile(id.into())),
            );
            return;
        }
        _ => {
            widgets::loading_row(ui, &palette, app.locale);
            return;
        }
    };
    let own = app.user_id() == Some(id);
    let counts = [
        profile.follower_count.map(|n| {
            ngettext(
                locale,
                "{count} follower",
                "{count} followers",
                n.min(u32::MAX as u64) as u32,
            )
            .replace("{count}", &crate::util::format_count(n))
        }),
        profile.following_count.map(|n| {
            gettext(locale, "{count} following").replace("{count}", &crate::util::format_count(n))
        }),
    ]
    .into_iter()
    .flatten()
    .map(|label| (label, None))
    .collect();
    collection::hero(
        app,
        ui,
        collection::Hero {
            images: collection::HeroImages {
                image: profile.image.as_deref(),
                thumbnail: profile.image.as_deref(),
                enlarged: profile.image.as_deref(),
                ..Default::default()
            },
            liked: false,
            kind: gettext(locale, "Profile"),
            title: &profile.name,
            description: None,
            byline: counts,
            byline_tooltip: None,
            avatar: None,
            round: true,
        },
    );
    ui.horizontal(|ui| {
        if own {
            if theme::pill_button(ui, &palette, &gettext(locale, "Edit profile"), false).clicked() {
                app.actions
                    .push(Action::ShowDialog(crate::model::Dialog::EditProfile {
                        id: id.into(),
                        name: profile.name.clone(),
                        cover: Default::default(),
                    }));
            }
        } else {
            let unavailable = profile.following.is_none();
            let reason = gettext(locale, "Following is unavailable for this profile. Spotify may restrict following, or its follow status could not be loaded.");
            let mut colors = palette;
            if unavailable {
                colors.accent = palette.dim;
            }
            let response = ui.add_enabled_ui(!busy, |ui| {
                theme::follow_button(
                    ui,
                    &colors,
                    &if profile.following == Some(true) {
                        gettext(locale, "Following")
                    } else {
                        gettext(locale, "Follow")
                    },
                )
            }).inner;
            if response.clicked() {
                if unavailable {
                    app.actions.push(Action::ToastError(reason.clone().into_owned()));
                } else {
                    app.actions.push(Action::ChangeProfile {
                        id: id.into(),
                        change: Change::Follow(profile.following != Some(true)),
                    });
                }
            }
            if unavailable {
                response.on_hover_text(reason);
            }
        }
        let more = theme::icon_button(
            ui,
            Icon::Ellipsis,
            22.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "Profile options"),
        );
        egui::Popup::menu(&more)
            .width(220.0)
            .frame(widgets::menu_frame(&palette))
            .show(|ui| {
                ui.set_width(220.0);
                if own {
                    if widgets::menu_item(
                        ui,
                        &palette,
                        Some(Icon::Settings),
                        &gettext(locale, "Account settings"),
                    ) {
                        app.actions.push(Action::OpenUrl(
                            "https://www.spotify.com/account/overview/".into(),
                        ));
                    }
                } else if widgets::menu_item(
                    ui,
                    &palette,
                    Some(Icon::ExternalLink),
                    &gettext(locale, "Report profile"),
                ) {
                    app.actions.push(Action::OpenUrl(
                        "https://support.spotify.com/article/report-content/".into(),
                    ));
                }
                if widgets::menu_item(
                    ui,
                    &palette,
                    Some(Icon::Share),
                    &gettext(locale, "Copy link to profile"),
                ) {
                    app.actions
                        .push(Action::CopyLink(format!("spotify:user:{id}")));
                }
            });
    });
    ui.add_space(24.0);
    if own {
        if !profile.top_artists.is_empty() {
            let rows: Vec<_> = profile
                .top_artists
                .iter()
                .map(|artist| Card {
                    uri: artist.uri.clone(),
                    name: artist.name.clone(),
                    image: artist.images.first().map(|image| image.url.clone()),
                })
                .collect();
            shelf(
                app,
                ui,
                "Top artists this month",
                &gettext(locale, "Top artists this month"),
                Some(&gettext(locale, "Only visible to you")),
                Some(&rows),
                None,
            );
        }
        if !profile.top_tracks.is_empty() {
            theme::section_title(ui, &palette, &gettext(locale, "Top tracks this month"));
            theme::subtle(ui, &palette, &gettext(locale, "Only visible to you"));
            let items: Vec<_> = profile
                .top_tracks
                .iter()
                .cloned()
                .map(|track| (crate::api::models::PlayableItem::Track(track), None, None))
                .collect();
            let uris = profile
                .top_tracks
                .iter()
                .map(|track| track.uri.clone())
                .collect::<Vec<_>>()
                .into();
            collection::table(
                app,
                ui,
                collection::Table {
                    items: &items,
                    row_offset: 0,
                    pagination: None,
                    context: RowContext::Uris(uris),
                    show_album: true,
                    show_cover: true,
                    show_added: false,
                    show_added_by: false,
                    show_plays: false,
                    page: Page::Profile(id.into()),
                    loading: false,
                    error: None,
                    can_load_more: false,
                    filter: "",
                    items_revision: revision,
                    plays_shown_rows: false,
                },
            );
            ui.add_space(24.0);
        }
    }
    shelf(
        app,
        ui,
        "Public playlists",
        &gettext(locale, "Public playlists"),
        None,
        profile.playlists.as_deref(),
        Some(Page::ProfileSection(id.into(), ProfileSection::Playlists)),
    );
    if profile.recent_artists.is_some() {
        shelf(
            app,
            ui,
            "Recently played artists",
            &gettext(locale, "Recently played artists"),
            None,
            profile.recent_artists.as_deref(),
            None,
        );
    }
    shelf(
        app,
        ui,
        "Followers",
        &gettext(locale, "Followers"),
        None,
        profile.followers.as_deref(),
        Some(Page::ProfileSection(id.into(), ProfileSection::Followers)),
    );
    shelf(
        app,
        ui,
        "Following",
        &gettext(locale, "Following"),
        None,
        profile.follows.as_deref(),
        Some(Page::ProfileSection(id.into(), ProfileSection::Following)),
    );
}

pub fn show_section(app: &mut App, ui: &mut egui::Ui, id: &str, section: ProfileSection) {
    let palette = app.palette;
    let locale = app.locale;
    let page = Page::ProfileSection(id.into(), section);
    theme::section_title(ui, &palette, &gettext(locale, section.title()));
    let Some(entry) = app.profiles.get(id) else {
        app.ensure_loaded(page);
        return;
    };
    let profile = match &entry.state {
        Loadable::Loaded(profile) => profile.clone(),
        Loadable::Failed(error) => {
            let error = error.clone();
            widgets::error_row(ui, app, &error, Some(page));
            return;
        }
        _ if !app.network_reachable => {
            widgets::error_row(
                ui,
                app,
                &gettext(
                    locale,
                    "You're offline. Connect to Spotify to load this profile.",
                ),
                Some(page),
            );
            return;
        }
        _ => {
            widgets::loading_row(ui, &palette, locale);
            return;
        }
    };
    if theme::link(ui, &profile.name, theme::regular(14.0), palette.secondary).clicked() {
        app.actions.push(Action::Open(Page::Profile(id.into())));
    }
    ui.add_space(12.0);
    match section.rows(&profile) {
        None => {
            theme::subtle(
                ui,
                &palette,
                &gettext(locale, "Spotify did not provide this section."),
            );
        }
        Some([]) => {
            theme::subtle(ui, &palette, &gettext(locale, "Nothing to show."));
        }
        Some(rows) if section == ProfileSection::Playlists => widgets::grid(ui, |ui| {
            for row in rows {
                profile_card(app, ui, row);
            }
        }),
        Some(rows) => {
            for row in rows {
                ui.push_id(&row.uri, |ui| social_row(app, ui, row));
            }
        }
    }
}

fn social_row(app: &mut App, ui: &mut egui::Ui, row: &Card) {
    let palette = app.palette;
    let locale = app.locale;
    let Some(page) = Page::from_uri(&row.uri) else {
        return;
    };
    ui.horizontal(|ui| {
        let artist = matches!(page, Page::Artist(_));
        widgets::cover(ui, &palette, row.image.as_deref(), 40.0, 20.0, Icon::User);
        let width = ui.available_width();
        let label = ui.add_sized(
            [(width - 120.0).max(0.0), 40.0],
            egui::Label::new(egui::RichText::new(&row.name).color(palette.text))
                .sense(egui::Sense::click())
                .truncate(),
        );
        if label.clicked() {
            app.actions.push(Action::Open(page.clone()));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if artist {
                if let Some(following) = app.is_saved(&row.uri)
                    && theme::pill_button(
                        ui,
                        &palette,
                        &gettext(locale, if following { "Unfollow" } else { "Follow" }),
                        false,
                    )
                    .clicked()
                {
                    app.actions.push(Action::ToggleSaved(row.uri.clone()));
                }
            } else if let Page::Profile(id) = page
                && app.user_id() != Some(id.as_str())
            {
                let more = theme::icon_button(
                    ui,
                    Icon::Ellipsis,
                    24.0,
                    palette.secondary,
                    palette.text,
                    &gettext(locale, "Profile options"),
                );
                egui::Popup::menu(&more)
                    .frame(widgets::menu_frame(&palette))
                    .show(|ui| {
                        app.ensure_loaded(Page::Profile(id.clone()));
                        let entry = app.profiles.get(&id);
                        match entry.map(|entry| (&entry.state, entry.pending.is_some())) {
                            Some((Loadable::Loaded(profile), false))
                                if profile.following.is_some() =>
                            {
                                let following = profile.following == Some(true);
                                if widgets::menu_item(
                                    ui,
                                    &palette,
                                    None,
                                    &gettext(locale, if following { "Unfollow" } else { "Follow" }),
                                ) {
                                    app.actions.push(Action::ChangeProfile {
                                        id,
                                        change: Change::Follow(!following),
                                    });
                                }
                            }
                            Some((Loadable::Loading, _)) | Some((_, true)) => {
                                widgets::loading_row(ui, &palette, locale)
                            }
                            _ => {
                                theme::subtle(
                                    ui,
                                    &palette,
                                    &gettext(locale, "Following is unavailable for this profile."),
                                );
                            }
                        }
                    });
            }
        });
    });
}
