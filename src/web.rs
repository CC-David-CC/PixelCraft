// SPDX-License-Identifier: MIT
//! PixelCraft in the browser, for Playground (patches/aseprite.yaml in github.com/daijro/openplayground): the desktop
//! window on the page's canvas, and its files in Playground's Files.
//!
//! Files live in memory (playground.rs's `std::fs`): a file from Files comes in at its path (`browser:/Art/hero.pixel` is
//! `/Art/hero.pixel` here), and whatever PixelCraft writes outside /tmp (a save, an export) goes to Files after the
//! frame. The desktop's file dialogs ([`rfd`]) can't wait for an answer, so they ask Playground's after the frame and
//! give nothing now; when the answer comes, the menu action that began it (studio_action's) runs again and the dialog
//! answers at once. "Open in PixelCraft" and a dropped file run Open the same way.
use super::*;
use pixelcraft::playground::std::{self, fs};
use std::cell::{OnceCell, RefCell};
use std::path::Path;
use std::rc::Rc;
use wasm_bindgen::{JsCast as _, JsValue, closure::Closure};

pub(crate) mod workspace;

pub(crate) struct EditorJob<T>(Rc<RefCell<Option<T>>>);

impl<T> EditorJob<T> {
    pub(crate) fn is_finished(&self) -> bool {
        self.0.borrow().is_some()
    }

    pub(crate) fn join(self) -> Result<T, ()> {
        self.0.borrow_mut().take().ok_or(())
    }
}

pub(crate) fn run_editor_job<T: 'static>(job: impl FnOnce() -> T + 'static) -> EditorJob<T> {
    // The browser event loop runs jobs between frames. Reuse the existing
    // completion polling so an unfinished job never blocks the UI.
    let result = Rc::new(RefCell::new(None));
    let output = Rc::clone(&result);
    wasm_bindgen_futures::spawn_local(async move { *output.borrow_mut() = Some(job()) });
    EditorJob(result)
}

/// Memory only: files from the computer or a drop, and a save to download.
const TMP: &str = "/tmp";
pub(crate) const DOWNLOADS: &str = "/tmp/downloads";
const OFF: &str = "Could not use this file dialog: Lua scripts, extensions and tilesheet import are off in the browser build.";

/// A dialog the app asked for this frame.
struct Ask {
    save: bool,
    types: Vec<String>,
    name: String,
}

thread_local! {
    static CTX: OnceCell<egui::Context> = const { OnceCell::new() };
    static ASKED: RefCell<Option<Ask>> = const { RefCell::new(None) };
    /// The menu action running this frame (set by studio_action).
    static ACTION: RefCell<String> = const { RefCell::new(String::new()) };
    /// What the dialog being replayed answers.
    static ANSWER: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    /// Actions to run again, with the files that answer their dialog.
    static REPLAY: RefCell<Vec<(String, Vec<PathBuf>)>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn action(name: &str) {
    ACTION.set(name.into());
}

fn repaint() {
    CTX.with(|c| c.get().map(egui::Context::request_repaint));
}

/// The desktop's file dialogs: on the web they ask Playground's after the frame (`Web::after`).
pub(crate) mod rfd {
    use super::*;

    #[derive(Default)]
    pub struct FileDialog {
        types: Vec<String>,
        name: String,
    }

    impl FileDialog {
        pub fn new() -> Self {
            Self::default()
        }
        pub fn add_filter(mut self, _name: impl Into<String>, extensions: &[impl ToString]) -> Self {
            self.types.extend(extensions.iter().map(ToString::to_string));
            self
        }
        pub fn set_title(self, _title: impl Into<String>) -> Self {
            self
        }
        pub fn set_directory(self, _dir: impl AsRef<Path>) -> Self {
            self
        }
        pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
            self.name = name.into();
            self
        }
        fn ask(self, save: bool) -> Vec<PathBuf> {
            let answer = ANSWER.take();
            if answer.is_empty() {
                ASKED.set(Some(Ask { save, types: self.types, name: self.name }));
            }
            answer
        }
        pub fn pick_file(self) -> Option<PathBuf> {
            self.ask(false).into_iter().next()
        }
        pub fn pick_files(self) -> Option<Vec<PathBuf>> {
            Some(self.ask(false)).filter(|a| !a.is_empty())
        }
        pub fn pick_folder(self) -> Option<PathBuf> {
            self.ask(false).into_iter().next()
        }
        pub fn save_file(self) -> Option<PathBuf> {
            self.ask(true).into_iter().next()
        }
    }

    /// The desktop's message boxes can't wait for an answer either: they answer Cancel (No) and the action stops.
    #[derive(Default)]
    pub struct MessageDialog;

    pub enum MessageButtons {
        YesNo,
        YesNoCancelCustom(String, String, String),
    }

    #[derive(PartialEq)]
    pub enum MessageDialogResult {
        Yes,
        No,
        Cancel,
        Custom(String),
    }

    impl MessageDialog {
        pub fn new() -> Self {
            Self
        }
        pub fn set_title(self, _title: impl Into<String>) -> Self {
            self
        }
        pub fn set_description(self, _text: impl Into<String>) -> Self {
            self
        }
        pub fn set_buttons(self, _buttons: MessageButtons) -> Self {
            self
        }
        pub fn show(self) -> MessageDialogResult {
            MessageDialogResult::Cancel
        }
    }
}

