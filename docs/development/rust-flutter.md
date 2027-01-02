# Rust + Flutter 移动端开发与验收

当前开发入口为 [lib/main.dart](../../lib/main.dart)。Flutter 负责页面、触摸、选择和弹窗。Rust 保存位置、组合、关注、筛选、手势偏好和每路播放意图。两端使用同一份 [Rust 业务源码](../../gpui/src)，新版 [核心库](../../rust/src/lib.rs) 通过模块路径引用，无需构建 GPUI 界面依赖。

## 如何运行

使用 Flutter 3.47.9、Dart 3.13.7 与 Rust stable。Windows 预览使用 x64 MSVC，准备好 Visual Studio C++ 构建工具、Windows SDK、CMake、JDK，并确保 Flutter 能创建插件链接。Android 使用 JDK 21、SDK 36、NDK 28.2.13676358 和 CMake 3.22.1。将 Flutter、Cargo 加入 PATH，按主机设置 ANDROID_HOME 和 JAVA_HOME。首次解析依赖需要网络。

| 入口 | 行为 |
| --- | --- |
| `run.cmd --flutter-build` | 在 Windows 构建调试预览。Flutter 未识别完整 VS 工作负载时，可使用 SDK 中的 CMake 3.22.1 和已安装的 VS 2022 编译工具。 |
| 双击根目录 [run.cmd](../../run.cmd) | 统一的 Windows 离线验收入口，与 `run.cmd --flutter-preview` 等效。首次运行使用四个本地示例，其中两个在墙上。后续沿用离线存档。 |
| `run.cmd --flutter-live` | 打开同一程序的匿名实播模式。首次使用公开房间 55 和 999，全局静音。预览会访问直播平台。 |
| `run.cmd --flutter-arm64` | 仅构建 Android ARM64 调试包并检查包名、库、架构、符号及对齐。 |
| `run.cmd -d <设备ID>` | Flutter 在指定设备部署并运行新版入口。 |
| `run.cmd --gpui-preview` | 保留的 GPUI 离线对照。 |

每次交付前，开发者在移动端主工作区运行 `run.cmd --flutter-build` 刷新固定目录，然后通过根目录 `run.cmd` 验收。双击优先启动上次构建的版本，缺少程序、核心库、Flutter 运行库或界面资源时才触发构建。源代码改动后需重新构建。不要把临时构建目录作为日常验收入口。

Windows 程序位于 `build/windows/x64/runner/Debug/ddmonitor.exe`，依赖同目录的核心库、播放库和 data 目录。按 F6、F7、F8 切换平板横屏、竖屏和手机窗口，Esc 关闭弹层或退出全屏。Windows 预览分开使用 `dd-flutter-offline` 和 `dd-flutter-live` 两个数据目录。默认在应用支持目录下，可用环境变量 `DDM_DATA` 指定独立的测试根目录。

Android 8.0 起，应用 ID 为 `io.github.lanpropro.ddmonitor.flutter`。新版使用自身的应用私有目录。首次进入空白 1+5 画面墙。GPUI 和早期 Flutter 的存档、账号不会被自动复制。可在 Android 的「我的 → 数据同步」手动导入、导出。默认导出明文关注、组合、布局和弹幕过滤规则，妥善保管文件。导入前核对项目数量，冲突时保留已有关注设置。旧版 GPUI 安装包及 App 数据请保留到验收完成。

```powershell
rustup target add aarch64-linux-android x86_64-linux-android
flutter pub get --enforce-lockfile
flutter build apk --debug --target-platform=android-arm64,android-x64 --no-pub
./android/tests/check-apk.ps1 -Apk build/app/outputs/flutter-apk/app-debug.apk -Abi 'arm64-v8a','x86_64'
```

Android 由 Gradle 按实际 ABI 调 Cargo 编译。Rust 构建目录在 `build/app/rust`，产物随 Flutter 调试 APK 一起打包。不要在源码目录手动放置旧的原生库。该 APK 用于开发验证。

iOS 需在 Mac 上使用 Xcode。准备 `aarch64-apple-ios` Rust 目标，在工程根目录执行 `flutter pub get --enforce-lockfile` 和 `flutter build ios --release --no-codesign`。Runner 构建阶段会编译和链接原生 Rust 库。通过 RunnerTests 检查桥接符号和亮度恢复，在设备上检查 HLS 首帧、多路混音、旋转和后台返回。模拟器构建另需与主机相符的 Rust 目标。

## 模块与约束

