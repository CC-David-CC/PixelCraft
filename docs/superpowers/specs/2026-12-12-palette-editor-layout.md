# Palette editor layout

Approved target: the compact palette mockup shown at localhost:8768. Replace the clipped, vertically crowded editor with a movable, resizable window. A fitted honeycomb or grid occupies the main pane, adjustment controls occupy a narrow right pane, and small windows stack the panes. Keep Apply, Cancel, and Reset outside scrolling content. Provide Fit, zoom, and pan, concise selection feedback, an active swatch, RGB/HSL adjustments, an artwork thumbnail, and collapsed Organize actions.

Preserve the shared PaletteDraft evaluator, asynchronous preview cancellation, exact-request Apply guards, one Undo on Apply, and no mutations on Cancel or neutral Apply. Keep core palette coordinate and file-format semantics unchanged. Unarranged palettes may use a compact desktop presentation; explicit authored positions must remain intact. Materialize displayed cells only when a structural editing action requires it.

Validate a full 256-color palette at wide and narrow sizes and high DPI. Verify transformed selection and dragging, custom layouts, footer reachability, preview/Cancel/Undo behavior, and canvas input blocking. Inspect rendered screenshots before completion.
