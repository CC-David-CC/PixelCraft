//! Atomic palette transformations, evaluated against original colors and indices.
use super::{ColorMode, Document, Pixel, Pixels};
use std::{collections::HashMap, sync::Arc};

fn clear_replacements(before: &[Pixel], after: &[Pixel], transparent: usize) -> [bool; 256] {
    let mut slots = [false; 256];
    for (i, (&a, &b)) in before.iter().zip(after).enumerate() {
        slots[i] = i != transparent && a != b && b != super::CLEAR;
    }
    // An authored index outside a short frame palette resolves by cached RGBA.
    // Include implicit clear pixels whose fallback slot changes, both when
    // planning allocation and when traversing the sparse raster.
    if clear_fallback_changes(before, after, transparent) {
        slots[after.len()..].fill(true);
    }
    slots
}

fn clear_fallback_changes(before: &[Pixel], after: &[Pixel], transparent: usize) -> bool {
    let Some(fallback) = before.iter().enumerate().position(|(slot, &color)| {
        let mut effective = color;
        if slot == transparent {
            effective[3] = 0;
        }
        effective == super::CLEAR
    }) else {
        return false;
    };
    let Some(&color) = after.get(fallback) else {
        return false;
    };
    if before.get(fallback) == Some(&color) {
        return false;
    }
    let mut effective = color;
    if fallback == transparent {
        effective[3] = 0;
    }
    effective != super::CLEAR
}

