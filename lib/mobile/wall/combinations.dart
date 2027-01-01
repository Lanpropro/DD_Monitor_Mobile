part of 'wall.dart';

const _fields = ['音量', '静音', '声道', '首选画质', '滚动弹幕', '视频比例', '手势缩放', '方向配对'];

class _Combos extends StatefulWidget {
  const _Combos(this.c, this.width);
  final MobileController c;
  final double width;
  @override
  State<_Combos> createState() => _CombosState();
}

class _CombosState extends State<_Combos> {
  MobileController get c => widget.c;
  List<Json> get sets => _list(c.state['combos']);
  final name = TextEditingController();
  final scroll = ScrollController();
  late _Palette t;
  int? edit, overwrite, delete, apply;
  bool rename = false, options = false;
  List<bool> fields = [];
  String? error;
  @override
  void dispose() {
    name.dispose();
    scroll.dispose();
    super.dispose();
  }

  void clear() {
    edit = overwrite = delete = apply = null;
    options = rename = false;
    error = null;
  }

  void form(Json? entry, {bool renameOnly = false}) {
    if (scroll.hasClients) scroll.jumpTo(0);
    setState(() {
      clear();
      rename = renameOnly;
      edit = entry?['id'] ?? 0;
      name.text = entry?['name'] ?? '';
      fields = entry == null
          ? [
              true,
              true,
              true,
              true,
              true,
              true,
              false,
              c.state['paired'] == true,
            ]
          : List<bool>.from(entry['fields']);
    });
  }

  void save() {
    final text = name.text.trim();
    if (text.isEmpty || text.runes.length > 24) {
      setState(() => error = '名称需要 1 至 24 个字符');
      return;
    }
    final existing = sets
        .where((v) => v['name'] == text && v['id'] != edit)
        .firstOrNull;
    if (existing != null) {
      if (rename || edit != 0) {
        setState(() => error = '已有同名组合');
        return;
      }
      if (overwrite != existing['id']) {
        setState(() {
          overwrite = existing['id'];
          error = '已有同名组合，再次确认将覆盖「$text」';
        });
        return;
      }
    }
    final id = existing?['id'] ?? edit;
    c.send(rename ? 'comboRename' : 'comboSave', {
      'id': id,
      'name': text,
      if (!rename) 'fields': fields,
    });
    setState(() {
      if (c.error == null) {
        clear();
      } else {
        error = c.error;
      }
    });
  }

  void use(Json entry, {bool confirm = false}) {
    final removed = entry['removed'] as List? ?? [];
    if (!confirm && removed.isNotEmpty) {
      setState(() {
        clear();
        apply = entry['id'];
      });
      return;
    }
    c.send('comboApply', {'id': entry['id'], 'confirm': confirm});
    if (c.error == null) {
      Navigator.pop(context);
    } else {
      setState(() => error = c.error);
    }
  }

