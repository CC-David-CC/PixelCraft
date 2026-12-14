import 'dart:isolate';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:flutter/services.dart';
import 'package:pixelcraft_mobile/bridge/native_editor.dart';
import 'package:pixelcraft_mobile/editor_controller.dart';
import 'package:pixelcraft_mobile/storage/recovery_store.dart';

class PreviewNative extends NativeEditor {
  int previews = 0;
  bool changed = false;
  bool dirty = false;
  bool failRecovery = false;
  int recoveries = 0;
  int acknowledgements = 0;
  @override
  Future<Map<String, dynamic>> send(
    String action, {
    int op = 2,
    int a = 0,
    int b = 0,
    Uint8List? input,
    int phase = 0,
    int color = 0,
    int size = 1,
  }) async {
    if (op == 32 && ++previews > 1) throw StateError('Rejected proposal');
    if (op == 15) {
      recoveries++;
      if (failRecovery) throw StateError('Snapshot unavailable');
    }
    if (op == 12) {
      acknowledgements++;
      dirty = false;
    }
    final draft = op == 32;
    return {
      'state': {
        'session': 1,
        'revision': changed ? 2 : 1,
        'width': 1,
        'height': 1,
        'frames': 1,
        'frame': 0,
        'durations': [100],
        'layer': 0,
        'layers': [],
        'palette': [
          [10, 20, 30, 255],
        ],
        'dirty': dirty,
        'undo': 0,
        'redo': 0,
      },
      if (draft)
        'palettePreview': {
          'palette': [
            [110, 20, 30, 255],
          ],
          'cells': [
            [0, 0],
          ],
          'slot_map': [0],
        },
      if (op == 15)
        'recovery': TransferableTypedData.fromList([
          Uint8List.fromList([1, 2, 3]),
        ]),
      if (op == 5)
        'project': TransferableTypedData.fromList([
          Uint8List.fromList([1, 2, 3]),
        ]),
      'rgba': TransferableTypedData.fromList([
        Uint8List.fromList([draft ? 110 : 10, 20, 30, 255]),
      ]),
    };
  }

  @override
  Future<void> close() async {}
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  test('save acknowledgement updates dirty state without replacing accepted preview', () async {
    const recoveryChannel = MethodChannel('pixelcraft/palette-save-recovery');
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(recoveryChannel, (_) async => null);
    messenger.setMockMethodCallHandler(
      EditorController.storage,
      (call) async => call.method == 'save' ? 'palette-test-key' : null,
    );
    final native = PreviewNative()..dirty = true;
    final editor = EditorController(
      backend: native,
      recoveryStore: RecoveryStore(channel: recoveryChannel),
    );
    try {
      await editor.command(2);
      await editor.previewPalette(
        [
          {
            'op': 'palette-adjust',
            'slots': [0],
            'space': 'rgb',
            'delta': [100, 0, 0],
          },
        ],
        revision: 1,
        accept: () => true,
      );
      await editor.save();
      expect(native.acknowledgements, 1);
      expect(editor.dirty, isFalse);
      final pixels = await editor.image!.toByteData(
        format: ui.ImageByteFormat.rawRgba,
      );
      expect(pixels!.getUint8(0), 110);
    } finally {
      editor.dispose();
      messenger.setMockMethodCallHandler(recoveryChannel, null);
      messenger.setMockMethodCallHandler(EditorController.storage, null);
    }
  });
  for (final failRecovery in [false, true]) {
    test(
      'recovery extraction preserves accepted preview on success or error ($failRecovery)',
      () async {
        const channel = MethodChannel('pixelcraft/palette-test-recovery');
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
            .setMockMethodCallHandler(channel, (_) async => null);
        final native = PreviewNative()
          ..dirty = true
          ..failRecovery = failRecovery;
        final editor = EditorController(
          backend: native,
          recoveryStore: RecoveryStore(channel: channel),
        );
        try {
          await editor.command(2);
          final commands = [
            {
              'op': 'palette-adjust',
              'slots': [0],
              'space': 'rgb',
              'delta': [100, 0, 0],
            },
          ];
          await editor.previewPalette(
            commands,
            revision: 1,
            accept: () => true,
          );
          await editor.flushRecovery();
          expect(native.recoveries, 1);
          var pixels = await editor.image!.toByteData(
            format: ui.ImageByteFormat.rawRgba,
          );
          expect(
            pixels!.getUint8(0),
            110,
            reason: 'read-only recovery must not publish committed pixels',
          );
          await editor.previewPalette(
            commands,
            revision: 1,
            accept: () => true,
          );
          pixels = await editor.image!.toByteData(
            format: ui.ImageByteFormat.rawRgba,
          );
          expect(pixels!.getUint8(0), 110);
          expect(editor.error, contains('Rejected proposal'));
        } finally {
          editor.dispose();
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
              .setMockMethodCallHandler(channel, null);
        }
      },
    );
  }
  for (final changed in [false, true]) {
    testWidgets(
      'failed preview retains last valid image only for unchanged target ($changed)',
      (tester) async {
        final native = PreviewNative();
        final editor = EditorController(backend: native);
        await tester.runAsync(() => editor.command(2));
        final commands = [
          {
            'op': 'palette-adjust',
            'slots': [0],
            'space': 'rgb',
            'delta': [100, 0, 0],
          },
        ];
        await tester.runAsync(
          () =>
              editor.previewPalette(commands, revision: 1, accept: () => true),
        );
        native.changed = changed;
        await tester.runAsync(
          () =>
              editor.previewPalette(commands, revision: 1, accept: () => true),
        );
        final pixels = await tester.runAsync(
          () => editor.image!.toByteData(format: ui.ImageByteFormat.rawRgba),
        );
        expect(pixels!.getUint8(0), changed ? 10 : 110);
        expect(editor.state['revision'], changed ? 2 : 1);
        expect(editor.error, contains('Rejected proposal'));
        editor.dispose();
        await tester.pump();
      },
    );
  }
}
