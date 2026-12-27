# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · **한국어** · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**인터넷 제공업체가 공인 IP를 바꿔도 Cloudflare DNS 레코드가 새 주소를 가리키도록 유지하세요.** ElgDDNS는 Rust로 만든 가벼운 동적 DNS(DDNS) 클라이언트입니다. 컴퓨터, NAS 또는 라우터에서 실행할 수 있습니다. 백그라운드 업데이트를 켜면 터미널을 닫아도 기본적으로 1분마다 IP를 확인하며, 필요할 때만 DNS를 변경합니다.

[릴리스 다운로드](https://github.com/ELGLabs/ElgDDNS/releases) · [동적 링크, 정적 링크 또는 Lite 버전 선택(영어)](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # 명령줄에서 설정하거나 동기화
./elgddns tui   # Ratatui 대화형 대시보드 열기
```

![112×32 터미널에 표시된 ElgDDNS 호스트 이름 입력 화면과 두 로고 사이를 잇는 움직이는 선](docs/tui.gif)

## 소스에서 빌드하기

안정 버전 Rust와 C 컴파일러가 필요합니다. Linux에서 Rust 1.95로 테스트했습니다. Debian 또는 Ubuntu에서는 `build-essential`, `pkg-config`, `cmake`를 설치하세요. 시스템 libcurl을 사용하는 빌드에는 `libcurl4-openssl-dev`와 `ca-certificates`도 필요합니다. macOS에서는 Xcode Command Line Tools를 설치하세요.

저장소 루트에서 아래 명령을 실행하세요. 예약 실행을 사용하려면 처음 실행하기 전에 실행 파일을 계속 사용할 위치로 옮기세요.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

Windows에서는 빌드 후 저장소 루트에서 `.\target\release\elgddns.exe tui`를 실행하세요. 백그라운드 업데이트를 지원하는 더 작은 CLI 전용 버전은 `cargo build --locked --release --no-default-features`로 빌드합니다.

[지원 플랫폼, OpenWrt 및 Docker 안내(영어)](docs/en/platforms.md)

## Cloudflare 연결하기

1. Cloudflare에서 활성화된 영역에 `home.example.com` 같은 DDNS 전용 호스트 이름을 정하세요. 국제화 도메인 이름은 Punycode 형식으로 입력하세요.
2. 이 기기 전용 [Cloudflare API 토큰](https://dash.cloudflare.com/profile/api-tokens)을 만드세요. **Zone Read** 및 **DNS Write**(일부 화면에서는 **DNS Edit**) 권한을 부여하고 업데이트할 영역으로만 범위를 제한하세요. Global API Key는 사용하지 마세요.
3. 위의 두 명령 중 하나를 실행하세요. 호스트 이름을 하나 입력하거나 `example.com, home.example.com, nas.example.net`처럼 쉼표로 구분해 여러 개를 입력하세요. 숨김 입력란에 토큰을 붙여 넣으면 각 이름의 영역 ID와 레코드 ID를 자동으로 찾습니다.
4. 감지된 IP 주소와 DNS 변경 내용을 검토하세요. 기기, 호스트 이름, 레코드 유형이 모두 맞을 때만 `Y`를 누르세요. 시스템 키 저장소를 사용할 수 없으면 토큰 암호화에 사용할 12자 이상의 고유한 암호를 설정하세요.
5. 터미널을 닫은 후에도 동기화하려면 **Enable background updates?** 질문에 `Y`를 누르세요. `Enter`로 기본값인 1분을 선택하거나 `7`, `90`처럼 **1~1440** 사이의 정수를 분 단위로 입력하세요. **You can close the terminal** 메시지가 표시되면 종료해도 됩니다.

**도메인과 하위 도메인을 합쳐 최대 16개**까지 관리할 수 있습니다. 모두 이 기기의 공인 IP와 하나의 일정을 공유합니다. 이름마다 A와 AAAA 레코드를 각각 하나씩 관리할 수 있습니다. 이름별로 검토하고 마지막에 확인하면 DNS에 반영됩니다. 토큰이 다르면 토큰별로 나누어 추가하세요.

개요 화면에서 `E`를 눌러 **Settings → Hostnames & tokens**를 열거나 CLI에서 동기화 후 메뉴를 사용하세요. `A`로 추가하고 `E`로 이름이나 토큰을 수정합니다. `R`로 이 기기에서 해당 이름의 관리를 중지해도 Cloudflare 레코드는 유지됩니다. 토큰 입력란에서 `Enter`를 누르면 표시된 이름의 토큰을 재사용합니다.

**`v0.0.1`에서 업그레이드하는 경우** 두 번째 이름을 추가하기 전에 예약 작업에서 사용하는 실행 파일을 업데이트하고 기존 백그라운드 프로세스나 서비스를 다시 시작하세요. 새 버전은 기존 단일 이름 보관함을 그대로 엽니다. 이전 버전에서는 여러 이름이 있는 보관함을 열 수 없습니다.

## 백그라운드 업데이트 변경 또는 중지

`./elgddns tui`를 열고 `S` (Settings) → `Enter` (Timer), `Y`를 차례로 누르세요. 새 간격을 입력하거나 `Enter`로 현재 값을 유지하세요. 중지하려면 `0`을 입력하고 확인하세요. 대화형 CLI에서는 동기화 후 `T`를 선택하세요. `N`을 선택하면 기존 설정이 유지됩니다. 비대화형 스크립트에서는 기본적으로 한 번만 동기화합니다.

**로그아웃하거나 재부팅하기 전에 `Timer` 항목을 확인하세요.** 사용자 계정에 등록한 작업은 다시 로그인해야 실행될 수 있습니다. `Background / … min`이 보이면 재부팅 후 백그라운드 프로세스를 다시 시작하세요. 항상 켜 두는 서버는 [부팅 시 시작하기](docs/en/services.md) 및 [운영체제별 예약 실행 방식](docs/en/operations.md#background-updates)(영어)을 참고하세요.

## 대시보드 조작법

`S`를 눌러 **Settings** 메뉴를 여세요. `↑` / `↓` 또는 `Tab`으로 이동하고 `Enter`로 항목을 열거나 설정을 전환하세요. 행을 직접 클릭해도 됩니다. `Esc`로 돌아갑니다. 화면 및 마우스 설정은 현재 세션에만 적용됩니다. 개요 화면에서 **Q Close UI** 를 선택하면 화면만 닫히고 기존 예약은 유지됩니다.

마우스를 지원하는 터미널에서는 버튼을 클릭할 수 있습니다. 버튼 위로 드래그하면 클릭이 취소됩니다. 텍스트를 복사하려면 `F2`를 누르고 평소처럼 선택한 다음 다시 `F2`를 눌러 마우스 조작으로 돌아가세요. 일부 터미널에서는 `Shift`를 누른 채로 선택할 수도 있습니다.

| 키 | 기능 |
| --- | --- |
| `F2` | 마우스 조작과 텍스트 선택 전환 |
| `F3` | 애니메이션 일시 정지 또는 재개 |
| `F4` | 글자가 깨질 때 세밀한 픽셀과 ASCII 블록 사이에서 전환 |
| `↑` / `↓` 또는 마우스 휠 | 화면을 벗어난 내용 스크롤 |
| `U` | 캐시 여부와 관계없이 지금 모든 이름 확인 |
| `E` | 호스트 이름 목록 열기 |
| `←` / `→` | 개요 화면에서 호스트 이름 전환 |
| `S` | `Settings`에서 예약, 호스트 이름, 토큰, 화면 및 마우스 설정 |
| `T` | 백그라운드 업데이트 시작, 간격 변경 또는 중지 |
| `F` | 개요 화면에서 컬러와 흑백 전환 |
| `Q` / `Esc` | 대시보드 종료 또는 현재 작업 취소 |

**창 크기.** UTF-8을 지원하는 80×24 컬러 터미널에는 두 로고와 굵은 제목이 표시됩니다. 너비가 92열 이상이고 높이가 충분하면 큰 ElgDDNS 배너가 나타납니다. 공간이 부족하면 제목을 한 줄로 줄여 입력 양식을 우선 표시합니다. 최소 크기는 40×14입니다. DNS 변경 내용이 모두 보이지 않으면 창을 키운 뒤 확인하세요.

**화면과 애니메이션.** ElgDDNS는 터미널 종류, 색상 및 UTF-8 지원 여부를 감지하지만 글꼴의 모든 문자를 검사할 수는 없습니다. 네모 상자나 끊어진 선이 보이면 `F4`를 누르세요. 시작할 때 애니메이션을 끄려면 `NO_MOTION=1`, 흑백으로 표시하려면 `NO_COLOR=1`을 설정하세요. `TERM=dumb` 환경에서는 일반 텍스트로 입력을 받습니다.

애니메이션은 초당 최대 8프레임이며 SSH에서는 4프레임, MIPS에서는 2.5프레임입니다. 텍스트를 선택하거나 터미널이 포커스를 잃었다고 알리면 일시 정지합니다. CLI와 예약 작업은 대시보드를 그리지 않습니다.

## DNS에서 바뀌는 항목

- **기존 레코드.** [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/)로 IP만 업데이트하여 TTL과 프록시 설정을 유지합니다. 처음 설정할 때는 기존 레코드 중 기기에서 감지할 수 있는 주소 유형만 관리합니다.
- **새 호스트 이름.** 네트워크 연결 상태에 따라 A, AAAA 또는 두 레코드 모두를 만들도록 제안합니다. **새 레코드는 DNS only 모드로 생성되며 공인 IP가 노출됩니다.** TTL은 Auto입니다.
- **충돌.** CNAME, 같은 유형의 중복 레코드 또는 레코드 ID 변경이 감지되면 해당 업데이트를 중단합니다. 한 주소 유형의 연결이 끊겨도 다른 유형은 계속 동기화할 수 있습니다. 레코드를 삭제하지 않습니다.
- **IP가 그대로인 경우.** 예약 시간이 되면 매번 Cloudflare DNS를 조회합니다. 이름마다 A와 AAAA를 한 번에 조회하고 값이 다른 레코드만 수정합니다. 한 이름에서 오류가 나도 나머지는 계속 동기화합니다. **Last auto sync** 항목은 마지막으로 성공한 자동 동기화 시점을, **DNS verified** 항목은 각 레코드의 마지막 검증 성공 시점을 표시합니다.
- **IP 감지.** OpenWrt에서는 WAN에 공인 IPv4 주소가 하나만 있으면 그 주소를 우선 사용합니다. 그 외에는 HTTPS로 [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) 진단 엔드포인트를 이용합니다. 유효한 IP를 얻지 못하면 해당 유형의 DNS 레코드를 유지합니다.

DDNS는 라우터 포트를 열거나 CGNAT를 우회하지 않습니다. VPN이나 여러 인터넷 회선을 사용하는 경우 감지된 IP를 확인한 후 진행하세요.

## 로컬 데이터와 보안

데이터는 `~/.elglabs/elgddns/`에 저장됩니다. `vault.bin`은 모든 토큰과 설정을 암호화해 보관하고, `state.json`은 IP, 레코드 식별자의 해시, 실패 여부와 검증 시간을 캐시합니다. `schedule.json`은 예약 정보를 저장합니다. 잠금 파일은 동시 업데이트를 방지합니다. 토큰은 HTTPS를 통해 `api.cloudflare.com`에만 전송됩니다. ELGLabs는 중계 서버를 운영하지 않습니다.

[보관소 보호, 토큰 교체 및 예약 제거 안내(영어)](docs/en/operations.md)를 참고하세요. 유출이 의심되면 즉시 [Cloudflare에서 토큰을 교체하세요](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/).

## 라이선스

ElgDDNS에는 [GNU GPL 버전 3](LICENSE)(`GPL-3.0-only`)이 적용됩니다. GPL이 적용되는 수정본을 배포할 때는 라이선스를 유지하고 그 조건에 따라 해당 소스 코드를 제공하세요. 개인적 사용과 재배포에 관한 설명은 [GNU FAQ](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic)를 참고하세요.
