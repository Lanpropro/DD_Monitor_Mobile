part of 'wall.dart';

Future<void> showMixer(BuildContext context, MobileController c) =>
    _panel(context, c, () => _Mixer(c));

class _Mixer extends StatelessWidget {
  const _Mixer(this.c);
  final MobileController c;
  Json get audio => c.state['audio'];
  @override
  Widget build(BuildContext context) {
    final t = _Palette(context);
    final tracks = c.cells.where((e) => e['id'] != null).toList();
    tracks.sort(
      (a, b) => a['slot'] == c.selected
          ? -1
          : b['slot'] == c.selected
          ? 1
          : (a['slot'] as int).compareTo(b['slot']),
    );
    Widget toggle(String label, bool value, String op) => Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        _text(label),
        const SizedBox(width: 4),
        Switch(value: value, onChanged: (_) => c.send(op)),
      ],
    );
    final silent = audio['silent'] == true;
    final page = switch (audio['page']) {
      'AudioOnly' => '仅保留声音',
      'Pause' => '暂停',
      _ => '继续播放',
    };
    return SizedBox(
      width: 704,
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: LayoutBuilder(
          builder: (context, box) {
            final compact = box.maxWidth < 540;
            return Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Row(
                  children: [
                    Icon(Icons.tune_rounded, color: t.accent, size: 22),
                    const SizedBox(width: 8),
                    _text('混音', size: 18, bold: true),
                    const SizedBox(width: 8),
                    Expanded(
                      child: _text(
                        silent
                            ? '全部静音'
                            : c.fullscreen
                            ? '仅当前画面'
                            : audio['solo'] == null
                            ? '直播墙'
                            : '临时独听',
                        size: 13,
                        color: t.muted,
                      ),
                    ),
                    IconButton(
                      tooltip: silent ? '恢复声音' : '全部静音',
                      onPressed: () => c.send('silent'),
                      icon: _icon(
                        silent ? 'volume-x' : 'volume-2',
                        21,
                        silent ? t.accent : t.text,
                      ),
                    ),
                    IconButton(
                      tooltip: '关闭混音',
                      onPressed: () => Navigator.pop(context),
                      icon: const Icon(Icons.close),
                    ),
                  ],
                ),
                SizedBox(
                  width: double.infinity,
                  child: Wrap(
                    alignment: WrapAlignment.spaceBetween,
                    crossAxisAlignment: WrapCrossAlignment.center,
                    children: [
                      toggle('独占声音', audio['exclusive'] == true, 'exclusive'),
                      toggle('声音跟随画面', audio['follow'] == true, 'followAudio'),
                      TextButton.icon(
                        onPressed: () => c.send('pageAudio'),
                        icon: const Icon(Icons.swap_horiz),
                        label: Text('切页  $page'),
                      ),
                    ],
                  ),
                ),
                Flexible(
                  child: SingleChildScrollView(
                    child: Column(
                      children: [
                        if (tracks.isEmpty)
                          const Padding(
                            padding: EdgeInsets.all(24),
                            child: Text('直播墙暂无房间'),
                          ),
                        for (final cell in tracks) _track(cell, t, compact),
                      ],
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

  Widget _track(Json cell, _Palette t, bool compact) {
    final i = cell['slot'] as int;
    final level = cell['volume'] as int;
    final solo = audio['solo'] == i;
    final enabled = audio['solo'] == null ? cell['muted'] != true : solo;
    void action(String op) => c.send(op, {'slot': i});
    void volume(int v) =>
        c.send('volume', {'slot': i, 'value': v.clamp(0, 100)});
    final channel = switch (cell['channel']) {
      'left' => '左声道',
      'right' => '右声道',
      _ => '双声道',
    };
    final info = Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _text(cell['name'] ?? '', bold: true),
        _text(
          '第 ${i + 1} 格${cell['paused'] == true
              ? ' · 已暂停'
              : solo
              ? ' · 独听'
              : i == c.selected
              ? ' · 当前'
              : ''}',
          color: t.muted,
          size: 12,
        ),
      ],
    );
    final actions = [
      IconButton(
        tooltip: enabled ? '本路静音' : '开启本路声音',
        onPressed: () => action('mute'),
        icon: _icon(
          enabled ? 'volume-2' : 'volume-x',
          19,
          enabled ? t.accent : t.muted,
        ),
      ),
      IconButton(
        tooltip: solo ? '退出独听' : '临时独听',
        onPressed: () => action('solo'),
        icon: Icon(
          Icons.headphones,
          color: solo ? t.accent : t.muted,
          size: 20,
        ),
      ),
      TextButton(onPressed: () => action('channel'), child: Text(channel)),
    ];
    final volumeRow = Row(
      children: [
        IconButton(
          icon: const Icon(Icons.remove, size: 18),
          tooltip: '降低音量',
          onPressed: () => volume(level - 10),
        ),
        Expanded(
          child: Slider(
            value: level.toDouble(),
            max: 100,
            onChanged: (v) => volume(v.round()),
          ),
        ),
        SizedBox(width: 34, child: Text('$level', textAlign: TextAlign.center)),
        IconButton(
          icon: const Icon(Icons.add, size: 18),
          tooltip: '提高音量',
          onPressed: () => volume(level + 10),
        ),
      ],
    );
    return Container(
      margin: const EdgeInsets.symmetric(vertical: 3),
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 5),
      decoration: BoxDecoration(
        color: t.card,
        borderRadius: BorderRadius.circular(10),
      ),
      child: compact
          ? Column(
              children: [
                Row(
                  children: [
                    Expanded(child: info),
                    ...actions,
                  ],
                ),
                volumeRow,
              ],
            )
          : Row(
              children: [
                SizedBox(width: 142, child: info),
                Expanded(child: volumeRow),
                ...actions,
              ],
            ),
    );
  }
}
