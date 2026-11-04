# 移动端独立仓库迁移

来源仓库：[Lanpropro/DD_Monitor_CE](https://github.com/Lanpropro/DD_Monitor_CE)。迁移基线为 `acf9572733e694819c31698c646951a245f19540` 下的 `mobile/`。

使用 `git subtree split --prefix=mobile` 提取该分支的4条移动端提交，保留作者、时间和提交说明。每条提取提交的根 tree 与对应原提交的 `mobile/` tree 完全相同。由于路径与父提交关系改变，提交编号发生变化。

| 原仓库提交 | 新仓库提交 |
| --- | --- |
| `2d79da03c6cb75af193eb4ca417e786d88b8ca51` | `e6a02b0a2130c745e54d23881805194ba65cb363` |
| `3a23cdb4f4d6a0776bf95050767670c577039ffc` | `f46b7df86299f04fa13451618f710547eeba521b` |
| `dbbc1726af4efdf7fbd7c6921a225d17906deb28` | `906e3039576f47bd2e9c1aa1f2cd14c82b86957e` |
| `acf9572733e694819c31698c646951a245f19540` | `61af31821a2cb753bfbb191de21f03fe8b4c99ba` |

移动端工程现位于仓库根目录：`lib/`、`test/`、`integration_test/`、`android/`、`ios/`。不包含桌面 Python/Qt 源码、桌面插件、真实账号、本机配置、SDK、缓存或 APK。保留原仓库 LGPL-2.1 许可证。

迁移后的首次维护提交仅补充独立仓库的 README、开发贡献说明、根启动入口、Git 属性和 Flutter CI；业务源码、平台工程与测试与迁移基线一致。旧 Kotlin/Chaquopy 原型仍保留在桌面仓库历史。

日常启动从旧移动工作树的 `run.cmd --mobile` 改为本仓库根目录 `run.cmd`，或使用 `flutter run`。其他 Flutter 命令也在根目录执行。构建不依赖旧工作树或桌面仓库。

本仓库采用 `develop` 日常开发与 `function/<名称>` 功能分支，移动端 Issue/PR 只提交到本仓库。旧仓库 PR #156 由迁移替代，关闭而不合并；旧历史保留供追溯。

Windows 可以构建与验证 Android；iOS 仍需 macOS/Xcode。模拟器通过不代表手机、平板真机性能通过。当前弹幕接收与插件商店尚未接入。
