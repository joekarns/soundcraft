//! The Track Inspector, docked at the Edit window's left edge with the selected track's strip, and the channel window
//! a track header's channel key opens.

use craft_behavior::dock::{Column, DockEdge, Node};
use egui::Key;
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;
use soundcraft_ui_egui::docking::Panel;
use soundcraft_ui_egui::{MainWindow, Services, SoundApp};

/// The Edit window, with the inspector shown or not, and Vox and Gtr; Gtr, selected, has a compressor on B.
fn edit(inspector: bool) -> Harness<'static, SoundApp> {
    let mut e = soundcraft_engine::Engine::default();
    e.execute("track.new", &json!({"count": 1, "name": "Vox", "format": "mono"})).unwrap();
    e.execute("track.new", &json!({"count": 1, "name": "Gtr", "format": "mono"})).unwrap();
    e.execute("mix.insert", &json!({"track": "Gtr", "slot": "b", "plugin": "compressor"})).unwrap();
    e.execute("edit.select", &json!({"tracks": ["Gtr"], "exact": true})).unwrap();
    let mut app = SoundApp::new(e, None, Services::default());
    app.ui.window = MainWindow::Edit;
    app.ui.show_inspector = inspector;
    let mut h =
        Harness::builder().with_context_setup(soundcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1600.0, 1000.0)).build_ui_state(
            |ui, app: &mut SoundApp| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(5);
    h
}

/// The columns of the dock on `side`.
fn columns(node: &Node<Panel>, side: DockEdge) -> Option<&Vec<Column<Panel>>> {
    match node {
        Node::Split { first, second, .. } => columns(first, side).or_else(|| columns(second, side)),
        Node::Dock { side: found, columns, .. } if *found == side => Some(columns),
        _ => None,
    }
}

/// The index of the column on `side` that holds `panel`.
fn column_of(h: &Harness<'_, SoundApp>, side: DockEdge, panel: Panel) -> Option<usize> {
    let layout = h.state().ui.docking.layout();
    let cols = layout.root.as_ref().and_then(|root| columns(root, side))?;
    cols.iter().position(|c| c.groups.iter().any(|g| g.panels.contains(&panel)))
}

#[test]
fn the_inspector_takes_a_column_of_its_own_and_shows_the_selected_track() {
    let h = edit(true);
    let (inspector, tracks) = (column_of(&h, DockEdge::Start, Panel::Inspector), column_of(&h, DockEdge::Start, Panel::Tracks));
    assert!(inspector.is_some() && tracks.is_some(), "both are in the left dock");
    assert_ne!(inspector, tracks, "the inspector is not a tab behind the track list");
    assert!(h.query_by_label("Insert B for Gtr").is_some(), "it shows the selected track's inserts");
    assert!(h.query_by_label("Insert B for Vox").is_none(), "and only that track's");
}

#[test]
fn a_track_headers_channel_key_opens_its_channel_window_where_it_can_be_renamed() {
    let mut h = edit(true);
    let vox = h.state().engine.session().track_by_name("Vox").unwrap().id;
    h.get_by_label("Channel window for Vox").click();
    h.run_steps(3);
    assert_eq!(h.state().ui.channel_window, Some(vox));
    assert!(h.query_by_label("Insert A for Vox").is_some(), "the window shows Vox's inserts");

    h.get_by_label("Track name").click();
    h.run_steps(2);
    h.key_press(Key::End);
    h.get_by_label("Track name").type_text(" 2");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().engine.session().track(vox).map(|t| t.name.as_str()), Some("Vox 2"));

    h.get_by_label("Channel window for Vox 2").click();
    h.run_steps(2);
    assert_eq!(h.state().ui.channel_window, None, "the key closes the window it opened");
}

#[test]
fn the_window_menu_shows_and_hides_the_inspector_and_the_transport_bar() {
    let mut h = edit(false);
    assert_eq!(column_of(&h, DockEdge::Start, Panel::Inspector), None, "off until asked for");
    let plays = |h: &Harness<'_, SoundApp>| h.query_all_by_label("Play").count();
    let before = plays(&h);
    for id in ["window.inspector", "window.transport_bar"] {
        h.state_mut().run(id, json!({})).unwrap();
    }
    h.run_steps(3);
    assert!(column_of(&h, DockEdge::Start, Panel::Inspector).is_some());
    assert!(plays(&h) > before, "the transport bar has its own Play key");
    for id in ["window.inspector", "window.transport_bar"] {
        h.state_mut().run(id, json!({})).unwrap();
    }
    h.run_steps(3);
    assert_eq!(column_of(&h, DockEdge::Start, Panel::Inspector), None);
    assert_eq!(plays(&h), before);
}
