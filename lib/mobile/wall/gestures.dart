part of 'wall.dart';

String _binding(MobileController c, int trigger) {
  final full = c.fullscreen;
  final keys = c.state['bindings'] as List?;
  if (keys != null && keys.length == 2 && keys[full ? 1 : 0] is List) {
    return keys[full ? 1 : 0][trigger] as String;
  }
  return (full
      ? const [
          'Controls',
          'Fullscreen',
          'Off',
          'Brightness',
          'Volume',
          'Zoom',
          'Mute',
          'Volume',
          'Comments',
          'Off',
        ]
      : const [
          'Controls',
          'Fullscreen',
          'Move',
          'Volume',
          'Volume',
          'Off',
          'Solo',
          'Volume',
          'Comments',
          'Resize',
        ])[trigger];
}

enum _EdgeAction { picker, dock }

// Observe the same pointers as the tiles. An overlay here would intercept
// vertical volume drags, long presses and taps on the rightmost controls.
class _EdgeSwipe {
  final _pointers = <int>{};
  PointerDownEvent? _start;

  bool _right = false, _bottom = false;

  bool reservesBottom(int pointer) => _bottom && _start?.pointer == pointer;

  void down(PointerDownEvent e, double left, double? bottom) {
    _pointers.add(e.pointer);
    _right = e.localPosition.dx >= left;
    _bottom = bottom != null && e.localPosition.dy >= bottom;
    _start = _pointers.length == 1 && e.buttons == 1 && (_right || _bottom)
        ? e
        : null;
  }

  void move(PointerMoveEvent e) {
    final start = _start;
    if (start == null) return;
    final d = e.localPosition - start.localPosition;
    if (d.distance <= 9) return;
    if (-d.dx <= d.dy.abs()) _right = false;
    if (-d.dy <= d.dx.abs()) _bottom = false;
  }

  void cancel(PointerEvent e) {
    _pointers.remove(e.pointer);
    _start = null;
  }

  _EdgeAction? end(PointerUpEvent e) {
    final start = _start;
    cancel(e);
    if (start == null ||
        e.timeStamp - start.timeStamp >= const Duration(milliseconds: 500)) {
      return null;
    }
    final d = e.localPosition - start.localPosition;
    if (_bottom && d.dy <= -48 && -d.dy > d.dx.abs() * 1.5) {
      return _EdgeAction.dock;
    }
    if (_right && d.dx <= -48 && -d.dx > d.dy.abs() * 1.5) {
      return _EdgeAction.picker;
    }
    return null;
  }
}

class _Touch extends StatefulWidget {
  const _Touch({
    super.key,
    required this.wall,
    required this.cell,
    required this.rect,
    required this.size,
  });
  final _WallState wall;
  final Json cell;
  final Rect rect;
  final Size size;
  @override
  State<_Touch> createState() => _TouchState();
}

class _TouchState extends State<_Touch> {
  MobileController get c => widget.wall.c;
  Json get cell => widget.cell;
  int get i => cell['slot'];
  final points = <int, Offset>{};
  Timer? hold, tap;
  late Offset start;
  Offset? previous;
  late double value;
  late String adjust;
  bool moving = false, long = false, pair = false;
  double distance = 0;
  double zoom = 1;
  int? preset;
  _Drag? activeDrag;

