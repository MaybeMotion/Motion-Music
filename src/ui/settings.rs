//! The Settings page.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Stroke, Vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::i18n::{gettext, ngettext, pgettext};
use crate::model::{Action, Dialog};
use crate::settings::{LanguageChoice, ProxyMode, ThemeChoice};
use crate::theme::{self, Icon, Palette};

use super::widgets;

const PLAYBACK_DIRTY_ID: &str = "playback-settings-dirty";
pub(crate) const PERSONAL_APP_FOCUS_ID: &str = "focus-personal-app-setup";
const SETTINGS_FILTER_ID: &str = "settings-filter";

/// Whether a settings row matches the filter query (case-insensitive).
/// An empty query matches everything, so the page reads exactly as
/// before when the search field is empty.
pub(crate) fn row_matches(needle: &str, title: &str, description: &str) -> bool {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    title.to_lowercase().contains(&needle) || description.to_lowercase().contains(&needle)
}

/// Text shared by section selection and the rendered row. Conditional rows
/// participate only on the platforms and account states where they exist.
struct RowText<'a> {
    title: std::borrow::Cow<'a, str>,
    description: std::borrow::Cow<'a, str>,
    available: bool,
}

impl<'a> RowText<'a> {
    fn new(
        title: impl Into<std::borrow::Cow<'a, str>>,
        description: impl Into<std::borrow::Cow<'a, str>>,
    ) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            available: true,
        }
    }

    fn when(mut self, available: bool) -> Self {
        self.available = available;
        self
    }

    fn matches(&self, needle: &str, section: &str) -> bool {
        self.available
            && (needle.is_empty()
                || section.to_lowercase().contains(needle)
                || row_matches(needle, &self.title, &self.description))
    }
}

/// The guide to writing a palette file for the themes folder.
const THEMES_GUIDE_URL: &str = "https://spotifast.rocks/settings-and-files/#custom-themes";
/// Saving the equalizer as a named preset, and deleting the saved preset
/// that is in use (#702).
fn eq_preset_controls(app: &mut App, ui: &mut egui::Ui, current: Option<&str>) {
    let palette = app.palette;
    let locale = app.locale;
    let name_id = ui.make_persistent_id("eq-preset-name");
    let mut name = ui.data(|data| data.get_temp::<String>(name_id).unwrap_or_default());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        let field = Frame::new()
            .fill(palette.surface)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                widgets::text_edit(
                    ui,
                    locale,
                    egui::TextEdit::singleline(&mut name)
                        .hint_text(gettext(locale, "Preset name"))
                        .font(theme::regular(14.0))
                        .frame(egui::Frame::NONE)
                        .desired_width(160.0),
                )
            })
            .inner;
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let ready = !name.trim().is_empty();
        let saved = ui
            .add_enabled_ui(ready, |ui| {
                theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Plus),
                    &gettext(locale, "Save preset"),
                    false,
                )
            })
            .inner
            .clicked();
        if ready && (saved || entered) {
            app.actions
                .push(Action::SaveEqPreset(name.trim().to_string()));
            name.clear();
        }
        if let Some(current) = current
            && theme::soft_button(
                ui,
                &palette,
                Some(Icon::Trash),
                // Translators: {name} is the name of an equalizer preset the user saved.
                &gettext(locale, "Delete “{name}”").replace("{name}", current),
                false,
            )
            .clicked()
        {
            app.actions
                .push(Action::DeleteEqPreset(current.to_string()));
        }
    });
    ui.data_mut(|data| data.insert_temp(name_id, name));
}

/// The GitHub release page of the running version, opened by About's
/// Release notes button. Every release is tagged `v` and its version.
const RELEASE_NOTES_URL: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    "/releases/tag/v",
    env!("CARGO_PKG_VERSION")
);

fn section_matches(needle: &str, title: &str, rows: &[RowText<'_>]) -> bool {
    let needle = needle.trim().to_lowercase();
    rows.iter().any(|row| row.matches(&needle, title))
}

fn filtered_row(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    control: impl FnOnce(&mut egui::Ui),
) {
    if row.matches(needle, section) {
        widgets::setting_row(ui, palette, &row.title, &row.description, control);
    }
}

/// `filtered_row` for a control that needs `control_width` points.
fn filtered_row_sized(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    control_width: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    if row.matches(needle, section) {
        widgets::setting_row_sized(
            ui,
            palette,
            &row.title,
            &row.description,
            control_width,
            control,
        );
    }
}

/// `filtered_row` whose control is a row of choices as soft buttons, the
/// current one lit. Answers whether a different choice was picked.
fn choice_row<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    choices: &[(T, std::borrow::Cow<'static, str>)],
    value: &mut T,
) -> bool {
    let gap = 6.0;
    let mut changed = false;
    // Longer lists are a menu: a row of buttons would crowd out the words.
    if choices.len() > 4 {
        let width = 170.0;
        filtered_row_sized(ui, palette, needle, section, row, width, |ui| {
            let selected = choices
                .iter()
                .find(|(choice, _)| choice == value)
                .map(|(_, label)| label.clone())
                .unwrap_or_default();
            let response = egui::ComboBox::from_id_salt(("appearance-choice", row.title.as_ref()))
                .selected_text(selected.as_ref())
                .width(width.min(ui.available_width()))
                .show_ui(ui, |ui| {
                    for (choice, label) in choices {
                        if ui
                            .selectable_label(*value == *choice, label.as_ref())
                            .clicked()
                            && *value != *choice
                        {
                            *value = *choice;
                            changed = true;
                        }
                    }
                });
            response.response.widget_info(|| {
                let mut info = egui::WidgetInfo::labeled(
                    egui::WidgetType::ComboBox,
                    ui.is_enabled(),
                    row.title.as_ref(),
                );
                info.current_text_value = Some(selected.to_string());
                info
            });
        });
        return changed;
    }
    let width = choices
        .iter()
        .map(|(_, label)| theme::soft_button_width(ui, label))
        .sum::<f32>()
        + gap * choices.len().saturating_sub(1) as f32;
    filtered_row_sized(ui, palette, needle, section, row, width, |ui| {
        // Laid right to left, so the last choice goes first.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (choice, label) in choices.iter().rev() {
                let current = *value == *choice;
                if theme::soft_button(ui, palette, None, label, current).clicked() && !current {
                    *value = *choice;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// Fills a settings slider's rail up to the handle with the accent. The
/// rail keeps the theme's colours and rounding: egui carries that fill past
/// the handle's centre by the widgets' corner radius, so a pill radius here
/// would show the accent beyond the handle.
fn slider_rail_style(style: &mut egui::Style, palette: &Palette) {
    style.visuals.selection.bg_fill = palette.accent;
    style.visuals.slider_trailing_fill = true;
}

/// Shapes a settings slider's value box like the pill-shaped buttons in the
/// other settings rows.
fn slider_value_style(style: &mut egui::Style, palette: &Palette) {
    style.visuals.widgets.inactive.bg_fill = palette.surface;
    style.visuals.widgets.hovered.bg_fill = palette.surface_hover;
    style.visuals.widgets.active.bg_fill = palette.surface_active;
    let pill = CornerRadius::same(14);
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = pill;
    }
    style
        .text_styles
        .insert(egui::TextStyle::Button, theme::medium(13.0));
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
}

/// A settings slider with its value box beside it, where egui's own slider
/// would put it. The two are drawn apart so each keeps its own rounding;
/// `slider` and `value` set up each part for `number` over `range`.
fn setting_slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    palette: &Palette,
    number: &mut N,
    range: std::ops::RangeInclusive<N>,
    slider: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>,
    value: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>,
) -> egui::Response {
    ui.horizontal(|ui| {
        let moved = ui
            .scope(|ui| {
                slider_rail_style(ui.style_mut(), palette);
                ui.add(slider(egui::Slider::new(number, range.clone())).show_value(false))
            })
            .inner;
        let typed = ui
            .scope(|ui| {
                slider_value_style(ui.style_mut(), palette);
                ui.add(value(egui::DragValue::new(number).range(range)))
            })
            .inner;
        moved | typed
    })
    .inner
}

/// Forget the search text, so a flow that lands on a specific row (like
/// the Personal App setup) always finds that row visible and focusable.
pub(crate) fn clear_search(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<String>(egui::Id::new(SETTINGS_FILTER_ID)));
}
const PROXY_DIRTY_ID: &str = "proxy-settings-dirty";

/// A frame-rate dial: 30, 60, the screen's rate once known, the current rate
/// and Uncapped. Returns the rate a move lands on.
fn frame_rate_dial(
    ui: &mut egui::Ui,
    palette: &Palette,
    locale: crate::i18n::Locale,
    screen_hz: u32,
    fps: u32,
) -> Option<u32> {
    // The dial stops at the rates worth having and passes
    // through nothing in between, the way a gear lever does.
    let stops = crate::milkdrop::fps_stops(screen_hz, fps);
    let last = stops.len().saturating_sub(1);
    let mut at = stops.iter().position(|rate| *rate == fps).unwrap_or(1);
    let labels: Vec<String> = stops
        .iter()
        .map(|rate| crate::milkdrop::fps_label(locale, *rate, screen_hz))
        .collect();
    let shown = labels.clone();
    let typed = stops.clone();
    let changed = setting_slider(
        ui,
        palette,
        &mut at,
        0..=last,
        |slider| slider.step_by(1.0),
        // A drag moves one stop every twenty points.
        |value| {
            value
                .speed(0.05)
                .custom_formatter(move |value, _| {
                    shown
                        .get((value.round().max(0.0) as usize).min(shown.len() - 1))
                        .cloned()
                        .unwrap_or_default()
                })
                .custom_parser(move |text| {
                    // A rate typed in lands on the nearest stop, since
                    // the stops are all this dial can hold.
                    let text = text.trim().to_lowercase();
                    if text.starts_with("un") {
                        return Some(typed.len().saturating_sub(1) as f64);
                    }
                    let wanted: u32 = text
                        .trim_end_matches("fps")
                        .trim()
                        .split(',')
                        .next()?
                        .trim()
                        .parse()
                        .ok()?;
                    typed
                        .iter()
                        .enumerate()
                        .filter(|(_, rate)| **rate > 0)
                        .min_by_key(|(_, rate)| rate.abs_diff(wanted))
                        .map(|(index, _)| index as f64)
                })
        },
    )
    .changed();
    if changed {
        stops.get(at).copied()
    } else {
        None
    }
}

fn section(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.add_space(10.0);
    theme::text(ui, title, theme::bold(18.0), palette.text);
    ui.add_space(8.0);
    Frame::new()
        .fill(
            palette
                .surface
                .gamma_multiply(if palette.dark { 0.7 } else { 1.0 }),
        )
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS + 2))
        .inner_margin(Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(760.0));
            add_contents(ui);
        });
    ui.add_space(8.0);
}

