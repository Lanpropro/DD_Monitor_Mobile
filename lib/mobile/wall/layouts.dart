part of 'wall.dart';

Future<void> showLayouts(BuildContext context, MobileController c) => _panel(
  context,
  c,
  () => _Layouts(c, (c.state['custom'] ?? 0) == 0 ? 0 : 1),
  dock: true,
);

Future<void> showCombinations(BuildContext context, MobileController c) =>
    _panel(context, c, () => _Layouts(c, 2), dock: true);

class _Palette {
  _Palette(BuildContext context)
    : light = Theme.of(context).brightness == Brightness.light;
  final bool light;
  Color get text => light ? const Color(0xff20232a) : _white;
  Color get muted => light ? const Color(0xff565d69) : _muted;
  Color get accent => light ? const Color(0xff007ba8) : const Color(0xff4bc9f4);
  Color get selected =>
      light ? const Color(0xffd8eef7) : const Color(0xff234452);
  Color get line => light ? const Color(0xffdcdce3) : const Color(0xff3c4045);
  Color get card => light ? Colors.white : const Color(0xff303338);
  Color get track => light ? line : const Color(0xff191c20);
}

class _Layouts extends StatefulWidget {
  const _Layouts(this.c, this.initial);
  final MobileController c;
  final int initial;
  @override
  State<_Layouts> createState() => _LayoutsState();
}

class _LayoutsState extends State<_Layouts> {
  MobileController get c => widget.c;
  late int tab = widget.initial;
  bool editing = false;
  late _Palette t;
  final name = TextEditingController();
  String? error;

  @override
  void dispose() {
    name.dispose();
    super.dispose();
  }

