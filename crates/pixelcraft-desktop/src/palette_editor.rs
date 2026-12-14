//! Palette workflow UI. Previews never enter committed document/Undo state.
mod board;

use super::*;
use board::{BoardView, compact_cells, effective_cells, has_authored_layout, palette_board};
use pixelcraft_automation::palette_draft::{PaletteDraft, PalettePreview};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

enum PaletteProposal {
    Swap(usize, usize, bool),
    Move(usize, [i16; 2]),
    Arrange(usize),
    Compact,
}

struct PaletteWorker {
    request: PaletteDraft,
    result: mpsc::Receiver<Result<(PalettePreview, egui::ColorImage), String>>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for PaletteWorker {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

pub(super) struct PaletteEditor {
    source: Arc<Document>,
    generation: u64,
    pub(super) rgb: [i16; 3],
    hsl: [f32; 3],
    use_hsl: bool,
    recolor: bool,
    selected: Vec<usize>,
    // Structural edits are replayed before the one live adjustment from the controls.
    accepted: PaletteDraft,
    pending: Option<PaletteDraft>,
    preview: Option<PalettePreview>,
    texture: Option<egui::TextureHandle>,
    worker: Option<PaletteWorker>,
    notice: Option<String>,
    dirty: bool,
    error: Option<String>,
    board: bool,
    anchor: usize,
    cell: [i16; 2],
    confirm_arrange: bool,
    viewport: BoardView,
}

impl PaletteEditor {
    fn view(&self) -> &Document {
        self.preview
            .as_ref()
            .map_or(self.source.as_ref(), |preview| &preview.document)
    }

    fn adjustment_command(&self) -> Option<Value> {
        if self.selected.is_empty() {
            return None;
        }
        let (space, delta) = if self.use_hsl {
            (
                "hsl",
                json!([self.hsl[0], self.hsl[1] / 100., self.hsl[2] / 100.]),
            )
        } else {
            ("rgb", json!(self.rgb))
        };
        Some(json!({
            "op": "palette-adjust",
            "slots": self.selected,
            "space": space,
            "delta": delta,
            "recolor": self.recolor,
        }))
    }

    fn structural_draft(&self) -> &PaletteDraft {
        self.pending.as_ref().unwrap_or(&self.accepted)
    }

    fn matches_request(&self, request: &PaletteDraft) -> bool {
        request
            .commands()
            .strip_prefix(self.structural_draft().commands())
            .is_some_and(|suffix| suffix == self.adjustment_command().as_slice())
    }

    fn current_preview(&self) -> Option<&PalettePreview> {
        self.preview.as_ref().filter(|preview| {
            !self.dirty
                && self.worker.is_none()
                && self.pending.is_none()
                && self.matches_request(&preview.draft)
        })
    }

    fn propose(&mut self, proposal: PaletteProposal) -> Result<(), String> {
        let preview = self
            .current_preview()
            .ok_or("Wait for the current palette preview")?;

        let doc = &preview.document;
        let mut commands = self.accepted.commands().to_vec();
        let mut prepend_displayed_layout = false;
        let command = match proposal {
            PaletteProposal::Swap(first, second, preserve_artwork) => {
                prepend_displayed_layout =
                    preserve_artwork && first != second && !has_authored_layout(doc);
                json!({
                    "op": "palette-swap",
                    "first": first,
                    "second": second,
                    "preserve_artwork": preserve_artwork,
                })
            }
            PaletteProposal::Move(slot, cell) => {
                let mut cells = effective_cells(doc);
                if cells[slot] == cell {
                    return Ok(());
                }
                cells[slot] = cell;
                json!({"op": "palette-layout", "cells": cells})
            }
            PaletteProposal::Arrange(anchor) => {
                prepend_displayed_layout = !has_authored_layout(doc);
                json!({"op": "palette-arrange", "anchor": anchor})
            }
            PaletteProposal::Compact => {
                let cells = compact_cells(doc.palette.len());
                if cells == effective_cells(doc) {
                    return Ok(());
                }
                json!({"op": "palette-layout", "cells": cells})
            }
        };
        if prepend_displayed_layout {
            commands.push(json!({"op": "palette-layout", "cells": effective_cells(doc)}));
        }
        // A new layout can replace a preceding layout, but a swap or arrangement reads it.
        if command["op"] == "palette-layout"
            && commands
                .last()
                .is_some_and(|last| last["op"] == "palette-layout")
        {
            commands.pop();
        }
        commands.push(command);
        let draft = PaletteDraft::new(&commands)?;
        self.pending = Some(draft);
        self.notice = None;
        self.dirty = true;
        Ok(())
    }

    fn controls_changed(&mut self) {
        if let Some(worker) = &self.worker {
            worker.cancelled.store(true, Ordering::Relaxed);
        }
        self.dirty = true;
    }

    fn preview_failed(&mut self, error: String) {
        if self.pending.take().is_some() {
            self.notice = Some(error);
        } else {
            self.error = Some(error);
        }
    }

    fn poll_preview(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.worker else {
            return;
        };
        let result = match worker.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Disconnected) => Err("Palette preview worker stopped".into()),
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
        };
        let worker = self.worker.take().unwrap();
        if self.dirty || !self.matches_request(&worker.request) {
            self.dirty = true;
            return;
        }
        match result {
            Ok((preview, image)) if preview.draft == worker.request => {
                if let Some(proposal) = self.pending.take() {
                    if let Some(source_slot) = self.preview.as_ref().and_then(|previous| {
                        previous
                            .slot_map
                            .iter()
                            .position(|&slot| slot == self.anchor)
                    }) {
                        self.anchor = preview.slot_map[source_slot];
                    }
                    self.accepted = proposal;
                    self.cell = effective_cells(&preview.document)[self.anchor];
                }
                self.texture = Some(ctx.load_texture(
                    "palette-batch-preview",
                    image,
                    egui::TextureOptions::NEAREST,
                ));
                self.preview = Some(preview);
                self.error = None;
            }
            Ok(_) => self.dirty = true,
            Err(error) => self.preview_failed(error),
        }
    }

