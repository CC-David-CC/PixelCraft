import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:pixelcraft_mobile/editor_controller.dart';
import 'package:pixelcraft_mobile/widgets/palette_editor.dart';

class PaletteFixture extends EditorController {
  @override
  bool get ready => true;
  bool rejectSwaps = false;
  void invalidate() {
    state['revision'] = 2;
    notifyListeners();
    notifyListeners();
    notifyListeners();
  }

  final previews = <List<Map<String, dynamic>>>[];
  final commits = <List<Map<String, dynamic>>>[];
  @override
  Future<Map<String, dynamic>?> previewPalette(
    List<Map<String, dynamic>> commands, {
    required int revision,
    required bool Function() accept,
  }) async {
    previews.add(commands);
    if (rejectSwaps && commands.any((c) => c['op'] == 'palette-swap')) {
      error = 'Transparent entry cannot be recolored';
      return null;
    }
    error = null;
    return {'palette': state['palette'], 'cells': state['palette_layout']};
  }

  @override
  Future<bool> applyPalette(
    List<Map<String, dynamic>> commands,
    int revision,
  ) async {
    commits.add(commands);
    return true;
  }

  @override
  Future<void> restorePalettePreview() async {}
}

void main() {
  for (final size in [const Size(412, 915), const Size(1280, 800)]) {
    testWidgets('palette selection and cancel are safe at $size', (
      tester,
    ) async {
      tester.view.physicalSize = size;
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      final editor = PaletteFixture()
        ..state = {
          'revision': 1,
          'palette': [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
          ],
          'palette_names': ['Red', 'Green'],
          'palette_layout': [
            [0, 0],
            [1, 0],
          ],
        };
      await tester.pumpWidget(
        MaterialApp(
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
      expect(find.text('Palette editor'), findsOneWidget);
      await tester.tap(find.byTooltip('Green • palette color 1'));
      await tester.pump();
      expect(find.text('2 selected'), findsOneWidget);
      await tester.tap(find.text('Cancel'));
      await tester.pumpAndSettle();
      expect(editor.commits, isEmpty);
      expect(tester.takeException(), isNull);
      await tester.pumpWidget(const SizedBox());
      editor.dispose();
    });
  }
  testWidgets(
    'clearing palette selection does not send an empty native transaction',
    (tester) async {
      final editor = PaletteFixture()
        ..state = {
          'revision': 1,
          'palette': [
            [255, 0, 0, 255],
          ],
          'palette_names': ['Red'],
          'palette_layout': [
            [0, 0],
          ],
        };
      await tester.pumpWidget(
        MaterialApp(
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
      await tester.tap(find.text('Clear'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.pumpAndSettle();
      expect(editor.previews, isEmpty);
      expect(find.text('0 selected'), findsOneWidget);
      await tester.tap(find.text('Cancel'));
      await tester.pumpAndSettle();
      await tester.pumpWidget(const SizedBox());
      editor.dispose();
    },
  );
  testWidgets('long frame palettes cannot overrun board coordinates', (
    tester,
  ) async {
    final editor = PaletteFixture()
      ..state = {
        'revision': 1,
        'palette': [
          [255, 0, 0, 255],
          [0, 255, 0, 255],
        ],
        'palette_slot_count': 1,
        'palette_names': ['Red'],
        'palette_layout': [
          [0, 0],
        ],
      };
    await tester.pumpWidget(
      MaterialApp(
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
    await tester.tap(find.text('Spatial board'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Color 1 • palette color 1'), findsNothing);
    expect(tester.takeException(), isNull);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    await tester.pumpWidget(const SizedBox());
    editor.dispose();
  });
  testWidgets('a rejected swap does not poison the next Apply', (tester) async {
    final editor = PaletteFixture()
      ..rejectSwaps = true
      ..state = {
        'revision': 1,
        'mode': 'Indexed',
        'palette': [
          [0, 0, 0, 0],
          [0, 255, 0, 255],
        ],
        'palette_names': ['Mask', 'Green'],
        'palette_layout': [
          [0, 0],
          [1, 0],
        ],
      };
    await tester.pumpWidget(
      MaterialApp(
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
    await tester.tap(find.byTooltip('Green • palette color 1'));
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pumpAndSettle();
    final swap = find.text('Swap colors · recolor artwork');
    await tester.ensureVisible(swap);
    final beforeProposal = editor.previews.length;
    await tester.tap(swap);
    await tester.pumpAndSettle();
    expect(
      editor.previews.length,
      beforeProposal + 1,
      reason: 'a rejected proposal must retain the accepted preview without replaying it',
    );
    expect(find.text('Transparent entry cannot be recolored'), findsOneWidget);
    await tester.tap(find.text('Apply'));
    await tester.pumpAndSettle();
    expect(
      editor.commits.single.any((c) => c['op'] == 'palette-swap'),
      isFalse,
    );
    await tester.pumpWidget(const SizedBox());
    editor.dispose();
  });
  testWidgets('repeated stale notifications dismiss only the owned dialog', (
    tester,
  ) async {
    final editor = PaletteFixture()
      ..state = {
        'revision': 1,
        'palette': [
          [255, 0, 0, 255],
        ],
        'palette_names': ['Red'],
        'palette_layout': [
          [0, 0],
        ],
      };
    await tester.pumpWidget(
      MaterialApp(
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
    await tester.tap(find.text('Spatial board'));
    await tester.pumpAndSettle();
    final arrange = find.text('Arrange around active swatch…');
    await tester.ensureVisible(arrange);
    await tester.tap(arrange);
    await tester.pumpAndSettle();
    expect(find.text('Replace arrangement?'), findsOneWidget);
    editor.invalidate();
    await tester.pumpAndSettle();
    expect(find.text('Palette editor'), findsNothing);
    expect(find.text('Replace arrangement?'), findsNothing);
    expect(find.text('Open'), findsOneWidget);
    expect(tester.takeException(), isNull);
    await tester.pumpWidget(const SizedBox());
    editor.dispose();
  });
  testWidgets('moving a visible color preserves hidden frame palette cells', (
    tester,
  ) async {
    final editor = PaletteFixture()
      ..state = {
        'revision': 1,
        'palette': [
          [255, 0, 0, 255],
          [0, 255, 0, 255],
        ],
        'palette_slot_count': 4,
        'palette_names': ['Red', 'Green'],
        'palette_layout': [
          [-1, 0],
          [-2, 0],
          [-3, 0],
          [-4, 0],
        ],
      };
    await tester.pumpWidget(
      MaterialApp(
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
    await tester.tap(find.text('Spatial board'));
    await tester.pumpAndSettle();
    final move = find.byTooltip('Move active swatch →');
    await tester.ensureVisible(move);
    await tester.tap(move);
    await tester.pumpAndSettle();
    final layout =
        editor.previews.last.firstWhere(
              (c) => c['op'] == 'palette-layout',
            )['cells']
            as List;
    expect(layout.length, 4);
    expect(layout[0], [0, 0]);
    expect(layout[2], [-3, 0]);
    expect(layout[3], [-4, 0]);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    await tester.pumpWidget(const SizedBox());
    editor.dispose();
  });
}