  @override
  void dispose() {
    hold?.cancel();
    tap?.cancel();
    // Removal or rotation can detach the original Listener before pointer-up.
    // The owning cell alone releases the wall's single drag reservation.
    if (activeDrag != null) {
      final wall = widget.wall;
      wall.drag = null;
      c.holdControls(false);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (wall.mounted && wall.drag == null) wall.setStateForDrag(null);
      });
    }
    super.dispose();
  }

  void down(PointerDownEvent e) {
    if (widget.wall.drag != null) return;
    points[e.pointer] = e.localPosition;
    if (points.length == 1) {
      if (c.volumeFocus != null) c.focusVolume(null);
      preset = c.state['preset'];
      start = e.localPosition;
      pair = moving = long = false;
      adjust = _binding(c, start.dx < widget.rect.width / 2 ? 3 : 4);
      value = adjust == 'Brightness'
          ? widget.wall.brightness
          : ((cell['volume'] as num?) ?? 0) / 100;
      hold = Timer(const Duration(milliseconds: 500), held);
    } else {
      hold?.cancel();
      tap?.cancel();
      if (!long && points.length == 2 && cell['id'] != null) {
        pair = true;
        distance = (points.values.first - points.values.last).distance;
        zoom = (cell['zoom'] as num? ?? 1).toDouble();
      }
    }
  }

  void held() {
    tap?.cancel();
    long = true;
    widget.wall._edgeSwipe._start = null;
    final wall = widget.wall;
    if (wall.drag != null) return;
    final drag = _Drag.start(c, cell, widget.rect, widget.size, start);
    if (drag != null) {
      activeDrag = drag;
      c.holdControls(true);
      wall.setStateForDrag(drag);
    } else if (cell['id'] != null) {
      wall.perform(cell, _binding(c, 2));
    }
  }

  void move(PointerMoveEvent e) {
    if (!mounted ||
        !points.containsKey(e.pointer) ||
        widget.wall.drag != activeDrag) {
      return;
    }
    points[e.pointer] = e.localPosition;
    final delta = e.localPosition - start;
    final wall = widget.wall;
    if (pair) {
      if (points.length != 2 || distance <= 0) return;
      final d = (points.values.first - points.values.last).distance;
      if ((d - distance).abs() > 8) moving = true;
      if (moving && _binding(c, 5) == 'Zoom') {
        final z = (zoom * d / distance).clamp(1.0, 3.0);
        c.send('zoom', {'slot': i, 'value': z});
        wall.flash(i, '画面缩放  ${(z * 100).round()}%');
      }
      return;
    }
    if (long) {
      final drag = activeDrag;
      if (drag != null) {
        drag.update(c, delta, widget.size);
        wall.setStateForDrag(drag);
      }
      return;
    }
    if (!moving && delta.distance > 9) {
      moving = true;
      hold?.cancel();
      tap?.cancel();
      if (delta.dx.abs() > delta.dy.abs() ||
          (delta.dy < 0 && wall._edgeSwipe.reservesBottom(e.pointer))) {
        adjust = 'Off';
      }
    }
    if (!moving || cell['id'] == null) return;
    final fraction =
        (value - delta.dy * 1.4 / math.max(180, widget.rect.height)).clamp(
          0.0,
          1.0,
        );
    if (adjust == 'Volume') {
      final level = (fraction * 100).round();
      if (level != cell['volume']) {
        c.send('volume', {'slot': i, 'value': level});
      }
      wall.flash(i);
    } else if (adjust == 'Brightness') {
      wall.brightness = math.max(.01, fraction);
      c.brightness(wall.brightness);
      wall.flash(i, '观看亮度  ${(wall.brightness * 100).round()}%');
    }
  }

  void end(PointerEvent e) {
    if (!mounted || points.remove(e.pointer) == null) return;
    hold?.cancel();
    final cancelled = e is PointerCancelEvent || c.state['preset'] != preset;
    if (cancelled) points.clear();
    if (points.isNotEmpty) return;
    final wall = widget.wall;
    final drag = activeDrag;
    if (drag != null) {
      activeDrag = null;
      wall.setStateForDrag(null);
      try {
        if (!cancelled) {
          drag.update(c, e.localPosition - start, widget.size);
          drag.commit(c, widget.size);
        }
      } finally {
        c.holdControls(false);
      }
      return;
    }
    if (cancelled || long || wall.drag != null) return;
    if (pair) {
      if (!moving) wall.perform(cell, _binding(c, 6));
    } else if (!moving) {
      pressed();
    }
  }

  void pressed() {
    if (cell['id'] == null) {
      if (c.visible) {
        widget.wall.openPicker(i);
      } else {
        c.wake();
      }
      return;
    }
    if (tap?.isActive == true && (previous! - start).distance <= 16) {
      tap!.cancel();
      widget.wall.perform(cell, _binding(c, 1));
      return;
    }
    tap?.cancel();
    final hidden = !c.visible;
    if (hidden) {
      c.send('select', {'slot': i});
      c.wake();
    }
    void single() {
      if (!hidden &&
          mounted &&
          points.isEmpty &&
          ModalRoute.isCurrentOf(context) != false &&
          c.state['preset'] == preset) {
        widget.wall.perform(cell, _binding(c, 0));
      }
    }

    previous = start;
    if (_binding(c, 1) == 'Off') {
      single();
    } else {
      tap = Timer(const Duration(milliseconds: 255), single);
    }
  }

  @override
  Widget build(BuildContext context) => Listener(
    behavior: HitTestBehavior.opaque,
    onPointerDown: down,
    onPointerMove: move,
    onPointerUp: end,
    onPointerCancel: end,
  );
}

