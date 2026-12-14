import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../editor_controller.dart';

Future<void> showPaletteEditor(BuildContext context, EditorController editor) =>
    showDialog<void>(
      context: context,
      builder: (_) => PaletteEditorDialog(editor: editor),
    );

class PaletteEditorDialog extends StatefulWidget {
  const PaletteEditorDialog({super.key, required this.editor});
  final EditorController editor;
  @override
  State<PaletteEditorDialog> createState() => _PaletteEditorState();
}

class _PaletteEditorState extends State<PaletteEditorDialog> {
  late final int _revision;
  late List<List<int>> _colors, _cells;
  late final List<List<int>> _initialColors, _initialCells;
  ModalRoute<dynamic>? _route;
  bool _closing = false, _waiting = false, _validDraft = true;
  final _selected = <int>{};
  final _operations = <Map<String, dynamic>>[];
  final _rgb = [0.0, 0.0, 0.0], _hsl = [0.0, 0.0, 0.0];
  final _offsetInputs = List.generate(
    6,
    (_) => TextEditingController(text: '0'),
  );
  final _invalidInputs = <int>{};
  bool _useHsl = false,
      _recolor = false,
      _board = false,
      _applying = false,
      _previewing = false;
  int _anchor = 0, _generation = 0;
  Timer? _timer;
  String? _error;
  EditorController get editor => widget.editor;
  @override
  void initState() {
    super.initState();
    _revision = (editor.state['revision'] as int?) ?? 0;
    _colors = [
      for (final p in editor.state['palette'] as List? ?? [])
        List<int>.from(p as List),
    ];
    final slotCount =
        (editor.state['palette_slot_count'] as int?) ?? _colors.length;
    _colors = _colors.take(slotCount).toList();
    final active = _colors.indexWhere(
      (p) => Color.fromARGB(p[3], p[0], p[1], p[2]).toARGB32() == editor.color,
    );
    _anchor = active < 0 ? 0 : active;
    if (_colors.isNotEmpty) _selected.add(_anchor);
    _cells = [
      for (var i = 0; i < slotCount; i++) [i % 8, i ~/ 8],
    ];
    final saved = editor.state['palette_layout'] as List?;
    if (saved != null && saved.length == _cells.length) {
      _cells = [for (final p in saved) List<int>.from(p as List)];
    }
    _initialColors = _colors.map((p) => List<int>.from(p)).toList();
    _initialCells = _cells.map((p) => List<int>.from(p)).toList();
    editor.addListener(_editorChanged);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _route ??= ModalRoute.of(context);
  }

