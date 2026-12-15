#!/usr/bin/env bash
# Android emülatöründe (root) gerçek test.
# Kullanım: emulator_test.sh <x86_64 android programı> [ek programlar klasörü] [modül zip'i (güncelleme testi)]
set -eu  # pipefail yok: "curl | grep -q" büyük yanıtlarda SIGPIPE ile yanlış hata verir
PROG="$1"
EK="${2:-}"
ZIP="${3:-}"
KOK="$(cd "$(dirname "$0")/.." && pwd)"
adb wait-for-device
adb root >/dev/null; sleep 3; adb wait-for-device
adb shell id
adb shell getprop ro.build.version.release

R=/data/local/tmp/rs
adb shell "rm -rf $R; mkdir -p $R/dosyalar"
adb push "$PROG" $R/redmi-sunucu >/dev/null
adb shell chmod 755 $R/redmi-sunucu
adb shell $R/redmi-sunucu surum

if [ -n "$ZIP" ]; then
  GH="$(mktemp -d)"
  bash "$KOK/tests/sahte_github.sh" "$GH" 18090 http://127.0.0.1:18090 "$ZIP"
  adb reverse tcp:18090 tcp:18090
  printf '#!/system/bin/sh\necho "$@" > %s/magisk.log\n[ "$1" = "--install-module" ] && [ "$(head -c 2 "$2")" = "PK" ]\n' "$R" > /tmp/sahte-magisk
  adb push /tmp/sahte-magisk $R/sahte-magisk >/dev/null
  adb shell chmod 755 $R/sahte-magisk
  head -c 1048576 /dev/urandom > "$GH/dl/kucuk.bin"
  for n in 1 2 3; do head -c 20971520 /dev/urandom > "$GH/dl/yavas$n.bin"; done
fi
ARIA=false
if [ -n "$EK" ] && [ -f "$EK/aria2c" ]; then
  adb push "$EK/aria2c" $R/aria2c >/dev/null; adb shell chmod 755 $R/aria2c; ARIA=true
fi
cat > /tmp/ayar.toml <<TOML
port = 8080
sifre = ""
dosya_klasoru = "$R/dosyalar"
gunluk_dosyasi = "$R/gunluk.txt"
[pil]
aralik_sn = 2
[tailscale]
aktif = false
[indirme]
aktif = $ARIA
program_klasoru = "$R"
durum_klasoru = "$R/ind"
hiz_siniri_kb = 300
[guncelleme]
otomatik_kontrol = false
api_adresi = "http://127.0.0.1:18090"
magisk = "$R/sahte-magisk"
yeniden_baslat = ["touch", "$R/yeniden"]
gecici_klasor = "$R"
TOML
adb push /tmp/ayar.toml $R/ayar.toml >/dev/null

echo "== pil-test çıktısı (bilgi amaçlı)"
adb shell $R/redmi-sunucu pil-test --ayar $R/ayar.toml || true

echo "== 1) Doğrudan çalıştırma"
adb shell "setsid nohup $R/redmi-sunucu calistir --ayar $R/ayar.toml > $R/cikti.txt 2>&1 < /dev/null &"
adb forward tcp:18080 tcp:8080
for i in $(seq 1 60); do curl -s http://127.0.0.1:18080/saglik | grep -q tamam && break; sleep 1; done
curl -s http://127.0.0.1:18080/saglik | grep -q tamam || { adb shell cat $R/cikti.txt; echo "KALDI: sunucu açılmadı"; exit 1; }
SIFRE="$(adb shell $R/redmi-sunucu sifre --ayar $R/ayar.toml | tr -d '\r' | sed -n 's/^Şifre: //p')"
# Dil: ayarda "dil" yok = otomatik; emülatörün dili Türkçe değilse İngilizce olmalı
YEREL="$(adb shell getprop persist.sys.locale | tr -d '\r')$(adb shell getprop ro.product.locale | tr -d '\r')"
case "$YEREL" in tr*) BEKLENEN=tr ;; *) BEKLENEN=en ;; esac
curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/durum | grep -q "\"dil\":\"$BEKLENEN\"" && echo "  GEÇTİ: otomatik dil ($YEREL → $BEKLENEN)" || { echo "KALDI: otomatik dil ($YEREL)"; exit 1; }
bash "$KOK/tests/api_test.sh" http://127.0.0.1:18080 admin "$SIFRE"
if [ -n "$ZIP" ]; then
  KONTROL_MAGISK="adb shell cat $R/magisk.log | grep -q 'install-module $R/redmi-sunucu-v9.9.9.zip'" \
  KONTROL_YENIDEN="adb shell test -f $R/yeniden" \
    bash "$KOK/tests/guncelleme_test.sh" http://127.0.0.1:18080 admin "$SIFRE"