// The proposal is drawn locally. Only a successful release mutates Rust state.
class _Drag {
  _Drag(
    this.slot,
    this.origin,
    this.point, {
    this.side,
    this.n = 0,
    this.square = false,
    this.source,
    this.corner,
  });
  final int slot, n;
  final Rect origin;
  final Offset point;
  final String? side;
  final bool square;
  final List<int>? source;
  final (bool, bool)? corner;
  List<int>? area;
  Offset delta = Offset.zero;
  int? swap;
  bool valid = true;
  Rect? target;
  Rect board = Rect.zero;

  static _Drag? start(
    MobileController c,
    Json cell,
    Rect r,
    Size size,
    Offset local,
  ) {
    if (c.fullscreen) return null;
    final i = cell['slot'] as int;
    final point = r.topLeft + local;
    final custom = c.state['custom'] as int? ?? 0;
    if (custom == 0 && _binding(c, 9) == 'Resize') {
      final distances = <String, double>{
        if (r.left > 1) 'left': local.dx,
        if (r.right < size.width - 1) 'right': r.width - local.dx,
        if (r.top > 1) 'top': local.dy,
        if (r.bottom < size.height - 1) 'bottom': r.height - local.dy,
      };
      String? edge;
      for (final e in distances.entries) {
        if (e.value <= 12 && (edge == null || e.value < distances[edge]!)) {
          edge = e.key;
        }
      }
      if (edge != null) return _Drag(i, r, point, side: edge);
    }
    if (cell['id'] == null) return null;
    final move = _binding(c, 2) == 'Move';
    if (custom == 0 || cell['footprint'] == null) {
      return move ? _Drag(i, r, point) : null;
    }
    final hit = math.min(26, math.min(r.width, r.height) * .32);
    final corner =
        _binding(c, 9) == 'Resize' &&
        math.min(local.dx, r.width - local.dx) <= hit &&
        math.min(local.dy, r.height - local.dy) <= hit;
    if (!corner && !move) return null;
    final drag = _Drag(
      i,
      r,
      point,
      n: custom == 3 ? 3 : 4,
      square: custom == 5,
      source: (cell['footprint'] as List).cast<int>(),
      corner: corner ? (local.dx > r.width / 2, local.dy > r.height / 2) : null,
    );
    drag.update(c, Offset.zero, size);
    return drag;
  }

  void update(MobileController c, Offset offset, Size size) {
    delta = offset;
    final cursor = point + offset;
    valid = (Offset.zero & size).contains(cursor);
    if (side != null) return;
    swap = null;
    target = null;
    if (n == 0) {
      for (final other in c.cells) {
        final r = _rect(other['rect'], size);
        if (r.contains(cursor)) {
          target = r;
          swap = other['slot'];
          break;
        }
      }
      return;
    }
    final bw = square
        ? math.min(size.width, (size.height - 24) * 16 / 9 + 24)
        : size.width;
    final bh = square
        ? math.min(size.height, (size.width - 24) * 9 / 16 + 24)
        : size.height;
    board = Rect.fromCenter(
      center: size.center(Offset.zero),
      width: bw,
      height: bh,
    );
    final dx = (offset.dx * n / bw).round(), dy = (offset.dy * n / bh).round();
    var [x, y, w, h] = source!;
    if (corner != null) {
      final (right, bottom) = corner!;
      final dw = right ? dx : -dx, dh = bottom ? dy : -dy;
      final mw = right ? n - x : x + w, mh = bottom ? n - y : y + h;
      final span = (w + (dw.abs() > dh.abs() ? dw : dh))
          .clamp(1, math.min(mw, mh))
          .toInt();
      final nw = square ? span : (w + dw).clamp(1, mw),
          nh = square ? span : (h + dh).clamp(1, mh);
      if (!right) x += w - nw;
      if (!bottom) y += h - nh;
      w = nw;
      h = nh;
    } else {
      x = (x + dx).clamp(0, n - w);
      y = (y + dy).clamp(0, n - h);
    }
    area = [x, y, w, h];
    target = Rect.fromLTWH(
      board.left + x * bw / n,
      board.top + y * bh / n,
      w * bw / n,
      h * bh / n,
    );
    for (final other in c.cells) {
      if (other['slot'] == slot ||
          other['id'] == null ||
          other['footprint'] == null) {
        continue;
      }
      final a = other['footprint'] as List;
      if (x < a[0] + a[2] && a[0] < x + w && y < a[1] + a[3] && a[1] < y + h) {
        if (corner == null && listEquals(a, area)) {
          swap = other['slot'];
        } else {
          valid = false;
          break;
        }
      }
    }
  }

