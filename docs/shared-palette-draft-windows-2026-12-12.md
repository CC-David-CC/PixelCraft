# Shared palette draft refactor — Windows, 2026-12-12

PR #32 now uses one palette draft evaluator above the existing color engine. The core model,
storage logic, dependencies and lockfile are unchanged from `06920cf`.

## What became simpler

`pixelcraft_automation::palette_draft::PaletteDraft` owns an immutable, bounded ordered request.
Its preview returns the candidate document, the exact request that produced it, and a mapping
from original swatch slots to candidate slots. Both editors evaluate this same request for
preview and Apply. The four palette operations use the same parser/executor as CLI/MCP batches.

Desktop no longer maintains a speculative working document, manually mirrors swap effects,
keeps its own slot mapping, or snapshots a rollback document. Workers receive the source,
request and cancellation token instead of a cloned UI object. A rejected structural proposal
leaves the accepted request/preview intact. Apply requires an evaluated result for the current
controls. Consecutive board moves coalesce; swaps and arrangements remain ordering barriers.

Mobile no longer creates a temporary editing session and Undo history to preview changes.
Preview and Apply share evaluation/admission checks, and swatch tracking consumes the server's
mapping instead of replaying swap rules in Dart. The dialog uses one preview request path;
failed proposals do not replay the accepted draft merely to restore its pixels.

The UI adapters still own controls, debounce/cancellation, textures and lifecycle checks. They
retain the source and evaluated result needed for non-destructive preview and one-step Undo.
This is a small request/result interface, not a new general transaction framework, handle
registry, thread pool or replacement color engine.

## Review fixes

- Check mobile deadlines after admission/encoding and again before the first history mutation.
  Palette-only and mixed command batches use the same commit-boundary check.
- Recheck the mobile Apply predicate inside its callback so an old callback cannot bypass a
  pending preview or invalid input.
- Treat autosave/save/export/playback-information replies as metadata publication. They update
  document status without replacing an accepted preview for the same target. A genuine target
  change still refreshes committed pixels. This fixes a reproduced autosave interaction on
  both successful and failed recovery extraction; save acknowledgement still clears dirty state.
- Preserve the previous valid image after a rejected immutable preview only when session,
  revision, frame, layer and dimensions still match. Otherwise resynchronize the document.

Both legacy JSON and opt-in binary preview formats remain available. `slot_map` in preview
metadata and `palette_slot_map` in palette-only Apply's ordinary state reply are additive fields.
Existing clients can ignore them. Existing command schemas, document formats and resource
limits remain; no new dependency is required.

## Windows verification

- Rust workspace/all targets: **903 passed, 0 failed, 18 optional tests ignored**.
- Warning-denied Clippy, Rust formatting and diff checks passed.
- Flutter: **70 passed**, including the actual Windows DLL/worker preview loop and controller
  applying an indexed swap followed by an adjustment while tracking the original drawing slot.
  Flutter analysis and formatting checks passed.
- Regression coverage includes request identity, batch parity, composed slot mapping, linked
  rasters, duplicate indexed/RGBA entries, short frame palettes, transparency, invalid intermediate
  layouts, cancellation, rejection recovery, deadline atomicity, stale Apply and autosave.
- Both original day/night projects passed the shared-draft artwork-preserving swap across all
  24 frames, native save/reopen equality, PNG/GIF export, ASE round trips and two ordered GUI
  cache/playback loops. Their source hashes are unchanged. Outputs went to disposable test paths.
- A freshly built Windows executable rendered a startup screenshot and exited normally with
  an isolated test home. Large/small desktop views and phone/tablet Flutter renders, including
  256-color palettes, were visually inspected for control visibility and clipping.

Screenshots: [desktop painting picker](screenshots/palette-painting-spatial-windows.png),
[small desktop dialog](screenshots/palette-editor-small-windows.png),
[phone-sized 256-color palette](screenshots/palette-phone-256-widget.png).

Independent task and broad code reviews and source-security rechecks found no remaining
actionable findings after the fixes above. Review scope is this refactor since `06920cf` and
its relevant shared paths; the previous full PR review is documented separately. Security
checks were source-only, with normal development execution reported separately. Linux, macOS,
physical Android devices and physical display frame rates were not validated by this run.

The tests exercise the existing interface design. A normal mobile painting spatial picker
and collapsible swatch selection remain optional usability followups from the earlier review.