    fn start_preview(&mut self, ctx: &egui::Context, frame: usize, display: Arc<Vec<u8>>) {
        self.dirty = false;
        self.error = None;
        let structural = self.structural_draft();
        let request = if let Some(adjustment) = self.adjustment_command() {
            match structural.with_command(adjustment) {
                Ok(draft) => draft,
                Err(error) => {
                    self.preview_failed(error);
                    return;
                }
            }
        } else {
            structural.clone()
        };
        let (tx, rx) = mpsc::channel();
        let max_side = ctx.input(|i| i.max_texture_side);
        let source = Arc::clone(&self.source);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let worker_request = request.clone();
        std::thread::spawn(move || {
            let stopped = || worker_cancelled.load(Ordering::Relaxed);
            let result = worker_request
                .preview_until(&source, &stopped)
                .and_then(|preview| {
                    bounded_palette_image(&preview.document, frame, max_side, &display, stopped)
                        .map(|image| (preview, image))
                });
            let _ = tx.send(result);
        });
        self.worker = Some(PaletteWorker {
            request,
            result: rx,
            cancelled,
        });
        ctx.request_repaint();
    }
}
impl PixelCraft {
    pub(super) fn open_palette_editor(&mut self) {
        self.playing = false;
        let anchor = self.palette_index.min(self.session.doc.palette.len() - 1);
        let selected = if self.picked_swatches().is_empty() {
            vec![anchor]
        } else {
            self.picked_swatches().to_vec()
        };
        self.palette_editor = Some(PaletteEditor {
            source: Arc::new(self.session.doc.clone()),
            generation: self.power.bridge_generation,
            rgb: [0; 3],
            hsl: [0.; 3],
            use_hsl: false,
            recolor: false,
            selected,
            accepted: PaletteDraft::default(),
            pending: None,
            preview: None,
            texture: None,
            worker: None,
            notice: None,
            dirty: true,
            error: None,
            board: true,
            anchor,
            cell: effective_cells(&self.session.doc)[anchor],
            confirm_arrange: false,
            viewport: BoardView::default(),
        });
    }
    pub(super) fn apply_palette_editor(&mut self) -> Result<(), String> {
        let editor = self
            .palette_editor
            .take()
            .ok_or("Palette editor is closed")?;
        if editor.generation != self.power.bridge_generation
            || editor.source.as_ref() != &self.session.doc
        {
            return Err("Sprite changed; reopen the palette editor".into());
        }
        if editor.current_preview().is_none() {
            self.palette_editor = Some(editor);
            return Err("Wait for the current palette preview".into());
        }
        let PalettePreview {
            document: next,
            slot_map,
            ..
        } = editor.preview.unwrap();
        if next != self.session.doc {
            let frame = self.session.frame;
            let primary_tracked =
                editor.source.palette_for(frame).get(self.palette_index) == Some(&self.fg);
            let secondary_tracked = self
                .secondary_palette_index
                .is_some_and(|slot| editor.source.palette_for(frame).get(slot) == Some(&self.bg));
            self.remember_action("Edit palette");
            self.session.doc = next;
            self.palette_index = slot_map
                .get(self.palette_index)
                .copied()
                .unwrap_or(self.palette_index);
            self.secondary_palette_index = self
                .secondary_palette_index
                .map(|slot| slot_map.get(slot).copied().unwrap_or(slot));
            if primary_tracked {
                self.fg = self
                    .session
                    .doc
                    .palette_for(frame)
                    .get(self.palette_index)
                    .copied()
                    .unwrap_or(self.fg);
            }
            if secondary_tracked && let Some(slot) = self.secondary_palette_index {
                self.bg = self
                    .session
                    .doc
                    .palette_for(frame)
                    .get(slot)
                    .copied()
                    .unwrap_or(self.bg);
            }
        }
        self.status = "Palette updated".into();
        Ok(())
    }
    pub(super) fn palette_edit_texture(&self) -> Option<&egui::TextureHandle> {
        self.palette_editor
            .as_ref()
            .filter(|e| {
                e.generation == self.power.bridge_generation && e.current_preview().is_some()
            })
            .and_then(|e| e.texture.as_ref())
    }
    pub(super) fn palette_editor_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut e) = self.palette_editor.take() else {
            return;
        };
        if e.generation != self.power.bridge_generation
            || e.source.editor_id.runtime_key() != self.session.doc.editor_id.runtime_key()
        {
            self.status = "Palette preview cancelled because the sprite changed".into();
            return;
        }

        e.poll_preview(ctx);
        let screen = ctx.content_rect();
        let max_size = (screen.size() - Vec2::splat(20.)).max(Vec2::splat(1.));
        let default_size = egui::vec2(900., 610.).min(max_size);
        let modal_layer =
            egui::LayerId::new(egui::Order::Foreground, egui::Id::new("palette-editor"));
        ctx.memory_mut(|memory| memory.set_modal_layer(modal_layer));
        let mut open = true;
        let mut actions = EditorActions::default();
        egui::Window::new("Palette editor")
            .id(modal_layer.id)
            .order(modal_layer.order)
            .open(&mut open)
            .collapsible(false)
            .fade_in(false)
            .drag_area(egui::WindowDrag::TitleBar)
            .default_pos(screen.center() - default_size / 2.)
            .default_size(default_size)
            .min_size(egui::vec2(345., 270.).min(max_size))
            .max_size(max_size)
            .frame(egui::Frame::window(&ctx.style_of(ctx.theme())).inner_margin(10.))
            .show(ctx, |ui| {
                palette_editor_window(ui, &mut e, self.session.frame, &mut actions);
            });
        let escape = !egui::Popup::is_any_open(ctx)
            && ctx.memory(|memory| memory.top_modal_layer() == Some(modal_layer))
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if !open || actions.cancel || escape {
            ctx.request_repaint();
            return;
        }
        let apply = actions.apply && !actions.changed && actions.proposal.is_none();
        if actions.changed {
            e.controls_changed();
        } else if let Some(proposal) = actions.proposal
            && let Err(error) = e.propose(proposal)
        {
            e.notice = Some(error);
        }
        if e.dirty && e.worker.is_none() {
            e.start_preview(
                ctx,
                self.session.frame,
                Arc::clone(&self.display_profile.bytes),
            );
        }
        self.palette_editor = Some(e);
        if apply && let Err(error) = self.apply_palette_editor() {
            self.status = error;
        }
    }
}

