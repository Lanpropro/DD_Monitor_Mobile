part of 'wall.dart';

Widget _button(
  String title,
  Widget child,
  VoidCallback tap, {
  VoidCallback? hold,
  double width = 48,
}) => Semantics(
  button: true,
  label: title,
  child: GestureDetector(
    behavior: HitTestBehavior.opaque,
    onTap: tap,
    onLongPress: hold,
    child: SizedBox(
      width: width,
      height: 48,
      child: Center(child: child),
    ),
  ),
);

class _Controls extends StatelessWidget {
  const _Controls(this.wall, this.cell, this.width, this.height);
  final _WallState wall;
  final Json cell;
  final double width, height;
  int get i => cell['slot'];
  MobileController get c => wall.c;
  void action(String op) {
    c.wake();
    c.send(op, {'slot': i});
  }

  Widget _info(BuildContext context) {
    final size = width - 176;
    final live = cell['state'] == 'frame' && !c.offline;
    final start = cell['started'] as int? ?? 0;
    final seconds = DateTime.now().millisecondsSinceEpoch ~/ 1000 - start;
    final time = start <= 0 || seconds < 0
        ? 'LIVE'
        : '${seconds ~/ 3600}:${(seconds ~/ 60 % 60).toString().padLeft(2, '0')}:${(seconds % 60).toString().padLeft(2, '0')}';
    final name = cell['name'] ?? '';
    final title = cell['title'] ?? '';
    return GestureDetector(
      onTap: () => _tools(context, c, cell, _Menu.compact),
      child: _plate(
        ConstrainedBox(
          constraints: BoxConstraints(maxWidth: size),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(
                  Icons.circle,
                  size: 8,
                  color: live ? const Color(0xfffb7299) : _muted,
                ),
                const SizedBox(width: 6),
                if (c.offline || live && size >= 164) ...[
                  _text(c.offline ? '示例' : time, color: _white, size: 13),
                  const SizedBox(width: 6),
                ],
                if (live &&
                    size >= 235 &&
                    (cell['audience']?.toString() ?? '').isNotEmpty) ...[
                  const Icon(Icons.person_outline, size: 15, color: _white),
                  _text(cell['audience'].toString(), size: 13, color: _white),
                  const SizedBox(width: 6),
                ],
                Flexible(
                  child: _text(
                    size >= 310 && title != '' ? '$name · $title' : name,
                    color: _white,
                    size: 13,
                  ),
                ),
              ],
            ),
          ),
        ),
        radius: 16,
      ),
    );
  }

  Widget _sound() {
    if (c.volumeFocus == i) {
      return _plate(
        Padding(
          padding: const EdgeInsets.all(3),
          child: _icon(cell['audible'] == true ? 'volume-2' : 'volume-x', 22),
        ),
        color: _blue,
      );
    }
    if (cell['audible'] != true) return _icon('volume-x', 23, _muted);
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        const Icon(Icons.volume_mute, size: 20, color: _white),
        for (final side in ['left', 'right'])
          _text(
            side == 'left' ? 'L' : 'R',
            size: 10,
            bold: true,
            color: cell['channel'] == 'stereo' || cell['channel'] == side
                ? _blue
                : _muted,
          ),
      ],
    );
  }

  Widget _group(List<Widget> items) => Stack(
    alignment: Alignment.center,
    children: [
      Positioned(
        left: 0,
        right: 0,
        top: 11,
        bottom: 11,
        child: _plate(const SizedBox.expand(), radius: 9),
      ),
      Row(mainAxisSize: MainAxisSize.min, children: items),
    ],
  );

  @override
  Widget build(BuildContext context) {
    final aspect = (cell['aspect'] as num? ?? 0).toDouble();
    final inset = aspect > 0 && cell['fit'] == 'Contain'
        ? (height - width / aspect * (cell['zoom'] as num? ?? 1)) / 2
        : 0.0;
    final y = inset > 0 && height - 2 * inset >= 146 ? inset : 0.0;
    final extras = width >= 460;
    final middle = math.min(520.0, width - 28 - 240 - (extras ? 48 : 0));
    final field = middle - (extras ? 96 : 0);
    final paused = cell['paused'] == true;
    void menu(_Menu kind) => _tools(context, c, cell, kind);
    void unavailable(String label) => wall.flash(i, '移动端暂未接入$label');
    void chat() {
      if (!c.offline &&
          !kIsWeb &&
          defaultTargetPlatform == TargetPlatform.android) {
        c.chat(i);
      } else {
        wall.flash(i, c.offline ? '示例画面不能发送弹幕' : '当前平台暂不支持发送弹幕');
      }
    }

    Widget top(String title, Widget child, VoidCallback tap, {double w = 48}) =>
        _button(
          title,
          _plate(
            SizedBox(
              width: w == 48 ? 26 : 56,
              height: 26,
              child: Center(child: child),
            ),
          ),
          tap,
          width: w,
        );
    return Stack(
      children: [
        Positioned(
          top: y - 4,
          left: 10,
          right: 0,
          child: Row(
            children: [
              _info(context),
              const Spacer(),
              top(
                '画质',
                _text(
                  cell['qualityLabel'] ?? '画质',
                  size: 13,
                  color: _white,
                  bold: true,
                ),
                () => menu(_Menu.quality),
                w: 64,
              ),
              top('刷新直播', _icon('tabler-reload', 16), () => action('refresh')),
              top(
                '移除画面',
                const Icon(Icons.close, color: _white, size: 15),
                () => action('remove'),
              ),
            ],
          ),
        ),
        Positioned(
          left: 6,
          right: 6,
          bottom: y - 6,
          child: Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              _group([
                _button(
                  paused ? '播放' : '暂停',
                  Icon(
                    paused ? Icons.play_arrow_rounded : Icons.pause_rounded,
                    color: _white,
                    size: 23,
                  ),
                  () => action('pause'),
                ),
                _button(
                  cell['audible'] == true ? '静音' : '开启声音',
                  _sound(),
                  () => action('mute'),
                  hold: () => wall.perform(cell, _binding(c, 7)),
                ),
              ]),
              if (middle >= 48)
                _group([
                  _button(
                    '输入弹幕',
                    Align(
                      alignment: Alignment.centerLeft,
                      child: Padding(
                        padding: const EdgeInsets.only(left: 7),
                        child: _text(
                          field < 56 ? '弹幕' : '输入弹幕',
                          color: c.offline ? _muted : _white,
                          size: 13,
                        ),
                      ),
                    ),
                    chat,
                    width: field,
                  ),
                  if (extras) ...[
                    _button(
                      '表情',
                      const Icon(
                        Icons.sentiment_satisfied_alt,
                        size: 20,
                        color: _muted,
                      ),
                      () => unavailable('表情'),
                    ),
                    _button(
                      '礼物',
                      const Icon(
                        Icons.card_giftcard_outlined,
                        size: 19,
                        color: _muted,
                      ),
                      () => unavailable('礼物'),
                    ),
                  ],
                ]),
              _group([
                _button(
                  cell['comments'] == true ? '关闭弹幕' : '开启弹幕',
                  Stack(
                    clipBehavior: Clip.none,
                    children: [
                      _text(
                        '弹',
                        size: 14,
                        bold: true,
                        color: cell['comments'] == true ? _white : _muted,
                      ),
                      if (cell['comments'] == true)
                        const Positioned(
                          right: -8,
                          bottom: -4,
                          child: Icon(Icons.check, color: _blue, size: 13),
                        ),
                    ],
                  ),
                  () => action('comments'),
                  hold: () => wall.perform(cell, _binding(c, 8)),
                ),
                _button('弹幕设置', _icon('settings'), () => menu(_Menu.settings)),
                if (extras)
                  _button(
                    '录制',
                    _text('● REC', size: 13, color: _muted, bold: true),
                    () => unavailable('录制'),
                    hold: () => unavailable('录制'),
                  ),
                _button(
                  c.fullscreen ? '退出全屏' : '全屏',
                  _icon(c.fullscreen ? 'minimize' : 'maximize', 17),
                  () => action('fullscreen'),
                ),
              ]),
            ],
          ),
        ),
      ],
    );
  }
}

