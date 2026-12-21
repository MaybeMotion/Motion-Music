//! Alternate listening surfaces for the Library interface.
use super::{player_bar, widgets};
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Page};
use crate::theme::{self, Icon, Palette};
use egui::{Align, Align2, Frame, Layout, Rect, Sense, Ui, UiBuilder, Vec2, pos2, vec2};

#[derive(Copy, Clone, PartialEq, Eq, Default)]
pub(super) enum View {
    #[default]
    Library,
    Stage,
    Studio,
}

pub(super) fn view(ctx: &egui::Context) -> View {
    ctx.data(|d| d.get_temp(egui::Id::new("listening-view")))
        .unwrap_or_default()
}

pub(super) fn active(ctx: &egui::Context) -> bool {
    view(ctx) != View::Library
}

pub(super) fn select(ctx: &egui::Context, next: View) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("listening-view"), next));
    ctx.request_repaint();
}

#[derive(Clone)]
struct Transition {
    started: f64,
    direction: f32,
    frame: FrameState,
}

#[derive(Clone)]
enum FrameState {
    Captured(super::reveal::Snapshot),
    Ready(super::reveal::Picture),
}

// Only capture on a switch. Keep the destination interactive while the old view fades.
pub(super) fn finish(ui: &Ui, drawn: View, enabled: bool) {
    let ctx = ui.ctx();
    let key = egui::Id::new("listening-transition");
    let scene = key.with("surface");
    let next = view(ctx);
    let duration = crate::motion::seconds(ctx, 0.28);
    let now = ctx.input(|i| i.time);
    let mut transition = ctx.data_mut(|data| {
        let old = data.get_temp::<Transition>(key);
        if old.is_some() {
            data.remove::<Transition>(key);
        }
        old
    });
    if !enabled || duration <= 0.0 {
        return;
    }
    if drawn != next {
        transition = super::reveal::prepare(ui, key, scene)
            .and_then(|capture| capture.complete(ctx, None))
            .map(|snapshot| Transition {
                started: now,
                direction: (next as u8 as f32 - drawn as u8 as f32).signum(),
                frame: FrameState::Captured(snapshot),
            });
    } else if let Some(state) = &mut transition {
        let t = ((now - state.started) as f32 / duration).clamp(0.0, 1.0);
        if t >= 1.0 {
            return;
        }
        if let FrameState::Captured(snapshot) = &state.frame {
            let Some(picture) = snapshot.picture(ui, key, scene) else {
                return;
            };
            state.frame = FrameState::Ready(picture);
        }
        if let FrameState::Ready(picture) = &state.frame {
            if !picture.valid(ui, scene) {
                return;
            }
            let progress = t * t * (3.0 - 2.0 * t);
            picture.fade_out(
                ui,
                1.0 - progress,
                vec2(-18.0 * state.direction * progress, 0.0),
            );
        }
    }
    if let Some(state) = transition {
        ctx.data_mut(|data| data.insert_temp(key, state));
        ctx.request_repaint();
    }
}

#[cfg(test)]
pub(crate) fn fading(ctx: &egui::Context) -> bool {
    ctx.data(|d| matches!(d.get_temp::<Transition>(egui::Id::new("listening-transition")),
        Some(Transition { frame: FrameState::Ready(ref picture), .. }) if !picture.primitives().is_empty()))
}

