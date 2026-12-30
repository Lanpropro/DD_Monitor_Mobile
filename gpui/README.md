# Rust + GPUI 平板交互实验

从仓库根目录执行 `run.cmd --gpui` 可独立构建、安装并启动 `io.github.lanpropro.ddmonitor.gpui`。默认 `run.cmd` 仍启动原客户端。实验只做 Android x86_64 平板演示，视图按 Qt 桌面版的状态浮标、房间名、右上角操作组、底部播放控制和布局缩略图设计，触摸区域做了放大。为了直接比较四张封面的构图，启动默认四分。

## 怎么比较

进入「我的 → 设置 → 外观与导航」，直接切换样式并保留当前位置。首次启动默认使用贴底工具栏。所选导航样式写入应用私有目录，重启后会恢复，读取失败则使用默认样式。主题、收起偏好与常用模块编排同样保存在本机。播放墙仍为临时演示。

| 方案 | 观察重点 |
| --- | --- |
| 贴底工具栏 | 画面为导航让出一行，左侧切换布局，右侧查看路数。点关注进入独立页面，底栏隐藏后恢复满屏。 |
| 关注抽屉 | 点关注展开横向封面，保留后面的直播墙。点空白处或再次点关注可收起。 |
| 顶部页签 | 居中点选直播墙、关注或我的。当前页有蓝色下划线。关注使用独立大卡片页。直播墙占满屏幕，左下角保留布局入口。 |

1. 轻触任一画面，检查左上角房间名，右上角画质、刷新、移除，下方暂停、声音、弹幕、全屏。停手 5 秒观察收起，再轻触唤回。
2. 点左下角布局图标或布局名，在 11 种预设中选九分。长按有内容的画面约一秒，再拖到另一格交换或移动。缩小布局会清掉超出范围的本地预览。
3. 点关注，选一张演示封面，在布局缩略图点空位直接放置，点已占位置需再次确认。全屏可以原路返回。
4. 依次选择三种导航，每次选择后结束应用进程再启动。轻触唤回导航，检查样式及关注入口是否与选择一致。
5. 选顶部页签，暂停第一格并连续切换页面，回墙后核对选中位置、布局和暂停状态。进入全屏时页签隐藏，退出后恢复。关闭自动收起后在墙上等 5 秒，导航和控件应保持可见。系统关闭动画时也应能直接切换。
6. 在九分布局中检查第一排的房间名与画质、左下格的播放控制。把画面拖到页签或左下布局按钮上松手，应取消放置。

## 0.2 个人中心

- 左侧游客资料与分组菜单，右侧常用功能和设置详情。点编辑可调整三个演示模块的显示和顺序，取消不写入。
- 「功能中心 → 控件展示中心」用本机样例检查小宽度、放大字号、深浅背景和开关。样例不更改个人偏好。
- 「设置 → 外观与导航」支持切换深浅色、三种导航、交换前两项、显示文字、自动收起及 5/10/15 秒。「手势与触觉」可减少动效。
- 当前仅实现阶段内入口。历史、组合、账号、同步和插件尚无真实数据。后续继续验证窄屏滚动、系统字体及辅助功能。

## 设计依据

沿用桌面端[界面设计](https://github.com/Lanpropro/DD_Monitor_CE/blob/develop/docs/features/interface-design.md)和[控件动效对照](https://github.com/Lanpropro/DD_Monitor_CE/blob/develop/docs/development/ui-contribution.md)。平板把页面入口放在顶部或底部，格内操作仍跟随选中的画面。顶部页签使用 52 逻辑像素高的触摸区和主题色下划线。切入关注、我的时仅正文从右侧偏移 16 逻辑像素进入，时长 160 毫秒。返回直播墙直接显示原位画面。设置页使用冷灰底色、12 逻辑像素圆角卡片和 44 × 26 开关，整行可点。

## 构建环境

使用 Windows x64、Visual Studio C++ 构建工具、Rust MSVC 工具链与 rustfmt，加入 `x86_64-linux-android` 目标。验证环境为 Rust 1.101、JDK 21、Android SDK Platform 36、Build Tools 36.0.0、NDK 28.2.13676358。设置 `ANDROID_HOME`、`JAVA_HOME`，并让 Cargo 在 PATH 中。可通过 `ANDROID_NDK_HOME`、`CARGO_TARGET_DIR` 指定 NDK 和输出目录。

先启动名为 `DDMonitor_Tablet_API36` 的 x86_64 AVD。验证分辨率为 2560 × 1600，密度 320。模拟器 37.2.12 的 SwiftShader Vulkan 路径曾在给对象设置调试名时崩溃，关闭对应的 wgpu 调试标志后仍有首帧停留。实测使用 Lavapipe 能正常更新画面。运行前在独立终端启动模拟器并等待系统就绪。

```powershell
& "$env:ANDROID_HOME\emulator\emulator.exe" -avd DDMonitor_Tablet_API36 -gpu lavapipe -no-snapshot-load -no-snapshot-save
```

回到仓库根目录执行以下命令。

```powershell
cargo fmt --manifest-path gpui/Cargo.toml --check
cargo test --locked --manifest-path gpui/Cargo.toml --lib
.\run.cmd --gpui
```

`run.ps1` 负责核对设备、交叉编译和安装。 `package.ps1` 将 NativeActivity 和动态库打成调试 APK 并检查签名、对齐。默认输出为 `gpui/target/apk/ddmonitor-gpui.apk`，设置了 `CARGO_TARGET_DIR` 时位于该目录的 `apk` 下。

## 边界

使用 GPUI 0.3.0 和固定版本的社区平台层 [gpui-mobile](https://github.com/itsbalamurali/gpui-mobile/tree/311927178ddaf611a997b2f0db39483d9f093350)。`src/viewer.rs` 处理视图、触摸和闲置计时，`src/layout.rs` 统一布局几何，`src/model.rs` 管理演示状态，`src/preference.rs` 读写导航样式，`src/artwork.rs` 绘制内嵌 SVG。

四张原创插图均为本地静态封面。APK 无联网权限，播放、音频、画质、刷新和弹幕仅改变演示状态。功能中心和插件商店在个人中心。未连接真实直播，未实现系统无障碍桥接、账号、播放状态持久化、分隔线调节或插件加载。手机、ARM、iOS 和实际多路解码性能不在本轮验证范围。