fn used_slots(
    indices: &Arc<Vec<u8>>,
    cache: &mut HashMap<usize, [bool; 256]>,
    cancelled: &dyn Fn() -> bool,
) -> Result<[bool; 256], String> {
    let key = Arc::as_ptr(indices) as usize;
    if let Some(slots) = cache.get(&key) {
        return Ok(*slots);
    }
    let mut slots = [false; 256];
    for (i, &slot) in indices.iter().enumerate() {
        if i.is_multiple_of(4096) && cancelled() {
            return Err("Palette edit cancelled".into());
        }
        slots[slot as usize] = true;
    }
    cache.insert(key, slots);
    Ok(slots)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum RasterVariant {
    Palette(usize),
    Indexed(usize),
}

fn indexed_variant(
    before: &[Pixel],
    after: &[Pixel],
    used: [bool; 256],
    variants: &mut HashMap<Vec<Option<Pixel>>, usize>,
) -> Option<usize> {
    // Short frame palettes permit color fallback for missing authored slots.
    // Such cels must retain the full old/new palette identity, not a slot LUT.
    if used
        .iter()
        .enumerate()
        .any(|(i, &used)| used && (i >= before.len() || i >= after.len()))
    {
        return None;
    }
    let key = before
        .iter()
        .zip(after)
        .enumerate()
        .map(|(i, (&a, &b))| (used[i] && a != b).then_some(b))
        .collect::<Vec<_>>();
    let next = variants.len();
    Some(*variants.entry(key).or_insert(next))
}

// Charge only blocks that can be materialized by authored clear pixels. The bitset
// is bounded by the logical raster size, and shared index planes are scanned for
// slot usage once, even when unrelated frame palette entries differ.
fn sparse_indexed_allocation(
    source: &Pixels,
    indices: &Arc<Vec<u8>>,
    replacements: &[bool; 256],
    usage: &mut HashMap<usize, [bool; 256]>,
    cancelled: &dyn Fn() -> bool,
) -> Result<usize, String> {
    let used = used_slots(indices, usage, cancelled)?;
    if !used.iter().zip(replacements).any(|(&a, &b)| a && b) {
        return Ok(source.allocation_pixels());
    }
    let mut blocks = vec![false; source.len().div_ceil(super::PIXEL_BLOCK)];
    if let Pixels::Sparse(raster) = source {
        for (i, &block) in raster.blocks.keys().enumerate() {
            if i.is_multiple_of(4096) && cancelled() {
                return Err("Palette edit cancelled".into());
            }
            blocks[block] = true;
        }
    }
    for (i, &slot) in indices.iter().enumerate() {
        if i.is_multiple_of(4096) && cancelled() {
            return Err("Palette edit cancelled".into());
        }
        if replacements[slot as usize] {
            blocks[i / super::PIXEL_BLOCK] = true;
        }
    }
    Ok((blocks.iter().filter(|&&set| set).count() * (super::PIXEL_BLOCK + 8)).min(source.len()))
}

#[derive(Clone, Copy, Debug)]
pub enum PaletteAdjustment {
    Rgb {
        delta: [i16; 3],
    },
    /// Hue is in degrees; saturation/lightness are relative offsets in -1..=1.
    Hsl {
        hue_degrees: f32,
        saturation: f32,
        lightness: f32,
    },
}

impl PaletteAdjustment {
    fn validate(self) -> Result<(), String> {
        if let Self::Hsl {
            hue_degrees,
            saturation,
            lightness,
        } = self
            && (!hue_degrees.is_finite()
                || !saturation.is_finite()
                || !lightness.is_finite()
                || saturation.abs() > 1.
                || lightness.abs() > 1.)
        {
            return Err("Use finite hue and saturation/lightness offsets between -1 and 1".into());
        }
        Ok(())
    }
    fn color(self, p: Pixel) -> Pixel {
        match self {
            Self::Rgb { delta } => [
                (i32::from(p[0]) + i32::from(delta[0])).clamp(0, 255) as u8,
                (i32::from(p[1]) + i32::from(delta[1])).clamp(0, 255) as u8,
                (i32::from(p[2]) + i32::from(delta[2])).clamp(0, 255) as u8,
                p[3],
            ],
            Self::Hsl {
                hue_degrees,
                saturation,
                lightness,
            } => {
                let [r, g, b] = [p[0], p[1], p[2]].map(|c| f32::from(c) / 255.);
                let max = r.max(g).max(b);
                let min = r.min(g).min(b);
                let d = max - min;
                let l = (max + min) / 2.;
                let s = if d == 0. {
                    0.
                } else {
                    d / (1. - (2. * l - 1.).abs())
                };
                let h = if d == 0. {
                    0.
                } else if max == r {
                    ((g - b) / d).rem_euclid(6.)
                } else if max == g {
                    (b - r) / d + 2.
                } else {
                    (r - g) / d + 4.
                };
                let h = (h + hue_degrees.rem_euclid(360.) / 60.).rem_euclid(6.);
                let s = (s + saturation).clamp(0., 1.);
                let l = (l + lightness).clamp(0., 1.);
                let c = (1. - (2. * l - 1.).abs()) * s;
                let x = c * (1. - (h.rem_euclid(2.) - 1.).abs());
                let channels = match h as u8 {
                    0 => [c, x, 0.],
                    1 => [x, c, 0.],
                    2 => [0., c, x],
                    3 => [0., x, c],
                    4 => [x, 0., c],
                    _ => [c, 0., x],
                };
                let rgb = channels.map(|v| ((v + l - c / 2.) * 255.).round().clamp(0., 255.) as u8);
                [rgb[0], rgb[1], rgb[2], p[3]]
            }
        }
    }
}

impl Document {
    pub fn adjust_palette_entries(
        &mut self,
        slots: &[usize],
        adjustment: PaletteAdjustment,
        recolor_rgba: bool,
    ) -> Result<(), String> {
        self.adjust_palette_entries_until(slots, adjustment, recolor_rgba, || false)
    }

    pub fn adjust_palette_entries_until(
        &mut self,
        slots: &[usize],
        adjustment: PaletteAdjustment,
        recolor_rgba: bool,
        cancelled: impl Fn() -> bool,
    ) -> Result<(), String> {
        if cancelled() {
            return Err("Palette edit cancelled".into());
        }
        adjustment.validate()?;
        if slots.is_empty() || slots.len() > 256 || slots.iter().any(|&i| i >= self.palette.len()) {
            return Err("Select 1–256 valid palette entries".into());
        }
        let mut selected = vec![false; self.palette.len()];
        for &i in slots {
            selected[i] = true;
        }
        let transform = |colors: &[Pixel]| {
            colors
                .iter()
                .enumerate()
                .map(|(i, &p)| {
                    if selected.get(i) == Some(&true) {
                        adjustment.color(p)
                    } else {
                        p
                    }
                })
                .collect::<Vec<_>>()
        };
        let colors = transform(&self.palette);
        let mut frames = Vec::with_capacity(self.frame_palettes.len());
        for p in &self.frame_palettes {
            if cancelled() {
                return Err("Palette edit cancelled".into());
            }
            frames.push(transform(p));
        }
        self.replace_palette_colors(colors, frames, recolor_rgba, &cancelled)
    }

    pub fn swap_palette_entries(
        &mut self,
        first: usize,
        second: usize,
        preserve_artwork: bool,
    ) -> Result<(), String> {
        self.swap_palette_entries_until(first, second, preserve_artwork, || false)
    }
    pub fn swap_palette_entries_until(
        &mut self,
        first: usize,
        second: usize,
        preserve_artwork: bool,
        cancelled: impl Fn() -> bool,
    ) -> Result<(), String> {
        if cancelled() {
            return Err("Palette edit cancelled".into());
        }
        if first >= self.palette.len() || second >= self.palette.len() {
            return Err("Invalid palette position".into());
        }
        if first == second {
            return Ok(());
        }
        if self
            .frame_palettes
            .iter()
            .any(|p| !p.is_empty() && (first >= p.len() || second >= p.len()))
        {
            return Err("A frame palette is missing the selected swatches".into());
        }
        if preserve_artwork {
            let mut order = (0..self.palette.len()).collect::<Vec<_>>();
            order.swap(first, second);
            self.permute_palette_until(&order, &cancelled)?;
            return Ok(());
        }
        if self.color_mode == ColorMode::Indexed
            && [first, second].contains(&self.transparent_index)
        {
            return Err(
                "The transparent entry can only be swapped while preserving artwork".into(),
            );
        }
        if self.color_mode == ColorMode::Grayscale {
            return Err("Convert to RGB or indexed color before recoloring artwork".into());
        }
        let mut colors = self.palette.clone();
        colors.swap(first, second);
        let mut frames = self.frame_palettes.clone();
        for p in &mut frames {
            if cancelled() {
                return Err("Palette edit cancelled".into());
            }
            if !p.is_empty() {
                p.swap(first, second);
            }
        }
        self.replace_palette_colors(colors, frames, true, &cancelled)
    }

    fn replace_palette_colors(
        &mut self,
        colors: Vec<Pixel>,
        frames: Vec<Vec<Pixel>>,
        recolor_rgba: bool,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), String> {
        if colors == self.palette && frames == self.frame_palettes {
            return Ok(());
        }
        if self.color_mode == ColorMode::Grayscale && recolor_rgba {
            return Err("Convert to RGB or indexed color before recoloring artwork".into());
        }
        let indexed = self.color_mode == ColorMode::Indexed;
        let recolor = indexed || (recolor_rgba && self.color_mode == ColorMode::Rgba);
        let old = self.clone();
        let mut next = self.clone();
        next.palette = colors;
        next.frame_palettes = frames;
        if recolor {
            // Build maps before any mutation; duplicate RGBA values cannot imply two targets.
            // Intern palette variants instead of allocating a 256-entry map per frame.
            let mut variants = HashMap::new();
            let mut maps = Vec::<HashMap<Pixel, Pixel>>::new();
            let mut frame_maps = Vec::with_capacity(old.durations.len());
            for f in 0..old.durations.len() {
                if cancelled() {
                    return Err("Palette edit cancelled".into());
                }
                let key = (old.palette_for(f).to_vec(), next.palette_for(f).to_vec());
                let id = if let Some(&id) = variants.get(&key) {
                    id
                } else {
                    let mut map = HashMap::new();
                    for (&a, &b) in key.0.iter().zip(&key.1) {
                        if let Some(previous) = map.insert(a, b)
                            && previous != b
                            && !indexed
                        {
                            return Err("Duplicate palette colors have conflicting replacements; use indexed mode or select all duplicates".into());
                        }
                    }
                    let id = maps.len();
                    maps.push(map);
                    variants.insert(key, id);
                    id
                };
                frame_maps.push(id);
            }
            let mut base_map = HashMap::new();
            for (&a, &b) in old.palette.iter().zip(&next.palette) {
                if let Some(previous) = base_map.insert(a, b)
                    && previous != b
                    && !indexed
                    && old.tilesets.iter().any(|set| !set.tiles.is_empty())
                {
                    return Err("Duplicate palette colors have conflicting tile replacements; use indexed mode or select all duplicates".into());
                }
            }
            // Account for all output raster variants before materializing any implicit clear pixels.
            // Keep masks, references, indices and off-canvas metadata in the fixed part of the budget.
            let mut skeleton = old.clone();
            for layer in &mut skeleton.layers {
                for pixels in &mut layer.cels {
                    *pixels = Pixels::empty(pixels.len());
                }
            }
            for set in &mut skeleton.tilesets {
                for tile in &mut set.tiles {
                    tile.pixels = Pixels::empty(tile.len());
                }
            }
            let mut projected = skeleton.stored_pixels_until(cancelled)?;
            drop(skeleton);
            let mut index_usage = HashMap::new();
            let mut indexed_variants = HashMap::new();
            let mut seen_cels = std::collections::HashSet::new();
            for layer in &old.layers {
                for (f, (source, meta)) in layer.cels.iter().zip(&layer.cel_meta).enumerate() {
                    if cancelled() {
                        return Err("Palette edit cancelled".into());
                    }
                    let variant = if indexed && let Some(indices) = &meta.indices {
                        indexed_variant(
                            old.palette_for(f),
                            next.palette_for(f),
                            used_slots(indices, &mut index_usage, cancelled)?,
                            &mut indexed_variants,
                        )
                        .map(RasterVariant::Indexed)
                        .unwrap_or(RasterVariant::Palette(frame_maps[f]))
                    } else {
                        RasterVariant::Palette(frame_maps[f])
                    };
                    let key = (
                        source.backing_id(),
                        meta.indices.as_ref().map(Arc::as_ptr),
                        variant,
                        layer.background,
                        source.len(),
                    );
                    if !seen_cels.insert(key) {
                        continue;
                    }
                    let expands = if indexed && layer.background {
                        old.palette_for(f)
                            .iter()
                            .zip(next.palette_for(f))
                            .any(|(&a, &b)| a == super::CLEAR && b != super::CLEAR)
                    } else {
                        (indexed
                            && meta.indices.is_none()
                            && clear_fallback_changes(
                                old.palette_for(f),
                                next.palette_for(f),
                                old.transparent_index,
                            ))
                            || (!indexed
                                && maps[frame_maps[f]]
                                    .get(&super::CLEAR)
                                    .is_some_and(|&p| p != super::CLEAR))
                    };
                    let size = if expands {
                        source.len().div_ceil(super::PIXEL_BLOCK) * super::PIXEL_BLOCK
                    } else if indexed
                        && !source.is_dense()
                        && let Some(indices) = &meta.indices
                    {
                        sparse_indexed_allocation(
                            source,
                            indices,
                            &clear_replacements(
                                old.palette_for(f),
                                next.palette_for(f),
                                if layer.background {
                                    usize::MAX
                                } else {
                                    old.transparent_index
                                },
                            ),
                            &mut index_usage,
                            cancelled,
                        )?
                    } else {
                        source.allocation_pixels()
                    };
                    projected = projected.saturating_add(size);
                    if projected > super::MAX_DOCUMENT_PIXELS {
                        return Err("Palette edit exceeds the document allocation budget".into());
                    }
                }
            }
            let mut seen_tiles = std::collections::HashSet::new();
            for tile in old.tilesets.iter().flat_map(|set| &set.tiles) {
                if cancelled() {
                    return Err("Palette edit cancelled".into());
                }
                let key = (
                    tile.backing_id(),
                    tile.indices.as_ref().map(Arc::as_ptr),
                    tile.len(),
                );
                if !seen_tiles.insert(key) {
                    continue;
                }
                let expands = base_map
                    .get(&super::CLEAR)
                    .is_some_and(|&p| p != super::CLEAR);
                let size = if expands {
                    tile.len().div_ceil(super::PIXEL_BLOCK) * super::PIXEL_BLOCK
                } else if indexed
                    && !tile.pixels.is_dense()
                    && let Some(indices) = &tile.indices
                {
                    sparse_indexed_allocation(
                        &tile.pixels,
                        indices,
                        &clear_replacements(&old.palette, &next.palette, old.transparent_index),
                        &mut index_usage,
                        cancelled,
                    )?
                } else {
                    tile.pixels.allocation_pixels()
                };
                projected = projected.saturating_add(size);
                if projected > super::MAX_DOCUMENT_PIXELS {
                    return Err("Palette edit exceeds the document allocation budget".into());
                }
            }
            let mut shared = HashMap::new();
            for (li, layer) in next.layers.iter_mut().enumerate() {
                for (f, (pixels, meta)) in
                    layer.cels.iter_mut().zip(&mut layer.cel_meta).enumerate()
                {
                    if cancelled() {
                        return Err("Palette edit cancelled".into());
                    }
                    let palette = old.palette_for(f);
                    let updated = next
                        .frame_palettes
                        .get(f)
                        .filter(|p| !p.is_empty())
                        .unwrap_or(&next.palette);
                    let source = &old.layers[li].cels[f];
                    let mut effective = palette.to_vec();
                    if indexed
                        && !layer.background
                        && let Some(c) = effective.get_mut(old.transparent_index)
                    {
                        c[3] = 0;
                    }
                    let resolve = |i: usize, p: Pixel| {
                        if indexed {
                            let slot = meta
                                .indices
                                .as_ref()
                                .and_then(|v| v.get(i))
                                .map(|&s| s as usize)
                                .filter(|&s| updated.get(s).is_some())
                                .or_else(|| effective.iter().position(|&c| c == p));
                            let Some(slot) = slot else {
                                return p;
                            };
                            if palette.get(slot) == updated.get(slot) {
                                return p;
                            }
                            let mut c = updated.get(slot).copied().unwrap_or(p);
                            if slot == old.transparent_index && !layer.background {
                                c[3] = 0;
                            }
                            c
                        } else {
                            maps[frame_maps[f]].get(&p).copied().unwrap_or(p)
                        }
                    };
                    let key = (
                        source.backing_id(),
                        meta.indices.as_ref().map(Arc::as_ptr),
                        if indexed && let Some(indices) = &meta.indices {
                            indexed_variant(
                                palette,
                                updated,
                                used_slots(indices, &mut index_usage, cancelled)?,
                                &mut indexed_variants,
                            )
                            .map(RasterVariant::Indexed)
                            .unwrap_or(RasterVariant::Palette(frame_maps[f]))
                        } else {
                            RasterVariant::Palette(frame_maps[f])
                        },
                        layer.background,
                        source.len(),
                    );
                    if let Some(cached) = shared.get(&key) {
                        *pixels = Pixels::clone(cached);
                    } else {
                        let mut raster = source.clone();
                        // Sparse clear pixels stay clear unless authored indices identify an opaque slot.
                        if source.is_dense()
                            || layer.background
                            || (indexed
                                && meta.indices.is_none()
                                && clear_fallback_changes(palette, updated, old.transparent_index))
                            || (!indexed
                                && maps[frame_maps[f]]
                                    .get(&super::CLEAR)
                                    .is_some_and(|&c| c != super::CLEAR))
                        {
                            for (i, p) in source.iter().copied().enumerate() {
                                if i.is_multiple_of(4096) && cancelled() {
                                    return Err("Palette edit cancelled".into());
                                }
                                let c = resolve(i, p);
                                if c != p {
                                    raster.set(i, c);
                                }
                            }
                        } else {
                            source
                                .try_visit_nonclear(|i, p| {
                                    if cancelled() {
                                        return None;
                                    }
                                    let c = resolve(i, p);
                                    if c != p {
                                        raster.set(i, c);
                                    }
                                    Some(())
                                })
                                .ok_or("Palette edit cancelled")?;
                            if indexed && let Some(indices) = &meta.indices {
                                let replacements =
                                    clear_replacements(palette, updated, old.transparent_index);
                                let used = used_slots(indices, &mut index_usage, cancelled)?;
                                if used.iter().zip(replacements).any(|(&a, b)| a && b) {
                                    for (i, &slot) in indices.iter().enumerate() {
                                        if i.is_multiple_of(4096) && cancelled() {
                                            return Err("Palette edit cancelled".into());
                                        }
                                        if replacements[slot as usize] && source[i] == super::CLEAR
                                        {
                                            let c = resolve(i, super::CLEAR);
                                            if c != super::CLEAR {
                                                raster.set(i, c);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        *pixels = raster;
                        shared.insert(key, pixels.clone());
                    }
                    for p in &mut meta.outside {
                        p.color = if indexed {
                            p.palette_slot
                                .filter(|&s| palette.get(s as usize) != updated.get(s as usize))
                                .and_then(|s| updated.get(s as usize).copied())
                                .map(|mut c| {
                                    if p.palette_slot == Some(old.transparent_index as u8)
                                        && !layer.background
                                    {
                                        c[3] = 0;
                                    }
                                    c
                                })
                                .unwrap_or_else(|| {
                                    if p.palette_slot.is_some() {
                                        return p.color;
                                    }
                                    maps[frame_maps[f]]
                                        .get(&p.color)
                                        .copied()
                                        .unwrap_or(p.color)
                                })
                        } else {
                            maps[frame_maps[f]]
                                .get(&p.color)
                                .copied()
                                .unwrap_or(p.color)
                        };
                    }
                }
            }
            let mut shared_tiles = HashMap::new();
            for (si, set) in next.tilesets.iter_mut().enumerate() {
                for (ti, tile) in set.tiles.iter_mut().enumerate() {
                    if cancelled() {
                        return Err("Palette edit cancelled".into());
                    }
                    let source = &old.tilesets[si].tiles[ti];
                    let key = (
                        source.backing_id(),
                        source.indices.as_ref().map(Arc::as_ptr),
                        source.len(),
                    );
                    if let Some(pixels) = shared_tiles.get(&key) {
                        tile.pixels = Pixels::clone(pixels);
                        continue;
                    }
                    let resolve = |i, p| {
                        if indexed {
                            source
                                .matching_slot(i, &old.palette, old.transparent_index)
                                .and_then(|slot| {
                                    next.palette.get(slot as usize).copied().map(|mut c| {
                                        if slot as usize == old.transparent_index {
                                            c[3] = 0;
                                        }
                                        c
                                    })
                                })
                                .unwrap_or_else(|| base_map.get(&p).copied().unwrap_or(p))
                        } else {
                            base_map.get(&p).copied().unwrap_or(p)
                        }
                    };
                    let mut visited = 0_usize;
                    let mut apply = |i, p| {
                        if visited.is_multiple_of(4096) && cancelled() {
                            return None;
                        }
                        visited += 1;
                        let c = resolve(i, p);
                        if c != p {
                            tile.pixels.set(i, c);
                        }
                        Some(())
                    };
                    if source.pixels.is_dense()
                        || base_map
                            .get(&super::CLEAR)
                            .is_some_and(|&p| p != super::CLEAR)
                    {
                        for (i, p) in source.iter().copied().enumerate() {
                            apply(i, p).ok_or("Palette edit cancelled")?;
                        }
                    } else {
                        source
                            .pixels
                            .try_visit_nonclear(&mut apply)
                            .ok_or("Palette edit cancelled")?;
                        if indexed && let Some(indices) = &source.indices {
                            let replacements = clear_replacements(
                                &old.palette,
                                &next.palette,
                                old.transparent_index,
                            );
                            let used = used_slots(indices, &mut index_usage, cancelled)?;
                            if used.iter().zip(replacements).any(|(&a, b)| a && b) {
                                for (i, &slot) in indices.iter().enumerate() {
                                    if i.is_multiple_of(4096) && cancelled() {
                                        return Err("Palette edit cancelled".into());
                                    }
                                    if replacements[slot as usize] && source[i] == super::CLEAR {
                                        apply(i, super::CLEAR).ok_or("Palette edit cancelled")?;
                                    }
                                }
                            }
                        }
                    }
                    shared_tiles.insert(key, tile.pixels.clone());
                }
            }
        }
        next.validate_until(cancelled)?;
        *self = next;
        Ok(())
    }
}
