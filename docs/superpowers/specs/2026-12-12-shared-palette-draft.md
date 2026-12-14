# Shared palette draft and preview interface

The user approved consolidating palette draft/preview behavior into one shared interface,
keeping the existing color engine, testing on Windows, reviewing/fixing, and pushing PR #32.

Implement a small `pixelcraft_automation::palette_draft` interface above the existing model
operations. A `PaletteDraft` is a bounded ordered palette-command request. It evaluates
against an immutable source and returns `PalettePreview { document, slot_map, draft }`.
The returned draft associates a result with its exact request. Parsing and execution of
the four palette operations are shared with normal CLI/MCP command batches.

Desktop keeps the immutable source, accepted draft and evaluated preview. Structural changes
are proposals accepted only after successful evaluation; remove the speculative working
document, hand-written palette-swap mirroring, slot-map mirroring, rollback snapshot and
construction of an entire UI object for the worker. Rendering/generation cancellation remain
desktop responsibilities. Keep controls responsive and stale Apply impossible.

Mobile preview directly evaluates the same interface; it must not create a temporary session
and Undo entry. Mobile Apply uses the same evaluator before one normal commit. Preserve
revision/deadline, command/packet, document/raster and encoded-output budgets. Preserve the
existing JSON and opt-in binary preview ABI. Client state is presentation/request state;
accepted operation changes and error recovery share one request path instead of replaying
failed proposals and duplicating draft rollback logic.

Core model operations and storage planning remain unchanged. No generic transaction framework,
new thread pool, new draft registry/handles, or dependency is needed. Existing native format,
CLI/MCP schemas and Undo behavior remain compatible.

Prove preview/Apply parity, unchanged source/history on errors/cancel, duplicate indexed slots,
short frame palettes, transparent slots, linked storage, current request identity, slot mapping,
stale revision, mobile bounds, rapid edits, failed proposals and responsive visual controls.
Run Windows workspace/Clippy/Flutter checks, real DLL previews and both original project tests.
Use independent code and source-security review/fix loops and record runtime/platform limits.
