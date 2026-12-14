import 'dart:convert';
import 'dart:isolate';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:pixelcraft_mobile/bridge/native_editor.dart';

void main() {
  const library = String.fromEnvironment('PIXELCRAFT_NATIVE_LIBRARY');
  test(
    'Native worker returns draft pixels without committing or leaking buffers',
    () async {
      final editor = NativeEditor();
      addTearDown(editor.close);
      await editor.start(library: library);
      final created = await editor.send('request', op: 0, a: 8, b: 8);
      final palette = (created['state'] as Map)['palette'] as List;
      final color = List<int>.from(palette[1] as List);
      final slots = [
        for (var i = 0; i < palette.length; i++)
          if (List<int>.from(palette[i] as List).join(',') == color.join(','))
            i,
      ];
      final packed = color[0] | color[1] << 8 | color[2] << 16 | color[3] << 24;
      await editor.send('stroke', phase: 0, color: packed, input: Uint8List(8));
      final painted = await editor.send('stroke', phase: 2);
      final revision = (painted['state'] as Map)['revision'];
      final adjustment = color[0] == 255 ? -1 : 1;
      for (var i = 0; i < 80; i++) {
        final preview = await editor.send(
          'request',
          op: 32,
          input: Uint8List.fromList(
            utf8.encode(
              jsonEncode({
                'revision': revision,
                'commands': [
                  {
                    'op': 'palette-adjust',
                    'slots': slots,
                    'space': 'rgb',
                    'delta': [adjustment, 0, 0],
                    'recolor': true,
                  },
                ],
              }),
            ),
          ),
        );
        final bytes = (preview['rgba'] as TransferableTypedData)
            .materialize()
            .asUint8List();
        expect(bytes.length, 8 * 8 * 4);
        expect(bytes.sublist(0, 4), [color[0] + adjustment, ...color.skip(1)]);
        expect((preview['state'] as Map)['revision'], revision);
        expect((preview['palettePreview'] as Map)['cells'], isA<List>());
        expect(
          (preview['palettePreview'] as Map)['slot_map'],
          List.generate(palette.length, (i) => i),
        );
      }
      final committed = await editor.send('request');
      final bytes = (committed['rgba'] as TransferableTypedData)
          .materialize()
          .asUint8List();
      expect(bytes.sublist(0, 4), color);
      expect((committed['state'] as Map)['revision'], revision);
      final applied = await editor.send(
        'request',
        op: 17,
        input: Uint8List.fromList(
          utf8.encode(
            jsonEncode({
              'revision': revision,
              'commands': [
                {
                  'op': 'palette-swap',
                  'first': 1,
                  'second': 2,
                  'preserve_artwork': true,
                },
              ],
            }),
          ),
        ),
      );
      final mapping = List.generate(palette.length, (i) => i);
      mapping[1] = 2;
      mapping[2] = 1;
      expect(applied['paletteSlotMap'], mapping);
    },
    skip: library.isEmpty
        ? 'Set PIXELCRAFT_NATIVE_LIBRARY to the built DLL'
        : false,
  );
}
