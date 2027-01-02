part of 'controller.dart';

extension _Platform on MobileController {
  Future<void> _invoke(String method, Object raw) async {
    if (!_android && defaultTargetPlatform != TargetPlatform.iOS) return;
    try {
      await MobileController._channel.invokeMethod<void>(method, raw);
    } on PlatformException {
      message?.call('设备操作未完成');
    }
  }

  void _apply() {
    if (state.isEmpty || offline) return;
    final defer = canRevealDock && !held;
    if (defaultTargetPlatform == TargetPlatform.iOS &&
        _deferringBottom != defer) {
      _deferringBottom = defer;
      _invoke('deferBottomGesture', _deferringBottom);
    }
    if (!_android) return;
    final slot = foreground && !held && state['page'] == 0 && !inPicture
        ? (fullscreen ? selected : volumeFocus)
        : null;
    final target = slot == null
        ? null
        : (slot, cells[slot]['id'], cells[slot]['generation']);
    if (_volumeKey != target) {
      _volumeKey = target;
      _volumeToken = target == null ? 0 : ++_serial;
    }
    final frame = jsonEncode({
      'outputs': state['outputs'],
      'chat': state['chat'],
      'picture': held ? 0 : state['picture'],
      'volumeTarget': _volumeToken,
      'back': held || fullscreen || state['page'] != 0 || volumeFocus != null,
    });
    if (frame != _lastFrame) {
      _lastFrame = frame;
      _invoke('apply', frame);
    }
  }

  Future<void> _event(MethodCall call) async {
    if (_closed || call.method != 'event') return;
    final args = call.arguments as List;
    final int id = args[0], token = args[1];
    final String raw = args[2];
    if (id != 0) {
      if (raw.startsWith('{')) {
        send('status', {
          'id': id,
          'generation': token,
          'event': jsonDecode(raw),
        });
      }
      return;
    }
    if (raw.startsWith('{')) {
      _requests.remove(token)?.complete(jsonDecode(raw));
      return;
    }
    final data = raw.substring(raw.indexOf(':') + 1);
    switch (raw.split(':').first) {
      case 'back':
        if (await popRoute?.call() == true || _closed) return;
        if (volumeFocus != null && !fullscreen) {
          focusVolume(null);
        } else {
          send('back');
        }
      case 'cancel':
        focusVolume(null);
      case 'background':
        foreground = false;
        flush();
        focusVolume(null);
      case 'foreground':
        foreground = true;
        _lastFrame = null;
        _apply();
      case 'picture':
        inPicture = data == 'enter';
        _lastFrame = null;
        _apply();
        _changed();
      case 'silence':
        if (state['audio']?['silent'] == false) send('silent');
      case 'volume-key':
        final parts = data.split(':');
        final slot = fullscreen ? selected : volumeFocus;
        if (slot == null ||
            _volumeToken == 0 ||
            parts.first != '$_volumeToken') {
          return;
        }
        focusVolume(slot);
        final int level = cells[slot]['volume'];
        send('volume', {
          'slot': slot,
          'value': (level + (parts.last == 'up' ? 5 : -5)).clamp(0, 100),
        });
      case 'accounts':
        state['accounts'] = jsonDecode(data);
        _changed();
      case 'import':
        state['remote'] = jsonDecode(data);
        _changed();
      case 'diagnostics':
        state['diagnostics'] = data;
        _changed();
      case 'transfer':
        if (data != 'preview') {
          message?.call(data);
          return;
        }
        final preview = _call('previewImport');
        if (preview['error'] != null) {
          message?.call(preview['error']);
          return;
        }
        if (await confirmImport?.call(
              (preview['counts'] as List).cast<int>(),
            ) ==
            true) {
          send('import', {'scopes': preview['available']});
          if (error == null) message?.call('导入完成');
        }
    }
  }

  void _account(String action, Json args) {
    if (offline || !_android) {
      message?.call('当前平台暂未接入账号操作');
      return;
    }
    command('account:${jsonEncode({'op': action, ...args})}');
  }

