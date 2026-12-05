//! First-run sign-in and playback setup. Secrets never enter persisted UI state.
use crate::app::App;
use crate::backend::{AuthStatus, LocalPlayback};
use crate::i18n::gettext;
use crate::model::Action;
use egui::{RichText, Vec2};

#[derive(Default)]
pub struct AddAccount {
    pub serial: u64,
    pub busy: bool,
    pub added: Option<(String, String)>,
    pub error: Option<String>,
    pub confirm_switch: bool,
}

pub fn add_account_modal(app: &mut App, ctx: &egui::Context) {
    let Some(flow) = &app.add_account else {
        return;
    };
    if flow.added.is_some() {
        ctx.data_mut(|data| {
            data.remove::<String>(egui::Id::new(("add-account-sign-in", "cookie-value")))
        });
    }
    let palette = crate::theme::Palette::dark();
    let busy = flow.busy;
    let added = flow.added.clone();
    let error = flow.error.clone();
    let confirm_switch = flow.confirm_switch;
    let mut cancel = false;
    let modal = egui::Modal::new(egui::Id::new("add-account"))
        .frame(content_frame(&palette, 32.0))
        .show(ctx, |ui| {
            crate::theme::apply_local(ui, &palette);
            ui.set_width(416.0_f32.min((ctx.content_rect().width() - 96.0).max(120.0)));
            let close_rect = egui::Rect::from_min_size(
                egui::pos2(ui.max_rect().right() - 12.0, ui.max_rect().top() - 20.0),
                Vec2::splat(32.0),
            );
            let mut close_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("add-account-close")
                    .max_rect(close_rect),
            );
            if crate::theme::icon_button(
                &mut close_ui,
                crate::theme::Icon::X,
                20.0,
                palette.secondary,
                palette.text,
                &gettext(app.locale, "Close"),
            )
            .clicked()
            {
                cancel = true;
            }
            ui.vertical_centered(|ui| {
                let (portrait, _) = ui.allocate_exact_size(Vec2::splat(72.0), egui::Sense::hover());
                if let Some((id, _)) = &added {
                    let image = app
                        .user_images
                        .get(id)
                        .and_then(Option::as_deref)
                        .or_else(|| {
                            app.saved_accounts
                                .iter()
                                .find(|account| &account.id == id)
                                .and_then(|account| account.image.as_deref())
                        });
                    super::widgets::paint_cover(
                        ui,
                        &palette,
                        image,
                        portrait,
                        36.0,
                        crate::theme::Icon::User,
                        Some(app.backend.art()),
                    );
                } else {
                    crate::theme::logo(ui, portrait.center(), 56.0);
                }
                ui.add_space(16.0);
                if let Some((id, name)) = &added {
                    let display_name = if name.trim().is_empty() || name == id {
                        gettext(app.locale, "Spotify account")
                    } else {
                        std::borrow::Cow::Borrowed(name.as_str())
                    };
                    ui.label(RichText::new(display_name).size(24.0).strong());
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(gettext(app.locale, "Account added"))
                            .size(16.0)
                            .color(palette.accent),
                    );
                    ui.add_space(12.0);
                    if app.user.is_none() {
                        if action_button(
                            ui,
                            &palette,
                            &gettext(app.locale, "Continue"),
                            Some(crate::theme::Icon::ArrowRight),
                            true,
                            true,
                            true,
                        ) {
                            app.actions.push(Action::CloseAddAccount);
                            app.actions.push(Action::SwitchAccount(id.clone()));
                        }
                    } else {
                        ui.label(if confirm_switch {
                            gettext(
                                app.locale,
                                "Switching accounts stops the current account’s playback.",
                            )
                        } else {
                            gettext(
                                app.locale,
                                "Keep listening with your current account, or switch to this one.",
                            )
                        });
                        ui.add_space(16.0);
                        let back = if confirm_switch {
                            gettext(app.locale, "Back")
                        } else {
                            gettext(app.locale, "Keep listening")
                        };
                        let next = if confirm_switch {
                            gettext(app.locale, "Confirm switch")
                        } else {
                            gettext(app.locale, "Switch now")
                        };
                        let enabled = confirm_switch || app.user_id() != Some(id.as_str());
                        let back_icon = Some(if confirm_switch {
                            crate::theme::Icon::ChevronLeft
                        } else {
                            crate::theme::Icon::Play
                        });
                        let next_icon = Some(if confirm_switch {
                            crate::theme::Icon::Check
                        } else {
                            crate::theme::Icon::User
                        });
                        let (back_clicked, next_clicked) = if ui.available_width() >= 360.0 {
                            ui.columns(2, |columns| {
                                (
                                    action_button(
                                        &mut columns[0],
                                        &palette,
                                        &back,
                                        back_icon,
                                        true,
                                        false,
                                        true,
                                    ),
                                    action_button(
                                        &mut columns[1],
                                        &palette,
                                        &next,
                                        next_icon,
                                        enabled,
                                        true,
                                        true,
                                    ),
                                )
                            })
                        } else {
                            let next_clicked =
                                action_button(ui, &palette, &next, next_icon, enabled, true, true);
                            ui.add_space(8.0);
                            let back_clicked =
                                action_button(ui, &palette, &back, back_icon, true, false, true);
                            (back_clicked, next_clicked)
                        };
                        if back_clicked {
                            if confirm_switch {
                                app.actions.push(Action::ConfirmAddedAccountSwitch(false));
                            } else {
                                cancel = true;
                            }
                        }
                        if next_clicked {
                            if confirm_switch {
                                app.actions.push(Action::CloseAddAccount);
                                app.actions.push(Action::SwitchAccount(id.clone()));
                            } else {
                                app.actions.push(Action::ConfirmAddedAccountSwitch(true));
                            }
                        }
                    }
                } else {
                    ui.label(
                        RichText::new(gettext(
                            app.locale,
                            if busy {
                                "Adding account"
                            } else {
                                "Add account"
                            },
                        ))
                        .size(26.0)
                        .strong(),
                    );
                    ui.add_space(12.0);
                    if !busy {
                        ui.label(gettext(app.locale, "Choose how you want to sign in."));
                        ui.add_space(8.0);
                    }
                    if app.user.is_some() {
                        ui.label(gettext(
                            app.locale,
                            "Your music will keep playing while you sign in.",
                        ));
                    }
                    ui.add_space(24.0);
                    if let Some((intent, value)) = sign_in_controls(
                        ui,
                        &palette,
                        app.locale,
                        busy,
                        false,
                        "add-account-sign-in",
                    ) {
                        match intent {
                            SignInIntent::Browser => {
                                app.actions.push(Action::AddAccountLogin(None))
                            }
                            SignInIntent::Cookie => {
                                app.actions.push(Action::AddAccountLogin(Some(value)))
                            }
                            SignInIntent::Cancel => cancel = true,
                        }
                    }
                    if let Some(error) = &error {
                        ui.colored_label(palette.danger, error);
                    }
                    ui.add_space(12.0);
                }
                ui.add_space(8.0);
            });
        });
    crate::theme::apply(ctx, &app.palette);
    if cancel || modal.should_close() {
        ctx.data_mut(|data| {
            data.remove::<String>(egui::Id::new(("add-account-sign-in", "cookie-value")))
        });
        app.actions.push(Action::CloseAddAccount);
    }
}

pub use crate::settings::SetupStep as Setup;

fn content_frame(palette: &crate::theme::Palette, padding: f32) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.window.gamma_multiply(0.97))
        .stroke(egui::Stroke::new(1.0, palette.outline))
        .corner_radius(18.0)
        .inner_margin(padding)
}

fn centered(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    onboarding_shell(ui, "session", 420.0, None, content);
}

fn onboarding_shell(
    ui: &mut egui::Ui,
    screen: &str,
    max_width: f32,
    backdrop: Option<crate::theme::Palette>,
    content: impl FnOnce(&mut egui::Ui),
) {
    let mut panel = egui::CentralPanel::default();
    if backdrop.is_some() {
        panel = panel.frame(egui::Frame::central_panel(ui.style()).inner_margin(0.0));
    }
    panel.show(ui, |ui| {
        let id = ui.id().with(("onboarding-height", screen));
        let height = ui
            .ctx()
            .data(|data| data.get_temp::<f32>(id))
            .unwrap_or(440.0);
        let available = ui.available_size();
        if let Some(palette) = &backdrop {
            artwork_wall(ui, palette);
        }
        let width = max_width.min((available.x - 32.0).max(120.0));
        egui::ScrollArea::vertical()
            .id_salt(("onboarding-scroll", screen))
            .show(ui, |ui| {
                ui.add_space(((available.y - height) / 2.0).max(16.0));
                ui.horizontal(|ui| {
                    ui.add_space(((available.x - width) / 2.0).max(0.0));
                    let response = ui.allocate_ui_with_layout(
                        Vec2::new(width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            if let Some(palette) = &backdrop {
                                crate::theme::apply_local(ui, palette);
                                let padding = if width < 400.0 { 20.0 } else { 32.0 };
                                content_frame(palette, padding).show(ui, |ui| {
                                    ui.set_width((width - padding * 2.0).max(0.0));
                                    ui.spacing_mut().item_spacing.y = 10.0;
                                    content(ui);
                                });
                            } else {
                                content(ui);
                            }
                        },
                    );
                    let measured = response.response.rect.height();
                    if (height - measured).abs() > 0.5 {
                        ui.ctx().data_mut(|data| data.insert_temp(id, measured));
                        ui.ctx().request_repaint();
                    }
                });
            });
    });
}

