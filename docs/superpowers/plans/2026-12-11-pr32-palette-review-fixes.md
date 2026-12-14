# PR #32 palette review fixes

Preserve the shared Rust palette operations, authored index identity, revision-bound drafts,
cancellation, allocation budgets, and one-step undo. Follow the confirmed request in issue #31:
group RGB/HSL adjustments, deliberate artwork swap semantics, and useful manual color organization.

1. Reproduce desktop click-then-drag and sparse indexed allocation failures in regression tests.
2. Fix drag lifecycle and account for actual sparse block growth before allocation; preserve
   stale-cache, duplicate-slot, background, and cancellation behavior.
3. Preserve mobile drafts through geometry changes, initialize from the active drawing swatch,
   expose precise adjustment/reset controls and a visible preview, and clarify active vs selected.
4. Return palette previews as bounded binary pixels with small metadata, avoid the discarded
   second composite, and exercise buffer ownership/protocol validation.
5. Check the normal painting picker and optional spatial board, inspect responsive renders,
   and keep terminology explicit about palette-only and artwork-recolor modes.
6. Run focused tests, Windows workspace checks, independent code/security review and fix loops.
   Report source-only security limitations and any untested platform explicitly.

Reference workflows: GrafX2's block color edits and swap/X-Swap distinction; Aseprite's
RGB/indexed semantics. Keep the current bounded similarity heuristic; no broad draft-system
rewrite or neighborhood optimizer is warranted for these fixes.
