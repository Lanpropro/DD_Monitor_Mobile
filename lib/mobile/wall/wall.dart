import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../controller.dart';
import '../pages/pages.dart' show showRoomPicker;

part 'controls.dart';
part 'gestures.dart';
part 'layouts.dart';
part 'combinations.dart';
part 'mixer.dart';
part 'chat.dart';

const _white = Color(0xfff1f2f5);
const _muted = Color(0xffbdc1ca);
const _glass = Color(0x760d1117);
const _blue = Color(0xff00a1d6);
const _edge = Color(0xff38bdf8);

Widget _icon(String asset, [double size = 18, Color color = _white]) =>
    SvgPicture.asset(
      'gpui/assets/desktop/$asset.svg',
      width: size,
      height: size,
      colorFilter: ColorFilter.mode(color, BlendMode.srcIn),
    );

Widget _text(
  String value, {
  double size = 14,
  Color? color,
  bool bold = false,
}) => Text(
  value,
  maxLines: 1,
  overflow: TextOverflow.ellipsis,
  style: TextStyle(
    fontSize: size,
    height: 1.25,
    color: color,
    fontWeight: bold ? FontWeight.w600 : null,
  ),
);

Rect _rect(List values, Size size) => Rect.fromLTWH(
  (values[0] as num) * size.width,
  (values[1] as num) * size.height,
  (values[2] as num) * size.width,
  (values[3] as num) * size.height,
);

List<Json> _list(dynamic value) => (value as List? ?? const []).cast<Json>();

Widget _plate(Widget child, {Color color = _glass, double radius = 8}) =>
    DecoratedBox(
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(radius),
      ),
      child: child,
    );

Future<void> _panel(
  BuildContext context,
  MobileController c,
  Widget Function() child, {
  bool dock = false,
}) async {
  c.focusVolume(null);
  c.holdControls(true);
  try {
    await showDialog<void>(
      context: context,
      barrierColor: Colors.black.withAlpha(dock ? 38 : 80),
      builder: (context) {
        final kb = MediaQuery.viewInsetsOf(context).bottom;
        return Padding(
          padding: EdgeInsets.fromLTRB(
            12,
            8,
            12,
            math.max(kb + 8, dock && !c.fullscreen ? 64.0 : 8.0),
          ),
          child: Align(
            alignment: dock ? Alignment.bottomLeft : Alignment.center,
            child: ListenableBuilder(
              listenable: c,
              builder: (context, _) => Material(
                color: Theme.of(context).brightness == Brightness.dark
                    ? const Color(0xff222529)
                    : const Color(0xffeeedf4),
                borderRadius: BorderRadius.circular(15),
                clipBehavior: Clip.antiAlias,
                elevation: 8,
                child: child(),
              ),
            ),
          ),
        );
      },
    );
  } finally {
    c.holdControls(false);
  }
}

class LiveWall extends StatefulWidget {
  const LiveWall({
    required this.controller,
    this.bottomInset = 0,
    this.onRevealDock,
    super.key,
  });
  final VoidCallback? onRevealDock;
  final double bottomInset;
  final MobileController controller;
  @override
  State<LiveWall> createState() => _WallState();
}

class _WallState extends State<LiveWall> {
  MobileController get c => widget.controller;
  _Drag? drag;
  final _edgeSwipe = _EdgeSwipe();
  int? noticeSlot;
  String? notice;
  Timer? fade;
  double brightness = .5;

  @override
  void dispose() {
    fade?.cancel();
    super.dispose();
  }

  void setStateForDrag(_Drag? value) => setState(() => drag = value);

  void flash(int i, [String? text]) {
    fade?.cancel();
    setState(() {
      noticeSlot = i;
      notice = text;
    });
    fade = Timer(Duration(milliseconds: text == null ? 900 : 1800), () {
      if (mounted) setState(() => noticeSlot = null);
    });
  }

  void openPicker(int slot) {
    if (drag != null || ModalRoute.isCurrentOf(context) == false) return;
    if (c.volumeFocus != null) c.focusVolume(null);
    showRoomPicker(context, c, slot);
  }

  void pickSelected() {
    final slot = c.selected ?? c.cells.indexWhere((cell) => cell['id'] == null);
    if (slot >= 0 && slot < c.cells.length) {
      openPicker(slot);
    } else {
      ScaffoldMessenger.of(context)
          .showSnackBar(const SnackBar(content: Text('没有空位，请先选中要替换的画面')));
    }
  }