fi
if [ "$ARIA" = true ] && [ -n "$ZIP" ]; then
  IND="$R/dosyalar/İndirilenler"
  printf '#!/bin/sh\nadb shell cat "%s/$1"\n' "$IND" > /tmp/oku.sh; printf '#!/bin/sh\nadb shell test -f "%s/$1"\n' "$IND" > /tmp/var.sh; chmod +x /tmp/oku.sh /tmp/var.sh
  RSS_KLASOR="$GH/dl" INDIRME_OKU=/tmp/oku.sh DOSYA_VAR=/tmp/var.sh KUCUK_SHA="$(sha256sum "$GH/dl/kucuk.bin" | cut -d' ' -f1)" \
    bash "$KOK/tests/indirme_test.sh" http://127.0.0.1:18080 admin "$SIFRE" http://127.0.0.1:18090
  echo "-- gerçek https indirme (Android'de aria2 TLS + DNS)"
  curl -s -u "admin:$SIFRE" -H 'Content-Type: application/json' -d '{"link":"https://raw.githubusercontent.com/bengutamga/redmi-sunucu/main/README.md"}' http://127.0.0.1:18080/api/indirmeler/ekle
  echo
  for i in $(seq 1 60); do curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/indirmeler | grep -q '"durum":"bitti"' && break; sleep 1; done
  L="$(curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/indirmeler)"; echo "  $L"
  echo "$L" | grep -q '"durum":"bitti"' && adb shell cat "'$IND/README.md'" | grep -q "Redmi Sunucu" && echo "  GEÇTİ: https link Android'de indirildi" || { adb shell tail -20 $R/ind/aria2.txt; echo "KALDI: https indirme"; exit 1; }
fi
[ -n "$ZIP" ] && kill "$(cat "$GH/pid")" 2>/dev/null || true
sleep 3
DURUM="$(curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/durum)"
echo "$DURUM"
echo "$DURUM" | grep -q '"yuzde":[0-9]' && echo "  GEÇTİ: pil yüzdesi okundu" || { echo "KALDI: pil okunamadı"; exit 1; }
echo "$DURUM" | grep -q '"adresler":\[{' && echo "  GEÇTİ: ağ adresleri listelendi" || { echo "KALDI: adres yok"; exit 1; }
PID="$(adb shell pidof redmi-sunucu | tr -d '\r')"
adb shell kill -TERM "$PID"
for i in $(seq 1 15); do adb shell cat $R/gunluk.txt | grep -q "Kapandı" && break; sleep 1; done
adb shell cat $R/gunluk.txt | grep -q "Kapandı" && echo "  GEÇTİ: düzgün kapandı" || { adb shell cat $R/gunluk.txt; echo "KALDI: kapanış"; exit 1; }

