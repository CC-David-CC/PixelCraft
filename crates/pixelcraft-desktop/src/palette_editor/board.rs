use super::*;

const SQRT_3: f32 = 1.732_050_8;

pub(super) fn compact_cells(count: usize) -> Vec<[i16; 2]> {
    let cols = (count as f32).sqrt().ceil().clamp(1., 16.) as i16;
    (0..count as i16)
        .map(|slot| {
            let row = slot / cols;
            [slot % cols - row / 2, row]
        })
        .collect()
}

pub(super) fn has_authored_layout(doc: &Document) -> bool {
    doc.palette_layout.iter().any(Option::is_some)
}

pub(super) fn effective_cells(doc: &Document) -> Vec<[i16; 2]> {
    if has_authored_layout(doc) {
        (0..doc.palette.len())
            .map(|i| doc.palette_cell(i))
            .collect()
    } else {
        compact_cells(doc.palette.len())
    }
}

#[derive(Clone, Copy)]
enum Gesture {
    Move(usize),
    Pan,
}

pub(super) struct BoardView {
    zoom: f32,
    pan: Vec2,
    pub(super) pan_mode: bool,
    gesture: Option<Gesture>,
}

impl Default for BoardView {
    fn default() -> Self {
        Self {
            zoom: 1.,
            pan: Vec2::ZERO,
            pan_mode: false,
            gesture: None,
        }
    }
}

impl BoardView {
    pub(super) fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.gesture = None;
    }

    pub(super) fn zoom_by(&mut self, factor: f32, offset: Vec2) {
        let zoom = (self.zoom * factor).clamp(0.5, 64.);
        self.pan = offset - (offset - self.pan) * (zoom / self.zoom);
        self.zoom = zoom;
    }

    pub(super) fn zoom_percent(&self) -> i32 {
        (self.zoom * 100.).round() as i32
    }
}

struct Placement {
    viewport: Rect,
    bounds: Rect,
    radius: Vec2,
    scale: f32,
    origin: Pos2,
}

impl Placement {
    fn new(viewport: Rect, centers: &[Vec2], hex: bool, view: &mut BoardView) -> Self {
        let radius = if hex {
            Vec2::new(SQRT_3 / 2., 1.) * 0.91
        } else {
            Vec2::splat(0.46)
        };
        let bounds = centers.iter().fold(Rect::NOTHING, |bounds, center| {
            bounds.union(Rect::from_center_size(center.to_pos2(), radius * 2.))
        });
        let inner = viewport.shrink2(Vec2::splat(8.).min(viewport.size() * 0.2));
        let fit = (inner.size() / bounds.size())
            .min_elem()
            .min(if hex { 27. } else { 44. });
        let scale = fit * view.zoom;
        let extent = ((bounds.size() * scale - inner.size()) * 0.5).max(Vec2::ZERO);
        view.pan = view.pan.clamp(-extent, extent);
        Self {
            viewport,
            bounds,
            radius,
            scale,
            origin: viewport.center() + view.pan,
        }
    }

    fn screen(&self, center: Vec2) -> Pos2 {
        self.origin + (center - self.bounds.center().to_vec2()) * self.scale
    }

    fn world(&self, point: Pos2) -> Vec2 {
        self.bounds.center().to_vec2() + (point - self.origin) / self.scale
    }

    fn swatch_rect(&self, center: Vec2) -> Rect {
        Rect::from_center_size(self.screen(center), self.radius * self.scale * 2.)
    }

    fn hit(&self, point: Pos2, centers: &[Vec2], hex: bool) -> Option<usize> {
        if !self.viewport.contains(point) {
            return None;
        }
        let world = self.world(point);
        centers.iter().position(|&center| {
            let distance = (world - center).abs() / self.radius;
            distance.x <= 1. && distance.y <= 1. && (!hex || distance.x * 0.5 + distance.y <= 1.)
        })
    }
}

fn axial_center([q, r]: [i16; 2]) -> Vec2 {
    Vec2::new(
        SQRT_3 * (f32::from(q) + f32::from(r) * 0.5),
        1.5 * f32::from(r),
    )
}