- [会话入口](../../rust/src/session.rs) 接收操作和平台事件，返回界面状态和播放器清单。每个进程维护一个会话。按直播间编号和请求代数丢弃失效回调，布局变化时保留可复用的播放实例。Rust 与 Flutter 之间传递控制数据，视频帧不经过 JSON。
- [Flutter 控制器](../../lib/mobile/controller.dart) 管理临时显示、超时和后台保存。[平台通道](../../lib/mobile/platform.dart) 处理播放器状态、物理键、亮度、Android 账号及文件选择。[界面](../../lib/mobile/shell.dart) 使用 [墙](../../lib/mobile/wall/wall.dart)、[关注和我的](../../lib/mobile/pages/pages.dart) 和 Qt 来源的图标。
- Android 共用 [Media3 播放会话](../../gpui/android/VideoSession.java)。Flutter 透明图层位于视频上方。密钥和登录操作留在 Android 端。物理键仅在全屏或本路音量浮层开启时调整单路，弹窗打开期间恢复系统处理。iOS 和 Windows 使用 [独立播放器适配](../../lib/mobile/video.dart)，分别为 AVPlayer 和 media_kit。iOS 实体音量键保持系统音量，单路音量通过手势和混音面板调整，暂不支持独立左右声道。
- 移动端全屏默认左侧上下滑调亮度，右侧调本路音量，可在手势设置修改。Windows 仅用于预览，不调显示器亮度。Android 提供弹幕、账号、系统画中画、诊断和文件入口。Windows 和 iOS 仍缺少这些原生能力。REC、礼物等未接入的操作保留提示。
- [桥接配置](../../flutter_rust_bridge.yaml) 锁定 flutter_rust_bridge 2.13.0。只在接口变更时使用相同版本的 flutter_rust_bridge_codegen 及 cargo-expand，执行 `flutter_rust_bridge_codegen generate` 并检查生成差异。升级桥接库时同步检查 iOS 链接选项。
- 原型界面保存在 [legacy_main.dart](../../lib/legacy_main.dart)，旧的 `integration_test/watch_test.dart` 只覆盖历史原型。

## 自动检查

```powershell
cargo test --locked --manifest-path rust/Cargo.toml
cargo test --locked --manifest-path gpui/Cargo.toml --lib
cargo build --locked --manifest-path rust/Cargo.toml
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'rust/target' }
$env:DDM_TEST_CORE = (Resolve-Path "$target/debug/ddmonitor_core.dll").Path
dart format --output=none --set-exit-if-changed lib test integration_test
flutter analyze --no-pub
flutter test --no-pub
git diff --check
```

`test/mobile/bridge_test.dart` 使用真实的核心库和临时数据，未设 `DDM_TEST_CORE` 时跳过。Linux 使用对应的 libddmonitor_core.so。Windows 可设置 `DDM_TEST_CAPTURE` 指向已有目录，输出离屏截图。平台消息测试只验证消息处理和路由。共享源码的未使用项可能产生编译警告。

Windows 入口有改动时另运行 `powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/test-windows-entry.ps1`。它用临时替身检查双击、离线、实播和设备参数分发，以及构建失败时的退出状态，不连接直播平台。

## 手工验收

1. 双击移动端根目录 [run.cmd](../../run.cmd) 打开离线预览。首次显示底栏，等它收起。点画面、点「＋ 添加直播间」或从右边缘左滑，底栏都应保持隐藏。关掉抽屉后从窗口底边向上拖出 Dock，第二次上滑不改变窗口、音量或画面。核对右侧只有「混音」，点入可切换全局静音。长按相邻画面的边缘，出现蓝色指示后拖动，日常观看时不显示分隔手柄。
2. 打开「布局」，依次检查普通预设、九格、十六格、等比十六格及组合。切换到更少的格子前核对将移出的房间，取消应保留原墙。旋转后检查当前方向的预设与横屏恢复。
3. 调整一格音量，再全屏并返回，其他格的音量值保持。Android 真机另查墙上物理键、长按喇叭后的临时模式、全屏物理键和退出后的系统行为。
4. 在「关注」搜索、移动分组、选择位置。检查「我的」手势设置与组合。重启后核对布局、音量和关注。匿名实播单独检查首帧、等待、刷新及全屏返回。
5. 真机检查底边上滑唤出 Dock，随后使用系统手势回桌面。Android 分别从系统手势区和它上方起滑，记录系统和应用分别接收哪一次手势。iOS 核对 Dock 显示、弹层打开和进入全屏时已归还底边手势。还需验证多路持续播放、触控和亮度、音频焦点、后台恢复、散热与耗电。预览和自动测试不代表手机或平板已经通过这些项目。
