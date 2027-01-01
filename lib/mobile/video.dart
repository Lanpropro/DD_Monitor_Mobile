import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:media_kit/media_kit.dart' as mk;
import 'package:media_kit_video/media_kit_video.dart' as win;
import 'package:video_player/video_player.dart' as av;

import '../platforms/bilibili.dart';
import 'controller.dart';

/// Rust owns placement, audio and stream generations. Reordering the keyed
/// children keeps each native player attached to its room, even off screen.
class VideoLayer extends StatelessWidget {
  const VideoLayer({required this.controller, super.key, this.provider});
  final MobileController controller;
  final BilibiliProvider Function()? provider;

  @override
  Widget build(BuildContext context) {
    final ios = defaultTargetPlatform == TargetPlatform.iOS;
    if (!ios && defaultTargetPlatform != TargetPlatform.windows) {
      return const SizedBox.shrink();
    }
    final scale = MediaQuery.devicePixelRatioOf(context);
    final outputs = (controller.state['outputs'] as List? ?? const [])
        .cast<Json>();
    return IgnorePointer(
      child: Stack(
        fit: StackFit.expand,
        children: [
          for (final item in outputs)
            Positioned(
              key: ValueKey((item['id'], item['generation'], item['qn'])),
              left: item['x'] / scale,
              top: item['y'] / scale,
              width: (item['w'] as num).clamp(0, double.infinity) / scale,
              height: (item['h'] as num).clamp(0, double.infinity) / scale,
              child: _StreamView(controller, item, ios, provider),
            ),
        ],
      ),
    );
  }
}

class _StreamView extends StatefulWidget {
  const _StreamView(this.controller, this.item, this.ios, this.provider);
  final MobileController controller;
  final Json item;
  final bool ios;
  final BilibiliProvider Function()? provider;
  @override
  State<_StreamView> createState() => _StreamViewState();
}

class _StreamViewState extends State<_StreamView> {
  late final provider =
      widget.provider?.call() ?? BilibiliProvider(allowFlv: !widget.ios);
  Json get item => widget.item;
  LiveStream? stream;
  av.VideoPlayerController? apple;
  mk.Player? player;
  win.VideoController? video;
  StreamSubscription<bool>? completion;
  StreamSubscription<mk.VideoParams>? params;
  int candidate = 0;
  bool ready = false, applying = false;
  (bool, double, String)? applied;
  (String, double)? reported;
  (bool, double, String) get desired => (
    item['paused'] == true || item['pagePause'] == true,
    item['audible'] == true ? (item['volume'] as num).toDouble() : 0.0,
    item['channel'] as String? ?? 'stereo',
  );

  @override
  void initState() {
    super.initState();
    unawaited(resolve());
  }

  @override
  void didUpdateWidget(_StreamView oldWidget) {
    super.didUpdateWidget(oldWidget);
    unawaited(sync());
  }

  @override
  void dispose() {
    provider.close();
    unawaited(release());
    super.dispose();
  }

  void report(String state, [double aspect = 0]) {
    if (!mounted || reported == (state, aspect)) return;
    reported = (state, aspect);
    if (kDebugMode && !widget.ios) {
      debugPrint(
        'DD Monitor video slot=${item['slot']} generation=${item['generation']} state=$state',
      );
    }
    widget.controller.send('status', {
      'id': item['id'],
      'generation': item['generation'],
      'event': {
        'state': state,
        'aspect': aspect,
        'current': stream?.quality ?? 0,
        'qualities': {
          for (final q in stream?.qualities ?? const <LiveQuality>[])
            q.id.toString(): q.label,
        },
      },
    });
  }

  Future<void> resolve() async {
    try {
      stream = await provider.resolve(
        item['room'].toString(),
        quality: item['qn'] as int,
      );
    } on LiveLookupException catch (e) {
      report(
        e.message.contains('尚未开播')
            ? 'waiting'
            : e.message.contains('暂未提供')
            ? 'unavailable'
            : e.message.contains('-412')
            ? 'denied'
            : 'error',
      );
      return;
    } catch (_) {
      report('error');
      return;
    }
    if (!mounted) return;
    report('loading');
    await connect();
  }

