part of 'pages.dart';

const _menu = [
  ('常用功能', 'plugins'),
  ('历史记录', 'history'),
  ('直播间组合', 'layers'),
  ('主播分组', 'folder'),
  ('主播监控', 'monitor'),
  ('账号管理', 'person'),
  ('数据同步', 'refresh'),
  ('设置', 'settings'),
];
const _modules = ['最近观看', '直播间组合', '经常观看'];

class MinePage extends StatefulWidget {
  const MinePage({required this.controller, super.key});
  final MobileController controller;
  @override
  State<MinePage> createState() => _MinePageState();
}

class _MinePageState extends State<MinePage> {
  MobileController get c => widget.controller;
  int section = 0;
  int? detail;
  void open(int target, {int? settings}) {
    setState(() {
      section = target;
      detail = settings;
    });
  }

  void back() => open(detail != null ? 7 : 0);
  Widget menu(bool compact) {
    final scheme = Theme.of(context).colorScheme;
    final display = c.accounts['display'] as String? ?? '';
    return Material(
      color: scheme.surfaceContainerLow,
      child: ListView(
        padding: EdgeInsets.all(compact ? 4 : 10),
        children: [
          if (!compact) ...[
            ListTile(
              contentPadding: const EdgeInsets.symmetric(horizontal: 5),
              leading: const CircleAvatar(child: Icon(Icons.person_outline)),
              title: Text(
                display.isEmpty ? '游客' : display,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
              subtitle: Text(
                c.offline ? '离线预览 · 本地示例' : 'B 站 · 账号管理',
                style: const TextStyle(fontSize: 12),
              ),
              onTap: () => open(5),
            ),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceEvenly,
              children: [
                for (final item in [
                  ('关注', c.entries.length, () => c.send('page', {'value': 1})),
                  ('历史', c.history.length, () => open(1)),
                  ('组合', c.sets.length, () => open(2)),
                ])
                  Expanded(
                    child: TextButton(
                      onPressed: item.$3,
                      child: Text(
                        '${item.$2}\n${item.$1}',
                        textAlign: TextAlign.center,
                      ),
                    ),
                  ),
              ],
            ),
          ],
          for (final (i, item) in _menu.indexed) ...[
            if (i == 1 || i == 5)
              compact ? const Divider() : _section(i == 1 ? '我的内容' : '更多服务'),
            if (compact)
              IconButton(
                tooltip: item.$1,
                isSelected: section == i,
                onPressed: () => open(i),
                style: section == i
                    ? IconButton.styleFrom(
                        backgroundColor: scheme.onSurface,
                        foregroundColor: scheme.surface,
                      )
                    : null,
                icon: DesktopIcon(item.$2, size: 21),
              )
            else
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 2),
                child: ListTile(
                  dense: true,
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(8),
                    side: BorderSide(
                      color: section == i ? scheme.primary : Colors.transparent,
                    ),
                  ),
                  leading: DesktopIcon(item.$2, size: 20),
                  selected: section == i,
                  selectedTileColor: scheme.primary.withValues(alpha: .1),
                  title: Text(item.$1, style: const TextStyle(fontSize: 15)),
                  onTap: () => open(i),
                ),
              ),
          ],
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, box) {
        final compact = box.maxWidth < 640;
        final light = c.prefs['light'] == true;
        final title = detail == null
            ? _menu[section].$1
            : _settings[detail!].$1;
        final body = switch (section) {
          0 => home(),
          1 => _history(context, c),
          2 => _combos(context, c),
          3 => _groups(context, c),
          4 => _monitor(context, c),
          5 => _account(context, c),
          6 => _transfer(context, c),
          _ => _settingsBody(
            context,
            c,
            detail,
            (id) => open(7, settings: id),
            open,
          ),
        };
        return PopScope(
          canPop: section == 0,
          onPopInvokedWithResult: (popped, _) {
            if (!popped && section != 0) back();
          },
          child: Row(
            children: [
              SizedBox(
                width: compact
                    ? 58
                    : (box.maxWidth * .25).clamp(212, 360).toDouble(),
                child: menu(compact),
              ),
              const VerticalDivider(width: 1),
              Expanded(
                child: Column(
                  children: [
                    SizedBox(
                      height: 60,
                      child: Row(
                        children: [
                          if (section != 0)
                            IconButton(
                              tooltip: '返回',
                              onPressed: back,
                              icon: const Icon(Icons.arrow_back),
                            ),
                          Expanded(
                            child: Text(
                              title,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              textAlign: TextAlign.center,
                              style: const TextStyle(
                                fontSize: 19,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ),
                          if (section == 0) ...[
                            IconButton(
                              tooltip: light ? '切换至深色' : '切换至浅色',
                              icon: Icon(
                                light
                                    ? Icons.dark_mode_outlined
                                    : Icons.light_mode_outlined,
                              ),
                              onPressed: () => c.pref('light', !light),
                            ),
                            IconButton(
                              tooltip: '编辑常用功能',
                              icon: const Icon(Icons.edit_outlined),
                              onPressed: () => _editHome(context, c),
                            ),
                          ] else
                            const SizedBox(width: 48),
                        ],
                      ),
                    ),
                    const Divider(height: 1),
                    Expanded(
                      child: ListView(
                        key: PageStorageKey(('mine', section, detail)),
                        padding: EdgeInsets.symmetric(
                          horizontal: compact ? 10 : 24,
                          vertical: 14,
                        ),
                        children: body,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        );
      },
    );
  }

  List<Widget> home() {
    final ids = c.state['frequent'] as List?;
    final frequent = ids == null
        ? (c.entries.where((e) => e['visits'] > 0).toList()
            ..sort((a, b) => b['visits'].compareTo(a['visits'])))
        : [for (final i in ids) c.entries[i]];
    Widget module(int id) {
      final limit = c.prefs['limits'][id] as int;
      final data = [c.history, c.sets, frequent][id].take(limit).toList();
      void more() {
        if (id == 2) {
          c.display('group', 'Frequent');
          c.send('page', {'value': 1});
        } else {
          open(id + 1);
        }
      }

      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _line(
            _modules[id],
            more,
            icon: [Icons.history, Icons.layers_outlined, Icons.star_border][id],
          ),
          if (data.isEmpty)
            _note(['还没有观看记录', '在直播墙的布局面板中保存组合', '还没有经常观看的主播'][id])
          else if (id == 1)
            _group(context, [for (final set in data) _combo(context, c, set)])
          else
            SizedBox(
              height: 117,
              child: ListView.separated(
                key: PageStorageKey(('cards', id)),
                scrollDirection: Axis.horizontal,
                itemCount: data.length,
                separatorBuilder: (_, _) => const SizedBox(width: 10),
                itemBuilder: (ctx, i) => SizedBox(
                  width: 208,
                  child: GestureDetector(
                    onTap: () => _place(ctx, c, data[i]['room']),
                    child: _Cover(c, data[i]),
                  ),
                ),
              ),
            ),
        ],
      );
    }

    return [
      for (final i in (c.prefs['order'] as List).cast<int>())
        if (c.prefs['shown'][i]) module(i),
      if (!(c.prefs['shown'] as List).contains(true))
        _line('编辑常用功能', () => _editHome(context, c)),
    ];
  }
}

Future<void> _editHome(BuildContext context, MobileController c) async {
  final order = List<int>.from(c.prefs['order']);
  final shown = List<bool>.from(c.prefs['shown']);
  final limits = List<int>.from(c.prefs['limits']);
  final save = await _dialog<bool>(
    context,
    c,
    '编辑常用功能',
    (ctx) => StatefulBuilder(
      builder: (ctx, update) => ListView(
        shrinkWrap: true,
        children: [
          for (final (pos, i) in order.indexed) ...[
            ListTile(
              leading: IconButton(
                tooltip: '上移',
                icon: const Icon(Icons.arrow_upward),
                onPressed: pos == 0
                    ? null
                    : () => update(
                        () => order.insert(pos - 1, order.removeAt(pos)),
                      ),
              ),
              title: Text(_modules[i]),
              trailing: Switch(
                value: shown[i],
                onChanged: (v) => update(() => shown[i] = v),
              ),
            ),
            if (shown[i])
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 18),
                child: Row(
                  children: [
                    Text('显示 ${limits[i]} 项'),
                    Expanded(
                      child: Slider(
                        value: limits[i].toDouble(),
                        min: 1,
                        max: 16,
                        divisions: 15,
                        onChanged: (v) => update(() => limits[i] = v.round()),
                      ),
                    ),
                  ],
                ),
              ),
          ],
          Padding(
            padding: const EdgeInsets.all(12),
            child: FilledButton(
              onPressed: () => Navigator.pop(ctx, true),
              child: const Text('保存'),
            ),
          ),
        ],
      ),
    ),
  );
  if (save == true) {
    c.pref('order', order);
    c.pref('shown', shown);
    c.pref('limits', limits);
  }
}

List<Widget> _history(BuildContext context, MobileController c) {
  final paused = c.catalog['history']['paused'] == true;
  String time(int timestamp) =>
      DateTime.fromMillisecondsSinceEpoch(timestamp * 1000)
          .toString()
          .substring(0, 16);
  return [
    _group(context, [
      _switch('暂停记录观看历史', paused, () => c.send('pauseHistory')),
      _line('清空历史记录', () async {
        if (await _confirm(
          context,
          '清空观看历史',
          '历史记录和常看统计将一同清空，无法撤回。',
          action: '清空',
        )) {
          c.send('clearHistory');
        }
      }, icon: Icons.delete_outline),
    ]),
    if (c.history.isEmpty) _note('还没有观看记录'),
    for (final v in c.history)
      ListTile(
        leading: _avatar(c, v['room']),
        title: Text(
          v['room']['name'],
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
        subtitle: Text('${time(v['time'])} · ${_status(v['room'])}'),
        onTap: () => _place(context, c, v['room']),
      ),
  ];
}

Widget _combo(BuildContext context, MobileController c, Json set) => _line(
  set['name'],
  () async {
    final removed = set['removed'] as List;
    if (removed.isNotEmpty) {
      final yes = await _confirm(
        context,
        '恢复「${set['name']}」',
        '将从直播墙移出 ${removed.join('、')}。',
        action: '恢复',
      );
      if (!yes || !context.mounted) return;
      final latest = c.sets.where((s) => s['id'] == set['id']).firstOrNull;
      if (latest == null || !listEquals(removed, latest['removed'] as List)) {
        _notice(context, '画面已变化，请重新确认');
        return;
      }
    }
    c.send('comboApply', {'id': set['id'], 'confirm': removed.isNotEmpty});
  },
  icon: set['active'] == true
      ? Icons.check_circle_outline
      : Icons.layers_outlined,
  value: '${set['layout']} · ${(set['rooms'] as List).nonNulls.join('、')}',
);

List<Widget> _combos(BuildContext context, MobileController c) => [
  _line(
    '管理直播间组合',
    () => showCombinations(context, c),
    icon: Icons.layers_outlined,
  ),
  if (c.sets.isEmpty) _note('把布局和直播间一起保存为组合，下次可直接恢复。'),
  for (final set in c.sets) _combo(context, c, set),
];

List<Widget> _groups(BuildContext context, MobileController c) => [
  _line(
    '新建分组',
    () => _newGroup(context, c),
    icon: Icons.create_new_folder_outlined,
  ),
  for (final (i, name) in c.groups.indexed)
    _group(context, [
      _line(name, () {
        c.display('group', {'Folder': i});
        c.send('page', {'value': 1});
      }, value: '${c.entries.where((e) => e['folder'] == i).length} 位主播'),
      if (i != 0)
        OverflowBar(
          children: [
            TextButton(
              onPressed: () async {
                final value = await _input(context, '重命名分组', initial: name);
                if (value != null) {
                  c.send('renameGroup', {'folder': i, 'name': value});
                }
              },
              child: const Text('重命名'),
            ),
            TextButton(
              onPressed: () async {
                if (await _confirm(
                  context,
                  '删除分组',
                  '删除「$name」后，组内主播将移到默认分组。',
                  action: '删除',
                )) {
                  c.send('deleteGroup', {'folder': i, 'name': name});
                }
              },
              child: const Text('删除分组'),
            ),
          ],
        ),
    ]),
];

List<Widget> _account(BuildContext context, MobileController c) {
  final a = c.accounts;
  final current = (a['current'] ?? '') != '';
  if (c.offline) return [_note('离线预览 · 本地示例，未连接真实账号')];
  if (!c.androidNative) return [_note('账号管理目前仅支持 Android 真机。')];
  final web = a['web_trial'] == true;
  return [
    _group(context, [
      ListTile(
        leading: const Icon(Icons.person_outline),
        title: Text(current ? a['display'] : '游客'),
        subtitle: Text(web ? 'B 站网页账号' : '本机已保存 ${a['count'] ?? 0} 个账号'),
      ),
      if (a['blocked'] == true) _note('账号状态暂不可用，请重新加载'),
      if (!web || !current) _line('登录 B 站', () => c.account('login')),
      if (web)
        _line(current ? '退出网页登录' : '清除网页登录状态', () async {
          if (await _confirm(context, '退出网页登录', '清除当前网页登录状态？')) {
            c.account('web-exit');
          }
        }),
      if (!web && (a['count'] ?? 0) > 0 && a['blocked'] != true)
        _line('切换或管理账号', () => c.account('manage')),
      _line('重新读取账号状态', () => c.account('load')),
      if (current && a['blocked'] != true)
        _line('导入 B 站关注', () => _remote(context, c)),
    ]),
    _note('本机关注与 B 站账号分开管理。仅在主动读取并选择主播后导入。'),
  ];
}

List<Widget> _transfer(BuildContext context, MobileController c) => [
  if (!c.androidNative)
    _note('关注导入和导出目前仅支持 Android 真机。')
  else
    _group(context, [
      _line(
        '导入关注',
        () => _importFollows(context, c),
        icon: Icons.file_download_outlined,
      ),
      _line('导出关注', () => c.backup(true), icon: Icons.file_upload_outlined),
    ]),
  _note('本机共 ${c.entries.length} 位关注，${c.groups.length} 个分组。'),
];

Future<void> _importFollows(BuildContext context, MobileController c) async {
  final action = await _dialog<String>(
    context,
    c,
    '导入关注',
    (ctx) => ListView(
      shrinkWrap: true,
      children: [
        _line(
          '从文件导入',
          () => Navigator.pop(ctx, 'file'),
          icon: Icons.folder_open_outlined,
        ),
        _line(
          '从 B 站导入',
          () => Navigator.pop(ctx, 'account'),
          icon: Icons.person_outline,
        ),
      ],
    ),
  );
  if (!context.mounted) return;
  if (action == 'file') {
    await c.backup(false);
  } else if (action == 'account') {
    await _remote(context, c);
  }
}

Future<void> _remote(BuildContext context, MobileController c) async {
  final selected = <int>{};
  int? revision;
  await _dialog<void>(
    context,
    c,
    '导入 B 站关注',
    (ctx) => StatefulBuilder(
      builder: (ctx, update) {
        final a = c.accounts;
        if (a['blocked'] == true || (a['current'] ?? '') == '') {
          return ListView(shrinkWrap: true, children: _account(ctx, c));
        }
        if (revision != a['revision']) {
          revision = a['revision'];
          selected.clear();
        }
        final page = c.state['remote'] as Json?;
        void read(int page) {
          update(selected.clear);
          c.account('read', {'page': page});
        }

        if (page == null || page['revision'] != a['revision']) {
          return ListView(
            shrinkWrap: true,
            children: [
              _note('将读取 ${a['display']} 的关注列表，选择后加入本机默认分组。'),
              _line('读取关注', () => read(1)),
            ],
          );
        }
        final rooms = _items(page['rooms']);
        final available = rooms.where((r) => _indexOf(c, r) < 0).toList();
        final number = page['page'] as int;
        final skipped = page['skipped'] as List;
        return ListView(
          shrinkWrap: true,
          children: [
            Wrap(
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                IconButton(
                  tooltip: '上一页',
                  icon: const Icon(Icons.chevron_left),
                  onPressed: number > 1 ? () => read(number - 1) : null,
                ),
                Text('第 $number 页'),
                IconButton(
                  tooltip: '下一页',
                  icon: const Icon(Icons.chevron_right),
                  onPressed: page['next'] ? () => read(number + 1) : null,
                ),
                TextButton(
                  onPressed: () => update(() {
                    if (selected.isEmpty) {
                      selected.addAll(available.map((r) => r['id'] as int));
                    } else {
                      selected.clear();
                    }
                  }),
                  child: Text(selected.isEmpty ? '全选本页' : '取消选择'),
                ),
                FilledButton(
                  onPressed: selected.isEmpty
                      ? null
                      : () {
                          if (c.accounts['revision'] != page['revision']) {
                            return;
                          }
                          for (final r in available) {
                            if (selected.contains(r['id'])) {
                              c.send('add', {'room': r, 'folder': 0});
                            }
                          }
                          update(selected.clear);
                        },
                  child: Text('导入 ${selected.length} 位'),
                ),
              ],
            ),
            if (skipped.isNotEmpty) _note('未匹配直播间 · ${skipped.join('、')}'),
            for (final r in rooms)
              CheckboxListTile(
                title: Text(r['name']),
                subtitle: Text(available.contains(r) ? _identity(r) : '已关注'),
                value: selected.contains(r['id']),
                onChanged: !available.contains(r)
                    ? null
                    : (on) => update(() {
                        if (on == true) {
                          selected.add(r['id']);
                        } else {
                          selected.remove(r['id']);
                        }
                      }),
              ),
          ],
        );
      },
    ),
  );
}
