# Desktop dialog dimming validation

Branch: `fix/consistent-desktop-modal-dimming`, based on `4f0fc66` (v0.13.0).

## Change

The editor stays enabled for rendering rather than receiving egui's global disabled-opacity treatment. Shared dialogs and modal Windows register with a frame coordinator that paints one backdrop before the active dialog: black alpha 48 in dark mode and 80 in light mode. Inactive dialogs, floating reference windows, artwork and custom controls sit below it. Genuine disabled controls retain their own styling.

Transparent full-screen hit targets block background pointers; application guards block shortcuts. The first modal pass clears pointer input and relinquishes editor focus before the new hit target has previous-pass history. Canvas/Sprite size, tile conversion and visible workspace recovery are included in those guards. Only the interactive rotation studio itself is exempt from blocking; opening another dialog during rotation still blocks the background.

Window title IDs and saved positions are preserved. Unchanged dialogs are not repeatedly raised above their own dropdowns. Existing shared close, Escape, backdrop dismissal and header dragging behavior is retained; modal Windows retain their existing dismissal rules.

## Automated checks

Run with Rust 1.95.0 on Linux:

```sh
cargo +1.95.0 test --workspace --locked
cargo +1.95.0 clippy --workspace --all-targets --locked -- -D warnings
cargo +1.95.0 fmt --all -- --check
```

Results: **925 passed, 0 failed, 17 ignored** across the workspace, including **426 passed, 9 ignored** in the desktop library suite. Strict Clippy and formatting checks passed. The ten-capture visual render test passed separately.

Ten new regression tests cover opaque editor colors and a single theme-aware backdrop across New, Settings, palette and About; first-pass clicks; background canvas protection; nested modal order and dismissal; active ComboBox selection; keyboard shortcut blocking for sizing, conversion and recovery; root keyboard focus and Escape dismissal; rotation plus another dialog; and floating companions plus genuine disabled styling. Existing conversion worker/Undo, settings navigation, header dragging and backdrop tests also run in the desktop suite.

## Visual checks

Rendered the actual egui widget tree and inspected ten software-rasterized captures:

- 1920×1080: New, palette editor, About, and Help over About, each in dark and light mode.
- 1366×768: palette editor in dark and light mode; header, controls and footer remain reachable.

The inactive editor and lower About window receive one uniform backdrop. The active content stays clear. The palette has the same background treatment as ordinary dialogs. The small-window palette footer remains visible.

Reproduce the captures with:

```sh
PIXELCRAFT_UI_REVIEW_DIR=/tmp/pixelcraft-modal-review \
PIXELCRAFT_UI_REVIEW_SCENE=new-dialog,palette-dialog,about-dialog,nested-dialog,small-dialog \
cargo +1.95.0 test -p pixelcraft-desktop --locked \
  rendered_editor_themes_scaling_and_menu_snapshots -- --nocapture
```

## Review and limits

Independent code/security review found and resolved missing studio shortcut guards and the overly broad rotation exemption. No confirmed findings remain. The change adds no dependencies, file access, network access or Android/CLI/MCP behavior.

Visual evidence comes from the real desktop renderer exercised headlessly on Linux, not an OS-level screenshot or native-window test. Windows/macOS execution and native accessibility/focus integration were not independently tested here. Existing fixture-dependent and platform-dependent ignored tests remain ignored.
