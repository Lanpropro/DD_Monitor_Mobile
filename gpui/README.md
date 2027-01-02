# Rust + GPUI 平板试用

从仓库根目录执行 `run.cmd --gpui` 可独立构建、安装并启动 `io.github.lanpropro.ddmonitor.gpui`。默认 `run.cmd` 启动 [Rust + Flutter 客户端](../docs/development/rust-flutter.md)。Android 平板开发预览提供 x86_64 与 ARM64 两种独立 APK，视图按 Qt 桌面版的状态浮标、房间名、右上角操作组、底部播放控制和布局缩略图设计，触摸区域做了放大。首次横屏启动默认使用空白的主画面加五小环绕布局，之后恢复上次保存的房间和声音，并自动尝试播放。

默认贴底工具栏高 56 逻辑像素，图标下显示名称。Windows 悬停可查看操作说明。「我的 → 设置 → 外观与导航」可以切换文字显示，已保存的偏好继续生效。导航位于 `src/viewer/navigation.rs`，桌面图形来源和同步步骤见[控件规范](../docs/design/components.md)。

## Windows 原生离线预览

在有 Rust MSVC、Visual Studio C++ 构建工具和 Windows SDK 的 Windows 电脑上执行 `run.cmd --gpui-preview`。首次构建需要下载依赖，之后可以直接打开 `CARGO_TARGET_DIR\debug\dd-preview.exe`。修改代码后关闭旧窗口再运行入口。启动与使用预览都不需要 Android SDK、模拟器或手机。

- F6 平板横屏，F7 平板竖屏，F8 手机宽度。窗口会按可用桌面等比缩小，可拖拽边缘调整。按 Esc 返回。底栏收起后单击画面唤回。
- 初次运行有四个离线示例房间（1001 至 1004），其中两个已上墙。在关注页原位搜索「海岸」，点卡片定位。清空搜索后点未上墙的卡片选位。已用位置有房间名和可用的封面，选择后再次确认才会替换。在墙上用鼠标左键长按画面中部拖换，或长按相邻画面的边缘，看到单侧蓝边后拖动调比例。布局、关注、设置保存在可执行文件旁的 `dd-preview-data`，与安卓数据独立。
- 在「我的」点铅笔设置常用功能的顺序、显示和数量。到「设置 → 外观与导航」切换贴底工具栏、关注抽屉和顶部页签。Windows 预览在启动和切页时读取系统动画偏好，也可以在「设置 → 手势与触觉」开启「减少动效」。
- 预览共用 GPUI 的墙、关注和个人中心。封面与播放状态来自本地样例，音量和画质只演示交互。实际解码、声音、多指手势、账号、弹幕与系统行为须在 Android 验证。窄窗口只用于检查界面。

## Windows 匿名实播预览

需要 Windows x64、上一节的构建环境、Windows 自带的 `curl.exe` 和可信的 64 位 `libmpv-2.dll`。在运行入口的终端把环境变量 `DDMONITOR_MPV_DLL` 设为该库的绝对路径，执行 `run.cmd --gpui-live`。库文件由本机提供，仓库不分发它。关闭窗口即可停止播放。使用 `--gpui-preview` 仍然进入离线模式。

- 初次打开会联网加载 B 站 55、999 两个公开房间，两路静音。后续从可执行文件旁的 `dd-live-data` 恢复布局、房间、声音和本地关注。离线预览和安卓端的数据独立。房间可能停播，看到等待提示时可替换主播。
- 在「关注」右上角点加号，输入房号或直播间直链，解析后可直接观看或确认关注。重复房间从原记录选位或定位。导入图标进入账号管理。暂不处理 b23.tv 跳转、登录、账号同步和真实弹幕。
- 点视频唤出格内控制，长按拖动可交换位置。暂停后保留静帧，恢复时重新取流回到直播进度。单路刷新或换档不会重建其他房间。清晰度显示平台实际返回值，匿名请求可能降档。
- 选中画面左上显示开播时长、在线人数、主播和标题。左下点声音切换静音，长按调节本路音量，右下「弹」切换开关，齿轮打开弹幕设置。Windows 预览不收发真实弹幕。中间输入框、表情、礼物和 REC 以灰色显示，悬停或点按可查看原因。
- 播放器以后台线程调用 libmpv，视频帧交给 GPUI 与移动端控件合成。使用 HTTPS AVC 线路，优先 FLV。预览为控制资源占用，小格上传帧长边最多 512 像素，大格最多 960 像素，源视频不放大后再上传。可以验证操作和直播状态，原始画质、Android 解码、触控及后台行为仍需真机复测。

