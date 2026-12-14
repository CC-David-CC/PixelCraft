# Palette Workflows Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Deliver issue #31 palette editing and organization on desktop and Android.

**Architecture:** Shared Rust operations own palette transformations, recoloring and spatial layout. Desktop egui and Android Flutter provide previews and controls through those operations; automation and FFI expose the same validated commands.

**Tech Stack:** Rust/Cargo, serde, egui/eframe, Flutter/Dart, Android emulator.

**Spec:** docs/superpowers/specs/2026-12-01-palette-workflows-design.md

## Global Constraints
- Preserve existing desktop, CLI/MCP and Android behavior.
- Preview from an immutable snapshot; Apply creates one Undo step; Cancel changes nothing.
- Transform each frame palette from its own original values.
- Preserve transparent slots, alpha, duplicate indices, sparse/linked cels and tilesets.
- Spatial positions are independent of palette order; native metadata is optional and backward compatible.
- Mobile bulk commands allow up to 256 slots and enforce existing allocation budgets.
- Do not alter release signing, identifiers or secrets.

## Review Focus
- Concurrent live-editor changes invalidate previews instead of overwriting newer work (Task 3).
- Duplicate colors at different slots and different frame palettes remain distinct (Task 1).
- Invalid or oversized layout data fails before allocating unbounded memory (Task 2).
- Mobile Cancel, rotation and navigation discard preview state safely (Task 4).
- Imported palettes and slot permutations cannot attach saved positions to the wrong color (Task 2).

---

### Task 1: Atomic shared palette adjustments and swaps
**Files:** create `crates/pixelcraft-core/src/model/palette_edit.rs`; modify `crates/pixelcraft-core/src/model.rs`; create `tests/palette_workflows.rs`.

**Interfaces:** export `PaletteAdjustment` (`Rgb { delta: [i16; 3] }`, `Hsl { hue_degrees: f32, saturation: f32, lightness: f32 }`); `Document::adjust_palette_entries(&mut self, slots: &[usize], adjustment: PaletteAdjustment, recolor_rgba: bool) -> Result<(), String>`; `Document::swap_palette_entries(&mut self, first: usize, second: usize, preserve_artwork: bool) -> Result<(), String>`.

- [x] Write failing tests: RGB clamp `[250,10,20,127] + [20,-20,0] == [255,0,20,127]`; HSL hue wrap; edits affect only selected duplicate indices; each frame retains its original palette differences; simultaneous RGBA red/blue swaps do not cascade.
- [x] Run `cargo test --test palette_workflows`; confirm missing feature failure.
- [x] Implement validation and snapshot-based transforms, rejecting empty/out-of-range slots, nonfinite HSL values and conflicting RGBA mappings. Clamp saturation/lightness to 0–1 and wrap hue. Recoloring swaps reject the indexed transparent slot; preserving swaps reuse a complete permutation.
- [x] Add and pass tests for transparent/background layers, sparse/linked cels, off-canvas pixels, tilesets and atomic rejection. Avoid repeated full-document passes per selected swatch.
- [x] Run `cargo test --test palette_workflows --test editor_expansion --test indexed_tile_slots`; review and commit this batch.

### Task 2: Saved spatial board and automatic arrangement
**Files:** create `crates/pixelcraft-core/src/model/palette_layout.rs`; modify `crates/pixelcraft-core/src/model.rs`, `crates/pixelcraft-core/src/model/palette_tools.rs`, `crates/pixelcraft-core/src/model/palette_span.rs`, native format representation used by `crates/pixelcraft-core/src/formats.rs`; extend `tests/palette_workflows.rs` and `tests/native_project_acceptance.rs`.

**Interfaces:** optional `Document::palette_layout: Vec<Option<[i16; 2]>>` using axial hex coordinates; `Document::move_palette_cell(&mut self, slot: usize, cell: [i16; 2]) -> Result<(), String>`; `Document::arrange_palette_around(&mut self, anchor: usize) -> Result<(), String>`; shared layout normalization for imports and permutations.

- [x] Write failing tests for save/reopen, old documents without metadata, duplicate cell rejection, 256-entry and ±256-coordinate bounds, permutation identity, and deterministic anchored arrangement.
- [x] Run `cargo test --test palette_workflows --test native_project_acceptance`; confirm expected failures.
- [x] Implement bounded optional metadata and manual placement. Preserve unaffected positions for insert/delete; reset on full import; remap positions through all palette permutations and ramp-span replacement.
- [x] Implement deterministic perceptual-distance ordering using a local documented color conversion without a new dependency; fill hex rings around the unchanged anchor, breaking ties by slot. Automatic arrangement replaces other cells explicitly, allowing UI confirmation and one Undo.
- [x] Run the two test targets plus workspace compatibility tests; review and commit this batch.

