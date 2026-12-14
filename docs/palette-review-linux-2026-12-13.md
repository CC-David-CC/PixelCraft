# Palette review — Linux, 2026-12-13

Reviewed the three PR #32 updates from `98af593` through `1decfc7`, plus the local fixes below.

## Findings fixed

- Sparse indexed cels with short frame palettes could skip recoloring implicit CLEAR pixels whose authored slot was absent from that frame palette. Dense cels used the existing RGBA fallback and produced different artwork. The edit and allocation preflight now use the same fallback detector.
- The same parity checks exposed two pre-existing edge cases: a transparent index absent from the frame palette, and legacy indexed cels without authored index planes. Both now follow the dense fallback behavior, while unchanged fallback colors retain sparse traversal.
- A loaded Flutter run exposed a startup recovery test that assumed image decoding completed within 50 ms. It now uses the existing bounded observable-state waiter. Production startup behavior is unchanged.

Parity and allocation-rejection regressions were observed failing before the core fixes and passing afterward. Allocation rejection leaves the original document unchanged; cancellation and linked-raster regression tests remain covered.

## Review scope

Independent code review covered the core storage changes, shared palette draft evaluation and desktop interactions. Source security review covered FFI packet dimensions/ownership, native buffer release, revision/deadline/commit boundaries, Flutter preview/recovery publication and allocation/cancellation. A second independent pass checked the final fallback fix and reproduced sparse/dense parity for authored indices present/absent and transparent indices inside/outside the frame palette. No remaining actionable findings were reported in this scope.

## UI evidence

Linux native X11 application: opened the 256-color editor, selected colors, changed an RGB offset, applied the edit and used Ctrl+Z; the dirty marker cleared and status reported Undo. Resizing to 683×384 kept the editor and footer reachable; a full-HD viewport was also checked.

The rendered-widget test generated twelve Board/Grid captures in light/dark themes at logical sizes 1000×760, 683×384 and 910×512 with scales 1, 1.25 and 1.5. Every one of 256 swatches and the footer controls was inside its expected bounds. Idle sizing and viewport-shrink regressions are included in the workspace suite.

Flutter widget renders cover 360×640, 915×412 and 1280×800 with 256 colors, scrolling, preview/footer visibility, numerical offsets, resize/keyboard preservation and reset. The native worker tests include 80 consecutive previews and indexed drawing-color tracking.

Runtime checks use Pixel Tablet and Pixel 7 API 35 emulators with the debug test application, separate from production. On the phone, Colors → Palette editor opened correctly, controls were reachable by scrolling, and a pending red-channel adjustment survived portrait → landscape → portrait rotation. Apply/Cancel and the preview remained reachable in both orientations. These are emulator checks, not physical-device or stylus validation. Native screenshot evidence is kept outside the repository in the local review outputs.

## Final results

- Rust workspace/all-targets: **915 passed, 0 failed, 17 optional tests ignored**.
- Workspace dependency boundaries, Rust formatting, strict Clippy and desktop/FFI builds passed.
- Flutter analysis: no issues. Full suite with the Linux native library: **70 passed**. A final focused rerun against the rebuilt library passed all four native-preview/color-tracking/recovery checks.
- Universal Android debug APK built for arm64-v8a and x86_64; all five native libraries passed the ELF/16 KiB alignment check.
- Actual tablet Apply enabled Undo; Undo then disabled Undo and enabled Redo, confirmed through Android accessibility state.

## Commands

```text
python3 checks/workspace-boundaries.py
cargo +1.95.0 fmt --all --check
cargo +1.95.0 clippy --workspace --locked --all-targets -- -D warnings
cargo +1.95.0 test --workspace --all-targets --locked
cargo +1.95.0 build --workspace --locked
flutter analyze --no-pub
flutter test --no-pub --dart-define=PIXELCRAFT_NATIVE_LIBRARY=<fresh-Linux-library>
python3 checks/build-android-rust.py --abi all
flutter build apk --debug --no-pub --target-platform android-arm64,android-x64
python3 checks/android-ci-apk.py <debug-apk>
```
