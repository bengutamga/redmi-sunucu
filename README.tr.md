# Redmi Sunucu

**Türkçe** · [English](README.md)

Ekranı çalışmayan, root'lu bir Android telefonu (Redmi Note 10 Pro) 7/24 açık kalan küçük bir ev sunucusuna çevirir. Tamamen Rust ile yazıldı, Magisk modülü olarak kurulur.

## Neler var

- **Web paneli:** pil yüzdesi, sıcaklık, şarj durumu, boş alan, bellek, ağ adresleri
- **Dosya sunucusu:** tarayıcıdan dosya yükle, indir, klasör aç, sil
- **Video ve müzik oynatma:** dosya listesinde ▶ Oynat; ileri-geri sarılabilir. Resim, PDF ve metin dosyaları "Aç" ile tarayıcıda görünür
- **Pil koruması:** pil %40'a inince şarj açılır, %80'e çıkınca kesilir; pil 45 °C'yi geçerse şarj durur. Program kapanırsa şarj her zaman geri açılır. İsteğe bağlı şarj akımı sınırı (mA). Şarj kontrol dosyaları için ACC'nin (VR-25/acc) listesi de taranır
- **Telefon sekmesi:** ekranı kırık telefonu tarayıcıdan gör ve kullan (scrcpy-server; dokun, kaydır, Geri/Ana ekran/Güç, yazı gönder), bildirimleri ve SMS'leri oku
- **Servis yöneticisi:** ayarlara eklenen programları başlatır, çökerse yeniden açar
- **Kendini koruma:** program çökerse 5 sn içinde yeniden başlar; Android'in düşük bellekte öldürmesine, ekran kapalıyken uyumasına ve ağı kısmasına karşı ayarlıdır
- **Hata raporu:** panelde tek tuşla kopyalanabilir rapor
- **Uzaktan erişim (Tailscale):** evin dışından, mobil veriyle panele şifreli bağlantı; modemden port açmak gerekmez
- **Dosya işlemleri:** arşivi klasöre aç (zip, 7z, rar, tar.gz…), zip/7z yap, videoyu MP4/720p/MP3 yap (7-Zip + ffmpeg, telefonda)
- **Arama, önizleme, paylaşım:** dosya adında Türkçe uyumlu arama, fotoğraf/video küçük resimleri, şifresiz süreli paylaşım linki
- **Bulut:** dosya ya da klasörü Google Drive'a (ya da OneDrive, Mega, WebDAV… rclone'un desteklediği herhangi bir buluta) yükle ya da taşı; Google bağlama ekransız telefonda panelden yapılır (rclone)
- **İndir sekmesi:** link, magnet ya da .torrent ver; telefon evdeki internetle `Sunucu/İndirilenler` klasörüne indirir (ilerleme, hız, duraklat, iptal; torrent içinden yalnız istediğin dosyaları seçebilirsin; RSS beslemesinden yeni bölümleri kendiliğinden indirir)
- **Video sitelerinden indirme:** YouTube, ok.ru gibi bir linki yapıştırınca kalite seçenekleri (4K'dan 144p'ye, sadece ses M4A/MP3) boyutlarıyla çıkar; isteğe bağlı Türkçe altyazı. yt-dlp + ffmpeg modülle gelir, panelden güncellenir
- **Telegram botu:** botu bir gruba ekle, gruba link at; telefon indirir, bot dosyayı o gruba yükler. Instagram, TikTok, X, Facebook ve YouTube Shorts linkleri sormadan iner (fotoğraf ve albümler gallery-dl ile; Instagram fotoğrafları için bota cookies.txt gönderilir), IDM'den kopyalanan akış linkleri de olur (2 GB'tan büyükler .001, .002… parçalarıyla; 7-Zip birleştirir), telefondaki kopya silinir. Panelden bilgisayardaki ya da telefondaki dosyayı gruba gönderme
- **Fotoğraf köprüsü:** bilgisayardaki ve diğer telefonlardaki fotoğraf/videolar Syncthing ile bu telefona gelir, Google Fotoğraflar telefonun sınırsız orijinal kalite yedeklemesiyle yükler; yüklenenler (bekleme süresinden sonra) telefondan silinir. Panelde her dosyanın geçmişi (geldi → Google gördü → yüklendi → silindi ve nedeni) ve şu an gelen dosyanın hızı görünür; yüklenince ya da takılınca Telegram'dan haber. Yer azalınca Telegram'dan uyarı. Büyük arşivde (ör. 200 GB gönderip telefonda 40 GB yer varken) telefon dolmaz: ayarlanan boş yer (varsayılan 10 GB) korunur, klasörler sırayla gelir, yer daralınca Google'a yüklenmiş olanlar beklemeden silinir ve alma kaldığı yerden sürer
- **Beyin (not kasası):** bilgisayardaki Obsidian not kasası Syncthing ile telefonda da durur (iki yönlü, sürüm geçmişli); telefondaki MCP sunucusu Tailscale Funnel ve gizli anahtarla dışarı açılır, bilgisayar kapalıyken de claude.ai notları arar, okur, yazar (silme çöpe taşır). Tek çağrıda birkaç kelime aranır ve birkaç dosya okunur. Bilgisayar tarafı: `pc/beyin_senkron.py`
- **Projeler sekmesi:** kasadaki proje kartlarını (ön bilgisinde `tur: proje-karti` olan notlar) panelde aranabilir, süzülebilir kartlar olarak gösterir: durum, sürüm, sıradaki iş, İndir düğmesi, kart ve proje notu, "Claude'suz rehber". Telefonda da bilgisayarda da yalnız tarayıcı yeter; doğrudan `…/#projeler` adresiyle açılır.
- **Panelden güncelleme:** yeni sürüm çıkınca panelde haber verir; "Güncelle" düğmesi indirip Magisk ile kurar, bilgisayar gerekmez
- **Kablosuz ADB:** her açılışta 5555 portunda kendiliğinden açılır; kablo gerekmez (`adb connect TELEFON_IP:5555`)