pub(super) fn tabs(ui: &mut Ui, app: &App, current: View, room: f32) {
    let palette = if current == View::Stage {
        Palette::library(true)
    } else {
        app.palette
    };
    if room < 185.0 {
        ui.menu_button(gettext(app.locale, "Views").as_ref(), |ui| {
            for (v, name) in [
                (View::Library, "Library"),
                (View::Stage, "Stage"),
                (View::Studio, "Studio"),
            ] {
                if ui.selectable_label(current == v, name).clicked() {
                    select(ui.ctx(), v);
                    ui.close();
                }
            }
        });
        return;
    }
    let width = room.min(242.0);
    let (outer, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    ui.painter().rect_filled(outer, 17.0, palette.surface);
    let area = outer.shrink(3.0);
    let w = area.width() / 3.0;
    let index = crate::motion::animate_value(
        ui.ctx(),
        egui::Id::new("listening-indicator"),
        current as u8 as f32,
        0.25,
    );
    ui.painter().rect_filled(
        Rect::from_min_size(area.min + vec2(w * index, 0.0), vec2(w, area.height())),
        14.0,
        palette.surface_active,
    );
    for (i, (v, name)) in [
        (View::Library, "Library"),
        (View::Stage, "Stage"),
        (View::Studio, "Studio"),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = Rect::from_min_size(area.min + vec2(w * i as f32, 0.0), vec2(w, area.height()));
        let click = ui
            .interact(rect, ui.id().with(("listening-mode", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        click.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, current == v, name)
        });
        if current != v && click.hovered() {
            ui.painter().rect_filled(rect, 14.0, palette.surface_hover);
        }
        theme::focus_ring(ui, &click);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            name,
            theme::medium(13.0),
            if current == v {
                palette.text
            } else {
                palette.secondary
            },
        );
        if click.clicked() {
            select(ui.ctx(), v);
        }
    }
}

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let mode = view(ui.ctx());
    let stage = mode == View::Stage;
    let palette = if stage {
        Palette::library(true)
    } else {
        app.palette
    };
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) && app.dialog.is_none() {
        select(ui.ctx(), View::Library);
    }
    egui::CentralPanel::default()
        .frame(Frame::new().fill(palette.window))
        .show(ui, |ui| {
            let frame = ui.max_rect();
            if stage {
                super::lyrics::paint_backdrop(app, ui, frame, true);
            }
            let head = frame.top() + theme::titlebar_inset(ui.ctx()) + 38.0;
            if fastframe_titlebar::enabled() {
                fastframe_titlebar::drag(
                    ui,
                    Rect::from_min_max(frame.min, pos2(frame.right(), head + 36.0)),
                );
            }
            let mark = pos2(frame.left() + 40.0, head);
            theme::logo(ui, mark, 32.0);
            if frame.width() > 730.0 {
                ui.painter().text(
                    mark + vec2(24.0, 0.0),
                    Align2::LEFT_CENTER,
                    "Motion Music",
                    theme::bold(19.0),
                    palette.text,
                );
            }
            let bar = Rect::from_center_size(pos2(frame.center().x, head), vec2(242.0, 34.0));
            let mut header = ui.new_child(
                UiBuilder::new()
                    .max_rect(bar)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            tabs(&mut header, app, mode, 242.0);
            let mut body = frame;
            body.min.y = head + 38.0;
            if stage {
                let wide = body.width() > 740.0 && body.height() > 335.0;
                let width = if wide {
                    (body.width() * 0.36).min(460.0)
                } else {
                    (body.width() - 36.0).min(460.0)
                };
                let side = if wide {
                    (body.width() * 0.42).min(body.height() * 0.78)
                } else {
                    (body.height() - 235.0).clamp(0.0, width)
                };
                let gap = if wide { body.width() * 0.068 } else { 0.0 };
                let art = if wide {
                    Rect::from_center_size(
                        body.center() - vec2((width + gap) / 2.0, 0.0),
                        Vec2::splat(side),
                    )
                } else {
                    Rect::from_center_size(
                        pos2(body.center().x, body.top() + side / 2.0),
                        Vec2::splat(side),
                    )
                };
                let center = if wide {
                    body.center() + vec2((side + gap) / 2.0, 0.0)
                } else {
                    pos2(body.center().x, art.bottom() + 112.0)
                };
                deck(app, ui, art, center, width, palette, wide);
            } else {
                ui.painter().hline(
                    frame.x_range(),
                    body.top(),
                    egui::Stroke::new(1.0, palette.outline),
                );
                let mut list = body;
                let mut panel = body;
                let narrow = body.width() < 760.0;
                if narrow {
                    panel.min.y = body.bottom() - 182.0;
                    list.max.y = panel.top();
                } else {
                    panel.min.x = body.right() - (body.width() * 0.32).clamp(335.0, 600.0);
                    list.max.x = panel.left();
                }
                ui.painter().rect_filled(panel, 0.0, palette.panel);
                let width = (panel.width() * 0.80).min(480.0);
                let side = if narrow {
                    0.0
                } else {
                    width.min((panel.height() - 250.0).max(0.0))
                };
                let art =
                    Rect::from_center_size(panel.center() - vec2(0.0, 110.0), Vec2::splat(side));
                let center = panel.center() + vec2(0.0, side / 2.0);
                deck(app, ui, art, center, width, palette, false);
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .max_rect(list.shrink2(vec2((list.width() * 0.045).min(60.0), 22.0)))
                        .layout(Layout::top_down(Align::Min)),
                );
                child.set_clip_rect(list.intersect(ui.clip_rect()));
                songs(app, &mut child);
            }
        });
}