#[derive(Clone, Copy)]
enum SignInIntent {
    Browser,
    Cookie,
    Cancel,
}

fn cookie_instructions(locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
    gettext(
        locale,
        "1. Sign in at open.spotify.com in your browser.\n2. Open Developer Tools (F12, or Cmd+Option+I on macOS).\n3. In Application (Chrome, Edge or Brave) or Storage (Firefox), open Cookies and select open.spotify.com.\n4. Copy the value of sp_dc and paste it here.\n\nTreat this cookie like a password. Never share it. SpotDesk saves it in your system credential store.",
    )
}

fn cookie_info(ui: &mut egui::Ui, palette: &crate::theme::Palette, locale: crate::i18n::Locale) {
    let help = cookie_instructions(locale);
    let width = 420.0_f32.min((ui.ctx().content_rect().width() - 48.0).max(120.0));
    let show_help = |ui: &mut egui::Ui| {
        crate::theme::apply_local(ui, palette);
        ui.set_width(width);
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.add(egui::Label::new(help.as_ref()).wrap());
        });
    };
    let response = ui.add(
        egui::Button::new(crate::theme::Icon::Info.image(palette.secondary, 18.0))
            .frame(false)
            .min_size(Vec2::splat(18.0 + crate::theme::ICON_BUTTON_PAD)),
    );
    crate::theme::focus_ring(ui, &response);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            gettext(locale, "How to get your session cookie"),
        )
    });
    let frame = super::widgets::menu_frame(palette);
    let pinned = egui::Popup::from_toggle_button_response(&response)
        .frame(frame)
        .gap(4.0)
        .width(width)
        .show(show_help)
        .is_some();
    if !pinned && egui::Tooltip::should_show_tooltip(&response, true) {
        egui::Popup::from_response(&response)
            .kind(egui::PopupKind::Tooltip)
            .frame(frame)
            .gap(4.0)
            .width(width)
            .show(show_help);
    }
}

fn sign_in_controls(
    ui: &mut egui::Ui,
    palette: &crate::theme::Palette,
    locale: crate::i18n::Locale,
    busy: bool,
    retry: bool,
    salt: &str,
) -> Option<(SignInIntent, String)> {
    let method_id = egui::Id::new((salt, "cookie-sign-in"));
    let value_id = egui::Id::new((salt, "cookie-value"));
    if busy {
        let cookie = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(method_id))
            .unwrap_or(false);
        let mut cancel = false;
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            ui.spinner();
            ui.label(gettext(locale, if cookie { "Checking your account…" } else { "Complete sign-in in the Spotify window. It closes automatically after verification." }));
            ui.add_space(8.0);
            if salt != "add-account-sign-in" {
                cancel = secondary(ui, palette, &gettext(locale, "Cancel"));
            }
        });
        if cancel {
            ui.ctx().data_mut(|data| data.remove::<String>(value_id));
            return Some((SignInIntent::Cancel, String::new()));
        }
        return None;
    }
    let open_id = egui::Id::new((salt, "cookie-open"));
    let open = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(open_id))
        .unwrap_or(false);
    if action_button(
        ui,
        palette,
        &gettext(
            locale,
            if retry {
                "Try again"
            } else {
                "Sign in with Spotify"
            },
        ),
        Some(crate::theme::Icon::Spotify),
        true,
        !open,
        true,
    ) {
        ui.ctx().data_mut(|data| data.insert_temp(method_id, false));
        return Some((SignInIntent::Browser, String::new()));
    }
    ui.add_space(if open { 16.0 } else { 8.0 });
    if !open {
        if action_button(
            ui,
            palette,
            &gettext(locale, "Enter cookies instead"),
            Some(crate::theme::Icon::Cookie),
            true,
            false,
            true,
        ) {
            ui.ctx().data_mut(|data| {
                data.insert_temp(open_id, true);
                data.insert_temp(egui::Id::new((salt, "cookie-focus")), true);
            });
        }
        return None;
    }
    ui.horizontal(|ui| {
        ui.label(gettext(locale, "Spotify session cookie"));
        cookie_info(ui, palette, locale);
    });
    ui.add_space(6.0);
    let mut cookie = ui
        .ctx()
        .data(|data| data.get_temp::<String>(value_id))
        .unwrap_or_default();
    let edit = ui.add_sized(
        Vec2::new(ui.available_width(), 52.0),
        egui::TextEdit::singleline(&mut cookie)
            .password(true)
            .char_limit(8192)
            .frame(secret_frame(palette))
            .hint_text(gettext(locale, "Paste sp_dc cookie")),
    );
    edit.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::TextEdit,
            ui.is_enabled(),
            gettext(locale, "Spotify session cookie"),
        )
    });
    crate::theme::focus_ring(ui, &edit);
    if ui
        .ctx()
        .data_mut(|data| data.remove_temp::<bool>(egui::Id::new((salt, "cookie-focus"))))
        .unwrap_or(false)
    {
        edit.request_focus();
    }
    ui.add_space(16.0);
    let submitted = action_button(
        ui,
        palette,
        &gettext(locale, "Proceed"),
        Some(crate::theme::Icon::ArrowRight),
        !cookie.trim().is_empty(),
        true,
        true,
    ) || (edit.lost_focus()
        && ui.input(|input| input.key_pressed(egui::Key::Enter)));
    let value = cookie.trim().to_owned();
    ui.ctx().data_mut(|data| data.insert_temp(value_id, cookie));
    if submitted && !value.is_empty() {
        ui.ctx().data_mut(|data| data.insert_temp(method_id, true));
        Some((SignInIntent::Cookie, value))
    } else {
        None
    }
}

fn secret_frame(palette: &crate::theme::Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.outline))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::symmetric(14, 14))
}

fn action_button(
    ui: &mut egui::Ui,
    palette: &crate::theme::Palette,
    text: &str,
    icon: Option<crate::theme::Icon>,
    enabled: bool,
    primary: bool,
    full_width: bool,
) -> bool {
    let response = ui
        .scope(|ui| {
            let ink = if primary {
                palette.on_primary()
            } else {
                palette.text
            };
            let visuals = &mut ui.style_mut().visuals.widgets;
            for (state, fill) in [
                (
                    &mut visuals.inactive,
                    if primary {
                        palette.primary()
                    } else {
                        palette.surface
                    },
                ),
                (
                    &mut visuals.hovered,
                    if primary {
                        palette.primary_hover()
                    } else {
                        palette.surface_hover
                    },
                ),
                (
                    &mut visuals.active,
                    if primary {
                        palette.primary_pressed()
                    } else {
                        palette.surface_active
                    },
                ),
            ] {
                state.weak_bg_fill = fill;
                state.bg_fill = fill;
                state.fg_stroke.color = ink;
                state.bg_stroke =
                    egui::Stroke::new(1.0, if primary { fill } else { palette.outline });
            }
            let label_width = ui
                .painter()
                .layout_no_wrap(text.to_owned(), egui::FontId::proportional(15.0), ink)
                .size()
                .x;
            let width = if full_width {
                ui.available_width()
            } else {
                (label_width
                    + ui.spacing().button_padding.x * 2.0
                    + if icon.is_some() { 32.0 } else { 0.0 }
                    + 8.0)
                    .max(80.0)
            };
            let text = RichText::new(text).size(15.0).strong();
            let button = if let Some(icon) = icon {
                egui::Button::new((icon.image(ink, 24.0), text))
            } else {
                egui::Button::new(text)
            };
            ui.allocate_ui_with_layout(
                Vec2::new(width, 48.0),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.add_enabled(
                        enabled,
                        button
                            .wrap_mode(egui::TextWrapMode::Extend)
                            .corner_radius(24.0)
                            .min_size(Vec2::new(width, 48.0)),
                    )
                },
            )
            .inner
        })
        .inner;
    crate::theme::focus_ring(ui, &response);
    response.clicked()
}

fn secondary(ui: &mut egui::Ui, palette: &crate::theme::Palette, text: &str) -> bool {
    action_button(ui, palette, text, None, true, false, false)
}

