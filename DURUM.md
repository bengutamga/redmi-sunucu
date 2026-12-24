# DURUM — Redmi Sunucu (devam notu)

Son güncelleme: 2026-12-05. Bu dosya, işi devralan oturumun nereden devam edeceğini anlatır. Sadece `durum` dalında durur (main'de yok).

**Uyarı:** Repo herkese açık; bu dal da okunabilir. Buraya ev IP'si, internet sağlayıcısı, şifre, anahtar, hesap bilgisi gibi kişisel/güvenlik bilgisi YAZMA.

## 2026-12-24 — v0.9.20 yan dalda (`video-bolme`, taslak PR #7)

- İş: 2 GB üstü videolar oynatılabilir MP4 bölümleri halinde gider (.001 yerine).
- Doğrulandı: birim testleri, clippy, CI'da sahte Bot API ile bölme testi (MKV + AC-3), Android derleme, emülatör testi (ilk denemede oom kontrolü yarışa düştü, ikincide geçti).
- Doğrulanmadı: gerçek telefon ve gerçek Telegram.
- 2026-12-24: kullanıcı onayıyla telefonda denenmeden yayınlandı (v0.9.20, main 08c29da, CI geçti).
- Doğrulandı (2026-12-24, gerçek telefon ve Telegram): 3,73 GB video 3 bölüm halinde yüklendi; kullanıcı sorun olmadığını bildirdi. İş tamam.

## Şu an (2026-12-05)

- **main / yayın:** v0.9.12 yayında (CI: PC testleri, Android derleme, emülatör testi geçti).
- **Telefonda kurulu:** v0.9.11 (resmî paket; 2026-12-04'te yeniden başlatma sonrası sürüm, ikili md5, servisler ve Beyin bağlantısı doğrulandı).
- **Telefon:** Redmi Note 10 Pro (`sweet`), ekranı kırık, AOSP 13, Magisk v31.1, ev Wi-Fi'sinde. Kablosuz ADB her açılışta 5555'te.
- **Çalışan ve telefonda doğrulanan başlıca özellikler:** panel (şifreli, CSRF korumalı), Tailscale dış erişim, panelden güncelleme, aria2 indirme, yt-dlp video indirme (aria2 16 bağlantı), Telegram botu (yerel Bot API, 2 GB), fotoğraf köprüsü (Syncthing → Google Fotoğraflar), Telefon sekmesi (ekran/bildirim/SMS), pil koruması ve akım sınırı, Beyin (kasa senkronu + MCP).
- **Beyin bağlantısı:** claude.ai (web/mobil) ve bulut Claude Code'dan Tailscale Funnel üzerinden çalışıyor (2026-12-04 ve 2026-12-05'te kullanıldı; kasa ~127 not, çakışma yok).

## Ölçülen hızlar (bu bölümü her yeni ölçümde güncelle)

- Ev interneti: 280 / 144 Mbit. İnternetten 1 GB dosya: 32 MB/sn (hat sınırı).
- YouTube: tek bağlantı ~4,6 MB/sn, aria2 16 bağlantı ~9 MB/sn. Telegram'a yükleme ~4 MB/sn (Telegram sınırı).
- Ev ağı PC → Redmi (Syncthing, 400 MB): ~37 MB/sn (panelde görülen, ayrı test değil).
- **Ölçülmedi:** Redmi → ev ağındaki başka cihaz (PC, telefon, tablet). Bilgisayar açıkken ölçülecek.

## Kurulum/güncelleme (bilgisayardan)

```
adb connect TELEFON_IP:5555
adb push redmi-sunucu-vX.Y.Z.zip /data/local/tmp/
adb shell su -c "magisk --install-module /data/local/tmp/redmi-sunucu-vX.Y.Z.zip"
adb shell su -c "svc power reboot"
```

Panelden güncelleme de çalışıyor: Panel > Güncelle, sonra yeniden başlat.

## Sıradaki işler

1. v0.9.12'yi telefona kur (panel > Güncelle), sonra claude.ai'den `ara` (ek_sorgular, cevre) ve `oku_coklu` gerçek kasada dene.
2. Redmi → ev ağı hız ölçümü (PC kablolu, telefon/tablet Wi-Fi). Sonucu yukarıdaki "Ölçülen hızlar"a yaz.
3. Eski bekleyenler (sıra kullanıcıda): albüm isteği; yetenek raporundaki öneriler (kızılötesi kumanda, WebDAV ağ sürücüsü, takip botları, Telegram'dan kasaya not).

## Kurallar (kullanıcı tercihi)

- Kullanıcıyla Türkçe, kısa, sade konuş; o programcı değil.
- Derle, test et (CI: PC testleri + Android emülatör testi), geçince `Cargo.toml` sürümünü artır ve yayınla (main'e push → CI kendisi yayınlar). `NOTLAR.md`'nin başına o sürümün notu: eklenen, düzelen, **denenmeyen** (yayın notu yalnız ilk bölüm).
- Gerçek telefonda denenmeyen hiçbir şeyi "çalışıyor" diye söyleme; "emülatörde geçti, telefonda denenmedi" de.
- Emülatör testinde `service.sh` çalıştırılırken kablosuz ADB kapalı tutulur (`ayar-yok-kablosuz-adb`), yoksa adbd yeniden başlar ve test kopar.
- Modemden port açma önerme; dış erişim şifreli tünelle.
- Repoya (kod, README, NOTLAR, commit mesajı, bu dal) kişisel/güvenlik bilgisi ve konuşma linki yazma.
- Bulut oturumu telefona erişemez. Telefon gerektiren adımları "Sıradaki işler"e yaz.
- DURUM.md sadece `durum` dalında; main'e koyma.

- v0.9.12 commit mesajında yanlışlıkla bir oturum linki kaldı (geçmişi yeniden yazmak için zorla push engellendi). Bundan sonra commit mesajlarına oturum/sohbet linki koyma.
- Bulut oturumu telefona erişemez (Beyin MCP araçları dışında); telefonda deneme kullanıcıda.

## Yayın yöntemi

- Bulut oturumundan tag push 403 verebilir; gerek yok, CI yayınlar.

- main'e yeni Cargo.toml sürümü gelince CI testleri (PC + Android emülatör) geçerse kendisi yayınlar. Yayın notu = NOTLAR.md'nin ilk `## ` bölümü (yeni sürümü dosyanın başına ekle, eskileri silme).
- Bulut oturumunda yerel `cargo test` ve `cargo clippy --release -- -D warnings` çalışıyor; push'tan önce ikisini de koştur.

## Sürümler (son)

- v0.9.12 — 2026-12-05 — Beyin: `ara` tek çağrıda çoklu sorgu (`ek_sorgular`) ve çevre satırları (`cevre`); yeni `oku_coklu` aracı.
  - Doğrulandı: PC birim testleri, clippy, CI emülatörde MCP üzerinden 9 araç, çoklu ara + çevre, oku_coklu. (İlk CI denemesi dış bir indirmede zaman aşımına uğradı, yeniden çalıştırınca geçti.)
  - Doğrulanmadı: telefonda ve claude.ai üzerinden.
- v0.9.11 — 2026-12-04 — Beyin modülü (Syncthing iki yönlü + telefonda rmcp MCP + Bearer + Funnel). Telefonda ve claude.ai'den doğrulandı.
- Daha eskiler: NOTLAR.md.

## Devam noktası

v0.9.12 yayında, telefona kurulmadı. Sıradaki: "Sıradaki işler" 1 (kurulum + gerçek kasada deneme) ve 2 (ev ağı hız ölçümü, bilgisayar açıkken).