#[derive(Default)]
struct EditorActions {
    changed: bool,
    proposal: Option<PaletteProposal>,
    apply: bool,
    cancel: bool,
}

fn palette_editor_window(
    ui: &mut egui::Ui,
    e: &mut PaletteEditor,
    frame: usize,
    actions: &mut EditorActions,
) {
    // Measure the footer before giving the panes the remaining height. The window
    // uses the last frame's content size as a lower bound when it is idle.
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        palette_editor_footer(ui, e, actions);
        ui.separator();
        let size = ui.available_size();
        ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
            palette_editor_panes(ui, e, frame, actions, size);
        });
    });
}

fn palette_editor_panes(
    ui: &mut egui::Ui,
    e: &mut PaletteEditor,
    frame: usize,
    actions: &mut EditorActions,
    size: Vec2,
) {
    let spacing = ui.spacing().item_spacing;
    if size.x >= 680. {
        let controls_width = 270.;
        let board_width = size.x - controls_width - 2. * spacing.x;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(board_width, size.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| board_pane(ui, e, frame, actions, egui::vec2(board_width, size.y)),
            );
            ui.add_space(spacing.x);
            controls_pane(ui, e, frame, actions, egui::vec2(controls_width, size.y));
        });
    } else {
        let board_height = size.y * 0.65;
        board_pane(ui, e, frame, actions, egui::vec2(size.x, board_height));
        controls_pane(
            ui,
            e,
            frame,
            actions,
            egui::vec2(size.x, (size.y - board_height - spacing.y).max(1.)),
        );
    }
}

fn palette_editor_footer(ui: &mut egui::Ui, e: &mut PaletteEditor, actions: &mut EditorActions) {
    ui.horizontal(|ui| {
        let reset = ui.add_enabled(e.pending.is_none(), egui::Button::new("Reset"));
        if reset
            .clone()
            .on_hover_text("Reset RGB and HSL adjustments")
            .clicked()
        {
            e.rgb = [0; 3];
            e.hsl = [0.; 3];
            actions.changed = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let apply = ui.add_enabled(
                !actions.changed && e.current_preview().is_some(),
                egui::Button::new("Apply"),
            );
            let cancel = ui.button("Cancel");
            actions.apply = apply.clicked();
            actions.cancel = cancel.clicked();
            #[cfg(test)]
            {
                record_rect(ui.ctx(), "palette-editor-apply", apply.rect);
                record_rect(ui.ctx(), "palette-editor-cancel", cancel.rect);
                record_rect(ui.ctx(), "palette-editor-reset", reset.rect);
            }
        });
    });
}

fn board_pane(
    ui: &mut egui::Ui,
    e: &mut PaletteEditor,
    frame: usize,
    actions: &mut EditorActions,
    size: Vec2,
) {
    let toolbar = ui.horizontal(|ui| {
        let switched = ui.selectable_value(&mut e.board, true, "Board").changed()
            | ui.selectable_value(&mut e.board, false, "Grid").changed();
        if switched {
            e.viewport.fit();
        }
        ui.separator();
        if ui.button("Fit").on_hover_text("Fit every swatch").clicked() {
            e.viewport.fit();
        }
        if ui.button("−").on_hover_text("Zoom out").clicked() {
            e.viewport.zoom_by(1. / 1.25, Vec2::ZERO);
        }
        if ui.button("+").on_hover_text("Zoom in").clicked() {
            e.viewport.zoom_by(1.25, Vec2::ZERO);
        }
        if ui
            .selectable_label(e.viewport.pan_mode, "Pan")
            .on_hover_text("Drag to pan the view")
            .clicked()
        {
            e.viewport.pan_mode = !e.viewport.pan_mode;
        }
        ui.weak(format!("{}%", e.viewport.zoom_percent()));
    });
    let viewport = egui::vec2(
        size.x,
        (size.y - toolbar.response.rect.height() - ui.spacing().item_spacing.y).max(1.),
    );
    actions.changed |= palette_board(ui, e, frame, &mut actions.proposal, viewport);
}

