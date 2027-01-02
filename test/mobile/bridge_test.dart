import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:ddmonitor/mobile/controller.dart';
import 'package:ddmonitor/mobile/generated/frb_generated.dart';
import 'package:ddmonitor/mobile/shell.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  final core = Platform.environment['DDM_TEST_CORE'];
  final capture = Platform.environment['DDM_TEST_CAPTURE'];
  testWidgets(
    'production Rust bridge drives the wall, layout picker, rotation, pages and restore',
    (tester) async {
      final root = Directory.systemTemp.createTempSync('ddm-bridge-');
      addTearDown(() => root.deleteSync(recursive: true));
      await tester.runAsync(() async {
        await RustLib.init(externalLibrary: ExternalLibrary.open(core!));
        if (capture != null && Platform.isWindows) {
          final loader = FontLoader('Microsoft YaHei UI');
          loader.addFont(
            File('C:/Windows/Fonts/msyh.ttc')
                .readAsBytes()
                .then(ByteData.sublistView),
          );
          await loader.load();
          final icons = FontLoader('MaterialIcons');
          icons.addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
          await icons.load();
        }
      });
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = const Size(1280, 800);
      addTearDown(tester.view.reset);
      final c = MobileController(offline: true)..open(root.path, 'offline');
      final key = GlobalKey();
      Future<void> screen(String name) async {
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        if (capture == null) return;
        final box =
            key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
        await tester.runAsync(() async {
          final image = await box.toImage();
          final data = await image.toByteData(format: ui.ImageByteFormat.png);
          File('$capture/$name.png')
              .writeAsBytesSync(data!.buffer.asUint8List());
          image.dispose();
        });
      }

      await tester.pumpWidget(
        RepaintBoundary(
          key: key,
          child: MonitorShell(controller: c),
        ),
      );
      await screen('wall');
      expect(c.cells.length, 6);
      expect(find.text('＋ 添加直播间'), findsNWidgets(4));
      List<Rect> tiles() => [
        for (var i = 0; i < c.cells.length; i++)
          tester.getRect(find.byKey(ValueKey('tile-$i'))),
      ];
      List<List<dynamic>> videos() => [
        for (final o in c.state['outputs'])
          [o['id'], o['generation'], o['x'], o['y'], o['w'], o['h']],
      ];
      final initial = tiles();
      final outputs = videos();
      expect(initial.last.bottom, closeTo(800, .01));
      Future<void> swipeUp() async {
        await tester.dragFrom(const Offset(640, 794), const Offset(0, -98));
        await tester.pumpAndSettle();
      }

      expect(find.text('布局'), findsOneWidget);
      expect(find.text('混音'), findsOneWidget);
      expect(find.text('静音'), findsNothing);
      expect(find.text('恢复'), findsNothing);
      expect(tester.getCenter(find.text('关注')).dx, closeTo(640, 1));
      await tester.pump(const Duration(seconds: 6));
      await screen('hidden');
      expect(find.text('布局'), findsNothing);
      expect(tiles(), initial);
      expect(videos(), outputs);
      await swipeUp();
      await screen('dock-only');
      expect(find.text('布局'), findsOneWidget);
      expect(c.visible, isFalse);
      await swipeUp();
      expect(find.text('布局'), findsOneWidget);
      expect(c.visible, isFalse);
      expect(c.state['page'], 0);
      await tester.pump(const Duration(seconds: 6));
      await tester.pumpAndSettle();
      await tester.tapAt(initial.first.center);
      await tester.pumpAndSettle();
      expect(c.visible, isTrue);
      expect(find.text('布局'), findsNothing);
      c.hide();
      await tester.pumpAndSettle();
      await tester.tap(find.text('＋ 添加直播间').first);
      await screen('drawer');
      expect(find.text('布局'), findsNothing);
      expect(c.visible, isFalse);
      expect(find.text('添加直播间 · 第 3 格'), findsOneWidget);
      expect(find.text('山野频道'), findsOneWidget);
      expect(find.text('海岸放映室'), findsNothing);
      expect(tester.getTopLeft(find.byType(TextField)).dx, greaterThan(900));
      expect(tiles(), initial);
      expect(videos(), outputs);
      await tester.enterText(find.byType(TextField), '1004');
      await tester.pumpAndSettle();
      expect(find.text('山野频道'), findsNothing);
      expect(find.text('深空观测站'), findsOneWidget);
      await tester.tap(find.byTooltip('清空搜索'));
      await tester.pumpAndSettle();
      expect(find.text('山野频道'), findsOneWidget);
      await tester.dragFrom(const Offset(940, 390), const Offset(130, 0));
      await tester.pumpAndSettle();
      expect(find.text('只看直播中'), findsNothing);
      expect(c.cells[2]['id'], isNull);
      expect(c.selected, 0);
      await tester.dragFrom(const Offset(1276, 350), const Offset(-110, 5));
      await screen('replace');
      expect(find.text('布局'), findsNothing);
      expect(c.visible, isFalse);
      expect(find.text('替换主播 · 第 1 格'), findsOneWidget);
      await tester.tap(find.text('山野频道'));
      await tester.pumpAndSettle();
      expect(find.text('替换第 1 格'), findsOneWidget);
      await tester.tap(find.text('取消'));
      await tester.pumpAndSettle();
      expect(videos(), outputs);
      await tester.tap(find.text('＋ 添加直播间').last);
      await tester.pumpAndSettle();
      await tester.tap(find.text('山野频道'));
      await tester.pumpAndSettle();
      expect(find.text('布局'), findsNothing);
      final level = c.cells[5]['volume'];
      await tester.dragFrom(const Offset(1050, 795), const Offset(0, -105));
      await screen('bottom-controls');
      expect(c.cells[5]['volume'], level);
      await tester.dragFrom(const Offset(1050, 795), const Offset(0, -105));
      await tester.pumpAndSettle();
      expect(c.cells[5]['volume'], level);
      expect(c.cells[5]['id'], 1003);
      expect(c.selected, 5);
      expect(
        tester.getBottomRight(find.bySemanticsLabel('全屏')).dy,
        lessThanOrEqualTo(744),
      );
      expect(find.text('布局'), findsOneWidget);
      expect(tiles(), initial);
      c.send('remove', {'slot': 5});
      await tester.pumpAndSettle();
      await tester.tap(find.text('布局'));
      await screen('layouts');
      await tester.tap(find.text('自定义布局'));
      await screen('custom');
      await tester.tap(find.text('等比十六格'));
      await tester.pumpAndSettle();
      expect(c.state['custom'], 5);
      expect(c.cells.length, 16);
      tester.view.physicalSize = const Size(1600, 720);
      await tester.pumpAndSettle();
      // The 16:9 board leaves a margin between the last tile and screen edge.
      expect(tiles().last.right, lessThan(1570));
      await tester.dragFrom(const Offset(1596, 320), const Offset(-120, 0));
      await tester.pumpAndSettle();
      expect(find.text('只看直播中'), findsOneWidget);
      await tester.tap(find.byTooltip('关闭'));
      await tester.pumpAndSettle();
      tester.view.physicalSize = const Size(1280, 800);
      c.send('layout', {'id': 3});
      c.send('volume', {'slot': 1, 'value': 34});
      c.send('fullscreen', {'slot': 1});
      await screen('full');
      expect(c.fullscreen, isTrue);
      expect(c.cells[1]['volume'], 34);
      expect(c.cells[0]['volume'], isNot(34));
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await screen('four');
      expect(c.fullscreen, isFalse);
      expect(find.text('布局'), findsNothing);
      await swipeUp();
      await tester.tap(find.text('关注'));
      await screen('follows');
      expect(c.state['page'], 1);
      await tester.tap(find.text('我的'));
      await screen('mine');
      expect(c.state['page'], 2);
      await tester.tap(find.text('直播墙'));
      tester.view.physicalSize = const Size(412, 892);
      await screen('phone');
      expect(c.state['portrait'], isTrue);
      expect(find.text('布局'), findsNothing);
      tester.view.viewPadding = const FakeViewPadding(bottom: 24);
      await tester.pumpAndSettle();
      await tester.dragFrom(const Offset(205, 852), const Offset(0, -100));
      await screen('phone-dock');
      expect(tester.getBottomRight(find.text('混音')).dy, lessThanOrEqualTo(868));
      tester.view.resetViewPadding();
      c.hide();
      await tester.pumpAndSettle();
      final portraitTiles = tiles();
      await tester.tap(find.text('＋ 添加直播间').first);
      await screen('phone-drawer');
      expect(tiles(), portraitTiles);
      await tester.tapAt(const Offset(8, 300));
      await tester.pumpAndSettle();
      expect(find.text('只看直播中'), findsNothing);
      tester.view.physicalSize = const Size(1280, 800);
      await tester.pumpAndSettle();
      expect(c.cells.length, 4);
      c.send('autoHide');
      await tester.pumpWidget(const SizedBox());
      final restored = MobileController(offline: true)
        ..open(root.path, 'offline');
      expect(restored.cells.length, 4);
      expect(restored.cells[1]['volume'], 34);
      expect(restored.state['autoHide'], isFalse);
      restored.dispose();
      await _volumeKeys(tester, root.path);
      await _iosDock(tester, root.path);
    },
    skip: core == null,
  );
}