/// What the local files row says: the folder and how many songs it holds,
/// or what a folder is for.
fn local_files_detail(app: &App) -> String {
    let locale = app.locale;
    let Some(folder) = app.settings.local_files_folder() else {
        return gettext(
            locale,
            "Play the local files your playlists list from a folder on this computer.",
        )
        .into_owned();
    };
    let folder = folder.display().to_string();
    match &app.local_files {
        Some((_, uris)) => ngettext(
            locale,
            // Translators: {count} is a number of songs, {folder} a folder on this computer.
            "{count} song in {folder}",
            "{count} songs in {folder}",
            uris.len() as u32,
        )
        .replace("{count}", &uris.len().to_string())
        .replace("{folder}", &folder),
        // Translators: {folder} is a folder on this computer.
        None => gettext(locale, "Looking for songs in {folder}…").replace("{folder}", &folder),
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    ui.add_space(8.0);
    theme::text(
        ui,
        gettext(locale, "Settings"),
        theme::bold(28.0),
        palette.text,
    );
    ui.add_space(4.0);
    let mut filter = ui
        .data(|data| data.get_temp::<String>(egui::Id::new(SETTINGS_FILTER_ID)))
        .unwrap_or_default();
    widgets::search_field(
        ui,
        &palette,
        app.locale,
        egui::Id::new("settings-search-field"),
        &mut filter,
        &gettext(locale, "Search settings"),
        ui.available_width().min(400.0),
    );
    let needle = filter.trim().to_lowercase();
    ui.data_mut(|data| data.insert_temp(egui::Id::new(SETTINGS_FILTER_ID), filter));
    ui.add_space(4.0);
    let dirty_id = egui::Id::new(PLAYBACK_DIRTY_ID);
    let mut playback_dirty = ui
        .data(|data| data.get_temp::<bool>(dirty_id))
        .unwrap_or(false);
    let proxy_dirty_id = egui::Id::new(PROXY_DIRTY_ID);
    let mut proxy_dirty = ui
        .data(|data| data.get_temp::<bool>(proxy_dirty_id))
        .unwrap_or(false);
    let mut changed = false;
    let mut any_visible = false;
    let open_folder = gettext(locale, "Open folder");

    let wanted = app
        .settings
        .web_client_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string);
    let in_use = wanted
        .as_deref()
        .is_some_and(|wanted| app.web_app.as_deref() == Some(wanted));
    let account = gettext(locale, "Account");
    let sign_out = gettext(locale, "Sign out");
    let account_rows = [
        RowText::new(
            gettext(locale, "Personal Spotify app"),
            gettext(
                locale,
                "Use a personal Development Mode app for a separate API quota. The shared app stays active.",
            ),
        ),
        RowText::new(
            gettext(locale, "Create an app"),
            gettext(
                locale,
                "Create one for free in Spotify's developer dashboard.",
            ),
        )
        .when(!in_use),
        RowText::new(
            gettext(locale, "Personal app ready"),
            gettext(
                locale,
                "Supported requests use your app. Other requests use the shared app.",
            ),
        )
        .when(in_use),
        RowText::new(
            gettext(locale, "Authorize your personal app"),
            gettext(
                locale,
                "Spotify opens in your browser to verify the account.",
            ),
        )
        .when(!in_use && wanted.is_some()),
        RowText::new(
            gettext(locale, "Remove personal app"),
            gettext(locale, "Shared access remains signed in."),
        )
        .when(!in_use && wanted.is_none() && app.web_app.is_some()),
        RowText::new(sign_out.clone(), account.clone()),
    ];
    if section_matches(&needle, &account, &account_rows) {
        any_visible = true;
        section(ui, &palette, &account, |ui| {
            if row_matches(&needle, &format!("{sign_out} {account}"), "") {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let avatar = app.user.as_ref().and_then(|user| {
                        pick_image(&user.images, app.art_px(56.0)).map(str::to_string)
                    });
                    widgets::cover(ui, &palette, avatar.as_deref(), 56.0, 28.0, Icon::User);
                    ui.vertical(|ui| {
                        let name = app
                            .user
                            .as_ref()
                            .map(|user| user.name().to_string())
                            .unwrap_or_default();
                        theme::text(ui, name, theme::semibold(16.0), palette.text);
                        let product = app
                            .user
                            .as_ref()
                            .and_then(|user| user.product.clone())
                            .map(|product| match product.as_str() {
                                "premium" => "Spotify Premium".to_string(),
                                "free" | "open" => {
                                    gettext(locale, "Spotify Free, local playback needs Premium")
                                        .into_owned()
                                }
                                other => other.to_string(),
                            })
                            .unwrap_or_default();
                        theme::text(ui, product, theme::regular(13.0), palette.secondary);
                        if let Some(username) =
                            app.local.connected.then(|| app.local.username.clone())
                            && !username.is_empty()
                        {
                            theme::text(
                                ui,
                                // Translators: {username} is the Spotify account's user name.
                                gettext(locale, "Connected as {username}")
                                    .replace("{username}", &username),
                                theme::regular(12.0),
                                palette.dim,
                            );
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::pill_button(ui, &palette, &sign_out, false).clicked() {
                            app.actions.push(Action::SignOut);
                        }
                    });
                });
                ui.add_space(10.0);
            }
            let mut client_id = app.settings.web_client_id.clone().unwrap_or_default();
            filtered_row(ui, &palette, &needle, &account, &account_rows[0], |ui| {
                let response = Frame::new()
                    .fill(palette.surface)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        widgets::text_edit(
                            ui,
                            app.locale,
                            egui::TextEdit::singleline(&mut client_id)
                                .id(egui::Id::new("personal-web-client-id"))
                                .hint_text(
                                    egui::RichText::new(gettext(locale, "Client ID"))
                                        .color(palette.dim),
                                )
                                .font(theme::regular(13.0))
                                .frame(egui::Frame::NONE)
                                .desired_width(200.0),
                        )
                    })
                    .inner;
                if ui
                    .data_mut(|data| data.remove_temp::<bool>(egui::Id::new(PERSONAL_APP_FOCUS_ID)))
                    .unwrap_or(false)
                {
                    response.scroll_to_me(Some(Align::Center));
                    response.request_focus();
                }
                if response.changed() {
                    let trimmed = client_id.trim().to_string();
                    app.settings.web_client_id = (!trimmed.is_empty()).then_some(trimmed);
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &account, &account_rows[1], |ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Setup guide"), false)
                    .clicked()
                {
                    app.actions.push(Action::OpenUrl(
                        "https://spotifast.rocks/make-it-even-faster/#make-a-spotify-app".into(),
                    ));
                }
            });
            if in_use {
                filtered_row(ui, &palette, &needle, &account, &account_rows[2], |ui| {
                    if theme::pill_button(ui, &palette, &gettext(locale, "Remove"), false).clicked()
                    {
                        app.settings.web_client_id = None;
                        app.actions.push(Action::ConfigurePersonalWebApp);
                    }
                });
            } else if wanted.is_some() {
                filtered_row(ui, &palette, &needle, &account, &account_rows[3], |ui| {
                    if theme::pill_button(ui, &palette, &gettext(locale, "Authorize"), true)
                        .clicked()
                    {
                        app.actions.push(Action::ConfigurePersonalWebApp);
                    }
                });
            } else if app.web_app.is_some() {
                filtered_row(ui, &palette, &needle, &account, &account_rows[4], |ui| {
                    if theme::pill_button(ui, &palette, &gettext(locale, "Remove"), false).clicked()
                    {
                        app.actions.push(Action::ConfigurePersonalWebApp);
                    }
                });
            }
        });
    }

    let (status, detail, action) = match &app.local_playback {
        crate::backend::LocalPlayback::Ready { .. } => (
            pgettext(locale, "playback status", "Ready"),
            gettext(locale, "This computer is a Spotify Connect device."),
            None,
        ),
        crate::backend::LocalPlayback::Authorizing => (
            pgettext(locale, "playback status", "Setting up"),
            gettext(locale, "Finish authorizing in your browser."),
            None,
        ),
        crate::backend::LocalPlayback::Connecting => (
            pgettext(locale, "playback status", "Connecting"),
            gettext(locale, "Connecting to Spotify…"),
            None,
        ),
        crate::backend::LocalPlayback::WaitingForNetwork => (
            pgettext(locale, "playback status", "Waiting for network"),
            gettext(
                locale,
                "Waiting for network connectivity to resume playback.",
            ),
            None,
        ),
        crate::backend::LocalPlayback::Failed(message) => (
            pgettext(locale, "playback status", "Unavailable"),
            message.clone().into(),
            Some(gettext(locale, "Try again")),
        ),
        crate::backend::LocalPlayback::Unavailable => (
            pgettext(locale, "playback status", "Not set up"),
            gettext(
                locale,
                "Requires Spotify Premium and a one-time browser sign-in.",
            ),
            Some(gettext(locale, "Enable playback here")),
        ),
    };
    let playback = gettext(locale, "Playback on this computer");
    let normalize_volume = gettext(locale, "Normalize volume");
    let autoplay = gettext(locale, "Autoplay");
    let gapless = gettext(locale, "Gapless playback");
    let keep_playing = gettext(locale, "Keep music playing when the window closes");
    let update_checks = gettext(locale, "Automatic update checks");
    let audio_cache = gettext(locale, "Audio cache");
    let apply_playback = gettext(locale, "Apply and restart playback");
    let apply_playback_note = gettext(locale, "Restart local playback to apply these settings.");
    let download_updates = gettext(locale, "Download updates automatically");
    let show_in_dock = gettext(locale, "Show in Dock");
    let start_with_computer = gettext(locale, "Start with your computer");
    let start_choice = app.start_with_computer();
    let start_detail = start_with_computer_detail(
        locale,
        app.autostart,
        start_choice,
        app.settings.keep_playing_in_background,
    );
    let start_available = app
        .autostart
        .is_some_and(|state| state != fastframe_autostart::State::Unsupported);
    let playback_rows = [
        RowText::new(
            // Translators: {status} is a playback state such as Ready or Not set up.
            gettext(locale, "Status: {status}").replace("{status}", &status),
            detail,
        ),
        RowText::new(
            gettext(locale, "Device name"),
            gettext(locale, "How this computer appears in Spotify Connect."),
        ),
        RowText::new(
            gettext(locale, "Audio quality"),
            gettext(locale, "Higher bitrates use more data and cache space."),
        ),
        RowText::new(
            normalize_volume.clone(),
            gettext(locale, "Keep loud and quiet tracks at a similar level."),
        ),
        RowText::new(
            autoplay.clone(),
            gettext(locale, "Keep playing similar songs when your music ends."),
        ),
        RowText::new(
            gapless.clone(),
            gettext(locale, "Play tracks without silence between them."),
        ),
        RowText::new(
            keep_playing.clone(),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "Motion Music hides to the system tray. Quit from the tray menu or with Ctrl+Q.",
                ),
                &gettext(
                    locale,
                    "Motion Music hides to the system tray. Quit from the tray menu or with Cmd+Q.",
                ),
            )
            .to_owned(),
        ),
        RowText::new(
            update_checks.clone(),
            gettext(locale, "Checks GitHub once a day. No personal data is sent."),
        ),
        RowText::new(
            gettext(locale, "Output buffer"),
            gettext(
                locale,
                "More buffering can prevent clicks on busy computers. Less buffering makes controls respond sooner.",
            ),
        )
        .when(cfg!(windows)),
        RowText::new(
            audio_cache.clone(),
            gettext(locale, "Save downloaded audio for later playback."),
        ),
        RowText::new(apply_playback.clone(), apply_playback_note.clone()).when(playback_dirty),
        RowText::new(gettext(locale, "Playback settings applied"), "").when(!playback_dirty),
        RowText::new(
            download_updates.clone(),
            gettext(
                locale,
                "Downloads in the background. You choose when to restart.",
            ),
        ),
        RowText::new(
            gettext(locale, "MacBook notch widget"),
            gettext(
                locale,
                "Show interactive Now Playing widget when hovering over the notch.",
            ),
        )
        .when(cfg!(target_os = "macos")),
        RowText::new(gettext(locale, "Local files"), local_files_detail(app)),
        RowText::new(
            show_in_dock.clone(),
            gettext(
                locale,
                "When off, Motion Music lives in the menu bar and leaves Cmd+Tab. Open it from its menu-bar icon.",
            ),
        )
        .when(cfg!(target_os = "macos")),
        // The macOS menu bar already draws its icon black or white to match.
        RowText::new(
            gettext(locale, "Tray icon"),
            gettext(locale, "White or black can match your panel or taskbar."),
        )
        .when(!cfg!(target_os = "macos")),
        RowText::new(start_with_computer.clone(), start_detail).when(start_available),
        RowText::new(
            gettext(locale, "Default speaker"),
            gettext(
                locale,
                "The speaker Motion Music controls when it starts. It is chosen as soon as Spotify lists it, unless something is already playing elsewhere.",
            ),
        ),
    ];
    if section_matches(&needle, &playback, &playback_rows) {
        any_visible = true;
        section(ui, &palette, &playback, |ui| {
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[0], |ui| {
                if let Some(label) = action {
                    if theme::pill_button(ui, &palette, &label, true).clicked() {
                        app.actions.push(Action::EnablePlayback);
                    }
                } else if app.local_ready
                    && theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::Refresh),
                        &gettext(locale, "Reconnect"),
                        false,
                    )
                    .clicked()
                {
                    app.actions.push(Action::RestartEngine);
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[1], |ui| {
                let response = Frame::new()
                    .fill(palette.surface)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        widgets::text_edit(
                            ui,
                            locale,
                            egui::TextEdit::singleline(&mut app.settings.device_name)
                                .font(theme::regular(14.0))
                                .frame(egui::Frame::NONE)
                                .desired_width(200.0),
                        )
                    })
                    .inner;
                if response.changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &playback,
                &playback_rows[18],
                220.0,
                |ui| {
                    if default_speaker_picker(app, ui) {
                        changed = true;
                    }
                },
            );
            // Normal to Very high, left to right when side by side and top
            // to bottom in a column.
            let choices = [
                (96u16, gettext(locale, "Normal · 96 kbps")),
                (160, gettext(locale, "High · 160 kbps")),
                (320, gettext(locale, "Very high · 320 kbps")),
            ];
            let choice_gap = 6.0;
            let choices_width = choices
                .iter()
                .map(|(_, label)| theme::soft_button_width(ui, label))
                .sum::<f32>()
                + choice_gap * (choices.len() - 1) as f32;
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &playback,
                &playback_rows[2],
                choices_width,
                |ui| {
                    let mut choose = |ui: &mut egui::Ui, kbps: u16, label: &str| {
                        if theme::soft_button(
                            ui,
                            &palette,
                            None,
                            label,
                            app.settings.bitrate == kbps,
                        )
                        .clicked()
                            && app.settings.bitrate != kbps
                        {
                            app.settings.bitrate = kbps;
                            changed = true;
                            playback_dirty = true;
                        }
                    };
                    if ui.available_width() >= choices_width {
                        // Laid right to left, so the last choice goes first.
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = choice_gap;
                            for (kbps, label) in choices.iter().rev() {
                                choose(ui, *kbps, label);
                            }
                        });
                    } else {
                        // Too narrow even for a line of their own: a column.
                        ui.with_layout(Layout::top_down(Align::Max), |ui| {
                            ui.spacing_mut().item_spacing.y = choice_gap;
                            for (kbps, label) in &choices {
                                choose(ui, *kbps, label);
                            }
                        });
                    }
                },
            );
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[3], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &normalize_volume,
                    &mut app.settings.normalisation,
                )
                .changed()
                {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[4], |ui| {
                if widgets::switch(ui, &palette, &autoplay, &mut app.settings.autoplay).changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[5], |ui| {
                if widgets::switch(ui, &palette, &gapless, &mut app.settings.gapless).changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[6], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &keep_playing,
                    &mut app.settings.keep_playing_in_background,
                )
                .changed()
                {
                    changed = true;
                }
            });
            // Applied by the app's next pass (App::sync_dock_icon).
            #[cfg(target_os = "macos")]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[15], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &show_in_dock,
                    &mut app.settings.mac_show_in_dock,
                )
                .changed()
                {
                    changed = true;
                }
            });
            {
                use crate::settings::TrayIcon;
                let choices = [
                    (TrayIcon::Colour, pgettext(locale, "tray icon", "Colour")),
                    (TrayIcon::White, pgettext(locale, "tray icon", "White")),
                    (TrayIcon::Black, pgettext(locale, "tray icon", "Black")),
                ];
                let choice_gap = 6.0;
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + choice_gap * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &playback,
                    &playback_rows[16],
                    choices_width,
                    |ui| {
                        let mut choose = |ui: &mut egui::Ui, icon: TrayIcon, label: &str| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.tray_icon == icon,
                            )
                            .clicked()
                                && app.settings.tray_icon != icon
                            {
                                app.settings.tray_icon = icon;
                                changed = true;
                            }
                        };
                        if ui.available_width() >= choices_width {
                            // Laid right to left, so the last choice goes first.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = choice_gap;
                                for (icon, label) in choices.iter().rev() {
                                    choose(ui, *icon, label);
                                }
                            });
                        } else {
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.y = choice_gap;
                                for (icon, label) in &choices {
                                    choose(ui, *icon, label);
                                }
                            });
                        }
                    },
                );
            }
            if start_available {
                start_with_computer_row(
                    app,
                    ui,
                    &palette,
                    &needle,
                    &playback,
                    &playback_rows[17],
                    start_choice,
                );
            }
            #[cfg(target_os = "macos")]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[13], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &gettext(locale, "MacBook notch widget"),
                    &mut app.settings.mac_notch_widget,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[7], |ui| {
                ui.add_enabled_ui(crate::updates::ENABLED, |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &update_checks,
                        &mut app.settings.check_for_updates,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                })
                .response
                .on_hover_text(crate::updates::DISABLED_REASON);
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[12], |ui| {
                ui.add_enabled_ui(crate::updates::ENABLED, |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &download_updates,
                        &mut app.settings.download_updates_automatically,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                })
                .response
                .on_hover_text(crate::updates::DISABLED_REASON);
            });
            #[cfg(windows)]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[8], |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let current = app.settings.audio_buffer_ms;
                    for ms in [50u32, 100, 200] {
                        let label = format!("{ms} ms");
                        if theme::soft_button(ui, &palette, None, &label, current == ms).clicked()
                            && current != ms
                        {
                            app.settings.audio_buffer_ms = ms;
                            changed = true;
                            playback_dirty = true;
                        }
                    }
                });
            });
            let choose_folder = gettext(locale, "Choose folder");
            let remove_folder = gettext(locale, "Remove");
            let has_folder = app.settings.local_files_folder().is_some();
            // Pill buttons are a little wider than soft ones; the open
            // button carries an icon. Narrow windows put them under the text.
            let pill_width = |label: &str| theme::soft_button_width(ui, label) + 16.0;
            let folder_controls_width = pill_width(&choose_folder)
                + if has_folder {
                    pill_width(&remove_folder)
                        + theme::soft_button_width(ui, &open_folder)
                        + 22.0
                        + 12.0
                } else {
                    0.0
                };
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &playback,
                &playback_rows[14],
                folder_controls_width,
                |ui| {
                    // The control area lays out right-to-left: add the rightmost item first.
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if has_folder {
                        if theme::pill_button(ui, &palette, &remove_folder, false).clicked() {
                            app.actions.push(Action::ForgetLocalFilesFolder);
                        }
                        if theme::soft_button(
                            ui,
                            &palette,
                            Some(Icon::ExternalLink),
                            &open_folder,
                            false,
                        )
                        .clicked()
                        {
                            app.actions.push(Action::OpenLocalFilesFolder);
                        }
                    }
                    if theme::pill_button(ui, &palette, &choose_folder, false).clicked() {
                        app.actions.push(Action::ChooseLocalFilesFolder);
                    }
                },
            );
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[9], |ui| {
                // The control area lays out right-to-left: add the rightmost item first.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if widgets::switch(ui, &palette, &audio_cache, &mut app.settings.audio_cache)
                        .changed()
                    {
                        changed = true;
                        playback_dirty = true;
                    }
                    if app.settings.audio_cache {
                        ui.add_space(6.0);
                        for (mb, label) in [(4096u64, "4 GB"), (1024, "1 GB"), (512, "512 MB")] {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.audio_cache_mb == mb,
                            )
                            .clicked()
                                && app.settings.audio_cache_mb != mb
                            {
                                app.settings.audio_cache_mb = mb;
                                changed = true;
                                playback_dirty = true;
                            }
                        }
                    }
                });
            });
            ui.add_space(4.0);
            if playback_dirty
                || playback_rows[10].matches(&needle, &playback)
                || playback_rows[11].matches(&needle, &playback)
            {
                ui.horizontal(|ui| {
                    if playback_dirty {
                        if theme::pill_button(ui, &palette, &apply_playback, true).clicked() {
                            app.actions.push(Action::RestartEngine);
                            playback_dirty = false;
                        }
                        theme::subtle(ui, &palette, &apply_playback_note);
                    } else {
                        theme::subtle(ui, &palette, &gettext(locale, "Playback settings applied."));
                    }
                });
            }
        });
    }

    let interface = gettext(locale, "Interface");
    let interface_rows = [
        RowText::new(
            gettext(locale, "Layout"),
            gettext(
                locale,
                "Library adds an Apple Music-inspired Home, sidebar and player. Motion restores the original layout.",
            ),
        ),
        RowText::new(
            gettext(locale, "Library mode"),
            gettext(
                locale,
                "Choose dark or light, or use your saved colour theme and accent. Switching layouts keeps your theme.",
            ),
        ),
    ];
    if section_matches(&needle, &interface, &interface_rows) {
        use crate::settings::{InterfaceLayout, LibraryMode};
        any_visible = true;
        section(ui, &palette, &interface, |ui| {
            changed |= choice_row(
                ui,
                &palette,
                &needle,
                &interface,
                &interface_rows[0],
                &InterfaceLayout::ALL
                    .iter()
                    .map(|&v| (v, v.label(locale)))
                    .collect::<Vec<_>>(),
                &mut app.settings.interface_layout,
            );
            ui.add_enabled_ui(app.settings.library_layout(), |ui| {
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &interface,
                    &interface_rows[1],
                    &LibraryMode::ALL
                        .iter()
                        .map(|&v| (v, v.label(locale)))
                        .collect::<Vec<_>>(),
                    &mut app.settings.library_mode,
                );
            });
        });
    }

    let appearance = gettext(locale, "Appearance");
    let theme_title = gettext(locale, "Theme");
    let theme_guide = gettext(locale, "How to make a theme");
    let themes_folder = gettext(locale, "Open themes folder");
    let accent_from_art = gettext(locale, "Colour from album art");
    let sidebar_compact = gettext(locale, "Compact library sidebar");
    let tracklist_compact = gettext(locale, "Compact track list");
    let middle_click = gettext(locale, "Middle-click autoscroll");
    let custom_titlebar = gettext(locale, "Custom title bar");
    let show_custom_titlebar = cfg!(target_os = "linux") || app.windows_controls_visible();
    let player_bar_vis = gettext(locale, "Player bar visualizer");
    let player_bar_vis_click = gettext(locale, "Click player bar to change visualizer");
    let visualizer_colours = gettext(locale, "Visualizer colours");
    let beat_pulse = gettext(locale, "Beat pulse");
    let living_gradients = gettext(locale, "Living gradients");
    let cover_theme = gettext(locale, "Theme from this cover");
    let page_transitions = gettext(locale, "Page transitions");
    // Follow system's own light and dark palettes. Omarchy's palette already
    // follows the desktop, so they are offered only without it.
    let show_pair = app.settings.custom_theme.is_none()
        && app.settings.theme == ThemeChoice::System
        && !app.custom_themes.follows_omarchy();
    let pair_row = |base: fastframe_theme::Base| {
        let (title, usage) = match base {
            fastframe_theme::Base::Light => (
                gettext(locale, "Light mode theme"),
                gettext(
                    locale,
                    "Used while your computer is in light mode. Only light themes are listed.",
                ),
            ),
            fastframe_theme::Base::Dark => (
                gettext(locale, "Dark mode theme"),
                gettext(
                    locale,
                    "Used while your computer is in dark mode. Only dark themes are listed.",
                ),
            ),
        };
        let detail = theme::pair_detail(&app.custom_themes, locale, &app.settings.theme_pair, base);
        RowText::new(title, if detail.is_empty() { usage } else { detail }).when(show_pair)
    };
    let appearance_rows = [
        RowText::new(theme_title.clone(), {
            let detail = theme::catalog_detail(
                &app.custom_themes,
                locale,
                app.settings.custom_theme.as_deref(),
            );
            if !detail.is_empty() {
                detail
            } else if app.custom_themes.follows_omarchy() {
                gettext(locale, "Follow system uses your Omarchy colours.")
            } else {
                gettext(
                    locale,
                    "{count} Motion themes in every colour family, with light, dark and gradient choices. Browse the colour tabs below or search for a colour name. Follow system uses your desktop's light or dark appearance.",
                )
                .replace("{count}", &theme::MotionTheme::ALL.len().to_string())
                .into()
            }
        }),
        RowText::new(
            gettext(locale, "Language"),
            gettext(
                locale,
                "System follows your computer's language. Untranslated text stays in English.",
            ),
        ),
        RowText::new(
            accent_from_art.clone(),
            gettext(
                locale,
                "Use the current cover's colour on pages and the player bar.",
            ),
        ),
        RowText::new(
            sidebar_compact.clone(),
            gettext(locale, "Show names without covers in the sidebar."),
        ),
        RowText::new(
            tracklist_compact.clone(),
            gettext(locale, "Show each track on one line without a cover."),
        ),
        RowText::new(
            gettext(locale, "Interface zoom"),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "Ctrl+Plus and Ctrl+Minus work anywhere; Ctrl+0 resets.",
                ),
                &gettext(
                    locale,
                    "Cmd+Plus and Cmd+Minus work anywhere; Cmd+0 resets.",
                ),
            )
            .to_owned(),
        ),
        RowText::new(
            middle_click.clone(),
            gettext(
                locale,
                "Middle-click a list, then move the pointer to scroll it. Off by default, because a middle click usually pastes on Linux.",
            ),
        )
        .when(cfg!(target_os = "linux")),
        RowText::new(
            custom_titlebar.clone(),
            gettext(
                locale,
                "Draw Motion Music's own title bar and window buttons instead of the desktop's.",
            ),
        )
        .when(show_custom_titlebar),
        RowText::new(
            player_bar_vis.clone(),
            gettext(
                locale,
                if cfg!(windows) {
                    "Audio-reactive effects for Motion Music playback, or audio from Spotify and other apps on the default Windows output. No microphone or audio recording. Heart your favourites in the list: with two or more, clicking the player bar and shuffle move between them alone."
                } else {
                    "Audio-reactive spectrum, waveforms, ocean waves, a city skyline, fireflies and more during local playback. Heart your favourites in the list: with two or more, clicking the player bar and shuffle move between them alone."
                },
            ),
        ),
        RowText::new(
            player_bar_vis_click.clone(),
            gettext(locale, "Allow clicks on empty player bar space to cycle the visualizer."),
        ),
        RowText::new(
            gettext(locale, "Frame rate"),
            gettext(
                locale,
                "How often the player bar and mini player visualizers draw. Lower rates use fewer resources. MilkDrop has its own.",
            ),
        ),
        pair_row(fastframe_theme::Base::Light),
        pair_row(fastframe_theme::Base::Dark),
        RowText::new(
            visualizer_colours.clone(),
            gettext(
                locale,
                "Album art follows the playing cover while Colour from album art is on. Theme keeps your theme's colours, including a gradient's three, whatever is playing. Rainbow, Fire, Ice, Neon, Sunset and Forest are colour schemes of their own, for the visualizers, beat pulse and every effect that uses their colours.",
            ),
        ),
        RowText::new(
            page_transitions.clone(),
            gettext(
                locale,
                "Choose the styles shuffled when a page changes. Back and Forward always swipe their own way. Turn every style off to change pages at once.",
            ),
        ),
        RowText::new(
            beat_pulse.clone(),
            gettext(
                locale,
                "Glow softly at the top of the player bar and around the play button on the beat, in the visualizer's colours, from the same audio the visualizers use.",
            ),
        ),
        RowText::new(
            living_gradients.clone(),
            gettext(
                locale,
                "Let a gradient theme's colours sway gently while music plays, keeping the same colours. They hold still while paused.",
            ),
        ),
        RowText::new(
            cover_theme.clone(),
            gettext(
                locale,
                "Make a dark theme from the playing song's cover, save it in your themes folder and use it now. Ctrl+Shift+T does the same.",
            ),
        ),
        RowText::new(
            gettext(locale, "Beat pulse strength"),
            gettext(
                locale,
                "How brightly the beat pulse glows. Subtle is a soft glow; Strong is as bright as before.",
            ),
        ),
        RowText::new(
            gettext(locale, "Gradient drift speed"),
            gettext(locale, "How quickly living gradients sway between their colours."),
        ),
        RowText::new(
            gettext(locale, "Click effect"),
            gettext(
                locale,
                "What a click on Home, Search, My Wrapped, a playlist, a card or a song shows. Off turns it off.",
            ),
        ),
        RowText::new(
            gettext(locale, "Box shape"),
            gettext(
                locale,
                "The corners of cards, covers and highlighted rows. Rounded is the usual look.",
            ),
        ),
        RowText::new(
            gettext(locale, "Visualizer shuffle"),
            gettext(
                locale,
                "Change to a different visualizer for each song or every minute, fading softly from one to the next.",
            ),
        ),
        RowText::new(
            gettext(locale, "Visualizer listens to"),
            gettext(
                locale,
                "On Windows, while another app such as Soloist plays the music, listen only to that player (Soloist, else the Spotify app) or to everything on this PC. Uses everything while neither is open.",
            ),
        ),
    ];
    let motion_themes_match = theme::MotionTheme::ALL
        .into_iter()
        .any(|preset| motion_theme_matches(&needle, preset));
    if section_matches(&needle, &appearance, &appearance_rows) || motion_themes_match {
        any_visible = true;
        section(ui, &palette, &appearance, |ui| {
            // Wide enough for the theme's two buttons side by side.
            let theme_buttons_width = theme::soft_button_width(ui, &theme_guide)
                + theme::soft_button_width(ui, &themes_folder)
                + 6.0;
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[0],
                theme_buttons_width,
                |ui| {
                    ui.with_layout(Layout::top_down(Align::Max), |ui| {
                        let selected = app
                            .settings
                            .custom_theme
                            .as_deref()
                            .map(|filename| fastframe_theme::display_name(filename).into())
                            .unwrap_or_else(|| app.settings.theme.label(locale));
                        let response = egui::ComboBox::from_id_salt("appearance_theme")
                            .selected_text(selected.as_ref())
                            .height(400.0)
                            .width(220.0_f32.min(ui.available_width()))
                            .show_ui(ui, |ui| {
                                for choice in ThemeChoice::ALL {
                                    if ui
                                        .selectable_label(
                                            app.settings.custom_theme.is_none()
                                                && app.settings.theme == choice,
                                            choice.label(locale).as_ref(),
                                        )
                                        .clicked()
                                    {
                                        app.actions.push(Action::SetTheme(choice));
                                    }
                                }
                                for family in theme::MotionTheme::FAMILIES {
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new(family)
                                            .color(palette.secondary)
                                            .strong(),
                                    );
                                    for preset in theme::MotionTheme::ALL
                                        .into_iter()
                                        .filter(|preset| preset.family() == family)
                                    {
                                        let choice = ThemeChoice::Motion(preset);
                                        let colours = preset.palette();
                                        ui.horizontal(|ui| {
                                            let (swatch, _) = ui.allocate_exact_size(
                                                Vec2::new(36.0, 16.0),
                                                egui::Sense::hover(),
                                            );
                                            if let Some(stops) = preset.gradient() {
                                                theme::paint_gradient(ui, swatch, stops, 4);
                                            } else {
                                                ui.painter().rect_filled(swatch, 4, colours.panel);
                                            }
                                            ui.painter().rect_filled(
                                                egui::Rect::from_min_max(
                                                    swatch.center_top(),
                                                    swatch.max,
                                                ),
                                                4,
                                                colours.accent,
                                            );
                                            if ui
                                                .selectable_label(
                                                    app.settings.custom_theme.is_none()
                                                        && app.settings.theme == choice,
                                                    preset.name(),
                                                )
                                                .clicked()
                                            {
                                                app.actions.push(Action::SetTheme(choice));
                                            }
                                        });
                                    }
                                }
                                if app.custom_themes.picker_themes().next().is_some() {
                                    ui.separator();
                                }
                                for theme in app.custom_themes.picker_themes() {
                                    if ui
                                        .selectable_label(
                                            app.settings.custom_theme.as_deref()
                                                == Some(theme.filename.as_str()),
                                            fastframe_theme::display_name(&theme.filename),
                                        )
                                        .clicked()
                                    {
                                        app.actions
                                            .push(Action::SetCustomTheme(theme.filename.clone()));
                                    }
                                }
                            });
                        response.response.widget_info(|| {
                            let mut info = egui::WidgetInfo::labeled(
                                egui::WidgetType::ComboBox,
                                ui.is_enabled(),
                                theme_title.as_ref(),
                            );
                            info.current_text_value = Some(selected.to_string());
                            info
                        });
                        // The guide to writing a theme sits beside the folder
                        // it goes in, and above it when both do not fit.
                        let (guide, folder) = (&theme_guide, &themes_folder);
                        let gap = 6.0;
                        let mut buttons = |ui: &mut egui::Ui| {
                            if theme::soft_button(ui, &palette, Some(Icon::Globe), guide, false)
                                .clicked()
                            {
                                app.actions.push(Action::OpenUrl(THEMES_GUIDE_URL.into()));
                            }
                            if theme::soft_button(
                                ui,
                                &palette,
                                Some(Icon::ExternalLink),
                                folder,
                                false,
                            )
                            .clicked()
                            {
                                app.actions.push(Action::OpenThemesFolder);
                            }
                        };
                        let both = theme::soft_button_width(ui, guide)
                            + theme::soft_button_width(ui, folder)
                            + gap;
                        if ui.available_width() >= both {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                buttons(ui);
                            });
                        } else {
                            ui.spacing_mut().item_spacing.y = gap;
                            buttons(ui);
                        }
                    });
                },
            );
            for (row, base) in [
                (&appearance_rows[11], fastframe_theme::Base::Light),
                (&appearance_rows[12], fastframe_theme::Base::Dark),
            ] {
                filtered_row(ui, &palette, &needle, &appearance, row, |ui| {
                    pair_picker(app, ui, base, &row.title);
                });
            }
            motion_theme_gallery(app, ui, &needle);
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[1],
                |ui| language_picker(app, ui),
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[2],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &accent_from_art,
                        &mut app.settings.accent_from_art,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            {
                use crate::settings::PlayerBarVis;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[8],
                    200.0,
                    |ui| {
                        let selected = app.settings.player_bar_vis.label(locale);
                        let response = egui::ComboBox::from_id_salt("player_bar_visualizer")
                            .height(420.0)
                            .selected_text(selected.as_ref())
                            .width(200.0_f32.min(ui.available_width()))
                            .show_ui(ui, |ui| {
                                // Hearted ones first; a heart beside each
                                // adds or takes it away.
                                let favourites = app.settings.favourite_visualisers.clone();
                                let (hearted, others): (Vec<_>, Vec<_>) = PlayerBarVis::ALL
                                    .into_iter()
                                    .partition(|mode| favourites.contains(mode));
                                for mode in hearted.into_iter().chain(others) {
                                    ui.horizontal(|ui| {
                                        let loved = favourites.contains(&mode);
                                        if mode != PlayerBarVis::Off
                                            && theme::icon_button(
                                                ui,
                                                if loved {
                                                    Icon::HeartFilled
                                                } else {
                                                    Icon::Heart
                                                },
                                                14.0,
                                                if loved { palette.accent } else { palette.dim },
                                                palette.text,
                                                &if loved {
                                                    gettext(locale, "Remove from favourites")
                                                } else {
                                                    gettext(locale, "Add to favourites")
                                                },
                                            )
                                            .clicked()
                                        {
                                            let list = &mut app.settings.favourite_visualisers;
                                            if loved {
                                                list.retain(|kept| *kept != mode);
                                            } else {
                                                list.push(mode);
                                            }
                                            changed = true;
                                        }
                                        if mode == PlayerBarVis::Off {
                                            ui.add_space(14.0 + theme::ICON_BUTTON_PAD);
                                        }
                                        if ui
                                            .selectable_label(
                                                app.settings.player_bar_vis == mode,
                                                mode.label(locale).as_ref(),
                                            )
                                            .clicked()
                                            && app.settings.player_bar_vis != mode
                                        {
                                            app.settings.player_bar_vis = mode;
                                            changed = true;
                                        }
                                    });
                                }
                            });
                        response.response.widget_info(|| {
                            let mut info = egui::WidgetInfo::labeled(
                                egui::WidgetType::ComboBox,
                                ui.is_enabled(),
                                player_bar_vis.as_ref(),
                            );
                            info.current_text_value = Some(selected.to_string());
                            info
                        });
                    },
                );
            }

            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[9],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &player_bar_vis_click,
                        &mut app.settings.player_bar_vis_click,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[10],
                |ui| {
                    if let Some(rate) = frame_rate_dial(
                        ui,
                        &palette,
                        locale,
                        app.visualiser_screen_hz(),
                        app.settings.visualizer_fps,
                    ) {
                        app.settings.visualizer_fps = rate;
                        changed = true;
                    }
                },
            );
            {
                use crate::settings::VisColours;
                let schemes: Vec<_> = VisColours::ALL
                    .into_iter()
                    .map(|choice| (choice, choice.label(locale)))
                    .collect();
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[13],
                    &schemes,
                    &mut app.settings.visualizer_colours,
                );
            }
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[15],
                |ui| {
                    if widgets::switch(ui, &palette, &beat_pulse, &mut app.settings.beat_pulse)
                        .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[16],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &living_gradients,
                        &mut app.settings.living_gradients,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            {
                use crate::settings::{BoxShape, ClickEffect, GradientDrift, PulseStrength};
                let pulse: Vec<_> = PulseStrength::ALL
                    .into_iter()
                    .map(|choice| (choice, choice.label(locale)))
                    .collect();
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[18],
                    &pulse,
                    &mut app.settings.beat_pulse_strength,
                );
                let drift: Vec<_> = GradientDrift::ALL
                    .into_iter()
                    .map(|choice| (choice, choice.label(locale)))
                    .collect();
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[19],
                    &drift,
                    &mut app.settings.gradient_drift,
                );
                let effects: Vec<_> = ClickEffect::ALL
                    .into_iter()
                    .map(|choice| (choice, choice.label(locale)))
                    .collect();
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[20],
                    &effects,
                    &mut app.settings.click_effect,
                );
                let shapes: Vec<_> = BoxShape::ALL
                    .into_iter()
                    .map(|choice| (choice, choice.label(locale)))
                    .collect();
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[21],
                    &shapes,
                    &mut app.settings.box_shape,
                );
                let shuffles: Vec<_> = crate::settings::VisShuffle::ALL
                    .into_iter()
                    .map(|choice| (choice, choice.label(locale)))
                    .collect();
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[22],
                    &shuffles,
                    &mut app.settings.visualiser_shuffle,
                );
                let sources: Vec<_> = crate::settings::VisAudio::ALL
                    .into_iter()
                    .map(|choice| (choice, choice.label(locale)))
                    .collect();
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[23],
                    &sources,
                    &mut app.settings.visualiser_audio,
                );
            }
            {
                let make = gettext(locale, "Make theme");
                let width = theme::soft_button_width(ui, &make);
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[17],
                    width,
                    |ui| {
                        let ready = app.now_playing().is_some();
                        if ui
                            .add_enabled_ui(ready, |ui| {
                                theme::soft_button(ui, &palette, Some(Icon::Sparkles), &make, false)
                            })
                            .inner
                            .clicked()
                        {
                            app.actions.push(Action::ThemeFromCover);
                        }
                    },
                );
            }
            if appearance_rows[14].matches(&needle.trim().to_lowercase(), &appearance) {
                use super::motion::PageTransition;
                let all_label = gettext(locale, "All");
                let none_label = gettext(locale, "None");
                let gap = 6.0;
                let width = theme::soft_button_width(ui, &all_label)
                    + theme::soft_button_width(ui, &none_label)
                    + gap;
                let off = &mut app.settings.page_reveals_off;
                widgets::setting_row_sized(
                    ui,
                    &palette,
                    &appearance_rows[14].title,
                    &appearance_rows[14].description,
                    width,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            if theme::soft_button(ui, &palette, None, &none_label, false).clicked()
                            {
                                *off = PageTransition::ALL
                                    .iter()
                                    .map(|style| style.key().to_owned())
                                    .collect();
                                changed = true;
                            }
                            if theme::soft_button(ui, &palette, None, &all_label, false).clicked()
                                && !off.is_empty()
                            {
                                off.clear();
                                changed = true;
                            }
                        });
                    },
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for style in PageTransition::ALL {
                        let on = !off.iter().any(|key| key == style.key());
                        let response = ui.add(
                            egui::Button::selectable(on, gettext(locale, style.label()).as_ref())
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                        if response.clicked() {
                            if on {
                                off.push(style.key().to_owned());
                            } else {
                                off.retain(|key| key != style.key());
                            }
                            changed = true;
                        }
                    }
                });
                ui.add_space(6.0);
            }
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[3],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &sidebar_compact,
                        &mut app.settings.sidebar_compact,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[4],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &tracklist_compact,
                        &mut app.settings.tracklist_compact,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[5],
                |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let mut zoom = app.settings.zoom;
                        if theme::soft_button(ui, &palette, None, "+", false).clicked() {
                            zoom = (zoom + 0.1).min(2.5);
                        }
                        theme::text(
                            ui,
                            format!("{:.0}%", zoom * 100.0),
                            theme::medium(13.5),
                            palette.text,
                        );
                        if theme::soft_button(ui, &palette, None, "-", false).clicked() {
                            zoom = (zoom - 0.1).max(0.5);
                        }
                        if (zoom - app.settings.zoom).abs() > 0.001 {
                            app.settings.zoom = zoom;
                            ui.ctx().set_zoom_factor(zoom);
                            app.mark_settings_dirty();
                        }
                    });
                },
            );
            if cfg!(target_os = "linux") {
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[6],
                    |ui| {
                        if widgets::switch(
                            ui,
                            &palette,
                            &middle_click,
                            &mut app.settings.middle_click_autoscroll,
                        )
                        .changed()
                        {
                            changed = true;
                        }
                    },
                );
            }
            if show_custom_titlebar {
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[7],
                    |ui| {
                        let mut custom = app.settings.custom_titlebar;
                        if widgets::switch(ui, &palette, &custom_titlebar, &mut custom).changed() {
                            app.actions.push(Action::SetCustomTitlebar(custom));
                        }
                    },
                );
            }
        });
    }

    let customise = gettext(locale, "Customise");
    let customise_rows = [
        RowText::new(
            gettext(locale, "Interface style"),
            gettext(
                locale,
                "Glass makes the sidebar, pages and player bar frosted and see-through, like iOS, over a blurred backdrop.",
            ),
        ),
        RowText::new(
            gettext(locale, "Glass frost"),
            gettext(
                locale,
                "How much of the backdrop shows through the glass. Heavy keeps words easiest to read.",
            ),
        ),
        RowText::new(
            gettext(locale, "Glass backdrop"),
            gettext(
                locale,
                "What shows through the glass: the playing song's cover, blurred, or soft clouds of your theme's colours.",
            ),
        ),
        RowText::new(
            gettext(locale, "Accent colour"),
            gettext(
                locale,
                "Your own accent for buttons, sliders and highlights, over any theme. Theme uses the theme's own.",
            ),
        ),
        RowText::new(
            gettext(locale, "Play button"),
            gettext(
                locale,
                "The play button's shape. Gradient fills it with the visualizer's colours.",
            ),
        ),
        RowText::new(
            gettext(locale, "Seek bar"),
            gettext(
                locale,
                "How the bar under the player's buttons is drawn: Classic, Thick, Line, Capsule, Segments, Dots, Glow, Gradient, Neon or Wave.",
            ),
        ),
        RowText::new(
            gettext(locale, "Visualizer intensity"),
            gettext(
                locale,
                "How strongly the player bar's visualizer shows behind the controls. The full window stage always shows it fully.",
            ),
        ),
        RowText::new(
            gettext(locale, "Cursor trail"),
            gettext(
                locale,
                "Sparks or a comet's tail in the visualizer's colours following the pointer.",
            ),
        ),
        RowText::new(
            gettext(locale, "Background pattern"),
            gettext(
                locale,
                "A faint pattern across the page behind everything: dots, a grid, diagonal lines, waves or stars.",
            ),
        ),
        RowText::new(
            gettext(locale, "Song row highlight"),
            gettext(
                locale,
                "How a song row shows the pointer over it: a soft fill, an outline, an accent bar or a glow.",
            ),
        ),
        RowText::new(
            gettext(locale, "Your name"),
            gettext(
                locale,
                "Home greets you by name, as in Good evening, Louis. Leave it empty for the greeting alone.",
            ),
        ),
        RowText::new(
            gettext(locale, "Show time left"),
            gettext(
                locale,
                "The player bar shows how long the song has left instead of its length. Clicking the time there swaps too.",
            ),
        ),
        RowText::new(
            gettext(locale, "Pattern motion"),
            gettext(
                locale,
                "The background pattern drifts slowly across the page. It redraws a few times a second while it moves; turn it off for a still pattern.",
            ),
        ),
    ];
    if section_matches(&needle, &customise, &customise_rows) {
        any_visible = true;
        section(ui, &palette, &customise, |ui| {
            use crate::settings::{
                ACCENTS, CursorTrail, GlassBackdrop, GlassFrost, InterfaceStyle, PlayButtonStyle,
                SeekStyle, VisIntensity,
            };
            fn labelled<T: Copy>(
                all: &[T],
                label: impl Fn(T) -> std::borrow::Cow<'static, str>,
            ) -> Vec<(T, std::borrow::Cow<'static, str>)> {
                all.iter().map(|choice| (*choice, label(*choice))).collect()
            }
            changed |= choice_row(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[0],
                &labelled(InterfaceStyle::ALL, |choice| choice.label(locale)),
                &mut app.settings.interface_style,
            );
            let glass = app.settings.interface_style == InterfaceStyle::Glass;
            ui.add_enabled_ui(glass, |ui| {
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &customise,
                    &customise_rows[1],
                    &labelled(GlassFrost::ALL, |choice| choice.label(locale)),
                    &mut app.settings.glass_frost,
                );
                changed |= choice_row(
                    ui,
                    &palette,
                    &needle,
                    &customise,
                    &customise_rows[2],
                    &labelled(GlassBackdrop::ALL, |choice| choice.label(locale)),
                    &mut app.settings.glass_backdrop,
                );
            });
            filtered_row(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[3],
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        if theme::soft_button(
                            ui,
                            &palette,
                            None,
                            &gettext(locale, "Theme"),
                            app.settings.custom_accent.is_none(),
                        )
                        .clicked()
                            && app.settings.custom_accent.is_some()
                        {
                            app.settings.custom_accent = None;
                            changed = true;
                        }
                        for rgb in ACCENTS {
                            let (rect, response) = ui
                                .allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                            let chosen = app.settings.custom_accent == Some(rgb);
                            let colour = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                            let hovered = response.hovered();
                            ui.painter().circle_filled(
                                rect.center(),
                                if hovered { 10.5 } else { 9.5 },
                                colour,
                            );
                            if chosen {
                                ui.painter().circle_stroke(
                                    rect.center(),
                                    11.5,
                                    egui::Stroke::new(2.0, palette.text),
                                );
                            }
                            let name = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::RadioButton,
                                    true,
                                    chosen,
                                    &name,
                                )
                            });
                            if response.on_hover_text(&name).clicked() && !chosen {
                                app.settings.custom_accent = Some(rgb);
                                changed = true;
                            }
                        }
                    });
                },
            );
            // The page: its pattern, and whether it drifts.
            changed |= choice_row(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[8],
                &labelled(crate::settings::BackgroundPattern::ALL, |choice| {
                    choice.label(locale)
                }),
                &mut app.settings.background_pattern,
            );
            ui.add_enabled_ui(
                app.settings.background_pattern != crate::settings::BackgroundPattern::None,
                |ui| {
                    filtered_row(
                        ui,
                        &palette,
                        &needle,
                        &customise,
                        &customise_rows[12],
                        |ui| {
                            let label = customise_rows[12].title.clone();
                            if widgets::switch(
                                ui,
                                &palette,
                                &label,
                                &mut app.settings.pattern_motion,
                            )
                            .changed()
                            {
                                changed = true;
                            }
                        },
                    );
                },
            );
            // The player bar.
            changed |= choice_row(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[4],
                &labelled(PlayButtonStyle::ALL, |choice| choice.label(locale)),
                &mut app.settings.play_button,
            );
            changed |= choice_row(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[5],
                &labelled(SeekStyle::ALL, |choice| choice.label(locale)),
                &mut app.settings.seek_style,
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[11],
                |ui| {
                    let label = customise_rows[11].title.clone();
                    if widgets::switch(ui, &palette, &label, &mut app.settings.time_remaining)
                        .changed()
                    {
                        changed = true;
                    }
                },
            );
            changed |= choice_row(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[6],
                &labelled(VisIntensity::ALL, |choice| choice.label(locale)),
                &mut app.settings.vis_intensity,
            );
            // Lists, the pointer and the greeting.
            changed |= choice_row(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[9],
                &labelled(crate::settings::RowHover::ALL, |choice| {
                    choice.label(locale)
                }),
                &mut app.settings.row_hover,
            );
            changed |= choice_row(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[7],
                &labelled(CursorTrail::ALL, |choice| choice.label(locale)),
                &mut app.settings.cursor_trail,
            );
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &customise,
                &customise_rows[10],
                200.0,
                |ui| {
                    let edit = egui::TextEdit::singleline(&mut app.settings.greeting_name)
                        .hint_text(gettext(locale, "Your name"))
                        .char_limit(40)
                        .desired_width(200.0_f32.min(ui.available_width()));
                    if widgets::text_edit(ui, locale, edit).changed() {
                        changed = true;
                    }
                },
            );
        });
    }

    let extras = gettext(locale, "Extras");
    let speaker_fade = gettext(locale, "Fade between speakers");
    let moving_art = gettext(locale, "Moving album art");
    let karaoke = gettext(locale, "Karaoke lyrics");
    let weekly_recap = gettext(locale, "Weekly recap");
    let global_shortcuts = gettext(locale, "Global shortcuts");
    let startup_animation = gettext(locale, "Startup animation");
    let sleep_timer = gettext(locale, "Sleep timer");
    let sleep_timer_button = gettext(locale, "Sleep timer on the player bar");
    let parallax = gettext(locale, "Parallax");
    let cover_sheen = gettext(locale, "Cover sheen");
    let extras_rows = [
        RowText::new(
            speaker_fade.clone(),
            gettext(
                locale,
                "The visualizers and beat pulse fade out and back in when the music moves to another speaker.",
            ),
        ),
        RowText::new(
            moving_art.clone(),
            gettext(
                locale,
                "The playing cover drifts towards the pointer and breathes with the music.",
            ),
        ),
        RowText::new(
            karaoke.clone(),
            gettext(
                locale,
                "In full screen lyrics, the line being sung fills with the visualizer's colours as it is sung.",
            ),
        ),
        RowText::new(
            weekly_recap.clone(),
            gettext(
                locale,
                "When a new week starts, show a recap of last week's listening. It is also on My Wrapped.",
            ),
        ),
        RowText::new(
            global_shortcuts.clone(),
            gettext(
                locale,
                "Control playback from any app: Ctrl+Alt+Space plays or pauses, Ctrl+Alt+Right and Left skip, Ctrl+Alt+Up and Down change the volume.",
            ),
        )
        .when(cfg!(windows)),
        RowText::new(
            startup_animation.clone(),
            gettext(
                locale,
                "A quick logo reveal in your theme's colours when Motion Music opens, about half a second, and a click or key skips it. It plays once per launch, not when you switch to or from the mini player.",
            ),
        ),
        RowText::new(
            gettext(locale, "Startup animation style"),
            gettext(
                locale,
                "Bloom, Iris, Spin, Curtain, Glow, Sweep, Pulse, Zoom or Mosaic, or Random for a different one each launch. Preview plays it now.",
            ),
        ),
        RowText::new(
            sleep_timer.clone(),
            gettext(
                locale,
                "Fade the music out over the last minute, then pause it. Also in the tray menu.",
            ),
        ),
        RowText::new(
            gettext(locale, "Sleep timer length"),
            gettext(locale, "How long the sleep timer runs when it is turned on here."),
        ),
        RowText::new(
            sleep_timer_button.clone(),
            gettext(
                locale,
                "Show the sleep timer's clock button on the player bar. The timer still works from here and the tray when it is hidden.",
            ),
        ),
        RowText::new(
            parallax.clone(),
            gettext(
                locale,
                "Depth as pages move: album and playlist headers shrink and fade as they scroll away, and soft clouds of colour behind Home follow the pointer.",
            ),
        ),
        RowText::new(
            cover_sheen.clone(),
            gettext(
                locale,
                "A band of light glides across a cover as the pointer moves over it.",
            ),
        ),
    ];
    if section_matches(&needle, &extras, &extras_rows) {
        any_visible = true;
        section(ui, &palette, &extras, |ui| {
            let switches: [(&RowText<'_>, &std::borrow::Cow<'_, str>, &mut bool); 6] = [
                (
                    &extras_rows[0],
                    &speaker_fade,
                    &mut app.settings.speaker_fade,
                ),
                (&extras_rows[1], &moving_art, &mut app.settings.moving_art),
                (&extras_rows[10], &parallax, &mut app.settings.parallax),
                (
                    &extras_rows[11],
                    &cover_sheen,
                    &mut app.settings.cover_sheen,
                ),
                (&extras_rows[2], &karaoke, &mut app.settings.karaoke_lyrics),
                (
                    &extras_rows[3],
                    &weekly_recap,
                    &mut app.settings.weekly_recap,
                ),
            ];
            for (row, label, value) in switches {
                filtered_row(ui, &palette, &needle, &extras, row, |ui| {
                    if widgets::switch(ui, &palette, label, value).changed() {
                        changed = true;
                    }
                });
            }
            if cfg!(windows) {
                filtered_row(ui, &palette, &needle, &extras, &extras_rows[4], |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &global_shortcuts,
                        &mut app.settings.global_shortcuts,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                });
            }
            filtered_row(ui, &palette, &needle, &extras, &extras_rows[5], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &startup_animation,
                    &mut app.settings.startup_animation,
                )
                .changed()
                {
                    changed = true;
                }
            });
            {
                use crate::settings::StartupStyle;
                let preview = gettext(locale, "Preview");
                let width = 170.0 + 6.0 + theme::soft_button_width(ui, &preview);
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &extras,
                    &extras_rows[6],
                    width,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let selected = app.settings.startup_style.label(locale);
                            let response = egui::ComboBox::from_id_salt("startup-style")
                                .selected_text(selected.as_ref())
                                .width(170.0_f32.min(ui.available_width()))
                                .show_ui(ui, |ui| {
                                    for style in StartupStyle::ALL {
                                        if ui
                                            .selectable_label(
                                                app.settings.startup_style == style,
                                                style.label(locale).as_ref(),
                                            )
                                            .clicked()
                                            && app.settings.startup_style != style
                                        {
                                            app.settings.startup_style = style;
                                            changed = true;
                                            // Show the one just chosen.
                                            super::flair::preview(ui.ctx(), style);
                                        }
                                    }
                                });
                            response.response.widget_info(|| {
                                let mut info = egui::WidgetInfo::labeled(
                                    egui::WidgetType::ComboBox,
                                    ui.is_enabled(),
                                    extras_rows[6].title.as_ref(),
                                );
                                info.current_text_value = Some(selected.to_string());
                                info
                            });
                            if theme::soft_button(
                                ui,
                                &palette,
                                Some(Icon::Sparkles),
                                &preview,
                                false,
                            )
                            .on_hover_text(gettext(locale, "Play the startup animation now"))
                            .clicked()
                            {
                                super::flair::preview(ui.ctx(), app.settings.startup_style);
                            }
                        });
                    },
                );
            }
            filtered_row(ui, &palette, &needle, &extras, &extras_rows[7], |ui| {
                let mut on = app.sleep_timer.is_some();
                if widgets::switch(ui, &palette, &sleep_timer, &mut on).changed() {
                    app.actions.push(Action::SetSleepTimer(
                        on.then_some(app.settings.sleep_timer_minutes),
                    ));
                }
            });
            let lengths: Vec<_> = crate::settings::SLEEP_TIMER_LENGTHS
                .into_iter()
                .map(|minutes| {
                    (
                        minutes,
                        std::borrow::Cow::Owned(
                            gettext(locale, "{count} minutes")
                                .replace("{count}", &minutes.to_string()),
                        ),
                    )
                })
                .collect();
            if choice_row(
                ui,
                &palette,
                &needle,
                &extras,
                &extras_rows[8],
                &lengths,
                &mut app.settings.sleep_timer_minutes,
            ) {
                changed = true;
                // A running timer starts again at the new length.
                if app.sleep_timer.is_some() {
                    app.actions.push(Action::SetSleepTimer(Some(
                        app.settings.sleep_timer_minutes,
                    )));
                }
            }
            filtered_row(ui, &palette, &needle, &extras, &extras_rows[9], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &sleep_timer_button,
                    &mut app.settings.sleep_timer_button,
                )
                .changed()
                {
                    changed = true;
                }
            });
        });
    }

    let proxy = gettext(locale, "Proxy");
    let proxy_rows = [RowText::new(
        gettext(locale, "Mode, host, port, username and password"),
        gettext(
            locale,
            "Off, System, HTTP or SOCKS5 proxy for network requests.",
        ),
    )];
    if section_matches(&needle, &proxy, &proxy_rows) {
        any_visible = true;
        ui.push_id("proxy-settings", |ui| {
    section(ui, &palette, &proxy, |ui| {
        widgets::setting_row(
            ui,
            &palette,
            &pgettext(locale, "proxy", "Mode"),
            &gettext(
                locale,
                "Off ignores environment variables. System uses them, and the OS proxy on macOS and Windows.",
            ),
            |_| {},
        );
        // The row's control slot is right-to-left and too narrow for four
        // choices; they sit on this line so they read Off, System, HTTP, SOCKS5.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for choice in ProxyMode::ALL {
                if theme::soft_button(
                    ui,
                    &palette,
                    None,
                    &choice.label(locale),
                    app.settings.proxy_mode == choice,
                )
                .clicked()
                    && app.settings.proxy_mode != choice
                {
                    app.settings.proxy_mode = choice;
                    changed = true;
                    app.actions.push(Action::ProxyEdited);
                    if choice.is_manual() {
                        proxy_dirty = true;
                    } else {
                        proxy_dirty = false;
                        app.actions.push(Action::ApplyProxy);
                    }
                }
            }
        });
        ui.add_space(10.0);
        if app.settings.proxy_mode.is_manual() {
            if widgets::proxy_manual_form(
                ui,
                &palette,
                app.locale,
                &mut app.settings.proxy_host,
                &mut app.settings.proxy_port,
                &mut app.settings.proxy_username,
                &mut app.settings.proxy_password,
            ) {
                changed = true;
                app.actions.push(Action::ProxyEdited);
                proxy_dirty = true;
            }
            ui.add_space(6.0);
            widgets::proxy_scope_note(ui, &palette, app.locale, app.settings.proxy_mode);
            ui.add_space(10.0);
        }
        if app.settings.proxy_mode.is_manual() {
            ui.horizontal(|ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Apply settings"), true).clicked() {
                    app.actions.push(Action::ApplyProxy);
                    if app.settings.proxy_config().is_ok() {
                        proxy_dirty = false;
                    }
                }
            });
        } else {
            theme::subtle(
                ui,
                &palette,
                &match app.settings.proxy_mode {
                    ProxyMode::Off => gettext(locale, "Not using a proxy."),
                    ProxyMode::System => gettext(locale, "Using the system proxy."),
                    ProxyMode::Http | ProxyMode::Socks => "".into(),
                },
            );
        }
    });
        });
    }

    let skins_folder = app.dirs.skins_dir();
    app.winamp.refresh_choices(&skins_folder);
    let skins = gettext(locale, "Winamp skins");
    let always_on_top = gettext(locale, "Always on top");
    let show_in_taskbar = gettext(locale, "Show Winamp in taskbar");
    let skins_rows = [
        RowText::new(
            gettext(locale, "Mini player"),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "Use classic Winamp .wsz skins. Press Ctrl+M or click the skin logo to return. Drop a skin on either window to add it.",
                ),
                &gettext(
                    locale,
                    "Use classic Winamp .wsz skins. Press Cmd+Shift+M or click the skin logo to return. Drop a skin on either window to add it.",
                ),
            )
            .to_owned(),
        ),
        RowText::new(
            gettext(locale, "Skin"),
            gettext(
                locale,
                // Translators: {folder} is the path of the skins folder.
                "Motion Music's themes come first: Neon Night, Sunset, Ocean, Forest, Mint, Ember, Candy and Mono. Installed skins are in {folder}. Find more at the Winamp Skin Museum.",
            )
            .replace("{folder}", &skins_folder.display().to_string()),
        ),
        RowText::new(
            gettext(locale, "Size"),
            gettext(locale, "Whole-number scaling keeps skin pixels sharp."),
        ),
        RowText::new(
            always_on_top.clone(),
            if app.window_level_supported {
                gettext(locale, "Keep the Winamp window above everything else.")
            } else {
                crate::window::on_top_unavailable(locale)
            },
        ),
        RowText::new(
            gettext(locale, "Show in taskbar"),
            gettext(
                locale,
                "Keep a taskbar button for the mini player. The tray icon stays available when hidden.",
            ),
        )
        .when(app.taskbar_setting_visible()),
        RowText::new(
            gettext(locale, "Installed skins"),
            app.winamp
                .choices
                .iter()
                .map(|choice| choice.name.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        ),
    ];
    if section_matches(&needle, &skins, &skins_rows) {
        any_visible = true;
        section(ui, &palette, &skins, |ui| {
            filtered_row(ui, &palette, &needle, &skins, &skins_rows[0], |ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Switch to it"), true)
                    .clicked()
                {
                    app.actions.push(Action::ToggleWinampWindow);
                }
            });
            filtered_row(ui, &palette, &needle, &skins, &skins_rows[1], |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::Globe),
                        &gettext(locale, "Skin Museum"),
                        false,
                    )
                    .clicked()
                    {
                        app.actions
                            .push(Action::OpenUrl("https://skins.webamp.org/".into()));
                    }
                    if theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::ExternalLink),
                        &open_folder,
                        false,
                    )
                    .clicked()
                    {
                        app.actions.push(Action::OpenSkinsFolder);
                    }
                });
            });
            let choices = app.winamp.choices.clone();
            if skins_rows[1].matches(&needle, &skins) || skins_rows[5].matches(&needle, &skins) {
                // Random comes first; it picks among the others each time
                // the mini player opens.
                const RANDOM: usize = usize::MAX;
                let random = gettext(locale, "Random");
                // The built-in skin, then Motion Music's themes of it, then
                // the installed skins.
                let themes = &crate::skin::themes::THEMES;
                let first_installed = 1 + themes.len();
                let mut options: Vec<(usize, &str)> = vec![(RANDOM, &random), (0, "Motion Music")];
                options.extend(
                    themes
                        .iter()
                        .enumerate()
                        .map(|(index, theme)| (index + 1, theme.name)),
                );
                options.extend(
                    choices
                        .iter()
                        .enumerate()
                        .map(|(index, choice)| (index + first_installed, choice.label())),
                );
                let showing = app.settings.skin.as_deref().map_or(0, |name| {
                    themes
                        .iter()
                        .position(|theme| theme.id == name)
                        .map(|index| index + 1)
                        .or_else(|| {
                            choices
                                .iter()
                                .position(|choice| choice.name == name)
                                .map(|index| index + first_installed)
                        })
                        .unwrap_or(0)
                });
                let current = if app.settings.random_skin {
                    RANDOM
                } else {
                    showing
                };
                if let Some(picked) = widgets::chips(ui, &palette, &options, current)
                    && picked != current
                {
                    if picked == RANDOM {
                        app.actions.push(Action::SetRandomSkin(true));
                    } else {
                        let name = match picked {
                            0 => None,
                            theme if theme < first_installed => {
                                Some(themes[theme - 1].id.to_owned())
                            }
                            installed => Some(choices[installed - first_installed].name.clone()),
                        };
                        app.actions.push(Action::SetSkin(name));
                    }
                }
                if app.settings.random_skin {
                    let label = options
                        .iter()
                        .find(|(value, _)| *value == showing)
                        .map_or("Motion Music", |(_, label)| label);
                    theme::subtle(
                        ui,
                        &palette,
                        &gettext(locale, "Now showing {skin}. Another one is picked each time the mini player opens.")
                            .replace("{skin}", label),
                    );
                }
                ui.add_space(4.0);
            }
            filtered_row(ui, &palette, &needle, &skins, &skins_rows[2], |ui| {
                let scale =
                    crate::winamp::WinampState::scale(&app.settings, ui.ctx().pixels_per_point());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for candidate in 1..=crate::winamp::MAX_SCALE {
                        let label = format!("{candidate}x");
                        if theme::soft_button(ui, &palette, None, &label, candidate == scale)
                            .clicked()
                            && candidate != scale
                        {
                            app.actions.push(Action::SetSkinScale(candidate as u8));
                        }
                    }
                });
            });
            filtered_row(ui, &palette, &needle, &skins, &skins_rows[3], |ui| {
                ui.add_enabled_ui(app.window_level_supported, |ui| {
                    let mut on_top = app.settings.winamp_on_top && app.window_level_supported;
                    if widgets::switch(ui, &palette, &always_on_top, &mut on_top).changed() {
                        app.actions.push(Action::ToggleWinampOnTop);
                    }
                });
            });
            if app.taskbar_setting_visible() {
                filtered_row(ui, &palette, &needle, &skins, &skins_rows[4], |ui| {
                    let mut visible = app.settings.winamp_show_taskbar;
                    let response = widgets::switch(ui, &palette, &show_in_taskbar, &mut visible);
                    if response.changed() {
                        app.actions.push(Action::SetWinampTaskbar(visible));
                    }
                    #[cfg(any(test, feature = "demo"))]
                    if app.demo_windows_controls {
                        let id = egui::Id::new("demo-winamp-taskbar-focus");
                        if !ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false) {
                            response.scroll_to_me(Some(Align::Center));
                            ui.data_mut(|data| data.insert_temp(id, true));
                        }
                    }
                });
            }
        });
    }

    let presets_folder = app.dirs.milkdrop_dir();
    app.winamp
        .presets
        .refresh(&presets_folder, Some(ui.ctx().clone()));
    let count = app.winamp.presets.count();
    let screen_hz = app.settings.milkdrop_screen_hz;
    let milkdrop_window = gettext(locale, "MilkDrop window");
    let folder = presets_folder.display().to_string();
    let milkdrop_rows = [
        RowText::new(
            milkdrop_window.clone(),
            if !crate::milkdrop::AVAILABLE {
                gettext(locale, "MilkDrop is not included in this build. Use the full Motion Music download to open its projectM window.").into_owned()
            } else {
                super::keys::platform_shortcut(
                    &gettext(locale, if cfg!(target_os = "windows") {
                        "A projectM visualiser for local playback and Windows output audio. Open it here, from the top bar, with Ctrl+Shift+K, or from the mini player's V menu. Press ? or F1 for its shortcuts."
                    } else {
                        "A projectM visualiser for local playback. Open it here, from the top bar, with Ctrl+Shift+K, or from the mini player's V menu. Press ? or F1 for its shortcuts."
                    }),
                    &gettext(locale, "A projectM visualiser for local playback. Open it here, from the top bar, with Cmd+Shift+K, or from the mini player's V menu. Press ? or F1 for its shortcuts."),
                ).to_owned()
            },
        ),
        RowText::new(
            gettext(locale, "Presets"),
            match count {
                0 => gettext(
                    locale,
                    // Translators: {folder} is the path of the MilkDrop presets folder.
                    "Built-in Motion Music starter ready. Add .milk files in {folder}. Optional preset packs download when MilkDrop first opens with an empty folder.",
                )
                .replace("{folder}", &folder),
                1 => gettext(
                    locale,
                    // Translators: {folder} is the path of the MilkDrop presets folder.
                    "One preset in {folder}. Add .milk files here. Motion Music downloads presets when MilkDrop first opens with an empty folder.",
                )
                .replace("{folder}", &folder),
                n => ngettext(
                    locale,
                    // Translators: {count} is the number of presets, {folder} the path of the MilkDrop presets folder.
                    "{count} preset in {folder}. Add .milk files here. Motion Music downloads presets when MilkDrop first opens with an empty folder.",
                    "{count} presets in {folder}. Add .milk files here. Motion Music downloads presets when MilkDrop first opens with an empty folder.",
                    u32::try_from(n).unwrap_or(u32::MAX),
                )
                .replace("{count}", &n.to_string())
                .replace("{folder}", &folder),
            },
        ),
        RowText::new(
            gettext(locale, "Time per preset"),
            gettext(
                locale,
                "How long each preset plays before the next fades in.",
            ),
        ),
        RowText::new(
            gettext(locale, "Frame rate"),
            match screen_hz {
                hz if !crate::milkdrop::is_screen_rate(hz) => gettext(
                    locale,
                    "Lower rates use fewer resources. Uncapped draws as fast as possible.",
                ),
                hz => gettext(
                    locale,
                    // Translators: {hz} is the screen's refresh rate in hertz.
                    "Your screen refreshes at {hz} Hz. Higher rates do not add visible frames. Uncapped draws as fast as possible.",
                )
                .replace("{hz}", &hz.to_string())
                .into(),
            },
        ),
        RowText::new(
            gettext(locale, "Resolution"),
            gettext(
                locale,
                "Half and Quarter use fewer resources and scale the image back up.",
            ),
        ),
        RowText::new(
            format!(
                "{} {}",
                // Translators: search keywords for the MilkDrop preset download buttons.
                gettext(locale, "Get presets"),
                open_folder
            ),
            crate::milkdrop::PACKS
                .iter()
                .map(|pack| pack.name)
                .collect::<Vec<_>>()
                .join(" "),
        ),
    ];
    if section_matches(&needle, "MilkDrop", &milkdrop_rows) {
        any_visible = true;
        section(ui, &palette, "MilkDrop", |ui| {
            filtered_row(ui, &palette, &needle, "MilkDrop", &milkdrop_rows[0], |ui| {
                let mut open = app.settings.milkdrop_open;
                ui.add_enabled_ui(crate::milkdrop::AVAILABLE, |ui| {
                    if widgets::switch(ui, &palette, &milkdrop_window, &mut open).changed() {
                        app.actions.push(Action::ToggleWinampMilkdrop);
                    }
                });
            });
            let downloading = app.winamp.presets.downloading();
            filtered_row(
                ui,
                &palette,
                &needle,
                "MilkDrop",
                &milkdrop_rows[1],
                |_ui| {},
            );
            // Three buttons are wider than a row's control slot; they get a
            // line of their own under the words.
            if milkdrop_rows[1].matches(&needle, "MilkDrop")
                || milkdrop_rows[5].matches(&needle, "MilkDrop")
            {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (index, pack) in crate::milkdrop::PACKS.iter().enumerate() {
                        let label = match downloading {
                            Some(name) if name == pack.name => {
                                gettext(locale, "Fetching...").into_owned()
                            }
                            // Translators: {pack} is the name of a MilkDrop preset pack.
                            _ => gettext(locale, "Get {pack}").replace("{pack}", pack.name),
                        };
                        if theme::soft_button(ui, &palette, Some(Icon::Globe), &label, false)
                            .on_hover_text(pack.note)
                            .clicked()
                            && downloading.is_none()
                        {
                            app.actions.push(Action::DownloadMilkdropPack(index));
                        }
                    }
                    if theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::ExternalLink),
                        &open_folder,
                        false,
                    )
                    .clicked()
                    {
                        app.actions.push(Action::OpenMilkdropFolder);
                    }
                });
                ui.add_space(10.0);
            }
            filtered_row(ui, &palette, &needle, "MilkDrop", &milkdrop_rows[2], |ui| {
                let mut seconds = app.settings.milkdrop_seconds.clamp(2, 300);
                let changed = setting_slider(
                    ui,
                    &palette,
                    &mut seconds,
                    2..=300,
                    |slider| slider.logarithmic(true),
                    |value| value.suffix(" s"),
                )
                .changed();
                if changed {
                    app.actions.push(Action::SetMilkdropSeconds(seconds));
                }
            });
            filtered_row(ui, &palette, &needle, "MilkDrop", &milkdrop_rows[3], |ui| {
                if let Some(rate) =
                    frame_rate_dial(ui, &palette, locale, screen_hz, app.settings.milkdrop_fps)
                {
                    app.actions.push(Action::SetMilkdropFps(rate));
                }
            });
            filtered_row(ui, &palette, &needle, "MilkDrop", &milkdrop_rows[4], |ui| {
                let current = app.settings.milkdrop_scale.max(1);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (scale, label) in [
                        (1u32, pgettext(locale, "resolution", "Full")),
                        (2, pgettext(locale, "resolution", "Half")),
                        (4, pgettext(locale, "resolution", "Quarter")),
                    ] {
                        if theme::soft_button(ui, &palette, None, &label, scale == current)
                            .clicked()
                            && scale != current
                        {
                            app.actions.push(Action::SetMilkdropScale(scale));
                        }
                    }
                });
            });
        });
    }

    let equalizer = gettext(locale, "Equalizer");
    let equalizer_rows = [
        RowText::new(
            equalizer.clone(),
            gettext(
                locale,
                "A ten-band equalizer for playback on this computer. It does not affect other devices.",
            ),
        ),
        RowText::new(
            format!(
                "{} {} {} dB",
                gettext(locale, "Presets"),
                // Translators: a search keyword for the equalizer's preamplifier slider.
                gettext(locale, "Preamp"),
                // Translators: a search keyword for the equalizer's frequency band sliders.
                gettext(locale, "Bands"),
            ),
            crate::eq::PRESETS
                .iter()
                .map(|preset| preset.name)
                .chain(
                    app.settings
                        .eq_user_presets
                        .iter()
                        .map(|preset| preset.name.as_str()),
                )
                .chain([
                    // Translators: a search keyword for saving equalizer presets.
                    gettext(locale, "Save preset").as_ref(),
                ])
                .collect::<Vec<_>>()
                .join(" "),
        ),
    ];
    if section_matches(&needle, &equalizer, &equalizer_rows) {
        any_visible = true;
        section(ui, &palette, &equalizer, |ui| {
            filtered_row(
                ui,
                &palette,
                &needle,
                &equalizer,
                &equalizer_rows[0],
                |ui| {
                    let mut on = app.settings.eq_on;
                    if widgets::switch(ui, &palette, &equalizer, &mut on).changed() {
                        app.actions.push(Action::ToggleEq);
                    }
                },
            );
            // The built-in presets, then the ones saved here (#702), which
            // carry their preamp too and are the current one when both match.
            let built_in = crate::eq::PRESETS.len();
            let user_presets = app.settings.eq_user_presets.clone();
            let names: Vec<(usize, &str)> = crate::eq::PRESETS
                .iter()
                .map(|preset| preset.name)
                .chain(user_presets.iter().map(|preset| preset.name.as_str()))
                .enumerate()
                .collect();
            let current_user = user_presets.iter().position(|preset| {
                preset.bands_db == app.settings.eq_bands_db
                    && preset.preamp_db == app.settings.eq_preamp_db
            });
            let current = current_user
                .map(|index| built_in + index)
                .or_else(|| {
                    crate::eq::PRESETS
                        .iter()
                        .position(|preset| preset.bands_db == app.settings.eq_bands_db)
                })
                .unwrap_or(usize::MAX);
            let eq_extra_visible = equalizer_rows[1].matches(&needle, &equalizer);
            if eq_extra_visible {
                if let Some(picked) = widgets::chips(ui, &palette, &names, current) {
                    app.actions.push(match picked.checked_sub(built_in) {
                        Some(user) => Action::ApplyUserEqPreset(user_presets[user].name.clone()),
                        None => Action::ApplyEqPreset(picked),
                    });
                }
                ui.add_space(8.0);
                eq_preset_controls(
                    app,
                    ui,
                    current_user.map(|index| user_presets[index].name.as_str()),
                );
                ui.add_space(10.0);
                eq_curve(ui, &palette, &crate::app::eq_settings(&app.settings));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let on = app.settings.eq_on;
                    let mut preamp = app.settings.eq_preamp_db;
                    if eq_slider(
                        ui,
                        &palette,
                        // Translators: short label under the equalizer's preamplifier slider.
                        &pgettext(locale, "equalizer", "Pre"),
                        &mut preamp,
                        on,
                    ) {
                        app.actions.push(Action::SetEqPreamp(preamp));
                    }
                    for (band, hz) in crate::eq::BANDS.iter().enumerate() {
                        let mut gain = app.settings.eq_bands_db[band];
                        if eq_slider(ui, &palette, &hertz(*hz), &mut gain, on) {
                            app.actions.push(Action::SetEqBand(band, gain));
                        }
                    }
                });
            }
        });
    }

    let discord_title = gettext(locale, "Discord");
    let discord_presence = gettext(locale, "Show listening activity");
    let discord_rows = [
        RowText::new(
            discord_presence.clone(),
            gettext(
                locale,
                "Share the current song, artist, artwork and progress as Listening to Motion Music in Discord. Requires the Discord desktop app. Paused, private and local-file playback is not shared.",
            ),
        ),
        RowText::new(
            gettext(locale, "Application ID"),
            gettext(
                locale,
                "Motion Music is ready to use. Only change this public ID if you use your own Discord application. No bot token or client secret is needed.",
            ),
        ),
        RowText::new(
            gettext(locale, "Connection status"),
            app.discord_status_text(),
        ),
    ];
    if section_matches(&needle, &discord_title, &discord_rows) {
        any_visible = true;
        section(ui, &palette, &discord_title, |ui| {
            filtered_row(
                ui,
                &palette,
                &needle,
                &discord_title,
                &discord_rows[0],
                |ui| {
                    let mut enabled = app.settings.discord_presence;
                    if widgets::switch(ui, &palette, &discord_presence, &mut enabled).changed() {
                        app.actions.push(Action::SetDiscordPresence(enabled));
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &discord_title,
                &discord_rows[2],
                |_| {},
            );
            if discord_rows[1].matches(&needle, &discord_title) {
                let draft_id = ui.make_persistent_id("discord-application-id-draft");
                let mut draft = ui
                    .data(|data| data.get_temp::<String>(draft_id))
                    .unwrap_or_else(|| app.settings.discord_application_id.clone());
                theme::text(
                    ui,
                    discord_rows[1].title.as_ref(),
                    theme::semibold(13.0),
                    palette.text,
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(discord_rows[1].description.as_ref())
                            .font(theme::regular(12.0))
                            .color(palette.secondary),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                let field = widgets::text_edit(
                    ui,
                    locale,
                    egui::TextEdit::singleline(&mut draft)
                        .id(draft_id)
                        .hint_text(gettext(locale, "Discord Application ID"))
                        .desired_width(ui.available_width())
                        .char_limit(32),
                );
                field.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::TextEdit,
                        ui.is_enabled(),
                        "Discord Application ID",
                    )
                });
                let valid =
                    draft.trim().is_empty() || crate::discord::valid_application_id(draft.trim());
                let different = draft.trim() != app.settings.discord_application_id;
                let enter =
                    field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                let save = ui
                    .add_enabled_ui(valid && different, |ui| {
                        theme::soft_button(
                            ui,
                            &palette,
                            Some(Icon::Check),
                            &gettext(locale, "Save Application ID"),
                            false,
                        )
                    })
                    .inner
                    .clicked();
                if valid && different && (save || enter) {
                    draft = draft.trim().to_owned();
                    app.actions
                        .push(Action::SetDiscordApplicationId(draft.clone()));
                }
                if !valid {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(gettext(
                                locale,
                                "Use the numeric Application ID, not a token or secret.",
                            ))
                            .font(theme::regular(12.0))
                            .color(palette.danger),
                        )
                        .wrap(),
                    );
                }
                ui.data_mut(|data| data.insert_temp(draft_id, draft));
                ui.add_space(6.0);
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::ExternalLink),
                    &gettext(locale, "Discord Developer Portal"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::OpenUrl(
                        "https://discord.com/developers/applications".to_owned(),
                    ));
                }
                ui.add_space(6.0);
            }
        });
    }

    let storage = gettext(locale, "Storage");
    let storage_rows = [
        RowText::new(
            gettext(locale, "Artwork cache"),
            // Translators: {folder} is the path of a cache folder.
            gettext(locale, "Stored in {folder}")
                .replace("{folder}", &app.dirs.art_cache_dir().display().to_string()),
        ),
        RowText::new(
            audio_cache.clone(),
            // Translators: {folder} is the path of a cache folder.
            gettext(locale, "Stored in {folder}").replace(
                "{folder}",
                &app.dirs.audio_cache_dir().display().to_string(),
            ),
        ),
        RowText::new(
            gettext(locale, "Play history"),
            gettext(
                locale,
                // Translators: {file} is the path of the play history file.
                "Tracks played here are stored in {file}. This file is never uploaded.",
            )
            .replace("{file}", &app.dirs.history_file().display().to_string()),
        ),
        RowText::new(
            gettext(locale, "Sign-in"),
            gettext(
                locale,
                "Sign-ins are saved in the system credential store when available.",
            ),
        ),
    ];
    if section_matches(&needle, &storage, &storage_rows) {
        any_visible = true;
        section(ui, &palette, &storage, |ui| {
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[0], |ui| {
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    &gettext(locale, "Clear artwork"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ClearArtCache);
                }
            });
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[1], |_| {});
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[2], |ui| {
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    &gettext(locale, "Clear history"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ClearPlayHistory);
                }
            });
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[3], |_| {});
        });
    }

    let about = gettext(locale, "About");
    let built_with = gettext(
        locale,
        "Built with Rust, egui, and librespot. Not affiliated with Spotify.",
    );
    let check_for_updates = gettext(locale, "Check for updates");
    let checking = gettext(locale, "Checking…");
    let keyboard_shortcuts = gettext(locale, "Keyboard shortcuts");
    let release_notes = std::borrow::Cow::Borrowed("Upstream release notes");
    let source_code = std::borrow::Cow::Borrowed("Spotifast upstream source");
    let about_rows = [
        RowText::new(
            format!("Motion Music {}", env!("CARGO_PKG_VERSION")),
            built_with.clone(),
        ),
        RowText::new(
            format!("{check_for_updates} {checking} {release_notes}"),
            format!("{keyboard_shortcuts} {source_code}"),
        ),
    ];
    if section_matches(&needle, &about, &about_rows) {
        any_visible = true;
        section(ui, &palette, &about, |ui| {
            ui.horizontal(|ui| {
                let (logo, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                theme::logo(ui, logo.center(), 40.0);
                ui.vertical(|ui| {
                    theme::text(
                        ui,
                        format!("Motion Music {}", env!("CARGO_PKG_VERSION")),
                        theme::semibold(15.0),
                        palette.text,
                    );
                    theme::text(
                        ui,
                        built_with.as_ref(),
                        theme::regular(13.0),
                        palette.secondary,
                    );
                });
            });
            ui.add_space(8.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(crate::updates::DISABLED_REASON)
                        .font(theme::regular(12.0))
                        .color(palette.secondary),
                )
                .wrap(),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                let check_label = if app.update_checking {
                    &checking
                } else {
                    &check_for_updates
                };
                if ui
                    .add_enabled_ui(crate::updates::ENABLED, |ui| {
                        theme::soft_button(ui, &palette, Some(Icon::Refresh), check_label, false)
                    })
                    .inner
                    .clicked()
                    && !app.update_checking
                {
                    app.actions.push(Action::CheckForUpdates);
                }
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::ExternalLink),
                    &release_notes,
                    false,
                )
                .clicked()
                {
                    app.actions
                        .push(Action::OpenUrl(RELEASE_NOTES_URL.to_owned()));
                }
                if theme::soft_button(ui, &palette, Some(Icon::Info), &keyboard_shortcuts, false)
                    .clicked()
                {
                    app.actions.push(Action::ShowDialog(Dialog::Shortcuts));
                }
                if theme::soft_button(ui, &palette, Some(Icon::ExternalLink), &source_code, false)
                    .clicked()
                {
                    ui.ctx()
                        .open_url(egui::OpenUrl::new_tab(env!("CARGO_PKG_REPOSITORY")));
                }
            });
            if crate::milkdrop::AVAILABLE {
                ui.add_space(8.0);
                ui.add(egui::Label::new(
                    egui::RichText::new("Includes projectM and projectm-sys under LGPL. See Third-party licences and source for LGPL/GPL texts and rebuild material.")
                        .font(theme::regular(12.0)).color(palette.secondary),
                ).wrap());
                ui.hyperlink_to(
                    "Third-party licences and source",
                    "https://github.com/MaybeMotion/Motion-Music/blob/main/THIRD-PARTY-NOTICES.md",
                );
            }
            ui.add_space(14.0);
            if widgets::credit(ui, &palette, locale) {
                app.actions
                    .push(Action::OpenUrl(widgets::AUTHOR_URL.to_owned()));
            }
        });
    }

    if !needle.is_empty() && !any_visible {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            // Translators: {query} is the text typed into the settings search field.
            &gettext(locale, "No settings for “{query}”").replace("{query}", &needle),
            &gettext(locale, "Try fewer words, or check the spelling."),
        );
    }

    ui.data_mut(|data| data.insert_temp(dirty_id, playback_dirty));
    ui.data_mut(|data| data.insert_temp(proxy_dirty_id, proxy_dirty));
    if changed {
        app.actions.push(Action::SettingsChanged);
    }
}

