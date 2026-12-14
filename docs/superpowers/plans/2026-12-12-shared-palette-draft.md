# Shared Palette Draft Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** One shared palette draft evaluator with simpler desktop/mobile adapters, preserving the core and existing editing behavior.

**Architecture:** Add a bounded request/result interface in the automation crate, which already owns shared command parsing. Move palette command execution there; desktop and FFI call it directly. UI adapters own controls, worker/render lifecycle and revision acceptance, not duplicate palette semantics.

**Tech Stack:** Rust1.95.0, egui desktop, Flutter3.47.9/Dart3.13.7, existing bounded C ABI. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-12-shared-palette-draft.md`

## Global Constraints

- Keep core model palette/color/storage operations unchanged.
- Preserve CLI/MCP schemas and existing JSON/binary preview ABI.
- Preserve native source files and the two pre-existing untracked comparison documents.
- Keep previews private, Apply atomic and one Undo, with cancellation/revision/resource guards.
- Shared maximum1024 commands matches existing automation batches; mobile32 commands/64KiB remain.

## Review Focus

- Failed structural proposals retain the prior valid draft and recoverable controls.
- A successful result from an older request must never enable Apply for newer controls.
- Palette-animated/duplicate-color indexed documents retain original slot identities.
- Preview and Apply enforce the same mobile admission/resource checks.
- Deadlines/revision changes/cancellation reject without mutation or extra history.

### Task1: Shared interface

Files: add `crates/pixelcraft-automation/src/palette_draft.rs`, update `src/lib.rs`, add module tests.
- [x] Write/run failing contract tests for parity, slot mapping, failure/cancel and allowlist/count.
- [x] Implement `PaletteDraft::{new,commands,with_command,preview,preview_until}` and result.
- [x] Extract existing four palette command cases into one shared executor used by batches.
- [x] Run focused automation/core regression tests and review the task.

### Task2: Desktop adapter

Files: `crates/pixelcraft-desktop/src/palette_editor.rs`, relevant UI tests.
- [x] Add/run failing stale-result/proposal recovery and Apply parity tests.
- [x] Replace mirrored working/rollback/swap/map state with accepted draft and shared preview.
- [x] Send only source/request/cancellation token to workers; retain responsive rendering.
- [x] Run desktop tests and render/inspect large/small palette views.

### Task3: FFI/mobile adapter

Files: `crates/pixelcraft-ffi/src/commands.rs`, `lib.rs`, Flutter palette dialog/controller tests as needed.
- [x] Add/run failing direct-preview/no-history/Apply parity and failed-proposal tests.
- [x] Share mobile admission then invoke the draft interface for preview and palette-only Apply.
- [x] Remove temporary editing sessions and redundant client failure replay/rollback state.
- [x] Preserve both preview encodings, slots and stale-document/error behavior; test real DLL.

### Task4: Verification and review

- [x] Run fmt, warning-denied Clippy, full Windows workspace and Flutter tests/analyzer.
- [x] Exercise both original day/night projects read-only and inspect responsive UI renders.
- [x] Run independent code/security reviews, fix confirmed issues and repeat until clean.
- [x] Record what became simpler and review/platform limits; commit/push to existing PR #32.
