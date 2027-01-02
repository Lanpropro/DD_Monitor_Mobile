part of 'pages.dart';

const _settings = [
  ('账号与隐私', Icons.person_outline),
  ('数据与同步', Icons.sync),
  ('播放与画质', Icons.play_circle_outline),
  ('直播墙与布局', Icons.grid_view),
  ('声音与弹幕', Icons.volume_up_outlined),
  ('关注与监控', Icons.favorite_outline),
  ('外观与导航', Icons.palette_outlined),
  ('手势与触觉', Icons.touch_app_outlined),
  ('更新与诊断', Icons.monitor_heart_outlined),
];

Widget _choice(
  BuildContext context,
  MobileController c,
  String name,
  dynamic value,
  Map<dynamic, String> options,
  ValueChanged<dynamic> apply,
) {
  return _line(
    name,
    () => _dialog<void>(
      context,
      c,
      name,
      (ctx) => ListView(
        shrinkWrap: true,
        children: [
          for (final (key, label) in options.entries.map(
            (e) => (e.key, e.value),
          ))
            ListTile(
              title: Text(label),
              selected: key == value,
              trailing: key == value ? const Icon(Icons.check) : null,
              onTap: () {
                Navigator.pop(ctx);
                if (value != key) apply(key);
              },
            ),
        ],
      ),
    ),
    value: options[value] ?? value.toString(),
  );
}

List<Widget> _settingsBody(
  BuildContext context,
  MobileController c,
  int? detail,
  ValueChanged<int> go,
  ValueChanged<int> open,
) {
  final prefs = c.prefs;
  final audio = c.state['audio'] as Json;
  final policy = c.state['policy'] as Json;
  final settings = c.catalog['settings'] as Json;
  Widget toggle(String title, String key) =>
      _switch(title, prefs[key], () => c.pref(key, !prefs[key]));
  Widget follow() =>
      _switch('声音跟随画面', audio['follow'], () => c.send('followAudio'));
  return switch (detail) {
    0 => [
      ..._account(context, c),
      _line(
        '观看历史',
        () => open(1),
        value: c.catalog['history']['paused'] ? '已暂停' : '查看与清理',
      ),
    ],
    1 => _transfer(context, c),
    2 => [
      _group(context, [
        _line(
          '设备策略',
          () => c.send('policyMode'),
          value: const {
            'Quality': '画质优先',
            'Balanced': '均衡',
            'Smooth': '流畅优先',
            'Data': '节省流量',
            'Custom': '自定义',
          }[policy['mode']],
        ),
        if (policy['mode'] == 'Custom')
          _line(
            '小画面降档起点',
            () => c.send('limit'),
            value: '${policy['limit']} 路',
          ),
        _note('设备策略只影响新上墙的自动画质，主播和组合指定的档位优先。'),
      ]),
      _playSettings(
        context,
        c,
        settings['play'],
        (play) => c.send('settings', {
          'value': {...settings, 'play': play},
        }),
        global: true,
      ),
      _group(context, [
        _line(
          '全屏时其他画面',
          () => c.send('secondary'),
          value: const {
            'Keep': '继续播放',
            'Lower': '临时降档',
            'Pause': '暂停',
            'Stop': '释放后重连',
          }[policy['secondary']],
        ),
        _line(
          '切换到其他页面',
          () => c.send('pageAudio'),
          value: const {
            'Keep': '继续播放',
            'AudioOnly': '仅保留声音',
            'Pause': '暂停',
          }[audio['page']],
        ),
        if (c.androidNative) toggle('最小化时自动画中画', 'auto_picture'),
      ]),
    ],
    3 => [
      _group(context, [
        _switch('锁定当前方向', c.state['locked'], () => c.send('locked')),
        _line(
          '旋转后保留超出画面',
          () => c.send('grace'),
          value: '${c.state['grace']} 秒',
        ),
        _line(
          '编辑布局',
          () => showLayouts(context, c),
          value: c.state['layoutName'],
        ),
        follow(),
        _note('旋转时暂存放不下的房间，超时关闭。手动缩小布局需要确认。'),
      ]),
    ],
    4 => [
      _group(context, [
        _line('弹幕样式和过滤', () => showChatSettings(context, c)),
        _line('混音面板', () => showMixer(context, c), value: '音量、静音与声道'),
        _switch('独占声音', audio['exclusive'], () => c.send('exclusive')),
        follow(),
        _switch('全部静音', audio['silent'], () => c.send('silent')),
        _note('声音跟随画面决定换位时音量、静音和声道的归属。临时独听只在本次观看生效。'),
      ]),
    ],
    5 => [
      _section('关注卡片'),
      _displaySettings(context, c),
      ..._monitor(context, c),
    ],
    6 => [
      _group(context, [
        toggle('浅色外观', 'light'),
        _choice(context, c, '导航样式', c.state['dock'], const {
          0: '底部导航',
          1: '侧边抽屉',
          2: '顶部标签',
        }, (n) => c.send('dock', {'value': n})),
        toggle('导航显示文字', 'labels'),
        _line(
          '调整顺序',
          () => c.pref('reverse', !prefs['reverse']),
          value: prefs['reverse'] ? '关注 · 直播墙 · 我的' : '直播墙 · 关注 · 我的',
        ),
        _switch('闲置时收起控制条和导航', c.state['autoHide'], () => c.send('autoHide')),
        _choice(context, c, '收起时间', prefs['timeout'], const {
          5: '5 秒',
          10: '10 秒',
          15: '15 秒',
        }, (v) => c.pref('timeout', v)),
      ]),
    ],
    7 => [
      _group(context, [
        _line('手势绑定', () => _gestures(context, c), value: '多画面与全屏'),
        toggle('减少动效', 'reduced'),
      ]),
    ],
    8 => _diagnostics(context, c),
    _ => [
      for (final (title, start, end) in [
        ('账号与数据', 0, 2),
        ('观看体验', 2, 6),
        ('外观与维护', 6, 9),
      ]) ...[
        _section(title),
        _group(context, [
          for (int i = start; i < end; i++)
            _line(_settings[i].$1, () => go(i), icon: _settings[i].$2),
        ]),
      ],
    ],
  };
}

