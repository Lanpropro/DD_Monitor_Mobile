import 'dart:convert';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show defaultTargetPlatform, listEquals;
import 'package:flutter/material.dart';

import '../controller.dart';
import '../desktop_icon.dart';
import '../wall/wall.dart';

part 'follows.dart';
part 'rooms.dart';
part 'room_drawer.dart';
part 'mine.dart';
part 'settings.dart';

extension _PageData on MobileController {
  bool get androidNative =>
      !offline && defaultTargetPlatform == TargetPlatform.android;
  Json get catalog => state['catalog'] as Json;
  Json get prefs => state['prefs'] as Json;
  List<Json> get entries => _items(catalog['entries']);
  List<String> get groups => (catalog['groups'] as List).cast<String>();
  List<Json> get history => _items(catalog['history']?['recent']);
  Json get accounts => state['accounts'] as Json? ?? const {};
  List<Json> get sets => _items(state['combos']);
  int? slotOf(Json room) {
    if (!_supported(room)) return null;
    for (final cell in cells) {
      if (cell['id'] == room['id'] ||
          (room['alias'] != 0 &&
              cell['id'] == room['alias'] &&
              cell['id'] != null)) {
        return cell['slot'] as int;
      }
    }
    return null;
  }

  void pref(String key, dynamic value) =>
      send('prefs', {'key': key, 'value': value});
  void display(String key, dynamic value) =>
      send('catalog', {'key': key, 'value': value});
}

List<Json> _items(dynamic data) => (data as List? ?? const []).cast<Json>();
bool _supported(Json room) => room['platform'] == 'bilibili';
String _identity(Json room) =>
    '${_supported(room) ? 'B 站' : room['platform']} · ${room['id']}';
String _status(Json room) => switch (room['live']) {
  true => '直播中',
  false => '未开播',
  _ => '未知',
};
int _indexOf(MobileController c, Json room) => c.entries.indexWhere(
  (e) =>
      e['room']['platform'] == room['platform'] &&
      e['room']['id'] == room['id'],
);

void _notice(BuildContext context, String message) {
  ScaffoldMessenger.of(context)
    ..hideCurrentSnackBar()
    ..showSnackBar(
      SnackBar(content: Text(message), duration: const Duration(seconds: 2)),
    );
}

Future<bool> _confirm(
  BuildContext context,
  String title,
  String body, {
  String action = '确认',
}) async {
  return await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text(title),
          content: Text(body),
          scrollable: true,
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: const Text('取消'),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(ctx, true),
              child: Text(action),
            ),
          ],
        ),
      ) ??
      false;
}

Future<String?> _input(
  BuildContext context,
  String title, {
  String initial = '',
  String? hint,
  int limit = 20,
  bool allowEmpty = false,
}) {
  String value = initial;
  return showDialog<String>(
    context: context,
    builder: (ctx) {
      void submit() {
        if (allowEmpty || value.trim().isNotEmpty) {
          Navigator.of(ctx).pop(value.trim());
        }
      }

      return AlertDialog(
        title: Text(title),
        scrollable: true,
        content: SizedBox(
          width: 380,
          child: TextFormField(
            initialValue: initial,
            autofocus: true,
            maxLength: limit,
            maxLines: 1,
            decoration: InputDecoration(hintText: hint, counterText: ''),
            onChanged: (s) => value = s,
            onFieldSubmitted: (_) => submit(),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('取消'),
          ),
          FilledButton(onPressed: submit, child: const Text('确定')),
        ],
      );
    },
  );
}

