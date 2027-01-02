import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:media_kit/media_kit.dart';
import 'package:path_provider/path_provider.dart';

import 'mobile/controller.dart';
import 'mobile/shell.dart';
import 'mobile/generated/frb_generated.dart';

Future<void> main(List<String> arguments) async {
  WidgetsFlutterBinding.ensureInitialized();
  try {
    if (Platform.isAndroid || Platform.isIOS) {
      await SystemChrome.setEnabledSystemUIMode(SystemUiMode.immersiveSticky);
    }
    final live = Platform.isWindows && arguments.contains('--live');
    final offline = Platform.isWindows && !live;
    final seed = offline
        ? 'offline'
        : live
        ? 'live'
        : '';
    if (live) MediaKit.ensureInitialized();
    final library = Platform.isIOS
        ? ExternalLibrary.process(iKnowHowToUseIt: true)
        : ExternalLibrary.open(
            Platform.isWindows
                ? '${File(Platform.resolvedExecutable).parent.path}/ddmonitor_core.dll'
                : 'libddmonitor_core.so',
          );
    await RustLib.init(externalLibrary: library);
    final root = Platform.isAndroid
        ? (await const MethodChannel('ddmonitor/platform')
              .invokeMethod<String>('dataDir'))!
        : Platform.environment['DDM_DATA'] ??
              (await getApplicationSupportDirectory()).path;
    final controller = MobileController(offline: offline);
    controller.open(
      Platform.isAndroid
          ? root
          : '$root/dd-flutter${seed.isEmpty ? '' : '-$seed'}',
      seed,
    );
    runApp(MonitorShell(controller: controller));
  } catch (e) {
    debugPrint('DD Monitor startup error: $e');
    runApp(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: Text(
              e is StateError ? e.message : '无法启动 DD Monitor，请检查本地核心和应用文件',
            ),
          ),
        ),
      ),
    );
  }
}
