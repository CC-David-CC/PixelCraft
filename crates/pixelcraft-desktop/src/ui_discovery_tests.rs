//! Render real widget trees at physical desktop sizes and synthetic native DPI.
use super::*;

fn collect_textures(
    output: &egui::FullOutput,
    textures: &mut BTreeMap<u64, egui::ColorImage>,
    nearest: &mut std::collections::BTreeSet<u64>,
) {
    for (id, deltas) in &output.textures_delta.set {
        let egui::TextureId::Managed(id) = id else {
            continue;
        };
        for delta in deltas {
            if delta.options.magnification == egui::TextureFilter::Nearest {
                nearest.insert(*id);
            } else {
                nearest.remove(id);
            }
            let egui::ImageData::Color(image) = &delta.image;
            if let Some([x, y]) = delta.pos {
                let target = textures.get_mut(id).unwrap();
                for row in 0..image.size[1] {
                    let destination = (y + row) * target.size[0] + x;
                    let source = row * image.size[0];
                    target.pixels[destination..destination + image.size[0]]
                        .copy_from_slice(&image.pixels[source..source + image.size[0]]);
                }
            } else {
                textures.insert(*id, (**image).clone());
            }
        }
    }
}

#[test]
fn discovery_dialogs_follow_desktop_size_and_dpi() {
    let directory = std::env::var_os("PIXELCRAFT_DISCOVERY_REVIEW_DIR").map(PathBuf::from);
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
    }
    for physical in [Vec2::new(1366., 768.), Vec2::new(1920., 1080.)] {
        for dpi in [1., 1.25, 1.5, 2.] {
            for dark in [false, true] {
                let ctx = egui::Context::default();
                let mut app = PixelCraft::with_context(&ctx, Some(PathBuf::from("unused.png")));
                app.set_theme_preference(
                    &ctx,
                    if dark {
                        egui::ThemePreference::Dark
                    } else {
                        egui::ThemePreference::Light
                    },
                );
                app.open_settings_destination("settings-recovery");
                let logical = physical / dpi;
                let mut textures = BTreeMap::new();
                let mut nearest = std::collections::BTreeSet::new();
                for step in 0..6 {
                    let mut output = frame(&mut app, &ctx, logical, dpi, vec![]);
                    collect_textures(&output, &mut textures, &mut nearest);
                    if step == 5 {
                        let bounds = Rect::from_min_size(Pos2::ZERO, logical);
                        for id in [
                            egui::Id::new("settings-done"),
                            egui::Id::new("settings-scale-recovery"),
                            egui::Id::new(("dialog-close", "Settings")),
                        ] {
                            let rect = ctx.data(|data| data.get_temp::<Rect>(id)).unwrap();
                            assert!(
                                bounds.contains_rect(rect),
                                "{id:?} clipped at {physical:?}/{dpi}: {rect:?}"
                            );
                        }
                        assert!(app.power.bridge.is_none());
                        assert_eq!(output.pixels_per_point, dpi);
                        if let Some(directory) = &directory {
                            let meshes = ctx.tessellate(std::mem::take(&mut output.shapes), dpi);
                            let pixels = rasterize(&meshes, &textures, &nearest, logical, dpi);
                            image::save_buffer(
                                directory.join(format!(
                                    "settings-{}x{}-{dpi}-{}.png",
                                    physical.x,
                                    physical.y,
                                    if dark { "dark" } else { "light" }
                                )),
                                &pixels,
                                physical.x as u32,
                                physical.y as u32,
                                image::ColorType::Rgba8,
                            )
                            .unwrap();
                        }
                    }
                    output.textures_delta.clear();
                }
            }
        }
    }
}

