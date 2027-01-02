part of 'pages.dart';

Future<void> showRoomPicker(
  BuildContext context,
  MobileController c,
  int slot,
) async {
  if (slot < 0 || slot >= c.cells.length) return;
  final preset = c.state['preset'] as int?;
  final original = Json.of(c.cells[slot]);
  final title =
      "${original['id'] == null ? '添加直播间' : '替换主播'} · 第 ${slot + 1} 格";
  final previous = c.state['query'] as String? ?? '';
  if (previous.isNotEmpty) c.send('search', {'value': ''});
  if (!c.offline && c.foreground) c.refreshRooms();
  final room = await showGeneralDialog<Json>(
    context: context,
    barrierLabel: '关闭选台',
    barrierDismissible: true,
    barrierColor: Colors.black26,
    transitionDuration:
        c.prefs['reduced'] == true || MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 210),
    pageBuilder: (_, _, _) => _RoomDrawer(c, title),
    transitionBuilder: (ctx, animation, _, child) => Align(
      alignment: Alignment.centerRight,
      child: SlideTransition(
        position: Tween(
          begin: const Offset(1, 0),
          end: Offset.zero,
        ).chain(CurveTween(curve: Curves.easeOutCubic)).animate(animation),
        child: child,
      ),
    ),
  );
  if (c.state['query'] != previous) c.send('search', {'value': previous});
  if (room == null || !context.mounted) return;
  if (!_sameTarget(c, slot, preset, original)) {
    _notice(context, '画面已变化，请重新选择');
    return;
  }
  await _place(context, c, room, slot: slot);
}

class _RoomDrawer extends StatefulWidget {
  const _RoomDrawer(this.c, this.title);
  final MobileController c;
  final String title;
  @override
  State<_RoomDrawer> createState() => _RoomDrawerState();
}

class _RoomDrawerState extends State<_RoomDrawer> {
  MobileController get c => widget.c;
  final search = TextEditingController();
  double swipe = 0;

