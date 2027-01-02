import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_svg/flutter_svg.dart';

import 'controller.dart';
import 'desktop_icon.dart';
import 'pages/pages.dart';
import 'video.dart';
import 'wall/wall.dart';

class MonitorShell extends StatefulWidget {
  const MonitorShell({super.key, required this.controller});
  final MobileController controller;
  @override
  State<MonitorShell> createState() => _ShellState();
}

class _OverlayObserver extends NavigatorObserver {
  _OverlayObserver(this.controller);
  final MobileController controller;
  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) {
    if (route is PopupRoute) controller.holdControls(true);
  }

  @override
  void didPop(Route<dynamic> route, Route<dynamic>? previousRoute) {
    if (route is PopupRoute) controller.holdControls(false);
  }
}

class _ShellState extends State<MonitorShell> with WidgetsBindingObserver {
  late final _overlays = _OverlayObserver(c);
  final _navigator = GlobalKey<NavigatorState>();
  final _messenger = GlobalKey<ScaffoldMessengerState>();
  MobileController get c => widget.controller;
  (Size, double, bool)? _viewport;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    c.popRoute = _pop;
    c.confirmImport = _confirm;
    c.message = (msg) {
      _messenger.currentState
        ?..hideCurrentSnackBar()
        ..showSnackBar(
          SnackBar(content: Text(msg), duration: const Duration(seconds: 2)),
        );
    };
  }

  Future<bool> _pop() async =>
      await _navigator.currentState?.maybePop() ?? false;
  Future<bool> _confirm(List<int> counts) async {
    const names = ['关注', '组合', '布局', '弹幕过滤', '历史', '外观'];
    c.holdControls(true);
    try {
      return await showDialog<bool>(
            context: _navigator.currentContext!,
            builder: (ctx) => AlertDialog(
              title: const Text('导入本机数据'),
              content: Text(
                '${[for (var i = 0; i < counts.length; i++)
                  if (counts[i] > 0) "${names[i]} ${counts[i]}"].join(" · ")}\n合并到本机，保留已有关注的冲突项。',
              ),
              actions: [
                TextButton(
                  onPressed: () => Navigator.pop(ctx),
                  child: const Text('取消'),
                ),
                FilledButton(
                  onPressed: () => Navigator.pop(ctx, true),
                  child: const Text('导入'),
                ),
              ],
            ),
          ) ??
          false;
    } finally {
      if (mounted) c.holdControls(false);
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached) {
      c.flush();
    }
    if (!Platform.isAndroid) c.foreground = state == AppLifecycleState.resumed;
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: c,
    builder: (context, _) {
      final prefs = c.state['prefs'] as Json;
      final dark = prefs['light'] != true;
      final theme = ThemeData(
        fontFamily: Platform.isWindows ? 'Microsoft YaHei UI' : null,
        colorScheme: ColorScheme.fromSeed(
          seedColor: const Color(0xff00a1d6),
          brightness: dark ? Brightness.dark : Brightness.light,
          primary: dark ? const Color(0xff41ccfa) : const Color(0xff006e93),
          surface: dark ? const Color(0xff222529) : const Color(0xfffafafd),
        ),
      );
      return MaterialApp(
        navigatorKey: _navigator,
        navigatorObservers: [_overlays],
        scaffoldMessengerKey: _messenger,
        debugShowCheckedModeBanner: false,
        title: 'DD Monitor',
        theme: theme,
        themeAnimationDuration: prefs['reduced'] == true
            ? Duration.zero
            : kThemeAnimationDuration,
        home: Builder(
          builder: (ctx) => CallbackShortcuts(
            bindings: {
              const SingleActivator(LogicalKeyboardKey.escape): () async {
                if (!await _pop() && mounted) {
                  c.send('back');
                  c.wake();
                }
              },
            },
            child: Focus(
              autofocus: true,
              child: Scaffold(
                resizeToAvoidBottomInset: false,
                backgroundColor: Platform.isAndroid
                    ? Colors.transparent
                    : const Color(0xff26282c),
                body: c.inPicture
                    ? const SizedBox.expand()
                    : LayoutBuilder(builder: _body),
              ),
            ),
          ),
        ),
      );
    },
  );

  Widget _body(BuildContext context, BoxConstraints constraints) {
    final size = constraints.biggest;
    final dpr = MediaQuery.devicePixelRatioOf(context);
    final int page = c.state['page'], dock = c.state['dock'];
    final drawer = c.state['drawer'] == true;
    final controls = !c.fullscreen && (page != 0 || c.visible);
    final bar = dock == 0 && !c.fullscreen && (page != 0 || c.dockVisible);
    final tabs = dock == 2 && controls;
    // The player uses this flag to clear the top controls for comments.
    final viewport = (size, dpr, controls);
    if (_viewport != viewport && size.height > 56 && size.width > 0) {
      _viewport = viewport;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && viewport == _viewport) {
          c.send('viewport', {
            'w': size.width,
            'h': size.height,
            'scale': dpr,
            'visible': controls,
          });
        }
      });
    }
    final safeBottom = MediaQuery.viewPaddingOf(context).bottom;
    final bottom = bar ? 56.0 + safeBottom : 0.0;
    final top = tabs ? 52.0 : 0.0;
    final surface = Theme.of(context).colorScheme.surface;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (c.offline)
          _OfflinePictures(c, dpr)
        else if (!Platform.isAndroid)
          VideoLayer(controller: c),
        if (page == 0 || drawer)
          LiveWall(
            controller: c,
            bottomInset: bottom,
            onRevealDock: c.canRevealDock ? c.revealDock : null,
          ),
        if (page != 0 && !drawer)
          Positioned.fill(
            top: top,
            bottom: bottom,
            child: Material(
              color: surface,
              child: Column(
                children: [
                  if (dock == 1)
                    SizedBox(
                      height: 48,
                      child: Row(
                        children: [
                          IconButton(
                            onPressed: () => c.send('page', {'value': 0}),
                            icon: const Icon(Icons.arrow_back),
                          ),
                          Text(page == 1 ? '关注' : '我的'),
                        ],
                      ),
                    ),
                  Expanded(
                    child: page == 1
                        ? FollowsPage(controller: c)
                        : MinePage(controller: c),
                  ),
                ],
              ),
            ),
          ),
        if (tabs)
          Positioned(left: 0, right: 0, top: 0, height: 52, child: _Dock(c)),
        if (dock == 0 && !c.fullscreen)
          Positioned(
            left: 0,
            right: 0,
            bottom: 0,
            height: 56 + safeBottom,
            child: IgnorePointer(
              ignoring: !bar,
              child: AnimatedSwitcher(
                duration:
                    c.state['prefs']['reduced'] == true ||
                        MediaQuery.disableAnimationsOf(context)
                    ? Duration.zero
                    : const Duration(milliseconds: 180),
                switchInCurve: Curves.easeOutCubic,
                switchOutCurve: Curves.easeInCubic,
                transitionBuilder: (child, animation) => SlideTransition(
                  position: Tween(
                    begin: const Offset(0, 1),
                    end: Offset.zero,
                  ).animate(animation),
                  child: child,
                ),
                child: bar ? _Dock(c) : null,
              ),
            ),
          ),
        if (controls && dock == 1 && page == 0)
          Positioned(
            left: 12,
            bottom: 58,
            child: Material(
              color: surface,
              borderRadius: BorderRadius.circular(12),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  IconButton(
                    tooltip: '关注',
                    onPressed: () => c.send('page', {'value': 1}),
                    icon: const DesktopIcon('heart'),
                  ),
                  IconButton(
                    tooltip: '布局',
                    onPressed: () => showLayouts(context, c),
                    icon: const DesktopIcon('layout'),
                  ),
                  IconButton(
                    tooltip: '混音',
                    onPressed: () => showMixer(context, c),
                    icon: const DesktopIcon('mixer'),
                  ),
                  IconButton(
                    tooltip: '我的',
                    onPressed: () => c.send('page', {'value': 2}),
                    icon: const DesktopIcon('person'),
                  ),
                ],
              ),
            ),
          ),
        if (drawer) ...[
          GestureDetector(
            onTap: () => c.send('back'),
            child: const ColoredBox(color: Colors.black38),
          ),
          Align(
            alignment: Alignment.centerLeft,
            child: Material(
              color: surface,
              child: SizedBox(
                width: math.min(420, size.width),
                child: Column(
                  children: [
                    Row(
                      children: [
                        IconButton(
                          onPressed: () => c.send('back'),
                          icon: const Icon(Icons.close),
                        ),
                        const Spacer(),
                        TextButton(
                          onPressed: () => c.send('allFollows'),
                          child: const Text('全部关注'),
                        ),
                      ],
                    ),
                    Expanded(child: FollowsPage(controller: c)),
                  ],
                ),
              ),
            ),
          ),
        ],
      ],
    );
  }
}