  void commit(MobileController c, Size size) {
    if (side != null) {
      if (delta == Offset.zero) return;
      c.send('divider', {
        'slot': slot,
        'x': point.dx / size.width,
        'y': point.dy / size.height,
        'dx': delta.dx / size.width,
        'dy': delta.dy / size.height,
      });
    } else if (valid && swap != null && swap != slot) {
      c.send('swap', {'slot': slot, 'to': swap});
    } else if (valid && n > 0 && !listEquals(source, area)) {
      c.send('snap', {'slot': slot, 'area': area});
    }
  }

  Widget guide(Size size) {
    if (side != null) {
      final r = origin.deflate(3);
      final vertical = side == 'left' || side == 'right';
      final dx = vertical ? delta.dx : 0.0, dy = vertical ? 0.0 : delta.dy;
      final outline = Rect.fromLTRB(
        side == 'left' ? (r.left + dx).clamp(0.0, r.right - 20) : r.left,
        side == 'top' ? (r.top + dy).clamp(0.0, r.bottom - 20) : r.top,
        side == 'right'
            ? (r.right + dx).clamp(r.left + 20, size.width)
            : r.right,
        side == 'bottom'
            ? (r.bottom + dy).clamp(r.top + 20, size.height)
            : r.bottom,
      );
      final clip = Rect.fromLTWH(
        side == 'right' ? outline.width - 10 : 0,
        side == 'bottom' ? outline.height - 10 : 0,
        vertical ? 10 : outline.width,
        vertical ? outline.height : 10,
      );
      return Stack(
        children: [
          Positioned.fromRect(
            rect: outline,
            child: ClipRect(
              clipper: _EdgeClip(clip),
              child: DecoratedBox(
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(10),
                  border: Border.all(color: _edge, width: 3),
                ),
              ),
            ),
          ),
        ],
      );
    }
    final tint = valid ? _edge : const Color(0xfffb7299);
    return Stack(
      children: [
        if (n > 0)
          for (int j = 0; j < n * n; j++)
            Positioned.fromRect(
              rect: Rect.fromLTWH(
                board.left + j % n * board.width / n,
                board.top + j ~/ n * board.height / n,
                board.width / n,
                board.height / n,
              ).deflate(3),
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: const Color(0x40080b12),
                  borderRadius: BorderRadius.circular(6),
                  border: Border.all(color: Colors.white38),
                ),
              ),
            ),
        if (target != null)
          Positioned.fromRect(
            rect: target!.deflate(3),
            child: Container(
              alignment: Alignment.center,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(8),
                color: tint.withAlpha(65),
                border: Border.all(color: tint, width: 3),
              ),
              child: _plate(
                Padding(
                  padding: const EdgeInsets.all(6),
                  child: _text(
                    !valid
                        ? '无法放置'
                        : swap != null
                        ? '交换'
                        : corner == null
                        ? '移动'
                        : '${area![2]} × ${area![3]}',
                    color: Colors.white,
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

class _EdgeClip extends CustomClipper<Rect> {
  _EdgeClip(this.rect);
  final Rect rect;
  @override
  Rect getClip(Size size) => rect;
  @override
  bool shouldReclip(_EdgeClip oldClipper) => rect != oldClipper.rect;
}
