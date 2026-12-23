# Keyfold v0.0.1 验收记录

2026 年 12 月 23 日，在 Windows 11 x64 25H2、Intel Core i9-13900HX 上运行。桌面窗口为 1350 × 875 物理像素，缩放 125%。使用 Rust 1.96.0、MSVC 14.44、Windows SDK 10.0.26100.0、Node.js 24.15.0 和 Playwright 1.66.0-alpha-2026-11-18。全程使用独立桌面、临时配置和虚构账号。

**41 项测试通过，另有 Chrome for Testing 与 Edge 两轮浏览器端到端测试通过。** 构建、格式检查、Clippy 全目标和全特性检查、JavaScript 语法检查以及所有测试命令均返回 0。窗口和浏览器测试直接运行 `dist\Keyfold.exe`，测试完成后核对 EXE 和扩展文件的 SHA-256。

| 发布项 | 实测结果 |
| --- | --- |
| EXE 大小 | 1,091,584 字节（1,066 KiB） |
| dist 目录合计 | 1,138,633 字节，含桌面端、校验文件、本机通信清单和扩展 |
| EXE SHA-256 | `7de7d0b3ba52655a54cf7d1c9c130b0c4a0e9d287378112ae0a2b12263a4998b` |
| Windows ZIP | 612,492 字节，共 21 个文件 |
| ZIP SHA-256 | `0135620c9cc8f06035e03fcc93cc3eaa4c7030879a2cc88e9de472abff949c36` |
| 平台 | Windows GUI x64，静态 CRT |
| PE 检查 | High Entropy VA、Dynamic Base、NX、CET 兼容、Dependent Load Flag 0800 |
| 直接导入检查 | 未发现网络客户端或浏览器运行时直接依赖。二进制字符串检查未发现本机用户目录、项目目录和测试口令标记 |

## 桌面端启动和内存

在含 2 条记录的加密库上，每轮创建新进程，等待消息循环就绪并同步请求绘制。启动耗时从创建进程计至绘制返回。解锁耗时从提交密码计至解密并绘制条目页返回。系统文件缓存保持自然状态。测量不包含人工输入、物理显示器呈现延迟、浏览器进程或重启电脑后的冷缓存时间。

| 指标 | 样本 | P50 | P95 | 最大值 |
| --- | ---: | ---: | ---: | ---: |
| 启动至可响应首屏 | 20 | 80.31 ms | 101.06 ms | 102.71 ms |
| 解锁并绘制列表 | 20 | 72.53 ms | 90.68 ms | 96.98 ms |
| 锁定空闲私有工作集 | 3 | 4.04 MiB | 4.09 MiB | 4.09 MiB |
| 解锁空闲私有工作集 | 3 | 4.30 MiB | 4.37 MiB | 4.37 MiB |
| 解锁空闲总工作集 | 3 | 29.81 MiB | 29.90 MiB | 29.90 MiB |
| 启动至解锁绘制完成的峰值总工作集 | 20 | 67.69 MiB | 67.88 MiB | 67.95 MiB |

分位数采用最近秩法。空闲数据取前三轮各阶段静置 2.4 秒后的读数。应用在绘制完成并空闲约 1.75 秒后释放像素缓冲和字体句柄。Windows [PROCESS_MEMORY_COUNTERS_EX2](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex2) 分别提供私有工作集、总工作集和峰值。总工作集包含共享页。Argon2id 解锁时会短时分配 32 MiB，随后清零释放。

- 首次打开新用户目录单次测量为 79.54 ms。
- 256 条记录覆盖 4 种分类和多行长值，共 58,847 字节。单次启动 58.24 ms，解锁并绘制 51.09 ms，输入完整查询并重绘 74.53 ms。空闲私有工作集 4.38 MiB，总工作集 29.88 MiB。搜索后收藏目标项并重新打开，确认仅该项被收藏。
- 10 轮解锁、修改和锁库循环通过，首轮和末轮的 GDI 对象数均为 66。

## 后台运行

独立桌面中点击关闭按钮，进程继续运行且窗口隐藏。解锁状态下收进托盘并静置 2.4 秒，单次测得私有工作集 4.24 MiB、总工作集 30.10 MiB。模拟任务栏重建、托盘单击、锁定和退出命令均通过。再次运行同一程序会恢复原窗口，已锁定的密钥库保持锁定。缺少托盘时，程序锁库并最小化。关闭后台选项后，关窗立即退出，重启后仍生效。

自动化在独立桌面使用[通知区域测试替身](../tests/fixtures/tray.rs)接收程序对 Windows Shell 的通知，直接发送托盘事件和菜单命令。测试没有在用户实际桌面展开 Explorer 菜单。测试另覆盖编辑草稿确认、收起明文、空闲锁库和完全退出。

## 屏幕保护

独立桌面测试调用 `GetWindowDisplayAffinity` 读取窗口的实际保护状态。新安装默认值为 `0`，开启试用时为 `17`。按 `Esc` 取消或等待 15 秒超时后，状态恢复为 `0`。点击「保留开启」并重启后仍为 `17`。关闭开关并重启后保持 `0`。界面测试另覆盖失焦、锁定、确认过期和恢复快照的行为。不同远控软件的显示效果取决于其采集方式。