fn progress(
    ui: &mut egui::Ui,
    locale: crate::i18n::Locale,
    step: Setup,
    premium: Option<bool>,
    palette: &crate::theme::Palette,
) {
    ui.vertical_centered(|ui| {
        if step == Setup::Ready {
            let color = palette.success();
            let gap = ui.spacing().item_spacing.x;
            let text = ui.painter().layout(
                gettext(locale, "Setup complete").into_owned(),
                crate::theme::regular(12.0),
                color,
                (ui.available_width() - 24.0 - 16.0 - gap).max(1.0),
            );
            let content_width = 16.0 + gap + text.size().x;
            let badge_width = content_width + 24.0;
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - badge_width) / 2.0).max(0.0));
                egui::Frame::new()
                    .fill(color.gamma_multiply(0.12))
                    .corner_radius(127.0)
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.set_width(content_width);
                        ui.horizontal(|ui| {
                            ui.add(crate::theme::Icon::CircleCheck.image(color, 16.0));
                            ui.add(egui::Label::new(text));
                        });
                    });
            });
        } else if let Some(premium) = premium {
            let (number, total) = step.progress(premium);
            ui.small(
                gettext(locale, "Step {step} of {total}")
                    .replace("{step}", &number.to_string())
                    .replace("{total}", &total.to_string()),
            );
        } else {
            ui.small(gettext(locale, "Sign in"));
        }
    });
    ui.add_space(12.0);
}

fn heading(ui: &mut egui::Ui, title: &str, description: &str) {
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(26.0).strong());
        if !description.is_empty() {
            ui.label(description);
        }
    });
    ui.add_space(20.0);
}

fn primary(ui: &mut egui::Ui, palette: &crate::theme::Palette, text: &str, enabled: bool) -> bool {
    action_button(ui, palette, text, None, enabled, true, true)
}

pub fn restoring(app: &mut App, ui: &mut egui::Ui) {
    if let AuthStatus::Failed(message) = &app.auth {
        let message = message.clone();
        centered(ui, |ui| {
            ui.heading(gettext(app.locale, "Couldn't restore your session"));
            ui.label(gettext(app.locale, "SpotDesk could not reconnect to your account and player. Try again, or check the technical details."));
            ui.add_space(12.0);
            egui::CollapsingHeader::new(gettext(app.locale, "Technical details")).show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(180.0)
                    .show(ui, |ui| {
                        ui.label(&message);
                    });
            });
            ui.add_space(16.0);
            if primary(ui, &app.palette, &gettext(app.locale, "Retry"), true) {
                app.actions.push(Action::RestartEngine);
            }
            if ui.link(gettext(app.locale, "Sign out")).clicked() {
                app.actions.push(Action::SignOut);
            }
        });
        return;
    }
    egui::CentralPanel::default().show(ui, |ui| {
        let switching = app.switching_account.is_some();
        let height_id = egui::Id::new(("session-loading-height", switching));
        let height = ui
            .ctx()
            .data(|data| data.get_temp::<f32>(height_id))
            .unwrap_or(if switching { 176.0 } else { 140.0 });
        let size = Vec2::new(380.0_f32.min(ui.available_width()), height);
        let rect = egui::Rect::from_center_size(ui.max_rect().center(), size);
        let response = ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Center)),
            |ui| {
                if let Some(name) = &app.switching_account {
                    let ring = crate::theme::spinner(ui, 88.0, app.palette.accent);
                    super::widgets::paint_cover(
                        ui,
                        &app.palette,
                        app.switching_account_image.as_deref(),
                        ring.rect.shrink(8.0),
                        36.0,
                        crate::theme::Icon::User,
                        Some(app.backend.art()),
                    );
                    ui.add_space(16.0);
                    ui.heading("Switching session with…");
                    ui.add_space(4.0);
                    crate::theme::text(ui, name, crate::theme::bold(28.0), app.palette.text);
                } else {
                    crate::theme::spinner(ui, 48.0, app.palette.accent);
                    ui.add_space(16.0);
                    ui.heading("Restoring your session…");
                    ui.label("Loading your account and reconnecting playback.");
                }
            },
        );
        let measured = response.response.rect.height();
        if (measured - height).abs() > 0.5 {
            ui.ctx()
                .data_mut(|data| data.insert_temp(height_id, measured));
            ui.ctx().request_repaint();
        }
    });
}

fn welcome_accounts(app: &mut App, ui: &mut egui::Ui, connecting: bool) {
    let palette = app.palette;
    egui::Frame::new()
        .fill(palette.surface)
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            for (index, account) in app.saved_accounts.clone().iter().enumerate() {
                if index > 0 {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);
                }
                let selected = app.switching_account_id.as_deref() == Some(account.id.as_str());
                let failed = selected && matches!(app.auth, AuthStatus::Failed(_));
                ui.push_id(&account.id, |ui| {
                    ui.horizontal(|ui| {
                        let (avatar, _) =
                            ui.allocate_exact_size(Vec2::splat(32.0), egui::Sense::hover());
                        super::widgets::paint_cover(
                            ui,
                            &palette,
                            account.image.as_deref(),
                            avatar,
                            16.0,
                            crate::theme::Icon::User,
                            Some(app.backend.art()),
                        );
                        let action_label = if connecting && selected {
                            gettext(app.locale, "Connecting…")
                        } else if failed {
                            gettext(app.locale, "Try again")
                        } else {
                            gettext(app.locale, "Log in")
                        };
                        let action_width =
                            crate::theme::soft_button_width(ui, &action_label) + 40.0;
                        let name_width =
                            (ui.available_width() - action_width - ui.spacing().item_spacing.x)
                                .max(1.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(name_width, 32.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(&account.name).strong())
                                        .truncate(),
                                );
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if connecting && selected {
                                ui.spinner();
                                ui.label(gettext(app.locale, "Connecting…"));
                            } else {
                                ui.add_enabled_ui(!connecting, |ui| {
                                    let label = &action_label;
                                    let response = crate::theme::pill_button_icon(
                                        ui,
                                        &palette,
                                        label,
                                        true,
                                        Some(crate::theme::Icon::ArrowRight),
                                    )
                                    .on_hover_text(format!("{} {}", label, account.name));
                                    if response.clicked() {
                                        app.actions.push(Action::SwitchAccount(account.id.clone()));
                                    }
                                });
                            }
                        });
                    });
                    if failed {
                        ui.add_space(8.0);
                        ui.colored_label(
                            palette.danger,
                            gettext(app.locale, "Couldn’t connect to this account. Try again."),
                        );
                        if let AuthStatus::Failed(error) = &app.auth {
                            egui::CollapsingHeader::new(gettext(app.locale, "Technical details"))
                                .show(ui, |ui| {
                                    egui::ScrollArea::vertical()
                                        .max_height(140.0)
                                        .show(ui, |ui| {
                                            ui.label(error);
                                        });
                                });
                        }
                    }
                });
            }
        });
}

pub fn show(app: &mut App, ui: &mut egui::Ui, connecting: bool) {
    update_wall_video(app, ui.ctx());
    onboarding_shell(ui, "sign-in", 480.0, Some(app.palette), |ui| {
        ui.vertical_centered(|ui| {
            let title = gettext(app.locale, "Welcome to {app}");
            let (before, after) = title.split_once("{app}").unwrap_or((title.as_ref(), ""));
            let mut job = egui::text::LayoutJob::default();
            for (text, color) in [
                (before, app.palette.text),
                ("SpotDesk", app.palette.primary()),
                (after, app.palette.text),
            ] {
                job.append(
                    text,
                    0.0,
                    egui::TextFormat {
                        font_id: crate::theme::bold(32.0),
                        color,
                        ..Default::default()
                    },
                );
            }
            job.halign = egui::Align::Center;
            ui.label(job);
            ui.add_space(4.0);
            ui.label(
                RichText::new(gettext(
                    app.locale,
                    "Your Spotify. Your way.\nSign in to make yourself at home.",
                ))
                .size(15.0)
                .color(app.palette.secondary),
            );
        });
        ui.add_space(20.0);
        if app.user.is_none() && !app.saved_accounts.is_empty() {
            welcome_accounts(app, ui, connecting);
            ui.add_space(20.0);
            if action_button(
                ui,
                &app.palette,
                &gettext(app.locale, "Add another account"),
                Some(crate::theme::Icon::Plus),
                !connecting,
                false,
                true,
            ) {
                app.actions.push(Action::AddAccount);
            }
            return;
        }
        if app.user.is_some() {
            if primary(ui, &app.palette, &gettext(app.locale, "Continue"), true) {
                let premium = app
                    .user
                    .as_ref()
                    .is_some_and(|user| user.product.as_deref() == Some("premium"));
                app.actions
                    .push(Action::SetupStep(Setup::after_login(premium)));
            }
            return;
        }
        if let Some((intent, value)) = sign_in_controls(
            ui,
            &app.palette,
            app.locale,
            connecting,
            matches!(app.auth, AuthStatus::Failed(_)),
            "onboarding-sign-in",
        ) {
            app.actions.push(match intent {
                SignInIntent::Browser => Action::SpotifyLogin,
                SignInIntent::Cookie => Action::SpotifyCookie(value),
                SignInIntent::Cancel => Action::CancelSignIn,
            });
        }
        if let AuthStatus::Failed(message) = &app.auth {
            ui.add_space(12.0);
            ui.colored_label(app.palette.danger, message);
        }
    });
}

fn soloist_key_id(app: &App) -> egui::Id {
    egui::Id::new(("setup-soloist-key", app.user_id()))
}