Widget _displaySettings(BuildContext context, MobileController c) {
  final cat = c.catalog;
  Widget switchField(String title, String key, {bool reverse = false}) =>
      _switch(title, cat[key] != reverse, () => c.display(key, !cat[key]));
  return _group(context, [
    _choice(context, c, '封面列数', cat['columns'], const {
      0: '自动',
      3: '3',
      4: '4',
      5: '5',
      6: '6',
    }, (v) => c.display('columns', v)),
    switchField('主播头像', 'hide_avatar', reverse: true),
    switchField('直播标题', 'details'),
    switchField('房间号', 'show_identity'),
    switchField('平台图标', 'hide_platform', reverse: true),
  ]);
}

Widget _playSettings(
  BuildContext context,
  MobileController c,
  Json play,
  ValueChanged<Json> change, {
  bool global = false,
}) {
  Widget option(String name, String key, Map<dynamic, String> values) =>
      _choice(context, c, name, play[key], {
        null: global ? '自动' : '继承全局',
        ...values,
      }, (v) => change({...play, key: v}));
  return _group(context, [
    option('首选画质', 'quality', {
      150: '高清',
      250: '超清',
      400: '蓝光',
      10000: '原画',
      15000: '2K',
    }),
    option('音量', 'volume', {for (int i = 0; i <= 100; i += 10) i: '$i%'}),
    option('静音', 'muted', {true: '开启', false: '关闭'}),
    option('声道', 'channel', {'stereo': '双声道', 'left': '左声道', 'right': '右声道'}),
    option('滚动弹幕', 'comments', {true: '开启', false: '关闭'}),
    option('视频比例', 'fit', {
      'Contain': '完整画面',
      'Cover': '铺满裁切',
      'Stretch': '拉伸',
    }),
    _line(global ? '恢复默认播放偏好' : '全部继承全局', () => change({})),
  ]);
}

Future<void> _ruleDialog(
  BuildContext context,
  MobileController c,
  Json room,
) async {
  await _dialog<void>(context, c, room['name'], (ctx) {
    final index = _indexOf(c, room);
    if (index < 0) return const SizedBox.shrink();
    final rule = c.entries[index]['rule'] as Json;
    void set(String key, dynamic v) => c.send('rule', {
      'index': index,
      'value': {...rule, key: v},
    });
    return ListView(
      shrinkWrap: true,
      children: [
        _switch('开播提醒', rule['start'], () => set('start', !rule['start'])),
        _switch('下播提醒', rule['end'], () => set('end', !rule['end'])),
        _section('播放偏好'),
        _playSettings(ctx, c, rule['play'], (play) => set('play', play)),
      ],
    );
  });
}

List<Widget> _monitor(BuildContext context, MobileController c) {
  final settings = c.catalog['settings'] as Json;
  void set(String key, dynamic value) => c.send('settings', {
    'value': {...settings, key: value},
  });
  Widget time(String name, String key) => _choice(
    context,
    c,
    name,
    settings[key],
    {for (var i = 0; i < 24; i++) i: '${i.toString().padLeft(2, '0')}:00'},
    (v) => set(key, v),
  );
  return [
    _group(context, [
      _switch(
        '免打扰时段',
        settings['quiet'],
        () => set('quiet', !settings['quiet']),
      ),
      if (settings['quiet']) ...[time('开始时间', 'from'), time('结束时间', 'to')],
    ]),
    _MonitorList(c),
  ];
}