fn controls_pane(
    ui: &mut egui::Ui,
    e: &mut PaletteEditor,
    frame: usize,
    actions: &mut EditorActions,
    size: Vec2,
) {
    ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_width(size.x);
        egui::ScrollArea::vertical()
            .id_salt("palette-editor-controls")
            .max_height(size.y)
            .min_scrolled_height(size.y)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                active_swatch(ui, e, frame);
                ui.horizontal(|ui| {
                    ui.small(format!("{} selected", e.selected.len()));
                    ui.add_enabled_ui(e.pending.is_none(), |ui| {
                        if ui.small_button("Select all").clicked() {
                            e.selected = (0..e.view().palette.len()).collect();
                            actions.changed = true;
                        }
                        if ui
                            .small_button("Clear")
                            .on_hover_text("Clear selection")
                            .clicked()
                        {
                            e.selected.clear();
                            actions.changed = true;
                        }
                    });
                });
                ui.separator();
                ui.add_enabled_ui(e.pending.is_none(), |ui| {
                    color_adjustments(ui, e, &mut actions.changed);
                });
                ui.separator();
                egui::CollapsingHeader::new("Organize")
                    .default_open(false)
                    .show(ui, |ui| organize_palette(ui, e, actions));
                if let Some(message) = e.error.as_ref().or(e.notice.as_ref()) {
                    ui.colored_label(ui.visuals().error_fg_color, message);
                } else if e.worker.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.weak("Updating preview…");
                    });
                }
                fluent::reveal_focused_control(ui, &[]);
            });
    });
}

fn palette_label(doc: &Document, slot: usize) -> std::borrow::Cow<'_, str> {
    match doc.palette_names.get(slot).filter(|name| !name.is_empty()) {
        Some(name) => match name.char_indices().nth(128) {
            Some((index, _)) => format!("{}…", &name[..index]).into(),
            None => name.as_str().into(),
        },
        None => format!("Color {}", slot + 1).into(),
    }
}

fn active_swatch(ui: &mut egui::Ui, e: &PaletteEditor, frame: usize) {
    let doc = e.view();
    let [r, g, b, a] = doc
        .palette_for(frame)
        .get(e.anchor)
        .copied()
        .unwrap_or(doc.palette[e.anchor]);
    ui.horizontal(|ui| {
        let (swatch, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
        ui.painter().rect(
            swatch,
            4,
            Color32::from_rgba_unmultiplied(r, g, b, a),
            Stroke::new(1., ui.visuals().widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Inside,
        );
        let thumbnail_width = 44.;
        let label_width =
            (ui.available_width() - thumbnail_width - ui.spacing().item_spacing.x).max(1.);
        ui.allocate_ui_with_layout(
            egui::vec2(label_width, 0.),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(palette_label(doc, e.anchor)).strong())
                        .truncate(),
                );
                ui.monospace(format!("#{r:02X}{g:02X}{b:02X}"));
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (box_rect, box_response) =
                ui.allocate_exact_size(Vec2::splat(thumbnail_width), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(box_rect, 4, ui.visuals().extreme_bg_color);
            if let Some(texture) = &e.texture {
                let size = texture.size_vec2() * (40. / texture.size_vec2().max_elem());
                painter.image(
                    texture.id(),
                    Rect::from_center_size(box_rect.center(), size),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    Color32::WHITE,
                );
            }
            box_response.on_hover_text("Artwork preview • current frame");
        });
    });
}

fn color_adjustments(ui: &mut egui::Ui, e: &mut PaletteEditor, changed: &mut bool) {
    ui.horizontal(|ui| {
        *changed |= ui.selectable_value(&mut e.use_hsl, false, "RGB").changed();
        *changed |= ui.selectable_value(&mut e.use_hsl, true, "HSL").changed();
    });
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 150.).clamp(64., 148.);
        ui.spacing_mut().slider_rail_height = 4.;
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.bg_fill = visuals
            .window_fill
            .lerp_to_gamma(visuals.text_color(), 0.25);
        visuals.slider_trailing_fill = true;
        visuals.handle_shape = egui::style::HandleShape::Circle;
        if e.use_hsl {
            for (component, value) in ["Hue", "Saturation", "Lightness"]
                .into_iter()
                .zip(&mut e.hsl)
            {
                let (range, suffix) = if component == "Hue" {
                    (-360. ..=360., "°")
                } else {
                    (-100. ..=100., "%")
                };
                *changed |= ui
                    .add(
                        egui::Slider::new(value, range)
                            .text(component)
                            .suffix(suffix),
                    )
                    .changed();
            }
        } else {
            for (component, value) in ["Red", "Green", "Blue"].into_iter().zip(&mut e.rgb) {
                *changed |= ui
                    .add(egui::Slider::new(value, -255..=255).text(component))
                    .changed();
            }
        }
    });
    match e.source.color_mode {
        ColorMode::Rgba => {
            *changed |= ui
                .checkbox(&mut e.recolor, "Recolor matching pixels")
                .on_hover_text("Change pixels with an exact RGBA match across all frames")
                .changed();
        }
        ColorMode::Indexed => {
            ui.small("Adjustments update indexed artwork across all frames.");
        }
        ColorMode::Grayscale => {}
    }
}

