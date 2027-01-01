# DD 监控室移动端开发手册

**第一版产品与工程基线 · Q1–73**　[从需求开始](product/requirements.md) · [查看里程碑](product/roadmap.md) · [执行验收](testing/acceptance.md)

在小屏幕上看清正在播放的房间，在需要时快速换人、换布局、换声音，再回到刚才的位置。先做 Android 平板，兼顾手机横竖屏，后续验证 iOS。

> **当前开发版**　默认入口采用 Rust + Flutter。见[构建与验收](development/rust-flutter.md)。下方 GPUI 和历史原型资料用于对照。

> **GPUI 试用版**　[0.8.4 Android 平板试用指南](testing/tablet-pilot.md)涵盖游客直接观看、关注选位、画面内控制和在 B 站发言。旧本机账号可继续使用。普通构建隐藏开发样例。[专项验收](testing/acceptance.md)区分本版离屏绘制、匿名接口、旧版设备记录和真机待验项。此前[四路短测及中断](testing/performance.md)不替代两小时长测或 ARM64 真机验收。下方原型图仅供对照。

> **原型基线**　[16ad818](https://github.com/Lanpropro/DD_Monitor_Mobile/commit/16ad818ee9c20e3ca24a0c68551a6b9784575f6e) 的 Rust + GPUI 包是 x86_64 平板离线交互实验。已有三种导航和 11 种布局，只有导航选择跨进程保存。图中是静态演示，独立「插件」「设置」仍在。目标首屏导航为「直播墙、关注、我的」，兼容的独立插件页由用户固定。

![平板模拟器中的 GPUI 画面墙，四张本地插图，仅演示控件与导航](assets/wall.png)

## 下一步怎么做

| 读者 | 先读 | 交付物 |
| --- | --- | --- |
| 维护者 | [定位](product/vision.md) · [决策表](product/requirements.md) · [分期与试用](product/roadmap.md) | 选定本批范围与开放测试节点 |
| 设计与交互 | [原则](design/principles.md) · [我的双栏设计稿](features/profile.md) · [组件](design/components.md) | 0.2 公共控件、三入口与个人中心 |
| 播放工程 | [技术验证](architecture/player.md) · [平台](architecture/platform.md) · [性能](testing/performance.md) | 0.3 ARM 平板实播和视频叠加验证，记录路线结论 |
| 开发与测试 | [复测入口](development/contributing.md) · [28 项验收](testing/acceptance.md) · [发布](development/release.md) | 复现记录、缺陷边界、实际包与证据 |

设计与播放两条线并行。真实播放方案经验证、维护者确认后再考虑归档 Flutter。版本号是排期参考，开放测试没有固定日期。

## 完整索引

### 产品决策

- [产品定位与边界](product/vision.md)
- [需求与决策索引](product/requirements.md)
- [里程碑与开放测试](product/roadmap.md)

### 架构与数据

- [客户端架构与责任边界](architecture/overview.md)
- [真实播放验证方案](architecture/player.md)
- [平台适配](architecture/platform.md)
- [插件契约](architecture/plugins.md)
- [本地数据与迁移](architecture/storage.md)
- [备份、导入与局域网同步](architecture/synchronization.md)

### 设计系统

- [移动端设计原则](design/principles.md)
- [颜色、文字和几何](design/tokens.md)
- [控件库与开发版展示中心](design/components.md)
- [动效与触觉反馈](design/motion.md)
- [手势与触摸冲突](design/gestures.md)

### 功能规格

- [一级导航与页面返回](features/navigation.md)
- [直播墙与原位选人](features/live-wall.md)
- [布局、网格与旋转恢复](features/layouts.md)
- [播放控制与资源策略](features/player.md)
- [混音、声音跟随与独听](features/audio.md)
- [直播间组合与历史](features/combinations.md)
- [关注与主播管理](features/follows.md)
- [我的 · 平板个人中心](features/profile.md)
- [设置分类与覆盖优先级](features/settings.md)
- [游客、账号与平台跳转](features/accounts.md)
- [主播监控与专属设置](features/streamer-monitor.md)
- [弹幕与互动](features/danmaku.md)
- [功能中心与插件商店](features/plugins.md)

### 测试与诊断

- [功能验收矩阵](testing/acceptance.md)
- [性能与稳定性验收](testing/performance.md)
- [开发者模式与诊断](testing/diagnostics.md)

### 开发与交付

- [开发约定与复测入口](development/contributing.md)
- [开放测试、更新与发布](development/release.md)

## 阅读和维护

- 已有实验以[当前实现说明](../gpui/README.md)与实际提交为准。提到目标版本、候选、建议、待验证的条目都不能当作验收结果。
- 产品决定变更时先更新决策表，再修改对应功能、状态图和用例。需验证的技术问题保留实验条件和失败证据。
- 直播墙与关注页配图为模拟器截图。个人中心、设置、主播监控和弹幕浮窗为设计稿，使用虚构数据和项目自制插图。
- [独立仓库迁移](migration.md) · [根目录说明](../README.md) · [贡献指南](../CONTRIBUTING.md)