fn deck(
    app: &mut App,
    ui: &mut Ui,
    art: Rect,
    center: egui::Pos2,
    width: f32,
    palette: Palette,
    wide: bool,
) {
    let now = app.now_playing();
    let now = now.as_ref();
    if art.width() > 8.0 {
        let url = now.and_then(|n| n.art_url.as_deref().or(n.art_small.as_deref()));
        widgets::playing_cover(
            ui,
            &palette,
            app.backend.art(),
            "listening-art",
            url,
            art,
            16.0,
        );
    }
    let x = center.x - width / 2.0;
    if wide {
        ui.painter().text(
            pos2(x, center.y - 146.0),
            Align2::LEFT_CENTER,
            gettext(app.locale, "NOW PLAYING"),
            theme::bold(12.0),
            palette.text,
        );
    }
    let title = now.map_or("Motion Music", |n| n.title.as_str());
    let sub = now.map_or("Choose a song in Library", |n| n.subtitle.as_str());
    for (s, y, font, c) in [
        (
            title,
            -76.0,
            theme::bold(if wide { 35.0 } else { 22.0 }),
            palette.text,
        ),
        (
            sub,
            -43.0,
            theme::regular(if wide { 20.0 } else { 15.0 }),
            palette.secondary,
        ),
    ] {
        let g = widgets::ellipsized(ui, s, font, c, width - 42.0, 1);
        ui.painter()
            .galley(pos2(x, center.y + y - g.size().y / 2.0), g, c);
    }
    if let Some(n) = now.filter(|n| !n.is_episode) {
        let saved = app.is_saved(&n.uri).unwrap_or(false);
        let rect =
            Rect::from_center_size(pos2(x + width - 17.0, center.y - 60.0), Vec2::splat(34.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        if theme::icon_button(
            &mut child,
            if saved {
                Icon::HeartFilled
            } else {
                Icon::Heart
            },
            24.0,
            if saved { palette.accent } else { palette.text },
            palette.accent,
            &gettext(
                app.locale,
                if saved {
                    "Remove from favourites"
                } else {
                    "Add to favourites"
                },
            ),
        )
        .clicked()
        {
            app.actions.push(Action::ToggleSaved(n.uri.clone()));
        }
    }
    let region = Rect::from_center_size(center + vec2(0.0, 12.0), vec2(width, 80.0));
    player_bar::transport(app, ui, now, region, palette, wide);
    let foot = Rect::from_center_size(
        center + vec2(0.0, if wide { 103.0 } else { 74.0 }),
        vec2(width, 32.0),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(foot)
            .layout(Layout::right_to_left(Align::Center)),
    );
    if theme::icon_button(
        &mut child,
        Icon::ListMusic,
        20.0,
        palette.secondary,
        palette.text,
        &gettext(app.locale, "Queue"),
    )
    .clicked()
    {
        select(ui.ctx(), View::Library);
        if !app.show_queue_panel {
            app.actions.push(Action::ToggleQueuePanel);
        }
    }
    let length = (child.available_width() - 46.0).max(60.0);
    player_bar::volume_controls(app, &mut child, now, palette, length);
}

fn songs(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    let locale = app.locale;
    let id = ui.id().with("studio-query");
    let mut query = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        theme::text(ui, gettext(locale, "Favourites"), theme::bold(33.0), p.text);
        if ui.available_width() > 126.0
            && query.is_empty()
            && !app.library.liked.items.is_empty()
            && let Some(user) = app.user.as_ref()
        {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let shuffle = egui::Button::image_and_text(
                    Icon::Shuffle.image(p.on_accent, 17.0),
                    egui::RichText::new(gettext(locale, "Shuffle").as_ref())
                        .color(p.on_accent)
                        .strong(),
                )
                .fill(p.accent)
                .corner_radius(9.0)
                .min_size(vec2(110.0, 38.0));
                if ui.add(shuffle).clicked() {
                    app.actions.push(Action::ShufflePlay(format!(
                        "spotify:user:{}:collection",
                        user.id
                    )));
                }
            });
        }
    });
    ui.add_space(16.0);
    if widgets::search_input(
        ui,
        &p,
        locale,
        id.with("field"),
        &mut query,
        &gettext(locale, "Search songs"),
        ui.available_width(),
        true,
    )
    .changed()
    {
        ui.data_mut(|d| d.insert_temp(id, query.clone()));
    }
    ui.add_space(12.0);
    let needle = query.trim().to_lowercase();
    let px = app.art_px(42.0);
    let liked = &app.library.liked;
    if !liked.loading
        && liked.error.is_none()
        && (!liked.loaded_once || (!needle.is_empty() && liked.can_load_more()))
    {
        app.actions.push(Action::LoadMore(Page::LikedSongs));
    }
    let tracks: Vec<_> = liked
        .items
        .iter()
        .map(|s| &s.track)
        .filter(|t| {
            needle.is_empty()
                || t.name.to_lowercase().contains(&needle)
                || t.artist_names().to_lowercase().contains(&needle)
        })
        .collect();
    if tracks.is_empty() {
        let message = if liked.loading {
            "Loading…"
        } else if liked.error.is_some() {
            "Could not load favourites"
        } else if needle.is_empty() {
            "Save songs with the heart to see them here."
        } else {
            "No matching songs"
        };
        theme::text(
            ui,
            gettext(locale, message),
            theme::regular(15.0),
            p.secondary,
        );
        return;
    }
    let now = app.now_playing();
    egui::ScrollArea::vertical()
        .id_salt(("studio-list", &needle))
        .show_rows(ui, 58.0, tracks.len(), |ui, range| {
            if range.end == tracks.len()
                && !liked.loading
                && liked.loaded_once
                && liked.error.is_none()
                && needle.is_empty()
                && liked.can_load_more()
            {
                app.actions.push(Action::LoadMore(Page::LikedSongs));
            }
            for i in range {
                let t = tracks[i];
                let active = now.as_ref().is_some_and(|n| n.uri == t.uri);
                let (row, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
                if active || response.hovered() {
                    ui.painter().rect_filled(
                        row,
                        8.0,
                        if active {
                            super::blend(p.window, p.accent, 0.08)
                        } else {
                            p.surface_hover
                        },
                    );
                }
                let left = pos2(row.left() + 20.0, row.center().y);
                ui.painter().text(
                    left,
                    Align2::CENTER_CENTER,
                    i + 1,
                    theme::regular(13.0),
                    p.secondary,
                );
                let art = Rect::from_center_size(left + vec2(43.0, 0.0), Vec2::splat(42.0));
                widgets::paint_cover(
                    ui,
                    &p,
                    t.image(px),
                    art,
                    5.0,
                    Icon::Music,
                    Some(app.backend.art()),
                );
                for (s, y, color, font) in [
                    (
                        t.name.clone(),
                        -10.0,
                        if active { p.accent } else { p.text },
                        theme::semibold(15.0),
                    ),
                    (t.artist_names(), 10.0, p.secondary, theme::regular(13.0)),
                ] {
                    let g =
                        widgets::ellipsized(ui, &s, font, color, (row.width() - 165.0).max(1.0), 1);
                    ui.painter().galley(
                        pos2(art.right() + 12.0, left.y + y - g.size().y / 2.0),
                        g,
                        color,
                    );
                }
                ui.painter().text(
                    pos2(row.right() - 14.0, left.y),
                    Align2::RIGHT_CENTER,
                    crate::util::format_duration_ms(t.duration_ms),
                    theme::regular(13.0),
                    p.secondary,
                );
                ui.painter().hline(
                    row.x_range(),
                    row.bottom(),
                    egui::Stroke::new(0.5, p.outline),
                );
                theme::focus_ring(ui, &response);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t.name.as_str())
                });
                if response.clicked() {
                    app.actions.push(if active {
                        Action::TogglePlay
                    } else {
                        Action::PlayUris {
                            uris: tracks.iter().map(|t| t.uri.clone()).collect(),
                            index: i as u32,
                        }
                    });
                }
            }
        });
}
