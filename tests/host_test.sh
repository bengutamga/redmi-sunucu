#!/usr/bin/env bash
# PC (Linux) üzerinde tam test: sahte pil dosyalarıyla programı çalıştırır,
# API testini koşar, pil korumasını ve kapanışta şarjın geri açılmasını doğrular.
# Kullanım: host_test.sh <program> [tailscale klasörü (tailscaled + tailscale)]
set -eu  # pipefail yok: "curl | grep -q" büyük yanıtlarda SIGPIPE ile yanlış hata verir
PROG="$(readlink -f "$1")"
TS="${2:-}"; [ -n "$TS" ] && TS="$(readlink -f "$TS")"
D="$(mktemp -d)"
trap 'kill $PID 2>/dev/null || true; pkill -f "$D/ts" 2>/dev/null || true; [ -f "$D/gh/pid" ] && kill "$(cat "$D/gh/pid")" 2>/dev/null; rm -rf "$D"' EXIT
# Sahte güncelleme: modül zip'i, sahte GitHub, sahte magisk
mkdir -p "$D/zipic"; echo "id=redmi-sunucu" > "$D/zipic/module.prop"; echo "#!/system/bin/sh" > "$D/zipic/service.sh"; cp "$PROG" "$D/zipic/redmi-sunucu"
(cd "$D/zipic" && zip -qr "$D/modul.zip" .)
bash "$(dirname "$0")/sahte_github.sh" "$D/gh" 18090 http://127.0.0.1:18090 "$D/modul.zip"
cat > "$D/sahte-magisk" <<SH
#!/bin/sh
echo "\$@" > "$D/magisk.log"
[ "\$1" = "--install-module" ] && unzip -l "\$2" | grep -q module.prop
SH
chmod +x "$D/sahte-magisk"
head -c 1048576 /dev/urandom > "$D/gh/dl/kucuk.bin"
for n in 1 2 3; do head -c 20971520 /dev/urandom > "$D/gh/dl/yavas$n.bin"; done
IND="$D/dosyalar/İndirilenler"
printf '#!/bin/sh\ncat "%s/$1"\n' "$IND" > "$D/oku.sh"; printf '#!/bin/sh\ntest -f "%s/$1"\n' "$IND" > "$D/var.sh"; chmod +x "$D/oku.sh" "$D/var.sh"
ARIA=false; [ -n "$TS" ] && [ -x "$TS/aria2c" ] && ARIA=true
mkdir -p "$D/sysfs/battery" "$D/dosyalar"
echo 90 > "$D/sysfs/battery/capacity"
echo 310 > "$D/sysfs/battery/temp"
echo Charging > "$D/sysfs/battery/status"
echo 0 > "$D/sysfs/battery/input_suspend"
cat > "$D/ayar.toml" <<TOML
port = 18080
sifre = ""
dosya_klasoru = "$D/dosyalar"
gunluk_dosyasi = "$D/gunluk.txt"
[pil]
aralik_sn = 1
sysfs_kok = "$D/sysfs"
[tailscale]
aktif = $([ -n "$TS" ] && echo true || echo false)
program_klasoru = "${TS:-/yok}"
durum_klasoru = "$D/ts"
makine_adi = "redmi-sunucu-ci"
[indirme]
aktif = $ARIA
program_klasoru = "${TS:-/yok}"
durum_klasoru = "$D/ind"
rpc_portu = 16801
hiz_siniri_kb = 300
[guncelleme]
otomatik_kontrol = false
api_adresi = "http://127.0.0.1:18090"
magisk = "$D/sahte-magisk"
yeniden_baslat = ["touch", "$D/yeniden"]
gecici_klasor = "$D"
[[servis]]
ad = "deneme"
komut = "/bin/sleep"
argumanlar = ["1000"]
aktif = true
TOML
"$PROG" --ayar "$D/ayar.toml" &
PID=$!
for i in $(seq 1 50); do curl -s http://127.0.0.1:18080/saglik >/dev/null && break; sleep 0.2; done
SIFRE="$("$PROG" sifre --ayar "$D/ayar.toml" | sed -n 's/^Şifre: //p')"
[ -n "$SIFRE" ] || { echo "KALDI: şifre üretilmedi"; exit 1; }
echo "  GEÇTİ: şifre üretildi"
KASA_YEREL=1 bash "$(dirname "$0")/api_test.sh" http://127.0.0.1:18080 admin "$SIFRE"
KONTROL_MAGISK="grep -q 'install-module $D/redmi-sunucu-v9.9.9.zip' '$D/magisk.log'" KONTROL_YENIDEN="test -f '$D/yeniden'" \
  bash "$(dirname "$0")/guncelleme_test.sh" http://127.0.0.1:18080 admin "$SIFRE"