[默认设置](assets/settings.png) · [倒计时确认](assets/screen-confirm.png)

## 网页登录助手

| 项目 | Chrome for Testing 159.0.8154.6 | Edge 158.0.4370.61 |
| --- | ---: | ---: |
| 点击输入框至候选可见 | 235.6 ms | 235.3 ms |
| 点击账号至密码写入 | 95.2 ms | 78.4 ms |

浏览器时间为本机虚构 HTTPS 登录页上的单次测量，包含 Playwright 操作和等待页面可见或字段更新的时间，不含网站加载、账号验证和提交。结果可随浏览器、CPU 负载和页面结构变化。

1. **原样加载发布目录。** 在干净的临时配置中加载 `dist\extension`，验证固定扩展 ID、本机通信、未配对状态、零网站授权、零已注册内容脚本，以及本地存储中只有配对令牌。
2. **端到端填充。** 另一个临时配置仅在测试副本的清单中预先授予两个保留的 `.test` 主机，脚本和界面与发布版一致。Playwright 拦截页面并提供本地响应，验证工具栏发起配对、原生窗口批准、按网站启停、后台双账号鼠标和键盘填充、工具栏唤回原窗口、仅账号步骤、取消与手动输入、锁定后拒绝填充、按需启动及关闭浏览器后桌面端独立退出。提交计数为 0，扩展本地存储仍只有配对令牌，同步存储为空。
3. **拒绝条件。** 测试覆盖模拟点击、同主机其他端口、未启用的另一主机、跨来源提交地址和按钮覆盖、同名表单控件、注册页、隐藏或多个密码框、验证码、内嵌框架、选择前改变提交地址，以及账号输入事件中把密码框转为明文框。
4. **实测边界。** 浏览器以隐藏桌面和无头模式运行，工具栏页面由自动化直接打开。网站权限确认框需要用户在真实浏览器中确认。未修改日常浏览器配置、未访问真实登录页，也未验证组织管理策略、第三方密码管理器兼容性或所有网站的自定义表单。扩展的使用步骤见[首次连接](browser.md)。

## 自动化覆盖

| 测试文件 | 通过 | 重点 |
| --- | ---: | --- |
| [vault.rs](../tests/integration/vault.rs) | 13 | 仅含虚构数据的格式 1 兼容样本、加密存储、来源规范化、权限、错误密码、篡改、写入失败、改密、备份与恢复 |
| [desktop.rs](../tests/integration/desktop.rs) | 13 | 后台运行和屏幕保护偏好、原生界面绘制、导航、编辑登录信息、搜索、配对、撤销、锁定和 Unicode |
| [browser.rs](../tests/integration/browser.rs) | 5 | 授权确认、过期、单次使用、来源隔离、修改后失效、锁库及拒绝全量读取 |
| [window.rs](../tests/integration/window.rs) | 5 | 托盘驻留、单实例唤回、防截屏切换和持久化、发布程序的创建、输入、保存、重启回读、锁定通知、20 轮资源测量和 256 条记录搜索 |
| [clipboard.rs](../tests/unit/clipboard.rs) | 5 | 进程内替身验证排除标记、所有权、序列号、超时清理、重试及无效文本 |
| [browser.cjs](../tests/integration/browser.cjs) 与 [window.rs](../tests/integration/window.rs) | 两个浏览器各 1 轮 | 发布版、本机管道、扩展、测试网站和桌面端的完整交互 |

界面样图由产品渲染器生成，覆盖默认窗口、850 × 566 紧凑窗口和 150% 缩放。窗口测试模拟会话锁定、休眠和最小化消息。测试没有操作用户剪贴板或切换当前桌面。未做全系统网络抓包、物理断电验证或独立安全审计。

## 复现

在项目根目录打开已配好 Rust MSVC 和 Windows SDK 的 PowerShell。准备 Cargo 缓存后，普通验收需要 Node.js，浏览器验收另需 Edge、Playwright、测试浏览器并为当前项目注册本机通信。脚本支持 `-MsvcRoot` 指定独立的 MSVC 工具链。测试须能创建独立 Windows 桌面。

```powershell
# 首次准备依赖并构建
.\scripts\build.ps1 -Fetch

# 只验证本机程序和脚本
.\scripts\build.ps1 -Check -Runs 20

# 浏览器端到端测试的准备步骤
.\scripts\browser.ps1 -Action Install -Browser Both
npm install --prefix .\target\web-tools --no-save playwright@1.66.0-alpha-2026-11-18
$env:NODE_PATH = (Resolve-Path .\target\web-tools\node_modules).Path
$env:PLAYWRIGHT_BROWSERS_PATH = Join-Path (Get-Location) 'target\browsers'
node .\target\web-tools\node_modules\playwright\cli.js install chromium --no-shell

# 完整验收
.\scripts\build.ps1 -Check -Runs 20 -CheckBrowser
Get-FileHash .\dist\Keyfold.exe -Algorithm SHA256
Get-Content .\dist\Keyfold.exe.sha256
.\scripts\package.ps1
```

截图分别写入本地 `output\screens` 和 `output\playwright`。上表校验值对应本次验证的 EXE 和 ZIP。重新链接或打包后，时间戳等元数据可能让哈希发生变化。测试日志和编译产物仅保留在本地。