pub fn setup(app: &mut App, ui: &mut egui::Ui) {
    update_wall_video(app, ui.ctx());
    ui.ctx().data_mut(|data| {
        data.remove::<String>(egui::Id::new(("onboarding-sign-in", "cookie-value")))
    });
    let screen = format!("{:?}", app.setup);
    let premium = app
        .user
        .as_ref()
        .is_some_and(|user| user.product.as_deref() == Some("premium"));
    let width = match app.setup {
        Setup::Soloist | Setup::Web if premium => 640.0,
        Setup::Personalize => 680.0,
        _ => 480.0,
    };
    onboarding_shell(ui, &screen, width, Some(app.palette), |ui| {
        let palette = app.palette;
        let locale = app.locale;
        let step = app.setup;
        if step != Setup::Soloist {
            ui.ctx()
                .data_mut(|data| data.remove::<String>(soloist_key_id(app)));
        }
        if step != Setup::Ready {
            ui.ctx()
                .data_mut(|data| data.remove::<f64>(egui::Id::new("onboarding-celebration-start")));
        }
        if step == Setup::Ready && !app.local_ready {
            ui.vertical_centered(|ui| {
                ui.small(gettext(locale, "Playback needs attention"));
            });
            ui.add_space(12.0);
        } else {
            progress(ui, locale, step, Some(premium), &palette);
        }
        match step {
            Setup::Soloist | Setup::Web => {
                let mut next = None;
                let preparing = app.setup_download
                    || matches!(
                        app.local_playback,
                        LocalPlayback::Connecting | LocalPlayback::Authorizing
                    );
                if !premium {
                    heading(
                        ui,
                        &gettext(locale, "Connecting your account"),
                        &gettext(locale, "Setting up Spotify Web playback."),
                    );
                    if preparing {
                        ui.vertical_centered(|ui| {
                            ui.spinner();
                            ui.label(gettext(locale, "Connecting playback…"));
                        });
                    } else {
                        next = Some(if app.local_ready {
                            (
                                gettext(locale, "Continue"),
                                Action::SetupStep(Setup::Personalize),
                                true,
                            )
                        } else {
                            (gettext(locale, "Retry"), Action::SkipSoloist, true)
                        });
                    }
                } else {
                    heading(
                        ui,
                        &gettext(locale, "Choose playback"),
                        &gettext(
                            locale,
                            if app
                                .setup_requirements
                                .as_ref()
                                .is_none_or(|requirements| requirements.native_supported)
                            {
                                "Native is recommended for your Premium account."
                            } else {
                                "Use Web playback on this computer."
                            },
                        ),
                    );
                    if preparing {
                        ui.vertical_centered(|ui| {
                            if app.setup_download {
                                ui.strong(gettext(locale, "Downloading Native playback…"));
                                if let Some((received, Some(total))) = app.setup_download_progress.filter(|(_, total)| total.is_some_and(|total| total > 0)) {
                                    let fraction = (received as f64 / total as f64).clamp(0.0, 1.0) as f32;
                                    ui.add(egui::ProgressBar::new(fraction).show_percentage());
                                } else { ui.spinner(); }
                            } else {
                                ui.spinner();
                                let stage = if step == Setup::Soloist { app.setup_native_stage } else { None };
                                ui.strong(gettext(locale, match stage {
                                    Some(spotcore::NativeSetupStage::Starting) => "Starting Native playback…",
                                    Some(spotcore::NativeSetupStage::Pairing) => "Waiting for Spotify pairing…",
                                    Some(spotcore::NativeSetupStage::Verifying) => "Verifying playback…",
                                    None => "Connecting playback…",
                                }));
                                if stage == Some(spotcore::NativeSetupStage::Pairing) {
                                    ui.label(gettext(locale, "Open Spotify’s mobile or desktop app using this account on the same network. Select SpotDesk from the device picker when it appears, and keep Spotify open while we verify pairing."));
                                }
                            }
                            ui.add_space(12.0);
                            if secondary(ui, &palette, &gettext(locale, "Cancel")) {
                                app.actions.push(Action::CancelPlaybackSetup);
                            }
                        });
                    } else {
                        let native_available = app
                            .setup_requirements
                            .as_ref()
                            .is_none_or(|requirements| requirements.native_supported);
                        playback_choices(app, ui, native_available);
                        ui.add_space(16.0);
                        ui.separator();
                        ui.add_space(12.0);
                        next = Some(playback_details(app, ui, native_available));
                    }
                }
                let failure = match &app.local_playback {
                    LocalPlayback::Failed(error) => Some(error.as_str()),
                    _ => app.sdk_native_fallback.as_deref(),
                };
                if let Some(error) = failure {
                    ui.colored_label(palette.danger, gettext(locale, if step == Setup::Soloist {
                        "Native playback could not connect. Check your key and Spotify connection, then try again."
                    } else { "Web playback could not connect. Check your browser’s protected-content support and try again." }));
                    egui::CollapsingHeader::new(gettext(locale, "Technical details")).show(
                        ui,
                        |ui| {
                            ui.label(error);
                        },
                    );
                }
                if !preparing {
                    if let Some((label, action, enabled)) = next {
                        setup_footer(
                            app,
                            ui,
                            Setup::SignIn,
                            None,
                            Some((label.as_ref(), action)),
                            enabled,
                        );
                    } else {
                        setup_footer(app, ui, Setup::SignIn, None, None, true);
                    }
                }
            }
            Setup::Personalize => {
                heading(
                    ui,
                    &gettext(locale, "Make it yours"),
                    &gettext(
                        locale,
                        "Choose your look. You can change these settings later.",
                    ),
                );
                ui.label(gettext(locale, "Theme"));
                onboarding_theme_picker(app, ui);
                ui.add_space(16.0);
                if ui.available_width() >= 520.0 {
                    ui.columns(2, |columns| {
                        columns[0].label(gettext(locale, "Colour mode"));
                        colour_mode_picker(app, &mut columns[0]);
                        onboarding_accent_picker(app, &mut columns[1]);
                    });
                } else {
                    ui.label(gettext(locale, "Colour mode"));
                    colour_mode_picker(app, ui);
                    ui.add_space(12.0);
                    onboarding_accent_picker(app, ui);
                }
                let back = if premium {
                    if app.sdk_native {
                        Setup::Soloist
                    } else {
                        Setup::Web
                    }
                } else {
                    Setup::SignIn
                };
                setup_footer(
                    app,
                    ui,
                    back,
                    None,
                    Some((
                        &gettext(locale, "Continue"),
                        Action::SetupStep(Setup::Ready),
                    )),
                    true,
                );
            }
            Setup::Ready => {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(gettext(locale, "Welcome aboard"))
                            .size(26.0)
                            .strong(),
                    );
                    if let Some(user) = &app.user {
                        let (area, _) = ui.allocate_exact_size(
                            Vec2::new(224.0_f32.min(ui.available_width()), 190.0),
                            egui::Sense::hover(),
                        );
                        let avatar =
                            egui::Rect::from_center_size(area.center(), Vec2::splat(108.0));
                        celebration(ui, area, &palette);
                        super::widgets::paint_cover(
                            ui,
                            &palette,
                            user.images.first().map(|image| image.url.as_str()),
                            avatar,
                            54.0,
                            crate::theme::Icon::User,
                            Some(app.backend.art()),
                        );
                        ui.label(
                            RichText::new(user.display_name.as_deref().unwrap_or(&user.id))
                                .size(22.0)
                                .strong(),
                        );
                    }
                    ui.label(gettext(
                        locale,
                        if app.local_ready {
                            "You’re all set."
                        } else {
                            "Reconnect playback to finish setup."
                        },
                    ));
                    if app.local_ready {
                        let (icon, text) = if app.sdk_native {
                            (
                                crate::theme::Icon::Headphones,
                                gettext(locale, "Native playback is ready"),
                            )
                        } else {
                            (
                                crate::theme::Icon::Globe,
                                gettext(locale, "Web playback is ready"),
                            )
                        };
                        let width = ui
                            .painter()
                            .layout_no_wrap(
                                text.to_string(),
                                egui::TextStyle::Body.resolve(ui.style()),
                                palette.secondary,
                            )
                            .size()
                            .x
                            + 16.0
                            + ui.spacing().item_spacing.x;
                        ui.horizontal(|ui| {
                            ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                            ui.add(icon.image(palette.secondary, 16.0));
                            ui.label(RichText::new(text).color(palette.secondary));
                        });
                    } else {
                        ui.colored_label(
                            palette.warning,
                            gettext(locale, "Playback is not connected yet"),
                        );
                    }
                });
                let ready = app.local_ready;
                let next_action = if ready {
                    Action::StartListening
                } else {
                    Action::SetupStep(if app.sdk_native {
                        Setup::Soloist
                    } else {
                        Setup::Web
                    })
                };
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    if action_button(
                        ui,
                        &palette,
                        &gettext(
                            locale,
                            if ready {
                                "Start listening"
                            } else {
                                "Reconnect playback"
                            },
                        ),
                        Some(crate::theme::Icon::ArrowRight),
                        true,
                        true,
                        false,
                    ) {
                        app.actions.push(next_action);
                    }
                });
            }
            _ => {}
        }
    });
}

