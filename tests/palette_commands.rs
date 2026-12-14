use pixelcraft::{automation, model::*};
use serde_json::json;
#[test]
fn palette_automation_bulk_is_atomic_and_preserves_revision_checks() {
    let mut d = Document::new(1, 1);
    d.import_palette(vec![CLEAR, [100, 0, 0, 255]]).unwrap();
    let packet = json!({"revision":automation::document_revision(&d),"commands":[{"op":"palette-adjust","slots":[1],"space":"rgb","delta":[10,0,0],"recolor":false}]});
    let out = automation::apply_commands(&d, &packet).unwrap();
    assert_eq!(out.palette[1], [110, 0, 0, 255]);
    assert_eq!(d.palette[1], [100, 0, 0, 255]);
    assert!(automation::apply_commands(&out, &packet).is_err());
    assert!(automation::apply_command_batch(&d,&json!({"commands":[{"op":"palette-swap","first":0,"second":1,"preserve_artwork":true},{"op":"palette-adjust","slots":[999],"space":"rgb","delta":[1,0,0]}]})).is_err());
}
#[test]
fn palette_layout_commands_validate_entire_layout() {
    let d = Document::new(1, 1);
    let out = automation::apply_command_batch(
        &d,
        &json!({"commands":[{"op":"palette-layout","cells":[[-1,-1]]}]}),
    )
    .unwrap();
    assert_eq!(out.palette_cell(0), [-1, -1]);
    assert!(
        automation::apply_command_batch(
            &d,
            &json!({"commands":[{"op":"palette-layout","cells":[[0,0],[0,0]]}]})
        )
        .is_err()
    );
}

#[test]
fn palette_inspection_reports_effective_positions_for_automation() {
    let mut d = Document::new(1, 1);
    d.move_palette_cell(1, [-1, -2]).unwrap();
    d.reorder_palette(1, 2).unwrap();
    let info = automation::inspect(&d);
    assert_eq!(info["palette_layout"][2], serde_json::json!([-1, -2]));
}
