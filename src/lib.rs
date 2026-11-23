pub mod extensions;
pub mod formats;
pub mod model;

mod ase_properties;

pub mod color;
pub mod contributions;

pub mod updates;

pub mod interchange;
pub mod workflows;

pub mod atlas;
pub mod automation;
mod automation_paint;
pub mod productivity;

// Playground's browser build: std's clock and files (patches/aseprite.yaml).
#[cfg(target_arch = "wasm32")]
pub mod playground;
