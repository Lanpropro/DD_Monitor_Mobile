# 开发与贡献

当前默认客户端使用 [Rust + Flutter](docs/development/rust-flutter.md)，保留 GPUI 作为交互对照。移动端的 Issue、分支与 PR 均提交到本仓库，不再提交到 DD_Monitor_CE。

- 日常开发基于 `develop`，功能与修复使用 `function/<简短英文名称>`，PR 面向 `develop`；准备发布时通过 PR 合入 `main`。
- 同一功能的反馈追加到尚未合入的 PR。适用的本地检查和 GitHub 检查通过后即可合入 `develop`。在[开发版记录](docs/releases/UNRELEASED.md)列出待验项，合入后核对远端提交，使用日常入口交付人工验收。后续修复另开关联 PR。
- 真机验收单独记录。发布 PR 合入 `main` 前，在最终候选上完成目标平台构建、相关真机验收和完整回归，核对版本、源码与产物。保留共享历史，撤销使用 `revert`，不强推共享分支。
- 开始前检查当前目录、分支和 `git status --short`；每个完成的改动更新相关测试、验证并单独提交，只暂存本次文件。
- Rust 构建遵循[清理与归档要求](docs/development/build-storage.md)。预览数据和签名文件可能与构建产物共处，禁止整目录清空。
- Rust + GPUI 按[开发与复测入口](docs/development/contributing.md)检查。Windows 离线预览用 `run.cmd --gpui-preview`，匿名实播用 `run.cmd --gpui-live`，USB 真机投屏用 `run.cmd --gpui-mirror`。指定平板模拟器用根目录 `run.cmd --gpui`，ARM64 调试包仅构建用 `run.cmd --gpui-arm64`，内部试用包仅构建用 `run.cmd --gpui-pilot`。分项记录设备、源码、安装包和实际结果。真实账号和发言由用户自行验收。
- 新版 Flutter 客户端交付前从移动端主工作区执行 `run.cmd --flutter-build`，核对固定目录的 Rust 库和 Flutter 界面资源。Windows 人工验收统一双击仓库根目录 `run.cmd`，不交付临时目录启动脚本。其他系统可使用 `flutter run`。设备 ID 用 `flutter devices` 查询。按[开发与验收文档](docs/development/rust-flutter.md)构建 Rust 动态库并设置 `DDM_TEST_CORE`，让自动化测试覆盖真实桥接。
- 运行 `flutter pub get --enforce-lockfile`、`dart format --output=none --set-exit-if-changed lib test integration_test`、`flutter analyze`、`flutter test` 和 `git diff --check`。
- 旧原型播放或交互调整还需执行 `flutter test integration_test/watch_test.dart -d <设备ID>`；此测试匿名访问公开房间，停播或网络故障可能导致失败，不读取真实账号或发送弹幕。
- Android 构建使用 `flutter build apk --debug --target-platform=android-arm64,android-x64`。iOS 构建与签名需要 macOS/Xcode；模拟器不能替代手机、平板真机性能验收。
- 具体卡顿与故障先采集真实复现、对应代码路径和耗时，再针对性修复；合成测试仅作为功能回归。
- 个人账号、Cookie、SDK路径、缓存、构建产物、签名密钥和本机插件不提交。沿用 LGPL-2.1 许可证。

依赖版本、功能范围与人工验收步骤见 [README.md](README.md)。