class _OfflinePictures extends StatelessWidget {
  const _OfflinePictures(this.c, this.scale);
  final MobileController c;
  final double scale;
  @override
  Widget build(BuildContext context) => Stack(
    children: [
      for (final output in (c.state['outputs'] as List).cast<Json>())
        if (output['w'] > 0 && output['h'] > 0)
          Positioned(
            left: output['x'] / scale,
            top: output['y'] / scale,
            width: output['w'] / scale,
            height: output['h'] / scale,
            child: ClipRRect(
              borderRadius: BorderRadius.circular(8),
              child: Transform.scale(
                scale: (output['zoom'] as num).toDouble(),
                child: SvgPicture.asset(
                  "gpui/assets/${const ['coast', 'city', 'peaks', 'orbit'][(output['id'] - 1001) % 4]}.svg",
                  fit: BoxFit.cover,
                ),
              ),
            ),
          ),
    ],
  );
}

class _Dock extends StatelessWidget {
  const _Dock(this.c);
  final MobileController c;
  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final bool dark = scheme.brightness == Brightness.dark;
    final int page = c.state['page'];
    final prefs = c.state['prefs'] as Json;
    final labels = prefs['labels'] == true;
    final muted = c.state['audio']['silent'] == true;
    final width = MediaQuery.sizeOf(context).width;
    final bottom = c.state['dock'] == 0;
    final side = bottom
        ? math.min(52.0, width / 5)
        : math.min(104.0, width * 2 / 7);
    Widget item(
      String title,
      String icon,
      VoidCallback tap, {
      bool active = false,
      bool primary = false,
    }) {
      final color = active
          ? scheme.primary
          : dark
          ? const Color(0xffd4d6dd)
          : scheme.onSurfaceVariant;
      return SizedBox(
        width: primary
            ? math.min(92, (width - 2 * side) / 3)
            : bottom
            ? side
            : side / 2,
        height: 48,
        child: Tooltip(
          message: title,
          excludeFromSemantics: labels,
          child: InkWell(
            onTap: tap,
            borderRadius: BorderRadius.circular(9),
            child: Ink(
              decoration: BoxDecoration(
                color: active ? scheme.primary.withAlpha(34) : null,
                borderRadius: BorderRadius.circular(9),
              ),
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  DesktopIcon(icon, color: color, size: labels ? 19 : 22),
                  if (labels)
                    Text(
                      title,
                      style: TextStyle(
                        fontSize: 11.5,
                        color: color,
                        height: 1.45,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                ],
              ),
            ),
          ),
        ),
      );
    }

