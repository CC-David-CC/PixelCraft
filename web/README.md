# PixelCraft in WebOS

Build the browser editor from the repository root with Rust 1.99.1, the
`wasm32-unknown-unknown` target, and wasm-bindgen CLI 0.2.129.

```sh
scripts/build-web.sh /absolute/path/to/pixelcraft-site
```

The static output uses WebGL and can be served under any URL prefix. The
WebOS bundle places it in `native/` and uses `web/mount.mjs` as `index.mjs`
with the viewer's existing Binary Studio host and stylesheet.

Use **Open**, **Import**, **Save**, and **Save as** in the WebOS window.
Saving writes an editable `.pixel` project with its layers and animation
frames. Each tab keeps its own Files path and last saved revision. If
another client changes that revision, **Save as** can preserve both copies.
Artwork exports use the browser's download folder.
Browser recovery is tied to confirmed Files saves. Native MP4 export uses
FFmpeg and remains a desktop workflow.

The starting browser port is the MIT-licensed PixelCraft patch in
[OpenPlayground](https://github.com/daijro/openplayground/tree/4317d6b7ec991926713fd1af1bc715c42c0e8a55/patches/aseprite).
See `LICENSE-OPENPLAYGROUND`.