  void perform(Json cell, String action) {
    final i = cell['slot'] as int;
    if (action == 'Controls' && c.visible && c.selected == i) {
      c.hide();
      return;
    }
    if (action == 'Off') return;
    if (i != c.selected) c.send('select', {'slot': i});
    c.wake();
    switch (action) {
      case 'Volume':
        c.focusVolume(i);
      case 'Mixer':
        showMixer(context, c);
      case 'Comments':
        _tools(context, c, cell, _Menu.settings);
      case 'Fullscreen':
      case 'Mute':
      case 'Solo':
      case 'Pause':
        c.send(action.toLowerCase(), {'slot': i});
    }
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final size = box.biggest;
      final cells = c.cells;
      final insets = MediaQuery.systemGestureInsetsOf(context);
      final edge = 24 + insets.right;
      final bottom = widget.onRevealDock == null
          ? null
          : size.height -
                math.max(
                  insets.bottom,
                  MediaQuery.viewPaddingOf(context).bottom,
                ) -
                28;
      return Listener(
        // An aspect-preserving layout can leave the right edge outside every tile.
        behavior: HitTestBehavior.translucent,
        onPointerDown: (e) => _edgeSwipe.down(e, size.width - edge, bottom),
        onPointerMove: _edgeSwipe.move,
        onPointerCancel: _edgeSwipe.cancel,
        onPointerUp: (e) {
          switch (_edgeSwipe.end(e)) {
            case _EdgeAction.picker:
              pickSelected();
            case _EdgeAction.dock:
              widget.onRevealDock?.call();
            case null:
              break;
          }
        },
        child: Stack(
          fit: StackFit.expand,
          children: [
            for (final cell in cells)
              if (!c.fullscreen || cell['slot'] == c.selected)
                _tile(cell, size),
            if (drag != null) IgnorePointer(child: drag!.guide(size)),
          ],
        ),
      );
    },
  );

  Widget _tile(Json cell, Size size) {
    final i = cell['slot'] as int;
    final rect = c.fullscreen ? Offset.zero & size : _rect(cell['rect'], size);
    final occupied = cell['id'] != null;
    final w = rect.width - 6, h = rect.height - 6;
    final controls = occupied && c.visible && c.selected == i && drag == null;
    // Only inset controls covered by navigation. Keep the video rect fixed.
    final topInset = c.visible && !c.fullscreen && c.state['dock'] == 2
        ? (52.0 - rect.top).clamp(0.0, math.max(0.0, h - 48)).toDouble()
        : 0.0;
    final overlap = rect.bottom - (size.height - widget.bottomInset);
    // The bottom row's 48 px hit targets extend 6 px below its panel.
    final bottomInset = widget.bottomInset > 0 && overlap > 0
        ? math.min(overlap + 6, math.max(0.0, h - topInset))
        : 0.0;
    final usable = h - topInset - bottomInset;
    final compact =
        w < 280 || usable < (cell['state'] == 'waiting' ? 190 : 146);
    // Leave centered prompts stationary unless navigation would cover them.
    final lift = (bottomInset * 2 + 56 - rect.height)
        .clamp(0.0, bottomInset)
        .toDouble();
    final paused = cell['paused'] == true;
    final hint = cell['hint']?.toString() ?? '';
    final recovery =
        controls &&
        !compact &&
        usable >= 190 &&
        !paused &&
        const [
          'waiting',
          'error',
          'decoder',
          'denied',
          'unavailable',
        ].contains(cell['state']);
    void pick() => openPicker(i);
    return Positioned.fromRect(
      key: ValueKey('tile-$i'),
      rect: rect,
      child: Stack(
        fit: StackFit.expand,
        children: [
          Padding(
            padding: const EdgeInsets.all(3),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(8),
              child: Stack(
                fit: StackFit.expand,
                children: [
                  if (!occupied || !paused && hint.isNotEmpty)
                    const ColoredBox(color: Color(0xff101114)),
                  if (occupied && !paused && hint.isNotEmpty)
                    Center(
                      child: Padding(
                        padding: recovery
                            ? EdgeInsets.fromLTRB(
                                8,
                                topInset,
                                8,
                                bottomInset + 44,
                              )
                            : EdgeInsets.fromLTRB(8, 0, 8, lift),
                        child: _text(
                          hint,
                          size: w < 340 ? 13 : 15,
                          color: _muted,
                        ),
                      ),
                    ),
                  if (paused)
                    ColoredBox(
                      color: const Color(0x44000000),
                      child: Center(
                        child: _plate(
                          const Padding(
                            padding: EdgeInsets.all(10),
                            child: Text(
                              'Ⅱ  已暂停',
                              style: TextStyle(color: _white),
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
          _Touch(
            key: ValueKey((cell['id'], c.state['preset'], c.fullscreen)),
            wall: this,
            cell: cell,
            rect: rect,
            size: size,
          ),
          if (!occupied && drag == null)
            Center(
              child: Padding(
                padding: EdgeInsets.fromLTRB(6, 6, 6, 6 + lift),
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: _button(
                    '添加直播间',
                    _plate(
                      Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 14,
                          vertical: 12,
                        ),
                        child: _text(
                          '＋ 添加直播间',
                          color: const Color(0xffd6dae0),
                          bold: true,
                        ),
                      ),
                      color: const Color(0x18ffffff),
                    ),
                    pick,
                    width: 122,
                  ),
                ),
              ),
            ),
          if (controls && !compact)
            Positioned.fill(
              left: 3,
              right: 3,
              top: 3 + topInset,
              bottom: 3 + bottomInset,
              child: _Controls(this, cell, w, usable),
            ),
          if (controls && compact)
            Positioned(
              top: 4 + topInset,
              right: 4,
              height: (usable + 2).clamp(0.0, 48.0).toDouble(),
              child: _button(
                '更多播放控制',
                _plate(const Icon(Icons.more_horiz, color: _white)),
                () => _tools(context, c, cell, _Menu.compact),
              ),
            ),
          if (recovery)
            Positioned(
              top: 3 + topInset + usable / 2 - 6,
              left: 0,
              right: 0,
              child: Center(
                child: FilledButton(
                  onPressed: cell['state'] == 'waiting'
                      ? pick
                      : () => c.send('refresh', {'slot': i}),
                  child: Text(cell['state'] == 'waiting' ? '替换主播' : '重试'),
                ),
              ),
            ),
          if (occupied && (noticeSlot == i || c.volumeFocus == i))
            Positioned.fill(
              top: topInset,
              bottom: bottomInset,
              child: Center(
                child: noticeSlot == i && notice != null
                    ? IgnorePointer(
                        child: _plate(
                          Padding(
                            padding: const EdgeInsets.all(8),
                            child: _text(notice!, color: _white),
                          ),
                        ),
                      )
                    : _Volume(c, cell),
              ),
            ),
        ],
      ),
    );
  }
}