  Widget _card(Json entry, double width) {
    final int id = entry['id'];
    final List rooms = entry['rooms'];
    final active = entry['active'] == true, changed = entry['changed'] == true;
    final confirming = delete == id || apply == id;
    final inner = width - 22;
    return Container(
      width: width,
      padding: const EdgeInsets.all(10),
      decoration: BoxDecoration(
        color: t.card,
        border: Border.all(color: active && !changed ? t.accent : t.line),
        borderRadius: BorderRadius.circular(12),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Expanded(
                child: _text(
                  entry['name'],
                  bold: true,
                  size: 15,
                  color: t.text,
                ),
              ),
              if (active)
                _text(changed ? '已调整' : '当前', size: 12, color: t.accent),
              IconButton(
                tooltip: '重命名组合',
                onPressed: () => form(entry, renameOnly: true),
                icon: const Icon(Icons.edit_outlined, size: 18),
              ),
              IconButton(
                tooltip: '删除组合',
                onPressed: () => setState(() {
                  clear();
                  delete = id;
                }),
                icon: const Icon(Icons.close, size: 18),
              ),
            ],
          ),
          if (confirming) ...[
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 12),
              child: Text(
                delete == id
                    ? '删除此组合？当前播放保持不变。'
                    : '应用后将移出 ${(entry['removed'] as List).join('、')}',
              ),
            ),
            Wrap(
              alignment: WrapAlignment.center,
              children: [
                TextButton(
                  onPressed: () => setState(clear),
                  child: const Text('取消'),
                ),
                FilledButton(
                  onPressed: () {
                    if (apply == id) {
                      use(entry, confirm: true);
                    } else {
                      c.send('comboDelete', {'id': id});
                      setState(() {
                        clear();
                        error = c.error;
                      });
                    }
                  },
                  child: Text(delete == id ? '确认删除' : '确认应用'),
                ),
              ],
            ),
          ] else ...[
            Semantics(
              button: true,
              label: '恢复${entry['name']}',
              child: GestureDetector(
                onTap: () => use(entry),
                child: _Preview(
                  entry['rects'],
                  inner,
                  inner * .62,
                  rooms: rooms,
                ),
              ),
            ),
            Row(
              children: [
                Expanded(
                  child: _text(
                    '${entry['layout']} · ${rooms.whereType<String>().length} 个直播间',
                    size: 13,
                    color: t.muted,
                  ),
                ),
                TextButton(
                  onPressed: () => form(entry),
                  child: const Text('更新'),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    t = _Palette(context);
    final w = widget.width;
    final cardWidth = w >= 510 ? (w - 8) / 2 : math.min(w, 264.0);
    final fieldWidth = w >= 402 ? (w - 10) / 2 : w;
    final input = TextField(
      controller: name,
      autofocus: true,
      maxLength: 24,
      onChanged: (_) => setState(() {
        error = null;
        overwrite = null;
      }),
      onSubmitted: (_) => save(),
      textInputAction: TextInputAction.done,
      decoration: const InputDecoration(
        counterText: '',
        isDense: true,
        border: OutlineInputBorder(),
        labelText: '组合名称',
      ),
    );
    final controls = [
      FilledButton(
        onPressed: save,
        child: Text(
          rename
              ? '保存'
              : edit != 0
              ? '确认更新'
              : overwrite != null
              ? '确认覆盖'
              : '保存',
        ),
      ),
      TextButton(onPressed: () => setState(clear), child: const Text('取消')),
    ];
    return SingleChildScrollView(
      controller: scroll,
      child: Column(
        children: [
          if (edit == null)
            Row(
              children: [
                Expanded(
                  child: _text('保存布局、主播位置和每格声音', size: 13, color: t.muted),
                ),
                FilledButton(
                  onPressed: () => form(null),
                  child: const Text('保存当前组合…'),
                ),
              ],
            )
          else ...[
            const SizedBox(height: 8),
            if (w > 330)
              Row(
                children: [
                  Expanded(child: input),
                  const SizedBox(width: 6),
                  ...controls,
                ],
              )
            else ...[
              input,
              Row(mainAxisAlignment: MainAxisAlignment.end, children: controls),
            ],
            if (!rename) ...[
              Row(
                children: [
                  Expanded(
                    child: _text('房间、格位与分隔比例始终保存', size: 13, color: t.muted),
                  ),
                  TextButton(
                    onPressed: () => setState(() => options = !options),
                    child: Text(options ? '收起选项' : '更多选项'),
                  ),
                ],
              ),
              if (options)
                Wrap(
                  spacing: 10,
                  runSpacing: 8,
                  children: [
                    for (final (index, label) in _fields.indexed)
                      if (index != 7 || c.state['paired'] == true)
                        SizedBox(
                          width: fieldWidth,
                          child: _plate(
                            SwitchListTile(
                              contentPadding: const EdgeInsets.symmetric(
                                horizontal: 12,
                              ),
                              title: Text(label),
                              value: fields[index],
                              onChanged: (v) =>
                                  setState(() => fields[index] = v),
                            ),
                            color: t.card,
                          ),
                        ),
                  ],
                ),
            ],
          ],
          if (error != null)
            Padding(
              padding: const EdgeInsets.all(6),
              child: Text(
                error!,
                style: const TextStyle(color: Colors.redAccent),
              ),
            ),
          const SizedBox(height: 8),
          if (sets.isEmpty)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 40),
              child: _text('尚未保存直播间组合', color: t.muted),
            ),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [for (final item in sets) _card(item, cardWidth)],
          ),
        ],
      ),
    );
  }
}
