# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · **Türkçe** · [Русский](README_ru.md) · [Українська](README_uk.md)

**İnternet sağlayıcınız genel IP adresinizi değiştirdiğinde Cloudflare DNS kaydınız yeni adresi göstersin.** ElgDDNS, Rust ile yazılmış hafif bir dinamik DNS (DDNS) istemcisidir. Ağınızdaki bir bilgisayarda, NAS cihazında veya yönlendiricide çalıştırabilirsiniz. Arka planda güncellemeyi açtığınızda terminali kapatsanız bile IP adresi varsayılan olarak dakikada bir kontrol edilir. DNS kayıtları yalnızca gerektiğinde değiştirilir.

[Sürümü indir](https://github.com/ELGLabs/ElgDDNS/releases) · [Dinamik, statik veya Lite sürümünü seçin (İngilizce)](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # Komut satırından kurulum veya eşitleme
./elgddns tui   # Etkileşimli Ratatui panelini açma
```

![112×32 boyutunda bir terminalde ElgDDNS ana makine adı giriş ekranı ve iki logo arasındaki hareketli bağlantı](docs/tui.gif)

## Kaynak koddan derleme

Rust’ın kararlı sürümü ve bir C derleyicisi gerekir. Proje Linux üzerinde Rust 1.95 ile test edildi. Debian veya Ubuntu’da `build-essential`, `pkg-config` ve `cmake` paketlerini kurun. Sistemin libcurl kitaplığını kullanıyorsanız `libcurl4-openssl-dev` ve `ca-certificates` paketlerini de kurun. macOS’te Xcode Command Line Tools’u yükleyin.

Aşağıdaki komutları deponun kök dizininde çalıştırın. Zamanlanmış güncellemeleri kullanacaksanız çalıştırılabilir dosyayı ilk çalıştırmadan önce kalıcı konumuna taşıyın.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

Windows’ta derlemeden sonra deponun kök dizininde `.\target\release\elgddns.exe tui` komutunu çalıştırın. Yalnızca komut satırı arayüzünü ve arka plan güncellemelerini içeren daha küçük bir sürüm için `cargo build --locked --release --no-default-features` komutunu kullanın.

[Platformlar, OpenWrt ve Docker kılavuzu (İngilizce)](docs/en/platforms.md)

## Cloudflare bağlantısı

1. Cloudflare’da etkin olan bir bölgeden DDNS için ayrı bir ana makine adı seçin. Örneğin `home.example.com` kullanabilirsiniz. Uluslararası alan adlarını Punycode biçiminde girin.
2. Bu cihaza özel bir [Cloudflare API belirteci](https://dash.cloudflare.com/profile/api-tokens) oluşturun. **Zone Read** ve **DNS Write** (bazı panellerde **DNS Edit**) izinlerini verin. Erişimi yalnızca güncellenecek bölgelerle sınırlandırın. Global API Key kullanmayın.
3. Yukarıdaki komutlardan birini çalıştırın. Tek bir ad veya `example.com, home.example.com, nas.example.net` gibi virgülle ayrılmış tam adlar girin. Belirteci gizli alana yapıştırın. ElgDDNS her adın bölge ve kayıt kimliklerini bulur.
4. Algılanan IP adreslerini ve önerilen DNS değişikliklerini gözden geçirin. Yalnızca cihaz, ana makine adı ve kayıt türleri doğruysa `Y` tuşuna basın. Sistemin anahtar deposu kullanılamıyorsa belirteci şifrelemek için en az 12 karakterden oluşan benzersiz bir parola seçin.
5. Terminal kapandıktan sonra da eşitlemenin sürmesi için **Enable background updates?** sorusuna `Y` ile yanıt verin. Varsayılan 1 dakikalık aralık için `Enter` tuşuna basın veya dakika cinsinden **1 ile 1440** arasında bir tam sayı girin. Örneğin `7` ya da `90` yazabilirsiniz. Çıkmadan önce **You can close the terminal** iletisini bekleyin.

**En fazla 16 alan adı ve alt alan adı** bu cihazın genel IP adresini ve tek bir zamanlamayı paylaşır. Her ad için en fazla bir A ve bir AAAA kaydı yönetilir. Her adı gözden geçirin. DNS değişiklikleri son onaydan sonra uygulanır. Farklı belirteçler kullanıyorsanız adları ayrı gruplar halinde ekleyin.

Panelde `E` ile **Settings → Hostnames & tokens** bölümünü açın veya eşitlemeden sonra CLI menüsünü kullanın. `A` ile ad ekleyin, `E` ile adı ya da belirteci düzenleyin ve `R` ile bu cihazda bir adı yönetmeyi bırakın. Cloudflare kayıtları korunur. Belirteç alanında `Enter` tuşuna basarsanız gösterilen adın belirteci kullanılır.

**`v0.0.1` sürümünden mi geçiyorsunuz?** İkinci adı eklemeden önce zamanlanmış görevin kullandığı programı güncelleyin ve eski arka plan işlemini veya hizmetini yeniden başlatın. Yeni sürüm tek adlı kasayı otomatik olarak açar. Eski sürümler birden fazla ad içeren kasayı okuyamaz.

## Arka plan güncellemelerini değiştirme veya durdurma

`./elgddns tui` komutuyla paneli açın. Önce `S` (Settings) → `Enter` (Timer), sonra `Y` tuşuna basın. Yeni bir aralık girin, ekrandaki değeri korumak için `Enter` tuşuna basın veya durdurmak için `0` yazıp onaylayın. CLI içinde eşitlemeden sonra `T` seçeneğini kullanın. Mevcut ayarları korumak için `N` seçeneğini kullanın. Etkileşimsiz bir betikte varsayılan olarak tek bir eşitleme yapılır.

**Oturumu kapatmadan veya cihazı yeniden başlatmadan önce `Timer` satırına bakın.** Kullanıcı hesabına bağlı görevler için tekrar oturum açmanız gerekebilir. `Background / … min` görünüyorsa cihaz yeniden başladıktan sonra arka plan işlemini tekrar başlatın. Kesintisiz çalışması gereken sunucular için [açılışta çalıştırma](docs/en/services.md) ve [işletim sistemine göre zamanlama](docs/en/operations.md#background-updates) kılavuzlarına bakın (İngilizce).

## Paneli kullanma

**Settings** menüsünü açmak için `S` tuşuna basın. `↑` / `↓` veya `Tab` ile ilerleyin. Bir öğeyi açmak ya da değiştirmek için `Enter` tuşuna basın veya satıra tıklayın. `Esc` ile geri dönün. Görüntü ve fare ayarları bu oturum için geçerlidir. Genel bakışta **Q Close UI** zamanlamayı değiştirmeden paneli kapatır.

Terminaliniz fareyi destekliyorsa düğmelere tıklayabilirsiniz. Düğme üzerinde sürükleme yapmak tıklamayı iptal eder. Metin kopyalamak için `F2` tuşuna basın, metni her zamanki gibi seçin ve fare denetimini panele geri vermek için tekrar `F2` tuşuna basın. Bazı terminallerde `Shift` tuşunu basılı tutarak da metin seçebilirsiniz.

| Tuş | İşlev |
| --- | --- |
| `F2` | Fare denetimi ile metin seçimi arasında geçiş yapar |
| `F3` | Animasyonu duraklatır veya sürdürür |
| `F4` | Karakterler bozuk görünüyorsa ayrıntılı pikseller ile ASCII blokları arasında geçiş yapar |
| `↑` / `↓` veya fare tekerleği | Pencereye sığmayan içeriği kaydırır |
| `U` | IP önbellekte olsa bile tüm adları hemen denetler |
| `E` | Ana makine adları listesini açar |
| `←` / `→` | Genel bakışta adlar arasında geçiş yapar |
| `S` | Zamanlama, ana makine adı, belirteç, görünüm ve fare için `Settings` menüsünü açar |
| `T` | Arka plan güncellemelerini başlatır, zamanlamayı değiştirir veya durdurur |
| `F` | Genel bakış ekranında renkli ve tek renkli görünüm arasında geçiş yapar |
| `Q` / `Esc` | Panelden çıkar veya geçerli işlemi iptal eder |

**Pencere boyutu.** UTF-8 destekli, 80×24 boyutunda renkli bir terminalde iki logo ve kalın bir başlık görünür. Genişlik en az 92 sütunsa ve yükseklik yeterliyse ElgDDNS adı büyük harflerle gösterilir. Daha küçük pencerelerde forma yer açmak için başlık tek satıra iner. En küçük pencere boyutu 40×14’tür. DNS değişikliklerinin tamamı görünmüyorsa onaylamadan önce pencereyi büyütün.

**Görüntü ve hareket.** ElgDDNS terminal türünü, renk ve UTF-8 desteğini algılar. Yazı tipinizdeki her karakteri kontrol edemez. Kareler veya kesik çizgiler görürseniz `F4` tuşuna basın. Animasyonsuz başlatmak için `NO_MOTION=1`, tek renkli görünüm için `NO_COLOR=1` ayarını kullanın. `TERM=dumb` ile uygulama düz metin üzerinden giriş ister.

Animasyon hızı saniyede en fazla 8 kare, SSH üzerinden 4 kare, MIPS üzerinde ise 2,5 karedir. Metin seçerken veya terminal odağı kaybettiğini bildirdiğinde animasyon duraklar. Komut satırı ve zamanlanmış kontroller paneli çizmez.

## DNS’te neler değişir?

- **Mevcut kayıtlar.** ElgDDNS [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) ile yalnızca IP’yi değiştirir. TTL ve proxy ayarları korunur. İlk kurulumda yalnızca mevcut kayıtlarda bulunan ve cihazın algılayabildiği adres ailelerini yönetir.
- **Yeni ana makine adları.** Bağlantıya göre A, AAAA veya her iki kaydın oluşturulması önerilir. **Yeni kayıtlar DNS only modunu kullanır ve genel IP adresini herkese açık hâle getirir.** TTL değeri Auto olarak ayarlanır.
- **Çakışmalar.** CNAME, aynı türde birden fazla kayıt veya kayıt kimliğinde değişiklik olması ilgili güncellemeyi engeller. Bir adres ailesinin bağlantısı kesilirse diğerinin eşitlemesi sürebilir. ElgDDNS hiçbir kaydı silmez.
- **IP değişmezse.** Her zamanlanmış kontrolde Cloudflare DNS kayıtları okunur. Her ad için A ve AAAA tek sorguda alınır. Bir addaki hata diğerlerinin eşitlenmesini engellemez. Yalnızca eşleşmeyen kayıtlar güncellenir. **Last auto sync** son başarılı otomatik eşitlemeyi, **DNS verified** ise her kaydın en son ne zaman başarıyla doğrulandığını gösterir.
- **IP algılama.** OpenWrt’te WAN tarafında tek bir genel IPv4 adresi varsa bu adres tercih edilir. Diğer durumlarda HTTPS üzerinden [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) tanılama hizmeti kullanılır. Geçerli bir IP alınamazsa ilgili adres ailesinin DNS kayıtları korunur.

DDNS yönlendiricide bağlantı noktası açmaz ve CGNAT kısıtlamalarını aşmaz. VPN veya birden fazla internet bağlantısı kullanıyorsanız onaylamadan önce algılanan IP’yi kontrol edin.

## Yerel veriler ve güvenlik

ElgDDNS dosyalarını `~/.elglabs/elgddns/` dizininde saklar. Şifreli `vault.bin` dosyası belirteçleri ve yapılandırmayı içerir. `state.json` IP adreslerini, kayıt kimliklerinin özetlerini, hata durumlarını ve doğrulama zamanlarını önbelleğe alır. `schedule.json` zamanlamayı saklar. Kilit dosyaları eş zamanlı güncellemeleri önler. Belirteç yalnızca HTTPS üzerinden `api.cloudflare.com` adresine gönderilir. ELGLabs aracı sunucu işletmez.

[Kasa koruması, belirteç değiştirme ve zamanlanmış görevi kaldırma kılavuzuna](docs/en/operations.md) bakın (İngilizce). Belirtecin sızdığından şüpheleniyorsanız hemen [Cloudflare üzerinden yenileyin](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/).

## Lisans

ElgDDNS [GNU GPL sürüm 3](LICENSE) (`GPL-3.0-only`) kapsamında lisanslanmıştır. GPL kapsamındaki değiştirilmiş bir sürümü dağıtırken lisansı koruyun ve ilgili kaynak kodunu lisans koşullarına uygun şekilde sunun. [GNU SSS](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) kişisel kullanımı ve yeniden dağıtımı açıklar.
