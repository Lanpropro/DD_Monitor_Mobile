# 开发版变更与验收

本页记录尚未发布的改动。开发版以 `develop` 为准，发布版本另查 GitHub Releases。

## 0.9.0-dev.1 · Rust + Flutter

[PR #1](https://github.com/Lanpropro/DD_Monitor_Mobile/pull/1) · [业务基线 efd4338](https://github.com/Lanpropro/DD_Monitor_Mobile/commit/efd4338a3cdc1216e81d0b6aae73495357003a3f) · [构建与验收步骤](../development/rust-flutter.md)

- 默认客户端切换到 Flutter 界面和共享 Rust 核心，覆盖直播墙、关注选位、组合与偏好。GPUI 0.8.4 保留作交互对照。新版独立保存数据，旧存档不会自动迁移。
- 本地离线检查通过。Rust 核心 134 项，加载实际核心库的 Flutter 测试 75 项，GPUI 库测试 124 项。依赖锁、Dart 格式、静态分析、Windows 入口脚本与独立副本构建通过。远端检查和合入提交见 PR。
- Android 调试包构建通过。已核对包名、版本、arm64-v8a 和 x86_64 两种架构、Rust 入口及 16 KiB 对齐。未安装到设备。
- Windows 日常入口待人工复测。更新源码后先运行 `run.cmd --flutter-build`，双击根目录 [run.cmd](../../run.cmd)。用 F6、F7、F8 切换尺寸，在关注页选空位，再选已占用位置。取消替换应保留原画面，确认替换后核对目标格和其他格。回到直播墙，从底边上滑应唤出底栏，从右缘左滑应打开选台抽屉。
- 发布前待验。记录 Android 手机和平板的安装、播放、切后台恢复及长时间多路表现。iOS 需在 macOS 上构建、签名并真机复测。真实账号与发言由用户自行验收。按[验收矩阵](../testing/acceptance.md)区分客户端与设备，旧版记录不能代替新版结果。
