# Palette editor layout — Windows, 2026-12-12

The approved mockup replaces the crowded desktop palette dialog with a fitted board, compact adjustment controls, a persistent footer and a responsive movable window. The shared palette draft evaluator and core storage semantics remain the foundation.

## Reproduction

Before implementation, the real board rendering regression painted only 56 of 256 swatches completely inside its clipping rectangle. An artwork-preserving swap also materialized the old diagonal default positions instead of the compact displayed positions. Both regressions were observed failing before the implementation.

The full-window regression uses 256 unarranged colors rather than the previous six-color custom layout. It checks every swatch rectangle, the board, and Apply/Cancel/Reset at wide and narrow logical sizes and native DPI values. A separate regression shrinks and expands the same live editor viewport.

## Review fixes

- Preserve keyboard focus after clicking a swatch and across repeated arrow-key moves.
- Expose swatch activation through AccessKit while keeping hexagonal pointer hit testing.
- Drop into the cell under the release pointer, including off-center grabs after zoom and pan.
- Follow the active swatch through artwork-preserving swaps using the shared preview slot maps.
- Reserve the artwork thumbnail width beside long names. Limit display names to 128 Unicode
  scalar values plus an ellipsis before text shaping, leaving stored metadata unchanged.
- Give slider tracks sufficient contrast in both themes and outline transparent cells.

## Validation

The final complete Windows run passed **910 tests, 0 failed**, with 18 optional tests skipped;
warning-denied Clippy, formatting, whitespace checks and the desktop build passed. Twelve new palette screenshots cover Board and Grid with
256 colors, wide/narrow windows, light/dark themes and DPI values 1, 1.25 and 1.5. The parent
visually inspected the final rendered images and the initial running native Windows palette
editor. The corrected native build was then launched; final native input automation could not
obtain input geometry. The idle-growth fix is verified through actual egui frame rendering.

Independent code and source-only security reviews found no remaining issues in the UI changes
after fixes. No security runtime probes were run: the audit skill's required execution sandbox
was unavailable. The ordinary Windows development tests above are separate from that review.

The live check exposed a sizing feedback bug: the body/footer allocation exceeded
available height by two pixels, so egui expanded the window every idle frame. A new regression
reproduced growth between frames 2 and 3. The footer and separator are now measured first;
the panes use the remaining area instead of estimating footer height. The stability regression
and the full suite pass after this fix. Manual resizing is retained. A late Apply guard also
prevents the footer-first evaluation order from committing a preview after a same-frame edit.

![Fitted 256-color desktop board](screenshots/palette-editor-fitted-256-windows.png)

![Stacked editor at a small logical viewport](screenshots/palette-editor-stacked-256-windows.png)

Reproduce the normal checks with Rust 1.95.0 and installed dependencies:

```text
cargo +1.95.0 test --workspace --all-targets --offline --locked
cargo +1.95.0 clippy --workspace --all-targets --offline --locked -- -D warnings
cargo +1.95.0 fmt --all -- --check
cargo +1.95.0 build --bin pixelcraft --offline --locked
```

Set `PIXELCRAFT_DISCOVERY_REVIEW_DIR` to an output directory and run the desktop test
`full_palette_editor_fits_all_colors_and_keeps_footer_visible` to regenerate the twelve images.
Run `palette_editor_does_not_grow_while_idle_after_opening` for the reported sizing regression.
This change is desktop-only; Flutter source, the shared evaluator, core formats and dependencies
are unchanged. Linux runtime testing was not performed in this Windows task.