/// The choices for starting with the computer, left to right when side by
/// side and top to bottom in a column.
fn start_with_computer_choices(
    locale: crate::i18n::Locale,
) -> [(
    Option<fastframe_autostart::Start>,
    std::borrow::Cow<'static, str>,
); 3] {
    use fastframe_autostart::Start;
    [
        (None, pgettext(locale, "start with your computer", "Off")),
        (Some(Start::Window), gettext(locale, "With the window")),
        (Some(Start::Hidden), gettext(locale, "In the tray")),
    ]
}

/// What the row says under its title: how to finish a registration the
/// system holds for approval, why a start in the tray opens the window
/// while nothing keeps Motion Music there, or what the choices do.
fn start_with_computer_detail(
    locale: crate::i18n::Locale,
    state: Option<fastframe_autostart::State>,
    choice: Option<fastframe_autostart::Start>,
    keeps_running: bool,
) -> std::borrow::Cow<'static, str> {
    use fastframe_autostart::{Start, State};
    if matches!(state, Some(State::NeedsApproval(_))) && choice.is_some() {
        gettext(
            locale,
            "Allow Motion Music in System Settings, General, Login Items.",
        )
    } else if choice == Some(Start::Hidden) && !keeps_running {
        gettext(
            locale,
            "Starting in the tray needs Keep music playing when the window closes. Until then, the window opens.",
        )
    } else {
        gettext(
            locale,
            "Open Motion Music when you log in, with its window or in the tray.",
        )
    }
}

