//! Editable PixelCraft projects in the same-origin WebOS Files host.

use super::{CTX, Web, repaint};
use crate::{PixelCraft, formats};
use ::std::cell::{Cell, OnceCell, RefCell};
use ::std::path::{Path, PathBuf};
use pixelcraft::model::Document;
use pixelcraft::playground::std::fs;
use wasm_bindgen::prelude::*;

struct Snapshot {
    revision: u64,
    document: Document,
}

thread_local! {
    static RUNNER: OnceCell<eframe::WebRunner> = const { OnceCell::new() };
    static REQUEST: Cell<Option<&'static str>> = const { Cell::new(None) };
    static NEXT_REVISION: Cell<u64> = const { Cell::new(0) };
    static SNAPSHOT: RefCell<Option<Snapshot>> = const { RefCell::new(None) };
}

pub(super) fn register(runner: eframe::WebRunner) {
    let _ = RUNNER.with(|slot| slot.set(runner));
}

pub(crate) fn hosted() -> bool {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .is_some_and(|search| search == "?webos")
}

pub(crate) fn request(action: &'static str) -> bool {
    if hosted() {
        REQUEST.set(Some(action));
        true
    } else {
        false
    }
}

fn error(message: &str) -> JsValue {
    js_sys::Error::new(message).into()
}

fn editor<T>(access: impl FnOnce(&mut PixelCraft) -> Result<T, String>) -> Result<T, JsValue> {
    RUNNER
        .with(|slot| {
            let mut web = slot.get()?.app_mut::<Web>()?;
            Some(access(&mut web.app))
        })
        .ok_or_else(|| error("PixelCraft is starting."))?
        .map_err(|message| error(&message))
}

fn file_name(name: &str) -> Result<&Path, String> {
    let path = Path::new(name);
    if path.file_name().and_then(|name| name.to_str()) != Some(name)
        || name.contains(['/', '\\'])
        || name.chars().any(char::is_control)
    {
        return Err("Choose a supported file name.".into());
    }
    Ok(path)
}

fn read_input(
    path: &Path,
    bytes: Vec<u8>,
    decode: impl FnOnce(&Path) -> Result<Document, String>,
) -> Result<Document, String> {
    if bytes.is_empty() || bytes.len() > 128 * 1024 * 1024 {
        return Err("Choose a file within the Files size limit.".into());
    }
    let temporary = Path::new("/tmp/webos-input").join(path);
    fs::put(&temporary, bytes);
    let result = decode(&temporary);
    let _ = fs::remove_file(temporary);
    result
}

#[wasm_bindgen]
pub fn workspace_ready() -> bool {
    RUNNER.with(|slot| slot.get().is_some())
}

#[wasm_bindgen]
pub fn project_identity() -> Result<String, JsValue> {
    editor(|app| Ok(app.doc.editor_id.runtime_key().to_string()))
}

#[wasm_bindgen]
pub fn project_dirty() -> Result<bool, JsValue> {
    editor(|app| {
        Ok(app.dirty()
            || app.tabs.iter().flatten().any(|tab| tab.doc.differs_from_saved(&tab.saved)))
    })
}

#[wasm_bindgen]
pub fn open_project(name: &str, bytes: Vec<u8>) -> Result<bool, JsValue> {
    editor(|app| {
        let path = file_name(name)?;
        let document = read_input(path, bytes, |temporary| {
            app.decode_editor_input(temporary, false)
        })?;
        app.open_document(document, Some(path.to_owned()));
        Ok(true)
    })
    .inspect(|_| repaint())
}

#[wasm_bindgen]
pub fn import_file(name: &str, bytes: Vec<u8>) -> Result<bool, JsValue> {
    editor(|app| {
        let path = file_name(name)?;
        let source = read_input(path, bytes, |temporary| {
            app.decode_editor_input(temporary, true)
        })?;
        app.install_raster_layer(path, &source, app.frame)?;
        Ok(true)
    })
    .inspect(|_| repaint())
}

#[wasm_bindgen]
pub fn project_snapshot() -> Result<js_sys::Object, JsValue> {
    let (document, bytes) = editor(|app| {
        app.cancel_gesture();
        Ok((app.doc.clone(), formats::encode_project(&app.doc)?))
    })?;
    let revision = NEXT_REVISION.get().wrapping_add(1);
    NEXT_REVISION.set(revision);
    SNAPSHOT.set(Some(Snapshot { revision, document }));
    let output = js_sys::Object::new();
    js_sys::Reflect::set(&output, &"bytes".into(), &js_sys::Uint8Array::from(bytes.as_slice()))?;
    js_sys::Reflect::set(&output, &"revision".into(), &revision.to_string().into())?;
    Ok(output)
}

#[wasm_bindgen]
pub fn project_saved(revision: &str, name: &str) -> Result<bool, JsValue> {
    editor(|app| {
        let path = file_name(name)?;
        let Some(snapshot) = SNAPSHOT.with_borrow_mut(|snapshot| {
            let pending = snapshot.as_ref()?;
            if revision.parse().ok() == Some(pending.revision)
                && pending.document.editor_id.runtime_key() == app.doc.editor_id.runtime_key()
            {
                snapshot.take()
            } else {
                None
            }
        }) else {
            return Ok(false);
        };
        app.path = Some(PathBuf::from(path));
        app.saved = snapshot.document;
        let clean = !app.dirty();
        if clean && let Some(pending) = app.pending.take() {
            CTX.with(|context| {
                if let Some(context) = context.get() {
                    app.finish_pending(context, pending);
                }
            });
        }
        Ok(clean)
    })
    .inspect(|_| repaint())
}

#[wasm_bindgen]
pub fn take_file_request() -> Option<String> {
    REQUEST.take().map(str::to_owned)
}

#[wasm_bindgen]
pub fn workspace_status(message: &str) {
    let _ = editor(|app| {
        app.status = message.to_owned();
        Ok(())
    });
    repaint();
}