fn setup_footer(
    app: &mut App,
    ui: &mut egui::Ui,
    back: Setup,
    skip: Option<Setup>,
    next: Option<(&str, Action)>,
    enabled: bool,
) {
    ui.add_space(20.0);
    if ui.available_width() < 360.0 {
        ui.with_layout(
            egui::Layout::top_down_justified(egui::Align::Center),
            |ui| {
                if let Some((label, action)) = next
                    && action_button(
                        ui,
                        &app.palette,
                        label,
                        Some(crate::theme::Icon::ArrowRight),
                        enabled,
                        true,
                        false,
                    )
                {
                    app.actions.push(action);
                }
            },
        );
        ui.horizontal(|ui| {
            if secondary(ui, &app.palette, &gettext(app.locale, "Back")) {
                app.actions.push(Action::SetupStep(back));
            }
            if let Some(step) = skip
                && secondary(ui, &app.palette, &gettext(app.locale, "Skip"))
            {
                app.actions.push(Action::SetupStep(step));
            }
        });
    } else {
        ui.horizontal(|ui| {
            if secondary(ui, &app.palette, &gettext(app.locale, "Back")) {
                app.actions.push(Action::SetupStep(back));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some((label, action)) = next
                    && action_button(
                        ui,
                        &app.palette,
                        label,
                        Some(crate::theme::Icon::ArrowRight),
                        enabled,
                        true,
                        false,
                    )
                {
                    app.actions.push(action);
                }
                if let Some(step) = skip
                    && secondary(ui, &app.palette, &gettext(app.locale, "Skip"))
                {
                    app.actions.push(Action::SetupStep(step));
                }
            });
        });
    }
}

fn playback_choices(app: &mut App, ui: &mut egui::Ui, native_available: bool) {
    ui.columns(2, |columns| {
        for (column, step, title, icon, available) in [
            (
                0,
                Setup::Soloist,
                "Native",
                crate::theme::Icon::Headphones,
                native_available,
            ),
            (
                1,
                Setup::Web,
                "Web playback",
                crate::theme::Icon::Globe,
                true,
            ),
        ] {
            let ui = &mut columns[column];
            let palette = app.palette;
            let selected = app.setup == step;
            let width = ui.available_width();
            let mut button = egui::Button::new((
                icon.image(palette.text, 24.0),
                RichText::new(gettext(app.locale, title)).font(crate::theme::bold(16.0)),
            ))
            .selected(selected)
            .fill(palette.surface)
            .stroke(egui::Stroke::new(
                if selected { 2.0 } else { 1.0 },
                if selected {
                    palette.primary()
                } else {
                    palette.outline
                },
            ))
            .corner_radius(10.0)
            .min_size(Vec2::new(width, 64.0));
            if selected {
                button =
                    button.right_text(crate::theme::Icon::Check.image(palette.primary(), 16.0));
            }
            if ui.add_enabled(available, button).clicked() {
                app.actions.push(Action::SetupStep(step));
            }
            if step == Setup::Soloist && native_available {
                egui::Frame::new()
                    .fill(palette.primary().gamma_multiply(0.12))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(gettext(app.locale, "Recommended for Premium"))
                                .small()
                                .color(palette.primary()),
                        );
                    });
            } else if step == Setup::Web {
                ui.small(gettext(app.locale, "No API key needed"));
            } else {
                ui.small(gettext(app.locale, "Unavailable on this computer"));
            }
        }
    });
}

fn playback_details(
    app: &mut App,
    ui: &mut egui::Ui,
    native_available: bool,
) -> (std::borrow::Cow<'static, str>, Action, bool) {
    let locale = app.locale;
    let palette = app.palette;
    let next = if app.local_ready && app.sdk_native == (app.setup == Setup::Soloist) {
        ui.label(gettext(locale, "Playback is connected."));
        (
            gettext(locale, "Continue"),
            Action::SetupStep(Setup::Personalize),
            true,
        )
    } else if app.setup == Setup::Soloist {
        ui.label(gettext(locale, "Native playback needs Spotify Premium and a Soloist API key issued by Spotify. Your Spotify password is not an API key."));
        ui.hyperlink_to(
            gettext(locale, "How to get a Soloist API key"),
            "https://developer.spotify.com/documentation/soloist",
        );
        ui.small(gettext(
            locale,
            "If you don’t have a key, choose Web playback. No API key is needed.",
        ));
        ui.horizontal(|ui| {
            ui.label(gettext(locale, "Soloist API key"));
            let help = gettext(locale, "Use the API key issued for your Soloist integration. Your key is saved in the system credential store.");
            let info = crate::theme::icon_button(ui, crate::theme::Icon::Info, 16.0, palette.secondary, palette.text, help.as_ref());
            egui::Popup::menu(&info).show(|ui| {
                ui.label(help.as_ref());
                ui.hyperlink_to(gettext(locale, "Soloist documentation"), "https://developer.spotify.com/documentation/soloist");
            });
        });
        let id = soloist_key_id(app);
        let mut key = ui
            .ctx()
            .data(|data| data.get_temp::<String>(id).unwrap_or_default());
        let saved = app.saved_accounts.iter().any(|account| {
            app.user_id() == Some(account.id.as_str()) && account.key_suffix.is_some()
        });
        ui.add_enabled_ui(native_available, |ui| {
            let label = gettext(locale, "Soloist API key");
            let response = ui.add_sized(
                Vec2::new(ui.available_width(), 48.0),
                egui::TextEdit::singleline(&mut key)
                    .password(true)
                    .char_limit(4096)
                    .hint_text(gettext(
                        locale,
                        if saved {
                            "Use saved key or enter a new key"
                        } else {
                            "Enter your API key"
                        },
                    ))
                    .frame(secret_frame(&palette)),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::TextEdit,
                    ui.is_enabled(),
                    label.as_ref(),
                )
            });
            crate::theme::focus_ring(ui, &response);
        });
        let action = Action::SetupSoloist(key.trim().to_owned());
        let enabled = native_available && (saved || !key.trim().is_empty());
        ui.ctx().data_mut(|data| data.insert_temp(id, key));
        if !native_available {
            ui.colored_label(palette.warning, gettext(locale, "Native playback is unavailable on this platform. Choose Web playback to continue."));
        }
        let label = if matches!(app.local_playback, LocalPlayback::Failed(_)) && saved {
            gettext(locale, "Try again")
        } else {
            gettext(locale, "Connect Native")
        };
        (label, action, enabled)
    } else {
        ui.label(gettext(
            locale,
            "Play with Spotify’s Web Player. No API key is needed.",
        ));
        (gettext(locale, "Connect Web"), Action::SkipSoloist, true)
    };
    if matches!(app.local_playback, LocalPlayback::Failed(_)) || app.sdk_native_fallback.is_some() {
        egui::CollapsingHeader::new(gettext(locale, "Playback requirements")).show(ui, |ui| {
            if let Some(requirements) = &app.setup_requirements {
                if requirements.qt {
                    ui.label(gettext(locale, "Qt playback helper detected."));
                }
                if requirements.chromium {
                    ui.label(gettext(locale, "Chromium browser detected."));
                }
                if requirements.widevine {
                    ui.label(gettext(locale, "Widevine detected."));
                } else if cfg!(target_os = "linux") {
                    ui.label(gettext(
                        locale,
                        "Web playback needs Widevine. Connecting checks for missing requirements.",
                    ));
                }
            }
        });
    }
    next
}

fn preview_palette(app: &App, ctx: &egui::Context) -> crate::theme::Palette {
    let dark = ctx.theme() == egui::Theme::Dark;
    let base = app.settings.cached_palette(dark).unwrap_or_else(|| {
        if dark {
            crate::theme::Palette::dark()
        } else {
            crate::theme::Palette::light()
        }
    });
    if base.style.allow_accent_override {
        if app.settings.accent_source == crate::settings::AccentSource::Artwork {
            return base.with_material_artwork(SAMPLE_ARTWORK);
        }
        app.settings
            .accent_source
            .resolve(app.settings.custom_accent, None)
            .map_or(base, |rgb| base.with_accent(rgb))
    } else {
        base
    }
}

const SAMPLE_ARTWORK: [u8; 3] = [147, 85, 177];

fn onboarding_accent_picker(app: &mut App, ui: &mut egui::Ui) {
    ui.label(gettext(app.locale, "Accent colour"));
    let preview = preview_palette(app, ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().combo_width = (ui.available_width() - 36.0).clamp(40.0, 200.0);
        super::settings::appearance_accent_picker(app, ui, &preview);
    });
    if !preview.style.allow_accent_override {
        ui.small(gettext(
            app.locale,
            "This theme uses its own accent colors.",
        ));
    }
}

