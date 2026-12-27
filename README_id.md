# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · **Bahasa Indonesia**

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**Jaga agar catatan DNS Cloudflare tetap mengarah ke IP publik Anda saat penyedia internet mengganti alamatnya.** ElgDDNS adalah klien Dynamic DNS (DDNS) ringan yang ditulis dalam Rust. Jalankan di komputer, NAS, atau router di jaringan Anda. Jika pembaruan latar belakang aktif, alamat IP diperiksa setiap menit secara default, bahkan setelah terminal ditutup. Catatan DNS hanya diubah jika perlu.

[Unduh rilis](https://github.com/ELGLabs/ElgDDNS/releases) · [Pilih versi dinamis, statis, atau Lite (bahasa Inggris)](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # Atur atau sinkronkan melalui baris perintah
./elgddns tui   # Buka dasbor interaktif Ratatui
```

![Formulir nama host ElgDDNS pada terminal 112×32 dengan animasi garis yang menghubungkan kedua logo](docs/tui.gif)

## Kompilasi dari kode sumber

Gunakan Rust versi stabil dan kompiler C. Proyek ini telah diuji dengan Rust 1.95 di Linux. Pada Debian atau Ubuntu, pasang `build-essential`, `pkg-config`, dan `cmake`. Jika menggunakan libcurl sistem, pasang juga `libcurl4-openssl-dev` dan `ca-certificates`. Di macOS, pasang Xcode Command Line Tools.

Jalankan perintah berikut dari direktori utama repositori. Jika ingin mengaktifkan jadwal, pindahkan berkas program ke lokasi tetap sebelum menjalankannya untuk pertama kali.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

Di Windows, jalankan `.\target\release\elgddns.exe tui` dari direktori utama repositori setelah kompilasi. Untuk membuat versi CLI yang lebih kecil dan tetap mendukung pembaruan latar belakang, gunakan `cargo build --locked --release --no-default-features`.

[Panduan platform, OpenWrt, dan Docker dalam bahasa Inggris](docs/en/platforms.md)

## Hubungkan ke Cloudflare

1. Pilih nama host khusus DDNS, misalnya `home.example.com`, di zona Cloudflare yang aktif. Masukkan nama domain internasional dalam format Punycode.
2. Buat [token API Cloudflare](https://dash.cloudflare.com/profile/api-tokens) khusus untuk perangkat ini. Berikan izin **Zone Read** dan **DNS Write** (**DNS Edit** di beberapa dasbor). Batasi akses hanya ke zona yang perlu diperbarui. Jangan gunakan Global API Key.
3. Jalankan salah satu perintah di atas. Masukkan satu nama atau beberapa nama lengkap yang dipisahkan koma, misalnya `example.com, home.example.com, nas.example.net`. Tempel token di kolom tersembunyi. ElgDDNS mencari ID zona dan ID catatan untuk setiap nama.
4. Periksa alamat IP yang terdeteksi dan perubahan DNS yang diusulkan. Tekan `Y` hanya jika perangkat, nama host, dan jenis catatan sudah benar. Jika penyimpanan kunci sistem tidak tersedia, buat frasa sandi unik minimal 12 karakter untuk mengenkripsi token.
5. Agar sinkronisasi berlanjut setelah terminal ditutup, tekan `Y` saat muncul **Enable background updates?** Tekan `Enter` untuk memakai interval bawaan 1 menit, atau masukkan bilangan bulat dari **1 hingga 1440** menit, misalnya `7` atau `90`. Tunggu sampai muncul **You can close the terminal** sebelum keluar.

**Hingga 16 domain dan subdomain** dapat menggunakan IP publik perangkat ini dan satu jadwal yang sama. Setiap nama dapat memiliki satu catatan A dan satu AAAA. Tinjau setiap nama. Perubahan DNS diterapkan setelah konfirmasi terakhir. Jika token berbeda, tambahkan nama dalam kelompok terpisah.

Tekan `E` di dasbor untuk membuka **Settings → Hostnames & tokens**, atau gunakan menu CLI setelah sinkronisasi. Tekan `A` untuk menambah, `E` untuk mengedit nama atau token, dan `R` untuk berhenti mengelola nama di perangkat ini. Catatan di Cloudflare tetap ada. Tekan `Enter` di kolom token untuk menggunakan kembali token dari nama yang ditampilkan.

**Beralih dari `v0.0.1`?** Perbarui program yang dijalankan oleh penjadwal dan mulai ulang proses atau layanan lama sebelum menambah nama kedua. Versi baru membuka brankas satu nama secara otomatis. Versi lama tidak dapat membaca brankas berisi beberapa nama.

## Ubah atau hentikan pembaruan latar belakang

Buka `./elgddns tui`, tekan `S` (Settings) → `Enter` (Timer), lalu `Y`. Masukkan interval baru, tekan `Enter` untuk mempertahankan nilai yang ditampilkan, atau ketik `0` dan konfirmasikan untuk berhenti. Di CLI, pilih `T` setelah sinkronisasi. Pilih `N` untuk mempertahankan pengaturan saat ini. Dalam skrip noninteraktif, secara default CLI hanya menyinkronkan satu kali.

**Periksa baris `Timer` sebelum keluar dari akun atau memulai ulang perangkat.** Jadwal pengguna mungkin mengharuskan Anda masuk lagi. Jika muncul `Background / … min`, jalankan kembali proses latar belakang setelah perangkat dimulai ulang. Untuk server yang harus selalu aktif, lihat [cara menjalankan saat boot](docs/en/services.md) dan [penjadwalan per sistem operasi](docs/en/operations.md#background-updates) dalam bahasa Inggris.

## Kontrol dasbor

Tekan `S` untuk membuka **Settings**. Gunakan `↑` / `↓` atau `Tab` untuk berpindah, lalu tekan `Enter` untuk membuka atau mengubah opsi. Anda juga dapat mengeklik barisnya. Tekan `Esc` untuk kembali. Pengaturan tampilan dan mouse hanya berlaku selama sesi ini. Di layar ringkasan, **Q Close UI** menutup panel tanpa mengubah jadwal.

Klik tombol jika terminal mendukung mouse. Menyeret kursor melintasi tombol akan membatalkan klik. Untuk menyalin teks, tekan `F2`, pilih teks seperti biasa, lalu tekan `F2` lagi untuk mengembalikan kontrol mouse ke dasbor. Beberapa terminal juga mendukung pemilihan teks sambil menahan `Shift`.

| Tombol | Fungsi |
| --- | --- |
| `F2` | Beralih antara kontrol mouse dan pemilihan teks |
| `F3` | Jeda atau lanjutkan animasi |
| `F4` | Beralih antara piksel halus dan blok ASCII jika karakter rusak |
| `↑` / `↓` atau roda mouse | Gulir jika isi tidak muat di layar |
| `U` | Periksa semua nama sekarang, meski IP tersimpan di cache |
| `E` | Buka daftar nama host |
| `←` / `→` | Beralih nama di dasbor |
| `S` | Buka `Settings` untuk mengatur jadwal, nama host, token, tampilan, dan mouse |
| `T` | Aktifkan, ubah jadwal, atau hentikan pembaruan latar belakang |
| `F` | Beralih antara tampilan berwarna dan monokrom di layar ringkasan |
| `Q` / `Esc` | Keluar dari dasbor atau batalkan tindakan saat ini |

**Ukuran jendela.** Terminal berwarna 80×24 dengan dukungan UTF-8 menampilkan dua logo dan judul tebal. Jika lebar mencapai 92 kolom dan tinggi mencukupi, judul ElgDDNS tampil dalam ukuran besar. Jendela kecil menampilkan judul satu baris agar formulir tetap terlihat. Ukuran minimum adalah 40×14. Perbesar jendela jika belum semua perubahan DNS terlihat sebelum dikonfirmasi.

**Tampilan dan animasi.** ElgDDNS mendeteksi jenis terminal, dukungan warna, dan UTF-8. Aplikasi tidak dapat memeriksa semua karakter dalam fon Anda. Tekan `F4` jika terlihat kotak atau garis putus-putus. Atur `NO_MOTION=1` untuk memulai tanpa animasi atau `NO_COLOR=1` untuk tampilan monokrom. Dengan `TERM=dumb`, aplikasi menggunakan perintah teks biasa.

Animasi dibatasi hingga 8 bingkai per detik, 4 melalui SSH, dan 2,5 pada MIPS. Animasi berhenti sementara saat Anda memilih teks atau terminal melaporkan kehilangan fokus. CLI dan pemeriksaan terjadwal tidak menampilkan dasbor.

## Apa yang berubah di DNS?

- **Catatan yang sudah ada.** ElgDDNS menggunakan [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) untuk mengubah IP saja. TTL dan pengaturan proksi dipertahankan. Saat pertama kali disiapkan, aplikasi hanya mengelola jenis alamat yang sudah ada dan dapat dideteksi oleh perangkat.
- **Nama host baru.** Bergantung pada koneksi, ElgDDNS mengusulkan pembuatan catatan A, AAAA, atau keduanya. **Catatan baru menggunakan DNS only sehingga IP publik dapat dilihat siapa saja.** TTL diatur ke Auto.
- **Konflik.** CNAME, beberapa catatan dengan jenis yang sama, atau perubahan ID catatan akan menghentikan pembaruan terkait. Jika salah satu jenis IP kehilangan koneksi, jenis lainnya tetap dapat disinkronkan. ElgDDNS tidak pernah menghapus catatan.
- **IP tetap.** Setiap pemeriksaan terjadwal tetap membaca DNS Cloudflare. Untuk tiap nama, A dan AAAA dibaca dalam satu permintaan. Jika satu nama gagal, sinkronisasi nama lain tetap berjalan. Hanya catatan yang berbeda yang diubah. **Last auto sync** menunjukkan waktu sinkronisasi latar belakang terakhir yang berhasil. **DNS verified** menunjukkan waktu verifikasi terakhir yang berhasil untuk setiap catatan.
- **Deteksi IP.** Di OpenWrt, ElgDDNS mengutamakan alamat IPv4 publik pada WAN jika hanya ada satu. Dalam kondisi lain, aplikasi menggunakan layanan diagnostik [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) melalui HTTPS. Jika IP yang valid tidak ditemukan, DNS untuk jenis alamat tersebut tidak berubah.

DDNS tidak membuka port router atau melewati CGNAT. Jika menggunakan VPN atau beberapa koneksi internet, periksa IP yang terdeteksi sebelum mengonfirmasi.

## Data lokal dan keamanan

Berkas aplikasi disimpan di `~/.elglabs/elgddns/`. Berkas `vault.bin` menyimpan semua token dan konfigurasi dalam bentuk terenkripsi. Berkas `state.json` menyimpan cache IP, hash identitas catatan, penanda kegagalan, dan waktu verifikasi. Jadwal disimpan di `schedule.json`. Berkas pengunci mencegah pembaruan serentak. Token hanya dikirim ke `api.cloudflare.com` melalui HTTPS. ELGLabs tidak mengoperasikan server perantara.

Lihat [cara melindungi penyimpanan kunci, mengganti token, dan menghapus jadwal](docs/en/operations.md) dalam bahasa Inggris. Jika menduga token bocor, segera [ganti token di Cloudflare](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/).

## Lisensi

ElgDDNS menggunakan [GNU GPL versi 3](LICENSE) (`GPL-3.0-only`). Saat mendistribusikan versi modifikasi yang tercakup dalam GPL, pertahankan lisensi dan sediakan kode sumber yang sesuai menurut ketentuannya. [FAQ GNU](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) menjelaskan penggunaan pribadi dan distribusi ulang.
