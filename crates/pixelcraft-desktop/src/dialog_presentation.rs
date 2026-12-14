//! One scrim behind the active dialog, without changing editor widget colors.
use eframe::egui::{self, Color32, Context, Id, LayerId, Order};

#[derive(Clone, Default)]
struct DialogFrame {
    pass: u64,
    layers: Vec<(LayerId, egui::layers::ShapeIdx)>,
}

fn state_id() -> Id {
    Id::new("desktop-dialog-presentation")
}

pub(super) fn begin(ctx: &Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        data.insert_temp(
            state_id(),
            DialogFrame {
                pass,
                layers: vec![],
            },
        )
    });
}

pub(super) fn register(ctx: &Context, layer: LayerId) {
    let pass = ctx.cumulative_pass_nr();
    let mut state = ctx
        .data(|data| data.get_temp::<DialogFrame>(state_id()))
        .unwrap_or_default();
    if state.pass != pass {
        state = DialogFrame {
            pass,
            layers: vec![],
        };
    }
    if !state.layers.iter().any(|(id, _)| *id == layer) {
        // Reserve before the window contents. Only the active window's reservation
        // is filled at the end of the pass, so nested dialogs never stack scrims.
        let shape = ctx.layer_painter(layer).add(egui::Shape::Noop);
        // Modal focus restrictions alone do not absorb pointer events outside a
        // normal Window's rectangle. Reserve a transparent hit target below its
        // contents, just like egui::Modal's backdrop.
        let blocker = egui::Ui::new(
            ctx.clone(),
            layer.id.with("dialog-input-blocker"),
            egui::UiBuilder::new()
                .layer_id(layer)
                .max_rect(ctx.content_rect()),
        );
        blocker.interact(
            ctx.content_rect(),
            layer.id.with("dialog-backdrop-hit"),
            egui::Sense::click_and_drag(),
        );
        state.layers.push((layer, shape));
        ctx.data_mut(|data| data.insert_temp(state_id(), state));
    }
    ctx.memory_mut(|memory| memory.set_modal_layer(layer));
}

pub(super) fn window<'a>(ctx: &Context, title: &'a str) -> egui::Window<'a> {
    // Window derives its ID from Atoms::text(), an Option<Cow<str>>, rather
    // than the bare title. Preserve that ID so saved positions still apply.
    let id = Id::new(Some(title));
    register(ctx, LayerId::new(Order::Foreground, id));
    egui::Window::new(title).id(id).order(Order::Foreground)
}

pub(super) fn finish(ctx: &Context) {
    let Some(state) = ctx.data(|data| data.get_temp::<DialogFrame>(state_id())) else {
        return;
    };
    if state.pass != ctx.cumulative_pass_nr() || state.layers.is_empty() {
        return;
    }
    let previous = ctx.memory(|memory| memory.top_modal_layer());
    let active = state
        .layers
        .iter()
        .rev()
        .find(|(layer, _)| !ctx.memory(|memory| memory.areas().visible_last_frame(layer)))
        .or_else(|| {
            state
                .layers
                .iter()
                .find(|(layer, _)| Some(*layer) == previous)
        })
        .unwrap_or_else(|| state.layers.last().unwrap());
    if previous != Some(active.0)
        || !ctx.memory(|memory| memory.areas().visible_last_frame(&active.0))
    {
        // Raising an unchanged dialog every pass would cover its own popups.
        ctx.move_to_top(active.0);
    }
    ctx.memory_mut(|memory| memory.set_modal_layer(active.0));
    let alpha = if ctx.theme() == egui::Theme::Dark {
        48
    } else {
        80
    };
    ctx.layer_painter(active.0).set(
        active.1,
        egui::Shape::rect_filled(ctx.content_rect(), 0., Color32::from_black_alpha(alpha)),
    );
}