fn nearest_cell(world: Vec2) -> [i16; 2] {
    let axial_r = world.y / 1.5;
    let axial_q = world.x / SQRT_3 - axial_r * 0.5;
    let axial_s = -axial_q - axial_r;
    let (mut q, mut r, s) = (axial_q.round(), axial_r.round(), axial_s.round());
    let error = [
        (q - axial_q).abs(),
        (r - axial_r).abs(),
        (s - axial_s).abs(),
    ];
    if error[0] > error[1] && error[0] > error[2] {
        q = -r - s;
    } else if error[1] > error[2] {
        r = -q - s;
    }
    [q as i16, r as i16]
}

pub(super) fn palette_board(
    ui: &mut egui::Ui,
    e: &mut PaletteEditor,
    frame: usize,
    proposal: &mut Option<PaletteProposal>,
    size: Vec2,
) -> bool {
    let cells = effective_cells(e.view());
    let (rect, response) = ui.allocate_exact_size(size, Sense::CLICK | Sense::DRAG);
    let viewport = rect.intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(viewport);
    painter.rect_filled(rect, 5, ui.visuals().extreme_bg_color);
    #[cfg(test)]
    record_rect(ui.ctx(), "palette-editor-board", rect);
    if cells.is_empty() || !viewport.is_positive() {
        return false;
    }

    let hex = e.board;
    let centers = if hex {
        cells.iter().copied().map(axial_center).collect::<Vec<_>>()
    } else {
        compact_cells(cells.len())
            .into_iter()
            .map(|[q, r]| Vec2::new(f32::from(q + r / 2), f32::from(r)))
            .collect()
    };

    let can_select = e.pending.is_none() && !e.viewport.pan_mode;
    let can_move = hex && e.current_preview().is_some();
    let placement = Placement::new(rect, &centers, hex, &mut e.viewport);
    let pointer = response.interact_pointer_pos();
    let focus_id = |slot: usize| egui::Id::new(("palette-editor-swatch", slot));

    if response.drag_started() {
        let move_slot = ui
            .input(|input| input.pointer.press_origin())
            .filter(|&p| viewport.contains(p))
            .filter(|_| can_move && can_select && ui.input(|i| i.pointer.primary_down()))
            .and_then(|p| placement.hit(p, &centers, hex));
        e.viewport.gesture = Some(move_slot.map_or(Gesture::Pan, Gesture::Move));
    }
    if response.dragged() && matches!(e.viewport.gesture, Some(Gesture::Pan)) {
        e.viewport.pan += response.drag_delta();
    }
    if response.drag_stopped()
        && let Some(Gesture::Move(slot)) = e.viewport.gesture.take()
        && can_move
        && let Some(end) = pointer.filter(|&p| viewport.contains(p))
    {
        let cell = nearest_cell(placement.world(end));
        if cell != cells[slot] {
            *proposal = Some(PaletteProposal::Move(slot, cell));
        }
    }
    if ui.input(|input| input.pointer.any_released()) {
        e.viewport.gesture = None;
    }
    let hover_point = if ui.rect_contains_pointer(viewport) {
        ui.input(|input| input.pointer.hover_pos())
    } else {
        None
    };
    if let Some(pos) = hover_point {
        let scroll = ui.input(|i| i.smooth_scroll_delta().y);
        if scroll != 0. && e.viewport.gesture.is_none() {
            e.viewport
                .zoom_by((scroll * 0.009).exp(), pos - rect.center());
        }
    }

    let placement = Placement::new(rect, &centers, hex, &mut e.viewport);
    let hit = |point| {
        placement
            .hit(point, &centers, hex)
            .filter(|_| viewport.contains(point))
    };
    let hovered = hover_point.and_then(hit);
    let mut selection = if can_select && response.clicked_by(egui::PointerButton::Primary) {
        pointer.and_then(hit)
    } else {
        None
    };
    let view = e.view();
    let frame_palette = view.palette_for(frame);
    for (slot, &center) in centers.iter().enumerate() {
        let swatch = placement.swatch_rect(center);
        #[cfg(test)]
        ui.ctx().data_mut(|data| {
            data.insert_temp(egui::Id::new(("palette-editor-slot", slot)), swatch)
        });
        if !viewport.intersects(swatch) {
            continue;
        }

        let cell_response = ui.interact(
            swatch.intersect(viewport),
            focus_id(slot),
            if can_select {
                Sense::click()
            } else {
                Sense::focusable_noninteractive()
            },
        );
        let rgba = frame_palette
            .get(slot)
            .copied()
            .unwrap_or(view.palette[slot]);
        let name = palette_label(view, slot);
        let selected = e.selected.contains(&slot);
        cell_response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                can_select,
                selected,
                name.as_ref(),
            )
        });
        if can_select && cell_response.clicked() {
            selection = if cell_response.clicked_by(egui::PointerButton::Primary) {
                cell_response.interact_pointer_pos().and_then(hit)
            } else {
                Some(slot)
            };
        }
        if hex && cell_response.has_focus() {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    cell_response.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
            if can_move && proposal.is_none() {
                for (key, [dq, dr]) in [
                    (egui::Key::ArrowLeft, [-1, 0]),
                    (egui::Key::ArrowRight, [1, 0]),
                    (egui::Key::ArrowUp, [0, -1]),
                    (egui::Key::ArrowDown, [0, 1]),
                ] {
                    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                        // The first arrow event can arrive before egui installs the focus filter.
                        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                        let [q, r] = cells[slot];
                        *proposal = Some(PaletteProposal::Move(slot, [q + dq, r + dr]));
                        break;
                    }
                }
            }
        }

        let p = swatch.center();
        let fill = Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
        let stroke = if selected || cell_response.has_focus() {
            Stroke::new(1.5, ui.visuals().selection.stroke.color)
        } else if hovered == Some(slot) {
            Stroke::new(1., ui.visuals().text_color())
        } else if rgba[3] == 0 {
            Stroke::new(1., ui.visuals().widgets.noninteractive.bg_stroke.color)
        } else {
            Stroke::NONE
        };
        if hex {
            let points = (0..6)
                .map(|index| {
                    p + Vec2::angled((60. * index as f32 - 30.).to_radians())
                        * (placement.radius.y * placement.scale)
                })
                .collect();
            painter.add(egui::Shape::convex_polygon(points, fill, stroke));
        } else {
            painter.rect(swatch, 2, fill, stroke, egui::StrokeKind::Inside);
        }
        if selected && swatch.width() >= 9. {
            let light =
                u32::from(rgba[0]) * 299 + u32::from(rgba[1]) * 587 + u32::from(rgba[2]) * 114
                    > 128_000;
            let ink = if light && rgba[3] >= 128 {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            let unit = (swatch.width() * 0.17).min(5.);
            painter.add(egui::Shape::line(
                vec![
                    p + egui::vec2(-unit, 0.),
                    p + egui::vec2(-unit * 0.25, unit * 0.65),
                    p + egui::vec2(unit, -unit * 0.75),
                ],
                Stroke::new(1.3, ink),
            ));
        }
        if hovered == Some(slot) && e.viewport.gesture.is_none() && !e.viewport.pan_mode {
            cell_response.on_hover_text_at_pointer(format!(
                "{name}  #{:02X}{:02X}{:02X}",
                rgba[0], rgba[1], rgba[2]
            ));
        }
    }
    if e.viewport.pan_mode || matches!(e.viewport.gesture, Some(Gesture::Pan)) {
        response.on_hover_and_drag_cursor(egui::CursorIcon::Grab);
    } else if hovered.is_some() && can_select {
        response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }

    if let Some(slot) = selection {
        ui.memory_mut(|memory| {
            let id = focus_id(slot);
            if !memory.has_focus(id) {
                memory.request_focus(id);
            }
        });
        if e.selected.contains(&slot) {
            e.selected.retain(|&index| index != slot);
        } else {
            e.selected.push(slot);
        }
        e.anchor = slot;
        e.cell = cells[slot];
        true
    } else {
        false
    }
}

#[cfg(test)]
pub(super) fn gesture_in_progress(view: &BoardView) -> bool {
    view.gesture.is_some()
}