test -f "$D/redmi-sunucu-v9.9.9.zip" && { echo "KALDI: geçici zip silinmedi"; exit 1; } || echo "  GEÇTİ: geçici zip silindi"
if [ "$ARIA" = true ]; then
  RSS_KLASOR="$D/gh/dl" INDIRME_OKU="$D/oku.sh" DOSYA_VAR="$D/var.sh" KUCUK_SHA="$(sha256sum "$D/gh/dl/kucuk.bin" | cut -d' ' -f1)" \
    bash "$(dirname "$0")/indirme_test.sh" http://127.0.0.1:18080 admin "$SIFRE" http://127.0.0.1:18090
  echo "-- yeniden başlatınca yarım indirme kaldığı yerden sürmeli"
  curl -s -u "admin:$SIFRE" -H 'Content-Type: application/json' -d '{"link":"http://127.0.0.1:18090/dl/yavas3.bin"}' http://127.0.0.1:18080/api/indirmeler/ekle >/dev/null
  sleep 4
  kill -TERM $PID; wait $PID || true
  "$PROG" --ayar "$D/ayar.toml" & PID=$!
  for i in $(seq 1 50); do curl -s http://127.0.0.1:18080/saglik >/dev/null && break; sleep 0.2; done
  for i in $(seq 1 20); do curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/indirmeler | grep -q '"ad":"yavas3.bin"' && break; sleep 1; done
  L="$(curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/indirmeler)"
  echo "$L" | python3 -c "import json,sys; g=[x for x in json.load(sys.stdin)['liste'] if x['ad']=='yavas3.bin']; sys.exit(0 if g and g[0]['durum'] in ('aktif','sirada') and g[0]['inen']>0 else 1)" \
    && echo "  GEÇTİ: yeniden başlatmadan sonra indirme kaldığı yerden sürüyor" || { echo "$L"; echo "KALDI: indirme oturumu geri gelmedi"; exit 1; }
  G="$(echo "$L" | python3 -c "import json,sys; print([x for x in json.load(sys.stdin)['liste'] if x['ad']=='yavas3.bin'][0]['gid'])")"
  curl -s -u "admin:$SIFRE" -H 'Content-Type: application/json' -d "{\"gid\":\"$G\"}" http://127.0.0.1:18080/api/indirmeler/iptal >/dev/null
fi
if [ -n "$TS" ] && [ -x "$TS/7zz" ]; then
  FFMPEG="$TS/video/ffmpeg" bash "$(dirname "$0")/islem_test.sh" http://127.0.0.1:18080 admin "$SIFRE"
fi
if [ -n "$TS" ] && [ -x "$TS/rclone" ]; then
  bash "$(dirname "$0")/bulut_test.sh" http://127.0.0.1:18080 admin "$SIFRE" "$D/sahte-bulut"