  @override
  void dispose() {
    search.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final width = math.min(372.0, MediaQuery.sizeOf(context).width - 24);
    final scheme = Theme.of(context).colorScheme;
    final dark = scheme.brightness == Brightness.dark;
    return SizedBox(
      width: width,
      height: double.infinity,
      child: Material(
        color: dark ? const Color(0xff2a2d32) : scheme.surface,
        borderRadius: const BorderRadius.horizontal(left: Radius.circular(16)),
        clipBehavior: Clip.antiAlias,
        child: SafeArea(
          left: false,
          child: Padding(
            padding: EdgeInsets.fromLTRB(
              14,
              0,
              14,
              MediaQuery.viewInsetsOf(context).bottom,
            ),
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onHorizontalDragStart: (_) => swipe = 0,
              onHorizontalDragUpdate: (event) => swipe += event.delta.dx,
              onHorizontalDragEnd: (_) {
                if (swipe >= 48) Navigator.pop(context);
              },
              child: ListenableBuilder(
                listenable: c,
                builder: (ctx, _) => LayoutBuilder(
                  builder: (_, box) =>
                      _contents(scheme, dark, box.maxHeight >= 380),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _contents(ColorScheme scheme, bool dark, bool pinActions) {
    final live = c.catalog['picker_live'] == true;
    final folders = <int, List<Json>>{};
    final entries = c.entries;
    for (final i in (c.state['pickerFiltered'] as List).cast<int>()) {
      final entry = entries[i];
      final room = entry['room'] as Json;
      if (!_supported(room) ||
          c.slotOf(room) != null ||
          (live && room['live'] != true)) {
        continue;
      }
      (folders[entry['folder']] ??= []).add(room);
    }
    return Column(
      children: [
        Row(
          children: [
            Expanded(
              child: Text(
                widget.title,
                style: const TextStyle(
                  fontSize: 17,
                  fontWeight: FontWeight.w600,
                ),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
            IconButton(
              tooltip: '关闭',
              onPressed: () => Navigator.pop(context),
              icon: const Icon(Icons.close, size: 20),
            ),
          ],
        ),
        Expanded(
          child: CustomScrollView(
            keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
            slivers: [
              PinnedHeaderSliver(
                child: ColoredBox(
                  color: dark ? const Color(0xff2a2d32) : scheme.surface,
                  child: _searchBar(live, scheme),
                ),
              ),
              if (folders.isEmpty)
                SliverToBoxAdapter(
                  child: _note(
                    search.text.isNotEmpty ? '没有匹配的主播' : '暂无可添加的关注，可直接输入房号',
                  ),
                ),
              for (final (index, name) in c.groups.indexed)
                if (folders[index] case final rooms?) ...[
                  SliverToBoxAdapter(
                    child: Padding(
                      padding: const EdgeInsets.only(top: 14, bottom: 8),
                      child: Text(
                        name,
                        style: TextStyle(
                          color: scheme.onSurfaceVariant,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ),
                  SliverGrid.builder(
                    itemCount: rooms.length,
                    gridDelegate:
                        const SliverGridDelegateWithMaxCrossAxisExtent(
                          maxCrossAxisExtent: 122,
                          mainAxisExtent: 66,
                          mainAxisSpacing: 6,
                          crossAxisSpacing: 6,
                        ),
                    itemBuilder: (_, i) => _card(rooms[i], dark),
                  ),
                ],
              const SliverToBoxAdapter(child: SizedBox(height: 16)),
              if (!pinActions) SliverToBoxAdapter(child: _actions()),
            ],
          ),
        ),
        if (pinActions) _actions(),
      ],
    );
  }

  Widget _searchBar(bool live, ColorScheme scheme) {
    void filter(String value) => c.send('search', {'value': value});
    return Row(
      children: [
        Expanded(
          child: TextField(
            controller: search,
            maxLength: 80,
            style: const TextStyle(fontSize: 14),
            decoration: InputDecoration(
              border: OutlineInputBorder(
                borderRadius: BorderRadius.circular(9),
                borderSide: BorderSide.none,
              ),
              isDense: true,
              counterText: '',
              filled: true,
              prefixIcon: const Icon(Icons.search, size: 20),
              prefixIconConstraints: const BoxConstraints(minWidth: 36),
              hintText: '搜索主播、房号或拼音',
              suffixIcon: search.text.isEmpty
                  ? null
                  : IconButton(
                      tooltip: '清空搜索',
                      icon: const Icon(Icons.cancel_outlined, size: 18),
                      onPressed: () {
                        search.clear();
                        filter('');
                      },
                    ),
            ),
            onChanged: filter,
          ),
        ),
        const SizedBox(width: 8),
        InkWell(
          borderRadius: BorderRadius.circular(8),
          onTap: () => c.display('picker_live', !live),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 12, horizontal: 4),
            child: Row(
              children: [
                Icon(
                  live ? Icons.check_box : Icons.check_box_outline_blank,
                  size: 19,
                  color: live ? scheme.primary : scheme.onSurfaceVariant,
                ),
                const SizedBox(width: 4),
                const Text('只看直播中', style: TextStyle(fontSize: 13)),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _actions() => Column(
    children: [
      const Divider(height: 1),
      _line('输入房号或直播间链接', () async {
        final result = await _resolve(context, c);
        if (mounted &&
            result != null &&
            ModalRoute.isCurrentOf(context) == true) {
          Navigator.pop(context, result);
        }
      }, icon: Icons.add_link),
      _line('完整关注', () {
        Navigator.pop(context);
        if (c.fullscreen) c.send('back');
        c.send('page', {'value': 1});
        if (c.state['drawer'] == true) c.send('allFollows');
      }, icon: Icons.favorite_border),
    ],
  );

  Widget _card(Json room, bool dark) {
    final shape = RoundedRectangleBorder(
      side: BorderSide(color: dark ? Colors.white12 : const Color(0xffbcc6d5)),
      borderRadius: BorderRadius.circular(9),
    );
    return Material(
      color: dark ? const Color(0x08ffffff) : Colors.white,
      shape: shape,
      child: InkWell(
        customBorder: shape,
        onTap: () => Navigator.pop(context, room),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Stack(
              children: [
                _avatar(c, room, size: 28),
                if (room['live'] == true)
                  const Positioned(
                    right: 0,
                    bottom: 0,
                    child: CircleAvatar(
                      radius: 4,
                      backgroundColor: Color(0xffff6c98),
                    ),
                  ),
              ],
            ),
            const SizedBox(height: 4),
            Flexible(
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 4),
                child: Text(
                  room['name'],
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontSize: 13),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
