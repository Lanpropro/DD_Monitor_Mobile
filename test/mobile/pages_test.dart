import 'package:ddmonitor/mobile/controller.dart';
import 'package:ddmonitor/mobile/pages/pages.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

// Keep page tests completely local, including room resolution and account data.
class _Preview extends ChangeNotifier implements MobileController {
  final changes = <(String, Json)>[];
  static Json entry(int id, bool live) => {
    'room': <String, dynamic>{
      'name': '主播$id',
      'platform': 'bilibili',
      'id': id,
      'alias': 0,
      'title': '直播间$id',
      'live': live,
      'uid': 1000 + id,
      'cover': '',
      'avatar': '',
    },
    'note': '',
    'folder': 0,
    'special': false,
    'pinned': false,
    'visits': 1,
    'rule': <String, dynamic>{
      'start': false,
      'end': false,
      'play': <String, dynamic>{},
    },
  };
  @override
  final Json state = {
    'catalog': <String, dynamic>{
      'entries': [entry(1, true), entry(2, false)],
      'groups': ['默认分组'],
      'folder_sort': <String, String>{},
      'group': 'All',
      'status': 'All',
      'platform': '',
      'columns': 0,
      'sort': 'Custom',
      'details': true,
      'hide_avatar': false,
      'hide_platform': false,
      'show_identity': false,
      'history': <String, dynamic>{'recent': <Json>[], 'paused': false},
      'settings': <String, dynamic>{
        'play': <String, dynamic>{},
        'quiet': false,
      },
      'picker_live': false,
    },
    'prefs': <String, dynamic>{
      'order': [0, 1, 2],
      'shown': [true, true, true],
      'limits': [12, 12, 16],
      'light': false,
      'labels': true,
      'reverse': false,
      'reduced': false,
      'auto_picture': false,
      'timeout': 5,
    },
    'audio': <String, dynamic>{
      'exclusive': true,
      'silent': true,
      'follow': false,
      'page': 'Keep',
    },
    'policy': <String, dynamic>{
      'mode': 'Balanced',
      'secondary': 'Keep',
      'limit': 4,
    },
    'bindings': [
      [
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
      ],
      [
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
      ],
    ],
    'filtered': [0, 1],
    'frequent': [0],
    'pickerFiltered': [0, 1],
    'combos': <Json>[],
    'query': '',
    'layoutName': '左右两分',
    'autoHide': true,
    'dock': 0,
    'locked': false,
    'grace': 30,
  };
  @override
  bool offline = true;
  final commands = <String>[];
  @override
  void command(String raw) => commands.add(raw);
  final accountActions = <String>[];
  @override
  void account(String action, [Json args = const {}]) =>
      accountActions.add(action);
  void report(String raw) {
    state['diagnostics'] = raw;
    notifyListeners();
  }

