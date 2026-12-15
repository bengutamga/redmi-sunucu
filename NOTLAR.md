## v0.9.20 — Projects tab / Projeler sekmesi

- **Projects tab:** the panel shows the project cards from the Brain vault (notes with `tur: proje-karti` in their properties) as cards: status badge, platform, version, what it does, next step. A search box and filter buttons (All, Android, Windows, Video, Guides and web, Unfinished); the chosen filter is remembered. **Download** opens the release page, **Note** opens the card (and from there the detailed project note, `[[links]]` are clickable), **Hand over** opens the "Claude'suz rehber" note. Read only; hidden folders (`.obsidian`, `.cop` …) are skipped and nothing outside the vault can be opened.
- Every tab now has its own address (`…/#projeler`, `…/#beyin` …), so a tab can be bookmarked or added to the home screen; the login page keeps that address.
- On narrow screens the bottom tab bar scrolls sideways instead of squeezing the buttons.
- **Türkçe:** Panelde yeni **Projeler** sekmesi: Beyin kasasındaki proje kartları arama kutusu ve filtre düğmeleriyle (Tümü, Android, Windows, Video, Rehber ve Web, Yarım kalan) kart olarak görünür. İndir, Not (kart ve ayrıntılı proje notu) ve Devret (Claude'suz rehber) düğmeleri var. Her sekmenin kendi adresi oldu (`…/#projeler`); yer imine ya da ana ekrana eklenebilir, giriş sayfası bu adresi korur. Dar ekranda alttaki sekme çubuğu yana kayar.
- Denendi: PC birim testleri (ön bilgi okuma, gizli klasör, kasa dışına çıkış, sembolik bağ), PC uçtan uca API testi, tarayıcıda (Chromium, masaüstü ve 390 px telefon boyu) giriş → `#projeler`, arama, filtre, Not, ayrıntılı not, Devret; konsol hatası yok. CI emülatör testine Projeler denetimi eklendi.
- Denenmedi: gerçek telefonda gerçek kasayla.

## v0.9.19 — Watchdog, idle charging, update rollback / Bekçi, pil boşta kipi, güncellemeyi geri alma

- **Battery idle mode:** at the upper limit the charger now powers the phone and the battery is held at its current voltage (battery `voltage_max` is lowered to it), instead of cutting the charger and letting the battery drain 80→40→80. Heat still cuts the charger. If the battery keeps charging in idle mode, the old method comes back by itself. `bosta_kipi = false` under `[pil]` turns it off.
- **Watchdog (Status → "Watchdog and maintenance" card):**
  - External monitor: paste a Healthchecks.io ping URL; the phone pings it every few minutes, and that site e-mails you when the phone or the home internet goes down.
  - Wi-Fi watchdog: if the router cannot be reached for 3 minutes, Wi-Fi is turned off and on (at most 3 times); if that does not help within 20 minutes, the phone restarts (at most once in 6 hours, never on battery power). If the router is reachable but the internet is not, nothing is done: it is the provider.
  - Outage log: internet, Wi-Fi, power (no power through the charging cable) and the times the server was off are recorded and summed up on Telegram when the internet returns.
  - Weekly maintenance: on the chosen night (default Sunday 04:00), when nothing is running, yt-dlp is updated and the phone restarts. yt-dlp is also checked daily at 05:00.
- **Update rollback:** when a new version is installed, the running one is kept in `/data/adb/redmi-sunucu/onceki-modul`. If the new version does not answer for 2 minutes within 10 minutes of starting, the old one is put back and the phone restarts once; Telegram reports it.
- **Türkçe:** Pil üst sınırda artık boşta kalır: şarj aleti telefonu besler, pil o anki geriliminde tutulur (ne dolar ne boşalır); önceki gibi 80→40→80 dönmez. Durum sekmesinde "Bekçi ve bakım" kartı: dışarıdan bekçi (Healthchecks.io), Wi-Fi bekçisi, kesinti kaydı (internet, Wi-Fi, elektrik, sunucu kapalı) ve Telegram özeti, haftalık bakım. Yeni sürüm 10 dakika içinde sağlam açılmazsa eski sürüme kendiliğinden dönülür.
- Denendi (telefonda, sunucu dondurularak temiz ölçüm): `battery_charging_enabled=0` şarjı durdurmadı (pil −250 mA ile doldu); `force_main_fcc=0` girişi de kesti (pil boşaldı); `voltage_max=3,91 V` ile pil 0 mA ile −80 mA arasında sabit kaldı, "Not charging" göründü. Boşta kipi bu yüzden gerilim sınırıyla yapıldı. Gerçek akış: üst sınır geçici %50 yapıldı (pil %55), sunucu `voltage_max`'ı 3,95 V'a indirdi, 6 dk pil %55'te sabit kaldı.
- Denendi (Wi-Fi bekçisi): Wi-Fi telefonda kapatıldı. İlk sürümde `svc wifi enable` bekçinin içinden Wi-Fi'ı geri açmadı (yedek komut açtı); `cmd wifi set-wifi-enabled` ile düzeltildi: 3 dk sonra bekçi açtı, telefon 6 sn'de ağa döndü, kesinti kaydı kapandı ve Telegram'a bildirildi.

## v0.9.18 — Panel login page with "Remember me" / "Beni hatırla" girişi

- The panel now has its own login page instead of the browser's password popup. Tick **Remember me** and the browser stays logged in for 180 days; without it the login lasts until the browser is closed (at most 12 hours). A **Log out** button is at the top right. The login cookie is signed with the panel password, so changing the password logs out every browser. Scripts and `curl -u user:password` keep working as before (HTTP Basic).
- **Türkçe:** Panel artık tarayıcının şifre penceresi yerine kendi giriş sayfasını açıyor. **Beni hatırla** işaretliyse tarayıcı 180 gün giriş yapılmış kalır; işaretsizse tarayıcı kapanana kadar (en çok 12 saat). Sağ üstte **Çıkış** düğmesi var. Şifre değişince bütün tarayıcılardan çıkış yapılmış olur. Betikler ve `curl -u` eskisi gibi çalışır.
- Denendi: Redmi Note 10 Pro'da kuruldu; girişsiz sayfa açılışı giriş sayfasına gidiyor, yanlış şifre 1 sn bekletip reddediliyor, doğru şifre + Beni hatırla 180 günlük çerez veriyor, çerezle panel ve API açılıyor, Çıkış çerezi siliyor, Basic giriş sürüyor. Chrome'da giriş sayfası ve Çıkış düğmesi görüldü.

## v0.9.17 — New GitHub username / Yeni GitHub adı

- The GitHub username changed from avsessisozx to **bengutamga**. The update check now asks `bengutamga/redmi-sunucu` directly; an old `depo = "avsessisozx/redmi-sunucu"` line in ayar.toml is switched to the new name automatically. Old addresses keep redirecting, so older versions still update.
- **Türkçe:** GitHub kullanıcı adı **bengutamga** oldu. Güncelleme denetimi artık doğrudan yeni depoya soruyor; ayar.toml'da eski depo adı yazılıysa kendiliğinden yenisi kullanılıyor. Eski adresler yönlendirmeye devam ettiği için eski sürümler de güncellenebilir.
- Denendi: Redmi Note 10 Pro'da kuruldu, hizmet ve Telegram botu bağlı, güncelleme denetimi yeni depodan sürüm bilgisini aldı.

## v0.9.16 — English interface / İngilizce arayüz

- **English:** the web panel, Telegram bot messages, API errors, Magisk installer and notifications are now in English as well as Turkish. The language follows the phone (`persist.sys.locale`): Turkish phone → Turkish, anything else → English. Change it in the panel: Status → Update card → "Dil · Language" (Automatic / Türkçe / English); the choice is kept in `/data/adb/redmi-sunucu/dil.txt`. `dil = "en"` in ayar.toml also works.
- Bot commands in English: `/status`, `/jobs`, `/clearcookies`, `/help` (the Turkish ones still work). The command menu in Telegram changes after the bot reconnects.
- Not translated: the server log, the error report text, `redmi-sunucu` command-line help and the Beyin (MCP) tool descriptions for Claude.
- **Türkçe:** panel, bot, kurulum ve bildirimler artık İngilizce de konuşuyor; telefon dili Türkçeyse Türkçe açılır. Panelde Durum → Güncelleme kartından değiştirilebilir. Bot komutlarının İngilizce karşılıkları eklendi.

## v0.9.15 — IDM akış linkinde ilerleme ve iptal düzeltmesi

- Hata (telefonda görüldü): IDM'den gelen ok.ru akış linki iniyordu (4 dakikada 2,8 GB) ama botta ilerleme görünmüyordu; iptal edilince 2,8 GB'lık yarım dosya silinmedi. Sebep: ilerleme ve temizlik dosyayı adındaki kimlikle buluyordu, `--windows-filenames` ise addaki `?` işaretini `？` yapıyordu. Artık her işin yarım parçaları kendi gizli klasöründe (`İndirilenler/.gecici-<iş>`, yt-dlp `-P temp:`): ilerleme oradan okunuyor, iş bitince ya da iptalde klasör siliniyor.
- Sayfasız akış linklerinde başlık ve kimlik linkin kendisiydi ("generic video #?expires=…"); artık "ok.ru videosu 3fa2c1d0" gibi okunur ad veriliyor.
- Instagram'ın "No video formats found" hatası da "Instagram giriş istiyor, cookies.txt gönder" olarak çevriliyor.

## v0.9.14 — Telegram: kısa videolar sormadan, fotoğraf ve albüm, IDM akış linkleri

- **Sormadan indirme:** Instagram, TikTok, X, Facebook, Threads, Pinterest, Reddit ve YouTube Shorts linkinde kalite sorulmuyor. Bot "İndiriliyor…" yazıp en iyi kaliteyi (en çok 1080p, H.264 öncelikli, mp4) indirip gruba yüklüyor. Önceden yt-dlp iki kez çalışıyordu (önce bilgi, seçimden sonra indirme); telefonda bilgi adımı tek başına 8-13 sn sürüyordu. Şimdi tek çalıştırma.
- **Fotoğraf ve albüm:** video yoksa gallery-dl'e geçiliyor (modüle saf Python paketleri olarak eklendi, `video/gdl`). Birden çok fotoğraf/video Telegram'a 10'arlı albüm olarak gidiyor; olmazsa tek tek. Tek resim artık belge değil fotoğraf olarak gidiyor.
- **Çerezler:** Instagram fotoğraf gönderileri girişsiz verilmiyor (yt-dlp de gallery-dl de 401/"login required" alıyor; telefonda denendi). Bota özelden `cookies.txt` (adında cookie/cerez geçen .txt) gönderilince kaydediliyor (`/data/adb/redmi-sunucu/video/cerezler.txt`, 600), mesaj güvenlik için siliniyor; yt-dlp'ye kopyası, gallery-dl'e kendisi veriliyor. `/cerezsil` siler. Grupta gönderilirse kaydedilmiyor.
- **IDM akış linkleri:** dosya adı linkin tamamından üretildiği için 255 bayt sınırını aşıyordu ("Filename too long"); başlık 100, kimlik 40 bayta kısaltıldı. aria2 artık tarayıcı kimliği ve Referer ile istiyor (okcdn → ok.ru, vk, dailymotion, rutube; diğerlerinde linkin kendi sitesi). yt-dlp bilgi adımında 403 gelirse Referer ile bir kez daha deniyor. Tek seçenekli akış/sayfa linkinde (site "Generic") kalite sorulmuyor.
- **Türkçe hatalar:** video yok (fotoğraf), IP engeli, giriş/çerez, 403/404/410, süresi dolmuş link mesajları; aria2 hataları da çevriliyor.
- **Sınır:** süresi dolmuş, tarayıcı girişine ya da IDM'in açıldığı ağa bağlı imzalı linkler hiçbir indiricide inmez; bot bunu Türkçe söyler.

## v0.9.13 — Beyin: çoklu aramada her kelime kendi payını alır

- Düzeltme: `ara` birden fazla kelimeyle çağrılınca sonuç sınırı (`en_fazla`) bütün kelimeler için ortaktı. İlk kelime çok geçiyorsa sınırı doldurup aramayı bitiriyordu; diğer kelimeler için "0 eşleşme" yazıyordu, oysa kasada vardılar (telefonda görüldü: 'Redmi' 20 sonucu doldurdu, 24 dosyada geçen 'Syncthing' 0 göründü). Artık her kelime kendi `en_fazla` sınırını alır, baştaki sayılar gerçek toplamı gösterir.
- Test: bir kelimenin 30 eşleşmesi varken öbürünün 2 eşleşmesi de gelir, sayılar 30 ve 2.

## v0.9.12 — Beyin: daha az çağrıyla arama ve okuma

- **ara** artık tek çağrıda birden fazla kelime arar (`ek_sorgular`, en çok 20). Herhangi biri geçen satır gelir; başta her kelimenin kaç kez bulunduğu yazar, hiç bulunamayan kelime de görünür.
- **ara** `cevre` ile eşleşen satırın önündeki ve arkasındaki satırları da verir (0-10). Yakın eşleşmeler tek parçada birleşir, eşleşen satır `>` ile işaretlenir. Böylece çoğu zaman dosyayı ayrıca açmak gerekmez.
- Yeni araç **oku_coklu**: en çok 20 dosyayı (toplam 1 MB) tek çağrıda okur. Okunamayan dosya diğerlerini durdurmaz.
- Sunucunun claude.ai'ye verdiği kullanım notu: çağrı sayısını az tutmak için bu seçenekleri kullanmasını söyler.
- Eski kullanım değişmedi: yalnız `sorgu` ile `ara` önceki gibi çalışır.
- Testler: çoklu arama, sayım, çevre birleştirme, sınırlar ve kasa dışı yol (bilgisayarda); emülatörde MCP üzerinden çoklu ara ve oku_coklu.
- Denenmedi: telefonda ve claude.ai bağlantısı üzerinden (panelden "Güncelle" ile kurulunca denenecek).

## v0.9.11 — Beyin: not kasası telefonda, claude.ai'den erişim

- Yeni sekme **Beyin**: bilgisayardaki Obsidian not kasası telefonda da durur. Bilgisayar kapalıyken de claude.ai (web, mobil, Claude Code) notları arayıp okuyabilir, yazabilir.
  - **Senkron:** Syncthing'de iki yönlü "beyin" klasörü (köprünün Syncthing'i), iki tarafta 30 gün sürüm geçmişi. Aynı not iki yerde birden değişirse iki kopya da kalır; panel çakışma dosyalarını listeler.
  - **MCP sunucusu** (resmî Rust SDK rmcp 3.12, Streamable HTTP, durumsuz): araçlar `ara` (Türkçe i/ı/İ farkı yok), `oku` (satır aralığı), `listele`, `yaz` (yalnız yeni dosya), `duzenle` (tek eşleşen parça), `ekle`, `sil` (silmez, `.cop/` klasörüne taşır), `senkron_durumu`.
  - **Güvenlik:** sunucu yalnız telefonun içinde (127.0.0.1:8090) dinler; dışarıya yalnız Tailscale Funnel ile `/mcp` yolu açılır, panel açılmaz. Her istek 43 karakterlik rastgele anahtar ister (Bearer); yanlış anahtar 1 sn bekletilir ve sayılır. Araçlar kasanın dışına çıkamaz (`..`, sembolik bağ engelli), gizli klasörlere (.obsidian, .stversions…) yazamaz. Panelden anahtar kopyalanır ya da yenilenir.
  - **Funnel:** modül açar ve durumunu izler; Tailscale'de izin yoksa panelde izin linki çıkar.
  - Köprü beyin klasörüne dokunmaz: "yalnızca al" olarak kabul etmez, cihaz silinince kaldırmaz, köprü listesinde göstermez.