fn paint_theme_miniature(ui: &egui::Ui, rect: egui::Rect, palette: crate::theme::Palette) {
    let painter = ui.painter().with_clip_rect(rect);
    let radius = palette.style.dialog_radius.unwrap_or(6).min(8);
    painter.rect_filled(rect, radius, palette.window);
    let side = egui::Rect::from_min_max(
        rect.min,
        egui::pos2(rect.left() + rect.width() * 0.24, rect.bottom()),
    );
    painter.rect_filled(side, radius, palette.panel);
    let row_height = rect.height() * 0.13;
    let left = side.right() + rect.width() * 0.05;
    for row in 0..3 {
        let y = rect.top() + rect.height() * 0.12 + row as f32 * row_height * 1.5;
        let track = egui::Rect::from_min_size(
            egui::pos2(left, y),
            Vec2::new(rect.width() * 0.62, row_height),
        );
        painter.rect_filled(
            track,
            palette.style.button_radius.unwrap_or(2).min(4),
            if row == 0 {
                palette.surface_active
            } else {
                palette.surface
            },
        );
        painter.circle_filled(
            egui::pos2(track.left() + row_height * 0.5, track.center().y),
            row_height * 0.25,
            if row == 0 {
                palette.accent
            } else {
                palette.secondary
            },
        );
        let start = egui::pos2(track.left() + row_height * 1.2, track.center().y);
        painter.line_segment(
            [start, start + egui::vec2(track.width() * 0.5, 0.0)],
            egui::Stroke::new(1.5, palette.secondary),
        );
        let nav = egui::Rect::from_min_size(
            egui::pos2(side.left() + side.width() * 0.2, y),
            Vec2::new(side.width() * 0.6, 2.0),
        );
        painter.rect_filled(nav, 1.0, palette.secondary);
    }
    let player = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.bottom() - rect.height() * 0.2),
        rect.max,
    );
    painter.rect_filled(player, 2.0, palette.player_bar.unwrap_or(palette.panel));
    painter.circle_filled(player.center(), player.height() * 0.24, palette.text);
    let progress = egui::Rect::from_min_size(
        egui::pos2(player.left() + player.width() * 0.3, player.bottom() - 3.0),
        Vec2::new(player.width() * 0.25, 2.0),
    );
    painter.rect_filled(progress, 1.0, palette.accent);
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, palette.outline),
        egui::StrokeKind::Inside,
    );
}

fn onboarding_theme_picker(app: &mut App, ui: &mut egui::Ui) {
    let selected_name = app
        .settings
        .custom_theme
        .as_deref()
        .map(crate::theme::display_name)
        .unwrap_or("SpotDesk")
        .to_owned();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 96.0), egui::Sense::click());
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(
            egui::WidgetType::ComboBox,
            ui.is_enabled(),
            gettext(app.locale, "Theme"),
        );
        info.current_text_value = Some(selected_name.clone());
        info
    });
    ui.painter().rect_filled(
        rect,
        10.0,
        if response.hovered() {
            app.palette.surface_hover
        } else {
            app.palette.surface
        },
    );
    ui.painter().rect_stroke(
        rect,
        10.0,
        egui::Stroke::new(1.0, app.palette.outline),
        egui::StrokeKind::Inside,
    );
    let miniature = egui::Rect::from_min_size(
        rect.min + egui::vec2(12.0, 12.0),
        Vec2::new((rect.width() * 0.3).min(128.0), 72.0),
    );
    paint_theme_miniature(ui, miniature, preview_palette(app, ui.ctx()));
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(miniature.right() + 16.0, rect.top()),
        rect.max - egui::vec2(36.0, 0.0),
    );
    let galley = crate::bidi::layout(
        ui.painter(),
        &selected_name,
        crate::theme::semibold(15.0),
        app.palette.text,
        text_rect.width(),
        2,
        Some('…'),
    );
    ui.painter().galley(
        egui::pos2(
            text_rect.left(),
            text_rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        app.palette.text,
    );
    crate::theme::paint_icon(
        ui,
        crate::theme::Icon::ChevronDown,
        egui::Rect::from_center_size(
            egui::pos2(rect.right() - 20.0, rect.center().y),
            Vec2::splat(18.0),
        ),
        18.0,
        app.palette.secondary,
    );
    crate::theme::focus_ring(ui, &response);
    let popup_width = rect.width().min(ui.ctx().content_rect().width() - 32.0);
    egui::Popup::menu(&response)
        .frame(super::widgets::menu_frame(&app.palette))
        .width(popup_width)
        .show(|ui| {
            crate::theme::apply_local(ui, &app.palette);
            ui.set_width((popup_width - 16.0).max(120.0));
            let dark = ui.ctx().theme() == egui::Theme::Dark;
            let base = fastframe_theme::Base::from_dark(dark);
            let default = if app.settings.theme == crate::settings::ThemeChoice::System
                && app.settings.theme_pair.slot(base).is_some()
            {
                app.settings.theme_pair.palette(base)
            } else if dark {
                crate::theme::Palette::dark()
            } else {
                crate::theme::Palette::light()
            };
            let mut choices = vec![(None, "SpotDesk".to_owned(), default)];
            choices.extend(app.custom_themes.picker_themes().map(|theme| {
                let palette = app
                    .custom_themes
                    .modes(&theme.filename)
                    .and_then(|modes| modes.palette(dark))
                    .unwrap_or(theme.palette);
                (
                    Some(theme.filename.clone()),
                    crate::theme::display_name(&theme.filename).to_owned(),
                    palette,
                )
            }));
            let columns = ((ui.available_width() + 10.0) / 170.0)
                .floor()
                .clamp(1.0, 3.0) as usize;
            let width = (ui.available_width() - (columns - 1) as f32 * 10.0) / columns as f32;
            egui::ScrollArea::vertical()
                .max_height(234.0)
                .show(ui, |ui| {
                    egui::Grid::new("onboarding-theme-gallery")
                        .num_columns(columns)
                        .spacing(egui::vec2(10.0, 10.0))
                        .show(ui, |ui| {
                            for (index, (filename, name, palette)) in
                                choices.into_iter().enumerate()
                            {
                                let selected = app.settings.custom_theme == filename;
                                let (card, response) = ui.allocate_exact_size(
                                    Vec2::new(width, 112.0),
                                    egui::Sense::click(),
                                );
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::Button,
                                        ui.is_enabled(),
                                        selected,
                                        &name,
                                    )
                                });
                                paint_theme_miniature(
                                    ui,
                                    egui::Rect::from_min_max(
                                        card.min + egui::vec2(6.0, 6.0),
                                        card.max - egui::vec2(6.0, 30.0),
                                    ),
                                    palette,
                                );
                                let galley = crate::bidi::layout(
                                    ui.painter(),
                                    &name,
                                    crate::theme::regular(13.0),
                                    app.palette.text,
                                    width - 12.0,
                                    1,
                                    Some('…'),
                                );
                                ui.painter().galley(
                                    egui::pos2(card.left() + 6.0, card.bottom() - 23.0),
                                    galley,
                                    app.palette.text,
                                );
                                ui.painter().rect_stroke(
                                    card,
                                    8.0,
                                    egui::Stroke::new(
                                        if selected { 2.0 } else { 1.0 },
                                        if selected {
                                            app.palette.focus()
                                        } else {
                                            app.palette.outline
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                crate::theme::focus_ring(ui, &response);
                                if response.has_focus() {
                                    response.scroll_to_me(Some(egui::Align::Center));
                                }
                                if response.clicked() {
                                    app.actions.push(filename.map_or(
                                        Action::SetTheme(app.settings.theme),
                                        Action::SetCustomTheme,
                                    ));
                                    ui.close();
                                }
                                response.on_hover_text(name);
                                if (index + 1) % columns == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                });
        });
}

fn colour_mode_picker(app: &mut App, ui: &mut egui::Ui) {
    let allowed = !(app.settings.custom_theme.is_some() && app.settings.fixed_palette().is_some());
    let selected = if allowed {
        app.settings.theme
    } else if preview_palette(app, ui.ctx()).dark {
        crate::settings::ThemeChoice::Dark
    } else {
        crate::settings::ThemeChoice::Light
    };
    let available = ui.available_width().min(280.0);
    let width = ((available - 16.0) / 3.0).max(32.0);
    let response = ui
        .add_enabled_ui(allowed, |ui| {
            egui::Frame::new()
                .stroke(egui::Stroke::new(1.0, app.palette.outline))
                .corner_radius(10.0)
                .inner_margin(4.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.horizontal(|ui| {
                        for (mode, label, icon) in [
                            (
                                crate::settings::ThemeChoice::Light,
                                "Light",
                                crate::theme::Icon::Sun,
                            ),
                            (
                                crate::settings::ThemeChoice::Dark,
                                "Dark",
                                crate::theme::Icon::Moon,
                            ),
                            (
                                crate::settings::ThemeChoice::System,
                                "System",
                                crate::theme::Icon::Monitor,
                            ),
                        ] {
                            let label = gettext(app.locale, label);
                            let compact = width < 74.0;
                            let text = if compact { "" } else { label.as_ref() };
                            let response = ui
                                .add(
                                    egui::Button::selectable(
                                        selected == mode,
                                        (icon.image(app.palette.text, 16.0), RichText::new(text)),
                                    )
                                    .min_size(Vec2::new(width, 40.0))
                                    .corner_radius(6.0),
                                )
                                .on_hover_text(label.as_ref());
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Button,
                                    ui.is_enabled(),
                                    label.as_ref(),
                                )
                            });
                            if response.clicked() {
                                app.actions.push(Action::SetThemeMode(mode));
                            }
                        }
                    });
                });
        })
        .response;
    if !allowed {
        response.on_disabled_hover_text(gettext(app.locale, "This theme has a fixed colour mode."));
    }
}

