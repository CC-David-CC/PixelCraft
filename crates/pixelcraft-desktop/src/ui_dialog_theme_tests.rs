//! Modal presentation must not change editor colors or stack dimming layers.
use super::*;

fn modal_scene(kind: &str, dark: bool) -> (egui::Context, PixelCraft, egui::FullOutput) {
    let ctx = egui::Context::default();
    let mut app = PixelCraft::with_context(&ctx, None);
    app.set_dark_mode(&ctx, dark);
    match kind {
        "new" => app.new_dialog = true,
        "settings" => app.settings_open = true,
        "palette" => app.open_palette_editor(),
        "about" => app.about = true,
        _ => unreachable!(),
    }
    let mut output = frame(&mut app, &ctx, Vec2::new(1180., 840.), 1., vec![]);
    for _ in 0..5 {
        output.textures_delta.clear();
        output = frame(&mut app, &ctx, Vec2::new(1180., 840.), 1., vec![]);
    }
    output.textures_delta.clear();
    (ctx, app, output)
}

#[test]
fn dialogs_keep_editor_colors_and_use_one_theme_aware_scrim() {
    for dark in [false, true] {
        for kind in ["new", "settings", "palette", "about"] {
            let (ctx, app, output) = modal_scene(kind, dark);
            let face = app.colors().face;
            assert!(
                output.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::Rect(r) if r.fill == face && r.rect.width() > 200.)),
                "{kind}/{dark}: the editor surface was faded before the backdrop"
            );
            let scrims: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Rect(r)
                        if r.rect == ctx.content_rect()
                            && r.fill.r() == 0
                            && r.fill.g() == 0
                            && r.fill.b() == 0
                            && r.fill.a() > 0 =>
                    {
                        Some(r.fill.a())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(
                scrims,
                [if dark { 48 } else { 80 }],
                "{kind}/{dark}: backdrop mismatch"
            );
        }
    }
}

#[test]
fn palette_and_about_modals_block_background_clicks_without_disabling_editor() {
    for kind in ["palette", "about"] {
        let (ctx, mut app, _) = modal_scene(kind, true);
        let before = app.session.doc.clone();
        discard_frame(
            &mut app,
            &ctx,
            Vec2::new(1180., 840.),
            1.,
            click(Pos2::new(180., 48.)),
        );
        assert!(!app.new_dialog, "{kind}: background New was activated");
        assert_eq!(app.session.doc, before);
        discard_frame(
            &mut app,
            &ctx,
            Vec2::new(1180., 840.),
            1.,
            click(Pos2::new(400., 600.)),
        );
        assert_eq!(app.session.doc, before, "{kind}: background canvas changed");
    }
}

#[test]
fn nested_dialogs_dim_the_parent_once_and_restore_it_on_close() {
    let (ctx, mut app, _) = modal_scene("about", true);
    app.help = true;
    let mut output = frame(&mut app, &ctx, Vec2::new(1180., 840.), 1., vec![]);
    for _ in 0..4 {
        output.textures_delta.clear();
        output = frame(&mut app, &ctx, Vec2::new(1180., 840.), 1., vec![]);
    }
    output.textures_delta.clear();
    let index = |title: &str| {
        output
            .shapes
            .iter()
            .rposition(|s| {
                matches!(&s.shape,
        egui::Shape::Text(t) if t.galley.text()==title)
            })
            .unwrap()
    };
    let scrims: Vec<_> = output
        .shapes
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match &s.shape {
            egui::Shape::Rect(r)
                if r.rect == ctx.content_rect() && r.fill == Color32::from_black_alpha(48) =>
            {
                Some(i)
            }
            _ => None,
        })
        .collect();
    assert_eq!(scrims.len(), 1);
    assert!(index("About PixelCraft") < scrims[0]);
    assert!(scrims[0] < index("Help"));
    assert_eq!(
        ctx.memory(|m| m.top_modal_layer()),
        Some(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new(("editor-dialog", "Help"))
        ))
    );
    app.help = false;
    for _ in 0..3 {
        discard_frame(&mut app, &ctx, Vec2::new(1180., 840.), 1., vec![]);
    }
    assert!(app.about);
    assert_eq!(
        ctx.memory(|m| m.top_modal_layer()),
        Some(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new(Some("About PixelCraft"))
        ))
    );
    app.about = false;
    for _ in 0..3 {
        discard_frame(&mut app, &ctx, Vec2::new(1180., 840.), 1., vec![]);
    }
    assert!(ctx.memory(|m| m.top_modal_layer()).is_none());
    discard_frame(
        &mut app,
        &ctx,
        Vec2::new(1180., 840.),
        1.,
        click(Pos2::new(180., 48.)),
    );
    assert!(
        app.new_dialog,
        "background must become interactive after the last dialog closes"
    );
}

