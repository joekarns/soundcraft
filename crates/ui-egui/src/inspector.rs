//! The Track Inspector: the selected track's channel strip, docked at the Edit window's left edge so its inserts,
//! sends, routing, pan, Mute, Solo and fader are at hand while editing. It follows the first selected track and draws
//! the same strip the Mix window draws, so every gesture there (dragging inserts, Alt-drag to copy, bypass) works here.

use crate::SoundApp;
use crate::theme::Tokens;
use egui::{Ui, vec2};

/// The inspector column's width: room for its tab's name and the channel window button, and at least one channel strip
/// with a margin each side.
pub fn width() -> f32 {
    (crate::mix_window::strip_width(false) + 2.0 * MARGIN).max(MIN_WIDTH)
}

const MARGIN: f32 = 4.0;
const MIN_WIDTH: f32 = 150.0;

/// Draw the inspector in its dock panel.
pub fn show(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    let selected = app.engine.session().edit.selected_tracks.first().copied().filter(|id| app.engine.session().track(*id).is_some());
    let Some(id) = selected else {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(MARGIN);
            ui.colored_label(t.text_dim, crate::localization::text("Select a track to show its channel here."));
        });
        return;
    };
    ui.add_space(MARGIN);
    ui.horizontal(|ui| {
        ui.add_space(MARGIN);
        let open = app.ui.channel_window == Some(id);
        let w = (ui.available_width() - MARGIN).max(0.0);
        let resp = ui.add_sized(vec2(w, 22.0), egui::Button::selectable(open, crate::localization::text("Channel window")));
        if resp.on_hover_text(crate::localization::text("Inserts, sends, routing and presets for this track")).clicked() {
            let _ = app.run("window.channel", serde_json::json!({"track": id.0}));
        }
    });
    ui.add_space(MARGIN);
    // The strip is as tall as the panel when that leaves room for its controls; otherwise it keeps the height they
    // need and the panel scrolls. That height is measured as the strip draws and used from the next frame on.
    let needed_id = ui.scope_id().with(("inspector-needed", id.0));
    let needed: f32 = ui.data(|d| d.get_temp(needed_id)).unwrap_or(0.0);
    egui::ScrollArea::vertical().id_salt("inspector-scroll").auto_shrink([false, false]).show(ui, |ui| {
        let h = ui.available_height().max(needed);
        ui.horizontal_top(|ui| {
            // Centred in a column wider than the strip.
            ui.add_space(((ui.available_width() - crate::mix_window::strip_width(false)) / 2.0).max(MARGIN));
            let measured = crate::mix_window::lone_strip(app, ui, id, h);
            ui.data_mut(|d| d.insert_temp(needed_id, measured));
        });
    });
}