class _MonitorList extends StatefulWidget {
  const _MonitorList(this.c);
  final MobileController c;
  @override
  State<_MonitorList> createState() => _MonitorListState();
}

class _MonitorListState extends State<_MonitorList> {
  int scope = -2, filter = 0, page = 0;
  @override
  Widget build(BuildContext context) {
    final c = widget.c;
    if (scope >= c.groups.length) scope = -2;
    bool monitored(Json e) => e['rule']['start'] || e['rule']['end'];
    final visible = c.entries.where((e) {
      final room = e['room'] as Json;
      if (!_supported(room) ||
          (scope >= 0 && e['folder'] != scope) ||
          (scope == -1 && !e['special'])) {
        return false;
      }
      return switch (filter) {
        1 => monitored(e),
        2 => room['live'] == true,
        3 => room['live'] == false,
        4 => room['live'] == null,
        _ => true,
      };
    }).toList();
    final pages = math.max(1, (visible.length / 24).ceil());
    page = math.min(page, pages - 1);
    return _group(context, [
      _choice(
        context,
        c,
        '主播分组',
        scope,
        {
          -2: '全部关注',
          -1: '特别关注',
          for (final (i, name) in c.groups.indexed) i: name,
        },
        (v) => setState(() {
          scope = v;
          page = 0;
        }),
      ),
      _choice(
        context,
        c,
        '筛选',
        filter,
        {0: '全部状态', 1: '已监控', 2: '直播中', 3: '未开播', 4: '待核实'},
        (v) => setState(() {
          filter = v;
          page = 0;
        }),
      ),
      _line('刷新开播状态', c.refreshRooms, value: '共 ${visible.length} 位主播'),
      for (final e in visible.skip(page * 24).take(24))
        ListTile(
          leading: _avatar(c, e['room']),
          title: Text(
            e['room']['name'],
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
          subtitle: Text(
            [
              _status(e['room']),
              if (e['rule']['start']) '开播提醒',
              if (e['rule']['end']) '下播提醒',
            ].join(' · '),
          ),
          trailing: Icon(
            monitored(e)
                ? Icons.notifications_active_outlined
                : Icons.notifications_none,
            size: 20,
          ),
          onTap: () => _ruleDialog(context, c, e['room']),
        ),
      if (pages > 1)
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            IconButton(
              onPressed: page > 0 ? () => setState(() => page--) : null,
              icon: const Icon(Icons.chevron_left),
            ),
            Text('${page + 1} / $pages'),
            IconButton(
              onPressed: page + 1 < pages ? () => setState(() => page++) : null,
              icon: const Icon(Icons.chevron_right),
            ),
          ],
        ),
    ]);
  }
}

const _triggers = [
  '轻触画面',
  '双击画面',
  '长按画面',
  '左半屏上下滑',
  '右半屏上下滑',
  '双指缩放',
  '双指轻点',
  '长按声音',
  '长按弹幕',
  '长按相邻画面边缘',
];
const _actions = {
  'Off': '不绑定',
  'Controls': '显示或隐藏控件',
  'Fullscreen': '切换全屏',
  'Move': '拖动换位',
  'Brightness': '观看亮度',
  'Volume': '本路音量',
  'Zoom': '缩放与裁切',
  'Mute': '静音切换',
  'Solo': '临时独听',
  'Mixer': '混音面板',
  'Comments': '弹幕设置',
  'Resize': '调整比例',
  'Pause': '暂停或播放',
};

List<String> _options(int i, bool full) => switch (i) {
  0 => ['Controls', 'Pause', 'Fullscreen', 'Mute', 'Solo'],
  2 when !full => ['Move', 'Solo', 'Pause', 'Mute', 'Mixer', 'Off'],
  3 || 4 => ['Brightness', 'Volume', 'Off'],
  5 => ['Zoom', 'Off'],
  7 => ['Volume', 'Mixer', 'Comments', 'Solo', 'Mute', 'Off'],
  8 => ['Mixer', 'Comments', 'Solo', 'Mute', 'Off'],
  9 => [if (!full) 'Resize', 'Off'],
  _ => ['Fullscreen', 'Controls', 'Pause', 'Mute', 'Solo', 'Mixer', 'Off'],
};