- Bilgisayar tarafı: `pc/beyin_senkron.py kur --kasa ...` bilgisayarın Syncthing'ine aynı klasörü ve aynı senkron dışı listeyi kurar; `durum` çakışmaları gösterir.
- Düzeltme (v0.9.10 hatası): panelde bir yazıdaki kesme işareti (Google'a) JavaScript'i bozuyordu, panel boş kalıyordu. CI artık panel JavaScript'ini sözdizimi denetiminden geçiriyor.
- Telefonda denendi (Redmi Note 10 Pro): kasa (126 dosya, emoji'li klasör adları) telefona indi; MCP ile ara/oku/yaz/ekle/duzenle/sil çalıştı; telefonda yazılan not bilgisayara ~2 sn'de, bilgisayarda yazılan telefona ~6 sn'de geçti; çöpe taşınan dosya bilgisayara da gitti; aynı anda iki tarafta değişen notta iki sürüm de korundu ve panelde çakışma göründü; anahtarsız ve yanlış anahtarlı istek 401, kasa dışı yol reddedildi.
- Testler: yol kaçışı, sembolik bağ, Türkçe arama, yaz/düzenle/ekle/sil (CRLF dosyada da), anahtar denetimi, Funnel durumu çözme, izin linki, çakışma bulma; emülatörde MCP uçtan uca (initialize, 8 araç, ara, yaz, kaçış engeli, sil, kapalıyken 503).
- Denenmedi: Funnel üzerinden gerçek claude.ai bağlantısı (Tailscale'de HTTPS + Funnel izni kullanıcıda), Claude Code bulut oturumundan erişim.

## v0.9.10 — Büyük arşiv, küçük telefon (fotoğraf köprüsü)

- Yeni: Köprü ayarlarında **"Telefonda hep boş kalacak yer (GB)"**, varsayılan 10 GB. Örnek: bilgisayardan 200 GB atılır, telefonda 40 GB yer var:
  - Syncthing telefonu bu sınırın altına doldurmaz, alma durur (Syncthing'in klasör başına "minDiskFree" ayarı).
  - Boş yer sınırın iki katının altına inince Google'a yüklendiği kesin olan dosyalar 24 saat beklenmeden silinir; yer açılınca alma kaldığı yerden sürer.
  - Silinen dosya yeniden inmez ("yalnızca al" klasör), bitmiş dosya tekrar gelmez.
  - Klasörler ve alt klasörler sırayla (alfabetik) gelir; arşiv karışık sırada inmez.
  - Ayar var olan köprü klasörlerine de kendiliğinden uygulanır.
- Panel: köprü klasöründe ilerleme çubuğu ve "200 GB'ın 63 GB'ı geldi, kalan 137 GB"; sınıra gelince "telefonda ayrılan boş yere gelindi; Google'a yüklenenler silindikçe sürecek" uyarısı.
- Panel düzeltmesi: Köprü ve Durum kartlarındaki uzun değerler (ör. "son 7 günde 1175 dosya, kota…") yan karta taşıyordu; artık alt satıra iner. Telefon sekmesinde listeler yüklenirken "Yükleniyor…" yazar.
- Testler (iki Syncthing ile uçtan uca): yer varken süre dolmadan silinmez; telefon "dolu" sayılınca yüklenmiş dosya beklemeden silinir ve günlüğe nedeni yazılır; yeni dosya alınmaz ve panelde "yer bekleniyor" görünür; sınır düşünce kaldığı yerden devam eder; silinen dosya yeniden inmez; klasöre 1 GB sınır ve sıralı alma uygulanır.
- Telefonda: dört köprü klasörüne 10 GB sınır ve sıralı alma uygulandı.
- Denenmedi: telefonda gerçekten 200 GB'lık arşivle doldurma (uçtan uca test bilgisayarda, iki Syncthing ile yapıldı).
- Not: Syncthing'de GB = 10^9 bayt; ayar da böyle hesaplanır.

## v0.9.9 — Telefon sekmesi: ekran, bildirimler, SMS; şarj akımı sınırı

- Yeni panel sekmesi **Telefon** (ekranı kırık telefona dokunmadan):
  - **Ekran**: telefonun ekranı tarayıcıda canlı görünür; tıkla = dokun, sürükle = kaydır, sağ tık = geri. Geri / Ana ekran / Son uygulamalar / Güç / Ses düğmeleri, yazı gönderme, "Işığı kapat" (yansıtma sürerken telefonun ekran ışığı kapanır). Kalite: düşük (mobil veri) / orta / yüksek. Sekmeden çıkınca yansıtma kapanır.
  - **Bildirimler**: telefonda duran bildirimler ve sunucu açıkken görülenler (son 300; kapananlar soluk). Sistem bildirimleri gizli.
  - **SMS**: gelen/giden SMS'ler, arama kutusu.
- Yeni: Durum > Pil kartında **şarj akımı sınırı** (mA, 0 = sınırsız) ve "şarj aletinden çekilen akım". Sınır her açılışta ve kablo takılınca yeniden uygulanır; kaldırınca ya da program kapanınca özgün değer geri yazılır.
- Pil koruması artık ACC'nin (VR-25/acc) şarj anahtarı ve akım dosyası listesini de tanır; başka telefonlarda (ör. Realme, Samsung, Pixel, Asus) koruma çalışma olasılığı artar. `redmi-sunucu pil-test` bulunan tüm dosyaları listeler.
- Düzeltme: açık uzun bağlantı (ekran akışı, büyük dosya indirme) varken kapanış/yeniden başlatma takılıyordu; artık en çok 10 sn beklenir.
- Hazır araçlar: ekran için resmi **scrcpy-server 5.0.1** (Genymobile, Apache 2.0; sha256 sabit) modüle eklendi, tarayıcıda görüntü **jmuxer 2.1.4** (MIT) ile çözülür (HTTPS gerekmez). SMS için Android'in `content query`, bildirimler için `dumpsys notification` komutu kullanılır; ek uygulama kurulmaz.
- Telefonda denendi (Redmi Note 10 Pro): ekran tarayıcıda canlı geldi (460x1024), sürükleyerek bildirim paneli açıldı, Geri tuşuyla kapandı; SMS ve bildirim listeleri doğru; akım sınırı 300 mA iken pile giren akım ~330 mA'e indi, kaldırınca ~480 mA'e döndü.
- Not: bu telefonun şarj aleti/kablosu en çok ~0,5 A veriyor; şarj yavaş.
- Testler: SMS ve bildirim çıktısı çözme, bildirim geçmişi, ACC joker yolları, akım kararı, scrcpy başlık ve kontrol mesajları; emülatörde SMS, bildirim ve ekran akışı.
- Denenmedi: Tailscale üzerinden (mobil veriyle) ekran izleme, yazı gönderme ve "Işığı kapat" düğmeleri, başka telefonda ACC listesi.

## v0.9.8 — Kurulum izni düzeltmesi

- Düzeltme: Magisk ile kurulumda (panelden "Güncelle" dahil) Syncthing, rclone ve 7-Zip programları çalıştırma izni almıyordu. Bu yüzden güncellemeden sonra fotoğraf köprüsü, buluta yükleme ve arşiv işlemleri çalışmayabilirdi. Artık üçü de izinle kurulur.
- Güvence: CI, pakete giren her programın kurulum izin listesinde olduğunu denetler; eksik varsa yayın çıkmaz.
- Yayın notu artık yalnız o sürümü içerir.
- Telefonda: v0.9.7 bu düzeltme elle uygulanarak kuruldu ve denendi (köprü, Tailscale, arama, küçük resim, paylaşım linki).
- Denenmedi: v0.9.8'in panelden güncellemeyle telefona kurulması.

## v0.9.7 — Dosya arama, küçük resimler, paylaşım linki

- Yeni: Dosyalar'da **arama kutusu**: bulunduğun klasör ve altındaki dosya/klasör adlarında arar. Türkçe harf ve büyük/küçük farkı önemsiz ("fotograf" → "Fotoğraflar"); boşlukla yazılan kelimelerin hepsi geçmeli. Sonuçta dosyanın klasörüne tek tıkla gidilir.
- Yeni: fotoğraf ve videoların listede **küçük resmi** görünür (modüldeki ffmpeg üretir, telefonda önbelleğe alınır, en çok 200 MB).
- Yeni: dosyanın işlem menüsünde **Paylaşım linki oluştur** (1 saat / 1 gün / 7 gün / 30 gün). Link panel şifresi istemez; süresi dolunca ya da "Paylaşım linkleri" kartından kapatılınca çalışmaz. Kaç kez açıldığı görünür. Link panelin açıldığı adresle çalışır (ev ağı ya da Tailscale).
- Güvenlik: anahtar 128 bit rastgele; yalnız dosya paylaşılır (klasör önce zip yapılır); Sunucu klasörü dışı reddedilir; arama motorlarına kapalı (noindex).
- Testler (bilgisayarda ve emülatörde): Türkçe arama, kapsam, 160x160 küçük resim (fotoğraf, video, 1 saniyelik video), önbellek, şifresiz link, Range, sayaç, süre sınırı, kapatılan link 404.

## v0.9.6 — Buluta yükleme (Google Drive, rclone) + v0.9.5'in yayını

- v0.9.5 (arşiv/dönüştürme) CI'da yalnız yeni Rust sürümünün clippy uyarısına takıldığı için yayınlanmamıştı; bu sürümle birlikte çıkıyor.
- Yeni: Dosyalar sekmesinde **Bulut** kartı.
  - **Google Drive'ı bağla**: düğmeye bas → "Google'da izin ver" bağlantısını bilgisayarda aç → izin ver → açılan "bağlanılamıyor" sayfasının adresini panele yapıştır. Ekransız telefonda bilgisayara rclone kurmadan bağlanır.
  - Başka bulut: bilgisayardaki `rclone config` bölümü (OneDrive, Mega, WebDAV, Dropbox…) ya da `rclone authorize` anahtarı da yapıştırılabilir.
  - Yüklemelerin gideceği klasör ayarlanır (varsayılan "Redmi Sunucu"); "kalan alanı göster".
- Yeni: her dosya/klasörün işlem menüsünde **Buluta yükle** ve **Buluta taşı (telefondan sil)**. Taşımada dosya yükleme tamamlanınca silinir; hata olursa telefonda kalır. Yüklemeler "Süren ve biten işler"de yüzde ve iptal ile görünür; arşiv/dönüştürme işlerini beklemez.
- Hazır araç: rclone v1.76.0'ın resmi statik programı (sha256 sabit) modüle eklendi. Android'de DNS için sunucunun DNS aktarıcısı, sertifikalar için sistem deposu kullanılır (köprüdeki Syncthing ile aynı çözüm, aktarıcı artık ortak).
- Bağlantı bilgisi yalnız telefonda: `veri/rclone.conf` (izin 600).
- Testler (bilgisayarda ve Android emülatöründe): Google giriş adresi alınıyor, yanlış/izinsiz dönüş adresi anlaşılır hatayla reddediliyor, yapıştırılan rclone ayarıyla bağlanma, Türkçe adlı dosya birebir yükleniyor, klasör taşınıp telefondan siliniyor, yazılamayan bulutta iş hata veriyor ve dosya silinmiyor; emülatörde rclone DNS + HTTPS ile internete ulaşıyor.
- Denenmedi: gerçek Google hesabıyla bağlama ve Drive'a yükleme (kullanıcının hesabı gerekir).

## v0.9.5 — Arşiv aç/sıkıştır, video dönüştür

- Yeni: Dosyalar'da her satırda **işlem menüsü** (liste simgesi):
  - Arşivi **klasöre aç**: zip, 7z, rar, tar, tar.gz, iso, .001 parçalı dosyalar… Şifreli arşiv için şifre alanı. `.tar.gz` tek adımda açılır. Var olan dosyaların üstüne yazılmaz ("ad (2)").
  - **Zip yap / 7z yap**: dosya ya da klasörü sıkıştırır.
  - Videoyu **MP4'e çevir** (H.264 + AAC; tarayıcıda ve her telefonda oynar), **720p'ye küçült**, **sesini MP3 yap**.
- Yeni: **Süren ve biten işler** kartı: yüzde, iptal, çıktıya git. İşler sırayla (aynı anda bir tane) çalışır; iptal edilen ya da hata veren işin yarım çıktısı silinir. Yer yetmeyecekse iş başlamaz.
- Hazır araç: 7-Zip 26.06'nın resmi statik Linux programı (7zz, sha256 sabit) modüle eklendi; dönüştürme için zaten modülde olan ffmpeg kullanılıyor.
- Güvenlik: arşivdeki `../` yolları klasör dışına yazılamıyor (testli); yalnız Sunucu klasörü içindeki dosyalarla çalışır.
- Testler (bilgisayarda ve Android emülatöründe): zip/7z/tar.gz açma, içerik birebir aynı, Türkçe adlar, zip-slip, arşiv olmayan dosyada anlaşılır hata, çoklu sıkıştırma, MKV→720p (oran korunuyor), MP3, sessiz videoda hata, süren işi iptal.

## v0.9.4 — RSS ile otomatik indirme

- Yeni: İndir sekmesinde **RSS ile otomatik indirme** kartı. Dizi/torrent sitesinin RSS (ya da Atom) adresini ekle; filtreye uyan yeni öğeler kendiliğinden İndirmeler'e eklenir (torrent eki, magnet ya da doğrudan link).
- Filtre: "Başlıkta geçsin" (boşlukla ayrılan kelimelerin hepsi; virgülle seçenekler) ve "Başlıkta geçerse alma". **Önizle** düğmesi beslemedeki öğeleri ve hangilerinin filtreye uyduğunu gösterir.
- Besleme eklenirken içindeki mevcut öğeler indirilmez; yalnız sonra gelenler. Bir okumada en çok 20 öğe eklenir. Kontrol aralığı 5 dk – 12 saat (varsayılan 30 dk); besleme durdurulup sürdürülebilir.
- Yeni öğe eklenince Telegram'dan haber (kapatılabilir).
- Testler: filtreye uyan yeni öğe kendiliğinden indiriliyor ve içerik aynı; hariç tutulan, filtreye uymayan ve eklerken var olan indirilmiyor; aynı öğe iki kez eklenmiyor; RSS olmayan ve file:// adresler reddediliyor (bilgisayarda ve Android emülatöründe). RSS 2.0, Atom, CDATA, enclosure ve magnet çözümü (birim).

## v0.9.3 — 2 GB'tan büyük dosyalar parça parça

- Yeni: Telegram'a 2 GB'tan büyük dosya artık parça parça gider: `film.mkv.001`, `.002`… (her biri en çok 1,9 GB). Hepsini indirip 7-Zip ile `.001`'i açınca tek dosya olur (ya da Windows'ta `copy /b film.mkv.001+film.mkv.002 film.mkv`). Her parçanın açıklamasında "Parça 1/3" yazar.
- Telefonda aynı anda yalnız bir parça kadar ek yer kullanılır; parça gidince silinir, asıl dosya hepsi gidince silinir. Yer yetmezse dosya telefonda kalır ve neden yazılır.
- Düzelen: 2 GB'tan büyük doğrudan link indirmesi artık iptal edilmiyor; panelden 2 GB üstü dosya gönderilebiliyor (sınır 100 GB). Video kalite seçiminde 2 GB üstü seçenekler ✂️ ile işaretli.
- Testler: 7 MB dosya 3 MB parça boyutuyla 3 parça; adlar, boyutlar ve birleşince asılla birebir aynı içerik; parça ve asıl dosya temizleniyor.

## v0.9.2 — İkinci kopya

- Yeni: Köprü ayarlarında **İkinci kopya** seçimi. Seçilen cihaz (genelde bilgisayar) köprüye gelen fotoğrafları da alır; o cihaz bir dosyayı almadan o dosya telefondan silinmez (Google'a yüklenmiş olsa da). Böylece diğer telefondan gelen fotoğrafların Google dışında bir kopyası da olur.
- Telefon, köprü klasörlerini seçilen cihaza kendiliğinden önerir; orada "Yalnızca Al" ve "Silmeleri yok say" ile kabul edilir. Kopya durumu öğrenilemezse hiçbir şey silinmez.
- Köprü kartında **İkinci kopya** satırı: kaç dosyanın kopyalanmayı beklediği.
- Testler: üçüncü bir Syncthing ("Telefon2") ile uçtan uca: PC almadan silinmiyor, PC alınca siliniyor, PC kopyası ve asıl yerinde kalıyor; hatalı cihaz kimliği reddediliyor.

## v0.9.1 — Sınırsız yedekleme bekçisi

- Yeni: Köprü kartında **Sınırsız yedekleme: çalışıyor / kapanmış olabilir** satırı. Google Fotoğraflar her yüklenen dosya için hesabın kotasından ne kadar düştüğünü kendi veritabanında tutuyor (`remote_media.quota_charged_bytes`); sınırsız yedeklemede bu 0. Bekçi son 7 günde yüklenenlere bakar.
- Yeni: Kotadan düşülen yeni bir yükleme görülünce Telegram'dan **tek uyarı** ("Google Fotoğraflar artık yüklemeleri kotandan düşüyor"). Köprü durmaz; karar sende.
- Yeni: Köprü kartında **Google hesabı** kullanımı ve sınırı (ör. 84 MB / 15 GB · Fotoğraflar 0 B), Fotoğraflar uygulamasının ayar dosyasından; o dosyadan yalnız bu üç sayı okunur.
- Telefonda doğrulandı: 779 yüklenmiş dosya, 21 GB, kotadan düşülen 0 bayt.
- Testler: kotadan düşülen yüklemeyi görme, hesap kotası, uyarının bir kez verilip kaydedilmesi (uçtan uca); satır ve ayar dosyası çözümü (birim).

## v0.9.0 — Torrent'te dosya seçme

- Yeni: İndir sekmesinde torrent satırında **Dosyalar (seçili/toplam)** düğmesi. Açılan listede dosyaları işaretle, süz (ör. "S01E03", "mkv"), **Kaydet ve indir**. İndirme sürerken de değiştirilebilir; seçilmeyenler inmez, bitince yarım parçaları silinir.
- Yeni: **"Torrent'te önce dosyaları seçeyim"** anahtarı. Açıkken magnet, .torrent linki ya da .torrent dosyası eklenince dosya listesi gelir gelmez indirme bekler ve seçim kartı kendiliğinden açılır.
- aria2'nin kendi `select-file` özelliği kullanıldı (telefonda archive.org torrent'iyle denendi: bekleyen ve süren indirmede çalışıyor).
- Testler: dosya listesi ve yolları, boş seçim ve geçersiz kimlik reddi, seçimin uygulanması, seçimden sonra başlama (uçtan uca); yol sadeleştirme ve seçim biçimi (birim).

## v0.8.3 — Köprü internetten de çalışır

- Düzeltme: telefondaki Syncthing relay ve global keşif sunucularına bağlanamıyordu ("x509: certificate signed by unknown authority"); köprü yalnız aynı Wi-Fi'de çalışıyordu. Syncthing artık Android'in kök sertifika klasörüyle (`/apex/com.android.conscrypt/cacerts` ya da `/system/etc/security/cacerts`) başlatılıyor; ev dışındaki cihazlar da telefona relay üzerinden ulaşabilir.

## v0.8.2 — Köprüde her dosyanın izi

- Yeni: **Dosya geçmişi** (Panel → Köprü). Her dosya için: telefona geldiği saat → Google Fotoğraflar'ın gördüğü an → buluta yüklendiği an (Google'ın kendi kaydından) → telefondan ne zaman silineceği ya da silindiyse **nedeni**:
  - Köprü sildi (yüklendikten sonra süre doldu),
  - Telefonda silindi, yedeği Google'da (ör. Fotoğraflar → "Alanı boşalt"),
  - Gönderen cihazda silindiği için silindi,
  - Telefonda silindi, Google'a yüklenmemişti.
  Geçmiş `kopru/gecmis.json`'da tutulur (en çok 1500 dosya). Gizli klasörler ve medya olmayan dosyalar izlenmez.
- Yeni: **Şu an geliyor** kartı: gelen dosya, yüzde, hız, kalan süre (Syncthing'in DownloadProgress olayından).
- Yeni: **Telegram'dan "yüklendi" haberi** (açılıp kapatılabilir). Dosyalar akarken her dakika mesaj gitmez: yüklenmeyi bekleyen kalmayınca ya da 10 dakikada bir toplu mesaj. 3'ten fazla dosyada yalnız sayı ve toplam boyut.
- Yeni: **Takılma uyarısı**: telefona gelen dosya ayarlanan sürede (varsayılan 30 dk, 0 = kapalı) Google'a yüklenmezse panelde "Takıldı" ve Telegram'dan tek uyarı; Google'ın dosyayı görüp görmediği de yazılır.
- Yüklenmesi beklenen dosya varken kontrol dakikada bir yapılır (önceden 30 dakikada bir); bekleyen yoksa yine 30 dakikada bir.
- Daha güvenli "yüklendi" kararı: bulut kaydının `remote_media_key`'i dolu olmalı. Eski şemada (sütun yoksa) önceki yönteme dönülür.
- Testler: geçmiş, Google'dan yükleme anı, "Alanı boşalt" ile silinen, köprünün sildiği, gönderende silinen, gizli/medya olmayan dosyaların izlenmemesi, ayarların eski istemcide bozulmaması (uçtan uca); sorgu çözümü, mesajlar, medya taraması (birim).

## v0.8.1 — Şarj uyarısı

- Yeni: **Telegram'dan şarj uyarısı.** Şarj kablosu çıkarılınca ve takılınca bot sahibine yazar; pil %20'ye ve %10'a inince uyarır (kablo takılıyken pil azalıyorsa "şarj aleti yetmiyor" der). Kablo bilgisi şarj koruması şarjı durdurduğunda da doğru okunur (`usb/present`). Anlık kopmalar süzülür; açılışta uyarı gönderilmez.
- Telefon bilgisayarın USB portuna takılıysa uyarı bunu belirtir: bilgisayar kapanınca şarj da kesilir (bu yüzden 2–3 Aralık gecesi telefon kapanmıştı).
- Panel → Durum → Pil: kablonun takılı olup olmadığı ve bilgisayar USB'sine mi takılı olduğu görünür.
- Düzeltme: **Sunucu yeniden başlayınca köprü durmuyor.** Syncthing kendi izleyici sürecini açıyordu; sunucu kapanırken (güncelleme, yeniden başlatma) alttaki Syncthing açık kalıyor, yenisi kilit yüzünden 14 sn'de bir "Syncthing durdu" diyerek düşüyordu. Artık Syncthing tek süreç çalışır ve açılışta önceki çalışmadan kalan Syncthing kapatılır (v0.8.0'dan güncellerken de).
- Testler: kablo okuma, uyarı kararı ve kalan Syncthing'i bulma birim testleri.

## v0.8.0 — Fotoğraf köprüsü

- Yeni: **Fotoğraf köprüsü.** Bilgisayardaki ve diğer Android telefonlardaki fotoğraf ve videolar bu telefona gelir; Google Fotoğraflar bunları telefonun **sınırsız, orijinal kalite** yedeklemesiyle yükler (hesabın kotasından düşmez). Yüklenen dosyalar telefondan silinir, yer dolmaz.
  - Taşıyıcı **Syncthing** (v2.1.7, resmi sürüm, sha256 doğrulanarak modüle eklendi). Bilgisayarda Windows Syncthing, telefonlarda Syncthing-Fork kullanılır. Telefonda Syncthing'in yönetim arayüzü yalnız telefonun içinden ve anahtarla açılır.
  - Gelen dosyalar `DCIM/Kopru/<cihaz> - <klasör>` altına iner (Google Fotoğraflar DCIM'i kendiliğinden yedekler). Çekim tarihi korunur. Yeni dosya gelince medya kütüphanesi taranır.
  - Klasörler bu telefonda **yalnızca al** olarak eklenir: telefondan silmek gönderen cihaza yansımaz, asıllar orada kalır.
  - Silme: Google Fotoğraflar'ın kendi veritabanından (salt okunur kopya üzerinden) hangi dosyanın **gerçekten yüklendiği** okunur; yalnız yüklenenler, telefona gelişinin üzerinden seçilen süre (varsayılan 1 gün) geçince silinir. Veritabanı okunamazsa hiçbir şey silinmez.
  - Eşleşme: yeni bir cihaz bağlanmak isteyince panelde "Onayla" çıkar ve Telegram'dan haber gelir; onaylanan cihazın paylaştığı klasör kendiliğinden kabul edilir.
  - Boş yer seçilen sınırın (varsayılan 5 GB) altına inerse Telegram'dan uyarı (12 saatte en çok bir).
- Yeni panel sekmesi **Köprü**: durum (yüklenen, bekleyen, silinen), bu telefonun kimliği (kopyala), bağlantı istekleri, cihazlar, gelen klasörler, son gelen dosyalar, kurulum adımları ve ayarlar.
- Yeni: Telefonda yerel DNS aktarıcısı (127.0.0.1:53). Android'de `/etc/resolv.conf` olmadığı için Go programları (Syncthing) alan adı çözemiyordu.
- Testler: iki Syncthing ile uçtan uca köprü testi (eşleşme, yalnızca-al klasör, dosya ve tarih, medya taraması, sahte Google Fotoğraflar veritabanıyla silme, silmenin göndereni etkilememesi, bozuk veritabanında silmeme, cihaz kaldırma); silme kararı ve DNS aktarıcısı birim testleri.
- Telefonda denendi (Redmi Note 10 Pro): Windows Syncthing'den gönderilen 3 fotoğraf ve 1 video telefona geldi, Google Fotoğraflar orijinal kalitede ve doğru tarihle yükledi, köprü bunları "yüklendi" olarak gördü.
- **Denenmedi:** başka bir Android telefondan (Syncthing-Fork) gönderme ve gerçek telefonda süre dolunca silme (silme uçtan uca testte denendi).

## v0.7.2 — Güvenlik: başka sitelerden tetiklenemez

- Düzeltme (CSRF): Tarayıcı panel şifresini hatırladığı için, açık olan başka bir web sitesi gizlice panele istek gönderip dosya silme/yükleme veya Telegram sahibini sıfırlama gibi işlemleri tetikleyebilirdi. Artık değişiklik yapan her istekte tarayıcının bildirdiği kaynak (Origin/Referer) panelin kendi adresiyle eşleşmeli; eşleşmezse 403 döner ve günlüğe yazılır.
- Panelin kendisi, curl ve betikler (kaynak bilgisi göndermeyen istemciler) eskisi gibi çalışır. Okuma (GET) istekleri etkilenmez.
- Testler: birim testi ve API testine yabancı Origin/Referer, yabancı siteden yükleme ve panelin kendi kaynağı denetimleri eklendi.

## v0.7.1 — Daha hızlı video indirme

- Hızlandı: Video indirmeleri (panel ve Telegram botu) artık aria2 ile **16 bağlantıdan** iniyor. Telefonda ölçüm (413 MB, 1080p YouTube videosu): tek bağlantı ~4,6 MB/sn, 16 bağlantı ~9 MB/sn; panelden 1080p indirme 95 sn yerine 63 sn sürdü (ilerleme çubuğu canlı). Hattın kendisi (1 GB deneme dosyası) ~32 MB/sn; kalan sınırı YouTube koyuyor.
- aria2 ile inmezse (ör. site çoklu bağlantıya izin vermezse) indirme kendiliğinden eski tek bağlantılı yönteme döner.
- İlerleme çubuğu aria2'nin durum dosyasından okunur (yt-dlp aria2 kullanırken ara ilerleme vermiyor).
- İndir sekmesi (aria2): sunucu başına 16 bağlantı, 1 MB'lık parçalar, torrentte en çok 100 eş, 32 MB disk önbelleği.
- Bilgi: Telegram'a yükleme hızı (~4 MB/sn) Telegram'ın sınırı; değişmedi. Bir video yüklenirken sıradaki video zaten iniyor.

## v0.7.0 — Telegram botu

- Yeni: **Telegram botu.** Botu bir gruba ekle, gruba link at: telefon indirir, bot dosyayı aynı gruba yükler, telefondaki kopya silinir.
  - YouTube, Instagram, X, TikTok linkinde bot kalite düğmeleri gösterir (boyutlarıyla). Doğrudan dosya linki, magnet ve .torrent dosyası da olur.
  - İndirme ilerlemesi mesajda canlı görünür, "İptal" düğmesi var. Videolar oynatılabilir video olarak (süre, boyut, küçük resimle), müzikler müzik olarak, diğerleri belge olarak gider.
  - En büyük dosya **2 GB**. Bunun için Telegram'ın resmi yerel Bot API sunucusu (telegram-bot-api, kaynak koddan derlenip modüle eklendi) telefonda çalışır; dosya kopyalanmadan yüklenir.
  - Güvenlik: bota özelden ilk yazan kişi sahibi olur; bot yalnız sahibinin mesajlarını ve düğmelerini dinler, sahibinin eklemediği gruplardan kendiliğinden çıkar.
  - Komutlar: /durum (pil, sıcaklık, disk, uzaktan erişim), /isler, /yardim.
- Yeni panel sekmesi **Telegram**: kurulum adımları, bot anahtarı / api_id / api_hash, bağlantı durumu, gruplar, işler. Bilgisayardan seçilen dosyayı istenen gruba gönderme (telefona geçici alınır, yüklenince silinir). Dosyalar sekmesinde her dosyanın yanında "Telegram'a gönder" düğmesi (telefondaki dosya yerinde kalır).
- Testler: sahte Bot API sunucusuyla uçtan uca bot testi (sahiplik, yabancı engeli, zip ve video yükleme, silme, panelden gönderme); emülatörde telegram-bot-api'nin Android'de çalışması.
- **Denenmedi:** gerçek Telegram hesabıyla (kullanıcının botu ve api_id'siyle) telefonda deneme.

## v0.6.1 — Altyazı notu düzeltmesi

- Düzeldi: Altyazı istenip inmediğinde artık her durumda indirme kartında "Türkçe altyazı bulunamadı / alınamadı (YouTube sınırladı)" notu çıkıyor (önceden bazen hiç not yoktu).
- Altyazı seçeneğine "YouTube bazen engelliyor" uyarısı eklendi. Sebep: YouTube otomatik çeviri altyazılarında sık "429 Too Many Requests" veriyor.
- v0.6.0 telefonda denendi: panelden güncelleme ile kuruldu; gerçek YouTube videosu 240p (H.264 + AAC) ve MP3 olarak panel API'siyle indi.
- **Denenmedi:** Instagram/X/TikTok linkleri, yt-dlp güncelle düğmesi, telefonda 1080p panelden indirme (elle denemede çalışmıştı).
