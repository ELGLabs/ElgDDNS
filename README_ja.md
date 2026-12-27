# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · **日本語** · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**プロバイダーがグローバル IP アドレスを変更しても、Cloudflare の DNS レコードを最新の状態に保てます。** ElgDDNS は Rust 製の軽量なダイナミック DNS（DDNS）クライアントです。パソコン、NAS、ルーターで動作します。バックグラウンド更新を有効にすると、端末を閉じた後も既定で 1 分ごとに IP を確認し、必要なときだけ DNS レコードを書き換えます。

[リリースをダウンロード](https://github.com/ELGLabs/ElgDDNS/releases) · [動的リンク版、静的リンク版、Lite 版の選び方（英語）](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # コマンドラインで初期設定または同期を行う
./elgddns tui   # Ratatui の対話型ダッシュボードを開く
```

![112×32 の端末に表示された ElgDDNS のホスト名入力画面。2 つのロゴを結ぶ線が動きます](docs/tui.gif)

## ソースからビルドする

安定版の Rust と C コンパイラーが必要です。Linux では Rust 1.95 でテストしています。Debian または Ubuntu では `build-essential`、`pkg-config`、`cmake` をインストールしてください。システムの libcurl を使う場合は `libcurl4-openssl-dev` と `ca-certificates` も必要です。macOS では Xcode Command Line Tools をインストールします。

リポジトリのルートで次のコマンドを実行します。定期実行を予定している場合は、初回起動の前に実行ファイルを常設の場所に移してください。

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

Windows ではビルド後、リポジトリのルートから `.\target\release\elgddns.exe tui` を実行します。バックグラウンド更新に対応した小さな CLI 専用版は `cargo build --locked --release --no-default-features` でビルドできます。

[対応環境、OpenWrt、Docker（英語）](docs/en/platforms.md)

## Cloudflare に接続する

1. Cloudflare で有効なゾーンに、`home.example.com` などの DDNS 専用ホスト名を用意します。国際化ドメイン名は Punycode 形式で入力してください。
2. この端末専用の [Cloudflare API トークン](https://dash.cloudflare.com/profile/api-tokens)を作成します。**Zone Read** と **DNS Write**（画面によっては **DNS Edit**）を許可し、対象を更新するゾーンだけに限定します。Global API Key は使わないでください。
3. 冒頭のどちらかのコマンドを実行します。ホスト名は 1 つ、または `example.com, home.example.com, nas.example.net` のように半角カンマで区切って複数入力できます。非表示の欄にトークンを貼り付けると、各ホストのゾーン ID とレコード ID が自動で取得されます。
4. 検出された IP アドレスと DNS の変更内容を確認します。端末、ホスト名、レコードの種類が正しい場合のみ `Y` を押します。システムの鍵ストアが使えない場合は、トークンの暗号化用に 12 文字以上の専用パスフレーズを設定します。
5. 端末を閉じた後も同期するには、**Enable background updates?** と表示されたら `Y` を押します。`Enter` で既定の 1 分を選ぶか、`7` や `90` のように **1～1440** の整数を分単位で入力します。**You can close the terminal** と表示されてから終了してください。

**ドメインとサブドメインを合計 16 件まで**管理できます。すべての名前でこの端末の公開 IP とスケジュールを共有します。各名前の A と AAAA はそれぞれ 1 件までです。内容を 1 件ずつ確認し、最後に確定すると DNS に反映されます。トークンが異なる場合はグループを分けて追加します。

概要画面で `E` を押すと **Settings → Hostnames & tokens** が開きます。CLI では同期後のメニューを使います。`A` で追加、`E` で名前やトークンの編集、`R` でこの端末での管理を停止します。Cloudflare のレコードは残ります。トークン欄で `Enter` を押すと、表示された名前のトークンを再利用します。

**`v0.0.1` からの移行**　2 件目を追加する前に、定期実行に使うプログラムを更新し、旧版のワーカーやサービスを再起動してください。新版では既存の 1 件用の保管庫をそのまま開けます。旧版では複数の名前を含む保管庫を開けません。

## 更新間隔を変更する、または更新を停止する

`./elgddns tui` を開き、`S` (Settings) → `Enter` (Timer)、`Y` の順に押します。新しい間隔を入力するか、`Enter` で表示中の値を維持します。停止するには `0` を入力して確定します。対話型 CLI では同期後に `T` を選びます。`N` で設定を変更せずに終了します。非対話型のスクリプトでは、既定で 1 回だけ同期します。

**ログアウトや再起動の前に `Timer` 欄を確認してください。** ユーザー単位のスケジュールでは再ログインが必要な場合があります。`Background / … min` と表示される場合は、再起動後にバックグラウンド処理をもう一度開始してください。常時稼働するサーバーについては[起動時の自動実行](docs/en/services.md)と [OS ごとの動作](docs/en/operations.md#background-updates)（英語）をご覧ください。

## ダッシュボードの操作

`S` で **Settings** を開きます。`↑` / `↓` または `Tab` で項目を選び、`Enter` で開くか設定を切り替えます。行を直接クリックすることもできます。`Esc` で戻ります。表示とマウスの設定は今回のセッションにのみ適用されます。概要画面の **Q Close UI** は画面だけを閉じ、既存のスケジュールは維持します。

マウス対応の端末ではボタンをクリックできます。ドラッグするとクリックは取り消されます。テキストをコピーするには `F2` を押し、通常どおり選択してから、もう一度 `F2` を押してマウス操作に戻ります。端末によっては `Shift` を押しながら選択することもできます。

| キー | 操作 |
| --- | --- |
| `F2` | マウス操作とテキスト選択を切り替える |
| `F3` | アニメーションを一時停止または再開する |
| `F4` | 表示が崩れたときに精細なピクセルと ASCII ブロックを切り替える |
| `↑` / `↓` またはマウスホイール | 画面に収まらない内容をスクロールする |
| `U` | キャッシュに関係なくすべての名前を今すぐ確認する |
| `E` | ホスト名の一覧を開く |
| `←` / `→` | 概要画面でホスト名を切り替える |
| `S` | `Settings` でスケジュール、ホスト名、トークン、表示、マウスを設定する |
| `T` | バックグラウンド更新の開始、間隔の変更、停止 |
| `F` | 概要画面でカラーとモノクロを切り替える |
| `Q` / `Esc` | ダッシュボードを終了するか、現在の操作を取り消す |

**画面サイズ。** UTF-8 対応の 80×24 のカラー端末では、2 つのロゴと太字のタイトルを表示します。幅が 92 桁以上で高さに余裕があれば、大きな ElgDDNS のバナーを表示します。狭い画面では入力欄を優先してタイトルを 1 行にまとめます。最小サイズは 40×14 です。DNS の変更内容がすべて見えない場合は、確定する前にウィンドウを広げてください。

**表示とアニメーション。** 端末の種類、色、UTF-8 への対応状況は自動で判定します。フォントの全グリフまでは確認できないため、四角い代替文字や途切れた線が見えたら `F4` を押してください。起動時から動きを止めるには `NO_MOTION=1`、モノクロにするには `NO_COLOR=1` を設定します。`TERM=dumb` ではテキスト形式の入力に切り替わります。

アニメーションは通常最大 8 フレーム毎秒、SSH では 4、MIPS では 2.5 です。テキストの選択中と、端末からフォーカスが外れたことが通知されたときは一時停止します。CLI と定期実行時にはダッシュボードを描画しません。

## DNS のどこが変わるか

- **既存のレコード。** [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) で IP だけを更新し、TTL とプロキシ設定を維持します。初回は既存のレコードのうち、端末で検出できたアドレスの種類だけを管理します。
- **新しいホスト名。** 接続状況に応じて A、AAAA、または両方の作成を提案します。**新規レコードは DNS only で、グローバル IP が公開されます。** TTL は Auto です。
- **競合。** CNAME、同じ種類の重複レコード、レコード ID の変更を検出すると、該当する更新を停止します。片方の IP 系統が使えなくても、もう片方は同期できます。レコードを削除することはありません。
- **IP が変わらない場合。** 定期実行のたびに Cloudflare の DNS を確認します。ホスト名ごとに A と AAAA をまとめて取得し、差分がある場合のみ更新します。1 件が失敗しても他の名前の同期は続きます。**Last auto sync** は最後に成功した自動同期、**DNS verified** は各レコードの検証に最後に成功した時点を示します。
- **IP の検出。** OpenWrt では WAN 側のグローバル IPv4 アドレスが 1 つだけあれば、それを優先します。それ以外は HTTPS で [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) の診断用エンドポイントを利用します。有効な IP を取得できない場合、その種類の DNS レコードは変更されません。

DDNS でルーターのポート開放や CGNAT の回避はできません。VPN や複数の回線を使う場合は、確定する前に検出された IP を確認してください。

## ローカルデータとセキュリティ

保存先は `~/.elglabs/elgddns/` です。`vault.bin` にすべてのトークンと設定を暗号化して保存し、`state.json` に IP、レコード識別子のハッシュ、失敗フラグ、検証時刻をキャッシュします。`schedule.json` にはスケジュールを保存します。ロックファイルで同時更新を防ぎます。トークンの送信先は HTTPS の `api.cloudflare.com` だけです。ELGLabs の中継サーバーはありません。

[保管庫の保護、トークンの交換、スケジュールの削除（英語）](docs/en/operations.md)もご覧ください。漏えいが疑われる場合は、すぐに [Cloudflare でトークンを更新](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/)してください。

## ライセンス

ElgDDNS は [GNU GPL バージョン 3](LICENSE)（`GPL-3.0-only`）で提供されます。GPL の対象となる変更版を配布する場合は、ライセンスを保持し、条項に従って対応するソースコードを提供してください。私的利用と再配布については [GNU FAQ](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) をご覧ください。
