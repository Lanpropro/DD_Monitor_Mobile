# 开发约定与复测入口

> 仅在 DD_Monitor_Mobile 仓库工作。基础规则见[贡献指南](../../CONTRIBUTING.md)，旧端拆分见[迁移记录](../migration.md)。

构建前确认输出路径，收尾核对临时副本与验收基线。交接或空间不足时按[清理与归档要求](build-storage.md)先盘点。

## 选择正确的入口

默认开发版使用 [Rust + Flutter](rust-flutter.md)，下面的 GPUI 命令专用于原生对照和共享模块回归。

先核对当前目录、分支、未提交文件与远端基线。历史上 GPUI 位于 `function/gpui-prototype`，基线为 `16ad818`。尚未集成实验的分支可能没有下列入口，不能将 Flutter 启动成功当作 GPUI 验收。

```powershell
git status --short --branch
git fetch origin develop
git log -1 --oneline
cargo fmt --manifest-path gpui/Cargo.toml --check
cargo test --locked --manifest-path gpui/Cargo.toml --lib
git diff --check
```

Windows 预览另执行 `cargo test --locked --manifest-path gpui/Cargo.toml --features windows-preview --lib` 和 `run.cmd --gpui-preview`。涉及实播的改动另按[实播验收步骤](../testing/acceptance.md)运行 `run.cmd --gpui-live`，记录真实流的结果。真机脚本回归用 `powershell.exe -NoProfile -ExecutionPolicy Bypass -File gpui\tests\mirror.ps1`，运行时不会连接设备。投屏、安装和 ARM64 网页实验流程见[开发说明](../../gpui/README.md)。

仅制作 ARM64 内部试用包时执行 `run.cmd --gpui-pilot`。这个入口不启动模拟器，也不向设备安装。按[试用包核对](release.md)检查最终 APK，并附[试用说明](../testing/tablet-pilot.md)。

需要设备验收时，实验包在[构建环境](../../gpui/README.md)齐备、指定平板模拟器启动后，从根目录执行下列命令。

```powershell
.\run.cmd --gpui
```

[持续集成](../../.github/workflows/flutter-checks.yml)在 Linux 检查 Flutter 依赖锁、格式与静态分析，测试并构建 Rust 核心，再加载动态库运行 Flutter 离线测试。涉及 GPUI 或共享模块时另跑上面的 GPUI 检查。平台构建与真机表现另记。

核对日常工作区已包含合入提交。更新 Windows 代码后先执行 `run.cmd --flutter-build`，再双击根目录 [run.cmd](../../run.cmd) 复测离线预览，避免复用旧产物。独立副本只用于专项检查。纯文档检查链接、实际基线和差异。

## 变更与证据

- 新功能从 `develop` 建立 `function/` 分支，关联反馈追加到未合入的同一 PR。只暂存本批文件，单独提交。按[贡献指南](../../CONTRIBUTING.md)检查通过后合入开发版。
- 视图、协调、协议和数据校验分开。改动前标明状态所有者、生命周期与回调取消点。先写可验证结果，再实现与复测。
- 变更需求先更新[决策索引](../product/requirements.md)，连同模块规格、用例和路线状态维护。已实现要注明提交和设备，不用概念图替代设备证据。
- 不提交账号、本机配置、密钥、工具、缓存、原始日志或安装包。自动化不读取私人账号，不发送真实弹幕。仅使用经确认可公开的演示截图。
- 在[开发版记录](../releases/UNRELEASED.md)关联 PR 和源码提交，分开记录自动检查、Windows 日常入口和真机结论。真机记录包含设备型号、系统、构建、操作、预期、实际与证据。未执行的项目标为待验，发布前按最终候选复核。

[返回开发文档](../README.md)