fn organize_palette(ui: &mut egui::Ui, e: &mut PaletteEditor, actions: &mut EditorActions) {
    let ready = !actions.changed && actions.proposal.is_none() && e.current_preview().is_some();
    ui.add_enabled_ui(ready, |ui| {
        if let [first, second] = e.selected.as_slice() {
            if ui.button("Swap positions • keep artwork").clicked() {
                actions.proposal = Some(PaletteProposal::Swap(*first, *second, true));
            }
            if e.source.color_mode != ColorMode::Grayscale
                && ui.button("Swap colors • recolor artwork").clicked()
            {
                actions.proposal = Some(PaletteProposal::Swap(*first, *second, false));
            }
        } else {
            ui.small("Select two swatches to swap.");
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut e.cell[0])
                    .range(-256..=256)
                    .prefix("Q "),
            );
            ui.add(
                egui::DragValue::new(&mut e.cell[1])
                    .range(-256..=256)
                    .prefix("R "),
            );
            if ui.button("Move active").clicked() {
                actions.proposal = Some(PaletteProposal::Move(e.anchor, e.cell));
            }
        });
        if e.confirm_arrange {
            ui.label("Replace the layout with an OKLab similarity arrangement?");
            ui.horizontal(|ui| {
                if ui.button("Arrange").clicked() {
                    actions.proposal = Some(PaletteProposal::Arrange(e.anchor));
                    e.confirm_arrange = false;
                }
                if ui.button("Keep layout").clicked() {
                    e.confirm_arrange = false;
                }
            });
        } else if ui.button("Arrange around active…").clicked() {
            e.confirm_arrange = true;
        }
        if ui
            .add_enabled(
                has_authored_layout(e.view()),
                egui::Button::new("Compact layout"),
            )
            .on_hover_text("Replace the board positions with compact staggered rows")
            .clicked()
        {
            actions.proposal = Some(PaletteProposal::Compact);
        }
    });
}

#[cfg(test)]
fn record_rect(ctx: &egui::Context, id: &str, rect: Rect) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(id), rect));
}

fn bounded_palette_image(
    doc: &Document,
    frame: usize,
    max_side: usize,
    display: &[u8],
    cancelled: impl Fn() -> bool,
) -> Result<egui::ColorImage, String> {
    let limit = max_side.clamp(1, 1024);
    let ratio = (doc.width.max(doc.height) as f64 / limit as f64).max(1.);
    let width = ((doc.width as f64 / ratio).ceil() as usize)
        .max(1)
        .min(limit);
    let height = ((doc.height as f64 / ratio).ceil() as usize)
        .max(1)
        .min(limit);
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        if cancelled() {
            return Err("Palette preview cancelled".into());
        }
        let source_y = (y * doc.height / height).min(doc.height - 1);
        let row = doc
            .composite_view_region(frame, [0, source_y], [doc.width, 1])
            .ok_or("Invalid preview frame")?;
        pixels.extend((0..width).map(|x| row[(x * doc.width / width).min(doc.width - 1)]));
    }
    let (image, _) = PixelCraft::display_frame_pixels(doc, pixels, [width, height], display);
    if cancelled() {
        return Err("Palette preview cancelled".into());
    }
    Ok(image)
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn palette_labels_bound_unicode_text_without_changing_native_names() {
        let mut doc = Document::new(1, 1);
        let displayed = "色".repeat(128);
        let name = format!("{displayed}🎨additional characters");
        doc.palette_names = vec![name.clone(), "Ink".into()];
        assert_eq!(palette_label(&doc, 0), format!("{displayed}…"));
        assert_eq!(palette_label(&doc, 1), "Ink");
        assert_eq!(palette_label(&doc, 2), "Color 3");
        assert_eq!(doc.palette_names[0], name);
    }

    #[test]
    fn palette_preview_is_bounded_by_gpu_limit_and_cancellable() {
        let doc = Document::new(16384, 1);
        let image = bounded_palette_image(&doc, 0, 64, &[], || false).unwrap();
        assert_eq!(image.size, [64, 1]);
        assert!(bounded_palette_image(&doc, 0, 64, &[], || true).is_err());
    }
}

#[cfg(test)]
pub(crate) mod selection_tests {
    use super::*;