#[test]
fn active_dialog_popup_stays_above_its_scrim_and_accepts_selection() {
    let ctx = egui::Context::default();
    PixelCraft::apply_theme(&ctx, true);
    let mut chosen = 0;
    // Each pass uses the real Window, ComboBox popup and egui hit-testing.
    fn draw(ctx: &egui::Context, chosen: &mut usize, events: Vec<egui::Event>) -> (Rect, Rect) {
        let mut combo = Rect::NOTHING;
        let mut option = Rect::NOTHING;
        let mut raw = input(Vec2::new(800., 600.), 1., events);
        raw.time = Some(ctx.cumulative_frame_nr() as f64 * 0.1);
        let mut output = ctx.run_ui(raw, |_ui| {
            dialog_presentation::begin(ctx);
            dialog_presentation::window(ctx, "Popup parent").show(ctx, |ui| {
                combo = egui::ComboBox::from_id_salt("theme-popup-test")
                    .selected_text("Choose")
                    .show_ui(ui, |ui| {
                        ui.selectable_value(chosen, 0, "First");
                        option = ui.selectable_value(chosen, 1, "Second").rect;
                    })
                    .response
                    .rect;
            });
            dialog_presentation::finish(ctx);
        });
        output.textures_delta.clear();
        (combo, option)
    }
    for _ in 0..3 {
        draw(&ctx, &mut chosen, vec![]);
    }
    let (combo, _) = draw(&ctx, &mut chosen, vec![]);
    draw(&ctx, &mut chosen, click(combo.center()));
    let mut target = Rect::NOTHING;
    for _ in 0..4 {
        target = draw(&ctx, &mut chosen, vec![]).1;
    }
    assert!(target.is_positive(), "popup must remain open");
    draw(&ctx, &mut chosen, click(target.center()));
    assert_eq!(
        chosen, 1,
        "popup selection was blocked by its parent dialog"
    );
}

#[test]
fn newly_opened_dialogs_block_the_first_background_click() {
    for kind in ["new", "settings", "palette", "about"] {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        for _ in 0..4 {
            discard_frame(&mut app, &ctx, Vec2::new(1180., 840.), 1., vec![]);
        }
        match kind {
            "new" => app.new_dialog = true,
            "settings" => app.settings_open = true,
            "palette" => app.open_palette_editor(),
            "about" => app.about = true,
            _ => unreachable!(),
        }
        // New on the root toolbar must not open behind an existing dialog,
        // including its very first pass (before the new backdrop has hit-test history).
        if kind != "new" {
            discard_frame(
                &mut app,
                &ctx,
                Vec2::new(1180., 840.),
                1.,
                click(Pos2::new(180., 48.)),
            );
            assert!(
                !app.new_dialog,
                "{kind}: first-frame click reached root New"
            );
        }
    }
}