echo "== 2) Magisk açılış betiği (service.sh) ile çalıştırma"
M=/data/local/tmp/rsmod
adb shell "rm -rf $M; mkdir -p $M"
adb push "$KOK/magisk/service.sh" $M/service.sh >/dev/null
adb push "$PROG" $M/redmi-sunucu >/dev/null
adb shell chmod 755 $M/service.sh $M/redmi-sunucu
if [ -n "$EK" ]; then
  for f in "$EK"/*; do adb push "$f" $M/ >/dev/null; done
  adb shell "chmod 755 $M/tailscaled $M/tailscale $M/aria2c $M/telegram-bot-api $M/video/ld-musl $M/video/qjs $M/video/ffmpeg $M/video/python/bin/python $M/7zz $M/rclone 2>/dev/null; ls -la $M"
fi
adb shell "rm -rf /data/adb/redmi-sunucu"
# Kablosuz ADB adbd'yi yeniden başlatır ve testin bağlantısını koparır; testte kapalı tut
adb shell "mkdir -p /data/adb/redmi-sunucu && touch /data/adb/redmi-sunucu/ayar-yok-kablosuz-adb"
# Aşağıdaki testler Türkçe metinleri denetler: dili panelden seçilmiş gibi Türkçeye sabitle
adb shell "echo tr > /data/adb/redmi-sunucu/dil.txt"
# Gerçek açılışta HOME yok; testte de kaldır (v0.5.1 Tailscale çökmesi böyle kaçmıştı)
adb shell "setsid env -u HOME -u XDG_CACHE_HOME sh $M/service.sh > /dev/null 2>&1 < /dev/null &"
for i in $(seq 1 90); do curl -s http://127.0.0.1:18080/saglik | grep -q tamam && break; sleep 1; done
curl -s http://127.0.0.1:18080/saglik | grep -q tamam && echo "  GEÇTİ: açılış betiği sunucuyu başlattı" || { adb shell cat /data/adb/redmi-sunucu/cikti.txt; echo "KALDI: betik"; exit 1; }
adb shell "test -f /data/adb/redmi-sunucu/ayar.toml" && echo "  GEÇTİ: varsayılan ayar oluştu" || { echo "KALDI: ayar yok"; exit 1; }
adb shell "test -d /sdcard/Sunucu" && echo "  GEÇTİ: /sdcard/Sunucu oluştu" || { echo "KALDI: klasör"; exit 1; }
PID="$(adb shell pidof redmi-sunucu | tr -d '\r')"
[ "$(adb shell cat /proc/$PID/oom_score_adj | tr -d '\r')" = "-1000" ] && echo "  GEÇTİ: oom koruması" || { echo "KALDI: oom"; exit 1; }
adb shell cat /sys/power/wake_lock | grep -q redmi-sunucu && echo "  GEÇTİ: uyku kilidi alındı" || echo "  UYARI: uyku kilidi bu emülatörde yok (gerçek telefonda kontrol edilecek)"
SIFRE2="$(adb shell /data/local/tmp/rsmod/redmi-sunucu sifre | tr -d '\r' | sed -n 's/^Şifre: //p')"
bash "$KOK/tests/api_test.sh" http://127.0.0.1:18080 admin "$SIFRE2"
if [ -n "$EK" ] && [ -f "$EK/tailscaled" ]; then
  echo "-- Tailscale (uzaktan erişim)"
  for i in $(seq 1 90); do curl -s -u "admin:$SIFRE2" http://127.0.0.1:18080/api/uzak | grep -q '"giris_linki":"https://login.tailscale.com/' && break; sleep 1; done
  U="$(curl -s -u "admin:$SIFRE2" http://127.0.0.1:18080/api/uzak)"; echo "  $U"
  echo "$U" | grep -q '"giris_linki":"https://login.tailscale.com/' && echo "  GEÇTİ: Android'de tailscaled çalıştı, giriş linki alındı" || { adb shell tail -30 /data/adb/redmi-sunucu/tailscale/tailscaled.txt; echo "KALDI: Tailscale"; exit 1; }
fi
if [ -n "$EK" ] && [ -f "$EK/aria2c" ]; then
  for i in $(seq 1 30); do curl -s -u "admin:$SIFRE2" http://127.0.0.1:18080/api/indirmeler | grep -q '"durum":"hazir"' && break; sleep 1; done
  curl -s -u "admin:$SIFRE2" http://127.0.0.1:18080/api/indirmeler | grep -q '"klasor":"/sdcard/Sunucu/İndirilenler"' && curl -s -u "admin:$SIFRE2" http://127.0.0.1:18080/api/indirmeler | grep -q '"durum":"hazir"' && echo "  GEÇTİ: açılışta aria2 modül klasöründen başladı" || { curl -s -u "admin:$SIFRE2" http://127.0.0.1:18080/api/indirmeler; echo "KALDI: aria2 açılış"; exit 1; }
fi
if [ -n "$EK" ] && [ -d "$EK/video" ]; then
  echo "-- Video indirme (yt-dlp + musl Python + ffmpeg)"
  A="-s -u admin:$SIFRE2"
  for i in $(seq 1 120); do curl $A http://127.0.0.1:18080/api/video | grep -q '"hazir":true' && break; sleep 1; done
  V="$(curl $A http://127.0.0.1:18080/api/video)"; echo "  $V"
  echo "$V" | grep -q '"hazir":true' && echo "  GEÇTİ: Android'de yt-dlp (musl Python) çalıştı" || { adb shell tail -20 /data/adb/redmi-sunucu/gunluk.txt; echo "KALDI: video hazır değil"; exit 1; }
  # Bilgisayarda küçük bir test videosu üret ve emülatöre sun
  T="$(mktemp -d)"
  chmod +x "$EK/video/ffmpeg"
  "$EK/video/ffmpeg" -loglevel error -f lavfi -i testsrc=duration=3:size=320x240:rate=25 -f lavfi -i sine=duration=3 -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest "$T/deneme.mp4"
  (cd "$T" && exec python3 -m http.server 8765 >/dev/null 2>&1) &
  SUNUCU=$!
  adb reverse tcp:8765 tcp:8765
  sleep 1
  B="$(curl $A -X POST -H 'Content-Type: application/json' -d '{"link":"http://127.0.0.1:8765/deneme.mp4"}' http://127.0.0.1:18080/api/video/bilgi)"; echo "  $B"
  ANAHTAR="$(echo "$B" | python3 -c 'import json,sys;print(json.load(sys.stdin)["anahtar"])')" || { echo "KALDI: video bilgisi"; kill $SUNUCU; exit 1; }
  SEC="$(echo "$B" | python3 -c 'import json,sys;print(json.load(sys.stdin)["secenekler"][0]["id"])')"
  echo "  GEÇTİ: seçenekler geldi (ilk: $SEC)"
  curl $A -X POST -H 'Content-Type: application/json' -d "{\"anahtar\":\"$ANAHTAR\",\"secenek\":\"$SEC\"}" http://127.0.0.1:18080/api/video/indir; echo
  for i in $(seq 1 120); do curl $A http://127.0.0.1:18080/api/video | grep -qE '"durum":"(bitti|hata)"' && break; sleep 1; done
  L="$(curl $A http://127.0.0.1:18080/api/video)"; echo "  $L"
  kill $SUNUCU 2>/dev/null || true
  echo "$L" | grep -q '"durum":"bitti"' && echo "  GEÇTİ: video indirildi" || { adb shell tail -20 /data/adb/redmi-sunucu/gunluk.txt; echo "KALDI: video indirilemedi"; exit 1; }
  adb shell "ls -la '/sdcard/Sunucu/İndirilenler/'" | grep -q 'deneme.*\.mp4' && echo "  GEÇTİ: dosya İndirilenler'de" || { adb shell "ls -la '/sdcard/Sunucu/İndirilenler/'"; echo "KALDI: dosya yok"; exit 1; }
fi
if [ -n "$EK" ] && [ -f "$EK/7zz" ]; then
  echo "-- Arşiv ve dönüştürme (Android'de 7-Zip + ffmpeg)"
  FFMPEG="$EK/video/ffmpeg" bash "$KOK/tests/islem_test.sh" http://127.0.0.1:18080 admin "$SIFRE2"
fi
if [ -n "$EK" ] && [ -f "$EK/rclone" ]; then
  echo "-- Bulut (Android'de rclone)"
  FFMPEG="$EK/video/ffmpeg" bash "$KOK/tests/paylas_test.sh" http://127.0.0.1:18080 admin "$SIFRE2"
  KONTROL="adb shell" bash "$KOK/tests/bulut_test.sh" http://127.0.0.1:18080 admin "$SIFRE2" /data/local/tmp/sahte-bulut
  # Android'de /etc/resolv.conf yok: rclone (Go) sunucunun DNS aktarıcısıyla ad çözüp HTTPS'e ulaşabilmeli.
  L="$(adb shell "cd /data/local/tmp && HOME=/data/local/tmp SSL_CERT_DIR=/system/etc/security/cacerts $M/rclone lsf :http: --http-url https://downloads.rclone.org/v1.76.0/ 2>&1" | tr -d '\r')"
  echo "$L" | grep -q 'rclone-v1.76.0-linux-arm64.zip' && echo "  GEÇTİ: rclone Android'de DNS + HTTPS ile internete ulaştı" || { echo "$L" | tail -5; echo "KALDI: rclone internete ulaşamadı"; exit 1; }
fi
echo "-- SMS, bildirim, ekran (Telefon sekmesi)"
A="-s -u admin:$SIFRE2"
curl $A "http://127.0.0.1:18080/api/sms?sinir=5" | grep -q '"sms":\[' && echo "  GEÇTİ: SMS okundu (content query)" || { curl $A "http://127.0.0.1:18080/api/sms?sinir=5"; echo "KALDI: /api/sms"; exit 1; }
curl $A http://127.0.0.1:18080/api/bildirimler | grep -q '"hata":null' && echo "  GEÇTİ: bildirimler okundu (dumpsys)" || { curl $A http://127.0.0.1:18080/api/bildirimler; echo "KALDI: /api/bildirimler"; exit 1; }
if [ -n "$EK" ] && [ -f "$EK/scrcpy-server" ]; then
  curl $A http://127.0.0.1:18080/api/ekran | grep -q '"hazir":true' && echo "  GEÇTİ: scrcpy-server modülde" || { curl $A http://127.0.0.1:18080/api/ekran; echo "KALDI: /api/ekran"; exit 1; }
  curl $A --max-time 6 "http://127.0.0.1:18080/api/ekran/akis?boyut=640&kbps=1000&fps=15" -o /tmp/ekran.h264 || true
  if [ "$(head -c 4 /tmp/ekran.h264 | od -An -tx1 | tr -d ' \n')" = "00000001" ]; then echo "  GEÇTİ: ekran akışı H.264 ($(wc -c < /tmp/ekran.h264) bayt)"; else echo "  UYARI: emülatörde ekran akışı gelmedi (kodlayıcı olmayabilir; telefonda denendi)"; fi
fi
echo "-- Beyin (MCP sunucusu)"
adb shell "mkdir -p /data/local/tmp/beyin-test/Notlar && echo 'Istanbul notu: kirmizi elma' > /data/local/tmp/beyin-test/Notlar/deneme.md"
curl $A -X POST -H 'Content-Type: application/json' -d '{"aktif":true,"funnel":false,"kok":"/data/local/tmp/beyin-test"}' http://127.0.0.1:18080/api/beyin | grep -q '"tamam":true' && echo "  GEÇTİ: Beyin açıldı" || { echo "KALDI: /api/beyin ayar"; exit 1; }
adb shell "mkdir -p /data/local/tmp/beyin-test/P && printf '%s\\n' '---' 'tur: proje-karti' 'ad: Emulator Proje' 'durum: yayında' '---' '# Kart govdesi' > /data/local/tmp/beyin-test/P/Emu-Kart.md"
PJ="$(curl $A http://127.0.0.1:18080/api/projeler)"
grep -q '"ad":"Emulator Proje"' <<< "$PJ" && echo "  GEÇTİ: Projeler kasadaki kartı listeledi" || { echo "KALDI: /api/projeler: $PJ"; exit 1; }
curl $A "http://127.0.0.1:18080/api/projeler/not?yol=P/Emu-Kart.md" | grep -q 'Kart govdesi' && echo "  GEÇTİ: Projeler kart notunu açtı" || { echo "KALDI: /api/projeler/not"; exit 1; }
BK="$(curl $A http://127.0.0.1:18080/api/beyin/anahtar | sed -n 's/.*"anahtar":"\([^"]*\)".*/\1/p')"
[ "${#BK}" -ge 40 ] && echo "  GEÇTİ: erişim anahtarı üretildi (${#BK} karakter)" || { echo "KALDI: anahtar"; exit 1; }
adb forward tcp:18093 tcp:8090
MH=(-s -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' -H 'MCP-Protocol-Version: 2025-06-18')
[ "$(curl "${MH[@]}" -o /dev/null -w '%{http_code}' -d '{}' http://127.0.0.1:18093/mcp)" = 401 ] && echo "  GEÇTİ: anahtarsız MCP isteği reddedildi" || { echo "KALDI: anahtarsız istek"; exit 1; }
mcp() { curl "${MH[@]}" -H "Authorization: Bearer $BK" -d "$1" http://127.0.0.1:18093/mcp; }
mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"ci","version":"1"}}}' | grep -q '"protocolVersion"' && echo "  GEÇTİ: MCP initialize" || { echo "KALDI: MCP initialize"; exit 1; }
T="$(mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list"}')"
for arac in ara oku oku_coklu listele yaz duzenle ekle sil senkron_durumu; do echo "$T" | grep -q "\"name\":\"$arac\"" || { echo "$T"; echo "KALDI: araç yok: $arac"; exit 1; }; done; echo "  GEÇTİ: 9 araç listelendi"
mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"ara","arguments":{"sorgu":"KIRMIZI"}}}' | grep -q 'Notlar/deneme.md:1:' && echo "  GEÇTİ: ara" || { echo "KALDI: ara"; exit 1; }
R="$(mcp '{"jsonrpc":"2.0","id":31,"method":"tools/call","params":{"name":"ara","arguments":{"sorgu":"elma","ek_sorgular":["yokyok"],"cevre":1}}}')"
echo "$R" | grep -q "'yokyok': 0" && echo "$R" | grep -q '── Notlar/deneme.md:1-1' && echo "  GEÇTİ: çoklu ara + çevre" || { echo "$R"; echo "KALDI: çoklu ara"; exit 1; }
R="$(mcp '{"jsonrpc":"2.0","id":32,"method":"tools/call","params":{"name":"oku_coklu","arguments":{"yollar":["Notlar/deneme.md","yok.md"]}}}')"
echo "$R" | grep -q '=== Notlar/deneme.md (1 satır) ===' && echo "$R" | grep -q 'HATA: Dosya yok' && echo "  GEÇTİ: oku_coklu" || { echo "$R"; echo "KALDI: oku_coklu"; exit 1; }
mcp '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"yaz","arguments":{"yol":"Yeni/ci.md","icerik":"ci notu"}}}' | grep -q 'Olu' && [ "$(adb shell cat /data/local/tmp/beyin-test/Yeni/ci.md | tr -d '\r')" = "ci notu" ] && echo "  GEÇTİ: yaz (dosya diske yazıldı)" || { echo "KALDI: yaz"; exit 1; }
mcp '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"oku","arguments":{"yol":"../../../../data/adb/redmi-sunucu/beyin.json"}}}' | grep -q '"isError":true' && echo "  GEÇTİ: kasa dışına çıkış engellendi" || { echo "KALDI: yol kaçışı"; exit 1; }
mcp '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"sil","arguments":{"yol":"Yeni/ci.md"}}}' | grep -q '.cop/' && adb shell ls /data/local/tmp/beyin-test/.cop | grep -q 'ci.md' && echo "  GEÇTİ: sil çöpe taşıdı" || { echo "KALDI: sil"; exit 1; }
curl $A -X POST -H 'Content-Type: application/json' -d '{"aktif":false}' http://127.0.0.1:18080/api/beyin >/dev/null
[ "$(curl "${MH[@]}" -H "Authorization: Bearer $BK" -o /dev/null -w '%{http_code}' -d '{}' http://127.0.0.1:18093/mcp)" = 503 ] && echo "  GEÇTİ: kapalıyken MCP yanıt vermiyor (503)" || { echo "KALDI: kapalı Beyin"; exit 1; }
if [ -n "$EK" ] && [ -f "$EK/telegram-bot-api" ]; then
  echo "-- Telegram Bot API sunucusu"
  A="-s -u admin:$SIFRE2"
  adb shell chmod 755 $M/telegram-bot-api
  S="$(adb shell "$M/telegram-bot-api --version 2>&1" | tr -d '\r')"; echo "  $S"
  echo "$S" | grep -q 'Bot API' && echo "  GEÇTİ: telegram-bot-api Android'de çalıştı" || { echo "KALDI: telegram-bot-api"; exit 1; }
  curl $A http://127.0.0.1:18080/api/telegram | grep -q '"durum":"kapali"' && echo "  GEÇTİ: Telegram paneli (kapalı)" || { curl $A http://127.0.0.1:18080/api/telegram; echo "KALDI: /api/telegram"; exit 1; }
  # Yerel sunucu HTTP isteği karşılıyor mu (sahte kimlikle; Telegram'a giriş yapamaz ama yanıt verir)
  adb shell "mkdir -p /data/local/tmp/tgd /data/local/tmp/tgt; setsid $M/telegram-bot-api --local --api-id=1 --api-hash=0123456789abcdef0123456789abcdef --http-port=8099 --http-ip-address=127.0.0.1 --dir=/data/local/tmp/tgd --temp-dir=/data/local/tmp/tgt > /dev/null 2>&1 < /dev/null &"
  adb forward tcp:18099 tcp:8099
  for i in $(seq 1 30); do curl -s -m 5 http://127.0.0.1:18099/bot1:x/getMe | grep -q '"ok":false' && break; sleep 1; done
  Y="$(curl -s -m 5 http://127.0.0.1:18099/bot1:x/getMe)"; echo "  $Y"
  adb shell "pkill -f telegram-bot-api" || true
  echo "$Y" | grep -q '"ok":false' && echo "  GEÇTİ: yerel Bot API sunucusu istek karşıladı" || { echo "KALDI: Bot API sunucusu yanıt vermedi"; exit 1; }
  curl $A -X POST -H 'Content-Type: application/json' -d '{"aktif":true,"bot_anahtari":"yanlis"}' http://127.0.0.1:18080/api/telegram/ayar | grep -q '"hata"' && echo "  GEÇTİ: hatalı bot anahtarı reddedildi" || { echo "KALDI: ayar doğrulama"; exit 1; }
