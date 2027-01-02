import 'package:ddmonitor/mobile/controller.dart';
import 'package:ddmonitor/mobile/wall/wall.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

class _Controller extends ChangeNotifier implements MobileController {
  @override
  bool fullscreen = false;
  @override
  bool visible = true;
  @override
  int? selected = 0;
  @override
  int? volumeFocus;
  @override
  bool offline = true;
  @override
  String? get error => null;
  @override
  final Json state = {
    'preset': 2,
    'catalog': <String, dynamic>{
      'entries': <Json>[],
      'groups': ['默认分组'],
    },
    'prefs': <String, dynamic>{'reduced': true},
    'pickerFiltered': <int>[],
    'query': '',
    'custom': 0,
    'portrait': false,
    'layoutName': '左右两分',
    'lost': [],
    'layouts': [
      {
        'id': 2,
        'name': '左右两分',
        'rects': [
          [0, 0, .5, 1],
          [.5, 0, .5, 1],
        ],
        'group': 'normal',
      },
    ],
    'combos': [
      {
        'id': 2,
        'name': '日常',
        'layout': '四分',
        'rooms': ['主画面', null],
        'removed': ['待移出'],
        'fields': [true, true, true, true, true, true, false, false],
        'rects': [
          [0, 0, .5, 1],
          [.5, 0, .5, 1],
        ],
      },
    ],
    'audio': {
      'silent': false,
      'exclusive': true,
      'follow': true,
      'page': 'Keep',
    },
  };
  @override
  final List<Json> cells = [
    {
      'id': 55,
      'name': '测试主播',
      'slot': 0,
      'rect': [0, 0, .5, 1],
      'volume': 30,
      'state': 'frame',
      'qualityLabel': '超清',
      'paused': false,
      'muted': true,
      'comments': true,
      'choices': [],
    },
    {
      'id': null,
      'slot': 1,
      'rect': [.5, 0, .5, 1],
    },
  ];
  final events = <(String, Json)>[];
  double? light;
  @override
  void brightness(double value) {
    light = value;
  }

  @override
  void send(String op, [Json args = const {}]) {
    events.add((op, args));
    if (op == 'volume') cells[0]['volume'] = args['value'];
    if (op == 'fullscreen') fullscreen = !fullscreen;
    if (op == 'silent') (state['audio'] as Json)['silent'] = true;
    notifyListeners();
  }

  int holds = 0;
  @override
  void holdControls(bool hold) => holds += hold ? 1 : -1;
  @override
  void wake() {
    visible = true;
    notifyListeners();
  }

  @override
  void hide() {
    visible = false;
    notifyListeners();
  }

