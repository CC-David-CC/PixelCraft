# Palette batch editing and spatial organizer — issue #31

Status: approved and implemented; see `docs/palette-workflows-validation.md` for verification and scope.

## Intent
Make related colors easier to edit and organize on desktop and Android, using the same Rust document operations. Address Tiktalik’s comment on #31 without forcing indexed mode or a particular cell shape on every artist.

## Approaches
The preceding feasibility discussion recommended extending the existing engine with batch editing and both swap behaviors, followed by a manual spatial board and optional automatic placement. The user requested starting that work on a new branch and testing desktop, mobile and tablet.

A desktop-only implementation would duplicate semantics when Android catches up. Replacing the linear palette with spatial storage would unnecessarily change indexed file semantics. The proposed approach keeps palette slots authoritative and stores organizer positions separately.

## Behavior
- Select contiguous or arbitrary palette entries using desktop modifiers or an explicit touch selection mode.
- Adjust selected colors by relative RGB or HSL offsets, preserving differences between shades. Label HSL distinctly from HSV. Clamp channel ranges and wrap hue.
- Preview changes from an immutable starting snapshot, rather than repeatedly transforming the last preview. Apply creates one undo entry; Cancel restores the original artwork and palette.
- Indexed edits update artwork associated with the selected indices. Duplicate colors remain distinguishable by slot.
- RGBA editing defaults to changing palette entries only. An explicit recolor-artwork option replaces exact original colors simultaneously; conflicting mappings must be rejected or resolved explicitly, never silently inferred by nearest color.
- Expose two clearly named swaps: swap colors to recolor indexed artwork, and swap palette positions while preserving artwork. Describe RGBA behavior rather than implying its pixels have palette identities.
- Add an optional spatial palette board alongside the compact existing palette. Artists can move swatches and preserve empty cells. Use a hexagonal arrangement to provide six neighbors, with accessible names, keyboard movement and touch-sized targets.
- Keep positions independent of palette order. Slot insertion, deletion and reordering migrate positions deliberately. Save layout as optional backward-compatible native project metadata; unsupported export formats do not claim to preserve it.
- Offer automatic arrangement around an artist-selected anchor using a documented perceptual color-distance heuristic. This is a suggestion, not a promise of artistic harmony. Manual placements can be restored with Undo.

## Architecture and safety
Shared core operations validate the full request before mutation. Recolor in a single pass from original indices/colors. Preserve transparent slots, alpha, frame palettes, sparse and linked cels, off-canvas pixels and indexed tilesets. Bound layout coordinates and metadata size when loading projects or receiving automation requests.

Desktop egui and Android Flutter provide responsive frontends. Expose shared commands through the existing automation layer and FFI rather than implementing separate mobile color math. Maintain existing CLI/MCP behavior and native project compatibility.

## Reviewable batches
1. Shared batch color transforms and swap semantics, with model regression tests.
2. Desktop multi-selection editing, preview, Apply/Cancel and Undo/Redo.
3. Spatial board persistence, manual movement and optional anchor-based arrangement.
4. Android FFI, phone/tablet controls and responsive board/editor presentation.
5. Cross-platform regression checks, visual checks, code/security review and documentation.

## Verification
Test duplicate RGB values at distinct indices, transparent and partially transparent entries, clamping and hue wrapping, palette-animation frames, sparse/linked cels, tilesets, simultaneous RGBA substitutions, invalid inputs and atomic rollback. Verify layout round trips, migration after palette changes and old native documents.

Exercise desktop pointer and keyboard interactions, phone portrait/landscape and tablet layouts; check accessible selection states, reachable controls and no clipping. Verify Cancel and Undo/Redo, save/reopen and desktop–Android interchange. Run Rust and Flutter checks plus CLI/MCP regressions. Use Android emulators when physical devices are unavailable and identify physical-device checks separately in the results.

## Builder decisions proposed for approval
Relative RGB/HSL adjustments; explicit RGBA recoloring; optional hexagonal board; native-only layout persistence; heuristic automatic arrangement. No Android-only data model and no changes to release signing or application identity.

## Builder review decisions
- Document-wide relative edits transform each frame palette from its own original colors, preserving palette animation; the UI labels this scope.
- Initially reject recoloring swaps involving the reserved transparent index. Artwork-preserving permutations may relocate it with complete index remapping.
- Keep transient previews outside committed editor state, bind Apply to the starting document/revision, and cancel stale previews after concurrent MCP edits or document replacement.
- Mobile uses one bounded bulk command for up to 256 slots, with raster allocation checks, rather than exceeding its existing 32-command packet budget.
- Layout positions follow slot identities through permutations. Full palette import/replacement resets the board to a deterministic default; insertion and deletion preserve unaffected cells.
- Automatic arrangement preserves the selected anchor, uses deterministic tie-breaking by original slot, and explicitly replaces other placements after confirmation as one Undo operation. Partial locked-cell auto-layout is outside the initial scope.
