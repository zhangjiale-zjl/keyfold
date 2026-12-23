# Keyfold 的安全边界

Keyfold 主要保护锁定后保存在磁盘上的凭据。保护成立的前提是主密码足够强、设备和应用本身可信。代码使用现成密码库，文件容器和界面由本项目实现，尚未接受独立安全审计。

## 本地数据

- 桌面端使用本地文件和 Windows API。可选的浏览器扩展使用本机通信。Keyfold 没有联网账号、遥测、自动更新、网络监听、远程脚本或远程图标。默认目录为 `%LOCALAPPDATA%\Keyfold`，要求固定磁盘，拒绝 UNC 路径、映射网络驱动器和目录重解析点。
- 新目录在创建时使用受保护的访问控制列表，只授权当前 Windows 用户与 SYSTEM。库和备份继承对应目录的权限。应用不会主动更改用户预先创建的目录权限。Windows 管理员仍可能接管文件所有权。
- 明文只用于当前操作。程序没有明文导出、命令行密码参数、凭据日志或自动同步。磁盘上可以观察到文件名、大小、修改时间和快照数量。系统或其他软件仍可能备份、转存或同步这些文件。
- 程序限制静态依赖和后续默认 DLL 搜索目录，发布脚本检查直接导入项和构建路径。实现见 [Windows 入口](../src/platform/mod.rs)、[资源和链接设置](../scripts/resources.rs) 与 [构建脚本](../scripts/build.ps1)。[微软的依赖加载说明](https://learn.microsoft.com/en-us/cpp/build/reference/dependentloadflag) 解释了支持条件。

## 文件结构与密钥

格式 2 使用 [RustCrypto Argon2](https://docs.rs/argon2/0.6.0/argon2/) 和 [XChaCha20-Poly1305](https://docs.rs/chacha20poly1305/0.11.0/chacha20poly1305/)。依赖版本与下载校验由 [Cargo.lock](../Cargo.lock) 固定。

| 项目 | 参数和行为 |
| --- | --- |
| 主密码 | 原始 UTF-8，最多 1024 字节，至少 12 个 Unicode 标量值。首尾空白不计入长度下限，派生密钥时保留原文 |
| 密钥派生 | Argon2id v1.3，32 MiB，3 轮，1 路并行，16 字节随机盐，输出 32 字节 |
| 文件头 | 7 字节 `KEYFOLD` 标识、1 字节版本、16 字节盐、24 字节随机 nonce。整个文件头作为附加认证数据 |
| 库密文 | XChaCha20-Poly1305，32 字节密钥、16 字节认证标签。每次写入产生新的文件 nonce |
| 密文内容 | 条目加密密钥、设置、已配对配置的摘要列表、记录总数及各条记录。记录含随机 ID、分类、收藏状态、时间戳、键名、备注、独立加密的值和可选的登录账号及网站。多字节整数使用小端编码，文本和密文使用 32 位长度前缀，配对和网站数量各占 1 字节 |
| 单条值 | 使用库内独立的随机密钥，每次保存条目使用新的 24 字节 nonce，认证数据包含条目 ID。列表和搜索使用元数据 |
| 随机源 | `getrandom` 调用系统随机源。24 位密码生成采用拒绝采样，结果包含大小写字母、数字和符号 |

格式 1 文件在通过认证后可正常解锁，登录绑定和浏览器授权均为空。直接备份保留原始密文。程序写入主库时使用格式 2。

KDF 资源参数和格式版本由程序限定。解密前检查文件尺寸，认证成功后再按条目数、字段长度和合法分类解析。错误密码和认证失败均不会写回文件。实现见 [加密](../src/vault/crypto.rs)、[容器](../src/vault/codec.rs) 及 [字段规则](../src/vault/model.rs)。参数选择参考 [OWASP 的 Argon2id 建议](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html#argon2id)。

主密码不可重置。获得密文的人可以离线尝试猜测主密码，请勿重复使用其他网站的密码。更新主密码会校验现有文件并使用新盐重新派生外层密钥。旧快照保持原来的加密状态。如果旧凭据已经泄露，还需要在对应的服务上轮换密码或令牌。

## 保存和恢复

1. 进程通过排他文件句柄持有当前库的写入权。另一实例无法同时打开同一目录。
2. 更改在候选数据上完成。应用在内存中完成加密，以 SHA-256 核对磁盘内容是否与当前会话读取的版本相同。文件真实性由认证加密校验。
3. 在同目录中以随机名称独占创建临时文件，写入密文，执行 `sync_all`，再通过 [MoveFileExW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw) 同卷替换。成功后才更新界面数据。正常错误分支清理临时文件，进程被强制终止时可能留下密文临时文件。
4. 每份备份都是可独立恢复的完整密文。恢复时先校验外层密文和每条值，清除快照中的配对信息并重新加密，再保留原库的副本并替换主库。只要现有文件无法安全读取或复制，自动恢复就会中止。

版本检查可以发现一般的外部改写。具有同一账户权限的人仍可能绕过应用进行文件替换、回滚或删除。应用没有外部可信计数器，无法检测此前有效的整库快照被回放。请保留独立离线副本。详见 [文件访问](../src/vault/disk.rs) 和 [事务操作](../src/vault/mod.rs)。

## 解锁期间

- 长期持有的两份会话密钥使用独立的 [VirtualLock 内存页](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtuallock)，分配或锁页失败会返回错误。释放前先清零。Argon2 工作区、口令输入、值缓冲区和窗口像素缓冲区也在清理时执行擦除。
- 主密码输入框和值输入框解除窗口输入法关联。元数据在解锁后可见，编辑值、显示值、复制值、填充网页和校验恢复文件时会临时产生明文。值的详情默认使用固定数量的圆点，显示原文 12 秒后自动隐藏，窗口失焦时立即收起。
- 支持手动锁定、1 / 3 / 5 / 15 分钟空闲锁定、最小化锁定，以及收到系统休眠、会话锁定、注销或断开通知时锁定。无法注册 [Windows 会话通知](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/nf-wtsapi32-wtsregistersessionnotification) 时，切换到其他应用就锁定。

清零和锁页只覆盖应用可控的部分缓冲区。应用无法保证系统交换区、休眠文件、转储、寄存器及第三方组件中没有明文副本。受控设备上的键盘记录器、恶意输入法、调试器或其他有权读取进程内存的软件仍可窃取内容。

## 屏幕保护

「设置 → 防窥屏与防截屏」默认关闭。关闭状态下，录屏、屏幕共享、远控软件和任务栏预览可能看到窗口。密码框和值默认以圆点遮罩，键名、登录账号、网站和备注在解锁后可见。点眼睛显示的明文也可能被捕获。远控软件还可能同步剪贴板，请在使用前检查其设置。

开启后，桌面窗口向 Windows 请求 [WDA_EXCLUDEFROMCAPTURE](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity)。在支持该机制的捕获环境中，远程画面可能出现黑色缩略图，或看不到窗口。此开关只控制 Keyfold 桌面窗口，不保护网页、浏览器扩展面板、剪贴板或实体屏幕，也无法阻止拍照和所有录屏工具。

- 首次切换到开启状态会立即试用。15 秒内点击「保留开启」才会记住设置。按 `Esc`、切换到其他应用、锁库或等候超时可撤销试用。关闭开关立即生效。
- 确认后，在当前 Windows 用户的本地应用目录写入空标记 `%LOCALAPPDATA%\Keyfold\screen-protection.enabled`，下次显示窗口前读取。该标记不含凭据，不随密钥库备份和恢复迁移。
- 如果已确认开启后改为远程使用，请先正常退出 Keyfold。在文件资源管理器地址栏输入 `%LOCALAPPDATA%\Keyfold`，将 `screen-protection.enabled` 改名为 `screen-protection.disabled`，再启动程序。请保留 `vault.kfv` 和 `Backups` 原样。

## 浏览器连接

浏览器连接是可选功能。桌面端可单独使用。[Chrome](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging) 和 [Edge](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging) 通过当前用户注册的 Native Messaging 清单按需启动同一份 Keyfold.exe。清单只允许扩展 ID `dghbgahlgcmklleckcfclafjhefkmddd`。每条请求经标准输入输出处理，另一个短时本机命名管道与桌面端交换数据。管道拒绝远程客户端。系统没有为此打开 TCP 或 HTTP 监听端口。

### 配对与本地状态

- 桌面端只在解锁时接受新配对。扩展生成 32 字节随机令牌，以小写十六进制文本保存到当前浏览器配置的 [chrome.storage.local](https://developer.chrome.com/docs/extensions/reference/api/storage)，访问级别设为 `TRUSTED_CONTEXTS`。库内持久化的是令牌文本的 SHA-256 摘要。两端取摘要的前 8 个十六进制字符供人工比对。连接码用于核对，授权动作在桌面端完成，默认焦点在取消按钮上，请求 60 秒后过期。
- 配对最多 8 个配置。浏览器配置文件中的令牌是敏感的授权材料，浏览器的访问权限和动态脚本注册也会反映启用过的网站。扩展不向自己的存储写入账号、密码或主密码。浏览器自身的密码管理器、历史记录和同步功能遵循各自的设置。
- 改主密码、通过应用恢复备份和撤销连接会清除库内授权。锁库保留配对，销毁待处理的选择和会话。重新配对时，浏览器中已保存的网站权限仍可能有效。
- 本机通信检查浏览器传入的扩展来源、标准管道对端进程名，以及本机管道的双向进程 ID 和可执行文件路径。这些检查不等同于程序签名验证。扩展 ID、路径和连接码都无法单独证明代码可信。请保护程序、扩展目录、浏览器配置文件和当前 Windows 账户。

### 选择与填充

1. 扩展按用户操作请求[网站访问权限](https://developer.chrome.com/docs/extensions/develop/concepts/declare-permissions)。浏览器授权对应主机，Keyfold 另按规范化的 HTTPS 来源记录启用状态。网站脚本运行在顶层页面的隔离环境中。扩展后台使用浏览器提供的标签、框架、文档和来源信息核对资格，先检查授权再识别登录框。
2. 桌面端仅为已配对的配置查询明确绑定该来源的密码条目。候选列表含键名、账号及随机选择凭证，最多 32 条。没有任何查询可返回全部密码。浏览器只向桌面传入来源和操作所需信息，页面路径、查询参数、表单原有值、登录请求体和 Cookie 均不参与匹配。
3. 用户通过鼠标或键盘确认后，扩展再次核对活动标签、文档和来源。桌面端以 16 字节随机单次凭证核对配置、网站、条目、请求类型和库版本。凭证 30 秒后到期，候选框通常在 20 秒后收起。再次为同一配置和来源列出账号或完成一次选择，都会使该组旧选择失效。仅账号的登录步骤不解密密码。浏览器请求不会重置空闲计时。
4. 内容脚本在写入前复查页面、目标、焦点、字段可见性和表单提交地址。填入账号触发网页事件后会再次检查密码框。扩展不经剪贴板传输密码，也不调用表单提交。遇到跨来源表单、内嵌框架、多密码框、已填密码或字段变化会拒绝相应的填充操作。

**信任范围是整个网站来源。** 同一来源下的不同路径共享权限。候选框使用封闭的 Shadow DOM 减少与页面样式和脚本的互相干扰，网页仍可覆盖界面、伪造提示或自行处理输入事件。目标网站、站内脚本及有权读取页面的其他扩展可以读取已填入的信息，网站也可能自行提交。锁库和撤销只能阻止后续请求，无法收回已返回的数据。浏览器的内存、页面和缓存没有可保证的逐字节擦除机制。恶意本地程序或受损的浏览器配置超出本项目的保护范围。

实现见[配对与选择凭证](../src/browser/mod.rs)、[本机通信](../src/platform/native.rs)、[扩展后台](../src/extension/worker.js)、[网站权限](../src/extension/sites.js)及[登录框交互](../src/extension/login.js)。

## 剪贴板

复制时先设置 Windows 的 [历史记录和跨设备同步排除标记](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats#cloud-clipboard-and-clipboard-history-formats)，成功后再提交 Unicode 文本。应用默认在 30 秒后尝试清除，也可选择 15 或 60 秒。清理时在同一次剪贴板锁内检查所有者和[序列号](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclipboardsequencenumber)，用户随后复制的其他内容会保留。

剪贴板被其他应用占用时会重试。用户强制退出、终止进程或系统崩溃可能中断清理。第三方剪贴板管理器和目标应用可能自行留存内容。极敏感凭据应避免复制到不可信软件。实现见 [传输策略](../src/platform/transfer.rs) 和 [Windows 适配](../src/platform/clipboard.rs)。
