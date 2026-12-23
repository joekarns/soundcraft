//! The channel window: one track's channel in a floating window, opened with the small channel key on its header.
//! Across the top: the previous and next track, its input, its name, its output and its track presets. Below: its
//! inserts and sends in full-width columns, and its pan, Mute, Solo, fader and meter. Every control runs the same
//! commands as the Mix window's, so dragging, Alt- or Ctrl-drop copying and bypassing inserts work here too.

use crate::SoundApp;
use crate::theme::{Tokens, bold, rgb};
use egui::{Rect, Sense, Ui, pos2, vec2};
use serde_json::json;
use soundcraft_model::{INSERT_SLOTS, SEND_SLOTS, Track, TrackId};

const SLOT_W: f32 = 180.0;
const SLOT_H: f32 = 20.0;
const SLOT_GAP: f32 = 3.0;
const COLUMN_GAP: f32 = 12.0;

/// Open the channel window on `track`, or close it when it already shows that track.
pub fn toggle(app: &mut SoundApp, track: TrackId) {
    app.ui.channel_window = (app.ui.channel_window != Some(track)).then_some(track);
}

/// Draw the channel window, if one is open.
pub fn show(app: &mut SoundApp, ctx: &egui::Context) {
    let Some(id) = app.ui.channel_window else { return };
    let session = app.engine.session_arc();
    let Some(track) = session.track(id).cloned() else {
        app.ui.channel_window = None;
        return;
    };
    let mut open = true;
    egui::Window::new(crate::localized_format!("{name} · Channel", name = track.name))
        .id(egui::Id::unique("soundcraft-channel-window"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        // Centred near the top, clear of the track headers and their channel keys.
        .pivot(egui::Align2::CENTER_TOP)
        .default_pos(pos2(ctx.content_rect().center().x, 110.0))
        .show(ctx, |ui| {
            header_row(app, ui, &track);
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = COLUMN_GAP;
                slot_column(app, ui, &track, Column::Inserts);
                slot_column(app, ui, &track, Column::Sends);
                controls_column(app, ui, id);
            });
        });
    if !open {
        app.ui.channel_window = None;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Inserts,
    Sends,
}

/// Previous and next track, input, name, output and the track presets menu.
fn header_row(app: &mut SoundApp, ui: &mut Ui, track: &Track) {
    let t = Tokens::current();
    let id = track.id;
    ui.horizontal(|ui| {
        // The track's colour, as a bar at the row's start.
        let (bar, _) = ui.allocate_exact_size(vec2(6.0, 22.0), Sense::hover());
        ui.painter().rect_filled(bar, 2.0, rgb(track.color));
        for (label, name, step) in [("‹", "Previous track", -1i64), ("›", "Next track", 1)] {
            let resp = ui.add(egui::Button::new(egui::RichText::new(label).font(bold(14.0))).min_size(vec2(24.0, 22.0)));
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::localization::text(name)));
            if resp.on_hover_text(crate::localization::text(name)).clicked() {
                step_track(app, id, step);
            }
        }
        ui.add_space(6.0);
        // Input: MIDI tracks pick a device and channel, audio tracks an input.
        let input = crate::mix_window::input_name(app, track);
        ui.label(egui::RichText::new(crate::localization::text("Input")).color(t.text_dim));
        let resp = ui.add(egui::Button::new(input.as_str()).min_size(vec2(110.0, 22.0)));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::localized_format!("Input {input}", input = input)));
        crate::mix_window::route_popup(app, &resp, id, true);
        ui.add_space(6.0);
        name_field(app, ui, track);
        ui.add_space(6.0);
        let output = crate::mix_window::route_name(app, &track.mixer.output);
        ui.label(egui::RichText::new(crate::localization::text("Output")).color(t.text_dim));
        let resp = ui.add(egui::Button::new(output.as_str()).min_size(vec2(110.0, 22.0)));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::localized_format!("Output {output}", output = output)));
        crate::mix_window::route_popup(app, &resp, id, false);
        ui.add_space(6.0);
        presets_menu(app, ui, track);
    });
}

/// The track's name; Enter or leaving the field renames the track, Escape puts the name back.
fn name_field(app: &mut SoundApp, ui: &mut Ui, track: &Track) {
    let key = egui::Id::unique(("soundcraft-channel-name", track.id.0));
    let mut text: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| track.name.clone());
    let resp = ui.add(egui::TextEdit::singleline(&mut text).desired_width(150.0)).accessible_name(crate::localization::text("Track name"));
    if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, text.clone()));
    } else {
        ui.data_mut(|d| d.remove::<String>(key));
    }
    if resp.lost_focus() {
        let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let name = text.trim();
        if !escaped && !name.is_empty() && name != track.name {
            let _ = app.run("track.rename", json!({"track": track.id.0, "name": name}));
        }
    }
}

