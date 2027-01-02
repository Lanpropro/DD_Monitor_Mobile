part of 'pages.dart';

Future<Json?> _resolve(BuildContext context, MobileController c) async {
  final text = await _input(
    context,
    '添加直播间',
    hint: 'B 站房号、直播间链接或分享文本',
    limit: 4096,
  );
  if (text == null || !context.mounted) return null;
  final room = await c.resolve(text);
  if (room == null && context.mounted) {
    _notice(context, c.error ?? '未找到直播间，请检查房号或链接');
  }
  return room;
}

Future<void> _addRoom(BuildContext context, MobileController c) async {
  final room = await _resolve(context, c);
  if (!context.mounted || room == null) return;
  if (_indexOf(c, room) >= 0) {
    await _details(context, c, room);
    return;
  }
  final group = c.catalog['group'];
  int folder = group is Map ? group['Folder'] : 0;
  final action = await _dialog<String>(
    context,
    c,
    '添加关注',
    (ctx) => StatefulBuilder(
      builder: (ctx, update) => ListView(
        shrinkWrap: true,
        children: [
          ListTile(
            leading: _avatar(c, room),
            title: Text(room['name']),
            subtitle: Text('${_identity(room)} · ${_status(room)}'),
          ),
          _line('所在分组', () async {
            final index = await _chooseGroup(ctx, c);
            if (ctx.mounted && index != null) update(() => folder = index);
          }, value: c.groups[folder]),
          OverflowBar(
            children: [
              TextButton(
                onPressed: () => Navigator.pop(ctx, 'watch'),
                child: const Text('仅观看'),
              ),
              FilledButton(
                onPressed: () => Navigator.pop(ctx, 'add'),
                child: const Text('确认关注'),
              ),
            ],
          ),
        ],
      ),
    ),
  );
  if (action == 'watch' && context.mounted) await _place(context, c, room);
  if (action == 'add') c.send('add', {'room': room, 'folder': folder});
}

Future<bool> _move(
  BuildContext context,
  MobileController c,
  List<Json> rooms,
) async {
  final index = await _chooseGroup(context, c);
  if (index == null) return false;
  final ids = rooms.map((r) => _indexOf(c, r)).toList();
  if (ids.contains(-1)) return false;
  c.send('move', {'indices': ids, 'folder': index});
  return c.error == null;
}

Future<bool> _remove(
  BuildContext context,
  MobileController c,
  List<Json> rooms,
) async {
  if (!await _confirm(
    context,
    '取消关注',
    '从本机关注中移除 ${rooms.map((r) => r['name']).join('、')}？',
    action: '移除',
  )) {
    return false;
  }
  final ids = rooms.map((r) => _indexOf(c, r)).toList();
  if (ids.contains(-1)) return false;
  c.send('unfollow', {'indices': ids, 'folder': 0});
  return c.error == null;
}

Future<void> _details(
  BuildContext context,
  MobileController c,
  Json room,
) async {
  final choice = await _dialog<String>(context, c, room['name'], (ctx) {
    final i = _indexOf(c, room);
    if (i < 0) return const SizedBox.shrink();
    final e = c.entries[i];
    void set(String op, dynamic value) =>
        c.send(op, {'index': i, 'value': value});
    return ListView(
      shrinkWrap: true,
      children: [
        ListTile(
          leading: _avatar(c, room),
          title: Text('${_identity(room)} · ${_status(room)}'),
          subtitle: Text(room['title'] ?? ''),
          trailing: FilledButton.tonal(
            onPressed: () => Navigator.pop(ctx, 'play'),
            child: const Text('观看'),
          ),
        ),
        if (c.androidNative && _supported(room) && room['uid'] != 0)
          _line('主播主页', () => c.account('home', {'uid': room['uid']})),
        _switch('特别关注', e['special'], () => set('special', !e['special'])),
        _switch('组内置顶', e['pinned'], () => set('pin', !e['pinned'])),
        _line('备注', () async {
          final text = await _input(
            ctx,
            '修改备注',
            initial: e['note'],
            limit: 80,
            allowEmpty: true,
          );
          if (text != null && ctx.mounted && i == _indexOf(c, room)) {
            set('note', text);
          }
        }, value: e['note']),
        _line(
          '移动到分组',
          () => _move(ctx, c, [room]),
          value: c.groups[e['folder']],
        ),
        if (_supported(room))
          _line('主播监控与播放偏好', () => _ruleDialog(ctx, c, room)),
        _line('取消关注', () async {
          if (await _remove(ctx, c, [room]) && ctx.mounted) Navigator.pop(ctx);
        }, icon: Icons.person_remove_outlined),
      ],
    );
  });
  if (choice == 'play' && context.mounted) await _place(context, c, room);
}

