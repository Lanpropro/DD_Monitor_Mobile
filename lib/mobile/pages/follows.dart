part of 'pages.dart';

const _sorts = {
  'Custom': '自定义顺序',
  'Live': '开播优先',
  'Frequent': '常看优先',
  'Offline': '未开播优先',
  'Imported': '导入顺序',
  'Name': '主播名称',
};

class FollowsPage extends StatefulWidget {
  const FollowsPage({required this.controller, super.key});
  final MobileController controller;
  @override
  State<FollowsPage> createState() => _FollowsPageState();
}

class _FollowsPageState extends State<FollowsPage> {
  MobileController get c => widget.controller;
  late final _query = TextEditingController(
    text: c.state['query'] as String? ?? '',
  );
  bool _filter = false, _multi = false, _busy = false;
  int? _sort;
  final _selected = <(String, int)>[];
  final _searchKey = GlobalKey();

  (String, int) _key(int i) {
    final room = c.entries[i]['room'];
    return (room['platform'] as String, room['id'] as int);
  }

  @override
  void dispose() {
    _query.dispose();
    super.dispose();
  }

  void _select(int index) {
    setState(() {
      final id = _key(index);
      if (!_selected.remove(id)) _selected.add(id);
    });
  }

  void _endMulti() {
    if (mounted) {
      setState(() {
        _selected.clear();
        _multi = false;
      });
    }
  }