/// Save the track's inserts, their settings and its routing as a track preset, or load one onto it.
fn presets_menu(app: &mut SoundApp, ui: &mut Ui, track: &Track) {
    let id = track.id;
    let label = format!("{}    ", crate::localization::text("Track Presets"));
    let resp = ui.add(egui::Button::new(label).min_size(vec2(110.0, 22.0)));
    let arrow = Rect::from_center_size(pos2(resp.rect.max.x - 11.0, resp.rect.center().y), vec2(8.0, 8.0));
    crate::icons::draw(ui.painter(), arrow, "triangle_down", Tokens::current().text_dim);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::localization::text("Track Presets")));
    egui::Popup::menu(&resp).show(|ui| {
        if ui.button(crate::localization::text("Save Track Preset…")).clicked() {
            ui.close();
            let start = app.preset_dir.clone().unwrap_or_default().join(&track.name);
            let picked = app.services.pick_save.as_ref().map(|pick| pick("track.save_preset", &start));
            match picked {
                Some(Some(path)) => {
                    let _ = app.run("track.save_preset", json!({"path": path.to_string_lossy(), "track": id.0, "replace": true}));
                }
                Some(None) => {}
                // No file dialog here (a test or a browser): the command's own dialog asks for the path.
                None => {
                    let _ = app.dialogs.open_for_command(&app.engine, "track.save_preset");
                }
            }
        }
        if ui.button(crate::localization::text("Load Track Preset…")).clicked() {
            ui.close();
            let picked = app.services.pick_open.as_ref().map(|pick| pick("track.load_preset", &[]));
            match picked {
                Some(Some(path)) => {
                    let _ = app.run("track.load_preset", json!({"path": path.to_string_lossy(), "tracks": [id.0]}));
                }
                Some(None) => {}
                None => {
                    let _ = app.dialogs.open_for_command(&app.engine, "track.load_preset");
                }
            }
        }
    });
}

/// Show the previous (`step` -1) or next (+1) visible track in the window, and select it.
fn step_track(app: &mut SoundApp, id: TrackId, step: i64) {
    let s = app.engine.session();
    let visible: Vec<TrackId> = s.tracks.iter().filter(|t| !t.hidden).map(|t| t.id).collect();
    let Some(i) = visible.iter().position(|t| *t == id) else { return };
    let Some(next) = usize::try_from(i as i64 + step).ok().and_then(|j| visible.get(j).copied()) else { return };
    let sel = s.edit.selection;
    app.ui.channel_window = Some(next);
    let _ = app.run("edit.select", json!({"tracks": [next.0], "start": sel.start, "end": sel.end, "exact": true}));
}

/// The track's insert or send slots, one full-width row each.
fn slot_column(app: &mut SoundApp, ui: &mut Ui, track: &Track, column: Column) {
    let t = Tokens::current();
    let (title, slots) = match column {
        Column::Inserts => ("INSERTS", INSERT_SLOTS),
        Column::Sends => ("SENDS", SEND_SLOTS),
    };
    ui.vertical(|ui| {
        ui.set_width(SLOT_W);
        ui.label(egui::RichText::new(crate::localization::text(title)).font(bold(11.0)).color(t.text_dim));
        if !track.kind.is_audio_path() {
            ui.colored_label(t.text_dim, crate::localization::text("This kind of track has none."));
            return;
        }
        let (area, _) = ui.allocate_exact_size(vec2(SLOT_W, slots as f32 * (SLOT_H + SLOT_GAP)), Sense::hover());
        for slot in 0..slots {
            let r = Rect::from_min_size(pos2(area.min.x, area.min.y + slot as f32 * (SLOT_H + SLOT_GAP)), vec2(SLOT_W, SLOT_H));
            match column {
                Column::Inserts => crate::mix_window::insert_slot(app, ui, track, slot, r),
                Column::Sends => crate::mix_window::send_slot(app, ui, track, slot, r),
            }
        }
    });
}

/// Pan, Mute, Solo and the other toggles, the fader and meter, as tall as the slot columns.
fn controls_column(app: &mut SoundApp, ui: &mut Ui, id: TrackId) {
    let h = (INSERT_SLOTS.max(SEND_SLOTS) as f32 * (SLOT_H + SLOT_GAP) + 18.0).max(440.0);
    let needed_id = egui::Id::unique(("soundcraft-channel-controls", id.0));
    let needed: f32 = ui.data(|d| d.get_temp(needed_id)).unwrap_or(0.0);
    let measured = crate::mix_window::strip_controls(app, ui, id, h.max(needed));
    ui.data_mut(|d| d.insert_temp(needed_id, measured));
}