Future<int?> _target(
  BuildContext context,
  MobileController c, {
  Set<int> taken = const {},
}) => _dialog<int>(
  context,
  c,
  '选择画面 · ${c.state['layoutName']}',
  (ctx) => SingleChildScrollView(
    padding: const EdgeInsets.all(12),
    child: AspectRatio(
      aspectRatio: 16 / 10,
      child: LayoutBuilder(
        builder: (ctx, size) {
          final cs = Theme.of(ctx).colorScheme;
          Widget box(Json cell) {
            final slot = cell['slot'] as int;
            final rect = (cell['rect'] as List).cast<num>();
            final used = taken.contains(slot);
            return Positioned(
              left: size.maxWidth * rect[0],
              top: size.maxHeight * rect[1],
              width: size.maxWidth * rect[2],
              height: size.maxHeight * rect[3],
              child: Padding(
                padding: const EdgeInsets.all(2),
                child: Material(
                  borderRadius: BorderRadius.circular(6),
                  color: used
                      ? cs.surfaceContainerHighest
                      : cell['id'] == null
                      ? cs.primaryContainer
                      : cs.surfaceContainerHigh,
                  child: InkWell(
                    onTap: used ? null : () => Navigator.pop(ctx, slot),
                    child: Center(
                      child: Text(
                        '${slot + 1} · ${used
                            ? '已选'
                            : cell['id'] == null
                            ? '空位'
                            : cell['name']}',
                        style: TextStyle(
                          fontSize: 12,
                          color: used
                              ? cs.outline
                              : cell['id'] == null
                              ? cs.onPrimaryContainer
                              : cs.onSurface,
                        ),
                        textAlign: TextAlign.center,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ),
                ),
              ),
            );
          }

          return Stack(children: c.cells.map(box).toList());
        },
      ),
    ),
  ),
);

bool _sameTarget(MobileController c, int slot, int? preset, Json previous) {
  if (c.state['preset'] != preset || slot >= c.cells.length) return false;
  final current = c.cells[slot];
  return current['id'] == previous['id'] &&
      !(previous['state'] == 'waiting' && current['state'] == 'frame');
}

Future<void> _place(
  BuildContext context,
  MobileController c,
  Json room, {
  int? slot,
}) async {
  if (!_supported(room)) {
    _notice(context, '此平台暂不支持播放');
    return;
  }
  final existing = c.slotOf(room);
  slot = existing ?? slot ?? await _target(context, c);
  if (!context.mounted || slot == null || slot >= c.cells.length) return;
  final preset = c.state['preset'] as int?;
  final previous = Json.of(c.cells[slot]);
  final replace = existing == null && previous['id'] != null;
  if (replace &&
      !await _confirm(
        context,
        '替换第 ${slot + 1} 格',
        '用 ${room['name']} 替换 ${previous['name']}？',
        action: '替换',
      )) {
    return;
  }
  if (!context.mounted) return;
  if (!_sameTarget(c, slot, preset, previous)) {
    _notice(context, '画面已变化，请重新选择');
    return;
  }
  c.send('place', {'room': room, 'slot': slot, 'confirm': replace});
}

Future<bool> _batch(
  BuildContext context,
  MobileController c,
  List<Json> rooms,
) async {
  final cells = c.cells;
  final free = cells
      .where((x) => x['id'] == null)
      .map((x) => x['slot'] as int)
      .iterator;
  final targets = <int, int>{};
  for (final (i, r) in rooms.indexed) {
    if (_supported(r) && c.slotOf(r) == null && free.moveNext()) {
      targets[i] = free.current;
    }
  }
  final ok = await _dialog<bool>(
    context,
    c,
    '预览上墙',
    (ctx) => StatefulBuilder(
      builder: (ctx, update) {
        return ListView(
          shrinkWrap: true,
          children: [
            _note('按选择顺序使用空位。点主播可指定替换，未分配的主播将跳过。'),
            for (final (i, r) in rooms.indexed)
              ListTile(
                leading: _avatar(c, r),
                title: Text(r['name']),
                subtitle: Text(
                  !_supported(r)
                      ? '平台暂不支持'
                      : c.slotOf(r) != null
                      ? '已在墙上'
                      : targets[i] == null
                      ? '未分配'
                      : '第 ${targets[i]! + 1} 格 · ${cells[targets[i]!]['id'] == null ? '空位' : '替换 ${cells[targets[i]!]['name']}'}',
                ),
                onTap: c.slotOf(r) != null || !_supported(r)
                    ? null
                    : () async {
                        final slot = await _target(
                          ctx,
                          c,
                          taken: targets.entries
                              .where((e) => e.key != i)
                              .map((e) => e.value)
                              .toSet(),
                        );
                        if (ctx.mounted && slot != null) {
                          if (slot >= cells.length ||
                              slot >= c.cells.length ||
                              c.cells[slot]['id'] != cells[slot]['id']) {
                            _notice(ctx, '画面已变化，请重新分配');
                            Navigator.pop(ctx, false);
                            return;
                          }
                          update(() => targets[i] = slot);
                        }
                      },
                trailing: targets[i] == null
                    ? null
                    : IconButton(
                        onPressed: () => update(() => targets.remove(i)),
                        tooltip: '跳过',
                        icon: const Icon(Icons.close),
                      ),
              ),
            Padding(
              padding: const EdgeInsets.all(12),
              child: FilledButton(
                onPressed: targets.isEmpty
                    ? null
                    : () => Navigator.pop(ctx, true),
                child: Text('确认放置 ${targets.length} 路'),
              ),
            ),
          ],
        );
      },
    ),
  );
  if (ok != true || !context.mounted) return false;
  if (targets.values.any(
    (s) => s >= c.cells.length || c.cells[s]['id'] != cells[s]['id'],
  )) {
    _notice(context, '画面已变化，请重新分配');
    return false;
  }
  c.send('batch', {
    'rooms': [for (final i in targets.keys) rooms[i]],
    'slots': targets.values.toList(),
    'confirm': true,
  });
  return c.error == null;
}
