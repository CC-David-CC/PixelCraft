# Palette editor layout implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox syntax for tracking.

**Goal:** Implement the approved uncluttered, responsive desktop palette editor.

**Architecture:** Keep shared palette evaluation and core formats unchanged. Isolate bounded board geometry and interactions from the window presentation. Use compact presentation for unarranged palettes and preserve authored layouts.

**Tech Stack:** Rust, egui, existing software screenshot harness, Windows.

- [x] Add failing geometry and interaction regressions; implement fitted board/grid, bounded zoom and pan, and layout preservation in palette_editor.rs and a focused child module if useful.
- [x] Replace the dialog presentation with a movable/resizable responsive editor, reserved footer, concise controls and collapsed Organize. Verify canvas input remains blocked.
- [x] Extend ui_discovery_tests.rs to render and assert real 256-color layouts at wide/narrow sizes and high DPI. Inspect screenshots.
- [x] Run Windows workspace tests, formatting, Clippy and build. Review code/security, fix findings, and rerun affected checks.
- [ ] Record evidence, commit and push to PR #32. Preserve unrelated untracked comparison documents.

## Decisions

- Existing isolated PR #32 worktree is retained.
- The user approved the mockup and implementation; no additional design approval is needed.
- Do not alter default core axial coordinates or migrate stored palettes merely to improve presentation.
- The user's live check exposed two pixels of content overshoot per frame. Added a failing idle-stability regression and replaced the estimated footer budget with footer-first measured layout; full Windows rerun passed 910 tests.
- Pointer release selects the discrete drop cell. Preserve the active swatch through shared returned slot maps. Bound display labels before text shaping while preserving metadata.
- Final code and focused source-only security re-reviews approved the fixes. See docs/palette-layout-windows-2026-12-12.md for evidence and limits.
