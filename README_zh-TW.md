# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · **繁體中文** · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**即使網路業者更換了你的公用 IP，Cloudflare 上的網域名稱仍能指向正確的位址。** ElgDDNS 是以 Rust 撰寫的輕量級動態 DNS（DDNS）用戶端，可在電腦、NAS 或路由器上執行。啟用背景更新後，預設每分鐘檢查一次 IP。關閉終端機後也會繼續執行，僅在需要時修改 DNS 記錄。

[下載發行版](https://github.com/ELGLabs/ElgDDNS/releases) · [選擇動態連結、靜態連結或 Lite 版（英文）](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # 透過命令列設定或同步
./elgddns tui   # 開啟 Ratatui 互動式控制面板
```

![112×32 終端機中的 ElgDDNS 主機名稱輸入畫面，兩個標誌之間有動態連線](docs/tui.gif)

## 從原始碼編譯

需要穩定版 Rust 和 C 編譯器。本專案已在 Linux 上使用 Rust 1.95 測試。Debian 或 Ubuntu 請安裝 `build-essential`、`pkg-config` 和 `cmake`。使用系統的 libcurl 時，還需安裝 `libcurl4-openssl-dev` 和 `ca-certificates`。macOS 請安裝 Xcode Command Line Tools。

在專案根目錄執行以下指令。若要啟用排程，請先將執行檔移至固定位置，再首次執行。

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

在 Windows 上，編譯完成後從專案根目錄執行 `.\target\release\elgddns.exe tui`。若只需要命令列和背景更新，可用 `cargo build --locked --release --no-default-features` 編譯較小的版本。

[支援平台、OpenWrt 與 Docker（英文）](docs/en/platforms.md)

## 連接 Cloudflare

1. 在已啟用的 Cloudflare 區域中選擇一個 DDNS 專用的主機名稱，例如 `home.example.com`。國際化網域名稱請用 Punycode 格式輸入。
2. 為這台裝置建立專屬的 [Cloudflare API 權杖](https://dash.cloudflare.com/profile/api-tokens)。授予 **Zone Read** 與 **DNS Write**（部分介面顯示 **DNS Edit**）權限，並將存取範圍限制在需要更新的區域。請勿使用 Global API Key。
3. 執行上方任一指令。輸入一個完整主機名稱，或以半形逗號分隔多個名稱，例如 `example.com, home.example.com, nas.example.net`。將權杖貼到隱藏欄位。ElgDDNS 會自動查詢每個名稱的區域 ID 與記錄 ID。
4. 核對偵測到的 IP 位址和即將套用的 DNS 變更。確認裝置、主機名稱和記錄類型都正確後再按 `Y`。若系統沒有可用的金鑰儲存區，請設定一組至少 12 個字元的專用通關密語來加密權杖。
5. 若希望關閉終端機後繼續同步，看到 **Enable background updates?** 時按 `Y`。按 `Enter` 使用預設的 1 分鐘間隔，或輸入 **1 到 1440** 之間的整數，單位為分鐘，例如 `7` 或 `90`。看到 **You can close the terminal** 後再離開。

**最多可管理 16 個網域和子網域**，共用本機的公用 IP 和同一個排程。每個名稱最多有一筆 A 記錄和一筆 AAAA 記錄。請逐一檢查，最後一次確認後才會寫入 DNS。使用不同權杖時，請依權杖分組新增。

在總覽按 `E` 開啟 **Settings → Hostnames & tokens**，或在 CLI 同步後使用選單。按 `A` 新增、按 `E` 編輯名稱或權杖、按 `R` 停止在本機管理該名稱。Cloudflare 上的記錄會保留。在權杖欄位按 `Enter` 即可沿用所顯示名稱的權杖。

**從 `v0.0.1` 升級？** 新增第二個名稱前，請更新排程使用的執行檔，並重新啟動舊的背景程序或服務。新版會自動讀取原本的單一名稱保管庫，舊版無法讀取含多個名稱的保管庫。

## 變更或停止背景更新

開啟 `./elgddns tui`，先按 `S` (Settings) → `Enter` (Timer) 再按 `Y`。輸入新的間隔，按 `Enter` 保留畫面上的數值，或輸入 `0` 並確認以停止更新。在 CLI 中，同步後選擇 `T` 即可設定排程。選擇 `N` 保留現有設定。非互動式指令稿預設只同步一次。

**登出或重新開機前請查看 `Timer` 欄位。** 使用者排程可能需要重新登入才會恢復。若顯示 `Background / … min`，重新開機後請再次啟動背景程序。需持續運作的伺服器請參閱[開機自動執行](docs/en/services.md)及[各作業系統的排程方式](docs/en/operations.md#background-updates)（英文）。

## 控制面板操作

按 `S` 開啟 **Settings**。用 `↑` / `↓` 或 `Tab` 選取項目，按 `Enter` 開啟或切換選項，也可以直接點選該列。按 `Esc` 返回。顯示與滑鼠設定只在本次工作階段生效。在總覽畫面選擇 **Q Close UI** 只會關閉介面，不會停用現有排程。

終端機支援滑鼠時可直接點選按鈕。拖曳時經過按鈕會取消點選。要複製文字，請按 `F2`，照常選取文字，再按一次 `F2` 恢復滑鼠操作。部分終端機也支援按住 `Shift` 選取文字。

| 按鍵 | 功能 |
| --- | --- |
| `F2` | 在滑鼠操作與文字選取之間切換 |
| `F3` | 暫停或繼續播放動畫 |
| `F4` | 字元顯示異常時，在細緻像素與 ASCII 色塊之間切換 |
| `↑` / `↓` 或滑鼠滾輪 | 捲動超出視窗範圍的內容 |
| `U` | 立即檢查所有名稱，即使 IP 已快取 |
| `E` | 開啟主機名稱清單 |
| `←` / `→` | 在總覽切換主機名稱 |
| `S` | 開啟 `Settings` 管理排程、主機名稱、權杖、顯示與滑鼠 |
| `T` | 啟用背景更新、更改間隔或停止更新 |
| `F` | 在總覽畫面切換彩色與單色 |
| `Q` / `Esc` | 離開控制面板或取消目前的操作 |

**視窗大小。** 支援 UTF-8 的 80×24 彩色終端機可顯示兩個標誌和粗體標題。視窗寬度達 92 欄且高度足夠時，會顯示大型 ElgDDNS 標題。空間不足時，標題會縮成一行，讓表單有更多空間。最小尺寸為 40×14。若畫面未顯示所有 DNS 變更，請放大視窗再確認。

**顯示與動畫。** 程式會偵測終端機類型、色彩及 UTF-8 支援情形，但無法逐一檢查字型中的字形。若看到方框或斷線，請按 `F4`。設定 `NO_MOTION=1` 可在啟動時停用動畫，`NO_COLOR=1` 可使用單色模式。設定 `TERM=dumb` 後，程式會改用純文字提示。

動畫每秒最多 8 格，透過 SSH 為 4 格，在 MIPS 上為 2.5 格。選取文字或終端機回報失去焦點時會暫停動畫。命令列與排程檢查都不會繪製控制面板。

## DNS 記錄會有哪些變化？

- **現有記錄。** 透過 [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) 只更新 IP，保留 TTL 和代理設定。初次設定時，只管理已有記錄且裝置能偵測到的位址類型。
- **新主機名稱。** 程式會根據網路連線狀況，建議建立 A、AAAA 或兩種記錄。**新記錄採用 DNS only，會公開 IP 位址。** TTL 設為 Auto。
- **衝突。** 遇到 CNAME、同類型的重複記錄或記錄 ID 變更時，程式會停止受影響的更新。若某一種位址類型無法連線，另一種仍可同步。程式不會刪除記錄。
- **IP 未變更。** 每次排程到期仍會向 Cloudflare 查詢 DNS，每個名稱的 A 和 AAAA 共用一次查詢。某個名稱出錯時，其他名稱仍會同步。僅在記錄不符時才寫入。**Last auto sync** 顯示上次背景同步成功的時間，**DNS verified** 顯示每筆記錄上次驗證成功的時間。
- **偵測 IP。** OpenWrt 優先採用唯一的 WAN 公用 IPv4 位址。其他情況會透過 HTTPS 存取 [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) 診斷端點。若無法取得有效的 IP，該位址類型的 DNS 記錄會維持原狀。

DDNS 不會開啟路由器連接埠，也無法繞過 CGNAT。若使用 VPN 或多條網路線路，請先核對偵測到的 IP 再確認。

## 本機資料與安全性

資料存放於 `~/.elglabs/elgddns/`。`vault.bin` 加密儲存所有權杖和設定，`state.json` 快取 IP、記錄識別碼的雜湊值、失敗標記和驗證時間，`schedule.json` 儲存排程。鎖定檔可防止重複同步。權杖只會透過 HTTPS 傳送至 `api.cloudflare.com`。ELGLabs 沒有架設中繼伺服器。

請參閱[保護金鑰庫、更換權杖及移除排程（英文）](docs/en/operations.md)。若懷疑權杖外洩，請立即[在 Cloudflare 更新權杖](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/)。

## 授權條款

ElgDDNS 採用 [GNU GPL 第 3 版](LICENSE)（`GPL-3.0-only`）。散布受 GPL 規範的修改版時，請保留授權條款並依規定提供對應的原始碼。[GNU 常見問題](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic)說明了私人使用與再散布的規定。