fn start_with_computer_row(
    app: &mut App,
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    current: Option<fastframe_autostart::Start>,
) {
    let choices = start_with_computer_choices(app.locale);
    let gap = 6.0;
    let width = choices
        .iter()
        .map(|(_, label)| theme::soft_button_width(ui, label))
        .sum::<f32>()
        + gap * (choices.len() - 1) as f32;
    filtered_row_sized(ui, palette, needle, section, row, width, |ui| {
        let mut choose =
            |ui: &mut egui::Ui, start: Option<fastframe_autostart::Start>, label: &str| {
                if theme::soft_button(ui, palette, None, label, current == start).clicked()
                    && current != start
                {
                    app.actions.push(Action::SetStartWithComputer(start));
                }
            };
        if ui.available_width() >= width {
            // Laid right to left, so the last choice goes first.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (start, label) in choices.iter().rev() {
                    choose(ui, *start, label);
                }
            });
        } else {
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                ui.spacing_mut().item_spacing.y = gap;
                for (start, label) in &choices {
                    choose(ui, *start, label);
                }
            });
        }
    });
}

/// A band's frequency the short way: 60, 170, 1K, 16K.
/// The interface language: System first, then each language by its own name,
/// so a reader can find theirs whatever language the app is showing.
// The first twelve indices retain their existing in-context identities.
// The two quick collections overlap them and do not add saved settings.
const MAIN_COLOURS_COLLECTION: usize = theme::MotionTheme::FAMILIES.len();
const MAIN_GRADIENTS_COLLECTION: usize = MAIN_COLOURS_COLLECTION + 1;
const MOTION_COLLECTION_COUNT: usize = MAIN_GRADIENTS_COLLECTION + 1;
// The reader's own collections follow the built-in ones.
const FAVOURITES_COLLECTION: usize = MOTION_COLLECTION_COUNT;
const RECENT_COLLECTION: usize = MOTION_COLLECTION_COUNT + 1;

