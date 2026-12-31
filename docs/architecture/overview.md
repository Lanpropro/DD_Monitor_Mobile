# 客户端架构与责任边界

> 技术方案 · Q2、Q62、Q70。以下是拟议分工。当前可运行范围见[实验说明](../../gpui/README.md)。

## 证据基线

| 实现 | 入口 | 现有证据 | 不能据此推断 |
| --- | --- | --- | --- |
| Rust + GPUI 0.8.4 | `run.cmd --gpui-pilot` | ARM64 试用构建入口、匿名 B 站解析、[画面与操作](../testing/tablet-pilot.md)离屏回归 | 设备播放、系统跳转与更新安装 |
| Rust + GPUI 0.8.3 | `run.cmd --gpui` | Android 模拟器真实直播、关注、弹幕、组合、迁移与画中画。见[验收范围](../testing/acceptance.md) | 真机多路稳定性、身份交互实测、iOS 播放或发布结论 |
| Rust + GPUI 16ad818 | `run.cmd --gpui` | 模拟器内静态演示、触摸、三种导航、导航偏好 | ARM 真机播放、系统无障碍、iOS 合成或发热 |
| Flutter 保留线 | `run.cmd` | 独立工程与[匿名双路测试](../../integration_test/watch_test.dart) | 其视频路径可直接迁到 GPUI，或 UI 设计继续沿用 |

[viewer.rs](../../gpui/src/viewer.rs) 与其子模块负责绘制、计时和触摸，[model.rs](../../gpui/src/model.rs) 维护墙意图和状态，[layout.rs](../../gpui/src/layout.rs) 计算矩形，[playback.rs](../../gpui/src/playback.rs) 建立输出与回调映射。[Android 播放会话](../../gpui/android/VideoSession.java) 持有实际播放器。[偏好](../../gpui/src/preference.rs)、[名册](../../gpui/src/catalog.rs)和[墙快照](../../gpui/src/snapshot.rs)各自维护私有数据，跨文件导入使用回滚副本。详见[模块说明](../../gpui/README.md)。

## 目标数据流

```mermaid
flowchart TB
    UI["GPUI 页面与控件"] -->|用户意图| Core["Rust 会话协调与业务规则"]
    Core -->|只读状态| UI
    Core --> Catalog["关注、监控与配置"]
    Core --> Wall["墙、布局和声音路由"]
    Wall --> Session["每路独立播放会话"]
    Session --> Source["直播源适配器"]
    Session --> Output["平台播放器桥接"]
    Output --> Native["Android 或 iOS 视频输出"]
    Catalog --> DB["本地存储与迁移"]
    Catalog --> Identity["平台身份与会话凭据"]
    Source --> Identity
```

| 所有者 | 唯一负责的状态 | 边界 |
| --- | --- | --- |
| 界面 | 临时菜单、焦点、滚动和手势进度 | 不持有登录凭据，不在重绘时发起取流 |
| 墙协调器 | 物理格位、会话引用、选中格、全屏、旋转暂存 | 通过动作改变映射，避免按列表索引错认房间 |
| 每路会话 | 房间、请求代次、画质、重试、用户暂停 | 接收平台事件，拒绝过期回调，结束时释放资源 |
| 声音控制 | 基础参数、独听和临时覆盖 | 唯一计算实际输出的地方，规则见[声音](../features/audio.md) |
| 平台适配 | 鉴权、取流、消息与错误映射 | 插件仅拿到授权接口，不直接操纵窗口或其他会话 |
| 数据服务 | 数据版本、事务、导入与冲突 | 不把运行时解码对象序列化 |

## 开工顺序

设计线先把主题、页签、个人中心和选位组件从演示状态中分离。播放线先实现一个可测的匿名房间到视频输出的闭环。两线以房间键、会话标识、视频矩形、用户动作与只读状态连接。第一次联调必须用真实播放检查遮挡和命中。

跨线程事件带会话 ID、代次和事件类型，经单一路径更新状态。关闭页面只释放页面资源，关闭播放会话才取消取流、计时和解码。异步结果不得复活已移除房间。

**定型条件**见[播放器验证](player.md)。在此之前保留旧工程的可构建性。若新的合成方案仍不可用，记录失败设备和证据，再决定是否改用原生视图承载局部界面。

[返回开发文档](../README.md)