class _Volume extends StatelessWidget {
  const _Volume(this.c, this.cell);
  final MobileController c;
  final Json cell;
  @override
  Widget build(BuildContext context) {
    final value = (cell['volume'] as num).toInt(), slot = cell['slot'] as int;
    void set(PointerEvent e) {
      if (!context.mounted || c.volumeFocus != slot) return;
      final level = ((e.localPosition.dx - 20) / 64 * 100).round().clamp(
        0,
        100,
      );
      c.focusVolume(slot);
      if (level != value) c.send('volume', {'slot': slot, 'value': level});
    }

    return FittedBox(
      fit: BoxFit.scaleDown,
      child: IgnorePointer(
        ignoring: c.volumeFocus != slot,
        child: Listener(
          behavior: HitTestBehavior.opaque,
          onPointerDown: set,
          onPointerMove: set,
          onPointerCancel: (_) {
            if (context.mounted && c.volumeFocus == slot) c.focusVolume(null);
          },
          child: Container(
            width: 104,
            height: 46,
            decoration: BoxDecoration(
              color: _glass,
              borderRadius: BorderRadius.circular(9),
              border: Border.all(color: Colors.white24),
            ),
            child: Stack(
              children: [
                Positioned(
                  left: 18,
                  top: 8,
                  child: _icon(
                    cell['audible'] == true ? 'volume-2' : 'volume-x',
                    23,
                  ),
                ),
                Positioned(
                  left: 47,
                  top: 8,
                  child: _text('$value%', size: 18, color: Colors.white),
                ),
                Positioned(
                  left: 20,
                  top: 35,
                  width: 64,
                  child: LinearProgressIndicator(
                    value: value / 100,
                    minHeight: 2,
                    color: Colors.white,
                    backgroundColor: Colors.white24,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

enum _Menu { compact, quality, settings }

Future<void> _tools(
  BuildContext context,
  MobileController c,
  Json cell,
  _Menu kind,
) async {
  final slot = cell['slot'] as int;
  c.holdControls(true);
  final choice = await showDialog<String>(
    context: context,
    builder: (ctx) {
      Widget row(String title, String op, {bool active = false}) => ListTile(
        title: Text(title),
        selected: active,
        trailing: active ? const Icon(Icons.check) : null,
        onTap: () => Navigator.pop(ctx, op),
      );
      final choices = cell['choices'] as List? ?? [];
      return SimpleDialog(
        title: _text(
          switch (kind) {
            _Menu.compact => cell['name'] ?? '播放控制',
            _Menu.quality => '画质',
            _Menu.settings => '弹幕与画面',
          },
          size: 18,
          bold: true,
        ),
        children: [
          if (kind == _Menu.quality) ...[
            row(
              '自动',
              'q:0',
              active: cell['quality'] == 0 || cell['automatic'] == true,
            ),
            if (choices.isEmpty) const ListTile(title: Text('开播后可选择画质')),
            for (final q in choices)
              row(
                q[1].toString(),
                'q:${q[0]}',
                active: q[0] == cell['quality'] && cell['automatic'] != true,
              ),
          ] else ...[
            if (kind == _Menu.compact) ...[
              row('替换主播', 'pick'),
              row('画质  ·  ${cell['qualityLabel'] ?? ''}', 'quality'),
              row('刷新', 'refresh'),
              row(cell['paused'] == true ? '播放' : '暂停', 'pause'),
              row(cell['audible'] == true ? '静音' : '开启声音', 'mute'),
              row('混音', 'mixer'),
            ],
            row(cell['comments'] == true ? '关闭弹幕' : '开启弹幕', 'comments'),
            if (kind == _Menu.compact) ...[
              row('弹幕与画面', 'settings'),
              row(c.fullscreen ? '退出全屏' : '全屏', 'fullscreen'),
              row('移除画面', 'remove'),
            ] else ...[
              row('弹幕样式与过滤', 'style'),
              row('完整画面', 'Contain', active: cell['fit'] == 'Contain'),
              row('填满裁切', 'Cover', active: cell['fit'] == 'Cover'),
              row('拉伸画面', 'Stretch', active: cell['fit'] == 'Stretch'),
              row('重置缩放', 'reset'),
            ],
          ],
        ],
      );
    },
  );
  c.holdControls(false);
  if (choice == null ||
      !context.mounted ||
      !c.cells.any((e) => e['slot'] == slot && e['id'] == cell['id'])) {
    return;
  }
  switch (choice) {
    case 'style':
      await showChatSettings(context, c);
    case 'settings':
      await _tools(context, c, cell, _Menu.settings);
    case 'pick':
      showRoomPicker(context, c, slot);
    case 'quality':
      await _tools(context, c, cell, _Menu.quality);
    case 'mixer':
      await showMixer(context, c);
    case 'Contain':
    case 'Cover':
    case 'Stretch':
      c.send('fit', {'slot': slot, 'value': choice});
    case 'reset':
      c.send('zoom', {'slot': slot, 'value': 1.0});
    default:
      if (choice.startsWith('q:')) {
        c.send('quality', {
          'slot': slot,
          'value': int.parse(choice.substring(2)),
        });
      } else {
        c.send(choice, {'slot': slot});
      }
  }
}