#[test]
fn focused_destinations_render_at_full_hd_and_small_logical_viewports() {
    let directory = std::env::var_os("PIXELCRAFT_DISCOVERY_REVIEW_DIR").map(PathBuf::from);
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
    }
    for (action, title) in [
        ("settings-appearance", "Settings"),
        ("settings-animation", "Settings"),
        ("settings-color", "Settings"),
        ("palette-tools", "Palette tools"),
        ("brushes", "Brushes and selection"),
        ("references", "Reference images"),
        ("import-grid", "Import sprite sheet"),
        ("batch-tags", "Export animation tags"),
        ("atlas", "Export multi-file atlas"),
        ("assistants", "Assistant access"),
        ("layer-properties", "Layer properties"),
        ("frame-properties", "Frame and animation properties"),
    ] {
        for (physical, dpi) in [(Vec2::new(1920., 1080.), 1.), (Vec2::new(1366., 768.), 2.)] {
            for dark in [false, true] {
                let ctx = egui::Context::default();
                let mut app = PixelCraft::with_context(&ctx, Some(PathBuf::from("review.png")));
                app.set_theme_preference(
                    &ctx,
                    if dark {
                        egui::ThemePreference::Dark
                    } else {
                        egui::ThemePreference::Light
                    },
                );
                app.action(action);
                let logical = physical / dpi;
                let mut textures = BTreeMap::new();
                let mut nearest = std::collections::BTreeSet::new();
                for step in 0..6 {
                    let mut output = frame(&mut app, &ctx, logical, dpi, vec![]);
                    collect_textures(&output, &mut textures, &mut nearest);
                    if step == 5 {
                        let close = ctx
                            .data(|data| {
                                data.get_temp::<Rect>(egui::Id::new(("dialog-close", title)))
                            })
                            .unwrap_or_else(|| panic!("{action} did not open {title}"));
                        assert!(
                            Rect::from_min_size(Pos2::ZERO, logical).contains_rect(close),
                            "{action} close clipped at {logical:?}: {close:?}"
                        );
                        assert!(app.power.bridge.is_none());
                        if let Some(directory) = &directory {
                            let meshes = ctx.tessellate(std::mem::take(&mut output.shapes), dpi);
                            let pixels = rasterize(&meshes, &textures, &nearest, logical, dpi);
                            image::save_buffer(
                                directory.join(format!(
                                    "{action}-{}x{}-{dpi}-{}.png",
                                    physical.x,
                                    physical.y,
                                    if dark { "dark" } else { "light" }
                                )),
                                &pixels,
                                physical.x as u32,
                                physical.y as u32,
                                image::ColorType::Rgba8,
                            )
                            .unwrap();
                        }
                    }
                    output.textures_delta.clear();
                }
            }
        }
    }
}

#[test]
fn resizing_and_monitor_dpi_transitions_keep_settings_and_scale_recovery_usable() {
    let ctx = egui::Context::default();
    let mut app = PixelCraft::with_context(&ctx, Some(PathBuf::from("unused-dpi-transition.png")));
    app.open_settings_destination("settings-recovery");
    let document = app.doc.clone();
    for (physical, dpi) in [
        (Vec2::new(1920., 1080.), 1.),
        (Vec2::new(1366., 768.), 1.25),
        (Vec2::new(1920., 1080.), 1.5),
        (Vec2::new(1366., 768.), 2.),
        (Vec2::new(1366., 768.), 1.),
    ] {
        let logical = physical / dpi;
        for _ in 0..4 {
            let mut output = frame(&mut app, &ctx, logical, dpi, vec![]);
            output.textures_delta.clear();
        }
        for id in ["settings-done", "settings-scale-recovery"] {
            let rect = ctx
                .data(|data| data.get_temp::<Rect>(egui::Id::new(id)))
                .unwrap();
            assert!(
                ctx.content_rect().contains_rect(rect),
                "{id} stranded after resize/DPI {physical:?}/{dpi}: {rect:?}"
            );
        }
    }
    ctx.set_zoom_factor(3.);
    let logical = Vec2::new(683., 384.);
    for _ in 0..3 {
        let mut output = frame(&mut app, &ctx, logical, 2., vec![]);
        output.textures_delta.clear();
    }
    let modifiers = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
    let mut output = frame(
        &mut app,
        &ctx,
        logical,
        2.,
        vec![
            egui::Event::ModifiersChanged(modifiers),
            egui::Event::Key {
                key: Key::Num0,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            },
        ],
    );
    output.textures_delta.clear();
    for _ in 0..3 {
        let mut output = frame(&mut app, &ctx, logical, 2., vec![]);
        output.textures_delta.clear();
    }
    assert_eq!(ctx.zoom_factor(), 1.);
    let done = ctx
        .data(|data| data.get_temp::<Rect>(egui::Id::new("settings-done")))
        .unwrap();
    assert!(ctx.content_rect().contains_rect(done));
    assert_eq!(app.doc, document);
    assert!(app.undo.is_empty());
    assert!(app.power.bridge.is_none());
}