  void _invalidate() {
    if (_closing || !mounted) return;
    _closing = true;
    _generation++;
    _timer?.cancel();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final route = _route;
      if (!mounted || route == null || !route.isActive) return;
      final navigator = Navigator.of(context);
      navigator.popUntil((r) => identical(r, route));
      if (route.isActive) navigator.removeRoute(route);
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  void _editorChanged() {
    if (!_applying && editor.state['revision'] != _revision) _invalidate();
  }

  @override
  void dispose() {
    for (final input in _offsetInputs) {
      input.dispose();
    }
    editor.removeListener(_editorChanged);
    _generation++;
    _timer?.cancel();
    unawaited(editor.restorePalettePreview());
    super.dispose();
  }

  List<Map<String, dynamic>> _commands() => [
    ..._operations,
    if (_selected.isNotEmpty)
      {
        'op': 'palette-adjust',
        'slots': (_selected.toList()..sort()),
        'space': _useHsl ? 'hsl' : 'rgb',
        'delta': _useHsl
            ? [_hsl[0], _hsl[1] / 100, _hsl[2] / 100]
            : _rgb.map((v) => v.round()).toList(),
        'recolor': _recolor,
      },
  ];
  void _acceptPreview(Map<String, dynamic> result) {
    _cells = [
      for (final p in result['cells'] as List) List<int>.from(p as List),
    ];
    _colors = [
      for (final p in (result['palette'] as List).take(_cells.length))
        List<int>.from(p as List),
    ];
  }

  void _schedule() {
    _timer?.cancel();
    final generation = ++_generation;
    setState(() {
      _waiting = true;
      _validDraft = false;
    });
    _timer = Timer(const Duration(milliseconds: 180), () async {
      if (!mounted || _applying || _closing) return;
      if (_previewing) {
        _schedule();
        return;
      }
      await _requestPreview(generation, _commands());
    });
  }

  Future<void> _requestPreview(
    int generation,
    List<Map<String, dynamic>> commands, {
    Map<String, dynamic>? operation,
  }) async {
    setState(() => _previewing = true);
    Map<String, dynamic>? result;
    if (commands.isEmpty) {
      await editor.restorePalettePreview();
    } else {
      result = await editor.previewPalette(
        commands,
        revision: _revision,
        accept: () =>
            mounted && generation == _generation && !_applying && !_closing,
      );
    }
    if (!mounted) return;
    setState(() {
      _previewing = false;
      if (generation != _generation) return;
      _waiting = false;
      if (commands.isEmpty) {
        _validDraft = true;
        _colors = _initialColors.map((p) => List<int>.from(p)).toList();
        _cells = _initialCells.map((p) => List<int>.from(p)).toList();
        _error = null;
      } else if (result != null) {
        if (operation != null) _operations.add(operation);
        _validDraft = true;
        _acceptPreview(result);
        _error = null;
      } else {
        // A proposal never entered the accepted request. Keep its valid preview;
        // ordinary adjustment failures instead disable Apply until corrected.
        if (operation == null) _validDraft = false;
        _error = editor.error ?? 'Could not preview this operation.';
      }
    });
  }

  Future<void> _addOperation(Map<String, dynamic> operation) async {
    if (_waiting || _previewing || _applying) return;
    if (_operations.length >= 30) {
      setState(
        () => _error = 'Apply these changes before adding more operations.',
      );
      return;
    }
    _timer?.cancel();
    final generation = ++_generation;
    final commands = [
      ..._operations,
      operation,
      ..._commands().skip(_operations.length),
    ];
    await _requestPreview(generation, commands, operation: operation);
  }

  void _move(int slot, List<int> cell) {
    if (cell.any((v) => v.abs() > 256)) {
      setState(() => _error = 'Keep palette cells within −256…256.');
      return;
    }
    if (_cells.indexed.any(
      (e) => e.$1 != slot && e.$2[0] == cell[0] && e.$2[1] == cell[1],
    )) {
      setState(() => _error = 'Choose an empty palette cell.');
      return;
    }
    final cells = _cells.map((p) => List<int>.from(p)).toList();
    cells[slot] = cell;
    _addOperation({'op': 'palette-layout', 'cells': cells});
  }

  bool get _canApply =>
      !_closing &&
      !_applying &&
      !_previewing &&
      !_waiting &&
      _invalidInputs.isEmpty &&
      _validDraft;

  Future<void> _apply() async {
    if (!_canApply) return;
    if (_commands().isEmpty) {
      Navigator.pop(context);
      return;
    }
    _timer?.cancel();
    _generation++;
    setState(() => _applying = true);
    final success = await editor.applyPalette(_commands(), _revision);
    if (!mounted) return;
    if (success) {
      Navigator.pop(context);
    } else {
      setState(() {
        _applying = false;
        _error = editor.error ?? 'Sprite changed or editor is busy. Retry or reopen the palette editor.';
      });
    }
  }

  String _name(int i) {
    final names = editor.state['palette_names'] as List? ?? [];
    return i < names.length && (names[i] as String).isNotEmpty
        ? names[i] as String
        : 'Color $i';
  }

  Color _color(int i) {
    final p = _colors[i];
    return Color.fromARGB(p[3], p[0], p[1], p[2]);
  }

  Widget _swatch(int i) {
    final selected = _selected.contains(i);
    return Tooltip(
      message: '${_name(i)} • palette color $i',
      triggerMode: _board
          ? TooltipTriggerMode.manual
          : TooltipTriggerMode.longPress,
      child: Semantics(
        label:
            '${_name(i)}, palette color $i${i == _anchor ? ', active swatch and arrangement anchor' : ''}',
        selected: selected,
        button: true,
        child: InkWell(
          onTap: _applying
              ? null
              : () {
                  setState(() {
                    if (selected) {
                      _selected.remove(i);
                    } else {
                      _selected.add(i);
                    }
                    _anchor = i;
                  });
                  _schedule();
                },
          borderRadius: BorderRadius.circular(8),
          child: Container(
            width: 48,
            height: 48,
            decoration: BoxDecoration(
              color: _color(i),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(
                color: selected
                    ? Theme.of(context).colorScheme.primary
                    : Theme.of(context).colorScheme.outline,
                width: selected ? 3 : 1,
              ),
            ),
            child: i == _anchor || selected
                ? Icon(
                    i == _anchor ? Icons.my_location : Icons.check,
                    color: _color(i).computeLuminance() > .5
                        ? Colors.black
                        : Colors.white,
                  )
                : null,
          ),
        ),
      ),
    );
  }

  Widget _boardView() => LayoutBuilder(
    builder: (context, constraints) {
      if (_cells.isEmpty) return const SizedBox();
      final positions = [
        for (final c in _cells)
          Offset(math.sqrt(3) * (c[0] + c[1] / 2) * 32, 1.5 * c[1] * 32),
      ];
      final minX = positions.map((p) => p.dx).reduce(math.min),
          minY = positions.map((p) => p.dy).reduce(math.min);
      final width = positions.map((p) => p.dx).reduce(math.max) - minX + 64,
          height = positions.map((p) => p.dy).reduce(math.max) - minY + 64;
      return SizedBox(
        height: 220,
        child: InteractiveViewer(
          constrained: false,
          boundaryMargin: const EdgeInsets.all(120),
          minScale: .1,
          maxScale: 3,
          child: SizedBox(
            width: width,
            height: height,
            child: Stack(
              children: [
                for (var i = 0; i < _colors.length; i++)
                  Positioned(
                    left: positions[i].dx - minX + 8,
                    top: positions[i].dy - minY + 8,
                    child: _DraggableSwatch(
                      onMove: (delta) {
                        final dr = (delta.dy / 48).round();
                        final dq = (delta.dx / (math.sqrt(3) * 32) - dr / 2)
                            .round();
                        _move(i, [_cells[i][0] + dq, _cells[i][1] + dr]);
                      },
                      child: ClipPath(
                        clipper: const _HexClipper(),
                        child: _swatch(i),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      );
    },
  );

  Widget _offsetControl(int i) {
    final hsl = _useHsl;
    final input = (hsl ? 3 : 0) + i;
    final values = hsl ? _hsl : _rgb;
    final limit = hsl ? (i == 0 ? 360.0 : 100.0) : 255.0;
    final label = (hsl
        ? ['Hue °', 'Saturation %', 'Lightness %']
        : ['Red', 'Green', 'Blue'])[i];
    return Padding(
      padding: const EdgeInsets.only(top: 12),
      child: Row(
        children: [
          Expanded(
            child: Slider(
              value: values[i],
              min: -limit,
              max: limit,
              divisions: hsl ? (limit * 20).round() : 510,
              label: '${values[i]}',
              semanticFormatterCallback: (value) => '$label offset $value',
              onChanged: _applying
                  ? null
                  : (value) {
                      setState(() {
                        values[i] = value;
                        _invalidInputs.remove(input);
                        _offsetInputs[input].text = hsl
                            ? value.toStringAsFixed(1)
                            : value.round().toString();
                      });
                      _schedule();
                    },
            ),
          ),
          SizedBox(
            width: 112,
            child: TextField(
              key: ValueKey('palette-offset-${hsl ? 'hsl' : 'rgb'}-$i'),
              controller: _offsetInputs[input],
              enabled: !_applying,
              keyboardType: TextInputType.numberWithOptions(
                signed: true,
                decimal: hsl,
              ),
              decoration: InputDecoration(
                labelText: label,
                border: const OutlineInputBorder(),
                isDense: true,
                errorText: _invalidInputs.contains(input)
                    ? '±${limit.toInt()}${hsl ? '' : ' integer'}'
                    : null,
              ),
              onChanged: (text) {
                final value = hsl
                    ? double.tryParse(text)
                    : int.tryParse(text)?.toDouble();
                final valid =
                    value != null && value.isFinite && value.abs() <= limit;
                setState(() {
                  if (valid) {
                    _invalidInputs.remove(input);
                    values[i] = value;
                  } else {
                    _invalidInputs.add(input);
                  }
                });
                if (valid) _schedule();
              },
            ),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final height = MediaQuery.sizeOf(context).height;
    final enabled =
        !_applying && !_previewing && !_waiting && _invalidInputs.isEmpty;
    return Dialog(
      insetPadding: const EdgeInsets.all(16),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: 620, maxHeight: height - 48),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 8, 8, 4),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      'Palette editor',
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                  ),
                  IconButton(
                    tooltip: 'Close palette editor',
                    onPressed: _applying ? null : () => Navigator.pop(context),
                    icon: const Icon(Icons.close),
                  ),
                ],
              ),
            ),
            const Divider(height: 1),
            Flexible(
              child: SingleChildScrollView(
                padding: const EdgeInsets.all(20),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const Text(
                      'Select colors to edit together. The target marks the active swatch used for arranging and moving. Applies across all frames.',
                    ),
                    const SizedBox(height: 12),
                    SegmentedButton<bool>(
                      showSelectedIcon: false,
                      segments: const [
                        ButtonSegment(value: false, label: Text('Swatches')),
                        ButtonSegment(
                          value: true,
                          label: Text('Spatial board'),
                        ),
                      ],
                      selected: {_board},
                      onSelectionChanged: _applying
                          ? null
                          : (s) => setState(() => _board = s.first),
                    ),
                    const SizedBox(height: 12),
                    if (_board)
                      _boardView()
                    else
                      ConstrainedBox(
                        constraints: const BoxConstraints(maxHeight: 200),
                        child: SingleChildScrollView(
                          child: Wrap(
                            spacing: 8,
                            runSpacing: 8,
                            children: [
                              for (var i = 0; i < _colors.length; i++)
                                _swatch(i),
                            ],
                          ),
                        ),
                      ),
                    Row(
                      children: [
                        Expanded(child: Text('${_selected.length} selected')),
                        TextButton(
                          onPressed: _applying
                              ? null
                              : () {
                                  setState(
                                    () => _selected.addAll(
                                      List.generate(_colors.length, (i) => i),
                                    ),
                                  );
                                  _schedule();
                                },
                          child: const Text('All'),
                        ),
                        TextButton(
                          onPressed: _applying
                              ? null
                              : () {
                                  setState(() => _selected.clear());
                                  _schedule();
                                },
                          child: const Text('Clear'),
                        ),
                      ],
                    ),
                    SegmentedButton<bool>(
                      segments: const [
                        ButtonSegment(value: false, label: Text('RGB')),
                        ButtonSegment(value: true, label: Text('HSL')),
                      ],
                      selected: {_useHsl},
                      onSelectionChanged: _applying
                          ? null
                          : (s) {
                              setState(() => _useHsl = s.first);
                              _schedule();
                            },
                    ),
                    for (var i = 0; i < 3; i++) _offsetControl(i),
                    TextButton(
                      onPressed: _applying
                          ? null
                          : () {
                              setState(() {
                                _rgb.fillRange(0, 3, 0);
                                _hsl.fillRange(0, 3, 0);
                                _invalidInputs.clear();
                                for (final input in _offsetInputs) {
                                  input.text = '0';
                                }
                              });
                              _schedule();
                            },
                      child: const Text('Reset adjustments'),
                    ),
                    if (editor.state['mode'] == 'Rgba')
                      CheckboxListTile(
                        contentPadding: EdgeInsets.zero,
                        title: const Text(
                          'Also recolor matching artwork pixels',
                        ),
                        subtitle: const Text('Uses exact RGBA matches'),
                        value: _recolor,
                        onChanged: _applying
                            ? null
                            : (v) {
                                setState(() => _recolor = v!);
                                _schedule();
                              },
                      ),
                    const Text('Select exactly two colors to swap.'),
                    Wrap(
                      spacing: 8,
                      children: [
                        for (final preserve
                            in editor.state['mode'] == 'Grayscale'
                                ? [true]
                                : [true, false])
                          OutlinedButton(
                            onPressed: enabled && _selected.length == 2
                                ? () {
                                    final s = _selected.toList()..sort();
                                    _addOperation({
                                      'op': 'palette-swap',
                                      'first': s[0],
                                      'second': s[1],
                                      'preserve_artwork': preserve,
                                    });
                                  }
                                : null,
                            child: Text(
                              preserve
                                  ? 'Swap positions · keep artwork'
                                  : 'Swap colors · recolor artwork',
                            ),
                          ),
                      ],
                    ),
                    if (_board) ...[
                      const Text(
                        'Long-press a color to move it. Drag empty space to pan; pinch to zoom.',
                      ),
                      Wrap(
                        spacing: 8,
                        children: [
                          for (final entry in [
                            ('←', -1, 0),
                            ('→', 1, 0),
                            ('↑', 0, -1),
                            ('↓', 0, 1),
                          ])
                            IconButton(
                              tooltip: 'Move active swatch ${entry.$1}',
                              onPressed: enabled && _colors.isNotEmpty
                                  ? () => _move(_anchor, [
                                      _cells[_anchor][0] + entry.$2,
                                      _cells[_anchor][1] + entry.$3,
                                    ])
                                  : null,
                              icon: Text(entry.$1),
                            ),
                        ],
                      ),
                      OutlinedButton(
                        onPressed: enabled && _colors.isNotEmpty
                            ? () async {
                                final replace = await showDialog<bool>(
                                  context: context,
                                  builder: (context) => AlertDialog(
                                    title: const Text('Replace arrangement?'),
                                    content: const Text(
                                      'Place similar colors around the active swatch using OKLab distance. This replaces manual positions.',
                                    ),
                                    actions: [
                                      TextButton(
                                        onPressed: () =>
                                            Navigator.pop(context, false),
                                        child: const Text('Keep manual layout'),
                                      ),
                                      TextButton(
                                        onPressed: () =>
                                            Navigator.pop(context, true),
                                        child: const Text(
                                          'Replace arrangement',
                                        ),
                                      ),
                                    ],
                                  ),
                                );
                                if (replace == true && mounted) {
                                  _addOperation({
                                    'op': 'palette-arrange',
                                    'anchor': _anchor,
                                  });
                                }
                              }
                            : null,
                        child: const Text('Arrange around active swatch…'),
                      ),
                    ],
                    if (_previewing) const LinearProgressIndicator(),
                    if (_error != null)
                      Text(
                        _error!,
                        style: TextStyle(
                          color: Theme.of(context).colorScheme.error,
                        ),
                      ),
                  ],
                ),
              ),
            ),
            if (editor.image != null)
              SizedBox(
                key: const ValueKey('palette-artwork-preview'),
                height: height < 500 ? 56 : 88,
                child: Row(
                  children: [
                    const Padding(
                      padding: EdgeInsets.all(12),
                      child: Text('Preview'),
                    ),
                    Expanded(
                      child: RawImage(
                        image: editor.image,
                        filterQuality: FilterQuality.none,
                      ),
                    ),
                  ],
                ),
              ),
            const Divider(height: 1),
            Padding(
              padding: const EdgeInsets.all(12),
              child: Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  TextButton(
                    onPressed: _applying ? null : () => Navigator.pop(context),
                    child: const Text('Cancel'),
                  ),
                  const SizedBox(width: 8),
                  FilledButton(
                    onPressed: _canApply ? _apply : null,
                    child: Text(_applying ? 'Applying…' : 'Apply'),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _DraggableSwatch extends StatefulWidget {
  const _DraggableSwatch({required this.child, required this.onMove});
  final Widget child;
  final ValueChanged<Offset> onMove;
  @override
  State<_DraggableSwatch> createState() => _DraggableSwatchState();
}

class _DraggableSwatchState extends State<_DraggableSwatch> {
  Offset? start;
  @override
  Widget build(BuildContext context) => GestureDetector(
    onLongPressStart: (d) => start = d.localPosition,
    onLongPressEnd: (d) {
      final origin = start;
      start = null;
      if (origin != null) widget.onMove(d.localPosition - origin);
    },
    child: widget.child,
  );
}

class _HexClipper extends CustomClipper<Path> {
  const _HexClipper();
  @override
  Path getClip(Size s) {
    final path = Path();
    for (var i = 0; i < 6; i++) {
      final a = (60 * i - 30) * math.pi / 180;
      final x = s.width / 2 + math.cos(a) * s.width / 2,
          y = s.height / 2 + math.sin(a) * s.height / 2;
      if (i == 0) {
        path.moveTo(x, y);
      } else {
        path.lineTo(x, y);
      }
    }
    return path..close();
  }

  @override
  bool shouldReclip(_HexClipper oldClipper) => false;
}