## USB 真机投屏与安装

Windows 需配置 `ANDROID_HOME` 和官方 [scrcpy](https://github.com/Genymobile/scrcpy/releases)（已检查 v5.2），可将 `SCRCPY_EXE` 指向其可执行文件。用数据线连接已获机主同意的 Android 设备，解锁并在设备上允许本机 USB 调试。多台设备需加 `-Serial 序列号`。默认只投屏，限制长边 1280、30 fps、4 Mbps，声音留在设备上，关闭自动剪贴板同步。

```powershell
.\run.cmd --gpui-mirror
```

需要安装时，另配置 JDK 的 `JAVA_HOME`、Android Build Tools 36.0.0 和来自可信签名证书的 64 位十六进制 SHA-256 摘要 `DDMONITOR_PILOT_CERT_SHA256`。仅接受签名匹配的 ARM64 非调试普通试用包或网页实验包。对指定包执行保留数据的安装或更新，成功后打开应用并投屏。未选择安装时不会启动应用。以下构建使用本地内部签名配置，已有 APK 可直接用其路径执行最后一步。

```powershell
.\run.cmd --gpui-web-arm64
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'gpui\target' }
$apk = Join-Path $target 'apk\web-trial\arm64-v8a\ddmonitor-gpui.apk'
.\gpui\tests\check-pilot.ps1 -Apk $apk -Abi arm64-v8a -WebTrial
.\run.cmd --gpui-mirror -InstallApk "$apk"
```

投屏能看到设备上的其他内容，建议使用专用测试用户并关闭通知预览。受保护的网页登录窗口可能在电脑上显示黑屏，请本人直接在设备上操作。归还前退出实验账号、卸载本次新装的实验包，撤销本机 USB 调试授权并恢复设备设置。

## 独立实验 · B 站站内网页登录

提供 x86_64 模拟器和 ARM64 真机两种构建。此前只在 x86_64 模拟器验证登录入口，ARM64 设备验收待进行。使用独立包 `io.github.lanpropro.ddmonitor.gpui.webtrial`，桌面图标为「DD 网页实验」。普通版沿用原来的外跳和已有账号逻辑。实验不代表取得开放平台授权，真实登录、导入与发言需本人验收。参见[账号操作](../docs/features/accounts.md)和[验收矩阵](../docs/testing/acceptance.md)。

使用模拟器时，在仓库根目录配置下文的 Android、Rust 和 AVD 环境，沿用已有的内部签名文件。先构建，再明确选择实验包启动。

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File gpui\run.ps1 -Pilot -WebTrial
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'gpui\target' }
$apk = Join-Path $target 'apk\web-trial\x86_64\ddmonitor-gpui.apk'
.\run.cmd --gpui-tablet "$apk" -WebTrial
```

`BiliWebLogin` 负责受保护的登录窗，`WebIdentity` 校验站点与账号字段，`BiliWebSession` 在应用内的网页环境执行用户选择的操作。`Accounts` 协调当前身份、导入预览和草稿。设备专项 `WebLoginTest` 只在带 `.webtrial.check` 后缀的独立调试包运行，不可对人工试用包执行。

## 0.8.4 试用前

[给试用者的操作说明](../docs/testing/tablet-pilot.md) · [身份和外跳说明](../docs/features/accounts.md) · [试用包核对](../docs/development/release.md)

- 在空格点「＋ 添加直播间 → 房号或链接」或在「关注」页点「＋」，解析后选「直接观看」。核对主播后选位，不会自动关注。点画面内的主播名可确认添加本地关注。已有本机账号时可在 DD 发言，游客可从「弹幕设置 → 本路 → 去 B 站发言」打开直播间。外部登录不会授权 DD。本版不提供扫码和添加本机身份。

- 首次可先用游客模式打开一个在播房间，再加到两路。模拟器长时间多开会占用宿主机资源。结束试用时逐格移除并关闭模拟器。真机的可用路数要在设备上确认。
- 在「我的 → 设置 → 更新与诊断」核对版本。只使用同一开发签名和适配设备的安装包覆盖升级。先从「数据同步」另存一份备份。如果系统提示签名不兼容，保留已有应用和数据，先核对来源。
- 目前按里程碑逐项验证。账号与发言、真机声音及发热还需人工验收。合成数据与真实播放分开记录，详见[验收矩阵](../docs/testing/acceptance.md)。

## 直接打开平板预览

已有 x86_64 APK 时，在配置好 Android SDK 和 AVD 目录的环境中运行 `run.cmd --gpui-tablet "<APK 路径>"`。这个入口复用或启动 `DDMonitor_Tablet_API36`，按实际时间等待系统就绪，最长 180 秒。包文件相同则保留现有安装，文件不同时覆盖安装并保留数据。启动后会检查 Android 的焦点窗口。只有看到 `Foreground:` 才表示已进入应用。

回归时使用关机的独立 x86_64 测试平板，以免影响正常使用中的设备。将 `ANDROID_AVD_HOME` 指向测试目录，执行 `powershell.exe -NoProfile -ExecutionPolicy Bypass -File gpui/tests/launch-tablet.ps1 -Apk "<APK 路径>" -AvdName DDMonitor_LaunchTest_API36`。脚本通过无交互输入的根入口启动，在系统报告应用恢复后按 Home，再次启动并核对设备和前台。完成后关闭该测试平板。

## 0.6 至 0.8 日常操作

- 游客可以观看。轻触画面下方的弹幕图标切换滚动弹幕，长按调整浮窗与过滤。账号只用于主动选择的互动，见[账号与身份](../docs/features/accounts.md)。
- 从「布局 → 直播间组合」原位保存、更新或点卡片恢复。若会移出房间，先在卡片内确认。「我的」保留历史、分组、主播监控及组合详情。详见[组合](../docs/features/combinations.md)。
- 「我的 → 数据同步」可导入桌面版 v1 或移动版 v1，也可分项导出移动备份。备份不加密，请在可信位置保存。导入前检查新增、保留、冲突和跳过项，默认不覆盖已关注主播的个人设置。参见[文件迁移范围](../docs/architecture/synchronization.md)和[分项验收](../docs/testing/acceptance.md)。

### 画质与全屏资源设置

「我的 → 设置 → 播放与画质」可轮换设备策略及全屏时其他格位的处理。首次默认均衡。房间已经指定过画质时，在画面上方的画质菜单选择「恢复自动」。切换设备策略不改现有连接。更多说明见[播放与资源策略](../docs/features/player.md)。

## 0.5 本地关注验收

1. **F01**　点「关注」右上角的加号，输入公开房号，如 `55`，核对头像和昵称，选择分组后确认。再次输入相应规范房号的直链，应定位原记录并保留分组。长按卡片松开设置备注和特别关注。横向点选或新建分组，在筛选中选「直播中」，原位试搜昵称、拼音、首字母或备注。点分区标题切换排序，长按拖动调整组内顺序。通过分组栏齿轮设置卡片列数和平台图标，返回后检查浏览位置。
2. **W02**　点关注里的主播，在缩略图选格。选已占位置应列出新旧主播，取消后原墙不变。点空位或未开播格的替换入口，切换「只看直播中」，选人直接放入该格。也可带目标进入完整关注页或输入房号。已上墙房间可定位，原格状态变化时应重新选位。
3. **W03**　四分墙留两空位，长按一张卡片后按顺序再选两人，包含已在墙的房间。检查预览冲突，取消并改选。空位不足时可移出条目、调整布局或指定替换目标，确认后才写入。确认移除本地关注不会修改平台关系。
4. **T01**　选取四个正在直播的公开房间，检查持续出帧、换位、全屏返回与重新启动。结束后逐格移除，避免下次启动自动联网播放。详见[模拟器实测与真机待验项](../docs/testing/performance.md)。

支持房号、直播间直链和含一条直播链接的分享文案。`b23.tv` 仅识别一次跳转直达的 B 站直播间，多次跳转时请用房号。无需登录。普通文件夹唯一，特别关注独立，经常观看按已关注房间实际出帧计数，同一驻墙会话的重连不重复计数。关注仅保存在本机。已有本机身份可主动选择[平台关注导入](../docs/features/accounts.md)，或从卡片详情进入[主播设置](../docs/features/streamer-monitor.md)。

## 0.4 平板验收

1. **W01**　选两位公开主播分别放入四分墙，长按第二路移至右下格。调整混音并冷启动。等待格、播放格、空位和音量应按原位置恢复。手动暂停只在当前会话保留，冷启动按产品约定自动播放。检查结束后逐格移除，避免下次启动联网。
2. **L01**　左下角点「布局」，检查普通布局、自定义布局、直播间组合三个页签。横屏检查均分和大带小共 11 项，长按共享边调比例。依次切换自定义九格、十六格和等比十六格，长按画面中部移动，长按未被按钮覆盖的边角向空位拖动缩放。重叠时松手应保留原布局。等比十六格按相同行列数缩放。缩容会列出将关闭的房间，取消后原位保留。
3. **L02**　此项仅使用开启开发工具的本地样例。选普通九分并填满。首次转为竖屏时自动选择主画面加六小，普通布局仅列出主画面加二、四、六小。在 9 秒和 11 秒后转回，分别检查九路恢复、只保留七路。点暂存提示可单独关闭房间。「我的 → 设置 → 直播墙与布局」可锁定当前方向和选择 3、5、10、15、30、60 秒。默认 10 秒。Android 16 平板强制旋转时可能给锁定窗口加黑边，参见[大屏兼容说明](https://developer.android.com/about/versions/16/behavior-changes-16)。
4. **G01**　轻触选中、再点收起，双击全屏或退出。控件隐藏时首次轻触只唤回并可选中已有内容。长按移动、交换，拖向顶部页签或布局按钮取消。全屏默认左侧滑动调窗口亮度，右侧调本路音量，双指捏合裁切。Android 在全屏观看时直接按物理键调当前画面。空间不足时点格内的「•••」打开操作。进入「设置 → 手势与触觉 → 手势绑定」可分别编辑多画面与全屏手势，左右可选相同动作，确认替换、按模式恢复默认。
5. **A01**　长按声音显示本格音量条，从「设置 → 声音与弹幕」进入混音。关闭独占声音，设置两路有声和 100% / 20% 音量，选择声道，分别打开和关闭「声音跟随画面」再换位。开启时参数跟房间移动，关闭时留在原格。双指轻点或点耳机图标临时只听一路，再次操作恢复原混音。全屏双指轻点切换静音。长按弹幕图标打开弹幕设置，核对当前主播。
6. **P03 切页部分**　在混音面板或「设置 → 播放与画质」切换继续播放、仅保留声音、暂停。进入完整关注页或我的，返回后检查音视频轨和手动暂停。浮层关注抽屉仍显示墙，不触发切页策略。系统后台默认暂停。0.8.1 可在播放与画质中开启「最小化时自动画中画」。在直播墙上点选一路正在播放的画面，按 Home 后应只见这一路。展开时其他路按原状态恢复，系统不允许时回退暂停。

## 开发工具专项（试用包隐藏）

仅限开发构建。Cargo 需显式指定 `--features developer-tools`，再用 `package.ps1` 打包对应的调试库。普通构建不含演示图和入口。开发版打开「我的 → 功能中心」，点击单路或双路试播会联网。墙上已有房间时先确认替换，取消则保留原墙。固定选用 B 站公开房间 999，双路另加 55。备用双路为 7777 和 55。房间可能停播，等待格每分钟复查。切回本地演示会释放所有试播会话。本地演示仅用于检查交互。公开直播使用实际房间的只读弹幕，出首帧后按记录开关计入历史。

1. 点击试播格，依次验证上栏画质、刷新、移除，下栏暂停、切音、全屏。首路有声，第二路静音。对比勾选档位与平台实际返回值，平台可能回退。刷新或切档只重建目标会话。
2. 左右两分时长按任一画面与另一画面相邻的边缘，看到蓝边后左右拖动调节。长按画面中部再跨格拖动交换。全屏后系统返回应回墙。缩减布局会提前列出将关闭的试播房间。
3. 暂停一路后按 Home，重新进入。原来播放的一路回到直播，手动暂停一路保持暂停。若已丢失视频缓冲，暂停画面可能重新定位到当前直播帧。切页策略与手动暂停分别保存。
4. 用 `adb logcat -s DDMVideo:I` 对照会话、代次、首帧、矩形、实际档位、播放器标识与释放记录。不得复制包含临时播放地址的系统全量日志。

## 怎么比较

进入「我的 → 设置 → 外观与导航」，直接切换样式并保留当前位置。首次启动默认使用贴底工具栏。所选导航样式写入应用私有目录，重启后会恢复，读取失败则使用默认样式。主题、收起偏好与常用模块编排同样保存在本机。墙的布局、方向配对、房间和声音另存于应用私有快照。

| 方案 | 观察重点 |
| --- | --- |
| 贴底工具栏 | 画面为导航让出一行，左侧切换布局，空间充足时右侧提供混音与全局静音。点关注进入独立页面，底栏隐藏后恢复满屏。 |
| 关注抽屉 | 点关注展开横向封面，保留后面的直播墙。点空白处或再次点关注可收起。 |
| 顶部页签 | 居中点选直播墙、关注或我的。当前页有蓝色下划线。关注使用独立大卡片页。直播墙占满屏幕，左下角保留布局入口。 |

1. 轻触任一画面，检查左上角房间名，右上角画质、刷新、移除，下方暂停、声音、弹幕、全屏。停手 5 秒观察收起，再轻触唤回。
2. 点左下角布局图标，在 11 种预设中选九分。长按有内容的画面约一秒，再拖到另一格交换或移动。确认缩容才移除列出的内容。
3. 点关注，选一位已关注的主播，在布局缩略图点空位直接放置，点已占位置需再次确认。全屏可以原路返回。
4. 依次选择三种导航，每次选择后结束应用进程再启动。轻触唤回导航，检查样式及关注入口是否与选择一致。
5. 选顶部页签，暂停第一格并连续切换页面，回墙后核对选中位置、布局和暂停状态。进入全屏时页签隐藏，退出后恢复。关闭自动收起后在墙上等 5 秒，导航和控件应保持可见。系统关闭动画时也应能直接切换。
6. 在九分布局中检查第一排的房间名与画质、左下格的播放控制。把画面拖到页签或左下布局按钮上松手，应取消放置。

## 0.2 个人中心

- 左侧账号与分组菜单，右侧常用功能和设置详情。右上角日月按钮切换深浅色，铅笔调整最近观看、直播间组合与经常观看的显示和顺序，取消不写入。
- 「功能中心 → 控件展示中心」只在启用 `developer-tools` 时可见。样例不写入个人偏好。
- 「设置 → 外观与导航」支持切换深浅色、三种导航、交换前两项、显示文字、自动收起及 5/10/15 秒。「手势与触觉」可减少动效。
- 历史、组合、主播监控、账号与文件迁移已接入。插件商店与设备配对尚未实现。后续继续验证窄屏滚动、系统字体及辅助功能。

## 设计依据

沿用桌面端[界面设计](https://github.com/Lanpropro/DD_Monitor_CE/blob/develop/docs/features/interface-design.md)和[控件动效对照](https://github.com/Lanpropro/DD_Monitor_CE/blob/develop/docs/development/ui-contribution.md)。平板把页面入口放在顶部或底部，格内操作仍跟随选中的画面。顶部页签使用 52 逻辑像素高的触摸区和主题色下划线。切入关注、我的时仅正文从右侧偏移 16 逻辑像素进入，时长 160 毫秒。返回直播墙直接显示原位画面。设置页使用冷灰底色、12 逻辑像素圆角卡片和 44 × 26 开关，整行可点。

## 构建环境

使用 Windows x64、Visual Studio C++ 构建工具、Rust MSVC 工具链与 rustfmt，加入 `x86_64-linux-android` 和 `aarch64-linux-android` 目标。使用 Gradle 9.3.1、AGP 9.1.0 与 Media3 1.9.2，优先查找本地 android/gradlew.bat，干净检出需提供 PATH 中的 gradle.bat。验证环境为 Rust 1.101、JDK 21、Android SDK Platform 36、Build Tools 36.0.0、NDK 28.2.13676358。设置 `ANDROID_HOME`、`JAVA_HOME`，并让 Cargo 在 PATH 中。可通过 `ANDROID_NDK_HOME`、`CARGO_TARGET_DIR` 指定 NDK 和输出目录。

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

`run.cmd --gpui` 为指定模拟器编译、安装和启动。`run.cmd --gpui-arm64` 只构建，不自动写入真机。已授权的 ARM64 平板可通过 `powershell -File gpui/run.ps1 -Arm64 -Serial <设备序列号>` 明确指定。输出在 Cargo 目标目录的 `apk/<ABI>/ddmonitor-gpui.apk`。只用于内部验收。

### 仅构建平板试用包

```powershell
.\run.cmd --gpui-pilot
powershell.exe -NoProfile -ExecutionPolicy Bypass -File gpui/run.ps1 -Pilot
```

第一条只构建 ARM64，第二条只构建 x86_64，两条都不查询设备。分别使用 Cargo 目标目录下 `apk/pilot/arm64-v8a` 与 `apk/pilot/x86_64` 的 `ddmonitor-gpui.apk`。优化版关闭 Android 调试，去掉本地符号，使用已有内部测试签名，不为试用自动创建密钥。请按[试用包核对](../docs/development/release.md)确认与旧包签名一致，显式记录未验项目。

## 断网和诊断

断网时留在原格，联网后只恢复需要播放的会话。遇到异常，从「我的 → 设置 → 更新与诊断」开始采样。可在导航旁标记，再回设置停止并预览。参见[诊断字段与样本](../docs/testing/diagnostics.md)和[断网恢复实测](../docs/testing/performance.md)。

## 弹幕

轻触本路的弹幕图标，长按进入浮窗和过滤设置。滚动和浮窗可独立打开，见[弹幕交互和实测范围](../docs/features/danmaku.md)。连接状态不会改变播放器或声音。真实房间不显示示例消息。

## 工程边界

- `history.rs` 记录实际观看，`monitor.rs` 计算主播规则与前台提醒，`combinations.rs` 负责组合快照。对应管理界面在 `viewer/mine.rs`、`viewer/monitor_page.rs` 和 `viewer/combo_panel.rs`。
- `policy.rs` 选择自动档及全屏副路策略，`PicturePlayback.java` 协调 Android 系统画中画。格内显示的档位来自播放器实际选用的协议。
- `accounts.rs` 只接收展示数据，`Accounts.java` 协调身份与交互，`AccountStore.java` 处理私有存储，`BiliInteraction.java` 处理请求，`ChatDrafts.java` 绑定账号与目标房间。 `BiliDestination.java` 生成公开地址，`BiliLinks.java` 选择本机客户端或浏览器，均不接收身份和草稿。
- `transfer.rs` 校验移动文件，`transfer/desktop.rs` 转换桌面格式，`transfer/merge.rs` 计算逐项差异，`transfer/transaction.rs` 处理提交与中断恢复，`viewer/transfer_panel.rs` 管理预览与确认。系统文件选择、限长复制与清理由 `LocalDocuments.java` 衔接。

- `BiliChat.java` 维护公开弹幕连接，`BiliPackets.java` 解包并提取文字事件，`RoomChat.java`、`ChatFilter.java` 和 `CommentLayer.java` 处理订阅、过滤和格内绘制。`chat.rs` 与 `viewer/chat_panel.rs` 管理浮窗、样式和交互。

- `Reconnect.java` 限制重试，`Timeline.java` 白名单记录事件，`Diagnostics.java` 采样和预览，`diagnostics.rs` 控制临时覆盖，`LocalDocuments.java` 对接系统文件选择器。

- GPUI 0.3.0 和固定版本的 [gpui-mobile](https://github.com/itsbalamurali/gpui-mobile/tree/311927178ddaf611a997b2f0db39483d9f093350)。`viewer/design.rs` 和 `viewer/mine.rs` 分别负责共用控件及个人中心，`profile.rs` 与 `preference.rs` 维护页面状态与本机显示偏好。
- `catalog.rs` 校验并保存名册，`following.rs` 管理请求代次、筛选和多选，`placement.rs` 生成并复核放置计划。`viewer/follows.rs`、`viewer/follow_panel.rs` 与 `viewer/follow_actions.rs` 分别处理列表、面板和操作。`android/BiliShare.java` 限制短链解析目标，`android/BiliCatalog.java` 按需读取匿名资料和图片，`TabletControls.java` 承接原生输入。
- `viewer/player_controls.rs` 绘制格内控制、紧凑菜单、实际画质与失败反馈。`model.rs` 保留墙的操作意图，`playback.rs` 按逻辑坐标输出每路物理矩形并丢弃过期事件，`video_bridge.rs` 通过 JNI 传递变更。重绘本身不启动取流。当前试播中每个房间只开一路，代次区分重建。
- `android/BiliSource.java` 在工作线程匿名解析 H.264。墙上同时请求四路或更多输出时，新建会话首选 HTTPS FLV，其余情况首选 HTTPS HLS。只选有可用地址的线路，已有会话不随路数重建。`TabletActivity.java` 管理生命周期与下层媒体窗口。`VideoSession.java` 在主线程操作独立 Media3 播放器及等比 TextureView，GPUI 绘制上方控件。未做视频帧 CPU 读回。

- `grid.rs` 与 `layout.rs` 处理编辑草稿、网格和共享边，`viewer/layout_picker.rs` 和 `viewer/snap_drag.rs` 负责布局浮窗及网格拖动，`rotation.rs` 管理方向记忆、原格及单调计时。可见容量以外的格不再输出给 Android。回墙创建新代次，拒绝旧事件。
- `audio.rs` 与 `gestures.rs` 存储混音和手势映射。对应面板与触摸识别位于 `viewer/`。Android 使用同一份音频焦点，`StereoChannel.java` 对 16 位 PCM 立体声作声道选择，其他输入直通。
- `snapshot.rs` 校验版本、网格、试播来源、位置、音量和绑定，以同目录临时文件替换当前墙。仅保存已提交的布局和基础参数。临时独听、播放地址、计时器和播放器对象不落盘。

## 专项回归

JVM 离线专项不使用真实身份。以下命令在仓库根目录执行，`$out` 取临时输出目录，`$cp` 依次包含可在 JVM 运行的 Android JSON 实现、Android 36 的 android.jar、OkHttp 4.12、Okio 和对应 Kotlin 标准库。声道处理单独验证。

```powershell
$units = 'BiliPackets','ChatFilter','BiliDestination','WebIdentity','AccountBook','BiliInteraction','ChatDrafts','Timeline','Reconnect','LiveWindowRecovery','BiliShare','BiliCatalog','BiliSource'
$tests = 'AccountTest','BiliPacketsTest','TimelineTest','ReconnectTest','LiveWindowRecoveryTest','BiliCatalogTest'
$files = @($units | ForEach-Object { "gpui/android/$_.java" }) + @($tests | ForEach-Object { "gpui/tests/$_.java" })
javac -encoding UTF-8 -cp "$cp" -d "$out" @files
if ($LASTEXITCODE) { throw 'Compilation failed' }
foreach ($test in $tests) {
    java -cp "$out;$cp" "io.github.lanpropro.ddmonitor.gpui.$test"
    if ($LASTEXITCODE) { throw $test }
}
```

双指回放使用独立 Android 测试包，仅用于已选左右双路、默认手势的 2560 × 1600 横屏 x86_64 专用模拟器。使用与根入口相同的 Gradle 参数、调试签名和输出目录执行 `assembleDebugAndroidTest`，安装测试 APK 后执行以下命令。检查日志中的两次独听、全屏、裁切矩形恢复和退出。回放完成只证明发出了输入，须同时核对应用日志或截图。

```powershell
adb -s <序列号> shell am instrument -w -e fixture dual io.github.lanpropro.ddmonitor.gpui.test/io.github.lanpropro.ddmonitor.gpui.TabletGestureTest
```

声道专项使用 JDK 21。将 `$lib` 指向 Android 36 的 android.jar、Media3 1.9.2 依赖和 Guava 组成的类路径，`$out` 为临时输出目录。

```powershell
javac -encoding UTF-8 -classpath "$lib" -d "$out" gpui/android/StereoChannel.java gpui/tests/StereoChannelTest.java
java -classpath "$lib;$out" io.github.lanpropro.ddmonitor.gpui.StereoChannelTest
```

## 本批证据与待验

0.8.4 的设备验收仍待进行。见[本版检查与设备清单](../docs/testing/acceptance.md)。下方实播数据来自早期构建。

0.8.3 的播放代码为 `245c817`。后续 `62ca4eb` 仅扩展测试窗口及文档，`32f3b8f` 补充 0.5 合成数据兼容测试。97 项 Rust 测试和 6 组 JVM 专项通过。两个 ABI 的开发包核对了应用 ID、版本号 13、最低 API 26、目标 API 36、签名及 ZIP 16 KiB 对齐。两包签名与各自 0.5 调试包一致。模拟器仅做短时功能验证，四路结果与中断原因见[性能记录](../docs/testing/performance.md)。

0.5 在同一平板用 8 个公开房间检查关注、分组与去重、四视图、搜索、原位选人、预览冲突、指定替换及四路出帧。56 项 Rust 回归通过。JVM 检查覆盖房间身份、部分失败、时间解析、缩略图缓存、直播窗口恢复和重试上限。首轮匿名核验 8 个公开房间及 16 张图片，改用按房号批量刷新后再次核验 8 个房间。两个 ABI 的开发 APK 已核对版本、签名与 ZIP 对齐。详细范围见[功能验收矩阵](../docs/testing/acceptance.md)。

0.4 在下述模拟器验证了空墙和冷启动恢复、11 项预设、网格合拆与命名、9 格与 7 格旋转、手势改绑与还原、双指独听与全屏缩放。用演示素材检查 9 秒恢复、11 秒超时和改为 3 秒后超时。真实双路换位和切页时播放器标识不变。100% 与 20% 跟随、留格均有输出记录。仅声音时两路均停用视频轨，返回重新选中，暂停策略保留手动暂停。

首次回归误将内置名称按自定义长度校验，已拆开处理。首次实播触发 Media3 空缓冲区自拷贝，已加空输入判断、Java 回归及同房间双路实播复测。999 未开播、55 在播时已观察到冷启动等待与自动出帧，未现场等到 999 转为开播。尚待耳机拔出、音频焦点中断及实际听感验证。

Android API 36 的 x86_64 平板模拟器，2560 × 1600、320 dpi、Lavapipe。N01、N02 已检查三入口、抽屉到完整关注、深浅切换、编辑、设置两次返回。V01 只验证了展示页局部字号、宽度与亮暗样例，未覆盖系统字体、软键盘、读屏和失效插件。

0.3 的 P01、P02 和 P03 前后台部分仅作模拟器功能验证。单路与双路都有实际视频。双路调整分隔、换位、全屏和退出时播放器标识未变。999 请求 400 时返回 250，重建目标后 55 仍保留原实例。刷新中移除后未见旧画面复活。按 Home 两路暂停，返回后重建丢失的暂停输出并保留暂停意图。日志可见音轨和互斥音量，尚未真机实听。

直播窗口曾过期，已观察到回到直播边缘和再次出帧。网络、解码资源、厂商窗口合成差异仍需真机验证。平台层仍会提示找不到可选的 GpuiPlatformView 和无障碍宿主，本次视频由单独窗口承载。锁屏行为已在模拟器验证，未验证 ARM 真机、iOS、手机、完整长测和热耗。保留 Flutter 并按[验收矩阵](../docs/testing/acceptance.md)继续验证，暂不开放外测。
