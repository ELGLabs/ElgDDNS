# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · **简体中文** · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**即使运营商更换了公网 IP，你的 Cloudflare 域名也能继续指向正确的地址。** ElgDDNS 是一个用 Rust 编写的轻量级动态 DNS（DDNS）客户端，可在电脑、NAS 或路由器上运行。开启后台更新后，默认每分钟检查一次 IP，关闭终端后也会继续运行。只有在需要时才会修改 DNS 记录。

[下载发布版](https://github.com/ELGLabs/ElgDDNS/releases) · [选择动态链接、静态链接或 Lite 版（英文）](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # 通过命令行配置或同步
./elgddns tui   # 打开 Ratatui 交互式面板
```

![112×32 终端中的 ElgDDNS 主机名输入界面，两个标志之间有动态连线](docs/tui.gif)

## 从源码编译

需要稳定版 Rust 和 C 编译器。项目已在 Linux 上使用 Rust 1.95 测试。Debian 或 Ubuntu 用户请安装 `build-essential`、`pkg-config` 和 `cmake`。使用系统 libcurl 编译时还需安装 `libcurl4-openssl-dev` 和 `ca-certificates`。在 macOS 上请安装 Xcode Command Line Tools。

在项目根目录运行以下命令。如果打算启用定时任务，请在首次运行前将可执行文件移至固定位置。

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

在 Windows 上，编译后从项目根目录运行 `.\target\release\elgddns.exe tui`。只需命令行和后台更新功能时，可用 `cargo build --locked --release --no-default-features` 编译体积更小的版本。

[支持的平台、OpenWrt 和 Docker（英文）](docs/en/platforms.md)

## 连接 Cloudflare

1. 在已激活的 Cloudflare 区域中选一个专用于 DDNS 的主机名，例如 `home.example.com`。国际化域名请使用 Punycode 格式。
2. 为这台设备单独创建 [Cloudflare API 令牌](https://dash.cloudflare.com/profile/api-tokens)。授予 **Zone Read** 和 **DNS Write**（部分界面显示为 **DNS Edit**）权限，并将范围限制在需要更新的区域。请勿使用 Global API Key。
3. 运行上面的任一命令。输入一个完整主机名，或用英文逗号分隔多个名称，例如 `example.com, home.example.com, nas.example.net`。将令牌粘贴到隐藏输入框中。ElgDDNS 会自动查找每个名称的区域 ID 和记录 ID。
4. 核对检测到的 IP 地址及即将应用的 DNS 更改。确认设备、主机名和记录类型都正确后再按 `Y`。如果系统没有可用的密钥库，请设置一个至少包含 12 个字符的专用密码来加密令牌。
5. 若要在关闭终端后继续同步，看到 **Enable background updates?** 时按 `Y`。按 `Enter` 使用默认的 1 分钟间隔，或输入 **1 到 1440** 之间的整数，单位为分钟，例如 `7` 或 `90`。等到出现 **You can close the terminal** 后再退出。

**最多可管理 16 个域名和子域名**，共用本机的公网 IP 和同一个定时任务。每个名称最多有一条 A 记录和一条 AAAA 记录。请逐个查看，最后一次确认后才会写入 DNS。使用不同令牌时，请按令牌分组添加。

在概览中按 `E` 打开 **Settings → Hostnames & tokens**，或在 CLI 同步后使用菜单。按 `A` 添加，按 `E` 修改名称或令牌，按 `R` 停止在本机管理该名称。Cloudflare 上的记录会保留。在令牌输入框按 `Enter` 可沿用所显示名称的令牌。

**从 `v0.0.1` 升级？** 添加第二个名称前，请更新定时任务调用的程序，并重启旧的后台进程或服务。新版会自动读取原来的单名称密钥库，旧版无法读取包含多个名称的密钥库。

## 修改或停止后台更新

打开 `./elgddns tui`，按 `S` (Settings) → `Enter` (Timer) 再按 `Y`。输入新间隔，按 `Enter` 可保留当前值，输入 `0` 并确认可停止任务。在 CLI 中，同步后选择 `T` 即可设置定时任务。选择 `N` 保持原有设置。非交互式脚本默认只同步一次。

**注销或重启前请查看 `Timer` 一行。** 用户级任务可能需要重新登录才能恢复。如果显示 `Background / … min`，重启后需重新启动后台进程。需要持续运行的服务器请参阅[开机自启](docs/en/services.md)和[各系统的调度方式](docs/en/operations.md#background-updates)（英文）。

## 面板操作

按 `S` 打开 **Settings**。用 `↑` / `↓` 或 `Tab` 选择，按 `Enter` 打开或切换选项，也可以直接点击对应的行。按 `Esc` 返回。显示和鼠标设置只对当前会话生效。在概览页选择 **Q Close UI** 只会关闭界面，已有定时任务不受影响。

终端支持鼠标时可以直接点击按钮。拖动鼠标经过按钮会取消点击。要复制文字，请按 `F2`，像平时一样选择文字，再按 `F2` 恢复鼠标操作。部分终端也支持按住 `Shift` 选择文字。

| 按键 | 功能 |
| --- | --- |
| `F2` | 在鼠标操作和文本选择之间切换 |
| `F3` | 暂停或恢复动画 |
| `F4` | 字符显示异常时，在精细像素和 ASCII 色块之间切换 |
| `↑` / `↓` 或滚轮 | 内容超出窗口时滚动 |
| `U` | 立即检查所有名称，即使 IP 已缓存 |
| `E` | 打开主机名列表 |
| `←` / `→` | 在概览中切换主机名 |
| `S` | 打开 `Settings`，管理定时任务、主机名、令牌、显示和鼠标 |
| `T` | 启用后台更新、修改间隔或停止更新 |
| `F` | 在概览页面切换彩色和单色 |
| `Q` / `Esc` | 退出面板或取消当前操作 |

**窗口大小。** 支持 UTF-8 的 80×24 彩色终端可显示两个标志及粗体标题。窗口宽度达到 92 列且高度足够时，会显示大号 ElgDDNS 标题。空间不足时，标题缩为一行，为表单留出空间。最小尺寸为 40×14。如果看不全 DNS 更改，请先放大窗口再确认。

**显示与动画。** 程序会检测终端类型、颜色和 UTF-8 支持情况，但无法逐个检查字体中的字形。看到方框或断线时请按 `F4`。设置 `NO_MOTION=1` 可在启动时关闭动画，`NO_COLOR=1` 可使用单色模式。设置 `TERM=dumb` 后程序使用纯文本提示。

动画最高为每秒 8 帧，SSH 下为 4 帧，MIPS 上为 2.5 帧。选择文字或终端报告失去焦点时，动画会暂停。命令行和定时任务不绘制面板。

## DNS 记录会如何变化？

- **已有记录。** 通过 [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) 仅更新 IP，保留 TTL 和代理设置。首次配置时只接管已有记录且设备能检测到的地址类型。
- **新主机名。** 根据网络连接情况，程序会建议创建 A、AAAA 或两者。**新记录使用 DNS only，公网 IP 会公开。** TTL 设为 Auto。
- **冲突。** 遇到 CNAME、同类型重复记录或记录 ID 变化时，程序会停止相关更新。某一地址类型断网时，另一种仍可同步。程序不会删除记录。
- **IP 未变。** 每次到期仍会向 Cloudflare 查询 DNS，每个名称的 A 和 AAAA 共用一次查询。一个名称出错时，其他名称仍会同步。仅当记录不符时才写入。**Last auto sync** 显示上次后台同步成功的时间，**DNS verified** 显示每条记录上次验证成功的时间。
- **IP 检测。** OpenWrt 优先使用唯一的 WAN 公网 IPv4 地址。其他情况通过 HTTPS 访问 [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) 诊断端点。如果未能获取有效 IP，该地址类型的 DNS 记录会保持不变。

DDNS 不会打开路由器端口，也不能绕过 CGNAT。使用 VPN 或多条网络线路时，请在确认前核对检测到的 IP。

## 本地数据与安全

数据存放在 `~/.elglabs/elgddns/`。`vault.bin` 加密保存所有令牌和配置，`state.json` 缓存 IP、记录标识的哈希值、失败标记和验证时间，`schedule.json` 保存定时设置。锁文件防止重复同步。令牌仅通过 HTTPS 发往 `api.cloudflare.com`。ELGLabs 不提供中转服务器。

参阅[密钥库保护、替换令牌和移除任务（英文）](docs/en/operations.md)。如果怀疑令牌泄露，请立即[在 Cloudflare 中轮换令牌](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/)。

## 许可证

ElgDDNS 采用 [GNU GPL 第 3 版](LICENSE)（`GPL-3.0-only`）。分发受 GPL 约束的修改版时，请保留许可证，并按其条款提供相应源码。[GNU 常见问题](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic)解释了私人使用和再分发的区别。