const CELEBRATION_SECONDS: f32 = 1.4;

fn confetti_position(index: usize, elapsed: f32) -> Option<([f32; 2], f32)> {
    if !(0.0..CELEBRATION_SECONDS).contains(&elapsed) {
        return None;
    }
    let t = elapsed / CELEBRATION_SECONDS;
    let angle = index as f32 * std::f32::consts::TAU / 24.0;
    let radius = 43.0 + (1.0 - (1.0 - t).powi(3)) * (16.0 + (index % 4) as f32 * 2.0);
    Some((
        [
            angle.cos() * radius,
            angle.sin() * radius * 0.85 + 14.0 * t * t,
        ],
        (1.0 - t).min(0.6) / 0.6,
    ))
}

fn celebration(ui: &mut egui::Ui, area: egui::Rect, palette: &crate::theme::Palette) {
    let reduced = crate::motion::reduced(ui.ctx());
    let now = ui.input(|input| input.time);
    let start = ui.ctx().data_mut(|data| {
        *data.get_temp_mut_or_insert_with(egui::Id::new("onboarding-celebration-start"), || now)
    });
    let cycle = ((now - start) as f32).rem_euclid(4.0);
    let elapsed = if reduced { 0.3 } else { cycle };
    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    for index in 0..24 {
        if reduced && index % 4 != 0 {
            continue;
        }
        let Some((offset, opacity)) = confetti_position(index, elapsed) else {
            continue;
        };
        let colors = [
            palette.primary(),
            egui::Color32::from_rgb(242, 190, 75),
            egui::Color32::from_rgb(215, 110, 153),
            egui::Color32::from_rgb(97, 177, 210),
        ];
        let color = colors[index % colors.len()].gamma_multiply(opacity);
        let center = area.center() + egui::vec2(offset[0], offset[1]) * 1.4;
        let angle = index as f32 * 1.7 + if reduced { 0.0 } else { elapsed * 3.0 };
        let direction = egui::vec2(angle.cos(), angle.sin()) * 2.5;
        painter.line_segment(
            [center - direction, center + direction],
            egui::Stroke::new(2.5, color),
        );
    }
    if !reduced && ui.input(|input| input.viewport().focused != Some(false)) {
        let delay = if cycle < CELEBRATION_SECONDS {
            1.0 / 30.0
        } else {
            4.0 - cycle
        };
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f32(delay));
    }
}

const WALL_TEXTURE: &str = "sleeves-wall-video";

fn update_wall_video(app: &App, ctx: &egui::Context) {
    let animate = !crate::motion::reduced(ctx)
        && ctx.input(|input| {
            input.viewport().focused == Some(true) && input.viewport().minimized != Some(true)
        });
    let update = app.backend.sleeves_frame(animate);
    if let Some(poster) = update.poster {
        ctx.forget_image("bytes://sleeves-wall-poster.jpg");
        ctx.include_bytes("bytes://sleeves-wall-poster.jpg", poster);
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("sleeves-poster-ready"), true));
    }
    if let Some(frame) = update.video {
        let image = egui::ColorImage::from_rgba_unmultiplied(crate::sleeves::SIZE, &frame);
        let id = egui::Id::new(WALL_TEXTURE);
        if let Some(mut texture) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
            texture.set(image, egui::TextureOptions::LINEAR);
        } else {
            let texture = ctx.load_texture(WALL_TEXTURE, image, egui::TextureOptions::LINEAR);
            ctx.data_mut(|data| data.insert_temp(id, texture));
        }
    }
}

fn artwork_wall(ui: &egui::Ui, palette: &crate::theme::Palette) {
    let bounds = ui.max_rect();
    let texture = (!crate::motion::reduced(ui.ctx()))
        .then(|| {
            ui.ctx()
                .data(|data| data.get_temp::<egui::TextureHandle>(egui::Id::new(WALL_TEXTURE)))
        })
        .flatten();
    if let Some(texture) = texture {
        ui.painter().image(
            texture.id(),
            bounds,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    } else if ui
        .ctx()
        .data(|data| data.get_temp::<bool>(egui::Id::new("sleeves-poster-ready")))
        .unwrap_or(false)
    {
        egui::Image::new("bytes://sleeves-wall-poster.jpg")
            .show_loading_spinner(false)
            .paint_at(ui, bounds);
    }
    ui.painter()
        .rect_filled(bounds, 0.0, palette.window.gamma_multiply(0.75));
}

const ACCOUNT_KEY_INPUT_WIDTH: f32 = 190.0;

fn account_key_width(ui: &egui::Ui, account: &crate::model::SavedAccount, editing: bool) -> f32 {
    let gap = ui.spacing().item_spacing.x;
    let icon = 16.0 + crate::theme::ICON_BUTTON_PAD;
    let text_width = |text: &str| {
        ui.painter()
            .layout_no_wrap(
                text.to_owned(),
                egui::TextStyle::Body.resolve(ui.style()),
                ui.visuals().text_color(),
            )
            .size()
            .x
    };
    let key_label = text_width("Key:");
    if editing {
        return (key_label + ACCOUNT_KEY_INPUT_WIDTH + icon + gap * 2.0).ceil();
    }
    if !account.premium || !account.native {
        return key_label + text_width("Not required") + gap;
    }
    let key = account
        .key_suffix
        .as_ref()
        .map(|suffix| format!("••••{suffix}"))
        .unwrap_or_else(|| "Not added".into());
    let buttons = if account.key_suffix.is_some() {
        2.0
    } else {
        1.0
    };
    (key_label + text_width(&key) + icon * buttons + gap * (1.0 + buttons)).ceil()
}

fn masked_key(ui: &egui::Ui, suffix: &str, width: f32) -> String {
    let suffix: String = suffix
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    for dots in (0..=32).rev() {
        let label = format!("{}{suffix}", "•".repeat(dots));
        if ui
            .painter()
            .layout_no_wrap(
                label.clone(),
                egui::TextStyle::Body.resolve(ui.style()),
                ui.visuals().text_color(),
            )
            .size()
            .x
            <= width
            || dots == 0
        {
            return label;
        }
    }
    suffix
}

fn right_aligned_account_key(
    app: &mut App,
    ui: &mut egui::Ui,
    account: &crate::model::SavedAccount,
    editing: bool,
) {
    let minimum = account_key_width(ui, account, editing);
    let desired = if !editing && account.native && account.premium && account.key_suffix.is_some() {
        minimum
            + ui.painter()
                .layout_no_wrap(
                    "•".repeat(28),
                    egui::TextStyle::Body.resolve(ui.style()),
                    ui.visuals().text_color(),
                )
                .size()
                .x
    } else if editing {
        ui.available_width()
    } else {
        minimum
    };
    ui.add_space((ui.available_width() - desired).max(0.0));
    account_key(app, ui, account, editing);
}

fn account_mode(
    ui: &mut egui::Ui,
    account: &crate::model::SavedAccount,
    palette: crate::theme::Palette,
    locale: crate::i18n::Locale,
) -> Option<Action> {
    let mut action = None;
    ui.horizontal(|ui| {
        let label = ui.label(gettext(locale, "Playback Mode"));
        egui::ComboBox::from_id_salt("preferred-player")
            .width(92.0)
            .selected_text(if account.native { "Native" } else { "Engine" })
            .show_ui(ui, |ui| {
                ui.spacing_mut().button_padding = egui::vec2(8.0, 5.0);
                ui.set_min_width(94.0);
                for native in [false, true] {
                    let locked = native && !account.premium;
                    let response = ui.add_sized(
                        egui::vec2(ui.available_width(), 28.0),
                        egui::Button::selectable(
                            account.native == native,
                            if native { "Native" } else { "Engine" },
                        )
                        .right_text(""),
                    );
                    if locked {
                        let rect = egui::Rect::from_center_size(
                            egui::pos2(response.rect.right() - 10.0, response.rect.center().y),
                            egui::Vec2::splat(12.0),
                        );
                        crate::theme::paint_icon(
                            ui,
                            crate::theme::Icon::Lock,
                            rect,
                            12.0,
                            palette.secondary,
                        );
                    }
                    if response
                        .on_hover_text(if locked {
                            "Native playback is only available for Premium accounts"
                        } else {
                            ""
                        })
                        .clicked()
                    {
                        if locked {
                            action = Some(Action::ToastError(
                                "Native playback is only available for Premium accounts".into(),
                            ));
                        } else if account.native != native {
                            action = Some(Action::SaveAccountPlayback {
                                id: account.id.clone(),
                                native: Some(native),
                                key: None,
                            });
                            ui.close();
                        }
                    }
                }
            })
            .response
            .labelled_by(label.id);
    });
    action
}

pub(super) fn account_editor(
    app: &mut App,
    ui: &mut egui::Ui,
    account: &crate::model::SavedAccount,
) {
    let open_id = egui::Id::new(("account-editor", &account.id));
    if !ui
        .ctx()
        .data(|data| data.get_temp::<bool>(open_id).unwrap_or(false))
    {
        return;
    }
    let editing = account.premium
        && account.native
        && ui.ctx().data(|data| {
            data.get_temp::<bool>(open_id.with("key-edit"))
                .unwrap_or(account.key_suffix.is_none())
        });
    let palette = app.palette;
    let locale = app.locale;
    let mode_label = gettext(app.locale, "Playback Mode");
    let mode_width = ui
        .painter()
        .layout_no_wrap(
            mode_label.into_owned(),
            egui::TextStyle::Body.resolve(ui.style()),
            palette.text,
        )
        .size()
        .x
        + 92.0
        + ui.spacing().item_spacing.x;
    let key_width = account_key_width(ui, account, editing);
    let mut action = None;
    ui.push_id(&account.id, |ui| {
        let width = (ui.available_width() - ui.spacing().item_spacing.x).max(0.0);
        if width * 0.4 >= mode_width && width * 0.6 >= key_width {
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width * 0.4, 30.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            action = account_mode(ui, account, palette, locale);
                        },
                    );
                },
                |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width * 0.6, 30.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| right_aligned_account_key(app, ui, account, editing),
                    );
                },
            );
        } else {
            action = account_mode(ui, account, palette, locale);
            ui.horizontal(|ui| right_aligned_account_key(app, ui, account, editing));
        }
    });
    if let Some(action) = action {
        if matches!(action, Action::SaveAccountPlayback { .. }) {
            ui.ctx().data_mut(|data| {
                data.remove::<String>(open_id.with("key-input"));
                data.remove::<bool>(open_id.with("key-edit"));
            });
        }
        app.actions.push(action);
    }
}

