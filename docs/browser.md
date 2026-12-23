# 在 Chrome 或 Edge 使用 Keyfold

登录助手在你允许的 HTTPS 网站上工作。点击登录框或按 `Tab` 进入登录框时，Keyfold 显示匹配的账号。点击某个账号，或用方向键选中后按 `Enter`，才会把内容写进表单。**扩展不会提交表单。主密码只在桌面端输入。**

![登录候选示例，两个账号均为虚构测试数据](assets/picker.png)

## 首次连接

按[快速开始](../README.md#快速开始)完整解压程序包或完成源码构建。在解压目录或源码项目根目录执行 `.\scripts\browser.ps1 -Action Install -Browser Both`，为当前 Windows 用户注册本机通信。已在相同目录注册过的电脑可直接使用。只使用一个浏览器时，将 `Both` 替换为 `Chrome` 或 `Edge`。

1. 双击解压目录中的 `Keyfold.exe`（源码构建时位于 `dist\Keyfold.exe`），创建或解锁本地密钥库。使用已有格式 1 的库时，建议先到「设置 → 立即备份」保留一份兼容快照。
2. 在「设置 → 网页登录 → 如何连接」点「复制扩展目录」。扩展目录是程序同级的 `extension`（源码构建时位于 `dist\extension`），其中直接包含 `manifest.json`。按 `Alt+Tab` 切换应用，或点击 × 收进托盘。最小化会锁库。
3. 在浏览器地址栏打开 `chrome://extensions` 或 `edge://extensions`。打开「开发者模式」，点「加载已解压的扩展」或「加载解压缩的扩展」，选择刚才的目录。可将 Keyfold 固定到工具栏。详见 [Chrome 本地加载说明](https://developer.chrome.com/docs/extensions/get-started/tutorial/hello-world#load-unpacked) 和 [Edge 旁加载说明](https://learn.microsoft.com/en-us/microsoft-edge/extensions/getting-started/extension-sideloading)。
4. 打开工具栏的 Keyfold，记下 8 位连接码，点击「连接 Keyfold」。在桌面端核对号码，只有两端一致且由你主动发起时才点「允许连接」。确认时限 60 秒。浏览器弹出窗口收起后可再次打开查看状态。每个浏览器配置单独配对。
5. 在桌面端新建或编辑「密码」条目。填好键名、密码、登录账号和登录网站，按 `Ctrl+S` 保存。
6. 回到目标网站的实际登录页，从工具栏点击 Keyfold，核对主机名和端口后点「为此网站启用」，在浏览器提示中允许访问。点击账号框或空密码框即可使用。切换账号时先清空密码框。

[桌面端连接指引](assets/web-help.png) · [核对连接码](assets/web-pair.png) · [条目详情](assets/web-login.png) · [授权当前网站](assets/grant.png) · [已启用的网站](assets/enabled.png) · [锁定提示](assets/locked.png)

## 该填哪个网址

填**正在输入密码的网页地址**。可以直接粘贴地址栏中的 HTTPS 网址，保存时只留下协议、主机名和端口。路径、查询字符串和片段不参与匹配。无需打开开发者工具、记录登录请求、保存 Cookie 或填写 CSS 选择器。

| 字段 | 示例 | 用途 |
| --- | --- | --- |
| 键名 | `工作邮箱` | 你用来辨识账号的唯一名称 |
| 登录账号 | `river@example.test` | 账号框中的用户名、手机号或邮箱 |
| 登录网站 | `https://login.example.test/signin` | 保存为 `https://login.example.test` |
| 密码 | 在桌面端输入或生成 | 密文保存，选中账号后按需解密 |

![密码条目的账号和网站字段](assets/web-edit.png)

- 对示例网址，`https://login.example.test:443/account` 同样匹配。不同的子域、非默认端口和 HTTP 地址均不匹配。网站发生跳转时，请以最终显示输入框的地址为准。一个网站上的不同路径共享同一来源，只授权你信任整个来源的网站。参见 [MDN 同源规则](https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Same-origin_policy)。
- 每条密码可填最多 8 个不同的 HTTPS 来源，网址间以空格分隔。每个来源分别启用。同一网站有多个账号时，每个账号建一条记录。收藏优先，最多显示 32 个候选。
- 登录账号和网站可以一起留空，此时仅用于桌面端。登录账号最多 256 个 UTF-8 字节，已绑定网站的密码限单行且最多 4096 个 UTF-8 字节。API 密钥、访问令牌和私密文本均不会参与匹配。
- 扩展支持普通的顶层 HTML 登录表单，包括单密码框和带 `autocomplete="username"` 的分步账号页。分步登录时，账号页仅填账号，进入密码页后再次选择。扩展不会自动保存你在网页中输入的密码。

## 控制权限

| 操作 | 结果 |
| --- | --- |
| 按 `Esc`、输入内容或离开页面 | 收起本次候选 |
| 工具栏 → 停用此网站 | 取消当前来源的自动提示。若同一主机还有已启用的其他端口，浏览器可能保留主机访问权限 |
| 清空某条记录的登录账号和登录网站并保存 | 从网页候选中移除此条记录，密钥库仍保留密码 |
| 桌面端按 `Ctrl+L` | 立即锁库，待填充的选择失效。已经写入网页的内容由网页管理 |
| 设置 → 网页登录 → 撤销连接 → 确认撤销 | 所有浏览器配置都要重新配对。网页访问权限可在浏览器中另行移除 |

![已配对浏览器的桌面端设置](assets/web-settings.png)

桌面窗口收进托盘后，已授权的网站仍可在锁库前使用登录助手。查询账号和填充不会弹出桌面窗口。点击扩展顶部的显示器图标「打开桌面端」可恢复窗口。锁定后仍需在桌面端输入主密码。

更改主密码和恢复备份后均需重新配对。最多同时配对 8 个浏览器配置。浏览器不会延长桌面端的空闲解锁时间。

## 连接和排查

当前 Windows 用户的 Chrome 和 Edge 通过本机通信清单找到 `Keyfold.exe`。清单和程序要放在同一目录。首次在新电脑使用、检查注册或准备移动项目时，在解压目录或源码项目根目录按需运行以下 PowerShell 命令。

```powershell
# 查询当前用户的注册状态
.\scripts\browser.ps1 -Action Status -Browser Both

# 注册当前程序目录。也可将 Both 换成 Chrome 或 Edge
.\scripts\browser.ps1 -Action Install -Browser Both

# 移动项目或卸载前，从原位置执行
.\scripts\browser.ps1 -Action Remove -Browser Both
```

脚本仅管理当前用户的 `app.keyfold.vault` 注册项。状态中 `Registered` 表示当前目录已注册，`OtherInstallation` 表示另一个目录已注册。换目录前先用 `Ctrl+Q` 完全退出，在原目录移除注册，再在新目录安装。浏览器中也要从新目录加载扩展并核对配对状态。原目录更新时请先完全退出，再替换程序文件，重新运行桌面端，在扩展管理页点「重新加载」并刷新目标网页。

| 现象 | 检查方法 |
| --- | --- |
| 未连接 | 核对本机注册、程序位置、扩展目录和版本。扩展 ID 为 `dghbgahlgcmklleckcfclafjhefkmddd`。受组织策略管理的浏览器可能限制本地扩展或本机通信 |
| 已锁定、未启动 | 点击「打开 Keyfold」，在桌面端完成解锁，重新点击网页输入框 |
| 已启用但没有账号 | 对照工具栏的主机和端口检查条目中的登录网站，确认分类为「密码」且已填账号 |
| 登录框没有弹出候选 | 刷新页面，检查权限和输入框可见性。助手跳过无痕窗口、内嵌框架、跨来源提交、隐藏或只读框、多个密码框、明确标记的新密码和验证码等场景。自定义控件、封闭 Shadow DOM 或部分分步登录页可能无法识别 |
| 选择后未填充 | 页面或条目变化、超时、切换标签页、锁库或撤销权限都可能让本次选择失效。核对网站和输入框，再次点击选择 |

填充后，目标网页及其脚本能够读取对应字段。浏览器或其他扩展也可能独立提示保存密码。详见[安全边界](security.md)和[实测范围](verification.md)。