#[test]
fn actual_recovery_checkbox_edit_survives_editor_preference_reload() {
    let root = std::env::temp_dir().join(format!(
        "pixelcraft-settings-ui-reload-{}",
        std::process::id()
    ));
    let path = root.join("workflow.json");
    let ctx = egui::Context::default();
    let mut app =
        PixelCraft::with_context(&ctx, Some(PathBuf::from("unused-preference-reload.png")));
    app.restore_workflow_preferences(path.clone());
    app.open_settings_destination("settings-recovery");
    let before = app.doc.clone();
    let size = Vec2::new(1180., 840.);
    for _ in 0..4 {
        let mut output = frame(&mut app, &ctx, size, 1., vec![]);
        output.textures_delta.clear();
    }
    let checkbox = ctx
        .data(|data| data.get_temp::<Rect>(egui::Id::new("settings-recovery")))
        .unwrap();
    let mut output = frame(&mut app, &ctx, size, 1., click(checkbox.center()));
    output.textures_delta.clear();
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["autosave"], false);
    assert_eq!(saved["last_settings_page"], "files");
    assert_eq!(app.doc, before);
    assert!(app.undo.is_empty());
    assert!(app.power.bridge.is_none());
    let ctx = egui::Context::default();
    let mut restored =
        PixelCraft::with_context(&ctx, Some(PathBuf::from("unused-restored-settings.png")));
    restored.restore_workflow_preferences(path.clone());
    restored.action("settings");
    for _ in 0..4 {
        let mut output = frame(&mut restored, &ctx, size, 1., vec![]);
        output.textures_delta.clear();
    }
    assert!(
        ctx.data(|data| data.get_temp::<Rect>(egui::Id::new("settings-recovery")))
            .is_some(),
        "restored last category did not render its recovery control"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn palette_views_render_with_bounded_painting_picker_and_visible_preview() {
    let directory = std::env::var_os("PIXELCRAFT_DISCOVERY_REVIEW_DIR").map(PathBuf::from);
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
    }
    for (size, dpi) in [(Vec2::new(1000., 760.), 1.), (Vec2::new(683., 384.), 1.25)] {
        for modal in [false, true] {
            if !modal && size.y < 500. {
                continue;
            }
            let ctx = egui::Context::default();
            let mut app = PixelCraft::with_context(&ctx, None);
            let mut doc = Document::new(16, 16);
            let colors = vec![
                [235, 82, 65, 255],
                [246, 163, 61, 255],
                [250, 220, 110, 255],
                [72, 163, 115, 255],
                [67, 133, 190, 255],
                [140, 101, 179, 255],
            ];
            doc.import_palette(colors.clone()).unwrap();
            doc.palette_layout = vec![
                Some([0, 0]),
                Some([1, 0]),
                Some([2, 0]),
                Some([0, 1]),
                Some([1, 1]),
                Some([0, 2]),
            ];
            for y in 0..16 {
                for x in 0..16 {
                    doc.set_pixel(0, 0, y * 16 + x, colors[(x / 4 + y / 4) % 6]);
                }
            }
            app.open_document(doc, None);
            if modal {
                app.open_palette_editor();
            }
            let mut textures = BTreeMap::new();
            let mut nearest = std::collections::BTreeSet::new();
            let mut clicked_heading = modal;
            let mut clicked_spatial = false;
            let mut pending = vec![];
            for step in 0..16 {
                let mut out = frame(&mut app, &ctx, size, dpi, std::mem::take(&mut pending));
                collect_textures(&out, &mut textures, &mut nearest);
                if step > 2 {
                    let target = if !clicked_heading {
                        "Document palette"
                    } else if !clicked_spatial {
                        if modal { "Board" } else { "Spatial" }
                    } else {
                        ""
                    };
                    if !target.is_empty()
                        && let Some(pos) = out.shapes.iter().find_map(|shape| match &shape.shape {
                            egui::Shape::Text(text) if text.galley.text() == target => {
                                Some(text.visual_bounding_rect().center())
                            }
                            _ => None,
                        })
                    {
                        pending = click(pos);
                        if !clicked_heading {
                            clicked_heading = true;
                        } else {
                            clicked_spatial = true;
                        }
                    }
                }
                if step == 15 {
                    assert!(clicked_spatial, "spatial control must be reachable");
                    if modal {
                        let close = ctx
                            .data(|d| d.get_temp::<Rect>(egui::Id::new("palette-editor-cancel")))
                            .unwrap();
                        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(close));
                    }
                    if let Some(directory) = &directory {
                        let meshes = ctx.tessellate(std::mem::take(&mut out.shapes), dpi);
                        let pixels = rasterize(&meshes, &textures, &nearest, size, dpi);
                        image::save_buffer(
                            directory.join(format!(
                                "palette-{}-{}x{}-{dpi}.png",
                                if modal { "editor" } else { "painting" },
                                size.x,
                                size.y
                            )),
                            &pixels,
                            (size.x * dpi) as u32,
                            (size.y * dpi) as u32,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    }
                }
                out.textures_delta.clear();
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

#[test]
fn full_palette_editor_fits_all_colors_and_keeps_footer_visible() {
    let directory = std::env::var_os("PIXELCRAFT_DISCOVERY_REVIEW_DIR").map(PathBuf::from);
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
    }
    for (size, dpi, dark) in [
        (Vec2::new(1000., 760.), 1., false),
        (Vec2::new(683., 384.), 1.25, false),
        (Vec2::new(910., 512.), 1.5, false),
        (Vec2::new(1000., 760.), 1., true),
        (Vec2::new(683., 384.), 1.25, true),
        (Vec2::new(910., 512.), 1.5, true),
    ] {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        app.set_theme_preference(
            &ctx,
            if dark {
                egui::ThemePreference::Dark
            } else {
                egui::ThemePreference::Light
            },
        );
        let mut doc = Document::new(16, 16);
        let colors: Vec<_> = (0..256)
            .map(|slot| [(slot % 16 * 17) as u8, (slot / 16 * 17) as u8, 128, 255])
            .collect();
        doc.import_palette(colors.clone()).unwrap();
        doc.palette_layout.clear();
        if dark && size.x == 1000. {
            doc.palette_names = vec![String::new(); 256];
            doc.palette_names[0] = "Moonlit foliage 水辺 ".repeat(30);
        }
        for (slot, color) in colors.into_iter().enumerate() {
            doc.set_pixel(0, 0, slot, color);
        }
        app.open_document(doc, None);
        let original = app.session.doc.clone();
        app.open_palette_editor();
        let mut textures = BTreeMap::new();
        let mut nearest = std::collections::BTreeSet::new();
        let mut pending = vec![];
        for step in 0..40 {
            let mut out = frame(&mut app, &ctx, size, dpi, std::mem::take(&mut pending));
            collect_textures(&out, &mut textures, &mut nearest);
            if step == 20 {
                let grid = out
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == "Grid" => {
                            Some(text.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
                    .expect("Grid view switch must be reachable");
                pending = click(grid);
            }
            if step == 19 || step == 39 {
                let screen = Rect::from_min_size(Pos2::ZERO, size);
                let board = ctx
                    .data(|data| data.get_temp::<Rect>(egui::Id::new("palette-editor-board")))
                    .expect("fitted board must be present");
                assert!(
                    screen.contains_rect(board),
                    "board clipped at {size:?}/{dpi}: {board:?}"
                );
                let hexes = out.shapes.iter().filter(|shape| matches!(&shape.shape,
                    egui::Shape::Path(path) if path.points.len() == 6 && path.points.iter().all(|&point| board.contains(point)))).count();
                assert_eq!(
                    hexes,
                    if step == 19 { 256 } else { 0 },
                    "view switch must change the rendered swatches"
                );
                for slot in 0usize..256 {
                    let rect = ctx
                        .data(|data| {
                            data.get_temp::<Rect>(egui::Id::new(("palette-editor-slot", slot)))
                        })
                        .unwrap_or_else(|| panic!("missing color {slot}"));
                    assert!(
                        board.contains_rect(rect),
                        "color {slot} clipped at {size:?}/{dpi}: {rect:?} outside {board:?}"
                    );
                }
                for control in ["apply", "cancel", "reset"] {
                    let rect = ctx
                        .data(|data| {
                            data.get_temp::<Rect>(egui::Id::new(format!(
                                "palette-editor-{control}"
                            )))
                        })
                        .unwrap_or_else(|| panic!("missing {control}"));
                    assert!(
                        screen.contains_rect(rect),
                        "{control} clipped at {size:?}/{dpi}: {rect:?}"
                    );
                    assert!(!board.intersects(rect), "board overlaps {control}");
                }
                assert_eq!(
                    app.session.doc.clone(),
                    original,
                    "opening and rendering must not change the document"
                );
                if let Some(directory) = &directory {
                    let meshes = ctx.tessellate(std::mem::take(&mut out.shapes), dpi);
                    let pixels = rasterize(&meshes, &textures, &nearest, size, dpi);
                    image::save_buffer(
                        directory.join(format!(
                            "palette-256-{}-{}x{}-{dpi}-{}.png",
                            if step == 19 { "board" } else { "grid" },
                            size.x,
                            size.y,
                            if dark { "dark" } else { "light" }
                        )),
                        &pixels,
                        (size.x * dpi) as u32,
                        (size.y * dpi) as u32,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                }
            }
            out.textures_delta.clear();
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn palette_editor_remains_reachable_after_viewport_shrinks() {
    let ctx = egui::Context::default();
    let mut app = PixelCraft::with_context(&ctx, None);
    app.open_palette_editor();
    for size in [
        Vec2::new(1200., 800.),
        Vec2::new(600., 360.),
        Vec2::new(1000., 700.),
    ] {
        for _ in 0..8 {
            let mut output = frame(&mut app, &ctx, size, 1., vec![]);
            output.textures_delta.clear();
        }
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        for key in [
            "palette-editor-board",
            "palette-editor-apply",
            "palette-editor-cancel",
            "palette-editor-reset",
        ] {
            let rect = ctx
                .data(|data| data.get_temp::<Rect>(egui::Id::new(key)))
                .unwrap_or_else(|| panic!("missing {key}"));
            assert!(
                screen.contains_rect(rect),
                "{key} unreachable after resize to {size:?}: {rect:?}"
            );
        }
        assert!(app.palette_editor.is_some());
        assert!(app.session.undo.is_empty());
    }
}

#[test]
fn palette_editor_does_not_grow_while_idle_after_opening() {
    let ctx = egui::Context::default();
    let mut app = PixelCraft::with_context(&ctx, None);
    app.open_palette_editor();
    let size = Vec2::new(1600., 1200.);
    let mut opening = None;
    for step in 0..24 {
        let mut output = frame(&mut app, &ctx, size, 1., vec![]);
        output.textures_delta.clear();
        let bounds = ctx
            .data(|data| data.get_temp::<Rect>(egui::Id::new("palette-editor-board")))
            .unwrap();
        if step == 2 {
            opening = Some(bounds);
        } else if step > 2 {
            let initial = opening.unwrap();
            assert!(
                (bounds.height() - initial.height()).abs() <= 1.,
                "idle dialog grew between frame 2 and {step}: {initial:?} -> {bounds:?}"
            );
        }
    }
}