Future<void> _gestures(BuildContext context, MobileController c) async {
  bool full = c.fullscreen;
  await _dialog<void>(
    context,
    c,
    '手势绑定',
    (ctx) => StatefulBuilder(
      builder: (ctx, update) {
        final bindings = c.state['bindings'][full ? 1 : 0] as List;
        return ListView(
          shrinkWrap: true,
          children: [
            Center(
              child: SegmentedButton<bool>(
                segments: const [
                  ButtonSegment(value: false, label: Text('多画面')),
                  ButtonSegment(value: true, label: Text('全屏')),
                ],
                selected: {full},
                onSelectionChanged: (m) => update(() => full = m.single),
              ),
            ),
            for (final (i, title) in _triggers.indexed)
              if (i != 9 || !full)
                _choice(
                  ctx,
                  c,
                  title,
                  bindings[i],
                  {for (final key in _options(i, full)) key: _actions[key]!},
                  (value) async {
                    if (await _confirm(
                      ctx,
                      '更改手势',
                      '将「$title」改为「${_actions[value]}」？',
                    )) {
                      c.send('gesture', {
                        'full': full,
                        'index': i,
                        'value': value,
                      });
                    }
                  },
                ),
            _line('恢复本页默认手势', () async {
              if (await _confirm(
                ctx,
                '恢复默认手势',
                '恢复${full ? '全屏' : '多画面'}的所有默认绑定？',
              )) {
                c.send('resetGesture', {'full': full});
              }
            }, icon: Icons.restore),
          ],
        );
      },
    ),
  );
}

List<Widget> _diagnostics(BuildContext context, MobileController c) {
  final raw = c.state['diagnostics'] as String?;
  final info = [
    _section('DD Monitor'),
    _note(
      '${c.offline ? '离线预览' : defaultTargetPlatform.name} · ${c.state['layoutName']}\n使用中 · ${c.cells.where((v) => v['id'] != null).length} / ${c.cells.length} 路',
    ),
    if (c.error != null) _note(c.error!),
  ];
  if (!c.androidNative) return [...info, _note('本机播放诊断目前仅支持 Android 真机。')];
  Json report = const {'active': false, 'count': 0};
  if (raw != null && raw.isNotEmpty) {
    try {
      final data = jsonDecode(raw);
      if (data is! Json || data['active'] is! bool || data['count'] is! int) {
        throw const FormatException();
      }
      report = data;
    } on FormatException {
      return [...info, _note('暂时无法读取诊断状态，请等待设备更新。')];
    }
  }
  final active = report['active'] as bool;
  final count = report['count'] as int;
  final message = report['message'];
  final samples = report['samples'];
  return [
    ...info,
    if (message is String && message.isNotEmpty) _note(message),
    if (active) ...[
      _group(context, [
        _line(
          '标记当前时间',
          () => c.command('diagnostic:mark'),
          value: '已记录 $count 条',
          icon: Icons.flag_outlined,
        ),
        _line(
          '停止采样',
          () => c.command('diagnostic:stop'),
          value: '保留本次记录',
          icon: Icons.stop_circle_outlined,
        ),
      ]),
      if (samples is List && samples.isNotEmpty) ...[
        _section('画面采样'),
        _group(context, [
          for (final sample in samples.whereType<Json>())
            if (sample['slot'] is int) _sampleRow(sample),
        ]),
      ],
    ] else if (count > 0)
      _group(context, [
        _line(
          '预览诊断记录',
          () => c.command('diagnostic:preview'),
          value: '$count 条 · 可另存为文件',
          icon: Icons.description_outlined,
        ),
        _line('清除本次记录', () async {
          if (await _confirm(
                context,
                '清除本次记录',
                '从内存中移除本次采样的 $count 条记录？',
                action: '清除',
              ) &&
              context.mounted &&
              c.state['diagnostics'] == raw) {
            c.command('diagnostic:clear');
          }
        }, icon: Icons.delete_outline),
      ])
    else ...[
      _group(context, [
        _line(
          '开始诊断',
          () => c.command('diagnostic:begin'),
          value: '仅在本机采样',
          icon: Icons.monitor_heart_outlined,
        ),
      ]),
      _note('记录播放阶段、格位和系统状态。不会记录房间号、账号和弹幕。最多保留最近 2048 条。停止后可预览和另存文件，退出进程后清空。'),
    ],
  ];
}

Widget _sampleRow(Json sample) {
  final decoder = const {1: '软件', 2: '模拟器', 3: '平台'}[sample['decoder']] ?? '未知';
  final stats = [
    if (sample['fps'] case int fps when fps >= 0)
      '$fps fps · 丢 ${sample['dropped'] ?? 0} 帧',
    if (sample['width'] case int width when width > 0)
      '$width×${sample['height']} · $decoder',
    if (sample['buffer'] case int buffer) '缓冲 $buffer ms',
    if (sample['lookup'] case int lookup when lookup > 0) '取流 $lookup ms',
  ];
  return ListTile(
    title: Text('第 ${sample['slot']} 格'),
    subtitle: Text(stats.isEmpty ? '等待画面数据' : stats.join('  ')),
  );
}