// Deliver the same method-channel messages as Android without a device.
Future<void> _volumeKeys(WidgetTester tester, String path) async {
  const channel = MethodChannel('ddmonitor/platform');
  final messenger = tester.binding.defaultBinaryMessenger;
  final frames = <Json>[];
  messenger.setMockMethodCallHandler(channel, (call) async {
    if (call.method == 'apply') {
      frames.add(jsonDecode(call.arguments as String));
    }
    return null;
  });
  debugDefaultTargetPlatformOverride = TargetPlatform.android;
  final c = MobileController(offline: false);
  try {
    c.open(path, '');
    Future<void> event(String raw) async {
      await messenger.handlePlatformMessage(
        channel.name,
        channel.codec.encodeMethodCall(MethodCall('event', [0, 0, raw])),
        (_) {},
      );
      await tester.pump();
    }

    c.send('volume', {'slot': 0, 'value': 50});
    expect(frames.last['volumeTarget'], 0);
    c.focusVolume(0);
    final token = frames.last['volumeTarget'];
    expect(token, isNot(0));
    await event('volume-key:$token:up');
    expect(c.cells[0]['volume'], 55);
    expect(c.cells[1]['volume'], 34);
    await tester.pump(const Duration(seconds: 4));
    expect(frames.last['volumeTarget'], 0);
    c.send('fullscreen', {'slot': 1});
    final full = frames.last['volumeTarget'];
    expect(full, isNot(0));
    expect(full, isNot(token));
    await event('volume-key:$token:down');
    expect(c.cells[1]['volume'], 34);
    await event('volume-key:$full:up');
    expect(c.cells[1]['volume'], 39);
    c.holdControls(true);
    expect(frames.last['volumeTarget'], 0);
    await event('volume-key:$full:up');
    expect(c.cells[1]['volume'], 39);
    c.holdControls(false);
    expect(frames.last['volumeTarget'], isNot(full));
    await event('back');
    expect(c.fullscreen, isFalse);
    expect(frames.last['volumeTarget'], 0);
    c.focusVolume(1);
    final previous = frames.last['volumeTarget'];
    c.send('refresh', {'slot': 1});
    expect(frames.last['volumeTarget'], 0);
    await event('volume-key:$previous:up');
    expect(c.cells[1]['volume'], 39);
    expect(c.cells[0]['volume'], 55);
  } finally {
    c.dispose();
    messenger.setMockMethodCallHandler(channel, null);
    debugDefaultTargetPlatformOverride = null;
  }
}

Future<void> _iosDock(WidgetTester tester, String path) async {
  const channel = MethodChannel('ddmonitor/platform');
  final messenger = tester.binding.defaultBinaryMessenger;
  final requests = <bool>[];
  messenger.setMockMethodCallHandler(channel, (call) async {
    if (call.method == 'deferBottomGesture') {
      requests.add(call.arguments as bool);
    }
    return null;
  });
  debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
  final c = MobileController(offline: false);
  try {
    c.open(path, '');
    c.hide();
    c.wake();
    expect(requests, [true]);
    c.holdControls(true);
    c.revealDock();
    expect(c.dockVisible, isFalse);
    c.holdControls(false);
    c.revealDock();
    c.revealDock();
    expect(requests, [true, false, true, false]);
    c.hide();
    c.send('fullscreen', {'slot': 0});
    expect(requests.last, isFalse);
    c.send('back');
    expect(requests.last, isTrue);
    c.send('page', {'value': 2});
    expect(requests.last, isFalse);
  } finally {
    c.dispose();
    messenger.setMockMethodCallHandler(channel, null);
    debugDefaultTargetPlatformOverride = null;
  }
}
