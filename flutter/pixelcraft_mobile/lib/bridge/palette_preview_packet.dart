import 'dart:convert';
import 'dart:typed_data';

/// An owned native response: a small JSON description followed by binary RGBA8.
/// Views only reference the Dart copy, never a borrowed native buffer.
({Map<String, dynamic> metadata, Uint8List rgba}) decodePalettePreview(
  Uint8List bytes,
) {
  if (bytes.length < 16 ||
      bytes[0] != 80 ||
      bytes[1] != 67 ||
      bytes[2] != 80 ||
      bytes[3] != 49) {
    throw const FormatException('Unsupported palette preview header');
  }
  final header = ByteData.sublistView(bytes);
  final metadataLength = header.getUint32(4, Endian.little);
  final width = header.getUint32(8, Endian.little);
  final height = header.getUint32(12, Endian.little);
  if (width < 1 ||
      width > 256 ||
      height < 1 ||
      height > 256 ||
      metadataLength > 64 * 1024 ||
      bytes.length != 16 + metadataLength + width * height * 4) {
    throw const FormatException('Invalid palette preview dimensions or length');
  }
  final metadata = jsonDecode(
    utf8.decode(Uint8List.sublistView(bytes, 16, 16 + metadataLength)),
  );
  if (metadata is! Map<String, dynamic> ||
      metadata['palette'] is! List ||
      metadata['cells'] is! List ||
      (metadata['palette'] as List).length > 256 ||
      (metadata['cells'] as List).length > 256) {
    throw const FormatException('Invalid palette preview metadata');
  }
  return (
    metadata: metadata,
    rgba: Uint8List.sublistView(bytes, 16 + metadataLength),
  );
}
