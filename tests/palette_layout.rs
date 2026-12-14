use pixelcraft::model::*;

#[test]
fn palette_board_preserves_identity_and_rejects_collisions() {
    let mut d = Document::new(1, 1);
    d.import_palette(vec![CLEAR, [100, 0, 0, 255], [0, 100, 0, 255]])
        .unwrap();
    d.move_palette_cell(1, [3, -2]).unwrap();
    let before = d.clone();
    assert!(d.move_palette_cell(2, [3, -2]).is_err());
    assert!(d.move_palette_cell(2, [257, 0]).is_err());
    assert_eq!(d, before);
    d.reorder_palette(1, 2).unwrap();
    assert_eq!(d.palette_cell(2), [3, -2]);
    let bytes = pixelcraft::formats::encode_project(&d).unwrap();
    let restored = pixelcraft::formats::decode_project(&bytes).unwrap();
    assert_eq!(restored.palette_cell(2), [3, -2]);
    d.import_palette(vec![CLEAR, [255, 0, 0, 255]]).unwrap();
    assert!(d.palette_layout.is_empty());
}

#[test]
fn palette_board_arrangement_is_deterministic_and_keeps_anchor() {
    let mut d = Document::new(1, 1);
    d.move_palette_cell(3, [-4, -5]).unwrap();
    d.arrange_palette_around(3).unwrap();
    assert_eq!(d.palette_cell(3), [-4, -5]);
    let once = d.palette_layout.clone();
    d.arrange_palette_around(3).unwrap();
    assert_eq!(once, d.palette_layout);
    let cells = (0..d.palette.len())
        .map(|i| d.palette_cell(i))
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(cells.len(), d.palette.len());
}

#[test]
fn palette_board_rejects_untrusted_metadata_and_reads_old_documents() {
    let d = Document::new(1, 1);
    let mut value = serde_json::to_value(&d).unwrap();
    value.as_object_mut().unwrap().remove("palette_layout");
    let old: Document = serde_json::from_value(value.clone()).unwrap();
    assert!(old.palette_layout.is_empty());
    value["palette_layout"] = serde_json::json!(vec![Some([0, 0]); 257]);
    assert!(serde_json::from_value::<Document>(value.clone()).is_err());
    value["palette_layout"] = serde_json::json!([[0, 0], [0, 0]]);
    assert!(
        serde_json::from_value::<Document>(value.clone())
            .unwrap()
            .validate()
            .is_err()
    );
    value["palette_layout"] = serde_json::json!([[300, 0]]);
    assert!(
        serde_json::from_value::<Document>(value)
            .unwrap()
            .validate()
            .is_err()
    );
}

#[test]
fn palette_permutation_keeps_default_board_identity_and_short_layout_ramps_are_safe() {
    let mut d = Document::new(1, 1);
    let before = d.palette_cell(1);
    d.reorder_palette(1, 2).unwrap();
    assert_eq!(d.palette_cell(2), before);
    d.palette_layout = vec![Some([-1, 0])];
    d.replace_palette_span(2, 4, 3).unwrap();
    assert_eq!(d.palette_cell(0), [-1, 0]);
    d.validate().unwrap();
}

#[test]
fn palette_layout_migrations_keep_unselected_effective_positions() {
    let mut d = Document::new(1, 1);
    d.palette_layout = vec![Some([-1, 0])];
    let before = d.palette_cell(1);
    d.normalize_palette_layout();
    assert_eq!(d.palette_cell(1), before);
    let mut d = Document::new(1, 1);
    let tail = d.palette_cell(5);
    d.replace_palette_span(2, 4, 5).unwrap();
    assert_eq!(d.palette_cell(7), tail);
    let mut d = Document::new(1, 1);
    d.import_palette(vec![CLEAR, [255, 0, 0, 255], [0, 0, 255, 255]])
        .unwrap();
    let next = d.indexed_conversion(None, 2, None).unwrap();
    assert_eq!(next.palette_cell(0), [2, 0]);
    assert_eq!(next.palette_cell(1), [1, 0]);
}