  Future<void> connect() async {
    final source = stream!;
    while (mounted && candidate < source.urls.length) {
      final uri = source.urls[candidate++];
      try {
        if (widget.ios) {
          final ctl = apple = av.VideoPlayerController.networkUrl(
            uri,
            httpHeaders: source.headers,
            formatHint: av.VideoFormat.hls,
            videoPlayerOptions: av.VideoPlayerOptions(mixWithOthers: true),
          );
          await ctl.initialize().timeout(const Duration(seconds: 20));
          if (!mounted) return;
          ctl.addListener(appleEvent);
        } else {
          final p = player = mk.Player();
          final ctl = video = win.VideoController(p);
          await p.open(
            mk.Media(uri.toString(), httpHeaders: source.headers),
            play: false,
          );
          if (!mounted) return;
          await ctl.waitUntilFirstFrameRendered.timeout(
            const Duration(seconds: 20),
          );
          if (!mounted) return;
          completion = p.stream.completed.listen((ended) {
            if (ended && p == player) unawaited(retry());
          });
          params = p.stream.videoParams.listen((v) {
            if (p == player && ready && v.aspect != null) {
              report('frame', v.aspect!);
            }
          });
        }
        ready = true;
        setState(() {});
        report(
          'frame',
          apple?.value.aspectRatio ?? player?.state.videoParams.aspect ?? 0,
        );
        await sync();
        return;
      } catch (_) {
        if (!mounted) return;
        await release();
      }
    }
    report('decoder');
  }

  void appleEvent() {
    final value = apple?.value;
    if (value == null || !ready) return;
    if (value.hasError || value.isCompleted) {
      unawaited(retry());
    } else if (value.isInitialized) {
      report('frame', value.aspectRatio);
    }
  }

  Future<void> retry() async {
    if (!mounted || !ready) return;
    report('retry');
    await release();
    if (mounted) await connect();
  }

  // Slider events can arrive faster than a platform call. Drain only the latest
  // desired mix. In particular set volume before starting an unmuted decoder.
  Future<void> sync() async {
    if (!ready || applying || applied == desired) return;
    applying = true;
    final p = player, a = apple;
    bool current() => mounted && ready && p == player && a == apple;
    try {
      while (current() && applied != desired) {
        final next = desired;
        final (pause, volume, channel) = next;
        if (applied?.$2 != volume) {
          if (a != null) {
            await a.setVolume(volume / 100);
          } else {
            await p!.setVolume(volume);
          }
        }
        if (!current()) return;
        if (p != null &&
            applied?.$3 != channel &&
            (applied != null || channel != 'stereo')) {
          final native = p.platform;
          if (native is mk.NativePlayer) {
            final pan = switch (channel) {
              'left' => 'lavfi=[pan=stereo|c0=c0|c1=c0]',
              'right' => 'lavfi=[pan=stereo|c0=c1|c1=c1]',
              _ => '',
            };
            await native.setProperty('af', pan);
          }
        }
        if (!current()) return;
        if (applied?.$1 != pause) {
          if (pause) {
            await (a?.pause() ?? p!.pause());
          } else {
            await (a?.play() ?? p!.play());
          }
        }
        if (current()) applied = next;
      }
    } catch (_) {
      if (current()) unawaited(retry());
    } finally {
      applying = false;
      if (ready && mounted && applied != desired) unawaited(sync());
    }
  }

  Future<void> release() async {
    ready = false;
    applied = null;
    final p = player, a = apple;
    player = null;
    apple = null;
    video = null;
    if (a != null) {
      a.removeListener(appleEvent);
      await a.dispose();
      return;
    }
    await completion?.cancel();
    await params?.cancel();
    await p?.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (!ready || item['w'] <= 0 || item['h'] <= 0) {
      return const SizedBox.shrink();
    }
    final fit = switch (item['fit']) {
      'Cover' => BoxFit.cover,
      'Stretch' => BoxFit.fill,
      _ => BoxFit.contain,
    };
    return ClipRRect(
      borderRadius: BorderRadius.circular(8),
      child: ColoredBox(
        color: const Color(0xff000000),
        child: Transform.scale(
          scale: (item['zoom'] as num? ?? 1).toDouble(),
          child: widget.ios
              ? FittedBox(
                  fit: fit,
                  child: SizedBox.fromSize(
                    size: apple!.value.size,
                    child: av.VideoPlayer(apple!),
                  ),
                )
              : win.Video(
                  controller: video!,
                  fit: fit,
                  controls: win.NoVideoControls,
                  pauseUponEnteringBackgroundMode: false,
                ),
        ),
      ),
    );
  }
}
