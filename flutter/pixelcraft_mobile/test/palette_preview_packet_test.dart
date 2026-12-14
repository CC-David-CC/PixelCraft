import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:pixelcraft_mobile/bridge/palette_preview_packet.dart';

Uint8List packet() {
  final metadata = utf8.encode(
    jsonEncode({
      'palette': [
        [10, 20, 30, 255],
      ],
      'cells': [
        [0, 0],
      ],
    }),
  );
  final bytes = Uint8List(16 + metadata.length + 4);
  bytes.setAll(0, ascii.encode('PCP1'));
  final header = ByteData.sublistView(bytes);
  header.setUint32(4, metadata.length, Endian.little);
  header.setUint32(8, 1, Endian.little);
  header.setUint32(12, 1, Endian.little);
  bytes.setAll(16, metadata);
  bytes.setAll(16 + metadata.length, [10, 20, 30, 255]);
  return bytes;
}

void main() {
  test('Preview envelope separates small metadata and exact binary pixels', () {
    final preview = decodePalettePreview(packet());
    expect(preview.metadata['palette'], [
      [10, 20, 30, 255],
    ]);
    expect(preview.rgba, [10, 20, 30, 255]);
  });
  test(
    'Preview rejects truncation, trailing pixels and oversized dimensions',
    () {
      final bytes = packet();
      for (var length = 0; length < bytes.length; length++) {
        expect(
          () => decodePalettePreview(Uint8List.sublistView(bytes, 0, length)),
          throwsFormatException,
        );
      }
      expect(
        () => decodePalettePreview(Uint8List.fromList([...bytes, 0])),
        throwsFormatException,
      );
      ByteData.sublistView(bytes).setUint32(8, 257, Endian.little);
      expect(() => decodePalettePreview(bytes), throwsFormatException);
    },
  );
  test(
    'Preview rejects unknown version and metadata lengths before slicing',
    () {
      final bytes = packet();
      bytes[3] = 50;
      expect(() => decodePalettePreview(bytes), throwsFormatException);
      bytes[3] = 49;
      ByteData.sublistView(bytes).setUint32(4, 0xffffffff, Endian.little);
      expect(() => decodePalettePreview(bytes), throwsFormatException);
    },
  );
}