fn collection_contains(index: usize, preset: theme::MotionTheme) -> bool {
    match index {
        MAIN_COLOURS_COLLECTION => theme::MotionTheme::MAIN_COLOURS.contains(&preset),
        MAIN_GRADIENTS_COLLECTION => theme::MotionTheme::MAIN_GRADIENTS.contains(&preset),
        _ => theme::MotionTheme::FAMILIES
            .get(index)
            .is_some_and(|family| *family == preset.family()),
    }
}

/// An explicit quick-collection query can also carry a hue or brightness.
fn main_collection_query(needle: &str) -> Option<usize> {
    let has_word = |choices: &[&str]| {
        needle.split_whitespace().any(|word| {
            choices
                .iter()
                .any(|choice| word.eq_ignore_ascii_case(choice))
        })
    };
    if !has_word(&["main"]) {
        return None;
    }
    if has_word(&["gradient", "gradients"]) {
        Some(MAIN_GRADIENTS_COLLECTION)
    } else if has_word(&["colour", "colours", "color", "colors"]) {
        Some(MAIN_COLOURS_COLLECTION)
    } else {
        None
    }
}

fn collection_matches(index: usize, needle: &str) -> bool {
    theme::MotionTheme::ALL
        .into_iter()
        .any(|preset| collection_contains(index, preset) && motion_theme_matches(needle, preset))
}

