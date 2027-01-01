import 'dart:async';

import 'package:ddmonitor/mobile/controller.dart';
import 'package:ddmonitor/mobile/video.dart';
import 'package:ddmonitor/platforms/bilibili.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:video_player/video_player.dart';
import 'package:video_player_platform_interface/video_player_platform_interface.dart';

import '../fake_video_platform.dart';

class _Provider extends BilibiliProvider {
  final result = Completer<LiveStream>();
  @override
  Future<LiveStream> resolve(String value, {int quality = 250}) =>
      result.future;
  void complete() => result.complete(
    LiveStream(
      roomId: '1',
      urls: [Uri.https('example.invalid', '/live.m3u8')],
      quality: 150,
      protocol: 'http_hls',
      qualities: const [LiveQuality(150, '高清')],
    ),
  );
}

class _Controller extends MobileController {
  _Controller() : super(offline: false);
  final updates = <Json>[];
  @override
  void send(String op, [Json args = const {}]) {
    expect(op, 'status');
    updates.add(args);
  }
}

void main() {
  testWidgets('iOS 旧请求不可覆盖新世代，换位、隐藏和切页沿用原播放器', (tester) async {
    final original = VideoPlayerPlatform.instance;
    final platform = FakeVideoPlatform();
    VideoPlayerPlatform.instance = platform;
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    try {
      final c = _Controller();
      final output = <String, dynamic>{
        'id': 1,
        'room': 1,
        'generation': 0,
        'qn': 150,
        'x': 0,
        'y': 0,
        'w': 800,
        'h': 450,
        'paused': false,
        'pagePause': false,
        'audible': true,
        'volume': 40,
      };
      final providers = <_Provider>[];
      Future<void> draw() async {
        c.state['outputs'] = [
          {...output},
        ];
        await tester.pumpWidget(
          MediaQuery(
            data: const MediaQueryData(devicePixelRatio: 2),
            child: Directionality(
              textDirection: TextDirection.ltr,
              child: VideoLayer(
                controller: c,
                provider: () {
                  final one = _Provider();
                  providers.add(one);
                  return one;
                },
              ),
            ),
          ),
        );
      }

      await draw();
      output['generation'] = 1;
      await draw();
      providers.first.complete();
      await tester.pump();
      expect(c.updates, isEmpty);
      providers.last.complete();
      await tester.pump();
      await tester.pump();
      expect(c.updates.last['generation'], 1);
      expect(c.updates.last['event']['state'], 'frame');
      expect(c.updates.last['event']['qualities'], {'150': '高清'});
      final native = tester
          .widget<VideoPlayer>(find.byType(VideoPlayer))
          .controller;
      expect(native.value.volume, .4);
      expect(native.value.isPlaying, isTrue);
      output.addAll({'pagePause': true, 'audible': false, 'w': 0, 'h': 0});
      await draw();
      await tester.pump();
      expect(native.value.volume, 0);
      expect(native.value.isPlaying, isFalse);
      output.addAll({'pagePause': false, 'w': 800, 'h': 450, 'x': 200});
      await draw();
      await tester.pump();
      expect(native.value.isPlaying, isTrue);
      expect(platform.nextId, 1);
      expect(tester.getTopLeft(find.byType(VideoPlayer)), const Offset(100, 0));
      await tester.pumpWidget(const SizedBox());
      // StreamSubscription.cancel completes on the platform event loop.
      await tester.runAsync(() => Future<void>.delayed(Duration.zero));
      await tester.pump();
      expect(platform.disposed, [0]);
      c.state.clear();
      c.dispose();
    } finally {
      debugDefaultTargetPlatformOverride = null;
      VideoPlayerPlatform.instance = original;
    }
  });
}
