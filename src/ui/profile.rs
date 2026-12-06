//! Native profiles for the signed-in listener and other Spotify users.
use super::{collection, widgets};
use crate::i18n::{gettext, ngettext};
use crate::{
    app::App,
    model::{Action, Loadable, Page, RowContext},
    profiles::{Card, Change},
    theme::{self, Icon},
};

fn shelf(
    app: &mut App,
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    subtitle: Option<&str>,
    rows: Option<&[Card]>,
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
            let circular =
                row.uri.starts_with("spotify:user:") || row.uri.starts_with("spotify:artist:");
            let card = widgets::card(
                ui,
                app,
                row.image.as_deref(),
                &row.name,
                &if row.uri.starts_with("spotify:user:") {
                    gettext(locale, "Profile")
                } else if circular {
                    gettext(locale, "Artist")
                } else {
                    gettext(locale, "Playlist")
                },
                widgets::CardCover {
                    circular,
                    ..Default::default()
                },
            );
            if card.clicked
                && let Some(page) = Page::from_uri(&row.uri)
            {
                app.actions.push(Action::Open(page));
            }
        }
    };
    if let Some(subtitle) = subtitle {
        widgets::subtitled_shelf(ui, &palette, id, title, subtitle, cards);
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
    );
    if profile.recent_artists.is_some() {
        shelf(
            app,
            ui,
            "Recently played artists",
            &gettext(locale, "Recently played artists"),
            None,
            profile.recent_artists.as_deref(),
        );
    }
    shelf(
        app,
        ui,
        "Followers",
        &gettext(locale, "Followers"),
        None,
        profile.followers.as_deref(),
    );
    shelf(
        app,
        ui,
        "Following",
        &gettext(locale, "Following"),
        None,
        profile.follows.as_deref(),
    );
}
