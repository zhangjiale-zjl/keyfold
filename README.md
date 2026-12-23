<p align="center">
  <img src="src/extension/icons/128.png" width="76" alt="Keyfold">
</p>

<p align="center"><strong>Keyfold</strong>：一款轻巧的离线保险箱，在本机加密保管你的密码与 API 密钥。</p>

---

<p align="center">
  <a href="https://github.com/zhangjiale-zjl/keyfold/releases/latest"><img src="docs/assets/badges/download.svg" alt="下载 Windows x64"></a>
  <a href="#快速开始"><img src="docs/assets/badges/start.svg" alt="快速开始"></a>
  <a href="#本地存储与备份"><img src="docs/assets/badges/local.svg" alt="本地存储 · 不联网"></a>
  <a href="#屏幕保护"><img src="docs/assets/badges/screen.svg" alt="屏幕保护"></a>
  <a href="docs/security.md"><img src="docs/assets/badges/security.svg" alt="安全设计"></a>
  <a href="LICENSE"><img src="docs/assets/badges/license.svg" alt="MIT 许可"></a>
</p>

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

### 后台运行

默认点击 **×** 将窗口收进系统托盘。**收起窗口不会立即锁库**，离开前请按 `Ctrl+L`。单击托盘图标可恢复窗口，右键可锁库或退出。更新前请按 `Ctrl+Q` 完全退出。

如需关窗即退出，可在「设置」中关掉「关闭后在后台运行」。Keyfold 不会添加开机启动项。

### 屏幕保护

「设置 → 防窥屏与防截屏」默认关闭，远程访问时可保持关闭。点击开关会先试用 15 秒。仍能看到窗口时，点「保留开启」才会保存。按 `Esc`、切换到其他应用、锁库或等待倒计时结束，均会取消试用。开关只控制桌面窗口，密码和密钥仍默认以圆点显示。

[设置界面](docs/assets/settings.png) · [确认倒计时](docs/assets/screen-confirm.png) · [远程访问与恢复](docs/security.md#屏幕保护)

## 网页登录

在「网站账号」中点「添加网站」，填写 HTTPS 登录网址、账号和密码。再为同一网站添加账号时，选中网站，点「添加账号」。每个账号的密码、备注和收藏都可以单独管理。显示名称留空时，Keyfold 会根据网站与账号生成唯一键名。

![同一网站的工作账号和个人账号，均为虚构示例](docs/assets/site-accounts.png)

配对可选的 [Chrome 和 Edge 扩展](docs/browser.md)并逐站授权后，点击登录框即可选择要填入的账号。已有「密码」条目填好登录账号和网站后会自动归组，两栏都留空时仅供桌面端使用。

**选中账号后，目标网页可以读取填入的内容。** 请先核对网址，再选择账号。扩展不会自动提交表单。

![已授权的测试网站弹出两个虚构账号](docs/assets/picker.png)

[填写账号和网站](docs/assets/web-edit.png) · [连接指引](docs/assets/web-help.png) · [启用网站](docs/assets/grant.png) · [撤销连接](docs/assets/web-settings.png)

## 本地存储与备份

**桌面端不联网。** 密钥库和备份保存在当前 Windows 用户的本地目录中，换机时请使用加密备份。

Keyfold 使用 Argon2id 从主密码派生密钥，用 XChaCha20-Poly1305 加密并校验密钥库和备份。主密码不会写入库文件。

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
