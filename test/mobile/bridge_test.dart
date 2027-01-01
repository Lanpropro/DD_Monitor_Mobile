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
      await tester.tap(find.text('布局'));
      await screen('layouts');
      await tester.tap(find.text('自定义布局'));
      await screen('custom');
      await tester.tap(find.text('等比十六格'));
      await tester.pumpAndSettle();
      expect(c.state['custom'], 5);
      expect(c.cells.length, 16);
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
