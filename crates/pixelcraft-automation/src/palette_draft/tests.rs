use super::PaletteDraft;
use crate::{
    apply_command_batch,
    model::{CLEAR, ColorMode, Document, Pixel},
};
use serde_json::json;
use std::cell::Cell;

const RED: Pixel = [100, 0, 0, 255];
const BLUE: Pixel = [0, 0, 100, 255];
const WHITE: Pixel = [255, 255, 255, 255];

fn rgba_document() -> Document {
    let mut document = Document::new(2, 1);
    document.import_palette(vec![RED, BLUE, WHITE]).unwrap();
    document.set_pixel(0, 0, 0, RED);
    document
}

#[test]
fn preview_matches_automation_batch_with_all_palette_operations() {
    let source = rgba_document();
    let commands = [
        json!({"op":"palette-layout","cells":[[-3,4],null,null]}),
        json!({"op":"palette-swap","first":0,"second":1}),
        json!({"op":"palette-adjust","slots":[2],"space":"rgb","delta":[-16,0,0]}),
        json!({"op":"palette-arrange","anchor":1}),
    ];
    let preview = PaletteDraft::new(&commands)
        .unwrap()
        .preview(&source)
        .unwrap();
    let batch = apply_command_batch(&source, &json!({"commands":commands})).unwrap();
    assert_eq!(preview.document, batch);
    assert_eq!(preview.document.palette, [BLUE, RED, [239, 255, 255, 255]]);
    assert_eq!(preview.document.palette_cell(1), [-3, 4]);
    assert_eq!(preview.document.layers[0].cels[0][0], RED);
    assert_eq!(preview.slot_map, [1, 0, 2]);
}

#[test]
fn preview_associates_the_exact_request_with_composed_slot_positions() {
    let source = rgba_document();
    let draft = PaletteDraft::new(&[json!({"op":"palette-swap","first":0,"second":1})]).unwrap();
    let proposal = draft
        .with_command(json!({"op":"palette-swap","first":1,"second":2}))
        .unwrap()
        .with_command(json!({"op":"palette-swap","first":0,"second":2,"preserve_artwork":false}))
        .unwrap();
    let preview = proposal.preview(&source).unwrap();
    assert_eq!(preview.draft, proposal);
    assert_eq!(draft.commands().len(), 1);
    assert_eq!(preview.draft.commands()[2]["preserve_artwork"], false);
    assert_ne!(preview.draft, draft);
    assert_eq!(preview.slot_map, [2, 0, 1]);
    assert_eq!(preview.document.palette, [RED, WHITE, BLUE]);
    assert_eq!(preview.document.layers[0].cels[0][0], BLUE);
}

#[test]
fn invalid_late_command_leaves_source_and_earlier_draft_intact() {
    let source = rgba_document();
    let before = source.clone();
    let draft = PaletteDraft::new(&[json!({
        "op":"palette-adjust","slots":[0],"space":"rgb","delta":[10,0,0],"recolor":true
    })])
    .unwrap();
    let invalid_layout = json!({"op":"palette-layout","cells":[[0,0],[0,0]]});
    let valid_layout = json!({"op":"palette-layout","cells":[]});
    let commands = [
        draft.commands()[0].clone(),
        invalid_layout.clone(),
        valid_layout.clone(),
    ];
    let failure = draft
        .with_command(invalid_layout)
        .unwrap()
        .with_command(valid_layout)
        .unwrap()
        .preview(&source)
        .err();
    assert!(failure.as_deref().unwrap().contains("unique"));
    assert_eq!(
        failure,
        apply_command_batch(&source, &json!({"commands":commands})).err()
    );
    assert_eq!(source, before);
    assert_eq!(
        draft.preview(&source).unwrap().document.layers[0].cels[0][0],
        [110, 0, 0, 255]
    );
}

#[test]
fn rgba_preview_rejects_conflicting_duplicate_colors() {
    let mut source = rgba_document();
    source.import_palette(vec![RED, RED]).unwrap();
    let before = source.clone();
    let draft = PaletteDraft::new(&[json!({
        "op":"palette-adjust","slots":[0],"space":"rgb","delta":[10,0,0],"recolor":true
    })])
    .unwrap();
    let failure = draft.preview(&source).err().unwrap();
    assert!(failure.contains("Duplicate palette colors"));
    assert_eq!(source, before);
}

