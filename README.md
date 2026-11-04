# DD Monitor Mobile

Android 与 iOS 共用 Dart 界面、布局、关注状态与匿名 B站取流逻辑。

独立仓库：https://github.com/Lanpropro/DD_Monitor_Mobile

由 [DD_Monitor_CE](https://github.com/Lanpropro/DD_Monitor_CE) 的 `mobile/` 拆分，后续移动端开发、Issue 与 PR 均在本仓库进行。迁移来源与历史映射见 [docs/migration.md](docs/migration.md)，贡献流程见 [CONTRIBUTING.md](CONTRIBUTING.md)。
播放器通过 video_player 使用 Android Media3 / iOS AVPlayer。

## 开发与验收

### 视觉参考

平板样式参考 [keleus/BewlyCat](https://github.com/keleus/BewlyCat) 的
`src/styles/variables.scss`、`src/styles/segmentControl.scss`、`src/components/Dock/Dock.vue`、
`Button.vue`、`Input.vue`、`Dialog.vue`：中性灰层次、青蓝强调、12圆角卡片、8圆角输入与按钮、
胶囊筛选和独立圆形Dock图标。界面用Flutter独立实现，没有打包扩展或复制其Vue组件、图标和品牌资源。
为触屏保留至少44逻辑像素的按钮区域；蓝色主按钮使用深色文字以保证对比度。
关注保留本项目的整张直播封面大卡片、空间选位；Dock仍然5秒闲置收起，空位不显示标注。

沿用来源仓库的 LGPL-2.1 许可证，见 [LICENSE](LICENSE)。
