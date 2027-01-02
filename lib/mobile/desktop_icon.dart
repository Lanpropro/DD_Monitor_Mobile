import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_svg/flutter_svg.dart';

/// Same asset names and inline Qt paths as gpui/src/artwork.rs.
class DesktopIcon extends StatelessWidget {
  const DesktopIcon(this.name, {super.key, this.color, this.size = 22});
  final String name;
  final Color? color;
  final double size;
  static const _root = 'gpui/assets/desktop';
  static const _files = {
    'refresh': 'tabler-reload',
    'history': 'history',
    'settings': 'settings',
    'sound': 'volume-2',
    'mute': 'volume-x',
    'expand': 'maximize',
    'shrink': 'minimize',
    'comments': 'lucide-message-square-text',
    'comments-off': 'message-square-off',
  };
  static const _aliases = {
    'heart': 'follow',
    'heart-on': 'follow',
    'person': 'streamer_defaults',
    'plugins': 'functions',
    'filter': 'settings',
    'folder': 'open_folder',
    'sun': 'appearance',
    'add': 'plus',
    'swap': 'replace',
  };
  static final _paths = rootBundle
      .loadString('$_root/navigation.json')
      .then(
        (text) => <String, String>{
          ...Map<String, String>.from(jsonDecode(text)),
          'monitor': '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M5 12h4l2-4 3 8 2-4h3"/>',
          'mixer': '<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M6 10h12M6 15h12M9 8v4M15 13v4"/>',
          'layers':
              '<path d="M2 8l10-5 10 5-10 5zM2 12l10 5 10-5M2 16l10 5 10-5"/>',
          'moon':
              '<path d="M20.5 14.4A9 9 0 0 1 9.6 3.5a9 9 0 1 0 10.9 10.9Z"/>',
          'back': '<path d="M15 5l-7 7 7 7"/>',
        },
      );
  @override
  Widget build(BuildContext context) {
    final filter = ColorFilter.mode(
      color ??
          IconTheme.of(context).color ??
          Theme.of(context).colorScheme.onSurface,
      BlendMode.srcIn,
    );
    final file = _files[name];
    if (file != null) {
      return SvgPicture.asset(
        '$_root/$file.svg',
        width: size,
        height: size,
        colorFilter: filter,
      );
    }
    return Center(
      widthFactor: 1,
      heightFactor: 1,
      child: SizedBox.square(
        dimension: size,
        child: FutureBuilder(
          future: _paths,
          builder: (context, data) {
            final path = data.data?[_aliases[name] ?? name];
            if (path == null) return const SizedBox.shrink();
            final fill = name == 'heart-on' || name == 'more'
                ? 'black'
                : 'none';
            return SvgPicture.string(
              '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="$fill" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">$path</svg>',
              colorFilter: filter,
            );
          },
        ),
      ),
    );
  }
}