fn get(o: &JsValue, k: &str) -> JsValue {
    js_sys::Reflect::get(o, &k.into()).unwrap_or(JsValue::UNDEFINED)
}

/// `playgroundFiles[method](...args)`; None when the page has none or it threw.
fn call(method: &str, args: &[JsValue]) -> Option<JsValue> {
    let api = Some(get(&js_sys::global(), "playgroundFiles")).filter(JsValue::is_object)?;
    let f = get(&api, method).dyn_into::<js_sys::Function>().ok()?;
    f.apply(&api, &args.iter().collect::<js_sys::Array>()).ok()
}

async fn wait(v: Option<JsValue>) -> Option<JsValue> {
    let promise = v?.dyn_into::<js_sys::Promise>().ok()?;
    wasm_bindgen_futures::JsFuture::from(promise).await.ok().filter(|v| !v.is_null() && !v.is_undefined())
}

fn options(pairs: &[(&str, JsValue)]) -> JsValue {
    let o = js_sys::Object::new();
    for (k, v) in pairs {
        let _ = js_sys::Reflect::set(&o, &(*k).into(), v);
    }
    o.into()
}

/// A file from Files (`{ path, name, bytes }`) into memory at its path (one from the computer goes to `/tmp`).
fn bring_in(file: &JsValue) -> Option<PathBuf> {
    let name = get(file, "name").as_string()?;
    let path = match get(file, "path").as_string() {
        Some(p) => PathBuf::from(p.strip_prefix("browser:")?),
        None => Path::new(TMP).join(Path::new(&name).file_name()?),
    };
    fs::put(&path, js_sys::Uint8Array::new(&get(file, "bytes")).to_vec());
    Some(path)
}

/// Opens a file that came in ("Open in PixelCraft", a drop) as Open does.
fn open(path: PathBuf) {
    REPLAY.with_borrow_mut(|r| r.push(("open".into(), vec![path])));
    repaint();
}

/// The page's app: the window, then what it asked of the page.
pub(crate) struct Web {
    app: PixelCraft,
    unsaved: bool,
}