fn active_motion_collection(
    stored: Option<usize>,
    selected: Option<theme::MotionTheme>,
    needle: &str,
) -> usize {
    use theme::MotionTheme;
    if let Some(quick) = main_collection_query(needle)
        && collection_matches(quick, needle)
    {
        return quick;
    }
    let unfiltered =
        needle.trim().is_empty() || needle.trim().eq_ignore_ascii_case("Motion themes");
    let default = if unfiltered {
        if selected.is_some_and(|preset| MotionTheme::MAIN_GRADIENTS.contains(&preset)) {
            MAIN_GRADIENTS_COLLECTION
        } else {
            MAIN_COLOURS_COLLECTION
        }
    } else {
        selected
            .and_then(|preset| {
                MotionTheme::FAMILIES
                    .iter()
                    .position(|family| *family == preset.family())
            })
            .unwrap_or(0)
    };
    let active = stored
        .filter(|&index| index < MOTION_COLLECTION_COUNT)
        .unwrap_or(default);
    // Generic searches use a full colour family rather than accidentally
    // narrowing a colour to just its one new main-palette representative.
    if active < MOTION_COLLECTION_COUNT
        && (unfiltered || active < MotionTheme::FAMILIES.len())
        && collection_matches(active, needle)
    {
        active
    } else {
        (0..MOTION_COLLECTION_COUNT)
            .find(|&index| collection_matches(index, needle))
            .unwrap_or(MAIN_COLOURS_COLLECTION)
    }
}

