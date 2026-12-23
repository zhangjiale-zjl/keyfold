<p align="center"><img src="src/extension/icons/128.png" width="76" alt="Keyfold"></p>

# Keyfold

一款 Windows x64 原生本地密钥库。用一个唯一键名保存一段密码、API 密钥、访问令牌或私密文本。按 `Ctrl+K` 搜索，按 `Enter` 复制。所有条目保存在当前用户的加密文件中。

桌面端使用 Rust 和 Win32，可独立离线运行。可选的 Chrome 和 Edge 扩展在你授权的 HTTPS 登录页上列出匹配的账号，选中后填充，由你提交。

[下载 Windows x64](https://github.com/zhangjiale-zjl/keyfold/releases/latest) · [快速开始](#快速开始) · [后台运行](#后台运行) · [网页登录](docs/browser.md) · [屏幕保护](#屏幕保护) · [安全设计](docs/security.md) · [测试与性能](docs/verification.md) · [MIT 许可](LICENSE)

![Keyfold 主界面，内容均为虚构示例](docs/assets/vault.png)

## 快速开始

1. 在 [GitHub Releases](https://github.com/zhangjiale-zjl/keyfold/releases/latest) 下载文件名以 `windows-x64.zip` 结尾的程序包和对应的 `.sha256` 文件。GitHub 自动生成的 Source code 压缩包只包含源码。
2. 用 PowerShell 的 `Get-FileHash -Algorithm SHA256` 计算 ZIP 的校验值，与 Release 中列出的值核对。程序未进行 Authenticode 签名。
3. 把整个 ZIP 解压到可信的本机目录，双击 `Keyfold.exe`。使用桌面端无需安装开发工具。[浏览器扩展](docs/browser.md)按需注册、加载和配对。

首次打开请设置只在这里使用的长主密码，至少 12 个字符。**主密码无法找回或重置。** 请单独保管主密码和离线备份。项目尚未经过独立安全审计，使用前请阅读[安全边界](docs/security.md)。

[创建密钥库](docs/assets/create.png) · [新建条目](docs/assets/new.png) · [查看设置](docs/assets/settings.png)

## 日常使用

1. 单击「新建条目」，填写键名和值。键名区分大小写，全库唯一。比如 `workspace.api_key` 和 `workspace.api_key.dev` 可以分别保存两个环境的凭据。
2. 键名、登录账号、网站和备注在解锁后可见、可搜索。把敏感内容填在「值」里。值保留首尾空格和换行，支持粘贴多行私钥。新建和编辑时可生成 24 位随机密码，保存后生效。
3. 按 `Ctrl+K` 搜索，用上下方向键选择，按 `Enter` 复制值。也可以双击列表中的条目或使用右键菜单。需要查看原文时，点眼睛图标临时显示。
4. 复制后用 `Alt+Tab` 切到目标窗口粘贴，或点击 × 将 Keyfold 收进系统托盘。最小化会立即锁库，并尝试清除本应用写入的剪贴板内容。
5. 离开电脑前按 `Ctrl+L`。锁定会清空未保存的草稿，包括编辑中的值。

| 快捷键 | 操作 |
| --- | --- |
| `Ctrl+K` / `Ctrl+F` | 在条目页搜索键名、账号、网站或备注 |
| `↑` / `↓` | 在条目列表中切换选择 |
| `Ctrl+C` / `Enter` | 复制所选条目的值。输入框的文本选区优先 |
| `Ctrl+Shift+C` | 在条目页复制键名 |
| `Ctrl+N` / `Ctrl+E` | 新建 / 编辑条目 |
| `Ctrl+Enter` / `Ctrl+S` | 提交编辑表单 |
| `Tab` / `Shift+Tab` | 前后移动焦点 |
| `Esc` | 隐藏原文、取消或返回 |
| `Ctrl+L` / `F1` | 立即锁库 / 查看快捷键 |
| `Alt+F4` / `Ctrl+Q` | 按关闭偏好收起窗口或退出 / 完全退出 |

主密码框和值输入框停用窗口输入法关联，支持直接输入英文及粘贴 Unicode 文本。键名、登录账号、网站和备注支持中文输入法。主密码与隐藏的值禁止在输入框中复制。解锁后默认 5 分钟无操作自动锁定，复制的内容默认在 30 秒后尝试清理，均可在「设置」调整。

## 后台运行

「设置 → 关闭后在后台运行」默认开启。点击窗口右上角的 **×** 或按 `Alt+F4` 收进 Windows 系统托盘。关闭这个开关后，关闭窗口即退出程序。该设置不添加开机启动项。

- **恢复窗口**　单击托盘图标、再次运行 Keyfold，或点击浏览器扩展顶部的「打开桌面端」。找不到图标时请展开任务栏的隐藏图标。
- **锁定密钥库**　右键托盘图标选择「锁定密钥库」。托盘驻留期间仍按空闲时间自动锁库。锁定前，已配对的浏览器仍可在授权网站上请求填充。最小化会立即锁库。
- **完全退出**　右键托盘选择「退出 Keyfold」，或在主窗口按 `Ctrl+Q`。更新程序前请完全退出。遇到未保存的编辑时，程序会先请你确认。

![后台运行默认打开，防窥屏与防截屏默认关闭](docs/assets/settings.png)

## 屏幕保护

「设置 → 防窥屏与防截屏」默认关闭，远程访问时可保持关闭。点击开关会先试用 15 秒。仍能看到窗口时，点「保留开启」才会保存。按 `Esc`、切换到其他应用、锁库或等待倒计时结束，均会取消试用。开关只控制桌面窗口，密码和密钥仍默认以圆点显示。

[设置界面](docs/assets/settings.png) · [确认倒计时](docs/assets/screen-confirm.png) · [远程访问与恢复](docs/security.md#屏幕保护)

## 网页登录

在「密码」条目中同时填写「登录账号」和「登录网站」即可参与匹配。两栏都留空时只在桌面端使用。网站按协议、主机和端口精确匹配，多个网址用空格分隔。浏览器每个配置单独配对，每个网站单独启用。密钥库保持解锁时，用 `Alt+Tab` 切到浏览器，点击或用 `Tab` 进入登录框。选择账号后确认页面内容，再自行登录。

![已授权的测试网站弹出两个虚构账号](docs/assets/picker.png)

[填写账号和网站](docs/assets/web-edit.png) · [连接指引](docs/assets/web-help.png) · [启用网站](docs/assets/grant.png) · [撤销连接](docs/assets/web-settings.png)

## 数据和备份

**已有密钥库时，建议先在「设置」点「立即备份」。** Keyfold 可读格式 1 和 2。解锁和备份保留原文件格式。保存条目或配对浏览器会以格式 2 写入主库。

| 文件 | 用途 |
| --- | --- |
| `%LOCALAPPDATA%\Keyfold\vault.kfv` | 当前加密库，包含条目、设置和已配对浏览器的令牌摘要 |
| `%LOCALAPPDATA%\Keyfold\Backups\*.kfb` | 独立加密快照，使用创建快照时的主密码 |
| `%LOCALAPPDATA%\Keyfold\session.lockfile` | 空的单实例锁文件。程序退出时操作系统释放句柄 |
| `%LOCALAPPDATA%\Keyfold\screen-protection.enabled` | 开启屏幕保护时创建的空标记，仅作用于本机当前用户 |
| `%LOCALAPPDATA%\Keyfold\exit-on-close.enabled` | 关闭后台运行时创建的空标记，仅作用于本机当前用户 |

**备份**　打开「设置 → 立即备份」。在「备份列表」中可复制目录路径，粘贴到资源管理器地址栏。建议另存一份 `.kfb` 至独立的离线介质，同一磁盘的副本无法防止磁盘损坏。

**恢复或换机**　启动 Keyfold，打开「从本地备份恢复」，把 `.kfb` 文件复制到界面显示的目录，点击「刷新」。选择快照，输入创建这份备份时的主密码并确认。应用校验快照后先保留现有库的加密副本，再用快照整体替换当前库。恢复使用当时的主密码、空闲锁定和剪贴板设置，并清除浏览器配对。屏幕保护和后台运行保留本机选择。

**更改主密码**　进入「设置 → 更改密码」，输入当前及新的主密码。更改后需重新配对浏览器。请立即新建备份，并按需妥善处理旧快照。旧快照仍能用原密码解开，也可能保留已删除的条目。

应用和数据分开存放。移动或替换 EXE 不会迁移密钥库。使用登录助手时请保留完整的程序目录，移动前按[安装说明](docs/browser.md)解除原路径的注册。每个 Windows 用户拥有独立目录。库最多 4096 条，密文文件上限 8 MiB。按 UTF-8 字节计，键名最多 256 字节，值最多 64 KiB，备注最多 2048 字节。

## 构建与测试

源码构建需要 Windows x64、Rust MSVC 1.96 或更新版本、Visual Studio C++ x64 生成工具和 Windows SDK。在 PowerShell 中运行下列命令。

```powershell
git clone https://github.com/zhangjiale-zjl/keyfold.git
Set-Location keyfold
.\scripts\build.ps1 -Fetch
.\dist\Keyfold.exe
```

首次构建会下载 `Cargo.lock` 锁定的依赖。依赖缓存齐备后，构建脚本默认离线运行。脚本自动查找已注册的 Visual Studio 工具链，也支持用 `-MsvcRoot` 指定包含 `bin` 和 `lib` 的独立 MSVC 版本目录。

```powershell
# 编译、打包并生成 SHA-256 校验文件
.\scripts\build.ps1

# 执行格式、Clippy、脚本语法、原生窗口和资源测试
.\scripts\build.ps1 -Check -Runs 20

# 从已验证的构建产物创建 Windows ZIP 和 SHA-256 文件
.\scripts\package.ps1
```

`-Check` 需要 Node.js 和创建独立桌面的权限。测试使用独立目录和虚构凭据。浏览器端到端测试还需要 Playwright、Chrome for Testing、Edge 和本机通信注册，详见[复现步骤](docs/verification.md#复现)。

源码按职责分为[存储与加密](src/vault)、[原生界面](src/ui)、[Windows 集成](src/platform)、[浏览器协议](src/browser)和[浏览器扩展](src/extension)。构建产物位于 `dist\`，程序包位于 `output\releases\`。可用 `Get-FileHash .\dist\Keyfold.exe -Algorithm SHA256` 与同目录的校验文件核对。

## 许可与反馈

本项目采用 [MIT 许可证](LICENSE)。第三方依赖各自遵循其许可证。一般问题请附上可复现步骤和虚构示例。涉及安全问题时，请按[私密报告说明](.github/SECURITY.md)联系维护者。