impl Web {
    /// After the window's frame: the answers to earlier dialogs, the dialog it asked for, and what it wrote.
    fn after(&mut self) {
        let action = ACTION.take();
        for (action, files) in REPLAY.take() {
            if action == "open" && let Some(path) = files.first() {
                self.app.open_recent(path.clone());
                continue;
            }
            ANSWER.set(files);
            self.app.action(&action);
            ANSWER.take();
            // A file from the computer or a download has no place in Files: Save asks where.
            if self.app.path.as_deref().is_some_and(|p| p.starts_with(TMP)) {
                self.app.path = None;
            }
        }
        if let Some(ask) = ASKED.take() {
            // The welcome page's Open and the unsaved-changes Save run no menu action.
            let action = match (action.as_str(), ask.save, ask.types.iter().any(|t| t == "pixel")) {
                ("", true, _) => "save".into(),
                ("", false, true) => "open".into(),
                _ => action,
            };
            if action.is_empty() {
                self.app.status = OFF.into();
            } else {
                let types = JsValue::from(ask.types.iter().map(|t| JsValue::from(t.as_str())).collect::<js_sys::Array>());
                let asked = if ask.save {
                    call("saveAs", &[options(&[("name", ask.name.as_str().into()), ("types", types)])])
                } else {
                    call("open", &[options(&[("types", types)])])
                };
                wasm_bindgen_futures::spawn_local(async move {
                    let Some(answer) = wait(asked).await else { return };
                    let files = if ask.save {
                        match get(&answer, "path").as_string() {
                            Some(p) => p.strip_prefix("browser:").map(PathBuf::from),
                            None => Some(Path::new(DOWNLOADS).join(&ask.name)),
                        }
                        .into_iter()
                        .collect()
                    } else {
                        js_sys::Array::from(&answer).iter().filter_map(|f| bring_in(&f)).collect()
                    };
                    REPLAY.with_borrow_mut(|r| r.push((action, files)));
                    repaint();
                });
            }
        }
        for p in fs::changes() {
            if p.starts_with(DOWNLOADS) {
                if let (Ok(bytes), Some(name)) = (fs::read(&p), p.file_name()) {
                    call("download", &[name.to_string_lossy().as_ref().into(), js_sys::Uint8Array::from(bytes.as_slice()).into()]);
                    let _ = fs::remove_file(&p);
                    fs::changes();
                }
            } else if !p.starts_with(TMP) {
                let target = JsValue::from(format!("browser:{}", p.display()));
                if fs::is_file(&p) {
                    call("write", &[target, js_sys::Uint8Array::from(fs::read(&p).unwrap_or_default().as_slice()).into()]);
                } else if !fs::exists(&p) {
                    call("remove", &[target]);
                }
            }
        }
        if self.unsaved != self.app.dirty() {
            self.unsaved = self.app.dirty();
            call("setUnsaved", &[self.unsaved.into()]);
        }
    }
}

impl ::eframe::App for Web {
    fn as_any_mut(&mut self) -> Option<&mut dyn ::std::any::Any> {
        Some(self)
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        ::eframe::App::raw_input_hook(&mut self.app, ctx, raw_input);
        // A dropped file is only a name on the web: its bytes are read, then it is opened as "Open in PixelCraft" is.
        for f in std::mem::take(&mut raw_input.dropped_files) {
            wasm_bindgen_futures::spawn_local(async move {
                if let (Ok(bytes), Some(name)) = (f.bytes_async().await, f.path().file_name()) {
                    let path = Path::new(TMP).join("dropped").join(name);
                    fs::put(&path, bytes);
                    open(path);
                }
            });
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut ::eframe::Frame) {
        ::eframe::App::ui(&mut self.app, ui, frame);
        self.after();
        // A link opens in a new tab, as the desktop opens the browser, rather than replacing the app.
        ui.ctx().output_mut(|o| {
            for command in &mut o.commands {
                if let egui::OutputCommand::OpenUrl(url) = command {
                    url.new_tab = true;
                }
            }
        });
    }
}

/// `eframe::run_native` on the web: the app is made against the page's context, so what it starts wakes the page.
pub fn main() {
    let _ = fs::create_dir_all(DOWNLOADS);
    std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&format!("PixelCraft: {info}").into())));
    call("onOpen", &[Closure::<dyn Fn(JsValue)>::new(|file| {
        if let Some(path) = bring_in(&file) {
            open(path);
        }
    })
    .into_js_value()]);
    wasm_bindgen_futures::spawn_local(async move {
        let document = web_sys::window().and_then(|w| w.document()).expect("no document");
        let canvas = document
            .get_element_by_id("pixelcraft_canvas")
            .and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("no #pixelcraft_canvas");
        let creator = |cc: &::eframe::CreationContext<'_>| -> Result<Box<dyn ::eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
            CTX.with(|c| c.set(cc.egui_ctx.clone()).ok());
            Ok(Box::new(Web { app: PixelCraft::new(cc, None), unsaved: false }))
        };
        let runner = ::eframe::WebRunner::new();
        let options = ::eframe::WebOptions {
            renderer: ::eframe::Renderer::Glow,
            ..Default::default()
        };
        let started = runner.start(canvas, options, Box::new(creator)).await;
        if started.is_ok() {
            workspace::register(runner);
        }
        if let Some(loading) = document.get_element_by_id("pixelcraft_loading") {
            match started {
                Ok(()) => loading.remove(),
                Err(e) => loading.set_text_content(Some(&format!("PixelCraft could not start: {e:?}"))),
            }
        }
    });
}