/// Search the bundled palettes as well as settings labels, so a colour or
/// preset name always leads to an immediately usable choice.
fn motion_theme_matches(needle: &str, preset: theme::MotionTheme) -> bool {
    let query = needle.trim();
    if query.is_empty() {
        return true;
    }
    // Exact palette names take priority over colour aliases in other
    // collections (for example Plum Velvet versus Velvet Violet).
    if let Some(exact) = theme::MotionTheme::ALL
        .into_iter()
        .find(|choice| choice.name().eq_ignore_ascii_case(query))
    {
        return exact == preset;
    }
    if let Some(quick) = main_collection_query(query)
        && !collection_contains(quick, preset)
    {
        return false;
    }
    let metadata = format!(
        "Motion themes Appearance colour colours color colors {} {} {} {}",
        preset.name(),
        preset.family(),
        preset.colour_keywords(),
        if preset.gradient().is_some() {
            "Gradient Gradients"
        } else {
            ""
        },
    )
    .to_lowercase();
    // A query such as "light blue" or "blue gradient" may span the name,
    // colour aliases and material. Every word must describe the same theme.
    needle
        .split_whitespace()
        .all(|word| metadata.contains(&word.to_lowercase()))
}

/// Small colour cues make the spectrum visible before opening a collection.
fn motion_family_colour(family: &str) -> egui::Color32 {
    let rgb = match family {
        "Red" => [238, 90, 111],
        "Orange" => [239, 150, 76],
        "Yellow" => [224, 194, 57],
        "Green" => [101, 195, 99],
        "Teal" => [62, 174, 148],
        "Cyan" => [70, 188, 215],
        "Blue" => [104, 151, 239],
        "Purple" => [174, 132, 237],
        "Pink" => [235, 135, 192],
        "Brown" => [172, 128, 93],
        "Monochrome" => [154, 162, 173],
        _ => [210, 117, 228],
    };
    egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Bundled colours stay visible outside the long dropdown and do not depend
/// on a successful directory scan or a palette file being installed.
fn motion_theme_gallery(app: &mut App, ui: &mut egui::Ui, needle: &str) {
    use theme::MotionTheme;

    if !MotionTheme::ALL
        .into_iter()
        .any(|preset| motion_theme_matches(needle, preset))
    {
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(10.0);
    theme::text(
        ui,
        gettext(locale, "Motion themes").as_ref(),
        theme::semibold(16.0),
        palette.text,
    );
    theme::subtle(
        ui,
        &palette,
        &gettext(
            locale,
            "{count} included. Click a preview to apply it immediately, or its heart to keep it in Favourites.",
        )
        .replace("{count}", &MotionTheme::ALL.len().to_string()),
    );
    ui.add_space(8.0);

    let selected = match (app.settings.custom_theme.as_deref(), app.settings.theme) {
        (None, ThemeChoice::Motion(preset)) => Some(preset),
        _ => None,
    };
    let family_id = ui.make_persistent_id("motion-theme-family");
    let stored = ui.data(|data| data.get_temp::<usize>(family_id));
    // The reader's own two collections come from their settings, so they
    // sit beside the built-in ones rather than among them.
    let personal = |index: usize| -> Vec<MotionTheme> {
        match index {
            FAVOURITES_COLLECTION => app.settings.favourite_theme_list(),
            RECENT_COLLECTION => app.settings.recent_theme_list(),
            _ => Vec::new(),
        }
    };
    let personal_matches = |index: usize| {
        personal(index)
            .into_iter()
            .any(|preset| motion_theme_matches(needle, preset))
    };
    let unfiltered =
        needle.trim().is_empty() || needle.trim().eq_ignore_ascii_case("Motion themes");
    let mut active = match stored {
        Some(index @ (FAVOURITES_COLLECTION | RECENT_COLLECTION)) if personal_matches(index) => {
            index
        }
        // Favourites open first once there are some.
        None if unfiltered && personal_matches(FAVOURITES_COLLECTION) => FAVOURITES_COLLECTION,
        _ => active_motion_collection(
            stored.filter(|&index| index < MOTION_COLLECTION_COUNT),
            selected,
            needle,
        ),
    };
    ui.horizontal_wrapped(|ui| {
        for (index, name, icon) in [
            (FAVOURITES_COLLECTION, "Favourites", Icon::HeartFilled),
            (RECENT_COLLECTION, "Recent", Icon::Clock),
        ] {
            let count = personal(index).len();
            if count == 0 {
                continue;
            }
            let label = gettext(locale, name);
            let response = ui.add_enabled(
                personal_matches(index),
                egui::Button::selectable(active == index, format!("{label} ({count})"))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
            if ui.is_rect_visible(response.rect) {
                icon.image(palette.accent, 7.0).paint_at(
                    ui,
                    egui::Rect::from_center_size(
                        egui::pos2(response.rect.left() + 6.0, response.rect.center().y),
                        Vec2::splat(7.0),
                    ),
                );
            }
            if response.clicked() {
                active = index;
            }
        }
        let collections = [
            (MAIN_COLOURS_COLLECTION, "Main colours"),
            (MAIN_GRADIENTS_COLLECTION, "Main gradients"),
        ]
        .into_iter()
        .chain(MotionTheme::FAMILIES.iter().copied().enumerate());
        for (index, family) in collections {
            let label = gettext(locale, family);
            let count = MotionTheme::ALL
                .iter()
                .filter(|&&preset| collection_contains(index, preset))
                .count();
            let response = ui.add_enabled(
                collection_matches(index, needle),
                egui::Button::selectable(active == index, format!("{label} ({count})"))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
            if ui.is_rect_visible(response.rect) {
                // Use the button's existing padding; colour cues never move
                // the caption or its keyboard/click target.
                let centre = egui::pos2(response.rect.left() + 6.0, response.rect.center().y);
                if index >= MAIN_COLOURS_COLLECTION {
                    let colours = if index == MAIN_COLOURS_COLLECTION {
                        [motion_family_colour("Red"), motion_family_colour("Blue")]
                    } else {
                        [motion_family_colour("Purple"), motion_family_colour("Cyan")]
                    };
                    ui.painter()
                        .circle_filled(centre - egui::vec2(2.0, 0.0), 2.0, colours[0]);
                    ui.painter()
                        .circle_filled(centre + egui::vec2(2.0, 0.0), 2.0, colours[1]);
                } else {
                    ui.painter()
                        .circle_filled(centre, 3.0, motion_family_colour(family));
                    if family == "Gradients" {
                        ui.painter().circle_filled(
                            centre + egui::vec2(1.0, 0.8),
                            1.7,
                            egui::Color32::from_rgb(89, 208, 223),
                        );
                    }
                }
            }
            if response.clicked() {
                active = index;
            }
        }
    });
    ui.data_mut(|data| data.insert_temp(family_id, active));
    ui.add_space(8.0);

    let available = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let columns = ((available + gap) / (150.0 + gap)).floor().clamp(1.0, 4.0) as usize;
    let width = (available - gap * (columns - 1) as f32) / columns as f32;
    let presets: Vec<_> = if active >= MOTION_COLLECTION_COUNT {
        personal(active)
            .into_iter()
            .filter(|preset| motion_theme_matches(needle, *preset))
            .collect()
    } else {
        MotionTheme::ALL
            .into_iter()
            .filter(|preset| {
                collection_contains(active, *preset) && motion_theme_matches(needle, *preset)
            })
            .collect()
    };
    let favourites = app.settings.favourite_theme_list();
    // Explicit rows keep the computed number of columns. A wrapping layout
    // can reserve extra width for the row and wrap every other card.
    ui.scope(|ui| {
        let opacity = super::motion::arrival(ui, family_id.with("arrival"), egui::Id::new(active));
        ui.multiply_opacity(opacity);
        ui.spacing_mut().item_spacing.y = 8.0;
        for row in presets.chunks(columns) {
            ui.horizontal(|ui| {
                for &preset in row {
                    let card = motion_theme_card(ui, preset, selected == Some(preset), width);
                    // Drawn after the card, so the heart takes its own clicks.
                    let starred = favourites.contains(&preset);
                    if favourite_heart(ui, locale, &card, preset, starred) {
                        app.actions.push(Action::ToggleFavouriteTheme(preset));
                    } else if card.clicked() {
                        app.actions
                            .push(Action::SetTheme(ThemeChoice::Motion(preset)));
                    }
                }
            });
        }
    });
    ui.add_space(10.0);
}

/// The heart at the end of a theme card's name: filled once starred, an
/// outline while the card is pointed at. Answers whether it was clicked.
/// It pops as it changes, and stays reachable from the keyboard.
fn favourite_heart(
    ui: &mut egui::Ui,
    locale: crate::i18n::Locale,
    card: &egui::Response,
    preset: theme::MotionTheme,
    starred: bool,
) -> bool {
    let centre = card.rect.right_bottom() + Vec2::new(-15.0, -15.0);
    let target = egui::Rect::from_center_size(centre, Vec2::splat(22.0));
    let response = ui.interact(target, card.id.with("favourite"), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            ui.is_enabled(),
            starred,
            gettext(locale, "Favourite {name}").replace("{name}", preset.name()),
        )
    });
    let pointed = card.hovered() || response.hovered() || response.has_focus();
    if ui.is_rect_visible(target) && (starred || pointed) {
        let colours = preset.palette();
        // Half-way through its change the heart is at its largest.
        let change = crate::motion::animate_bool_with_time(
            ui.ctx(),
            response.id.with("favourite-pop"),
            starred,
            0.22,
        );
        let pop = (change * std::f32::consts::PI).sin();
        let lit = theme::motion::hover(ui, response.id.with("favourite-hover"), response.hovered());
        let size = 12.0 + 4.0 * pop + lit;
        let colour = if starred {
            colours.accent
        } else {
            theme::motion::blend(colours.secondary, colours.text, lit)
        };
        let icon = if starred {
            Icon::HeartFilled
        } else {
            Icon::Heart
        };
        icon.image(colour, size)
            .paint_at(ui, egui::Rect::from_center_size(centre, Vec2::splat(size)));
    }
    theme::focus_ring(ui, &response);
    response
        .on_hover_text(if starred {
            gettext(locale, "Remove from Favourites")
        } else {
            gettext(locale, "Add to Favourites")
        })
        .clicked()
}

/// A real palette preview: the canvas, navigation, cover, text and accent.
/// Each whole card is one keyboard-focusable, named selection target.
fn motion_theme_card(
    ui: &mut egui::Ui,
    preset: theme::MotionTheme,
    selected: bool,
    width: f32,
) -> egui::Response {
    let colours = preset.palette();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 78.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            ui.is_enabled(),
            selected,
            preset.name(),
        )
    });
    if ui.is_rect_visible(rect) {
        let paint = ui.painter();
        paint.rect_filled(rect, 7, colours.window);
        if let Some(stops) = preset.gradient() {
            theme::paint_gradient(ui, rect, stops, 7);
        }
        let sidebar = egui::Rect::from_min_size(rect.min, Vec2::new(24.0, rect.height()));
        paint.rect_filled(sidebar, 7, colours.panel);
        for y in [11.0, 19.0, 27.0, 35.0] {
            paint.line_segment(
                [rect.min + Vec2::new(8.0, y), rect.min + Vec2::new(17.0, y)],
                Stroke::new(
                    2.0,
                    if y == 11.0 {
                        colours.accent
                    } else {
                        colours.dim
                    },
                ),
            );
        }
        let cover = egui::Rect::from_min_size(rect.min + Vec2::new(34.0, 10.0), Vec2::splat(29.0));
        paint.rect_filled(cover, 5, colours.accent);
        paint.circle_filled(cover.center(), 7.0, colours.on_accent.gamma_multiply(0.4));
        let right = rect.right() - 12.0;
        for (y, end, color) in [
            (15.0, right, colours.text),
            (23.0, right - 13.0, colours.secondary),
            (33.0, right - 22.0, colours.accent),
        ] {
            paint.line_segment(
                [
                    rect.min + Vec2::new(73.0, y),
                    egui::pos2(end.max(rect.left() + 74.0), rect.top() + y),
                ],
                Stroke::new(2.5, color),
            );
        }
        let bottom = egui::Rect::from_min_max(rect.min + Vec2::new(0.0, 48.0), rect.max);
        paint.rect_filled(bottom, 7, colours.surface);
        paint.text(
            bottom.left_center() + Vec2::new(10.0, 0.0),
            egui::Align2::LEFT_CENTER,
            preset.name(),
            theme::semibold(12.0),
            colours.text,
        );
        if selected {
            paint.circle_filled(rect.right_top() + Vec2::new(-9.0, 9.0), 4.0, colours.accent);
        }
        let highlight = theme::motion::hover(
            ui,
            response.id.with("theme-hover"),
            response.hovered() || response.has_focus(),
        );
        let emphasis = if selected { 1.0 } else { highlight };
        paint.rect_stroke(
            rect,
            7,
            Stroke::new(
                1.0 + emphasis,
                theme::motion::blend(colours.outline, colours.accent, emphasis),
            ),
            egui::StrokeKind::Inside,
        );
    }
    theme::focus_ring(ui, &response);
    response
}

/// Follow system's palette for light or dark mode: Motion Music's own, or a
/// palette file of that base.
fn pair_picker(app: &mut App, ui: &mut egui::Ui, base: fastframe_theme::Base, name: &str) {
    let locale = app.locale;
    let own = match base {
        fastframe_theme::Base::Light => ThemeChoice::Light,
        fastframe_theme::Base::Dark => ThemeChoice::Dark,
    }
    .label(locale);
    let current = app.settings.theme_pair.filename(base).map(str::to_owned);
    let selected = current.as_deref().map_or_else(
        || own.clone(),
        |filename| {
            theme::MotionTheme::from_filename(filename).map_or_else(
                || fastframe_theme::display_name(filename).to_owned().into(),
                |preset| preset.name().into(),
            )
        },
    );
    let salt = match base {
        fastframe_theme::Base::Light => "appearance_light_theme",
        fastframe_theme::Base::Dark => "appearance_dark_theme",
    };
    let response = egui::ComboBox::from_id_salt(salt)
        .selected_text(selected.as_ref())
        .height(400.0)
        .width(220.0_f32.min(ui.available_width()))
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.is_none(), own.as_ref())
                .clicked()
                && current.is_some()
            {
                app.actions.push(Action::SetPairTheme(base, None));
            }
            for family in theme::MotionTheme::FAMILIES {
                let choices = theme::MotionTheme::ALL.into_iter().filter(|preset| {
                    preset.family() == family
                        && fastframe_theme::Base::from_dark(preset.palette().dark) == base
                });
                if choices.clone().next().is_none() {
                    continue;
                }
                ui.separator();
                ui.label(egui::RichText::new(family).strong());
                for preset in choices {
                    let filename = preset.filename();
                    let chosen = current.as_deref() == Some(filename);
                    if ui.selectable_label(chosen, preset.name()).clicked() && !chosen {
                        app.actions
                            .push(Action::SetPairTheme(base, Some(filename.to_owned())));
                    }
                }
            }
            let mut themes = app.custom_themes.pair_themes(base).peekable();
            if themes.peek().is_some() {
                ui.separator();
            }
            for theme in themes {
                let chosen = current.as_deref() == Some(theme.filename.as_str());
                if ui
                    .selectable_label(chosen, fastframe_theme::display_name(&theme.filename))
                    .clicked()
                    && !chosen
                {
                    app.actions
                        .push(Action::SetPairTheme(base, Some(theme.filename.clone())));
                }
            }
        });
    response.response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), name);
        info.current_text_value = Some(selected.to_string());
        info
    });
}

