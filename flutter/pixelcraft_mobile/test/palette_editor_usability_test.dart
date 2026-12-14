import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:pixelcraft_mobile/widgets/palette_editor.dart';

import 'palette_editor_test.dart' show PaletteFixture;

Future<void> capture(WidgetTester tester, String name) async {
  if (Platform.environment['PALETTE_UI_EVIDENCE'] case final String folder) {
    final boundary = tester.firstRenderObject<RenderRepaintBoundary>(
      find.byKey(const ValueKey('palette-test-screen')),
    );
    await tester.runAsync(() async {
      final image = await boundary.toImage();
      final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
      await File('$folder/$name.png').writeAsBytes(bytes!.buffer.asUint8List());
      image.dispose();
    });
  }
}

Future<PaletteFixture> openEditor(
  WidgetTester tester, {
  Size size = const Size(412, 915),
  int paletteSize = 2,
}) async {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
  final editor = PaletteFixture()
    ..color = 0xff00ff00
    ..state = {
      'revision': 1,
      'mode': 'Indexed',
      'palette': [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        for (var i = 2; i < paletteSize; i++)
          [i, (i * 19) % 256, (i * 37) % 256, 255],
      ],
      'palette_names': ['Red', 'Green'],
      'palette_layout': [
        [0, 0],
        [1, 0],
        for (var i = 2; i < paletteSize; i++) [i % 8, i ~/ 8],
      ],
    };
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder);
  canvas.drawRect(
    const Rect.fromLTWH(0, 0, 32, 32),
    Paint()..color = Colors.green,
  );
  editor.image = await recorder.endRecording().toImage(32, 32);
  await tester.pumpWidget(
    MaterialApp(
      theme: ThemeData(fontFamily: 'Roboto'),
      builder: (context, child) => RepaintBoundary(
        key: const ValueKey('palette-test-screen'),
        child: child,
      ),
      home: Builder(
        builder: (context) => Scaffold(
          body: TextButton(
            onPressed: () => showPaletteEditor(context, editor),
            child: const Text('Open'),
          ),
        ),
      ),
    ),
  );
  await tester.tap(find.text('Open'));
  await tester.pumpAndSettle();
  addTearDown(() async {
    await tester.pumpWidget(const SizedBox());
    editor.dispose();
  });
  return editor;
}