  void _compose(int slot) {
    final c = cells[slot];
    if (c['id'] == null) return;
    account('compose', {
      'name': c['name'],
      'source': c['id'],
      'room': c['id'],
      'generation': c['generation'],
    });
  }

  Future<void> _backup(bool export) async {
    if (!_android || offline) {
      message?.call('文件选择目前仅在 Android 开放');
      return;
    }
    if (export) {
      final result = _call('export');
      if (result['error'] != null) {
        message?.call(result['error']);
        return;
      }
    }
    command(export ? 'backup:save' : 'backup:open');
  }

  Future<Json> _request(Json args) async {
    final token = ++_serial;
    final pending = _requests[token] = Completer<Json>();
    command(jsonEncode({'token': token, ...args}));
    try {
      return await pending.future.timeout(
        const Duration(seconds: 20),
        onTimeout: () => {},
      );
    } finally {
      _requests.remove(token);
    }
  }

  Future<Json?> _resolve(String input) async {
    final parsed = _call('parse', {'input': input});
    error = parsed['error'];
    if (error != null) return null;
    int? id = parsed['id'];
    if (offline) {
      for (final e in (state['catalog']['entries'] as List)) {
        if (id != null && e['room']['id'] == id) return e['room'];
      }
      error = '离线预览仅提供本地示例房间';
      return null;
    }
    if (_android) {
      id ??= (await _request({'share': parsed['short']}))['room'] as int?;
      if (id != null && id > 0) {
        final result = await _request({'room': id});
        if (result['id'] != null) return result;
      }
    } else if (id != null) {
      try {
        final info = await _provider.roomInfo('$id');
        return {
          'platform': 'bilibili',
          'id': int.parse(info.roomId),
          'alias': info.roomId == '$id' ? 0 : id,
          'uid': info.uid,
          'name': info.name,
          'title': info.title,
          'live': info.live,
          'avatar': '',
          'cover': info.cover,
          'started': info.started,
          'updated': DateTime.now().millisecondsSinceEpoch ~/ 1000,
        };
      } on Exception {
        error = '无法获取直播间信息，请检查网络或房间号';
        return null;
      }
    }
    error = '无法解析，请使用直播间房间号重试';
    return null;
  }

  Future<void> _requestAudience() async {
    if (!_android ||
        !foreground ||
        selected == null ||
        !visible ||
        state['page'] != 0) {
      return;
    }
    final cell = cells[selected!];
    final int? id = cell['id'], uid = cell['uid'];
    if (cell['state'] != 'frame' ||
        id == null ||
        uid == null ||
        uid == 0 ||
        _requestedAudience == id) {
      return;
    }
    _requestedAudience = id;
    final reply = await _request({'audience': id, 'uid': uid});
    if (_closed ||
        reply['room'] != id ||
        reply['uid'] != uid ||
        reply['onlineNumText'] is! String) {
      return;
    }
    _audience.removeWhere((key, _) => !cells.any((item) => item['id'] == key));
    _audience[id] = reply['onlineNumText'];
    for (final item in cells) {
      if (item['id'] == id && item['uid'] == uid) {
        item['audience'] = _audience[id];
      }
    }
    _changed();
  }

  Future<void> _refreshRooms() async {
    if (offline || _refreshing || _closed) return;
    _refreshing = true;
    try {
      final ids = [
        for (final e in state['catalog']['entries'])
          if (e['room']['platform'] == 'bilibili') e['room']['id'] as int,
      ];
      if (ids.isEmpty) return;
      final rooms = <Json>[];
      for (var i = 0; i < ids.length && !_closed && foreground; i += 20) {
        final batch = ids.skip(i).take(20);
        if (_android) {
          final result = await _request({'rooms': batch.toList()});
          rooms.addAll(
            result.values.whereType<Json>().where(
              (r) => batch.contains(r['id']),
            ),
          );
        } else {
          for (final id in batch) {
            if (_closed || !foreground) return;
            if (await resolve('$id') case final Json room) rooms.add(room);
          }
        }
      }
      send('refreshRooms', {
        'rooms': rooms,
        'foreground': foreground,
        'hour': DateTime.now().hour,
      });
    } finally {
      _refreshing = false;
    }
  }
}
