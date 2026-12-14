//! Optional native-only spatial palette metadata, independent of indexed color order.
use super::{Document, Pixel};
use serde::de::{Error, SeqAccess, Visitor};
use std::collections::HashSet;

pub(super) fn decode_layout<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<Option<[i16; 2]>>, D::Error> {
    struct Layout;
    impl<'de> Visitor<'de> for Layout {
        type Value = Vec<Option<[i16; 2]>>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("at most 256 palette cells")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
            let mut cells = Vec::new();
            while let Some(c) = a.next_element::<Option<[i16; 2]>>()? {
                if cells.len() == 256 {
                    return Err(A::Error::custom("Too many palette cells"));
                }
                cells.push(c);
            }
            Ok(cells)
        }
    }
    d.deserialize_seq(Layout)
}

impl Document {
    pub fn palette_cell(&self, slot: usize) -> [i16; 2] {
        self.palette_layout
            .get(slot)
            .copied()
            .flatten()
            .unwrap_or([(slot % 8) as i16, (slot / 8) as i16])
    }
    pub(super) fn validate_palette_layout(&self) -> Result<(), String> {
        let mut seen = HashSet::new();
        if self.palette_layout.len() > self.palette.len() || self.palette_layout.len() > 256 {
            return Err("Invalid palette layout size".into());
        }
        for i in 0..self.palette.len() {
            let c = self.palette_cell(i);
            if c.iter().any(|v| !(-256..=256).contains(v)) || !seen.insert(c) {
                return Err("Palette cells must be unique and within -256…256".into());
            }
        }
        Ok(())
    }
    pub fn move_palette_cell(&mut self, slot: usize, cell: [i16; 2]) -> Result<(), String> {
        if slot >= self.palette.len() || cell.iter().any(|v| !(-256..=256).contains(v)) {
            return Err("Invalid palette cell".into());
        }
        if (0..self.palette.len()).any(|i| i != slot && self.palette_cell(i) == cell) {
            return Err("Choose an empty palette cell".into());
        }
        let mut cells = (0..self.palette.len())
            .map(|i| Some(self.palette_cell(i)))
            .collect::<Vec<_>>();
        cells[slot] = Some(cell);
        self.palette_layout = cells;
        Ok(())
    }
    /// Place colors by increasing OKLab distance from the anchor, then original slot.
    pub fn arrange_palette_around(&mut self, anchor: usize) -> Result<(), String> {
        if anchor >= self.palette.len() {
            return Err("Invalid palette anchor".into());
        }
        let center = self.palette_cell(anchor);
        let lab = oklab(self.palette[anchor]);
        let distance = |p: Pixel| {
            let b = oklab(p);
            (0..3).map(|i| (lab[i] - b[i]).powi(2)).sum::<f32>()
        };
        let mut slots = (0..self.palette.len())
            .filter(|&i| i != anchor)
            .collect::<Vec<_>>();
        slots.sort_by(|&a, &b| {
            distance(self.palette[a])
                .total_cmp(&distance(self.palette[b]))
                .then(a.cmp(&b))
        });
        let mut cells = vec![None; self.palette.len()];
        cells[anchor] = Some(center);
        let mut next = slots.into_iter();
        'rings: for radius in 1i32..=512 {
            // Axial hex distance = max(|q|, |r|, |q+r|).
            for q in -radius..=radius {
                for r in -radius..=radius {
                    if q.abs().max(r.abs()).max((q + r).abs()) != radius {
                        continue;
                    }
                    let x = i32::from(center[0]) + q;
                    let y = i32::from(center[1]) + r;
                    if !(-256..=256).contains(&x) || !(-256..=256).contains(&y) {
                        continue;
                    }
                    let Some(slot) = next.next() else {
                        break 'rings;
                    };
                    cells[slot] = Some([x as i16, y as i16]);
                }
            }
        }
        self.palette_layout = cells;
        Ok(())
    }
    pub(super) fn materialize_palette_layout(&mut self) {
        let cells = (0..self.palette.len())
            .map(|i| Some(self.palette_cell(i)))
            .collect();
        self.palette_layout = cells;
    }
    pub fn normalize_palette_layout(&mut self) {
        if self.palette_layout.is_empty() {
            return;
        }
        self.palette_layout.truncate(self.palette.len());
        let mut occupied = self
            .palette_layout
            .iter()
            .flatten()
            .copied()
            .collect::<HashSet<_>>();
        for i in 0..self.palette.len() {
            if self.palette_layout.get(i).copied().flatten().is_some() {
                continue;
            }
            let preferred = [(i % 8) as i16, (i / 8) as i16];
            let c = if !occupied.contains(&preferred) {
                preferred
            } else {
                (0..65536usize)
                    .map(|j| [(j % 256) as i16, (j / 256) as i16])
                    .find(|p| !occupied.contains(p))
                    .unwrap()
            };
            occupied.insert(c);
            if i == self.palette_layout.len() {
                self.palette_layout.push(Some(c));
            } else {
                self.palette_layout[i] = Some(c);
            }
        }
    }
}

fn oklab(p: Pixel) -> [f32; 3] {
    let [r, g, b] = [p[0], p[1], p[2]].map(|v| {
        let v = f32::from(v) / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = (0.41222146 * r + 0.53633255 * g + 0.051445995 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
    let s = (0.08830246 * r + 0.28171885 * g + 0.6299787 * b).cbrt();
    [
        0.21045426 * l + 0.7936178 * m - 0.004072047 * s,
        1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
        0.025904037 * l + 0.78277177 * m - 0.80867577 * s,
    ]
}
