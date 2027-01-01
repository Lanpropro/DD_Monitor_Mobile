# DD Monitor Mobile 离线 MCP

本机服务名为 `dd-monitor-mobile`。使用 Windows GPUI 和 D3D11，在隐藏的应用窗口内绘制，直接读取当前场景的像素。每个 stdio 连接按需启动一个子进程和独立临时目录，内置四个本地样例。退出会话或重置时清理该实例。两路并行验收应分别建立连接。

不接管桌面和现有窗口，不访问系统剪贴板、个人名册、直播、账号或外部地址。无网络监听器。输入只投递给本进程的 GPUI 窗口。测试程序没有实播参数，普通预览和 Android 构建不启用测试入口。

## 使用

1. 用 `reset_preview` 选择 `tablet`、`portrait` 或 `phone`，分别对应 1280 × 800、720 × 1024 和 412 × 892。重置只丢弃当前测试会话中的样例修改。
2. `open_page(name="follows")` 进入关注。另有 `wall` 和 `mine`。可通过底部导航实际点按检查切页。
3. `get_state` 查询页面、格位、选中索引、弹层、分组、筛选和排序。索引从 0 开始。用 `capture_preview` 获取应用画面的 PNG。图片像素坐标除以状态中的 `scale` 得到逻辑坐标。
4. `tap(x,y)` 点按，`hold(x,y)` 长按并松开，`hold(x,y,to=[x2,y2])` 长按后拖到另一点。长按默认走 GPUI 触摸识别器，`touch=false` 走 Windows 预览指针事件。输入框打开后用 `submit_text(value)` 提交样例文字，`back` 取消或返回。
5. 每次操作后重新检查状态和画面。此入口可核对原生布局、命中区域和回调，不覆盖 Android 输入法、硬件触控或真实流性能。

## 构建和注册

从移动仓根目录执行，使用已有的 Rust Windows 环境和带 MCP Python SDK 1.x 的 Python 3.12 环境。每次修改 GPUI 后重建测试程序，再调用 `reset_preview` 加载新版本。清理 Rust 构建目录后也需重建。注册一次即可。

```powershell
cargo build --locked --manifest-path gpui/Cargo.toml --features preview-probe --bin dd-mobile-probe
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "gpui/target" }
$probe = (Resolve-Path "$target/debug/dd-mobile-probe.exe").Path
$python = (Get-Command python.exe).Source
$server = (Resolve-Path gpui/tools/mobile_mcp/server.py).Path
& $python gpui/tools/mobile_mcp/check.py $probe
codex mcp add dd-monitor-mobile -- $python $server $probe
codex mcp get dd-monitor-mobile
```

已有对话未加载新工具时，可在同一 Python 环境下用 `check.py` 中的标准 MCP 客户端直接连接。注册使用当前用户的本机配置，不提交机器路径。卸载注册可用 `codex mcp remove dd-monitor-mobile`。