#[test]
fn studio_modals_block_application_shortcuts_without_text_focus() {
    for action in ["resizecanvas", "spritesize", "convert-tilemap"] {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        for _ in 0..4 {
            discard_frame(&mut app, &ctx, Vec2::new(1180., 840.), 1., vec![]);
        }
        app.action(action);
        assert!(app.dialog_open(), "{action}: missing modal guard");
        for _ in 0..3 {
            discard_frame(&mut app, &ctx, Vec2::new(1180., 840.), 1., vec![]);
        }
        // Remove incidental text-field focus: application shortcuts must be
        // blocked by the dialog itself, not only by its focused widget.
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        let modifiers = egui::Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        discard_frame(
            &mut app,
            &ctx,
            Vec2::new(1180., 840.),
            1.,
            vec![egui::Event::Key {
                key: Key::N,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
        );
        assert!(!app.new_dialog, "{action}: Ctrl+N reached the editor");
    }
}

#[test]
fn opening_a_modal_releases_focused_root_controls() {
    let ctx = egui::Context::default();
    let mut app = PixelCraft::with_context(&ctx, None);
    let size = Vec2::new(1180., 840.);
    for _ in 0..4 {
        discard_frame(&mut app, &ctx, size, 1., vec![]);
    }
    let mut focused_new = false;
    for _ in 0..80 {
        discard_frame(&mut app, &ctx, size, 1., vec![key_event(Key::Tab)]);
        if ctx
            .memory(|m| m.focused())
            .and_then(|id| ctx.read_response(id))
            .is_some_and(|r| r.rect.contains(Pos2::new(180., 48.)))
        {
            focused_new = true;
            break;
        }
    }
    assert!(focused_new, "New must be keyboard-reachable in the editor");
    app.open_palette_editor();
    discard_frame(&mut app, &ctx, size, 1., vec![key_event(Key::Enter)]);
    assert!(
        !app.new_dialog,
        "focused root New accepted Enter behind the palette"
    );
    for _ in 0..3 {
        discard_frame(&mut app, &ctx, size, 1., vec![]);
    }
    discard_frame(&mut app, &ctx, size, 1., vec![key_event(Key::Escape)]);
    assert!(
        app.palette_editor.is_none(),
        "Escape must dismiss the active palette"
    );
    for _ in 0..3 {
        discard_frame(&mut app, &ctx, size, 1., vec![]);
    }
    discard_frame(&mut app, &ctx, size, 1., vec![key_event(Key::Tab)]);
    assert!(
        ctx.memory(|m| m.focused())
            .and_then(|id| ctx.read_response(id))
            .is_some_and(|r| r.enabled())
    );
}

#[test]
fn floating_companions_and_disabled_controls_stay_below_the_scrim() {
    let ctx = egui::Context::default();
    PixelCraft::apply_theme(&ctx, true);
    let mut clicked = false;
    let mut target = Rect::NOTHING;
    for pass in 0..5 {
        let events = if pass == 4 {
            click(target.center())
        } else {
            vec![]
        };
        let mut raw = input(Vec2::new(1180., 840.), 1., events);
        raw.time = Some(ctx.cumulative_frame_nr() as f64 * 0.1);
        let mut output = ctx.run_ui(raw, |ui| {
            dialog_presentation::begin(&ctx);
            for enabled in [true, false] {
                ui.add_enabled_ui(enabled, |ui| {
                    let rect = ui
                        .allocate_exact_size(Vec2::splat(20.), egui::Sense::hover())
                        .0;
                    ui.painter().rect_filled(rect, 0., Color32::RED);
                });
            }
            egui::Window::new("Floating reference")
                .default_pos(Pos2::new(30., 120.))
                .show(&ctx, |ui| {
                    let response = ui.button("Reference action");
                    target = response.rect;
                    clicked |= response.clicked();
                });
            fluent::modal_dialog(&ctx, "Active dialog", |ui| {
                ui.label("Content");
                false
            });
            dialog_presentation::finish(&ctx);
        });
        let marker_alpha: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill.r() > 0 && r.fill.g() == 0 && r.fill.b() == 0 => {
                    Some(r.fill.a())
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            marker_alpha,
            [255, 128],
            "genuine disabled rendering must remain distinct"
        );
        let reference_title = output.shapes.iter().position(|s| {
            matches!(&s.shape,
            egui::Shape::Text(t) if t.galley.text() == "Floating reference")
        });
        if pass >= 2 {
            let scrim = output.shapes.iter().position(|s| matches!(&s.shape,
                egui::Shape::Rect(r) if r.rect == ctx.content_rect() && r.fill == Color32::from_black_alpha(48))).unwrap();
            assert!(
                reference_title.unwrap() < scrim,
                "companion must be dimmed with editor"
            );
        }
        output.textures_delta.clear();
    }
    assert!(
        !clicked,
        "floating companion accepted a click behind the dialog"
    );
}
