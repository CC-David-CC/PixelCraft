//! Bounded palette requests evaluated on a private copy of a document.
use crate::{
    model::{Document, PaletteAdjustment},
    number,
};
use serde_json::Value;

pub(super) const MAX_COMMANDS: usize = 1024;

/// An ordered palette-only request. An empty draft previews the source unchanged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaletteDraft {
    commands: Vec<Value>,
}

/// A private document and the request that produced it.
#[derive(Clone)]
pub struct PalettePreview {
    pub document: Document,
    /// The preview slot for each original source slot.
    pub slot_map: Vec<usize>,
    pub draft: PaletteDraft,
}

impl PaletteDraft {
    /// Check the command count and allowlist. Preview validates operation arguments.
    pub fn new(commands: &[Value]) -> Result<Self, String> {
        if commands.len() > MAX_COMMANDS {
            return Err("Too many commands".into());
        }
        for command in commands {
            PaletteCommand::for_draft(command)?;
        }
        Ok(Self {
            commands: commands.to_vec(),
        })
    }

    pub fn commands(&self) -> &[Value] {
        &self.commands
    }

    pub fn with_command(&self, command: Value) -> Result<Self, String> {
        if self.commands.len() == MAX_COMMANDS {
            return Err("Too many commands".into());
        }
        PaletteCommand::for_draft(&command)?;
        let mut draft = self.clone();
        draft.commands.push(command);
        Ok(draft)
    }

    pub fn preview(&self, source: &Document) -> Result<PalettePreview, String> {
        self.preview_until(source, &|| false)
    }

    pub fn preview_until(
        &self,
        source: &Document,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<PalettePreview, String> {
        check_cancelled(cancelled)?;
        let mut document = source.clone();
        let mut slot_map = (0..source.palette.len()).collect::<Vec<_>>();
        for (index, command) in self.commands.iter().enumerate() {
            check_cancelled(cancelled)?;
            let operation = PaletteCommand::for_draft(command)?;
            let preserved_swap = operation.apply(&mut document, command, cancelled)?;
            if matches!(operation, PaletteCommand::Layout) && index + 1 < self.commands.len() {
                // Reject invalid cells before a subsequent command can replace them.
                document.validate_until(cancelled)?;
            }
            if let Some((first, second)) = preserved_swap {
                for slot in &mut slot_map {
                    if *slot == first {
                        *slot = second;
                    } else if *slot == second {
                        *slot = first;
                    }
                }
            }
        }
        document.validate_until(cancelled)?;
        check_cancelled(cancelled)?;
        Ok(PalettePreview {
            document,
            slot_map,
            draft: self.clone(),
        })
    }
}

fn check_cancelled(cancelled: &dyn Fn() -> bool) -> Result<(), String> {
    if cancelled() {
        return Err("Palette edit cancelled".into());
    }
    Ok(())
}

pub(super) enum PaletteCommand {
    Adjust,
    Swap,
    Layout,
    Arrange,
}

impl PaletteCommand {
    pub(super) fn from_name(name: &str) -> Option<Self> {
        match name {
            "palette-adjust" => Some(Self::Adjust),
            "palette-swap" => Some(Self::Swap),
            "palette-layout" => Some(Self::Layout),
            "palette-arrange" => Some(Self::Arrange),
            _ => None,
        }
    }

    fn for_draft(command: &Value) -> Result<Self, String> {
        let name = command["op"].as_str().ok_or("Missing command op")?;
        Self::from_name(name).ok_or_else(|| "Palette drafts only accept palette commands".into())
    }

    /// Return the slot positions exchanged by a successful artwork-preserving swap.
    pub(super) fn apply(
        &self,
        out: &mut Document,
        c: &Value,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<(usize, usize)>, String> {
        let mut preserved_swap = None;
        match self {
            Self::Adjust => {
                let slots = c["slots"]
                    .as_array()
                    .filter(|v| !v.is_empty() && v.len() <= 256)
                    .ok_or("Select 1–256 palette entries")?;
                let slots = slots
                    .iter()
                    .map(|v| {
                        v.as_u64()
                            .and_then(|v| usize::try_from(v).ok())
                            .ok_or("Invalid palette slot")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let adjustment = match c["space"].as_str().ok_or("Choose rgb or hsl")? {
                    "rgb" => PaletteAdjustment::Rgb {
                        delta: serde_json::from_value(c["delta"].clone())
                            .map_err(|_| "Expected three RGB offsets")?,
                    },
                    "hsl" => {
                        let delta: [f32; 3] = serde_json::from_value(c["delta"].clone())
                            .map_err(|_| "Expected three HSL offsets")?;
                        PaletteAdjustment::Hsl {
                            hue_degrees: delta[0],
                            saturation: delta[1],
                            lightness: delta[2],
                        }
                    }
                    _ => return Err("Choose rgb or hsl".into()),
                };
                let recolor = c
                    .get("recolor")
                    .map(|v| v.as_bool().ok_or("Invalid recolor option"))
                    .transpose()?
                    .unwrap_or(false);
                out.adjust_palette_entries_until(&slots, adjustment, recolor, cancelled)?;
            }
            Self::Swap => {
                let preserve = c
                    .get("preserve_artwork")
                    .map(|v| v.as_bool().ok_or("Invalid preserve-artwork option"))
                    .transpose()?
                    .unwrap_or(true);
                let first = number(c, "first")?;
                let second = number(c, "second")?;
                out.swap_palette_entries_until(first, second, preserve, cancelled)?;
                preserved_swap = preserve.then_some((first, second));
            }
            Self::Layout => {
                let cells = c["cells"]
                    .as_array()
                    .filter(|v| v.len() <= out.palette.len() && v.len() <= 256)
                    .ok_or("Invalid palette layout size")?;
                out.palette_layout = serde_json::from_value(Value::Array(cells.clone()))
                    .map_err(|_| "Invalid palette cells")?;
            }
            Self::Arrange => out.arrange_palette_around(number(c, "anchor")?)?,
        }
        Ok(preserved_swap)
    }
}

#[cfg(test)]
mod tests;