fi
echo "-- Gerçek GitHub'dan sürüm kontrolü (Android'de HTTPS)"
J="$(curl -s -u "admin:$SIFRE2" -X POST http://127.0.0.1:18080/api/guncelleme/kontrol)"; echo "  $J"
echo "$J" | grep -q '"son":"[0-9]' && echo "  GEÇTİ: GitHub'daki son sürüm okundu" || { echo "KALDI: GitHub kontrolü"; exit 1; }
echo "-- çökme simülasyonu: süreç öldürülüyor"
adb shell kill -9 "$PID"
sleep 2
for i in $(seq 1 30); do curl -s http://127.0.0.1:18080/saglik | grep -q tamam && break; sleep 1; done
YENI="$(adb shell pidof redmi-sunucu | tr -d '\r')"
[ -n "$YENI" ] && [ "$YENI" != "$PID" ] && echo "  GEÇTİ: çöken program otomatik yeniden başladı" || { echo "KALDI: yeniden başlamadı"; exit 1; }
if [ -n "$EK" ] && [ -f "$EK/tailscaled" ]; then
  sleep 8
  N="$(adb shell pidof tailscaled | tr -d '\r' | wc -w)"
  [ "$N" = "1" ] && echo "  GEÇTİ: çökmeden sonra tek tailscaled çalışıyor" || { echo "KALDI: $N tailscaled var"; exit 1; }
  for i in $(seq 1 60); do curl -s -u "admin:$SIFRE2" http://127.0.0.1:18080/api/uzak | grep -q '"giris_linki":"https://' && break; sleep 1; done
  curl -s -u "admin:$SIFRE2" http://127.0.0.1:18080/api/uzak | grep -q '"giris_linki":"https://' && echo "  GEÇTİ: yeniden başlamadan sonra giriş linki tekrar geldi" || { echo "KALDI: yeniden başlama sonrası Tailscale"; exit 1; }
fi
echo "== Emülatör testi tamam"