### Task 3: Desktop editing and board
**Files:** create `crates/pixelcraft-desktop/src/palette_editor.rs`; modify module registration in `crates/pixelcraft-desktop/src/lib.rs`, palette entry points in `fluent.rs` and `productivity_ui.rs`; add desktop module tests.

**Interfaces:** a document/revision-bound `PaletteEditor` snapshot with selected slots, adjustment, recolor option and transient preview; desktop methods open, draw, apply and cancel the editor using Task 1 operations and Task 2 board coordinates.

- [x] Write failing UI tests: selecting disjoint swatches, Apply as one Undo/Redo, Cancel with unchanged document, stale preview after external edits, and keyboard-accessible board movement.
- [x] Run `cargo test -p pixelcraft-desktop palette_editor`; confirm expected failures.
- [x] Implement relative RGB/HSL controls with document-wide scope label, explicit RGBA recolor option, errors, live canvas preview and safe Apply/Cancel. Add clearly labeled swap actions with descriptions.
- [x] Add optional board view with hex swatches, drag/drop, keyboard movement, selected/focus/hover states and accessible swatch names. Offer automatic arrangement with replacement confirmation.
- [x] Run desktop tests and visually check light/dark at 1366×768 and 1920×1080, including 125%/150%/200% scaling and collapsed panels; record evidence and commit this batch.

### Task 4: Automation, FFI and phone/tablet frontend
**Files:** modify `crates/pixelcraft-automation/src/batch.rs`, `crates/pixelcraft-automation/src/lib.rs`, `crates/pixelcraft-ffi/src/commands.rs`, FFI state output in `lib.rs`; create `flutter/pixelcraft_mobile/lib/widgets/palette_editor.dart`; modify mobile `editor_controller.dart` and `main.dart`; create Flutter palette editor tests.

**Interfaces:** validated `palette-adjust`, `palette-swap`, `palette-layout` and `palette-arrange` commands passed through `apply_command_batch`; Android controller sends one bulk edit packet bound to the current revision. State exposes effective frame colors and layout positions.

- [x] Write failing Rust tests for bulk command validation, stale revisions, allocation rejection and atomic failure; Flutter tests for touch multi-selection, Cancel, Apply, rotation and phone/tablet control reachability.
- [x] Run `cargo test -p pixelcraft-ffi palette` and Flutter palette tests; confirm feature failures.
- [x] Expose core operations through shared command validation and mobile allowlist, preserving packet limits and raster budgets. Keep preview requests transient rather than producing recovery saves or Undo entries.
- [x] Implement responsive sheet/dialog, selection mode, RGB/HSL controls, swap explanations and optional spatial board with touch targets and accessibility names. Cancel on rotation/navigation/document changes; retain ordinary selected drawing color correctly after Apply.
- [x] Run Flutter analyze/tests, FFI and automation tests. Build/install debug APK in Pixel 7 and Pixel Tablet API 35 emulators; visually exercise drawing, preview, Apply/Cancel, swaps, layout, rotation, save/reopen and desktop interchange. Record physical-device tests separately if no device is connected. Review and commit this batch.

### Task 5: Regression and final review
**Files:** update `README.md`, `COMPATIBILITY.md` and create `docs/palette-workflows-validation.md`; change additional implementation files only for demonstrated defects.

- [x] Run `cargo fmt --all -- --check`, workspace Clippy and `cargo test --workspace`; run Flutter analyze and full Flutter tests. Report pre-existing failures/warnings separately from introduced ones.
- [x] Verify CLI/MCP palette commands and native desktop–Android interchange, including stale revisions, malformed metadata and concurrent changes.
- [x] Perform code/security review for unbounded allocations, invalid selection/layout indices, nonfinite input, lost palette animation, preview races and undo correctness. Add regression tests before fixes and rerun affected checks.
- [x] Complete visual desktop, phone and tablet checks, documenting exact build and device/emulator used. Do not label unavailable physical-device checks as passed.
- [x] Update usage/limitations and evidence; tick completed tasks only after checks pass. Commit reviewed batches; push/PR only when requested.

## Execution
Proposed: implement inline in this session, with reviewable commits and an independent whole-branch review. This keeps the tightly shared core/UI/FFI interfaces together while retaining an independent final check.

## Completion evidence

Implemented in reviewable commits. See `docs/palette-workflows-validation.md`. The optional native layout is serialized through the existing embedded Document in ProjectV2, so no separate format wrapper change was needed. Frame/base-slot UI bounds and native-only layout persistence are documented. Integration remains on the feature branch; no push or PR was requested.
