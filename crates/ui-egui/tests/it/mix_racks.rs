//! Racks over faders: the Mix strips' routing, inserts and sends from the top, a short fader section at the foot, and
//! a channel key on every strip.

use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;
use soundcraft_ui_egui::{Services, SoundApp};

/// The Mix window, with racks over faders or not, and Vox with a compressor on A.
fn mix(racks: bool) -> Harness<'static, SoundApp> {
    let mut e = soundcraft_engine::Engine::default();
    e.execute("track.new", &json!({"count": 1, "name": "Vox", "format": "mono"})).unwrap();
    e.execute("mix.insert", &json!({"track": "Vox", "slot": "a", "plugin": "compressor"})).unwrap();
    let mut app = SoundApp::new(e, None, Services::default());
    app.run("window.mix", json!({})).unwrap();
    app.ui.mix_racks = racks;
    let mut h =
        Harness::builder().with_context_setup(soundcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1600.0, 1200.0)).build_ui_state(
            |ui, app: &mut SoundApp| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(5);
    h
}

#[test]
fn racks_put_the_routing_over_the_inserts_and_shorten_the_fader() {
    let (classic, racks) = (mix(false), mix(true));
    let top = |h: &Harness<'_, SoundApp>, label: &str| h.get_by_label(label).rect().min.y;
    assert!(top(&classic, "Insert A for Vox") < top(&classic, "Input for Vox"), "the classic strip has its inserts over its routing");
    assert!(top(&racks, "Input for Vox") < top(&racks, "Insert A for Vox"), "racks put the routing first");

    let fader = |h: &Harness<'_, SoundApp>| h.get_by_label("Vox level").rect();
    assert!(fader(&racks).height() < fader(&classic).height(), "the fader section keeps a short fader");
    // Between the last send and Mute: the classic strip's routing and pan; with racks, the room the fader gave up.
    let gap = |h: &Harness<'_, SoundApp>| h.get_by_label("Mute for Vox").rect().min.y - h.get_by_label("e, Send E for Vox").rect().max.y;
    assert!(gap(&racks) > gap(&classic), "the fader section sits at the foot, clear of the racks");
}

#[test]
fn a_strips_channel_key_opens_its_channel_window() {
    let mut h = mix(true);
    let vox = h.state().engine.session().track_by_name("Vox").unwrap().id;
    h.get_by_label("Channel window for Vox").click();
    h.run_steps(3);
    assert_eq!(h.state().ui.channel_window, Some(vox));
}
