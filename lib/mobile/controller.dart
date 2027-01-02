import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../platforms/bilibili.dart';
import 'generated/api.dart' as rust;

part 'platform.dart';

typedef Json = Map<String, dynamic>;

/// Rust owns the persistent model. Only transient presentation state lives here.
class MobileController extends ChangeNotifier {
  MobileController({required this.offline});
  final bool offline;
  final bool _android = defaultTargetPlatform == TargetPlatform.android;
  final Json state = {};
  List<Json> get cells => (state['cells'] as List).cast<Json>();
  bool get fullscreen => state['fullscreen'] == true;
  int? get selected => state['selected'];
  String? error;
  bool visible = true;
  bool dockVisible = true;
  bool get canRevealDock =>
      state['page'] == 0 &&
      state['dock'] == 0 &&
      !fullscreen &&
      !inPicture &&
      !dockVisible;
  bool _deferringBottom = false;
  bool inPicture = false;
  bool foreground = true;
  int? volumeFocus;
  int _holds = 0;
  bool get held => _holds > 0;
  Timer? _focus, _autoHide, _save, _tick;
  bool _closed = false;
  bool _refreshing = false;
  int _skipRefresh = 0;
  final _audience = <int, String>{};
  int? _requestedAudience;

  String? _lastFrame;
  int _serial = 0, _volumeToken = 0;
  Object? _volumeKey;
  final _provider = BilibiliProvider();
  final _requests = <int, Completer<Json>>{};
  Future<bool> Function()? popRoute;
  Future<bool> Function(List<int>)? confirmImport;
  void Function(String)? message;
  static const _channel = MethodChannel('ddmonitor/platform');

  void open(String dir, String seed) {
    if (_android && !offline) _channel.setMethodCallHandler(_event);
    send('open', {'dir': dir, 'seed': seed});
    if (error != null) throw StateError(error!);
    if (!offline && (seed == 'live' || state['monitoring'] == true)) {
      unawaited(refreshRooms());
    }
    _tick = Timer.periodic(const Duration(seconds: 1), (timer) {
      if (!offline && foreground && timer.tick % 60 == 0) {
        if (state['page'] == 1 || state['monitoring'] == true) {
          if (_skipRefresh > 0) {
            _skipRefresh--;
          } else {
            unawaited(refreshRooms());
          }
        }
        _requestedAudience = null;
        _requestAudience();
      }
      if (state['pending'] == true ||
          (foreground && !offline && cells.any((e) => e['state'] == 'frame'))) {
        send('tick', {'foreground': foreground});
      }
    });
    wake();
  }

  Json _call(String op, [Json args = const {}]) =>
      jsonDecode(rust.dispatch(request: jsonEncode({'op': op, ...args})))
          as Json;

  void send(String op, [Json args = const {}]) {
    if (_closed) return;
    final result = _call(op, args);
    if (result.isEmpty) return;
    error = result['error'];
    if (error != null) {
      message?.call(error!);
      notifyListeners();
      return;
    }
    final focused = volumeFocus;
    final oldSource = focused == null
        ? null
        : (cells[focused]['id'], cells[focused]['generation']);
    final oldTarget = (selected, fullscreen, state['page']);
    final wasMonitoring = state['monitoring'] == true;
    state.addAll(result);
    if (fullscreen || state['page'] != 0) dockVisible = false;
    if (op == 'refreshRooms') _skipRefresh = state['skip'] ?? 0;
    if (result['notices'] case final List notices) {
      if (notices.isNotEmpty) message?.call(notices.join(' · '));
    }
    if (!offline &&
        foreground &&
        op != 'open' &&
        ((!wasMonitoring && state['monitoring'] == true) ||
            (oldTarget.$3 != 1 && state['page'] == 1))) {
      unawaited(refreshRooms());
    }
    if (_android && !offline) {
      for (final cell in cells) {
        cell['audience'] = _audience[cell['id']] ?? '';
      }
      _requestAudience();
    }
    if (oldTarget != (selected, fullscreen, state['page']) ||
        (volumeFocus != null &&
            (volumeFocus! >= cells.length ||
                cells[volumeFocus!]['id'] == null ||
                oldSource !=
                    (
                      cells[volumeFocus!]['id'],
                      cells[volumeFocus!]['generation'],
                    )))) {
      volumeFocus = null;
      _focus?.cancel();
      visible = true;
      _scheduleHide();
    }
    if (op == 'autoHide' || op == 'prefs') wake();
    if (op == 'select' && visible) _scheduleHide();
    if (op != 'search' &&
        op != 'open' &&
        (op != 'status' || result.containsKey('catalog'))) {
      _save?.cancel();
      _save = Timer(const Duration(milliseconds: 300), flush);
    }
    _apply();
    notifyListeners();
  }

  void _changed() => notifyListeners();

  void flush() {
    _save?.cancel();
    if (state.isEmpty) return;
    final result = _call('flush');
    if (result['error'] != null) message?.call(result['error']);
  }

  void _scheduleHide() {
    _autoHide?.cancel();
    final showingBar = state['dock'] == 0 && dockVisible;
    if (held ||
        state['autoHide'] != true ||
        state['page'] != 0 ||
        (!showingBar && !cells.any((e) => e['id'] != null))) {
      return;
    }
    _autoHide = Timer(Duration(seconds: state['prefs']['timeout']), hide);
  }

  void wake() {
    _scheduleHide();
    if (!visible) {
      visible = true;
      notifyListeners();
    }
  }

  void revealDock() {
    if (held || !canRevealDock) return;
    dockVisible = true;
    _scheduleHide();
    _apply();
    notifyListeners();
  }

  void hide() {
    if (!held && (visible || dockVisible)) {
      visible = false;
      dockVisible = false;
      _apply();
      notifyListeners();
    }
  }

  void holdControls(bool hold) {
    if (hold) {
      _holds++;
    } else if (_holds > 0) {
      _holds--;
    }
    // A modal freezes the current controls without revealing anything behind it.
    _scheduleHide();
    _apply();
  }

  void focusVolume(int? slot) {
    _focus?.cancel();
    volumeFocus = slot;
    if (slot != null) {
      wake();
      _focus = Timer(const Duration(seconds: 3), () => focusVolume(null));
    }
    _apply();
    notifyListeners();
  }

  void brightness(double normalized) {
    if (_android || defaultTargetPlatform == TargetPlatform.iOS) {
      command('brightness:${normalized.clamp(.01, 1)}');
    }
  }

  void command(String raw) => _invoke('command', raw);
  void chat(int slot) => _compose(slot);
  void account(String action, [Json args = const {}]) => _account(action, args);
  Future<void> backup(bool export) => _backup(export);
  Future<Json?> resolve(String input) => _resolve(input);
  Future<void> refreshRooms() => _refreshRooms();

  @override
  void dispose() {
    flush();
    _closed = true;
    if (_deferringBottom) _invoke('deferBottomGesture', false);
    _tick?.cancel();
    _autoHide?.cancel();
    _focus?.cancel();
    if (_android && !offline) _channel.setMethodCallHandler(null);
    _provider.close();
    for (final waiting in _requests.values) {
      waiting.complete({});
    }
    _requests.clear();
    super.dispose();
  }
}
