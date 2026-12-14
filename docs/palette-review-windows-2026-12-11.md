# Palette review fixes — Windows, 2026-12-11

PR #32 retains the shared Rust implementation and its transactional edits. The review fixes
focus on correct sparse storage estimates, predictable interaction, and smaller mobile previews.

## Changes

- Desktop board drags begin from the current press and clear on release. A click on one swatch
  no longer prevents dragging another.
- Indexed allocation preflight accounts for blocks that can actually become materialized.
  Shared index planes are scanned for usage once. Identical effective indexed replacements
  reuse linked rasters despite unrelated frame palette differences. Short frame palettes that
  require legacy color fallback retain their full palette identity.
- Sparse tiles traverse stored pixels unless clear-pixel expansion requires an index scan.
  Cancellation, the existing storage ceiling, and atomic commit remain in force.
- Desktop Document palette offers Grid/Spatial painting views with authored slot identity,
  duplicate-color selection, modifiers, and secondary-color selection preserved.
- Desktop has an in-dialog preview, effect summary, active-anchor label and disabled swap hints.
- Mobile keeps drafts through rotation, resize and keyboard changes, starts from the drawing
  color, and adds precise numeric RGB/HSL offsets and Reset. Preview and commit controls stay
  visible; active swatch semantics are separate from multi-selection.
- The mobile worker opts into a single owned binary preview packet and avoids a discarded
  second composite. Legacy FFI JSON previews remain supported.

## Verification

Windows Rust workspace/all-targets: **884 passed, 0 failed, 17 optional tests ignored**.
Rust formatting and Clippy with warnings denied passed. Flutter analysis passed and
**63 tests passed**, including a Windows DLL/worker test issuing 80 consecutive previews.

The added regressions were observed failing before their fixes: click-then-drag, unused sparse
indexed slots, linked dense palette variants, sparse tile traversal, short-frame fallback reuse,
mobile draft/precision/preview controls, and binary packet handling. Existing oversized clear
expansion, stale caches, duplicate slots, cancellation and atomicity checks still pass.

Both original day/night projects passed read-only native save/reopen, all-frame rendering,
PNG/GIF export and ASE round trips. Their SHA256 values remained unchanged. The projects have
480×270 canvases, 24 frames, and 23/34 layers respectively.
Both also completed two ordered GUI cache/playback loops (48 frame presentations each)
without changing their authored documents. This verifies presentation ordering/cache progress,
not physical display frame rate. A fresh Windows desktop build launched, rendered a startup
screenshot, and exited normally using an isolated test home.

A bounded Windows debug-build check at 256×256 produced **1,054,495 bytes** for the legacy
JSON preview and **268,070 bytes** for the binary preview, a **74.6% reduction**. This is a host
payload measurement, not a phone responsiveness or physical display frame-rate claim.

Rendered real widget trees were visually inspected at desktop 1000×760 and small 683×384
at 1.25 DPI, and Flutter 360×640, 915×412, 1280×800, including 256-color palettes. These are component
render/interaction checks on Windows, not physical Android device tests.

- [Desktop painting picker](screenshots/palette-painting-spatial-windows.png)
- [Small desktop dialog](screenshots/palette-editor-small-windows.png)
- [Phone-sized 256-color widget render](screenshots/palette-phone-256-widget.png)

## Ease of use and implementation choices

[GrafX2's palette workflow](https://grafx2.gitlab.io/grafX2/htmldoc/grafx2_56.html) supports
group adjustments and distinct color/artwork swaps. [Aseprite's color-bar semantics](https://aseprite.org/docs/color-bar/)
explain why RGB palette editing and indexed artwork recoloring need different summaries. The
current UI makes that distinction explicit instead of changing RGB artwork unexpectedly.

Keep manual organization as the main workflow. [OKLab](https://bottosson.github.io/posts/oklab/)
provides useful perceptual distances, but ordering rings around one anchor is a deterministic
suggestion, not a guarantee that every neighboring pair is artistically harmonious. A new
global optimizer or general draft framework would add complexity without fixing these defects.

[Flutter's isolate guidance](https://docs.flutter.dev/perf/isolates) supports keeping native work
on the existing worker. The bottleneck addressed here was avoidable serialization and repeated
work, not a need for another thread pool.

A useful next improvement is a shared read-only spatial picker for normal mobile painting.
It should reuse coordinate layout and slot selection without inheriting the palette editor's
draft/movement state. Collapsible swatch selection would also reduce scrolling with256colors
on small phones. These are usability followups, not claims that physical-device testing passed.

## Review scope

Independent code review covers the complete PR production-source delta and relevant shared
dependencies. Security review covers the PR's document/storage, automation/MCP, desktop and
Flutter/FFI trust boundaries. Security work is source-only: no OS-enforced security execution
sandbox was available on this Windows host. Ordinary development tests above are separate
evidence. Linux, macOS and physical Android interaction are not validated by this Windows run.

The final independent code pass and source security passes reported no confirmed remaining
findings in that scope. Post-fix coverage review and a distinct final-clean security critic
reported no missing or reassigned review units. This is scoped review evidence, not a guarantee
that the application has no possible bugs or vulnerabilities.