  @override
  void focusVolume(int? slot) {
    volumeFocus = slot;
    notifyListeners();
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

void main() {
  late _Controller c;
  setUp(() {
    c = _Controller();
  });
  Future<BuildContext> mount(
    WidgetTester tester, {
    double bottomInset = 0,
    VoidCallback? onRevealDock,
  }) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: ThemeData.dark(),
        home: Scaffold(
          body: ListenableBuilder(
            listenable: c,
            builder: (_, _) => LiveWall(
              controller: c,
              bottomInset: bottomInset,
              onRevealDock: onRevealDock,
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    return tester.element(find.byType(LiveWall));
  }

  testWidgets('右缘左滑未选中用首个空位，非边缘、短滑、垂直滑动和双指不打开选台', (tester) async {
    c.selected = null;
    await mount(tester);
    const edge = Offset(795, 300);
    const left = Offset(-90, 0);
    await tester.dragFrom(const Offset(750, 300), left);
    await tester.dragFrom(edge, const Offset(-35, 0));
    await tester.dragFrom(edge, const Offset(-55, 100));
    final first = await tester.startGesture(edge);
    final second = await tester.startGesture(const Offset(740, 400));
    await first.moveBy(left);
    await second.moveBy(left);
    await first.up();
    await second.up();
    await tester.pumpAndSettle();
    expect(find.text('只看直播中'), findsNothing);
    await tester.dragFrom(edge, left);
    await tester.pumpAndSettle();
    expect(find.text('添加直播间 · 第 2 格'), findsOneWidget);
    expect(c.events, isEmpty);
  });

  testWidgets('底边上滑避开系统区域和音量手势，短滑、取消、双指和长按不唤出 Dock', (tester) async {
    c.visible = false;
    tester.view.systemGestureInsets = FakeViewPadding(
      bottom: 24 * tester.view.devicePixelRatio,
    );
    addTearDown(tester.view.resetSystemGestureInsets);
    var reveals = 0;
    await mount(tester, onRevealDock: () => reveals++);
    const edge = Offset(200, 558);
    const up = Offset(2, -90);
    await tester.dragFrom(edge, const Offset(0, -32));
    final cancelled = await tester.startGesture(edge);
    await cancelled.moveBy(up);
    await cancelled.cancel();
    final first = await tester.startGesture(edge);
    final second = await tester.startGesture(const Offset(180, 559));
    await first.moveBy(up);
    await second.moveBy(up);
    await first.up();
    await second.up();
    expect(reveals, 0);
    expect(c.cells.first['volume'], 30);
    await tester.dragFrom(edge, up);
    expect(reveals, 1);
    expect(c.cells.first['volume'], 30);
    await tester.dragFrom(const Offset(200, 460), up);
    expect(reveals, 1);
    expect(c.cells.first['volume'], greaterThan(30));
    final hold = await tester.startGesture(edge);
    await tester.pump(const Duration(milliseconds: 510));
    await hold.moveBy(up);
    await hold.up();
    expect(reveals, 1);
    await tester.pump(const Duration(seconds: 2));
  });

  testWidgets('右下角按方向区分关注抽屉和 Dock', (tester) async {
    var reveals = 0;
    await mount(tester, onRevealDock: () => reveals++);
    const corner = Offset(796, 597);
    await tester.dragFrom(corner, const Offset(-2, -120));
    await tester.pumpAndSettle();
    expect(reveals, 1);
    expect(find.text('只看直播中'), findsNothing);
    await tester.dragFrom(corner, const Offset(-120, -2));
    await tester.pumpAndSettle();
    expect(reveals, 1);
    expect(find.text('只看直播中'), findsOneWidget);
  });

  testWidgets('底排小格更多按钮和等待替换按钮均避开浮动底栏', (tester) async {
    c.cells[0]['rect'] = [0, .83, .5, .17];
    await mount(tester, bottomInset: 56);
    expect(
      tester.getBottomRight(find.bySemanticsLabel('更多播放控制')).dy,
      lessThanOrEqualTo(544),
    );
    c.cells[0].addAll({
      'rect': [0, .5, .5, .5],
      'state': 'waiting',
      'hint': '等待开播',
    });
    c.wake();
    await tester.pumpAndSettle();
    expect(
      tester.getBottomRight(find.text('等待开播')).dy,
      lessThan(tester.getTopLeft(find.byType(FilledButton)).dy),
    );
    expect(
      tester.getBottomRight(find.byType(FilledButton)).dy,
      lessThan(tester.getTopLeft(find.bySemanticsLabel('全屏')).dy),
    );
    expect(
      tester.getBottomRight(find.bySemanticsLabel('全屏')).dy,
      lessThanOrEqualTo(544),
    );
  });

  testWidgets('全屏右缘竖滑仍调本路音量，左滑选当前画面', (tester) async {
    c.fullscreen = true;
    await mount(tester);
    await tester.dragFrom(const Offset(795, 320), const Offset(0, -100));
    await tester.pumpAndSettle();
    expect(c.cells[0]['volume'], greaterThan(30));
    expect(find.text('只看直播中'), findsNothing);
    await tester.dragFrom(const Offset(795, 320), const Offset(-100, 0));
    await tester.pumpAndSettle();
    expect(find.text('替换主播 · 第 1 格'), findsOneWidget);
    expect(c.fullscreen, isTrue);
  });

  testWidgets('空位、收起与唤醒，分隔边只在松手后提交', (tester) async {
    await mount(tester);
    expect(find.text('＋ 添加直播间'), findsOneWidget);
    expect(find.text('发送'), findsNothing);
    await tester.tapAt(const Offset(200, 320));
    await tester.pump(const Duration(milliseconds: 300));
    expect(c.visible, isFalse);
    await tester.tapAt(const Offset(200, 320));
    await tester.pump(const Duration(milliseconds: 300));
    expect(c.visible, isTrue);
    c.events.clear();
    final touch = await tester.startGesture(const Offset(394, 200));
    await tester.pump(const Duration(milliseconds: 530));
    await touch.moveBy(const Offset(80, 0));
    await tester.pump();
    expect(c.events, isEmpty);
    await touch.up();
    expect(c.events.single.$1, 'divider');
    expect(c.events.single.$2['dx'], closeTo(.1, .001));
  });

  testWidgets('全屏左右手势分开，单击静音与长按本路音量互斥', (tester) async {
    c.fullscreen = true;
    await mount(tester);
    await tester.tapAt(const Offset(80, 580));
    expect(c.events.single.$1, 'mute');
    await tester.longPressAt(const Offset(80, 580));
    await tester.pump();
    expect(c.volumeFocus, 0);
    expect(find.text('30%'), findsOneWidget);
    expect(c.events.length, 1);
    await tester.dragFrom(const Offset(150, 400), const Offset(0, -100));
    expect(c.light, greaterThan(.5));
    expect(c.volumeFocus, isNull);
    await tester.dragFrom(const Offset(650, 400), const Offset(0, -100));
    expect(c.events.last.$1, 'volume');
    expect(c.events.last.$2['slot'], 0);
    await tester.pump(const Duration(seconds: 2));
  });

  testWidgets('自定义网格、组合移出确认和混音均可在当前面板内操作', (tester) async {
    final context = await mount(tester);
    showLayouts(context, c);
    await tester.pumpAndSettle();
    expect(find.text('竖屏布局'), findsNothing);
    await tester.tap(find.text('自定义布局'));
    await tester.pumpAndSettle();
    expect(find.text('自定义九格'), findsOneWidget);
    expect(find.text('自定义十六格'), findsOneWidget);
    await tester.tap(find.text('等比十六格'));
    await tester.pumpAndSettle();
    expect(c.events.single.$1, 'custom');
    expect(c.events.single.$2, {'kind': 5});
    showCombinations(context, c);
    await tester.pumpAndSettle();
    await tester.tap(find.text('主画面'));
    await tester.pumpAndSettle();
    expect(find.text('应用后将移出 待移出'), findsOneWidget);
    expect(c.events.length, 1);
    await tester.tap(find.text('确认应用'));
    await tester.pumpAndSettle();
    expect(c.events.last.$1, 'comboApply');
    expect(c.events.last.$2['confirm'], isTrue);
    showMixer(context, c);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('全部静音'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('恢复声音'), findsOneWidget);
  });

  testWidgets('等比网格只能等比例缩放，取消不提交', (tester) async {
    c.state['custom'] = 5;
    c.cells[0]['rect'] = [0, .1, .25, .2];
    c.cells[0]['footprint'] = [0, 0, 1, 1];
    c.cells.removeLast();
    await mount(tester);
    for (final cancel in [true, false]) {
      final touch = await tester.startGesture(const Offset(192, 172));
      await tester.pump(const Duration(milliseconds: 520));
      await touch.moveBy(const Offset(190, 0));
      await tester.pump();
      expect(find.text('2 × 2'), findsOneWidget);
      if (cancel) {
        await touch.cancel();
      } else {
        await touch.up();
      }
      await tester.pump();
      expect(c.events.length, cancel ? 0 : 1);
    }
    expect(c.events.single.$1, 'snap');
    expect(c.events.single.$2['area'], [0, 0, 2, 2]);
  });

  testWidgets('手机竖屏组合覆盖要确认，修改弹幕过滤不会丢失原样式', (tester) async {
    await tester.binding.setSurfaceSize(const Size(340, 680));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    c.state['portrait'] = true;
    c.state['chat'] = {
      'scroll': {
        'font': 'sans',
        'size': 20,
        'opacity': 90,
        'density': 6,
        'area': 50,
        'seconds': 8,
      },
      'filter': {
        'words': '',
        'users': '',
        'highlights': '',
        'medal': 0,
        'level': 0,
      },
    };
    final context = await mount(tester);
    showCombinations(context, c);
    await tester.pumpAndSettle();
    await tester.tap(find.text('保存当前组合…'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), '日常');
    await tester.tap(find.text('保存'));
    await tester.pumpAndSettle();
    expect(c.events, isEmpty);
    await tester.tap(find.text('确认覆盖'));
    await tester.pumpAndSettle();
    expect(c.events.single.$1, 'comboSave');
    expect(c.events.single.$2['id'], 2);
    await tester.tap(find.byTooltip('关闭布局'));
    await tester.pumpAndSettle();
    showChatSettings(context, c);
    await tester.pumpAndSettle();
    await tester.tap(find.text('过滤'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextFormField).first, '测试词');
    await tester.tap(find.text('保存'));
    await tester.pumpAndSettle();
    expect(c.events.last.$1, 'chatSettings');
    expect(c.events.last.$2['value']['filter']['words'], '测试词');
    expect(c.events.last.$2['value']['scroll']['size'], 20);
  });
  testWidgets('顶部标签避开直播控制，全屏让出顶部空间', (tester) async {
    c.state['dock'] = 2;
    await mount(tester);
    expect(tester.getTopLeft(find.text('超清')).dy, greaterThan(52));
    c.send('fullscreen', {'slot': 0});
    await tester.pump();
    expect(tester.getTopLeft(find.text('超清')).dy, lessThan(52));
  });

  testWidgets('跨格同时长按只占用一次，松手与中途转屏均释放拖动', (tester) async {
    await mount(tester);
    final left = await tester.startGesture(const Offset(394, 180));
    final right = await tester.startGesture(const Offset(406, 260));
    await tester.pump(const Duration(milliseconds: 550));
    expect(c.holds, 1);
    await right.up();
    await left.cancel();
    await tester.pump();
    expect(c.holds, 0);
    expect(c.events, isEmpty);
    final touch = await tester.startGesture(const Offset(398, 180));
    await tester.pump(const Duration(milliseconds: 550));
    expect(c.holds, 1);
    c.state['preset'] = 3;
    c.wake();
    await tester.pumpAndSettle();
    expect(c.holds, 0);
    expect(find.text('超清'), findsOneWidget);
    await touch.up();
    expect(c.events, isEmpty);
    final detached = await tester.startGesture(const Offset(396, 180));
    await tester.pump(const Duration(milliseconds: 550));
    await tester.pumpWidget(const SizedBox());
    expect(c.holds, 0);
    await detached.up();
    expect(c.events, isEmpty);
  });

  testWidgets('本路滑条被取消或离开全屏后不会夺回音量目标', (tester) async {
    c.fullscreen = true;
    c.volumeFocus = 0;
    await mount(tester);
    final slider = await tester.startGesture(const Offset(410, 307));
    await slider.cancel();
    await tester.pump();
    expect(c.volumeFocus, isNull);
    c.focusVolume(0);
    await tester.pump();
    final old = await tester.startGesture(const Offset(410, 307));
    c.focusVolume(null);
    c.send('fullscreen', {'slot': 0});
    await tester.pump();
    c.events.clear();
    await old.moveBy(const Offset(16, 0));
    await old.up();
    expect(c.events, isEmpty);
    expect(c.volumeFocus, isNull);
    expect(c.holds, 0);
  });

  testWidgets('自定义拖角依据分割手势，关闭长按移位仍可改尺寸', (tester) async {
    c.state['custom'] = 3;
    c.state['bindings'] = [
      [
        'Controls',
        'Fullscreen',
        'Off',
        'Volume',
        'Volume',
        'Off',
        'Solo',
        'Volume',
        'Comments',
        'Resize',
      ],
      [],
    ];
    c.cells[0]['footprint'] = [0, 0, 1, 1];
    c.cells[0]['rect'] = [0, 0, 1 / 3, 1 / 3];
    c.cells.removeLast();
    await mount(tester);
    final touch = await tester.startGesture(const Offset(262, 192));
    await tester.pump(const Duration(milliseconds: 520));
    await touch.moveBy(const Offset(230, 0));
    await touch.up();
    await tester.pump();
    expect(c.events.single.$2['area'], [0, 0, 2, 1]);
    expect(c.holds, 0);
  });

  testWidgets('未开播的大格与紧凑格均可手动刷新，不自动发起重试', (tester) async {
    c.offline = false;
    c.cells[0].addAll({'state': 'waiting', 'hint': '尚未开播 · 等待中'});
    await mount(tester);
    await tester.pump(const Duration(seconds: 60));
    expect(c.events, isEmpty);
    expect(find.text('尚未开播 · 等待中'), findsOneWidget);
    await tester.tap(find.bySemanticsLabel('刷新直播'));
    expect(c.events.single.$1, 'refresh');
    expect(c.events.single.$2, {'slot': 0});
    c.cells[0]['rect'] = [0, 0, .25, .25];
    c.wake();
    await tester.pumpAndSettle();
    await tester.tap(find.bySemanticsLabel('更多播放控制'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('刷新'));
    await tester.pumpAndSettle();
    expect(c.events.length, 2);
    expect(c.events.last.$1, 'refresh');
    expect(c.holds, 0);
  });
}
