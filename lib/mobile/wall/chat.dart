part of 'wall.dart';

Future<void> showChatSettings(BuildContext context, MobileController c) =>
    _panel(context, c, () => _ChatSettings(c));

class _ChatSettings extends StatefulWidget {
  const _ChatSettings(this.c);
  final MobileController c;
  @override
  State<_ChatSettings> createState() => _ChatSettingsState();
}

class _ChatSettingsState extends State<_ChatSettings> {
  MobileController get c => widget.c;
  late final Json settings = {...c.state['chat'] as Json};
  late final Json style = {...settings['scroll'] as Json};
  late final Json filter = {...settings['filter'] as Json};
  bool filtering = false;
  String? error;

  void save() {
    c.send('chatSettings', {
      'value': {...settings, 'scroll': style, 'filter': filter},
    });
    if (c.error == null) {
      Navigator.pop(context);
    } else {
      setState(() => error = c.error);
    }
  }

  Widget _toggle(Json target, String key, String title) => SwitchListTile(
    contentPadding: EdgeInsets.zero,
    title: Text(title),
    value: target[key] == true,
    onChanged: (value) => setState(() => target[key] = value),
  );

  Widget _range(
    Json target,
    String key,
    String title,
    int low,
    int high, [
    String suffix = '',
  ]) {
    final value = target[key] as int;
    return Row(
      children: [
        SizedBox(width: 90, child: _text(title)),
        Expanded(
          child: Slider(
            min: low.toDouble(),
            max: high.toDouble(),
            divisions: high - low,
            value: value.toDouble(),
            onChanged: (v) => setState(() => target[key] = v.round()),
          ),
        ),
        SizedBox(
          width: 48,
          child: Text('$value$suffix', textAlign: TextAlign.end),
        ),
      ],
    );
  }

  List<Widget> _filter() => [
    _toggle(filter, 'dedup', '10 秒内重复消息只显示一次'),
    _toggle(filter, 'plain', '只显示文字消息'),
    for (final field in const {
      'words': '屏蔽关键词',
      'users': '屏蔽用户',
      'highlights': '高亮用户',
    }.entries)
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 6),
        child: TextFormField(
          key: ValueKey(field.key),
          initialValue: filter[field.key],
          decoration: InputDecoration(
            labelText: field.value,
            border: const OutlineInputBorder(),
            counterText: '',
          ),
          maxLength: 200,
          onChanged: (value) => filter[field.key] = value,
        ),
      ),
    _range(filter, 'level', '最低用户等级', 0, 60),
    _range(filter, 'medal', '最低粉丝牌等级', 0, 100),
  ];

  List<Widget> _style() => [
    ListTile(
      contentPadding: EdgeInsets.zero,
      title: const Text('字体'),
      trailing: DropdownButton<String>(
        value: style['font'],
        items: [
          for (final e in const {
            'sans': '系统',
            'serif': '衬线',
            'mono': '等宽',
          }.entries)
            DropdownMenuItem(value: e.key, child: Text(e.value)),
        ],
        onChanged: (v) => setState(() => style['font'] = v),
      ),
    ),
    _range(style, 'size', '字号', 12, 36),
    _range(style, 'opacity', '文字不透明度', 25, 100, '%'),
    _range(style, 'seconds', '滚动时长', 3, 60, '秒'),
    _range(style, 'density', '显示密度', 1, 12),
    _range(style, 'area', '画面显示区域', 20, 100, '%'),
    _toggle(style, 'bold', '文字加粗'),
    _toggle(style, 'outline', '文字描边'),
    _toggle(style, 'shadow', '文字阴影'),
    _toggle(style, 'scale', '跟随区域缩放'),
  ];

  @override
  Widget build(BuildContext context) => SizedBox(
    width: 480,
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxHeight: 620),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Row(
              children: [
                Expanded(child: _text('弹幕设置', size: 18, bold: true)),
                TextButton(
                  onPressed: () => Navigator.pop(context),
                  child: const Text('取消'),
                ),
                FilledButton(onPressed: save, child: const Text('保存')),
              ],
            ),
            if (error != null)
              Text(error!, style: const TextStyle(color: Colors.redAccent)),
            SegmentedButton<bool>(
              segments: const [
                ButtonSegment(value: false, label: Text('滚动样式')),
                ButtonSegment(value: true, label: Text('过滤')),
              ],
              selected: {filtering},
              onSelectionChanged: (v) => setState(() => filtering = v.single),
            ),
            Flexible(
              child: SingleChildScrollView(
                key: ValueKey(filtering),
                child: Column(children: filtering ? _filter() : _style()),
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