  Future<void> apply(String op, Json args) async {
    c.send(op, args);
    final lost = c.state['lost'] as List? ?? [];
    if (lost.isNotEmpty) {
      final okay = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: const Text('切换布局'),
          content: Text('切换后将移出 ${lost.join('、')}'),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx, false),
              child: const Text('取消'),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(ctx, true),
              child: const Text('确认切换'),
            ),
          ],
        ),
      );
      if (okay != true || !mounted) {
        c.send('dismiss');
        return;
      }
      c.send(op, args);
    }
    if (!mounted) return;
    if (c.error == null) {
      Navigator.pop(context);
    } else {
      setState(() => error = c.error);
    }
  }

  @override
  Widget build(BuildContext context) {
    t = _Palette(context);
    return SizedBox(
      width: 568,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 4, 16, 12),
        child: LayoutBuilder(
          builder: (context, box) {
            final w = box.maxWidth;
            final small = w < 420;
            final height = math.min(380.0, math.max(0.0, box.maxHeight - 102));
            final title = Row(
              children: [
                _text('布局预设', size: 18, bold: true, color: t.text),
                const SizedBox(width: 10),
                Expanded(
                  child: Align(
                    alignment: Alignment.centerRight,
                    child: _text(
                      '当前 · ${c.state['layoutName']}',
                      size: 13,
                      color: t.muted,
                    ),
                  ),
                ),
                if (!small && tab != 2)
                  TextButton(
                    onPressed: edit,
                    child: _text('修改布局', color: t.text),
                  ),
                IconButton(
                  tooltip: '关闭布局',
                  onPressed: () => Navigator.pop(context),
                  icon: const Icon(Icons.close, size: 18),
                ),
              ],
            );
            return Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                SizedBox(height: 48, child: title),
                SizedBox(
                  height: 46,
                  child: _plate(
                    Padding(
                      padding: const EdgeInsets.all(3),
                      child: Row(
                        children: [
                          for (final (index, label) in const [
                            '普通布局',
                            '自定义布局',
                            '直播间组合',
                          ].indexed)
                            Expanded(
                              child: Semantics(
                                selected: index == tab,
                                button: true,
                                child: GestureDetector(
                                  behavior: HitTestBehavior.opaque,
                                  onTap: () => setState(() {
                                    tab = index;
                                    editing = false;
                                    error = null;
                                  }),
                                  child: _plate(
                                    Center(
                                      child: _text(
                                        label,
                                        size: w < 380 ? 13 : 15,
                                        color: index == tab
                                            ? t.accent
                                            : t.muted,
                                        bold: index == tab,
                                      ),
                                    ),
                                    color: index == tab
                                        ? t.selected
                                        : Colors.transparent,
                                    radius: 24,
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                    color: t.track,
                    radius: 24,
                  ),
                ),
                const SizedBox(height: 4),
                Flexible(
                  child: ConstrainedBox(
                    constraints: BoxConstraints(maxHeight: height),
                    child: tab == 2
                        ? _Combos(c, w)
                        : SingleChildScrollView(
                            key: ValueKey((tab, editing, c.state['portrait'])),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                if (error != null)
                                  Text(
                                    error!,
                                    style: const TextStyle(
                                      color: Colors.redAccent,
                                    ),
                                  ),
                                if (editing)
                                  ..._editor(w)
                                else ...[
                                  ..._groups(w),
                                  if (small)
                                    Align(
                                      alignment: Alignment.centerRight,
                                      child: TextButton(
                                        onPressed: edit,
                                        child: const Text('修改当前布局'),
                                      ),
                                    ),
                                ],
                              ],
                            ),
                          ),
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }

  void edit() {
    setState(() {
      editing = true;
      name.text = '${c.state['layoutName']} 副本';
      error = null;
    });
  }

  List<Widget> _editor(double w) => [
    const SizedBox(height: 12),
    Text(
      (c.state['custom'] ?? 0) == 0
          ? '在直播墙长按相邻画面的边缘，拖动可调整比例。'
          : '在直播墙长按画面移动，长按边角可调整大小。',
    ),
    const SizedBox(height: 12),
    TextField(
      controller: name,
      maxLength: 12,
      decoration: const InputDecoration(
        labelText: '另存布局名称',
        border: OutlineInputBorder(),
      ),
    ),
    Wrap(
      spacing: 8,
      children: [
        TextButton(
          onPressed: () => setState(() => editing = false),
          child: const Text('返回'),
        ),
        TextButton(
          onPressed: () => apply('resetLayout', {}),
          child: const Text('恢复默认比例'),
        ),
        FilledButton(
          onPressed: () {
            final text = name.text.trim();
            if (text.isEmpty || text.runes.length > 12) {
              setState(() => error = '名称需要 1 至 12 个字符');
              return;
            }
            c.send('copyLayout', {'name': text});
            setState(() {
              error = c.error;
              if (error == null) {
                editing = false;
                tab = 1;
              }
            });
          },
          child: const Text('保存副本'),
        ),
      ],
    ),
  ];

  Iterable<Widget> _groups(double w) sync* {
    final layouts = _list(c.state['layouts']);
    final normal = layouts.where((l) => l['group'] == 'normal').toList();
    final portrait = c.state['portrait'] == true;
    final custom = tab == 1;
    final groups = <String, List<Json>>{};
    if (custom) {
      groups[''] = [
        for (final (kind, name) in const {
          3: '自定义九格',
          4: '自定义十六格',
          5: '等比十六格',
        }.entries.map((e) => (e.key, e.value)))
          {'kind': kind, 'name': name, 'rects': _square(kind == 3 ? 3 : 4)},
      ];
      groups['已保存'] = layouts.where((l) => l['group'] == 'saved').toList();
    } else if (portrait) {
      groups['竖屏'] = normal;
    } else {
      groups['均分'] = normal.take(6).toList();
      groups['大带小'] = normal.skip(6).toList();
    }
    final cols = w < 400 && !custom && !portrait ? 2 : 3;
    final cw = (w - 8 * (cols - 1)) / cols;
    for (final group in groups.entries) {
      if (group.value.isEmpty) continue;
      final tall = group.key == '竖屏';
      if (group.key.isNotEmpty) {
        yield SizedBox(
          height: 28,
          child: Align(
            alignment: Alignment.centerLeft,
            child: _text(group.key, color: t.muted, size: 13, bold: true),
          ),
        );
      }
      yield Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [
          for (final item in group.value) _card(item, cw, tall, custom),
        ],
      );
      yield const SizedBox(height: 8);
      if (group.key.isEmpty) {
        yield Padding(
          padding: const EdgeInsets.symmetric(vertical: 6),
          child: _text('长按画面拖动换位，长按边角拖动缩放', color: t.muted, size: 13),
        );
      }
    }
  }

  Widget _card(Json item, double cw, bool tall, bool custom) {
    final kind = item['kind'];
    final selected = kind != null
        ? kind == c.state['custom']
        : item['id'] == c.state['preset'];
    final title = item['name'] as String;
    final iw = math.min(
      cw - 12,
      tall
          ? 62.0
          : kind != null
          ? 98.0
          : 78.0,
    );
    final ih = tall ? 108.0 : iw * .55;
    return Semantics(
      button: true,
      selected: selected,
      child: GestureDetector(
        onTap: () => kind == null
            ? apply('layout', {'id': item['id']})
            : apply('custom', {'kind': kind}),
        child: Container(
          width: cw,
          height: tall
              ? 146
              : custom
              ? 94
              : 74,
          padding: const EdgeInsets.symmetric(horizontal: 4),
          decoration: BoxDecoration(
            color: selected ? t.selected : t.card,
            borderRadius: BorderRadius.circular(10),
            border: Border.all(color: selected ? t.accent : t.line),
          ),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              _Preview(item['rects'], iw, ih, aspect: kind == 5, tall: tall),
              const SizedBox(height: 3),
              _text(
                cw < 122 ? title.replaceAll('主画面 + ', '主 + ') : title,
                size: cw < 122 ? 12 : 13,
                color: selected ? t.accent : t.text,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

List<List<double>> _square(int n) => [
  for (int i = 0; i < n * n; i++) [i % n / n, (i ~/ n) / n, 1 / n, 1 / n],
];

class _Preview extends StatelessWidget {
  const _Preview(
    this.rects,
    this.w,
    this.h, {
    this.rooms,
    this.aspect = false,
    this.tall = false,
  });
  final List rects;
  final double w, h;
  final List? rooms;
  final bool aspect, tall;
  @override
  Widget build(BuildContext context) {
    final area = Size(w - 6, h - 6);
    final tiles = [for (final r in rects) _rect(r, area)];
    final unit = tiles.fold<double>(
      w * h,
      (v, r) => math.min(v, r.width * r.height),
    );
    return Container(
      width: w,
      height: h,
      padding: const EdgeInsets.all(3),
      decoration: BoxDecoration(
        color: const Color(0xff191b1e),
        borderRadius: BorderRadius.circular(6),
      ),
      child: Stack(
        children: [
          for (final (i, r) in tiles.indexed)
            Positioned.fromRect(
              rect: r.deflate(1.25),
              child: _plate(
                rooms == null
                    ? const SizedBox.expand()
                    : Center(
                        child: _text(
                          rooms![i] ?? '空位',
                          color: rooms![i] == null ? _muted : _white,
                          size: 12,
                        ),
                      ),
                color: rooms != null
                    ? (rooms![i] != null
                          ? const Color(0xff234452)
                          : const Color(0xff303338))
                    : (tall
                          ? r.width > area.width * .99
                          : r.width * r.height > unit * 1.35)
                    ? const Color(0xff58bade)
                    : const Color(0xffa4a7ac),
                radius: 3,
              ),
            ),
          if (aspect)
            Center(
              child: _plate(
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 4,
                    vertical: 1,
                  ),
                  child: _text('16:9', size: 11, color: _white),
                ),
                color: const Color(0xff155872),
                radius: 4,
              ),
            ),
        ],
      ),
    );
  }
}