  @override
  bool get fullscreen => false;
  @override
  String? get error => null;
  @override
  final List<Json> cells = [
    {
      'slot': 0,
      'id': 1,
      'rect': [0, 0, .5, 1],
      'name': '主播1',
    },
    {
      'slot': 1,
      'id': null,
      'rect': [.5, 0, .5, 1],
    },
  ];
  @override
  void send(String op, [Json args = const {}]) {
    changes.add((op, args));
    if (op == 'search') {
      state['query'] = args['value'];
      state['filtered'] = args['value'] == '' ? [0, 1] : [1];
    }
    if (op == 'catalog') state['catalog'][args['key']] = args['value'];
    notifyListeners();
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

void main() {
  late _Preview c;
  setUp(() => c = _Preview());
  Future<void> render(
    WidgetTester tester,
    Widget Function() child, {
    Size? size,
  }) async {
    if (size != null) {
      await tester.binding.setSurfaceSize(size);
      addTearDown(() => tester.binding.setSurfaceSize(null));
    }
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: ListenableBuilder(listenable: c, builder: (_, _) => child()),
        ),
      ),
    );
  }

  testWidgets('原位搜索和批量放置只使用空位', (tester) async {
    await render(
      tester,
      () => FollowsPage(controller: c),
      size: const Size(380, 720),
    );
    await tester.enterText(find.byType(TextField), '2');
    await tester.pumpAndSettle();
    expect(find.text('主播1'), findsNothing);
    expect(find.text('主播2'), findsOneWidget);
    await tester.tap(find.byTooltip('多选'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('主播2'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('预览上墙'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('确认放置 1 路'));
    await tester.pumpAndSettle();
    expect(c.changes.last.$1, 'batch');
    expect(c.changes.last.$2['slots'], [1]);
    expect(c.changes.last.$2['rooms'].single['id'], 2);
  });
  testWidgets('选台排除在墙主播并恢复原搜索', (tester) async {
    c.state['query'] = '主播1';
    await render(
      tester,
      () => Builder(
        builder: (ctx) => TextButton(
          onPressed: () => showRoomPicker(ctx, c, 1),
          child: const Text('选台'),
        ),
      ),
    );
    await tester.tap(find.text('选台'));
    await tester.pumpAndSettle();
    expect(find.text('主播1'), findsNothing);
    await tester.tap(find.text('主播2'));
    await tester.pumpAndSettle();
    expect(c.state['query'], '主播1');
    expect(c.changes.last.$1, 'place');
    expect(c.changes.last.$2['slot'], 1);
    expect(c.changes.last.$2['confirm'], false);
  });
  testWidgets('取消替换保留原画面', (tester) async {
    await render(tester, () => FollowsPage(controller: c));
    await tester.tap(find.text('主播2'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('1 · 主播1'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('取消'));
    await tester.pumpAndSettle();
    expect(c.changes, isEmpty);
  });
  testWidgets('全屏左右手势可分别指定本路音量', (tester) async {
    await render(
      tester,
      () => MinePage(controller: c),
      size: const Size(1060, 820),
    );
    for (final title in ['设置', '手势与触觉', '手势绑定', '全屏', '左半屏上下滑', '本路音量', '确认']) {
      final target = find.text(title).last;
      await tester.ensureVisible(target);
      await tester.tap(target);
      await tester.pumpAndSettle();
    }
    expect(c.changes.single.$1, 'gesture');
    expect(c.changes.single.$2, {'full': true, 'index': 3, 'value': 'Volume'});
  });
  testWidgets('手机窄屏栏保留所有入口', (tester) async {
    await render(
      tester,
      () => MinePage(controller: c),
      size: const Size(360, 690),
    );
    for (final title in ['历史记录', '主播分组', '主播监控', '账号管理', '数据同步', '设置']) {
      await tester.tap(find.byTooltip(title));
      await tester.pumpAndSettle();
      expect(find.text(title), findsWidgets);
      expect(tester.takeException(), isNull);
    }
  });

  testWidgets('已保存组合在移除画面前要求确认', (tester) async {
    c.state['combos'] = <Json>[
      {
        'id': 7,
        'name': '组合一',
        'layout': '单画面',
        'rooms': ['主播2'],
        'removed': ['主播1'],
      },
    ];
    await render(
      tester,
      () => MinePage(controller: c),
      size: const Size(920, 730),
    );
    await tester.tap(find.text('组合一'));
    await tester.pumpAndSettle();
    expect(c.changes, isEmpty);
    await tester.tap(find.text('恢复'));
    await tester.pumpAndSettle();
    expect(c.changes.single.$1, 'comboApply');
    expect(c.changes.single.$2, {'id': 7, 'confirm': true});
  });
  testWidgets('小尺寸横屏可筛选和多选', (tester) async {
    await render(
      tester,
      () => FollowsPage(controller: c),
      size: const Size(580, 260),
    );
    await tester.tap(find.byTooltip('筛选'));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('多选'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('退出多选'), findsOneWidget);
    expect(find.text('已选 0 位'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  Future<void> tapTitle(WidgetTester tester, String title) async {
    final item = find.text(title).last;
    await tester.ensureVisible(item);
    await tester.tap(item);
    await tester.pumpAndSettle();
  }

  Future<void> diagnostics(WidgetTester tester) async {
    c.offline = false;
    await render(
      tester,
      () => MinePage(controller: c),
      size: const Size(1100, 840),
    );
    await tapTitle(tester, '设置');
    await tapTitle(tester, '更新与诊断');
  }

  testWidgets('Android 采样动作跟随原生状态，停止后预览或确认清除', (tester) async {
    await diagnostics(tester);
    await tapTitle(tester, '开始诊断');
    expect(c.commands, ['diagnostic:begin']);
    c.report(
      '{"active":true,"count":3,"message":"正在本机采样","samples":[{"slot":2,"fps":29,"dropped":1,"width":854,"height":480,"decoder":3,"lookup":220,"buffer":1450},{"slot":3,"fps":-1}]}',
    );
    await tester.pumpAndSettle();
    expect(find.text('开始诊断'), findsNothing);
    expect(find.text('预览诊断记录'), findsNothing);
    expect(find.text('第 2 格'), findsOneWidget);
    expect(find.textContaining('29 fps · 丢 1 帧'), findsOneWidget);
    expect(find.textContaining('854×480 · 平台'), findsOneWidget);
    expect(find.textContaining('取流 220 ms'), findsOneWidget);
    expect(find.textContaining('-1 fps'), findsNothing);
    await tapTitle(tester, '标记当前时间');
    await tapTitle(tester, '停止采样');
    c.report('{"active":false,"count":8,"message":"采样已停止"}');
    await tester.pumpAndSettle();
    expect(find.text('停止采样'), findsNothing);
    expect(find.text('第 2 格'), findsNothing);
    await tapTitle(tester, '预览诊断记录');
    await tapTitle(tester, '清除本次记录');
    await tapTitle(tester, '取消');
    expect(c.commands.last, 'diagnostic:preview');
    await tapTitle(tester, '清除本次记录');
    await tapTitle(tester, '清除');
    expect(c.commands, [
      'diagnostic:begin',
      'diagnostic:mark',
      'diagnostic:stop',
      'diagnostic:preview',
      'diagnostic:clear',
    ]);
    c.report('{"active":false,"count":0,"message":"已清除本次记录"}');
    await tester.pumpAndSettle();
    expect(find.text('开始诊断'), findsOneWidget);
    c.report('not-json');
    await tester.pumpAndSettle();
    expect(find.textContaining('无法读取诊断状态'), findsOneWidget);
    expect(find.text('not-json'), findsNothing);
  }, variant: TargetPlatformVariant.only(TargetPlatform.android));

  testWidgets(
    '其他平台不展示 Android 专属诊断、账号与数据动作',
    (tester) async {
      await diagnostics(tester);
      expect(find.text('开始诊断'), findsNothing);
      await tapTitle(tester, '账号管理');
      expect(find.text('登录 B 站'), findsNothing);
      await tapTitle(tester, '数据同步');
      expect(find.text('导入关注'), findsNothing);
      expect(c.commands, isEmpty);
    },
    variant: const TargetPlatformVariant({
      TargetPlatform.iOS,
      TargetPlatform.windows,
    }),
  );

  testWidgets('Android 网页游客仍可进入登录，未确认不退出', (tester) async {
    c.offline = false;
    c.state['accounts'] = <String, dynamic>{'web_trial': true, 'current': ''};
    await render(
      tester,
      () => MinePage(controller: c),
      size: const Size(960, 720),
    );
    await tapTitle(tester, '账号管理');
    await tapTitle(tester, '登录 B 站');
    await tapTitle(tester, '清除网页登录状态');
    await tapTitle(tester, '取消');
    expect(c.accountActions, ['login']);
  }, variant: TargetPlatformVariant.only(TargetPlatform.android));

  testWidgets('滚动长关注列表保留搜索和房号入口，小屏键盘弹出后能继续选人', (tester) async {
    c.state['catalog']['entries'] = List.generate(
      100,
      (i) => _Preview.entry(i + 1, true),
    );
    c.state['pickerFiltered'] = List.generate(100, (i) => i);
    await render(
      tester,
      () => Builder(
        builder: (ctx) => TextButton(
          onPressed: () => showRoomPicker(ctx, c, 1),
          child: const Text('选台'),
        ),
      ),
      size: const Size(320, 580),
    );
    await tapTitle(tester, '选台');
    final search = find.byType(TextField);
    final action = find.text('输入房号或直播间链接');
    final top = tester.getTopLeft(search);
    final bottom = tester.getTopLeft(action);
    await tester.drag(find.text('主播4'), const Offset(0, -250));
    await tester.pumpAndSettle();
    expect(tester.getTopLeft(search), top);
    expect(tester.getTopLeft(action), bottom);
    await tester.enterText(search, '主播');
    tester.view.viewInsets = FakeViewPadding(
      bottom: tester.view.devicePixelRatio * 330,
    );
    addTearDown(tester.view.resetViewInsets);
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    expect(search.hitTestable(), findsOneWidget);
    await tester.tap(
      find.textContaining(RegExp(r'^主播[0-9]+$')).hitTestable().first,
    );
    await tester.pumpAndSettle();
    expect(c.changes.last.$1, 'place');
  });

  testWidgets('选台抽屉分组、直播过滤，原格变更后不覆盖', (tester) async {
    c.state['catalog']['groups'] = ['默认分组', '常看'];
    c.state['catalog']['entries'][1]['folder'] = 1;
    await render(
      tester,
      () => Builder(
        builder: (ctx) => TextButton(
          onPressed: () => showRoomPicker(ctx, c, 1),
          child: const Text('选台'),
        ),
      ),
      size: const Size(320, 580),
    );
    await tapTitle(tester, '选台');
    expect(find.text('常看'), findsOneWidget);
    expect(find.text('默认分组'), findsNothing);
    await tapTitle(tester, '只看直播中');
    expect(find.text('主播2'), findsNothing);
    await tapTitle(tester, '只看直播中');
    c.cells[1]['id'] = 99;
    await tapTitle(tester, '主播2');
    expect(find.text('画面已变化，请重新选择'), findsOneWidget);
    expect(c.changes.any((action) => action.$1 == 'place'), isFalse);
  });

  testWidgets('选台搜索时返回只关闭弹窗，保留原搜索与画面', (tester) async {
    c.state['query'] = '主播1';
    await render(
      tester,
      () => Builder(
        builder: (ctx) => TextButton(
          onPressed: () => showRoomPicker(ctx, c, 1),
          child: const Text('选台'),
        ),
      ),
    );
    await tapTitle(tester, '选台');
    await tester.enterText(find.byType(TextField), '主播2');
    await tester.pumpAndSettle();
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(find.text('选台'), findsOneWidget);
    expect(find.byType(TextField), findsNothing);
    expect(c.state['query'], '主播1');
    expect(c.changes.every((op) => op.$1 == 'search'), isTrue);
  }, variant: TargetPlatformVariant.only(TargetPlatform.android));
}