    pub(crate) fn draw_until(
        ctx: &egui::Context,
        app: &mut PixelCraft,
        ready: impl Fn(&PaletteEditor) -> bool,
    ) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(700., 650.))),
                    ..Default::default()
                },
                |ui| app.palette_editor_dialog(ui.ctx()),
            );
            out.textures_delta.clear();
            if ready(app.palette_editor.as_ref().unwrap()) {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "preview never settled"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub(crate) fn preview_ready(editor: &PaletteEditor) -> bool {
        editor.texture.is_some() && editor.current_preview().is_some()
    }

    #[test]
    fn palette_apply_rejects_a_successful_preview_for_earlier_controls() {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        let mut source = Document::new(1, 1);
        source.import_palette(vec![[100, 20, 30, 255]]).unwrap();
        app.open_document(source, None);
        app.open_palette_editor();
        draw_until(&ctx, &mut app, preview_ready);

        app.palette_editor.as_mut().unwrap().rgb = [10, 0, 0];
        assert!(
            app.apply_palette_editor().is_err(),
            "the old result is stale"
        );
        assert_eq!(app.session.doc.palette[0], [100, 20, 30, 255]);
        assert!(app.undo.is_empty());
        assert!(app.palette_editor.is_some());

        app.palette_editor.as_mut().unwrap().controls_changed();
        draw_until(&ctx, &mut app, preview_ready);
        app.apply_palette_editor().unwrap();
        assert_eq!(app.session.doc.palette[0], [110, 20, 30, 255]);
        assert_eq!(app.undo.len(), 1);
    }

    #[test]
    fn palette_worker_discards_results_for_earlier_controls() {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        let mut source = Document::new(1, 1);
        source.import_palette(vec![[100, 20, 30, 255]]).unwrap();
        app.open_document(source, None);
        app.open_palette_editor();

        app.palette_editor.as_mut().unwrap().rgb = [5, 0, 0];
        draw_until(&ctx, &mut app, |editor| editor.worker.is_some());
        app.palette_editor.as_mut().unwrap().rgb = [22, 0, 0];
        draw_until(&ctx, &mut app, preview_ready);
        app.apply_palette_editor().unwrap();

        assert_eq!(app.session.doc.palette[0], [122, 20, 30, 255]);
    }

    #[test]
    fn rejected_palette_recolor_swap_keeps_last_evaluated_artwork() {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        let red = [200, 10, 25, 255];
        let blue = [10, 25, 200, 255];
        let mut source = Document::new(1, 1);
        source.import_palette(vec![red, red, blue]).unwrap();
        source.set_pixel(0, 0, 0, red);
        app.open_document(source.clone(), None);
        app.open_palette_editor();
        app.palette_editor.as_mut().unwrap().rgb = [10, 0, 0];
        draw_until(&ctx, &mut app, preview_ready);
        app.palette_editor
            .as_mut()
            .unwrap()
            .propose(PaletteProposal::Move(1, [5, -2]))
            .unwrap();
        draw_until(&ctx, &mut app, preview_ready);
        let texture = app.palette_edit_texture().unwrap().id();

        let e = app.palette_editor.as_mut().unwrap();
        e.propose(PaletteProposal::Swap(0, 2, false)).unwrap();
        draw_until(&ctx, &mut app, |editor| editor.notice.is_some());
        assert_eq!(
            app.palette_edit_texture().map(egui::TextureHandle::id),
            Some(texture)
        );
        assert_eq!(app.session.doc, source);
        assert!(app.undo.is_empty());

        app.apply_palette_editor().unwrap();
        assert_eq!(app.session.doc.palette, [[210, 10, 25, 255], red, blue]);
        assert_eq!(app.session.doc.palette_cell(1), [5, -2]);
        assert_eq!(app.undo.len(), 1);
    }

    #[test]
    fn palette_swap_apply_requires_its_preview_and_matches_batch() {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        let red = [200, 10, 25, 255];
        let blue = [10, 25, 200, 255];
        let mut source = Document::new(2, 1);
        source.import_palette(vec![red, blue, [0; 4]]).unwrap();
        source.set_pixel(0, 0, 0, red);
        source.set_pixel(0, 0, 1, blue);
        source = source
            .indexed_conversion(Some(vec![red, blue, [0; 4]]), 2, None)
            .unwrap();
        source.add_frame(0, true);
        source.frame_palettes = vec![vec![red, blue, [0; 4]]];
        let expected = pixelcraft_automation::apply_command_batch(
            &source,
            &serde_json::json!({
                "commands": [{"op": "palette-swap", "first": 0, "second": 1}]
            }),
        )
        .unwrap();
        app.open_document(source.clone(), None);
        app.palette_index = 0;
        app.fg = red;
        app.secondary_palette_index = Some(1);
        app.bg = blue;
        app.open_palette_editor();
        draw_until(&ctx, &mut app, preview_ready);
        let e = app.palette_editor.as_mut().unwrap();
        e.propose(PaletteProposal::Swap(0, 1, true)).unwrap();
        assert!(
            app.apply_palette_editor().is_err(),
            "swap preview is pending"
        );
        draw_until(&ctx, &mut app, preview_ready);

        app.apply_palette_editor().unwrap();
        assert_eq!(app.session.doc, expected);
        assert_eq!(
            (app.palette_index, app.secondary_palette_index),
            (1, Some(0))
        );
        assert_eq!((app.fg, app.bg), (red, blue));
        assert_eq!(app.undo.len(), 1);
        app.undo();
        assert_eq!(app.session.doc, source);
    }

    #[test]
    fn adjacent_layout_moves_fit_the_draft_budget_without_crossing_a_swap() {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        let mut source = Document::new(1, 1);
        source
            .import_palette(vec![[100, 20, 30, 255], [50, 60, 70, 255]])
            .unwrap();
        app.open_document(source, None);
        app.open_palette_editor();
        // Leave room for one layout on either side of the swap and the live adjustment.
        let prefix = vec![json!({"op": "palette-swap", "first": 0, "second": 0}); 1020];
        app.palette_editor.as_mut().unwrap().accepted = PaletteDraft::new(&prefix).unwrap();
        draw_until(&ctx, &mut app, preview_ready);
        for proposal in [
            PaletteProposal::Move(0, [-1, -1]),
            PaletteProposal::Move(0, [-2, -2]),
            PaletteProposal::Swap(0, 1, true),
            PaletteProposal::Move(1, [-3, -3]),
            PaletteProposal::Move(1, [-4, -4]),
        ] {
            app.palette_editor
                .as_mut()
                .unwrap()
                .propose(proposal)
                .unwrap();
            draw_until(&ctx, &mut app, preview_ready);
        }
        let e = app.palette_editor.as_ref().unwrap();
        assert_eq!(e.view().palette_cell(1), [-4, -4]);
        assert_eq!(
            &e.accepted.commands()[prefix.len()..],
            [
                json!({"op": "palette-layout", "cells": [[-2, -2], [1, 0]]}),
                json!({"op": "palette-swap", "first": 0, "second": 1, "preserve_artwork": true}),
                json!({"op": "palette-layout", "cells": [[1, 0], [-4, -4]]}),
            ]
        );
        app.apply_palette_editor().unwrap();
        assert_eq!(app.session.doc.palette_cell(0), [1, 0]);
        assert_eq!(app.session.doc.palette_cell(1), [-4, -4]);
    }

    #[test]
    fn evaluated_palette_preview_is_visible_inside_the_dialog() {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        let active = app.palette_index;
        app.session
            .doc
            .palette_names
            .resize(active + 1, String::new());
        app.session.doc.palette_names[active] = "色".repeat(10_000);
        app.open_palette_editor();
        draw_until(&ctx, &mut app, preview_ready);
        let id = app.palette_edit_texture().unwrap().id();
        let mut last = None;
        for _ in 0..3 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(700., 650.))),
                    ..Default::default()
                },
                |ui| app.palette_editor_dialog(ui.ctx()),
            );
            out.textures_delta.clear();
            last = Some(out);
        }
        let out = last.unwrap();
        let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
        assert!(
            shapes.iter().any(|shape| match &shape.primitive {
                egui::epaint::Primitive::Mesh(mesh) =>
                    mesh.texture_id == id
                        && mesh
                            .vertices
                            .iter()
                            .all(|v| shape.clip_rect.contains(v.pos)),
                _ => false,
            }),
            "evaluated artwork must be visible in the palette dialog itself"
        );
    }

    #[test]
    fn palette_layout_only_apply_keeps_free_picked_foreground() {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        app.fg = [13, 17, 19, 255];
        app.open_palette_editor();
        draw_until(&ctx, &mut app, preview_ready);
        app.palette_editor
            .as_mut()
            .unwrap()
            .propose(PaletteProposal::Move(0, [-1, -1]))
            .unwrap();
        draw_until(&ctx, &mut app, preview_ready);
        app.apply_palette_editor().unwrap();
        assert_eq!(app.fg, [13, 17, 19, 255]);
        assert_eq!(app.session.doc.palette_cell(0), [-1, -1]);
    }
}
#[cfg(test)]
mod board_interaction_tests {
    use super::selection_tests::{draw_until, preview_ready};
    use super::*;
    fn render(
        ctx: &egui::Context,
        e: &mut PaletteEditor,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900., 500.))),
            events,
            ..Default::default()
        };
        {
            let mut out = ctx.run_ui(input, |ui| {
                let mut proposal = None;
                if palette_board(ui, e, 0, &mut proposal, ui.available_size()) {
                    e.controls_changed();
                } else if let Some(proposal) = proposal {
                    e.propose(proposal).unwrap();
                }
            });
            out.textures_delta.clear();
            out
        }
    }
    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn fits_every_honeycomb_swatch_in_the_board_at_open() {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        let mut source = Document::new(1, 1);
        source
            .import_palette((0..=255).map(|i| [i, 70, 90, 255]).collect())
            .unwrap();
        app.open_document(source.clone(), None);
        app.open_palette_editor();
        draw_until(&ctx, &mut app, preview_ready);

        let mut e = app.palette_editor.take().unwrap();
        let board_ctx = egui::Context::default();
        render(&board_ctx, &mut e, vec![]);
        let out = render(&board_ctx, &mut e, vec![]);
        let visible = out
            .shapes
            .iter()
            .filter(|shape| {
                matches!(&shape.shape, egui::Shape::Path(path)
                    if path.points.len() == 6
                        && path.points.iter().all(|&point| shape.clip_rect.contains(point)))
            })
            .count();
        assert_eq!(visible, 256, "every hex must be fully visible at Fit");

        app.palette_editor = Some(e);
        app.apply_palette_editor().unwrap();
        assert_eq!(app.session.doc, source);
        assert!(app.undo.is_empty());
    }

    #[test]
    fn preserve_swap_materializes_the_displayed_cells() {
        let ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&ctx, None);
        let mut source = Document::new(1, 1);
        source
            .import_palette((0..16).map(|i| [i, 70, 90, 255]).collect())
            .unwrap();
        app.open_document(source.clone(), None);
        app.palette_index = 0;
        app.open_palette_editor();
        draw_until(&ctx, &mut app, preview_ready);
        app.palette_editor
            .as_mut()
            .unwrap()
            .propose(PaletteProposal::Swap(0, 4, true))
            .unwrap();
        draw_until(&ctx, &mut app, preview_ready);
        let preview = app.palette_editor.as_ref().unwrap();
        assert_eq!((preview.anchor, preview.cell), (4, [0, 0]));
        app.apply_palette_editor().unwrap();

        assert_eq!(app.session.doc.palette[4], source.palette[0]);
        assert_eq!(app.session.doc.palette_cell(4), [0, 0]);
        assert_eq!(app.session.doc.palette_cell(0), [0, 1]);
        assert_eq!(app.session.doc.palette_cell(15), [2, 3]);
        assert_eq!(app.undo.len(), 1);
        app.undo();
        assert_eq!(app.session.doc, source);
    }

    fn swatch_center(ctx: &egui::Context, slot: usize) -> Pos2 {
        ctx.data(|data| data.get_temp::<Rect>(egui::Id::new(("palette-editor-slot", slot))))
            .unwrap()
            .center()
    }

    #[test]
    fn arrow_moves_keep_keyboard_focus_on_the_clicked_swatch() {
        let ctx = egui::Context::default();
        let dialog_ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&dialog_ctx, None);
        let mut source = Document::new(1, 1);
        source
            .import_palette(vec![[80, 90, 100, 255], [90, 80, 110, 255]])
            .unwrap();
        source.palette_layout = vec![Some([0, 0]), Some([3, 0])];
        app.open_document(source, None);
        app.open_palette_editor();
        draw_until(&dialog_ctx, &mut app, preview_ready);
        let mut editor = app.palette_editor.take().unwrap();
        render(&ctx, &mut editor, vec![]);
        render(&ctx, &mut editor, vec![]);
        let center = swatch_center(&ctx, 0);
        render(
            &ctx,
            &mut editor,
            vec![egui::Event::PointerMoved(center), button(center, true)],
        );
        render(&ctx, &mut editor, vec![button(center, false)]);
        let key = |pressed| egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: Some(egui::Key::ArrowRight),
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        for q in [1, 2] {
            app.palette_editor = Some(editor);
            draw_until(&dialog_ctx, &mut app, preview_ready);
            editor = app.palette_editor.take().unwrap();
            render(&ctx, &mut editor, vec![key(true)]);
            assert!(
                editor.pending.is_some(),
                "each arrow press must move the clicked swatch"
            );
            render(&ctx, &mut editor, vec![key(false)]);
            app.palette_editor = Some(editor);
            draw_until(&dialog_ctx, &mut app, preview_ready);
            editor = app.palette_editor.take().unwrap();
            assert_eq!(editor.view().palette_cell(0), [q, 0]);
            assert_eq!(editor.view().palette_cell(1), [3, 0]);
        }
    }

    #[test]
    fn click_a_then_drag_b_after_zooming_and_panning() {
        let ctx = egui::Context::default();
        let dialog_ctx = egui::Context::default();
        let mut app = PixelCraft::with_context(&dialog_ctx, None);
        let mut source = Document::new(1, 1);
        source
            .import_palette((0..16).map(|i| [i, 70, 90, 255]).collect())
            .unwrap();
        app.open_document(source, None);
        app.open_palette_editor();
        draw_until(&dialog_ctx, &mut app, preview_ready);
        let mut editor = app.palette_editor.take().unwrap();
        editor.viewport.zoom_by(3.2, Vec2::ZERO);
        render(&ctx, &mut editor, vec![]);
        render(&ctx, &mut editor, vec![]);
        let before_pan = swatch_center(&ctx, 0);
        let start = swatch_center(&ctx, 5);
        let end = start + egui::vec2(0., 40.);
        let pan_button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Middle,
            modifiers: Default::default(),
        };
        render(
            &ctx,
            &mut editor,
            vec![egui::Event::PointerMoved(start), pan_button(start, true)],
        );
        render(&ctx, &mut editor, vec![egui::Event::PointerMoved(end)]);
        render(&ctx, &mut editor, vec![pan_button(end, false)]);
        let a = swatch_center(&ctx, 0);
        let b = swatch_center(&ctx, 1);
        assert!(a.y > before_pan.y, "pan should move the visible swatches");

        render(
            &ctx,
            &mut editor,
            vec![egui::Event::PointerMoved(a), button(a, true)],
        );
        render(&ctx, &mut editor, vec![button(a, false)]);
        assert!(
            editor.selected.is_empty(),
            "click should hit the swatch after pan"
        );
        assert!(!board::gesture_in_progress(&editor.viewport));
        app.palette_editor = Some(editor);
        draw_until(&dialog_ctx, &mut app, preview_ready);
        let mut editor = app.palette_editor.take().unwrap();

        let grab = b + (b - a) * 0.35;
        let target = b + (b - a) * 2.62;
        render(
            &ctx,
            &mut editor,
            vec![egui::Event::PointerMoved(grab), button(grab, true)],
        );
        render(&ctx, &mut editor, vec![egui::Event::PointerMoved(target)]);
        render(&ctx, &mut editor, vec![button(target, false)]);
        assert!(
            editor.pending.is_some(),
            "drag must propose a layout change"
        );
        app.palette_editor = Some(editor);
        draw_until(&dialog_ctx, &mut app, preview_ready);
        app.apply_palette_editor().unwrap();
        assert_eq!(app.session.doc.palette_cell(1), [4, 0]);
        assert_eq!(app.session.doc.palette_cell(15), [2, 3]);
    }
}
