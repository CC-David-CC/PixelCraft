# Palette editing and spatial organization

Open **Palette editor…** from the desktop Inspector or Android Colors panel. On a phone, open **Colors and layers** first.

Select swatches to edit together. **RGB** changes channels by relative byte offsets; **HSL** changes hue in degrees and saturation/lightness by percentage points. Each frame's palette is adjusted from its own original values, preserving palette animation. Alpha is retained. Preview changes before **Apply**; **Cancel**, closing the dialog or dismissing it leaves the document unchanged. Apply is one Undo step.

The desktop editor is movable and resizable. The palette fits into its main pane, with adjustment controls and a current-frame artwork thumbnail alongside it. Narrow windows stack the panes. Apply, Cancel and Reset remain in the footer while the controls scroll. Android keeps its preview above Apply/Cancel, starts from the current drawing color (the first matching slot if colors repeat), supports exact numeric offsets and **Reset adjustments**, and keeps the draft when rotating, resizing or opening the keyboard. An actual document revision change still invalidates the draft.

Indexed sprites recolor artwork by authored palette index, including duplicate-colored entries. RGB sprites change palette entries by default; enable **Also recolor matching artwork pixels** to replace exact RGBA matches. Conflicting replacements for duplicate RGBA colors are rejected. Grayscale sprites support palette editing and artwork-preserving rearrangement; convert to RGB or indexed mode for artwork recoloring.

With two selected swatches:

- **Swap positions · keep artwork** reorganizes palette slots and remaps indexed pixels so the sprite looks the same.
- **Swap colors · recolor artwork** changes the colors associated with those slots. The reserved indexed transparent slot cannot participate in this operation.

## Spatial board

The optional hexagonal board gives each swatch six neighbors. It is a separate view of the existing palette, so moving a swatch never changes its indexed slot or artwork. On desktop, **Document palette → Spatial** also exposes the saved arrangement as a normal painting picker; **Grid** retains the compact swatches. On Android, the board is currently available inside the palette editor.

On desktop, switch between **Board** and **Grid**, use **Fit** to see all colors, and zoom or pan to work on a larger arrangement. Drag a swatch to an empty cell or focus it and use arrow keys. **Organize** contains the swap, arrangement and precise Q/R controls. On Android, long-press and drag a swatch; use the arrow controls for precise moves. Drag empty space to pan and pinch to zoom.

Unarranged desktop palettes start with a compact staggered board. Opening the editor does not save a new layout. Moving or arranging swatches records their displayed positions; explicitly saved layouts retain their authored coordinates. **Compact layout** deliberately replaces an existing arrangement with the compact layout through the normal preview and Apply workflow.

The **active swatch** is the arrangement anchor, shown separately from group selection. **Arrange around active swatch…** proposes a deterministic arrangement by OKLab distance from that anchor. Confirm before replacing manual positions. The anchor stays in place. This is a similarity heuristic, not a guarantee of artistic harmony; manual placement remains available.

Positions follow swatches through palette reordering. Unaffected positions survive ramps and palette growth. Full palette replacement resets the board. Board positions are saved in native `.pixel` projects and shared between desktop and Android. Other formats, including `.aseprite`, preserve their supported artwork/palette data but do not store this PixelCraft-specific layout.

Batch editing targets the shared/base palette entries. Frame-only extra entries remain intact; Android displays the available frame colors within the shared slot range and keeps hidden shared-slot board positions when editing a shorter frame palette.

## CLI and MCP

Use the existing `commands` or `live-commands` transaction with the current revision. All palette commands run through the shared engine. Examples of command objects:

```json
{"op":"palette-adjust","slots":[1,3,4],"space":"rgb","delta":[10,-5,0],"recolor":false}
{"op":"palette-adjust","slots":[1,3,4],"space":"hsl","delta":[20,0.1,-0.05]}
{"op":"palette-swap","first":1,"second":3,"preserve_artwork":true}
{"op":"palette-layout","cells":[[-1,0],[1,0],[2,0]]}
{"op":"palette-arrange","anchor":3}
```

RGB offsets use signed channel values; HSL saturation/lightness offsets use −1…1. Layout cells are optional axial coordinate pairs indexed by palette slot. Cells must be unique, with coordinates from −256 to 256 and no more than 256 entries. Omitted positions use the default board layout. Use a complete cell list when replacing a customized layout.

Mobile transactions retain the existing packet, command-count and raster allocation limits. Desktop previews are cancellable and scaled to the GPU limit or 1024 pixels on their longest side. Apply always commits full-resolution artwork; preview scaling does not change the project or export resolution.

The Android worker requests an opt-in binary preview envelope containing small JSON metadata and RGBA8 pixels in one owned buffer. It reuses those pixels instead of compositing the committed frame again. Legacy FFI clients can continue requesting the original JSON response; see `crates/pixelcraft-ffi/include/pixelcraft.h` for layout and ownership.

Desktop and Android use the same `PaletteDraft` request/result interface above the shared color
engine. Preview results identify the exact request and swatch mapping; Apply evaluates the same
operations and records one normal Undo step. See the [shared draft refactor and Windows checks](shared-palette-draft-windows-2026-12-12.md).