fi
FFMPEG="${TS:+$TS/video/ffmpeg}" bash "$(dirname "$0")/paylas_test.sh" http://127.0.0.1:18080 admin "$SIFRE"
echo "-- bozuk indirme reddedilmeli"
rm -f "$D/magisk.log"; echo bozuk > "$D/gh/dl/redmi-sunucu-v9.9.9.zip"
curl -s -u "admin:$SIFRE" -X POST http://127.0.0.1:18080/api/guncelleme/kur >/dev/null
for i in $(seq 1 30); do curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/guncelleme | grep -q '"asama":"hata"' && break; sleep 1; done
G="$(curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/guncelleme)"
echo "$G" | grep -q '"asama":"hata"' && [ ! -f "$D/magisk.log" ] && echo "  GEÇTİ: bozuk dosya kurulmadı ($(echo "$G" | grep -o '"mesaj":"[^"]*"'))" || { echo "$G"; echo "KALDI: bozuk dosya"; exit 1; }
sleep 2
[ "$(cat "$D/sysfs/battery/input_suspend")" = "1" ] && echo "  GEÇTİ: %90'da şarj kesildi" || { echo "KALDI: şarj kesilmedi"; exit 1; }
curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/durum | grep -q '"calisiyor":true' && echo "  GEÇTİ: servis çalışıyor" || { echo "KALDI: servis çalışmıyor"; exit 1; }
echo 35 > "$D/sysfs/battery/capacity"; sleep 2
[ "$(cat "$D/sysfs/battery/input_suspend")" = "0" ] && echo "  GEÇTİ: %35'te şarj açıldı" || { echo "KALDI: şarj açılmadı"; exit 1; }
echo 85 > "$D/sysfs/battery/capacity"; sleep 2
[ "$(cat "$D/sysfs/battery/input_suspend")" = "1" ] || { echo "KALDI: ikinci kesme"; exit 1; }
if [ -n "$TS" ]; then
  echo "== Tailscale"
  for i in $(seq 1 60); do curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/uzak | grep -q '"giris_linki":"https://login.tailscale.com/' && break; sleep 1; done
  U="$(curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/uzak)"; echo "  $U"
  echo "$U" | grep -q '"durum":"giris_gerekli"' && echo "$U" | grep -q '"giris_linki":"https://login.tailscale.com/' && echo "  GEÇTİ: Tailscale başladı, giriş linki alındı" || { tail -20 "$D/ts/tailscaled.txt"; echo "KALDI: Tailscale giriş linki yok"; exit 1; }
  RAPOR="$(curl -s -u "admin:$SIFRE" http://127.0.0.1:18080/api/hata-raporu)"
  grep -q "Uzaktan erişim: aktif true" <<< "$RAPOR" && echo "  GEÇTİ: hata raporunda Tailscale" || { echo "KALDI: raporda Tailscale yok"; exit 1; }
  grep -q "login.tailscale.com" <<< "$RAPOR" && { echo "KALDI: giriş linki rapora sızdı"; exit 1; } || echo "  GEÇTİ: giriş linki raporda yok"
  echo "-- çökme: program kill -9, yeniden açılınca tek tailscaled kalmalı"
  kill -9 $PID; wait $PID 2>/dev/null || true
  "$PROG" --ayar "$D/ayar.toml" & PID=$!
  for i in $(seq 1 50); do curl -s http://127.0.0.1:18080/saglik >/dev/null && break; sleep 0.2; done
  sleep 6
  N="$(pgrep -f -- "--statedir=$D/ts" | wc -l)"
  [ "$N" = "1" ] && echo "  GEÇTİ: eski tailscaled kapatıldı, tek kopya çalışıyor" || { pgrep -af tailscaled; echo "KALDI: $N tailscaled var"; exit 1; }
  # Yeniden başlatma sonrası pil kesik durumda olmalı (tekrar %85)
  sleep 2
fi
kill -TERM $PID; wait $PID || true
[ "$(cat "$D/sysfs/battery/input_suspend")" = "0" ] && echo "  GEÇTİ: kapanışta şarj geri açıldı" || { echo "KALDI: kapanışta şarj açılmadı"; exit 1; }
if [ -n "$TS" ]; then
  sleep 1
  pgrep -f -- "--statedir=$D/ts" >/dev/null && { echo "KALDI: tailscaled kapanışta durmadı"; exit 1; } || echo "  GEÇTİ: tailscaled kapanışta durdu"
fi
if [ "$ARIA" = true ]; then
  pgrep -f -- "--rpc-listen-port=16801" >/dev/null && { echo "KALDI: aria2 kapanışta durmadı"; exit 1; } || echo "  GEÇTİ: aria2 kapanışta durdu"
fi
pgrep -f "sleep 1000" >/dev/null && { echo "KALDI: servis kapanışta öldürülmedi"; exit 1; } || echo "  GEÇTİ: servis kapanışta durdu"
echo "== PC testi tamam"