fn account_key(
    app: &mut App,
    ui: &mut egui::Ui,
    account: &crate::model::SavedAccount,
    editing: bool,
) {
    let open_id = egui::Id::new(("account-editor", &account.id));
    let edit_id = open_id.with("key-edit");
    let input_id = open_id.with("key-input");
    if account.premium && account.native {
        ui.label("Key:");
        if editing {
            let mut key = ui
                .ctx()
                .data(|data| data.get_temp::<String>(input_id).unwrap_or_default());
            ui.add(
                egui::TextEdit::singleline(&mut key)
                    .id(input_id)
                    .password(true)
                    .char_limit(4096)
                    .desired_width(
                        (ui.available_width()
                            - (16.0 + crate::theme::ICON_BUTTON_PAD)
                            - ui.spacing().item_spacing.x)
                            .max(24.0),
                    )
                    .hint_text("Soloist key"),
            );
            let empty = key.trim().is_empty();
            let save = crate::theme::icon_button(
                ui,
                if empty {
                    crate::theme::Icon::X
                } else {
                    crate::theme::Icon::Check
                },
                16.0,
                app.palette.secondary,
                app.palette.accent,
                if empty {
                    "Cancel editing"
                } else if account.key_suffix.is_some() {
                    "Update key"
                } else {
                    "Add key"
                },
            );
            if save.clicked() {
                if !empty {
                    let key = key.trim().to_owned();
                    if app.user.as_ref().is_some_and(|user| user.id == account.id) {
                        app.actions
                            .push(Action::ShowDialog(crate::model::Dialog::UpdateSoloist {
                                id: account.id.clone(),
                                key,
                            }));
                    } else {
                        app.actions.push(Action::SaveAccountPlayback {
                            id: account.id.clone(),
                            native: None,
                            key: Some(Some(key)),
                        });
                    }
                }
                key.clear();
                ui.ctx().data_mut(|data| data.insert_temp(edit_id, false));
            }
            ui.ctx().data_mut(|data| data.insert_temp(input_id, key));
        } else {
            let icons = (16.0 + crate::theme::ICON_BUTTON_PAD)
                * if account.key_suffix.is_some() {
                    2.0
                } else {
                    1.0
                };
            let width = (ui.available_width() - icons - ui.spacing().item_spacing.x * 2.0).max(0.0);
            ui.label(
                account
                    .key_suffix
                    .as_ref()
                    .map(|suffix| masked_key(ui, suffix, width))
                    .unwrap_or_else(|| "Not added".into()),
            );
            if crate::theme::icon_button(
                ui,
                crate::theme::Icon::Pencil,
                16.0,
                app.palette.secondary,
                app.palette.text,
                "Edit key",
            )
            .clicked()
            {
                ui.ctx().data_mut(|data| data.insert_temp(edit_id, true));
                ui.memory_mut(|memory| memory.request_focus(input_id));
            }
            if account.key_suffix.is_some()
                && crate::theme::icon_button(
                    ui,
                    crate::theme::Icon::Trash,
                    16.0,
                    app.palette.secondary,
                    app.palette.danger,
                    "Delete key",
                )
                .clicked()
            {
                app.actions
                    .push(Action::ShowDialog(crate::model::Dialog::RemoveSoloist {
                        id: account.id.clone(),
                        name: account.name.clone(),
                    }));
            }
        }
    } else {
        ui.label("Key:");
        ui.label("Not required");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confetti_stays_around_avatar_and_finishes() {
        for index in 0..24 {
            for frame in 0..84 {
                let ([x, y], opacity) = confetti_position(index, frame as f32 / 60.0).unwrap();
                assert!(x.abs() <= 65.0 && y.abs() <= 70.0);
                assert!(x.hypot(y) >= 36.0);
                assert!((0.0..=1.0).contains(&opacity));
            }
        }
        assert!(confetti_position(0, -0.1).is_none());
        assert!(confetti_position(0, CELEBRATION_SECONDS).is_none());
        assert!(confetti_position(0, 10.0).is_none());
    }

    #[test]
    fn onboarding_keeps_readable_dark_controls_when_light_mode_is_selected() {
        let ctx = egui::Context::default();
        ctx.set_theme(egui::ThemePreference::Light);
        let palette = crate::theme::Palette::dark();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            onboarding_shell(ui, "contrast-test", 480.0, Some(palette), |ui| {
                assert!(ui.visuals().dark_mode);
                assert_eq!(ui.visuals().text_color(), palette.text);
            });
        });
        output.textures_delta.clear();
        assert_eq!(ctx.theme(), egui::Theme::Light);
    }

    #[test]
    fn setup_complete_badge_is_compact_and_centered() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        let mut center = 0.0;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(480.0, 300.0),
                )),
                ..Default::default()
            },
            |ui| {
                center = ui.available_rect_before_wrap().center().x;
                progress(
                    ui,
                    crate::i18n::Locale::English,
                    Setup::Ready,
                    Some(false),
                    &palette,
                );
            },
        );
        let badge = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect) if rect.fill == palette.success().gamma_multiply(0.12) => {
                    Some(rect)
                }
                _ => None,
            })
            .expect("success badge");
        assert!((badge.rect.center().x - center).abs() <= 1.0);
        assert!(badge.rect.width() < 200.0);
        assert!(f32::from(badge.corner_radius.nw) >= badge.rect.height() / 2.0);
        output.textures_delta.clear();
    }

    #[test]
    fn free_onboarding_has_no_playback_choice_step() {
        assert_eq!(Setup::SignIn.progress(false), (1, 3));
        assert_eq!(Setup::Web.progress(false), (1, 3));
        assert_eq!(Setup::Personalize.progress(false), (2, 3));
        assert_eq!(Setup::Ready.progress(false), (3, 3));
        assert_eq!(Setup::Soloist.progress(true), (2, 4));
        assert_eq!(Setup::Personalize.progress(true), (3, 4));
    }

    #[test]
    fn masked_keys_fit_available_width_and_keep_the_suffix() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let wide = masked_key(ui, "1234abcd", 1000.0);
            assert_eq!(wide, format!("{}abcd", "•".repeat(32)));
            let narrow = masked_key(ui, "abcd", 70.0);
            assert!(narrow.ends_with("abcd"));
            assert!(narrow.chars().count() < wide.chars().count());
            assert_eq!(masked_key(ui, "abcd", 0.0), "abcd");
        });
        output.textures_delta.clear();
    }

    #[test]
    fn all_accounts_choose_playback_before_starting_it() {
        assert_eq!(Setup::after_login(true), Setup::Soloist);
        assert_eq!(Setup::after_login(false), Setup::Web);
        assert_eq!(Setup::default(), Setup::Done);
    }
    #[test]
    fn a_web_fallback_does_not_complete_the_soloist_step() {
        assert_eq!(Setup::Soloist.playback_ready(false), Setup::Soloist);
        assert_eq!(Setup::Soloist.playback_ready(true), Setup::Personalize);
        assert_eq!(Setup::Web.playback_ready(false), Setup::Personalize);
        assert_eq!(Setup::Done.playback_ready(true), Setup::Done);
    }
}
