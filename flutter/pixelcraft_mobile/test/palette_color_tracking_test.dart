import 'dart:isolate';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:pixelcraft_mobile/bridge/native_editor.dart';
import 'package:pixelcraft_mobile/editor_controller.dart';

class ColorNative extends NativeEditor {
  bool changed = false;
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
    if (op == 17) changed = true;
    return {
      'state': {
        'revision': changed ? 2 : 1,
        'width': 1,
        'height': 1,
        'frames': 1,
        'frame': 0,
        'durations': [100],
        'layer': 0,
        'layers': [],
        'palette': changed
            ? [
                [110, 20, 30, 255],
              ]
            : [
                [100, 20, 30, 255],
              ],
        'palette_names': ['Red'],
        'dirty': changed,
        'undo': changed ? 1 : 0,
        'redo': 0,
      },
      'rgba': TransferableTypedData.fromList([
        Uint8List.fromList([100, 20, 30, 255]),
      ]),
    };
  }

  @override
  Future<void> close() async {}
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const library = String.fromEnvironment('PIXELCRAFT_NATIVE_LIBRARY');
  test(
    'real shared draft mapping follows a swapped and adjusted drawing slot',
    () async {
      final backend = NativeEditor();
      await backend
          .start(library: library)
          .timeout(const Duration(seconds: 10));
      final editor = EditorController(backend: backend);
      try {
        await editor
            .command(0, a: 8, b: 8)
            .timeout(const Duration(seconds: 10));
        await editor
            .edits([
              {
                'op': 'convert-indexed',
                'palette': [
                  [0, 0, 0, 0],
                  [100, 20, 30, 255],
                  [0, 0, 200, 255],
                ],
              },
            ])
            .timeout(const Duration(seconds: 10));
        expect(editor.state['mode'], 'Indexed');
        editor.setColor(0xff64141e);
        final revision = editor.state['revision'] as int;
        final success = await editor
            .applyPalette([
              {
                'op': 'palette-swap',
                'first': 1,
                'second': 2,
                'preserve_artwork': true,
              },
              {
                'op': 'palette-adjust',
                'slots': [2],
                'space': 'rgb',
                'delta': [10, 0, 0],
              },
            ], revision)
            .timeout(const Duration(seconds: 10));
        expect(success, isTrue);
        expect(editor.color, 0xff6e141e);
        expect((editor.state['palette'] as List)[2], [110, 20, 30, 255]);
      } finally {
        editor.dispose();
        await backend.close();
      }
    },
    skip: library.isEmpty,
  );
  testWidgets('palette Apply follows a tracked drawing color', (tester) async {
    final editor = EditorController(backend: ColorNative());
    await tester.runAsync(() => editor.command(2));
    editor.setColor(0xff64141e);
    await tester.runAsync(
      () => editor.applyPalette([
        {
          'op': 'palette-adjust',
          'slots': [0],
          'space': 'rgb',
          'delta': [10, 0, 0],
        },
      ], 1),
    );
    expect(editor.color, 0xff6e141e);
    editor.dispose();
    await tester.pump();
  });
}