void main() {
  testWidgets('an old Apply callback cannot bypass a pending preview', (
    tester,
  ) async {
    final editor = await openEditor(tester);
    final apply = tester
        .widget<FilledButton>(find.widgetWithText(FilledButton, 'Apply'))
        .onPressed!;
    tester.widget<Slider>(find.byType(Slider).first).onChanged!(42);
    apply();
    await tester.pump();
    expect(
      editor.commits,
      isEmpty,
      reason: 'Apply must recheck its guard before sending commands',
    );
  });
  setUpAll(() async {
    if (Platform.environment['PALETTE_UI_FONT'] case final String font) {
      final loader = FontLoader('Roboto');
      loader.addFont(
        Future.value(ByteData.sublistView(await File(font).readAsBytes())),
      );
      await loader.load();
      final icons = FontLoader('MaterialIcons');
      icons.addFont(
        Future.value(
          ByteData.sublistView(
            await File('${File(font).parent.path}/materialicons-regular.otf')
                .readAsBytes(),
          ),
        ),
      );
      await icons.load();
    }
  });
  testWidgets(
    'starts with the active drawing color as selection and spatial anchor',
    (tester) async {
      final editor = await openEditor(tester);
      expect(
        find.bySemanticsLabel(
          'Green, palette color 1, active swatch and arrangement anchor',
        ),
        findsOneWidget,
      );
      await tester.tap(find.text('Spatial board'));
      await tester.pumpAndSettle();
      final arrange = find.text('Arrange around active swatch…');
      await tester.ensureVisible(arrange);
      await tester.tap(arrange);
      await tester.pumpAndSettle();
      await tester.tap(find.text('Replace arrangement'));
      await tester.pumpAndSettle();
      expect(editor.previews.last.first['anchor'], 1);
    },
  );

  testWidgets(
    'resize and keyboard metrics preserve pending adjustments until Apply',
    (tester) async {
      final editor = await openEditor(tester);
      final slider = tester.widget<Slider>(find.byType(Slider).first);
      slider.onChanged!(23);
      tester.view.physicalSize = const Size(915, 412);
      await tester.pumpAndSettle();
      tester.view.viewInsets = const FakeViewPadding(bottom: 120);
      addTearDown(tester.view.resetViewInsets);
      await tester.pumpAndSettle();
      expect(find.text('Palette editor'), findsOneWidget);
      await tester.tap(find.text('Apply'));
      await tester.pumpAndSettle();
      expect(editor.commits.single.last['delta'], [23, 0, 0]);
      expect(editor.commits.single.last['slots'], [1]);
    },
  );

  testWidgets(
    'numeric offsets support exact values and reset without clearing selection',
    (tester) async {
      final editor = await openEditor(tester);
      final red = find.byKey(const ValueKey('palette-offset-rgb-0'));
      await tester.ensureVisible(red);
      await tester.enterText(red, '-17');
      await tester.pumpAndSettle();
      expect(editor.previews.last.last['delta'], [-17, 0, 0]);
      await tester.tap(find.text('HSL'));
      await tester.pumpAndSettle();
      final saturation = find.byKey(const ValueKey('palette-offset-hsl-1'));
      await tester.ensureVisible(saturation);
      await tester.enterText(saturation, '12.5');
      await tester.pumpAndSettle();
      expect(editor.previews.last.last['delta'], [0, .125, 0]);
      final reset = find.text('Reset adjustments');
      await tester.ensureVisible(reset);
      await tester.tap(reset);
      await tester.pumpAndSettle();
      expect(editor.previews.last.last['delta'], [0, 0, 0]);
      expect(find.text('1 selected'), findsOneWidget);
    },
  );

  testWidgets(
    'swap actions are discoverable and disabled until two colors selected',
    (tester) async {
      await openEditor(tester);
      final swap = find.widgetWithText(
        OutlinedButton,
        'Swap positions · keep artwork',
      );
      expect(swap, findsOneWidget);
      expect(tester.widget<OutlinedButton>(swap).onPressed, isNull);
      await tester.tap(find.byTooltip('Red • palette color 0'));
      await tester.pumpAndSettle();
      expect(tester.widget<OutlinedButton>(swap).onPressed, isNotNull);
    },
  );

  for (final size in [
    const Size(360, 640),
    const Size(915, 412),
    const Size(1280, 800),
  ]) {
    testWidgets(
      'full 256-color palette keeps preview and Apply reachable at $size',
      (tester) async {
        await openEditor(tester, size: size, paletteSize: 256);
        expect(
          find.byKey(const ValueKey('palette-artwork-preview')).hitTestable(),
          findsOneWidget,
        );
        expect(find.text('Apply').hitTestable(), findsOneWidget);
        await capture(
          tester,
          'palette-256-${size.width.toInt()}x${size.height.toInt()}',
        );
        await tester.tap(find.text('Spatial board'));
        await tester.pumpAndSettle();
        expect(find.text('Apply').hitTestable(), findsOneWidget);
        expect(tester.takeException(), isNull);
      },
    );
    testWidgets(
      'preview and commit controls stay visible while scrolling at $size',
      (tester) async {
        await openEditor(tester, size: size);
        final preview = find.byKey(const ValueKey('palette-artwork-preview'));
        expect(preview.hitTestable(), findsOneWidget);
        final dimensions = '${size.width.toInt()}x${size.height.toInt()}';
        await capture(tester, 'palette-$dimensions-top');
        await tester.drag(
          find.byType(SingleChildScrollView).first,
          const Offset(0, -700),
        );
        await tester.pumpAndSettle();
        expect(preview.hitTestable(), findsOneWidget);
        expect(find.text('Apply').hitTestable(), findsOneWidget);
        await capture(tester, 'palette-$dimensions');
        await tester.ensureVisible(find.text('Spatial board'));
        await tester.tap(find.text('Spatial board'));
        await tester.pumpAndSettle();
        await capture(tester, 'palette-$dimensions-board');
      },
    );
  }
}