  Future<void> _refresh() async {
    if (_busy) return;
    setState(() => _busy = true);
    try {
      await c.refreshRooms();
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Widget _search() => TextField(
    key: _searchKey,
    controller: _query,
    onChanged: (s) => c.send('search', {'value': s}),
    maxLength: 80,
    style: const TextStyle(fontSize: 14),
    decoration: InputDecoration(
      hintText: '搜索主播、房号或拼音',
      counterText: '',
      isDense: true,
      filled: true,
      contentPadding: const EdgeInsets.symmetric(vertical: 12),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(12),
        borderSide: BorderSide.none,
      ),
      prefixIcon: const DesktopIcon('search', size: 20),
      suffixIcon: _query.text.isEmpty
          ? null
          : IconButton(
              icon: const DesktopIcon('close', size: 18),
              tooltip: '清除搜索',
              onPressed: () {
                _query.clear();
                c.send('search', {'value': ''});
              },
            ),
    ),
  );

  Widget _header(bool narrow, int count) {
    final actions = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        IconButton(
          tooltip: '刷新关注',
          onPressed: _busy ? null : _refresh,
          icon: _busy
              ? const SizedBox.square(
                  dimension: 18,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              : const DesktopIcon('refresh'),
        ),
        IconButton(
          tooltip: _multi ? '退出多选' : '多选',
          isSelected: _multi,
          icon: const DesktopIcon('multiselect'),
          onPressed: _multi ? _endMulti : () => setState(() => _multi = true),
        ),
        if (!_multi) ...[
          const SizedBox(height: 20, child: VerticalDivider()),
          if (c.androidNative)
            IconButton(
              tooltip: '导入关注',
              icon: const DesktopIcon('import_follows'),
              onPressed: () => _importFollows(context, c),
            ),
          IconButton.filledTonal(
            tooltip: '添加关注',
            icon: const DesktopIcon('plus'),
            onPressed: () => _addRoom(context, c),
          ),
        ],
      ],
    );
    final row = Row(
      children: [
        Text(
          '关注',
          style: Theme.of(context).textTheme.titleLarge
              ?.copyWith(fontWeight: FontWeight.bold),
        ),
        const SizedBox(width: 8),
        Text(
          count == c.entries.length ? '$count' : '$count / ${c.entries.length}',
          style: Theme.of(context).textTheme.bodySmall,
        ),
        const SizedBox(width: 16),
        Expanded(
          child: Align(
            alignment: Alignment.centerLeft,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 390),
              child: _search(),
            ),
          ),
        ),
        if (!narrow) actions,
      ],
    );
    return Column(
      children: [
        row,
        if (narrow) Align(alignment: Alignment.centerRight, child: actions),
      ],
    );
  }

  Widget _tabs(double width) {
    final catalog = c.catalog;
    final group = catalog['group'];
    final active = group is Map ? group['Folder'] : group;
    final cs = Theme.of(context).colorScheme;
    final filtered =
        catalog['status'] != 'All' || (catalog['platform'] ?? '') != '';
    Widget tab(Object key, String title) {
      final selected = key == active;
      return InkWell(
        onTap: () {
          setState(() => _sort = null);
          c.display('group', key is int ? {'Folder': key} : key);
        },
        child: Semantics(
          selected: selected,
          child: Container(
            height: 48,
            padding: const EdgeInsets.symmetric(horizontal: 12),
            alignment: Alignment.center,
            decoration: BoxDecoration(
              border: Border(
                bottom: BorderSide(
                  width: 3,
                  color: selected ? cs.primary : Colors.transparent,
                ),
              ),
            ),
            child: Text(
              title,
              style: TextStyle(
                fontSize: 14,
                color: selected ? cs.primary : cs.onSurfaceVariant,
                fontWeight: selected ? FontWeight.w600 : FontWeight.normal,
              ),
            ),
          ),
        ),
      );
    }

    return Row(
      children: [
        Expanded(
          child: SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(
              children: [
                Tooltip(
                  message: '新建分组',
                  child: InkWell(
                    onTap: () async {
                      final id = await _newGroup(context, c);
                      if (mounted && id != null && id >= 0) {
                        c.display('group', {'Folder': id});
                      }
                    },
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 12),
                      child: SizedBox(
                        height: 48,
                        child: Row(
                          children: [
                            Icon(
                              Icons.create_new_folder_outlined,
                              size: 19,
                              color: cs.onSurfaceVariant,
                            ),
                            if (width >= 500)
                              Text(
                                '  新建分组',
                                style: TextStyle(color: cs.onSurfaceVariant),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
                tab('All', '全部'),
                tab('Special', '特别关注'),
                if (active == 'Frequent') tab('Frequent', '经常观看'),
                for (final (i, name) in c.groups.indexed) tab(i, name),
              ],
            ),
          ),
        ),
        if (!_multi)
          IconButton(
            tooltip: '关注卡片设置',
            icon: const DesktopIcon('settings', size: 21),
            onPressed: () => _dialog<void>(
              context,
              c,
              '关注卡片设置',
              (ctx) => SingleChildScrollView(child: _displaySettings(ctx, c)),
            ),
          ),
        IconButton(
          tooltip: '筛选',
          isSelected: _filter || filtered,
          icon: DesktopIcon(
            'filter',
            size: 21,
            color: _filter || filtered ? cs.primary : null,
          ),
          onPressed: () => setState(() => _filter = !_filter),
        ),
      ],
    );
  }

  Widget _filters() {
    final platforms = c.entries
        .map((e) => e['room']['platform'] as String)
        .toSet();
    Widget options(String label, String key, Map<String, String> choices) =>
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: Row(
            children: [
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 10),
                child: Text(label),
              ),
              for (final option in choices.entries)
                Padding(
                  padding: const EdgeInsets.only(right: 6),
                  child: ChoiceChip(
                    label: Text(option.value),
                    showCheckmark: false,
                    selected: c.catalog[key] == option.key,
                    onSelected: (_) => c.display(key, option.key),
                  ),
                ),
              if (key == 'status')
                TextButton(
                  onPressed: () {
                    c.display('status', 'All');
                    c.display('platform', '');
                  },
                  child: const Text('重置筛选'),
                ),
            ],
          ),
        );
    return _group(context, [
      options('直播状态', 'status', {
        'All': '全部',
        'Live': '直播中',
        'Offline': '未开播',
        'Unknown': '未知',
      }),
      if (platforms.length > 1)
        options('直播平台', 'platform', {
          '': '全部平台',
          for (final name in platforms) name: name == 'bilibili' ? 'B 站' : name,
        }),
    ]);
  }

  Widget _heading(int i, int count) {
    final name = c.groups[i];
    final mode = c.catalog['folder_sort']?[name] ?? c.catalog['sort'];
    final cs = Theme.of(context).colorScheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        InkWell(
          onTap: () => setState(() => _sort = _sort == i ? null : i),
          child: Container(
            margin: const EdgeInsets.symmetric(vertical: 6),
            height: 36,
            decoration: BoxDecoration(
              color: cs.surfaceContainerLow,
              borderRadius: BorderRadius.circular(6),
            ),
            padding: const EdgeInsets.symmetric(horizontal: 10),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    '$name  ·  $count',
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                Text(
                  '排序 · ${_sorts[mode] ?? '原有顺序'}',
                  style: TextStyle(
                    fontSize: 13,
                    color: _sort == i ? cs.primary : cs.onSurfaceVariant,
                  ),
                ),
                Icon(
                  _sort == i ? Icons.expand_less : Icons.expand_more,
                  size: 18,
                ),
              ],
            ),
          ),
        ),
        if (_sort == i) ...[
          Wrap(
            spacing: 6,
            children: [
              for (final sort in _sorts.entries)
                ChoiceChip(
                  label: Text(sort.value),
                  selected: mode == sort.key,
                  showCheckmark: false,
                  onSelected: (_) {
                    c.send('sort', {'folder': i, 'value': sort.key});
                    setState(() => _sort = null);
                  },
                ),
              TextButton(
                onPressed: () {
                  c.send('freeze', {'folder': i});
                  setState(() => _sort = null);
                },
                child: const Text('固定当前显示顺序'),
              ),
            ],
          ),
          _note('长按松开查看详情，拖动可调整组内顺序'),
        ],
      ],
    );
  }

  Widget _grid(double width, List<int> ids, List<Widget> header) {
    final preferred = c.catalog['columns'] as int? ?? 0;
    final columns = math.min(
      preferred == 0 ? 4 : preferred,
      math.max(1, ((width + 12) / 198).floor()),
    );
    final sections = <int, List<int>>{};
    final entries = c.entries;
    for (final i in ids) {
      (sections[entries[i]['folder'] as int] ??= []).add(i);
    }
    return CustomScrollView(
      key: const PageStorageKey('follow-covers'),
      slivers: [
        for (final item in header) SliverToBoxAdapter(child: item),
        for (final group in sections.entries) ...[
          SliverToBoxAdapter(child: _heading(group.key, group.value.length)),
          SliverGrid.builder(
            itemCount: group.value.length,
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
              crossAxisCount: columns,
              childAspectRatio: 16 / 9,
              crossAxisSpacing: 12,
              mainAxisSpacing: 12,
            ),
            itemBuilder: (context, position) {
              final i = group.value[position];
              return _FollowCard(
                key: ValueKey((
                  entries[i]['room']['platform'],
                  entries[i]['room']['id'],
                )),
                controller: c,
                index: i,
                selection: _multi ? _selected.indexOf(_key(i)) : null,
                onTap: () => _multi
                    ? _select(i)
                    : _place(context, c, entries[i]['room']),
              );
            },
          ),
        ],
        const SliverToBoxAdapter(child: SizedBox(height: 12)),
      ],
    );
  }

  Widget _multiActions() {
    final byId = {
      for (int i = 0; i < c.entries.length; i++)
        _key(i): c.entries[i]['room'] as Json,
    };
    final rooms = [
      for (final key in _selected)
        if (byId.containsKey(key)) byId[key]!,
    ];
    return Row(
      children: [
        Expanded(child: Text('已选 ${rooms.length} 位')),
        if (rooms.isNotEmpty) ...[
          IconButton(
            tooltip: '移除所选关注',
            icon: const Icon(Icons.delete_outline),
            onPressed: () async {
              if (await _remove(context, c, rooms)) _endMulti();
            },
          ),
          IconButton(
            tooltip: '移至分组',
            icon: const Icon(Icons.drive_file_move_outline),
            onPressed: () async {
              if (await _move(context, c, rooms)) _endMulti();
            },
          ),
          FilledButton(
            onPressed: () async {
              if (await _batch(context, c, rooms)) _endMulti();
            },
            child: const Text('预览上墙'),
          ),
        ],
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final ids = (c.state['filtered'] as List).cast<int>();
    final none = c.entries.isEmpty;
    return LayoutBuilder(
      builder: (context, box) {
        final short = box.maxHeight < 340;
        final narrow = box.maxWidth < (short ? 510 : 740);
        final pad = narrow ? 12.0 : 24.0;
        final width = box.maxWidth - pad * 2;
        final tools = [_tabs(width), if (_filter) _filters()];
        final inScroll = short ? tools : const <Widget>[];
        final pinnedFooter = box.maxHeight > (narrow ? 220 : 162);
        return Padding(
          padding: EdgeInsets.fromLTRB(pad, 12, pad, 4),
          child: Column(
            children: [
              if (box.maxHeight < (narrow ? 150 : 100))
                _search()
              else
                _header(narrow, ids.length),
              if (!short) ...tools,
              Expanded(
                child: ids.isNotEmpty
                    ? _grid(width, ids, [
                        ...inScroll,
                        if (_multi && !pinnedFooter) _multiActions(),
                      ])
                    : Center(
                        child: SingleChildScrollView(
                          child: Column(
                            children: [
                              ...inScroll,
                              if (_multi && !pinnedFooter) _multiActions(),
                              Icon(
                                Icons.favorite_border,
                                size: 38,
                                color: Theme.of(context)
                                    .colorScheme
                                    .onSurfaceVariant,
                              ),
                              _section(none ? '还没有关注的主播' : '没有符合条件的主播'),
                              _note(
                                none
                                    ? '可用 B 站房号或直播间链接添加，关注仅保存在本机'
                                    : '试试其他关键词或分组',
                              ),
                              FilledButton.tonal(
                                onPressed: none
                                    ? () => _addRoom(context, c)
                                    : () {
                                        _query.clear();
                                        c.send('search', {'value': ''});
                                        c.display('group', 'All');
                                        c.display('status', 'All');
                                        c.display('platform', '');
                                      },
                                child: Text(none ? '添加关注' : '重置全部筛选'),
                              ),
                            ],
                          ),
                        ),
                      ),
              ),
              if (_multi && pinnedFooter) _multiActions(),
            ],
          ),
        );
      },
    );
  }
}

class _FollowCard extends StatefulWidget {
  const _FollowCard({
    super.key,
    required this.controller,
    required this.index,
    required this.selection,
    required this.onTap,
  });
  final MobileController controller;
  final int index;
  final int? selection;
  final VoidCallback onTap;
  @override
  State<_FollowCard> createState() => _FollowCardState();
}

class _FollowCardState extends State<_FollowCard> {
  Offset movement = Offset.zero;
  @override
  Widget build(BuildContext context) {
    final c = widget.controller;
    final i = widget.index;
    final entry = c.entries[i];
    final room = entry['room'] as Json;
    final selected = widget.selection;
    final face = _Cover(c, entry, selection: selected);
    final card = GestureDetector(
      onTap: widget.onTap,
      onSecondaryTap: selected == null
          ? () => _details(context, c, room)
          : null,
      child: face,
    );
    if (selected != null) return card;
    return DragTarget<int>(
      onWillAcceptWithDetails: (d) =>
          d.data != i &&
          c.entries[d.data]['folder'] == entry['folder'] &&
          c.entries[d.data]['pinned'] == entry['pinned'],
      onAcceptWithDetails: (d) => c.send('reorder', {'from': d.data, 'to': i}),
      builder: (ctx, candidates, _) => LongPressDraggable<int>(
        data: i,
        onDragStarted: () => movement = Offset.zero,
        onDragUpdate: (d) {
          movement += d.delta;
        },
        onDragEnd: (details) {
          if (movement.distance < 8 && !details.wasAccepted && mounted) {
            _details(context, c, room);
          }
        },
        feedback: Material(
          color: Colors.transparent,
          child: SizedBox(width: 216, height: 121.5, child: face),
        ),
        childWhenDragging: Opacity(opacity: 0.45, child: face),
        child: Stack(
          fit: StackFit.expand,
          children: [
            card,
            if (candidates.isNotEmpty)
              DecoratedBox(
                decoration: BoxDecoration(
                  color: Colors.black45,
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(
                    color: Theme.of(context).colorScheme.primary,
                    width: 2,
                  ),
                ),
                child: const Center(
                  child: Text('移到这里', style: TextStyle(color: Colors.white)),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _Cover extends StatelessWidget {
  const _Cover(this.c, this.entry, {this.selection});
  final MobileController c;
  final Json entry;
  final int? selection;

  @override
  Widget build(BuildContext context) {
    final r = entry['room'] as Json;
    final cat = c.catalog;
    final slot = c.slotOf(r);
    final live = r['live'] == true;
    final selected = (selection ?? -1) >= 0;
    final note = entry['note'] ?? '';
    final more = [
      if (note != '') note,
      if (r['title'] != '') r['title'],
    ].join(' · ');
    const white = Colors.white;
    return LayoutBuilder(
      builder: (context, box) {
        final tight = box.maxHeight < 125;
        return ClipRRect(
          borderRadius: BorderRadius.circular(12),
          child: Stack(
            fit: StackFit.expand,
            children: [
              _photo(c, r),
              const DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    stops: [.26, 1],
                    colors: [Colors.transparent, Color(0xf505070b)],
                  ),
                ),
              ),
              Positioned(
                top: 9,
                left: 10,
                child: Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 7,
                    vertical: 3,
                  ),
                  decoration: BoxDecoration(
                    color: live ? const Color(0xfffb7299) : Colors.black45,
                    borderRadius: BorderRadius.circular(4),
                  ),
                  child: Text(
                    '${_status(r)}${slot == null ? '' : ' · 第 ${slot + 1} 格'}',
                    style: TextStyle(
                      fontWeight: FontWeight.w600,
                      fontSize: 12,
                      color: live ? const Color(0xff3a0d1c) : white,
                    ),
                  ),
                ),
              ),
              Positioned(
                bottom: tight ? 5 : 12,
                left: 12,
                right: 12,
                child: Row(
                  children: [
                    if (cat['hide_avatar'] != true) ...[
                      _avatar(c, r, size: tight ? 28 : 38),
                      const SizedBox(width: 9),
                    ],
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            '${entry['special'] == true ? '★ ' : ''}${entry['pinned'] == true ? '↑ ' : ''}${r['name']}',
                            style: TextStyle(
                              fontWeight: FontWeight.w600,
                              fontSize: tight ? 15 : 17,
                              color: white,
                            ),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                          ),
                          if (cat['details'] == true &&
                              (!tight || cat['show_identity'] != true) &&
                              more.isNotEmpty)
                            Text(
                              more,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: const TextStyle(
                                fontSize: 13,
                                color: Colors.white70,
                              ),
                            ),
                          if (cat['show_identity'] == true)
                            Text(
                              _identity(r),
                              style: const TextStyle(
                                fontSize: 12,
                                color: Colors.white70,
                              ),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                            ),
                        ],
                      ),
                    ),
                    if (cat['hide_platform'] != true)
                      Tooltip(
                        message: _supported(r) ? 'B 站' : r['platform'],
                        child: Icon(
                          _supported(r) ? Icons.live_tv : Icons.public,
                          size: 20,
                          color: Colors.white70,
                        ),
                      ),
                  ],
                ),
              ),
              if (selection != null)
                Positioned(
                  top: 9,
                  right: 9,
                  child: CircleAvatar(
                    radius: 12,
                    backgroundColor: selected
                        ? const Color(0xff00a1d6)
                        : Colors.black45,
                    child: Text(
                      selected ? '${selection! + 1}' : '',
                      style: const TextStyle(color: white, fontSize: 13),
                    ),
                  ),
                ),
              if (selected)
                DecoratedBox(
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(12),
                    border: Border.all(
                      color: const Color(0xff00a1d6),
                      width: 2,
                    ),
                  ),
                ),
            ],
          ),
        );
      },
    );
  }
}