/// This computer, or a Spotify Connect speaker by name: the ones Spotify lists
/// now, and the saved one even while it is off.
fn default_speaker_picker(app: &mut App, ui: &mut egui::Ui) -> bool {
    let locale = app.locale;
    let this_computer = gettext(locale, "This computer");
    let current = app.settings.default_speaker().map(str::to_owned);
    let mut names: Vec<String> = app
        .devices
        .iter()
        .filter(|device| device.id.is_none() || device.id != app.local_device_id)
        .map(|device| device.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    if let Some(saved) = &current
        && !names.iter().any(|name| name.eq_ignore_ascii_case(saved))
    {
        names.insert(0, saved.clone());
    }
    names.dedup();
    let selected = current.clone().unwrap_or_else(|| this_computer.to_string());
    let mut choice = None;
    let response = egui::ComboBox::from_id_salt("default_speaker")
        .selected_text(&selected)
        .width(220.0_f32.min(ui.available_width()))
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.is_none(), this_computer.as_ref())
                .clicked()
            {
                choice = Some(None);
            }
            for name in &names {
                let on = current
                    .as_deref()
                    .is_some_and(|saved| saved.eq_ignore_ascii_case(name));
                if ui.selectable_label(on, name).clicked() {
                    choice = Some(Some(name.clone()));
                }
            }
        });
    response.response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(
            egui::WidgetType::ComboBox,
            ui.is_enabled(),
            gettext(locale, "Default speaker"),
        );
        info.current_text_value = Some(selected.clone());
        info
    });
    match choice {
        Some(choice) if choice != current => {
            app.settings.default_speaker = choice;
            true
        }
        _ => false,
    }
}

fn language_picker(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    let system = pgettext(locale, "language", "System");
    let current = app.settings.language;
    let selected = match current {
        LanguageChoice::System => system.clone(),
        LanguageChoice::Locale(chosen) => chosen.native_name().into(),
    };
    let response = egui::ComboBox::from_id_salt("interface_language")
        .selected_text(selected.as_ref())
        .width(200.0_f32.min(ui.available_width()))
        // As many languages as a menu holds before it scrolls, not five.
        .height(1000.0)
        .show_ui(ui, |ui| {
            let choices = std::iter::once((LanguageChoice::System, system.clone())).chain(
                crate::i18n::LOCALES
                    .iter()
                    .map(|&each| (LanguageChoice::Locale(each), each.native_name().into())),
            );
            for (choice, label) in choices {
                if ui
                    .selectable_label(current == choice, label.as_ref())
                    .clicked()
                    && current != choice
                {
                    app.actions.push(Action::SetLanguage(choice));
                }
            }
        });
    let name = gettext(locale, "Language");
    response.response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), name.as_ref());
        info.current_text_value = Some(selected.to_string());
        info
    });
}

fn hertz(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{}K", (hz / 1000.0).round() as u32)
    } else {
        format!("{}", hz.round() as u32)
    }
}

/// One vertical slider in the app's own style: the track filled from
/// 0 dB, the handle in the middle when flat, a double-click to put it
/// back there. Returns whether it moved.
fn eq_slider(ui: &mut egui::Ui, palette: &Palette, label: &str, value: &mut f32, on: bool) -> bool {
    use egui::{Rect, Stroke, pos2, vec2};
    let range = crate::eq::RANGE_DB;
    ui.vertical(|ui| {
        let (rect, response) =
            ui.allocate_exact_size(vec2(30.0, 118.0), egui::Sense::click_and_drag());
        let track = Rect::from_center_size(rect.center(), vec2(4.0, rect.height() - 20.0));
        let y_of = |db: f32| track.bottom() - (db + range) / (2.0 * range) * track.height();
        let mut changed = false;
        if response.double_clicked() {
            *value = 0.0;
            changed = true;
        } else if (response.dragged() || response.clicked())
            && let Some(pos) = response.interact_pointer_pos()
        {
            let db = (track.bottom() - pos.y) / track.height() * 2.0 * range - range;
            let db = (db.clamp(-range, range) * 10.0).round() / 10.0;
            if db != *value {
                *value = db;
                changed = true;
            }
        }
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect_filled(track, 2.0, palette.surface_active);
            let fill = if on { palette.accent } else { palette.dim };
            let (top, bottom) = (y_of(value.max(0.0)), y_of(value.min(0.0)));
            painter.rect_filled(
                Rect::from_min_max(pos2(track.left(), top), pos2(track.right(), bottom)),
                2.0,
                fill,
            );
            painter.hline(
                (track.left() - 3.0)..=(track.right() + 3.0),
                y_of(0.0),
                Stroke::new(1.0, palette.dim),
            );
            let handle = pos2(track.center().x, y_of(*value));
            painter.circle_filled(handle, 7.0, palette.text);
            if response.hovered() || response.dragged() {
                painter.text(
                    pos2(track.center().x, rect.top() + 2.0),
                    egui::Align2::CENTER_TOP,
                    format!("{value:+.1}"),
                    theme::regular(11.0),
                    palette.secondary,
                );
            }
        }
        theme::text(ui, label, theme::regular(11.5), palette.secondary);
        changed
    })
    .inner
}

/// The equalizer's response over the audible range, the bands marked on
/// it: the shape says what a row of numbers cannot.
fn eq_curve(ui: &mut egui::Ui, palette: &Palette, settings: &crate::eq::EqSettings) {
    use egui::{Shape, Stroke, pos2, vec2};
    let width = ui.available_width().min(720.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 120.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, theme::RADIUS as f32, palette.surface);
    let plot = rect.shrink2(vec2(10.0, 12.0));
    let (low, high) = (20f32.log10(), 20_000f32.log10());
    let x_of = |hz: f32| plot.left() + (hz.log10() - low) / (high - low) * plot.width();
    let y_of = |db: f32| {
        plot.center().y
            - db.clamp(-crate::eq::RANGE_DB, crate::eq::RANGE_DB) / crate::eq::RANGE_DB
                * plot.height()
                / 2.0
    };
    for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        let color = if db == 0.0 {
            palette.dim
        } else {
            palette.outline
        };
        painter.hline(plot.x_range(), y_of(db), Stroke::new(1.0, color));
    }
    for hz in crate::eq::BANDS {
        painter.vline(x_of(hz), plot.y_range(), Stroke::new(1.0, palette.outline));
    }
    let curve = settings.curve();
    let points: Vec<egui::Pos2> = (0..=240)
        .map(|step| {
            let t = step as f32 / 240.0;
            let hz = 10f32.powf(low + t * (high - low));
            pos2(plot.left() + t * plot.width(), y_of(curve.db_at(hz)))
        })
        .collect();
    let color = if settings.on {
        palette.accent
    } else {
        palette.dim
    };
    painter.add(Shape::line(points, Stroke::new(2.0, color)));
    for (hz, db) in crate::eq::BANDS.iter().zip(settings.bands_db) {
        painter.circle_filled(pos2(x_of(*hz), y_of(db + settings.preamp_db)), 3.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::{RELEASE_NOTES_URL, RowText, row_matches, section_matches};

    /// Save preset saves the typed name, and the saved preset in use offers
    /// its Delete (#702).
    #[test]
    fn equalizer_preset_controls_save_and_delete_by_name() {
        use crate::model::Action;
        use egui::accesskit::{Action as AccessibleAction, ActionRequest, TreeId};
        let root = std::env::temp_dir().join(format!(
            "spotifast-eq-presets-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let mut app = crate::app::App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            crate::settings::Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let frame = |app: &mut crate::app::App, current: Option<&str>, events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 400.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| super::eq_preset_controls(app, ui, current),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let click = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let (id, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap_or_else(|| panic!("missing {label}"));
            assert!(!node.is_disabled(), "{label} is enabled");
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: *id,
                action: AccessibleAction::Click,
                data: None,
            })]
        };
        let tree = frame(&mut app, None, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Save preset") && node.is_disabled()),
            "nothing to save without a name"
        );
        assert!(
            !tree.nodes.iter().any(|(_, node)| node
                .label()
                .is_some_and(|label| label.starts_with("Delete"))),
            "a built-in preset cannot be deleted"
        );
        // Type into the field: focus it first, then send the text.
        let field = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::accesskit::Role::TextInput)
            .map(|(id, _)| *id)
            .expect("the name field");
        frame(
            &mut app,
            None,
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: field,
                action: AccessibleAction::Focus,
                data: None,
            })],
        );
        frame(&mut app, None, vec![egui::Event::Text("AirPods".into())]);
        let tree = frame(&mut app, None, vec![]);
        frame(&mut app, None, click(&tree, "Save preset"));
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::SaveEqPreset(name) if name == "AirPods")),
            "{:?}",
            app.actions
        );
        let tree = frame(&mut app, Some("AirPods"), vec![]);
        frame(&mut app, Some("AirPods"), click(&tree, "Delete “AirPods”"));
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::DeleteEqPreset(name) if name == "AirPods"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn release_notes_open_the_running_version_release_page() {
        assert_eq!(
            RELEASE_NOTES_URL,
            format!(
                "https://github.com/crmne/spotifast/releases/tag/v{}",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn empty_filter_matches_everything() {
        assert!(row_matches(
            "",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(section_matches(
            "",
            "Playback on this computer",
            &[RowText::new("Status", "Spotify")]
        ));
    }

    #[test]
    fn colour_search_combines_hue_brightness_and_gradient_words() {
        use super::motion_theme_matches;
        use crate::theme::MotionTheme;
        assert!(motion_theme_matches("Plum Velvet", MotionTheme::PlumVelvet));
        assert!(!motion_theme_matches(
            "Plum Velvet",
            MotionTheme::VelvetViolet
        ));
        assert!(motion_theme_matches("colours", MotionTheme::CobaltInk));
        assert!(motion_theme_matches("light blue", MotionTheme::PowderBlue));
        assert!(!motion_theme_matches("light blue", MotionTheme::CobaltInk));
        assert!(motion_theme_matches(
            "light gradient",
            MotionTheme::CandyCloud
        ));
        assert!(!motion_theme_matches(
            "light gradient",
            MotionTheme::PowderBlue
        ));
        assert!(motion_theme_matches(
            "  BLUE  light ",
            MotionTheme::PowderBlue
        ));
        assert!(!motion_theme_matches(
            "blue purple impossible",
            MotionTheme::CobaltInk
        ));
    }

    #[test]
    fn main_colour_queries_only_match_their_named_solid_or_gradient_sets() {
        use crate::theme::MotionTheme;
        for (query, collection) in [
            ("main colours", MotionTheme::MAIN_COLOURS),
            ("MAIN COLORS", MotionTheme::MAIN_COLOURS),
            ("main gradients", MotionTheme::MAIN_GRADIENTS),
        ] {
            let found: Vec<_> = MotionTheme::ALL
                .into_iter()
                .filter(|&preset| super::motion_theme_matches(query, preset))
                .collect();
            assert_eq!(found, collection);
        }
        assert!(super::motion_theme_matches(
            "main colours blue",
            MotionTheme::MotionBlue
        ));
        assert!(!super::motion_theme_matches(
            "main colours blue",
            MotionTheme::BlueHorizon
        ));
        assert!(super::motion_theme_matches(
            "main gradients red",
            MotionTheme::RedHorizon
        ));
        assert!(!super::motion_theme_matches(
            "main gradients red",
            MotionTheme::RubySilk
        ));
        assert!(!super::motion_theme_matches(
            "main colours",
            MotionTheme::CobaltInk
        ));
        assert!(!super::motion_theme_matches(
            "main gradients",
            MotionTheme::CandyCloud
        ));
    }

    #[test]
    fn quick_collection_queries_use_complete_words_without_case_or_spacing_limits() {
        use super::main_collection_query as collection;
        assert_eq!(collection("  MAIN  CoLoUrS  blue "), Some(12));
        assert_eq!(collection("main colors"), Some(12));
        assert_eq!(collection("main colour"), Some(12));
        assert_eq!(collection("main gradient red"), Some(13));
        assert_eq!(collection("main gradients"), Some(13));
        assert_eq!(collection("domain colours"), None);
        assert_eq!(collection("mainland gradients"), None);
        assert_eq!(collection("red gradient"), None);
        assert_eq!(collection("main"), None);
    }

    #[test]
    fn quick_collections_keep_old_family_indices_and_match_every_main_colour() {
        use crate::theme::MotionTheme;
        assert_eq!(super::MAIN_COLOURS_COLLECTION, 12);
        assert_eq!(super::MAIN_GRADIENTS_COLLECTION, 13);
        for preset in MotionTheme::ALL {
            for (index, family) in MotionTheme::FAMILIES.iter().enumerate() {
                assert_eq!(
                    super::collection_contains(index, preset),
                    preset.family() == *family
                );
            }
            assert_eq!(
                super::collection_contains(12, preset),
                MotionTheme::MAIN_COLOURS.contains(&preset)
            );
            assert_eq!(
                super::collection_contains(13, preset),
                MotionTheme::MAIN_GRADIENTS.contains(&preset)
            );
            assert!(!super::collection_contains(usize::MAX, preset));
        }
    }

    #[test]
    fn gallery_starts_with_main_colours_and_searches_full_matching_families() {
        use super::active_motion_collection as active;
        use crate::theme::MotionTheme;
        assert_eq!(active(None, Some(MotionTheme::Amethyst), ""), 12);
        assert_eq!(
            active(None, Some(MotionTheme::Amethyst), "Motion themes"),
            12
        );
        assert_eq!(
            active(Some(13), Some(MotionTheme::RedHorizon), "Motion themes"),
            13
        );
        assert_eq!(active(None, Some(MotionTheme::BlueHorizon), ""), 13);
        assert_eq!(
            active(Some(usize::MAX), Some(MotionTheme::MotionBlue), ""),
            12
        );
        assert_eq!(
            active(Some(usize::MAX), Some(MotionTheme::BlueHorizon), ""),
            13
        );
        assert_eq!(active(Some(7), Some(MotionTheme::MotionBlue), ""), 7);
        assert_eq!(active(Some(13), Some(MotionTheme::RedHorizon), ""), 13);
        assert_eq!(
            active(Some(12), Some(MotionTheme::MotionRed), "red gradient"),
            11
        );
        assert_eq!(
            active(Some(13), Some(MotionTheme::RedHorizon), "red gradient"),
            11
        );
        assert_eq!(
            active(Some(7), Some(MotionTheme::Amethyst), "main colours"),
            12
        );
        assert_eq!(
            active(Some(0), Some(MotionTheme::MotionRed), "main gradients red"),
            13
        );
        assert_eq!(active(Some(usize::MAX), None, "Ruby Silk"), 11);
        assert!(super::collection_contains(11, MotionTheme::RubySilk));
        assert!(!super::collection_contains(13, MotionTheme::RubySilk));
    }

    #[test]
    fn row_matches_title_or_description_case_insensitively() {
        assert!(row_matches(
            "volume",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(row_matches(
            "VOLUME",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(row_matches(
            "quiet",
            "Normalize volume",
            "Keep loud and quiet tracks level"
        ));
        assert!(!row_matches(
            "theme",
            "Normalize volume",
            "Keep loud tracks level"
        ));
    }

    #[test]
    fn section_matches_title_or_any_row() {
        let rows = [
            RowText::new("Normalize volume", "Keep loud and quiet tracks level"),
            RowText::new("Autoplay", "Keep playing similar songs"),
        ];
        assert!(section_matches(
            "playback",
            "Playback on this computer",
            &rows
        ));
        assert!(section_matches(
            "autoplay",
            "Playback on this computer",
            &rows
        ));
        assert!(section_matches("quiet", "Playback on this computer", &rows));
        assert!(!section_matches(
            "theme",
            "Playback on this computer",
            &rows
        ));
    }

    #[test]
    fn the_slider_fill_stops_under_its_handle() {
        let ctx = egui::Context::default();
        let palette = crate::theme::Palette::dark();
        crate::theme::install(&ctx);
        crate::theme::apply(&ctx, &palette);
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let mut style = (**ui.style()).clone();
            super::slider_rail_style(&mut style, &palette);
            // egui paints the accent fill this far past the handle's centre,
            // and the handle's radius is at least this for a slider of the
            // settings' height.
            let overshoot = f32::from(style.visuals.widgets.inactive.corner_radius.nw);
            let handle = style.spacing.interact_size.y / 2.5;
            assert!(overshoot < handle, "{overshoot} >= {handle}");

            super::slider_value_style(&mut style, &palette);
            assert_eq!(
                style.visuals.widgets.inactive.corner_radius,
                egui::CornerRadius::same(14)
            );
        });
        output.textures_delta.clear();
    }

    #[test]
    fn a_setting_slider_draws_its_rail_and_value_box() {
        let ctx = egui::Context::default();
        let palette = crate::theme::Palette::dark();
        crate::theme::install(&ctx);
        crate::theme::apply(&ctx, &palette);
        let mut value = 42u32;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let response =
                super::setting_slider(ui, &palette, &mut value, 2..=300, |s| s, |v| v.suffix(" s"));
            // The rail and the box sit side by side, so together they are
            // wider than the rail alone.
            assert!(response.rect.width() > ui.spacing().slider_width);
        });
        output.textures_delta.clear();
    }
}
