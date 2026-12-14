# Palette workflows validation — issue #31

The [2026-12-12 shared-draft refactor results](shared-palette-draft-windows-2026-12-12.md)
cover the subsequent consolidation and its Windows review/fix loop.

For the subsequent Windows review/fix run, see [2026-12-11 results](palette-review-windows-2026-12-11.md).
The platform exclusions below describe the original December1 validation, not that later run.

Validated on 2026-12-01 on branch `feature/palette-batch-editing-spatial-organizer`.

## Automated checks

| Check | Result |
| --- | --- |
| `cargo test --workspace` | 876 passed, 0 failed, 16 existing optional fixture/benchmark tests ignored |
| `cargo +1.95.0 clippy --workspace --all-targets -- -D warnings` | Passed |
| `cargo fmt --all -- --check` | Passed |
| Flutter analysis | No issues |
| `flutter test --concurrency=1` | 49 passed |
| Linux desktop development build | Passed |
| Android debug APK build | Passed; shared Rust libraries built for x86_64 and arm64-v8a |

Regression coverage includes RGB clamping, HSL hue wrapping and alpha, duplicate indexed entries, frame-specific colors and stale raster caches, linked/sparse cels, shared and legacy tiles, hidden/off-canvas artwork, exact simultaneous RGBA replacements, conflicting duplicate rejection, transparent-slot swaps, grayscale restrictions, stale revisions, cancellation and allocation preflight before clear-pixel expansion. Neutral adjustments do not rewrite artwork or create edits.

Layout tests cover native round trips and old files without layout metadata, bounded untrusted input, cell collisions, default/partial layouts, palette permutations, ramp insertion/removal and transparent-slot conversion. Automation inspection exposes effective positions for safe subsequent edits.

Desktop tests exercise preview/Cancel, one-step Undo/Redo, stale edits, preserving a free-picked drawing color, GPU texture bounds, canvas edit blocking and a reachable footer at 1366×768 and 1920×1080 with 100%, 125%, 150% and 200% scaling. Android tests cover touch selection, Cancel, empty selection, invalid-operation recovery, short/long frame palettes, nested-dialog invalidation and drawing-color tracking.

The Android interaction tests now wait for observable editor completion and pump delayed image cleanup instead of assuming native decoding finishes after a fixed 50 ms. The existing assertions for drawing safety, pressure and Zen remain intact.

## Runtime and visual checks

- **Linux desktop:** OpenGL software rendering in an isolated X11 display. Inspected light and dark dialogs at 1920×1080. Verified the spatial view, readable sliders, fixed Apply/Cancel footer and drag movement to Q = −1, R = 0. Applied the draft and exercised Undo. The preview remains separate from committed artwork.
- **Tablet emulator:** Pixel Tablet API 35, 2560×1440. Opened the palette editor, selected two colors, previewed a relative red-channel offset of 44, applied it and verified Undo became enabled. Undo restored the prior state and enabled Redo.
- **Phone emulator:** Pixel 7 API 35, 1080×1920. Opened the editor from Colors and layers, switched to the spatial board, scrolled to the precise movement controls and moved the anchor left. Apply succeeded. The native recovery project was reopened by the desktop CLI and retained cell 0 at `[-1, 0]`. Automatic arrangement was then confirmed and applied on the phone; reopening its native project retained that anchor and moved the nearest neighbor to `[-2, 0]`.

Screenshots are actual application captures:

- [Desktop spatial palette, dark](screenshots/palette-desktop-dark.png)
- [Android phone palette editor](screenshots/palette-android-phone.png)
- [Android tablet palette editor](screenshots/palette-android-tablet.png)

## Review

An independent code/security review and targeted rechecks found and resolved allocation preflight gaps, duplicate-color ambiguity, authored-index/frame-cache handling, optional-layout migrations, preview worker cancellation and texture bounds, active drawing-color preservation, Android draft/route races, and frame-palette length differences. The last indexed-background duplicate-CLEAR case was reproduced with a bounded regression and verified by the reviewer. A subsequent canvas-blocking regression also passes.

## Scope and limits

Physical Android hardware, Windows and macOS were not exercised for this change. Phone/tablet runtime checks used emulators. Spatial layout is native `.pixel` metadata; other formats do not retain it. Global palette editing targets shared/base slots and preserves frame-only extras. Automatic arrangement is a deterministic OKLab similarity suggestion, not an artistic harmony optimizer. Existing Android document, command and allocation budgets remain in force.

## Linux follow-up, 2026-12-13

See [latest Linux review and validation](palette-review-linux-2026-12-13.md) for the PR update review, sparse-fallback fixes, 915 Rust tests, 70 Flutter tests, desktop rendering and Android emulator checks.