## Kurulum

1. [Sürümler](../../releases) sayfasından `redmi-sunucu-vX.Y.Z.zip` dosyasını indir.
2. Telefona at ve Magisk ile modül olarak kur (ya da PC'den: `adb push` ve `su -c magisk --install-module dosya.zip`).
3. Telefonu yeniden başlat.
4. Aynı Wi-Fi'deki bir cihazda tarayıcıyı aç: `http://TELEFONUN_IP_ADRESİ:8080`
5. Kullanıcı adı `admin`. Şifreyi görmek için: `adb shell su -c /data/adb/modules/redmi-sunucu/redmi-sunucu sifre`

## Uzaktan erişim (Tailscale)

1. Telefonundaki ve bilgisayarındaki tarayıcıda bir Tailscale hesabı aç (ücretsiz): https://tailscale.com
2. Paneli ev ağından aç. "Uzaktan erişim" kartında **Tailscale'e giriş yap** düğmesine bas ve hesabınla onayla.
3. Cebindeki telefona Tailscale uygulamasını kur, aynı hesapla gir.
4. Kartta görünen `http://100.x.x.x:8080` adresini cebindeki telefonun tarayıcısında aç (mobil veride de çalışır).

Tailscale "userspace" kipinde çalışır: telefonun kendi ağ ayarlarına dokunmaz, sadece gelen bağlantıları panele (ve kablosuz ADB'ye) iletir. Sadece senin Tailscale hesabındaki cihazlar bağlanabilir.

## Ayarlar

Dosya: `/data/adb/redmi-sunucu/ayar.toml` (ilk açılışta kendiliğinden oluşur). Değiştirdikten sonra telefonu yeniden başlat.

```toml
port = 8080
kullanici = "admin"
sifre = "..."                       # boş bırakılırsa yeni şifre üretilir
dosya_klasoru = "/sdcard/Sunucu"
gunluk_dosyasi = "/data/adb/redmi-sunucu/gunluk.txt"

[pil]
aktif = true
alt_sinir = 40          # bunun altında şarj açılır
ust_sinir = 80          # buna ulaşınca şarj kesilir
max_sicaklik = 45.0     # °C, üstünde şarj kesilir
aralik_sn = 30
# kontrol_dosyasi = "battery/input_suspend"   # boşsa otomatik bulunur

[tailscale]
aktif = true            # uzaktan erişim
tun = false             # true: TUN arayüzü dene (telefonun ağ yönlendirmesine dokunur)
makine_adi = "redmi-sunucu"

[indirme]
aktif = true
ayni_anda = 2           # aynı anda en çok kaç indirme
min_bos_yuzde = 5       # boş alan bunun altına düşerse indirmeler duraklar
paylasim_dakika = 0     # torrent bitince paylaşmaya (seed) devam süresi; 0 = hemen durdur
hiz_siniri_kb = 0       # toplam indirme hızı sınırı (KB/sn); 0 = sınırsız
dns_sunuculari = ["1.1.1.1", "8.8.8.8"]
# klasor = "/sdcard/Sunucu/İndirilenler"   # boşsa dosya_klasoru/İndirilenler

[guncelleme]
otomatik_kontrol = true # açılışta ve 12 saatte bir yeni sürüme bak (kendisi kurmaz)

[[servis]]              # örnek; istediğin kadar ekleyebilirsin
ad = "ornek"
komut = "/system/bin/sleep"
argumanlar = ["100000"]
aktif = false
```

İstemediğin sistem ayarı için `/data/adb/redmi-sunucu/` içine boş dosya oluştur:
- `ayar-yok-uyku-kilidi` → ekran kapalıyken işlemciyi uyanık tutma
- `ayar-yok-doze` → Doze modunu kapatma
- `ayar-yok-kablosuz-adb` → açılışta kablosuz ADB'yi açma
- `ayar-yok-tailscale` → uzaktan erişimi (Tailscale) başlatma

## Pil korumasını denemek

```
adb shell su -c /data/adb/modules/redmi-sunucu/redmi-sunucu pil-test          # dosyaları listeler
adb shell su -c /data/adb/modules/redmi-sunucu/redmi-sunucu pil-test --dene   # şarjı 10 sn kesip açar
```

## Güncelleme

Panelde "Güncelleme" kartında **Güncelle** düğmesine bas. Yeni sürüm indirilir, doğrulanır ve Magisk ile kurulur. Bitince **Telefonu yeniden başlat** düğmesine bas; yeni sürüm açılışta etkin olur.

## Kaldırma

Magisk'ten modülü kaldır ve yeniden başlat. Şarj, uyku ve Doze ayarları eski hâline döner. Ayar ve günlükler `/data/adb/redmi-sunucu` içinde kalır.

## Güvenlik

Panel şifrelidir. Ev ağında bağlantı şifrelenmez (HTTP). Dışarıdan erişim Tailscale üzerindendir; Tailscale bağlantısı uçtan uca şifrelidir. Modemden port açarak doğrudan internete açma.

## Yol haritası

- Telegram'dan sunucuya dosya kaydetme, sabah bülteni
- Ağ sürücüsü (WebDAV) ve televizyona yayın (DLNA), rclone ile
- Tailscale çıkış noktası
- GitHub depolarının gece yedeği

## Lisans

[MIT](LICENSE)