#[test]
fn indexed_preview_preserves_duplicate_slots_in_short_frame_palettes() {
    let mut source = Document::new(3, 1);
    source.set_color_mode(ColorMode::Indexed);
    source.import_palette(vec![CLEAR, RED, RED, BLUE]).unwrap();
    for (pixel, slot) in [1, 2].into_iter().enumerate() {
        source.drawing_index = Some(slot);
        source.set_pixel(0, 0, pixel, RED);
    }
    source.add_frame(0, true);
    source.frame_palettes = vec![source.palette.clone(), vec![CLEAR, WHITE, RED]];
    source.layers[0].cels[1].set(0, WHITE);
    source.validate().unwrap();
    let before = source.clone();
    let commands = [
        json!({"op":"palette-adjust","slots":[1],"space":"rgb","delta":[-10,0,0]}),
        json!({"op":"palette-swap","first":0,"second":2}),
    ];
    let preview = PaletteDraft::new(&commands)
        .unwrap()
        .preview(&source)
        .unwrap();
    assert_eq!(preview.document.transparent_index, 2);
    assert_eq!(preview.slot_map, [2, 1, 0, 3]);
    assert_eq!(
        preview.document.frame_palettes[1],
        [RED, [245, 255, 255, 255], CLEAR]
    );
    for meta in &preview.document.layers[0].cel_meta {
        assert_eq!(meta.indices.as_ref().unwrap().as_slice(), [1, 0, 2]);
    }
    assert_eq!(
        preview.document.layers[0].cels[1].to_vec().as_slice(),
        &[[245, 255, 255, 255], RED, CLEAR]
    );
    assert_eq!(source, before);
}

#[test]
fn indexed_preview_keeps_linked_raster_storage() {
    let mut source = Document::new(2, 1);
    source.set_color_mode(ColorMode::Indexed);
    source.import_palette(vec![CLEAR, RED, BLUE]).unwrap();
    source.set_pixel(0, 0, 0, RED);
    source.layers[0].link_duplicates = true;
    source.add_frame(0, true);
    let draft = PaletteDraft::new(&[json!({
        "op":"palette-adjust","slots":[1],"space":"rgb","delta":[10,0,0]
    })])
    .unwrap();
    let preview = draft.preview(&source).unwrap();
    let layer = &preview.document.layers[0];
    assert_eq!(layer.cels[1][0], [110, 0, 0, 255]);
    assert!(layer.cels[0].shares_storage(&layer.cels[1]));
    assert_eq!(
        layer.cel_meta[0].artwork_link,
        source.layers[0].cel_meta[0].artwork_link
    );
}

#[test]
fn preview_cancels_in_core_without_mutating_the_source() {
    let mut source = rgba_document();
    for _ in 0..16 {
        source.add_frame(0, true);
    }
    source.frame_palettes = vec![source.palette.clone(); source.durations.len()];
    let before = source.clone();
    let draft = PaletteDraft::new(&[json!({
        "op":"palette-adjust","slots":[0],"space":"rgb","delta":[10,0,0],"recolor":true
    })])
    .unwrap();
    let calls = Cell::new(0);
    let failure = draft
        .preview_until(&source, &|| {
            calls.set(calls.get() + 1);
            calls.get() > 10
        })
        .err();
    assert!(failure.as_deref().unwrap().contains("cancelled"));
    assert_eq!(source, before);
    assert_eq!(
        draft.preview(&source).unwrap().document.palette[0],
        [110, 0, 0, 255]
    );
}

#[test]
fn empty_draft_is_an_identity_and_honors_cancellation() {
    let source = rgba_document();
    let draft = PaletteDraft::new(&[]).unwrap();
    assert_eq!(draft, PaletteDraft::default());
    let preview = draft.preview(&source).unwrap();
    assert_eq!(preview.document, source);
    assert_eq!(preview.slot_map, [0, 1, 2]);
    assert!(draft.preview_until(&source, &|| true).is_err());
}

#[test]
fn preview_cancels_during_validation_of_empty_and_no_op_drafts() {
    let mut source = rgba_document();
    for _ in 0..16 {
        source.add_frame(0, true);
    }
    source.validate().unwrap();
    let before = source.clone();
    for draft in [
        PaletteDraft::default(),
        PaletteDraft::new(&[json!({"op":"palette-swap","first":0,"second":0})]).unwrap(),
    ] {
        let calls = Cell::new(0);
        let failure = draft
            .preview_until(&source, &|| {
                calls.set(calls.get() + 1);
                calls.get() > 4
            })
            .err();
        assert!(
            failure
                .as_deref()
                .is_some_and(|error| error.contains("cancelled"))
        );
        assert_eq!(source, before);
    }
}

#[test]
fn draft_rejects_non_palette_operations_before_evaluation() {
    assert!(PaletteDraft::new(&[json!({"op":"convert-rgb"})]).is_err());
    assert!(PaletteDraft::new(&[json!({"op":null})]).is_err());
    assert!(
        PaletteDraft::default()
            .with_command(json!({"op":"add-layer"}))
            .is_err()
    );
}

#[test]
fn draft_and_automation_share_the_command_count_limit() {
    let source = rgba_document();
    let command = json!({"op":"palette-layout","cells":[]});
    let commands = vec![command.clone(); 1024];
    let draft = PaletteDraft::new(&commands).unwrap();
    assert_eq!(
        draft.preview(&source).unwrap().document,
        apply_command_batch(&source, &json!({"commands":commands})).unwrap()
    );
    assert!(draft.with_command(command.clone()).is_err());
    let oversized = vec![command; 1025];
    assert!(PaletteDraft::new(&oversized).is_err());
    assert!(apply_command_batch(&source, &json!({"commands":oversized})).is_err());
}