Future<T?> _dialog<T>(
  BuildContext context,
  MobileController c,
  String title,
  WidgetBuilder body, {
  double width = 530,
}) {
  return showDialog<T>(
    context: context,
    builder: (ctx) => Dialog(
      insetPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 16),
      clipBehavior: Clip.antiAlias,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: width, maxHeight: 610),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Padding(
              padding: const EdgeInsets.only(left: 18, right: 4, top: 3),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      title,
                      style: Theme.of(ctx).textTheme.titleMedium
                          ?.copyWith(fontWeight: FontWeight.w600),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  IconButton(
                    tooltip: '关闭',
                    onPressed: () => Navigator.pop(ctx),
                    icon: const Icon(Icons.close, size: 20),
                  ),
                ],
              ),
            ),
            Flexible(
              child: ListenableBuilder(
                listenable: c,
                builder: (ctx, _) => body(ctx),
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

Widget _note(String text) => Padding(
  padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
  child: Text(text, style: const TextStyle(fontSize: 13, height: 1.55)),
);

Widget _section(String title) => Padding(
  padding: const EdgeInsets.fromLTRB(12, 18, 8, 8),
  child: Text(
    title,
    style: const TextStyle(fontSize: 14, fontWeight: FontWeight.w600),
  ),
);

Widget _line(
  String title,
  VoidCallback onTap, {
  String? value,
  IconData? icon,
}) => ListTile(
  onTap: onTap,
  leading: icon == null ? null : Icon(icon, size: 20),
  title: Text(title, style: const TextStyle(fontSize: 15)),
  subtitle: value == null || value.isEmpty
      ? null
      : Text(value, maxLines: 2, overflow: TextOverflow.ellipsis),
  trailing: const Icon(Icons.chevron_right, size: 20),
);

Widget _switch(String name, bool on, VoidCallback onTap) =>
    SwitchListTile.adaptive(
      value: on,
      title: Text(name, style: const TextStyle(fontSize: 15)),
      onChanged: (_) => onTap(),
    );

Widget _group(BuildContext context, List<Widget> children) => Padding(
  padding: const EdgeInsets.only(bottom: 10),
  child: Material(
    color: Theme.of(context).colorScheme.surfaceContainerHigh,
    borderRadius: BorderRadius.circular(12),
    clipBehavior: Clip.antiAlias,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: children,
    ),
  ),
);

Widget _photo(MobileController c, Json room, {bool avatar = false}) {
  final url = room[avatar ? 'avatar' : 'cover'] as String? ?? '';
  final name = room['name'] as String? ?? '';
  final fallback = ColoredBox(
    color: const Color(0xff243642),
    child: Center(
      child: avatar && name.isNotEmpty
          ? Text(
              name.characters.first,
              style: const TextStyle(color: Colors.white, fontSize: 16),
            )
          : const Icon(
              Icons.live_tv_outlined,
              color: Color(0xff7c9bae),
              size: 36,
            ),
    ),
  );
  if (c.offline || !url.startsWith('https://')) return fallback;
  return Image.network(
    url,
    fit: BoxFit.cover,
    cacheWidth: avatar ? 104 : 640,
    errorBuilder: (_, _, _) => fallback,
    frameBuilder: (_, child, frame, _) => frame == null ? fallback : child,
  );
}

Widget _avatar(MobileController c, Json room, {double size = 36}) => ClipOval(
  child: SizedBox.square(dimension: size, child: _photo(c, room, avatar: true)),
);

Future<int?> _newGroup(BuildContext context, MobileController c) async {
  final name = await _input(context, '新建分组', hint: '分组名称');
  if (name == null || !context.mounted) return null;
  c.send('addGroup', {'name': name});
  if (c.error != null) {
    _notice(context, c.error!);
    return null;
  }
  return c.groups.indexOf(name);
}

Future<int?> _chooseGroup(BuildContext context, MobileController c) =>
    _dialog<int>(
      context,
      c,
      '移动到分组',
      (ctx) => ListView(
        shrinkWrap: true,
        children: [
          for (final (i, name) in c.groups.indexed)
            ListTile(title: Text(name), onTap: () => Navigator.pop(ctx, i)),
          _line('新建分组', () async {
            final index = await _newGroup(ctx, c);
            if (ctx.mounted && index != null && index >= 0) {
              Navigator.pop(ctx, index);
            }
          }, icon: Icons.create_new_folder_outlined),
        ],
      ),
    );