    final base = dark ? const Color(0xff2a2d31) : scheme.surfaceContainer;
    return Material(
      color: page == 0 && bottom ? base.withAlpha(234) : base,
      child: Padding(
        padding: EdgeInsets.only(
          bottom: bottom ? MediaQuery.viewPaddingOf(context).bottom : 0,
        ),
        child: SizedBox(
          height: bottom ? 56 : 52,
          child: Row(
            children: [
              SizedBox(
                width: side,
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: item('布局', 'layout', () {
                    if (page != 0) c.send('page', {'value': 0});
                    showLayouts(context, c);
                  }),
                ),
              ),
              const Spacer(),
              for (final i in prefs['reverse'] == true ? [1, 0, 2] : [0, 1, 2])
                item(
                  ['直播墙', '关注', '我的'][i],
                  ['wall', 'heart', 'person'][i],
                  () {
                    c.send('page', {'value': i});
                    c.wake();
                  },
                  active: i == page,
                  primary: true,
                ),
              const Spacer(),
              item('混音', 'mixer', () => showMixer(context, c)),
              if (!bottom)
                item(
                  muted ? '恢复' : '静音',
                  muted ? 'mute' : 'sound',
                  () => c.send('silent'),
                  active: muted,
                ),
            ],
          ),
        ),
      ),
    );
  }
}
