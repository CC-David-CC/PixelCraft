# Desktop Dialog Dimming Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Implement task-by-task, test-first.

**Goal:** Consistent desktop dialog dimming with clear active content and blocked background input.
**Architecture:** Shared modal presentation registration with one backdrop, coordinated per editor frame; preserve existing dialog bodies and companion windows.
**Tech Stack:** Rust 1.95, egui 0.36.2, existing desktop rendered tests.
**Spec:** docs/superpowers/specs/2026-12-14-desktop-dialog-dimming.md

## Global Constraints
- No new dependency or Android/CLI/MCP change; preserve existing color, file and Undo behavior.
- Backdrop alpha: dark 48, light 80. No global disabled fade; genuinely disabled controls retain styling.
- Preserve interactive rotation previews and existing modal dismissal rules.

## Review Focus
- Nested modals and active popups stay bright; only one backdrop is rendered.
- Root/companion interactions and shortcuts cannot change documents behind a modal.
- Closing a modal restores focus without an invisible blocking layer.
- Window IDs/positions, resizing and header drag remain stable.
- Newly opened or replaced dialogs cannot briefly enable background edits or retain stale scrims.

### Task 1: Shared backdrop and input policy
**Files:** fluent.rs or dedicated dialog_presentation.rs; lib.rs; palette_editor.rs; studio.rs; ui_icon_tests.rs; new ui_dialog_theme_tests.rs.
- [x] Add failing rendered tests for opaque background rendering, exactly one theme-aware scrim and clear active content for New/Settings/Palette/About.
- [x] Run regressions and observe current root fade, fixed dark alpha and missing legacy-window scrims.
- [x] Implement frame registration/one-backdrop coordination; migrate modal windows and remove root visual disabling while retaining background input blocking.
- [x] Test companion windows, nested dialogs, popups, root click/keyboard blocking and closure. Preserve interactive rotation behavior.

### Task 2: Review and validation
- [x] Render and inspect both themes, small/full-HD layouts, ordinary/palette/About dialogs, and nested/popup scenarios.
- [x] Run desktop tests, strict Clippy, formatting and full workspace tests.
- [x] Dispatch one independent whole-change code/security reviewer; fix confirmed findings and rerun affected checks.
- [x] Record evidence and limitations in docs; leave branch reviewable without publishing.

## Execution ledger
- Approved design follows the user's explicit instruction to proceed with the previously described fix.
- Ruling: use a new branch in the existing checkout; user requested a branch, not an additional worktree.

- Regression-driven refinements: a pointer click reached root New on the first Settings pass; added a transition input guard. Plain modal Windows also needed transparent full-screen hit targets. Preserved egui's Option-based Window title IDs and stopped raising unchanged dialogs so their dropdowns stay usable.
- Review fixes: included Canvas/Sprite size, tile conversion and visible recovery in modal shortcut guards; exempt only a lone interactive rotation window from transition blocking. Independent final review found no remaining confirmed code/security issues.
- Verification and platform limitations are recorded in `docs/validation/2026-12-14-desktop-dialog-dimming.md`.
