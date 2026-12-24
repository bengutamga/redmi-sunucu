#!/usr/bin/env bash
# Telegram botunun akışını sahte bir Bot API sunucusuyla dener (Linux'ta, gerçek Telegram'a bağlanmadan).
# Kullanım: telegram_test.sh <redmi-sunucu programı> <ek klasörü: aria2c ve video/>
set -euo pipefail
PROG="$(readlink -f "$1")"; EK="$(readlink -f "$2")"
KOK="${KOK:-$(cd "$(dirname "$0")/.." && pwd)}"
T="$(mktemp -d)"
P="$T/prog"; mkdir -p "$P" "$T/veri" "$T/www"
ln -s "$EK/aria2c" "$P/aria2c"; ln -s "$EK/video" "$P/video"
printf '#!/bin/sh\nexec python3 "%s/tests/sahte_telegram.py" "$@"\n' "$KOK" > "$P/telegram-bot-api"
chmod +x "$P/telegram-bot-api" "$EK/aria2c" "$EK/video/ld-musl" "$EK/video/qjs" "$EK/video/ffmpeg" "$EK/video/python/bin/python" "$EK/video/yt-dlp" 2>/dev/null || true
cat > "$T/veri/ayar.toml" <<EOF
port = 18080
kullanici = "admin"
sifre = "deneme123"
dosya_klasoru = "$T/Sunucu"
gunluk_dosyasi = "$T/veri/gunluk.txt"
[pil]
aktif = false
[tailscale]
aktif = false
[guncelleme]
otomatik_kontrol = false
[indirme]
program_klasoru = "$P"
durum_klasoru = "$T/veri/indirme"
EOF
A="-s -u admin:deneme123"
API=http://127.0.0.1:18080
TG=http://127.0.0.1:8081
# Arkada kalan süreçler (yt-dlp, aria2, ffmpeg) adımı açık tutmasın: test klasöründen çalışan her şeyi durdur.
temizle() { kill $(jobs -p) 2>/dev/null || true; pkill -9 -f "$T" 2>/dev/null || true; }
trap temizle EXIT
kaldi() { echo "KALDI: $1"; tail -30 "$T/veri/gunluk.txt" || true; exit 1; }
kayit() { curl -s $TG/_kayit; }
ekle() { curl -s -X POST -H 'Content-Type: application/json' -d "$1" $TG/_ekle >/dev/null; }
# kayitta koşul sağlanana kadar bekle: bekle <saniye> <python ifadesi (k: çağrı listesi)>
bekle() {
  local sure="$1" ifade="$2"
  for _ in $(seq 1 "$sure"); do
    kayit | python3 -c "import json,sys; k=json.load(sys.stdin); sys.exit(0 if ($ifade) else 1)" 2>/dev/null && return 0
    sleep 1
  done
  return 1
}

# Bulut çıkışı (logOut) için ikinci sahte sunucu
python3 "$KOK/tests/sahte_telegram.py" --http-port=18081 &
export RS_TELEGRAM_BULUT=http://127.0.0.1:18081
# Parça boyutu 3 MB: 2 MB'lık zip tek parça, 7 MB'lık dosya 3 parça gider.
export RS_TG_PARCA=3000000

# Test dosyaları: zip, mp4 ve içinde video olan bir sayfa
head -c 2097152 /dev/urandom > "$T/www/deneme.zip"
head -c 7340032 /dev/urandom > "$T/www/buyuk.bin"
"$EK/video/ffmpeg" -loglevel error -f lavfi -i testsrc=duration=3:size=320x240:rate=25 -f lavfi -i sine=duration=3 -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest "$T/www/klip.mp4"
echo '<html><head><title>Deneme sayfasi</title></head><body><video src="klip.mp4" controls></video></body></html>' > "$T/www/sayfa.html"
# İki kaliteli HLS akışı (240p ve 180p): kalite düğmeleri çıkmalı
mkdir -p "$T/www/hls"
"$EK/video/ffmpeg" -loglevel error -f lavfi -i testsrc=duration=3:size=320x240:rate=25 -f lavfi -i sine=duration=3   -filter_complex "[0:v]split=2[a][b];[b]scale=240:180[b2]" -map "[a]" -map 1:a -map "[b2]" -map 1:a   -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest -f hls -hls_time 1 -hls_playlist_type vod   -var_stream_map "v:0,a:0 v:1,a:1" -master_pl_name ana.m3u8 "$T/www/hls/akis_%v.m3u8"
"$EK/video/ffmpeg" -loglevel error -f lavfi -i testsrc=size=320x240 -frames:v 1 "$T/www/resim.jpg"
(cd "$T/www" && exec python3 -m http.server 8765 --bind 127.0.0.1 >/dev/null 2>&1) &

"$PROG" --ayar "$T/veri/ayar.toml" > "$T/cikti.txt" 2>&1 &
for _ in $(seq 1 30); do curl -s $API/saglik | grep -q tamam && break; sleep 1; done
curl -s $API/saglik | grep -q tamam || { cat "$T/cikti.txt"; kaldi "sunucu açılmadı"; }

echo "-- Kurulum"
curl $A $API/api/telegram | grep -q '"durum":"kapali"' && echo "  GEÇTİ: başta kapalı" || kaldi "başlangıç durumu"
curl $A -X POST -H 'Content-Type: application/json' -d '{"aktif":true,"bot_anahtari":"123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw1","api_id":"12345","api_hash":"0123456789abcdef0123456789abcdef"}' $API/api/telegram/ayar | grep -q tamam || kaldi "ayar kaydı"
for _ in $(seq 1 30); do curl $A $API/api/telegram | grep -q '"durum":"bagli"' && break; sleep 1; done
curl $A $API/api/telegram | grep -q '"durum":"bagli"' && echo "  GEÇTİ: bot bağlandı" || { curl $A $API/api/telegram; kaldi "bağlanmadı"; }
curl -s http://127.0.0.1:18081/_kayit | grep -q '"logOut"' && echo "  GEÇTİ: buluttan çıkış yapıldı" || kaldi "logOut yok"
curl $A $API/api/telegram | grep -q 'AAHdq' && kaldi "gizli anahtar panelde göründü" || echo "  GEÇTİ: anahtar panelde gizli"

echo "-- Sahip ve gruplar"
ekle '{"message":{"message_id":1,"from":{"id":111,"first_name":"Mehmet","username":"mehmet"},"chat":{"id":111,"type":"private"},"text":"/start"}}'
bekle 10 "any(c['yontem']=='sendMessage' and c['govde'].get('chat_id')==111 and 'sahibisin' in c['govde'].get('text','') for c in k)" && echo "  GEÇTİ: ilk yazan sahip oldu" || kaldi "sahip kaydı"
ekle '{"message":{"message_id":2,"from":{"id":999,"first_name":"Yabanci"},"chat":{"id":999,"type":"private"},"text":"/start"}}'
sleep 2
bekle 1 "not any(c['govde'].get('chat_id')==999 for c in k)" && echo "  GEÇTİ: yabancıya yanıt yok" || kaldi "yabancıya yanıt verdi"
ekle '{"my_chat_member":{"chat":{"id":-200,"title":"Baska","type":"supergroup"},"from":{"id":999},"new_chat_member":{"status":"member"}}}'
bekle 10 "any(c['yontem']=='leaveChat' and c['govde'].get('chat_id')==-200 for c in k)" && echo "  GEÇTİ: yabancının eklediği gruptan çıktı" || kaldi "yabancı grup"
ekle '{"my_chat_member":{"chat":{"id":-100,"title":"Deneme Grubu","type":"supergroup"},"from":{"id":111},"new_chat_member":{"status":"member"}}}'
for _ in $(seq 1 10); do curl $A $API/api/telegram | grep -q 'Deneme Grubu' && break; sleep 1; done
curl $A $API/api/telegram | grep -q 'Deneme Grubu' && echo "  GEÇTİ: grup kaydedildi" || kaldi "grup kaydı"

echo "-- Doğrudan dosya linki → gruba belge"
ekle '{"message":{"message_id":10,"from":{"id":111},"chat":{"id":-100,"type":"supergroup","title":"Deneme Grubu"},"text":"şunu al http://127.0.0.1:8765/deneme.zip"}}'
bekle 60 "any(c['yontem']=='sendDocument' and c['govde'].get('chat_id')==-100 and c.get('document_boyut')==2097152 for c in k)" && echo "  GEÇTİ: zip gruba yüklendi (2 MB)" || { kayit; kaldi "zip yüklenmedi"; }
sleep 2
[ ! -e "$T/Sunucu/İndirilenler/deneme.zip" ] && echo "  GEÇTİ: telefondaki kopya silindi" || kaldi "zip silinmedi"
curl $A $API/api/telegram | grep -q '"durum":"bitti"' && echo "  GEÇTİ: iş bitti olarak görünüyor" || kaldi "iş durumu"

echo "-- Büyük dosya → parça parça"
ekle '{"message":{"message_id":12,"from":{"id":111},"chat":{"id":-100,"type":"supergroup","title":"Deneme Grubu"},"text":"http://127.0.0.1:8765/buyuk.bin"}}'
bekle 60 "sum(1 for c in k if c['yontem']=='sendDocument' and '/buyuk.bin.0' in c['govde'].get('document','')) >= 3" && echo "  GEÇTİ: 3 parça gönderildi" || { kayit; kaldi "parçalar gönderilmedi"; }
PARCA_OK="$(kayit | python3 -c "
import json,sys,hashlib
k=[c for c in json.load(sys.stdin) if c['yontem']=='sendDocument' and '/buyuk.bin.0' in c['govde'].get('document','')]
adlar=[c['govde']['document'].rsplit('/',1)[1] for c in k]
boy=[c['document_boyut'] for c in k]
veri=b''.join(bytes.fromhex(c['document_icerik']) for c in k)
asil=open(sys.argv[1],'rb').read()
print(adlar==['buyuk.bin.001','buyuk.bin.002','buyuk.bin.003'] and boy==[3000000,3000000,1340032] and veri==asil and all('Parça' in c['govde'].get('caption','') for c in k))
" "$T/www/buyuk.bin")"
[ "$PARCA_OK" = True ] && echo "  GEÇTİ: parça adları, boyutları ve birleşik içerik doğru" || { kayit | python3 -c "import json,sys; [print(c['govde'].get('document'), c.get('document_boyut')) for c in json.load(sys.stdin) if c['yontem']=='sendDocument']"; kaldi "parçalar hatalı"; }
sleep 2
[ ! -e "$T/Sunucu/İndirilenler/buyuk.bin" ] && echo "  GEÇTİ: asıl dosya yüklendikten sonra silindi" || kaldi "büyük dosya kaldı"
[ -z "$(find "$T/veri/telegram/parca" -type f 2>/dev/null)" ] && echo "  GEÇTİ: parça kalmadı" || kaldi "parça dosyası kaldı"

echo "-- Büyük video → oynatılabilir bölümler (ses AC-3 → AAC)"
mkdir -p "$T/Sunucu/Belgeler"
"$EK/video/ffmpeg" -loglevel error -f lavfi -i testsrc2=duration=20:size=640x360:rate=25 -f lavfi -i sine=duration=20 -c:v libx264 -g 25 -b:v 4M -pix_fmt yuv420p -c:a ac3 -shortest "$T/Sunucu/Belgeler/uzun film.mkv"
curl $A -X POST -H 'Content-Type: application/json' -d '{"yol":"Belgeler/uzun film.mkv","sohbet":-100}' $API/api/telegram/gonder | grep -q '"id"' || kaldi "video gönderme isteği"
bekle 120 "any(c['yontem']=='sendVideo' and 'uzun%20film' in c['govde'].get('video','') and c['govde']['caption'].split()[-1].split('/')[0]==c['govde']['caption'].split()[-1].split('/')[1] for c in k)" && echo "  GEÇTİ: son bölüm gönderildi" || { kayit; kaldi "video bölümleri gönderilmedi"; }
kayit | python3 -c "
import json,sys
v=[c for c in json.load(sys.stdin) if 'uzun%20film' in c['govde'].get('video','')]
for c in v: print('  ', c['govde']['video'].rsplit('/',1)[1], c['video_boyut'], c['govde'].get('duration'), c['govde']['caption'].replace(chr(10),' | '))
n=len(v)
assert n>=3, 'bölüm sayısı az'
assert all(c['yontem']=='sendVideo' and c['video_var'] and 0<c['video_boyut']<=3000000 for c in v), 'bölüm boyutu'
assert [c['govde']['caption'].split()[-1] for c in v]==[f'{i}/{n}' for i in range(1,n+1)], 'sıra'
assert abs(sum(c['govde']['duration'] for c in v)-20)<=n, 'toplam süre'
" && echo "  GEÇTİ: bölümlerin boyutu, sırası ve toplam süresi doğru" || kaldi "bölümler hatalı"
bekle 1 "not any(c['yontem']=='sendDocument' and 'uzun%20film' in c['govde'].get('document','') for c in k)" && echo "  GEÇTİ: .001 parçası gönderilmedi" || kaldi "belge gönderildi"
sleep 2
[ -z "$(find "$T/veri/telegram/parca" -mindepth 1 2>/dev/null)" ] && echo "  GEÇTİ: bölüm kalmadı" || kaldi "bölüm dosyası kaldı"
[ -f "$T/Sunucu/Belgeler/uzun film.mkv" ] && echo "  GEÇTİ: panelden gönderilen asıl video yerinde" || kaldi "asıl video silindi"

echo "-- Doğrudan resim linki → gruba fotoğraf"
ekle '{"message":{"message_id":14,"from":{"id":111},"chat":{"id":-100,"type":"supergroup","title":"Deneme Grubu"},"text":"http://127.0.0.1:8765/resim.jpg"}}'
bekle 60 "any(c['yontem']=='sendPhoto' and c['govde'].get('chat_id')==-100 and c.get('photo_var') for c in k)" && echo "  GEÇTİ: resim fotoğraf olarak yüklendi" || { kayit; kaldi "fotoğraf yüklenmedi"; }

echo "-- İki kaliteli akış → kalite düğmeleri → gruba video"
ekle '{"message":{"message_id":11,"from":{"id":111},"chat":{"id":-100,"type":"supergroup","title":"Deneme Grubu"},"text":"http://127.0.0.1:8765/hls/ana.m3u8"}}'
bekle 90 "any(c['yontem']=='editMessageText' and 's|' in json.dumps(c['govde'].get('reply_markup',{})) for c in k)" && echo "  GEÇTİ: kalite düğmeleri geldi" || { kayit; kaldi "kalite düğmeleri"; }
CB="$(kayit | python3 -c "
import json,sys
for c in json.load(sys.stdin):
    if c['yontem']=='editMessageText':
        for satir in c['govde'].get('reply_markup',{}).get('inline_keyboard',[]):
            for d in satir:
                if d['callback_data'].startswith('s|'): print(d['callback_data']); sys.exit()
")"
echo "  düğme: $CB"
ekle "{\"callback_query\":{\"id\":\"c9\",\"from\":{\"id\":999},\"data\":\"$CB\"}}"
bekle 10 "any(c['yontem']=='answerCallbackQuery' and c['govde'].get('callback_query_id')=='c9' and 'sahibi' in c['govde'].get('text','') for c in k)" && echo "  GEÇTİ: yabancının düğmesi reddedildi" || kaldi "yabancı düğme"
ekle "{\"callback_query\":{\"id\":\"c1\",\"from\":{\"id\":111},\"data\":\"$CB\"}}"
bekle 120 "any(c['yontem']=='sendVideo' and c.get('video_var') for c in k)" && echo "  GEÇTİ: video gruba yüklendi" || { kayit; kaldi "video yüklenmedi"; }
sleep 2
ls "$T/Sunucu/İndirilenler/" | grep -q '\.mp4$' && kaldi "video telefonda kaldı" || echo "  GEÇTİ: video telefondan silindi"
ls -a "$T/Sunucu/İndirilenler/" | grep -q '^\.gecici-' && kaldi "geçici iş klasörü kaldı" || echo "  GEÇTİ: geçici iş klasörü silindi"
curl $A $API/api/video | grep -q '"durum":"aktif"' && kaldi "video panel listesinde kaldı" || echo "  GEÇTİ: video listesi temiz"

echo "-- Tek videolu sayfa → sormadan gruba video"
ONCE="$(kayit | python3 -c "import json,sys; print(sum(1 for c in json.load(sys.stdin) if c['yontem']=='sendVideo' and c.get('video_var')))")"
ekle '{"message":{"message_id":13,"from":{"id":111},"chat":{"id":-100,"type":"supergroup","title":"Deneme Grubu"},"text":"http://127.0.0.1:8765/sayfa.html"}}'
bekle 120 "sum(1 for c in k if c['yontem']=='sendVideo' and c.get('video_var')) > $ONCE" && echo "  GEÇTİ: video sormadan yüklendi" || { kayit; kaldi "tek videolu sayfa"; }
kayit | python3 -c "
import json,sys
v=[c for c in json.load(sys.stdin) if c['yontem']=='sendVideo'][-1]
g=v['govde']; print('  sendVideo:', {k: g.get(k) for k in ('width','height','duration','supports_streaming','caption')}, 'küçük resim:', v.get('thumbnail_var'))
assert g.get('width')==320 and g.get('height')==240 and g.get('duration')==3, 'video bilgisi eksik'
assert v.get('thumbnail_var'), 'küçük resim yok'
" && echo "  GEÇTİ: video boyutu, süresi ve küçük resmi gönderildi" || kaldi "video bilgileri"
DUGME="$(kayit | python3 -c "
import json,sys
k=json.load(sys.stdin)
print(sum(1 for c in k if c['yontem']=='editMessageText' and 'Deneme sayfasi' in c['govde'].get('text','') and 's|' in json.dumps(c['govde'].get('reply_markup',{}))))
")"
[ "$DUGME" = 0 ] && echo "  GEÇTİ: kalite sorulmadı" || kaldi "tek videoda kalite soruldu"

echo "-- Çerez dosyası (cookies.txt) özelden"
printf '# Netscape HTTP Cookie File
.instagram.com	TRUE	/	TRUE	1900000000	sessionid	deneme
' > "$T/cookies.txt"
ekle "{\"message\":{\"message_id\":30,\"from\":{\"id\":111},\"chat\":{\"id\":111,\"type\":\"private\"},\"document\":{\"file_id\":\"$T/cookies.txt\",\"file_name\":\"cookies.txt\"}}}"
bekle 20 "any(c['yontem']=='sendMessage' and 'Çerezler kaydedildi' in c['govde'].get('text','') for c in k)" && echo "  GEÇTİ: çerezler kaydedildi" || { kayit; kaldi "çerez kaydı"; }
grep -q sessionid "$T/veri/video/cerezler.txt" && echo "  GEÇTİ: çerez dosyası yerinde" || kaldi "çerez dosyası yok"
bekle 5 "any(c['yontem']=='deleteMessage' and c['govde'].get('message_id')==30 for c in k)" && echo "  GEÇTİ: çerez mesajı silindi" || kaldi "çerez mesajı silinmedi"
ekle '{"message":{"message_id":31,"from":{"id":111},"chat":{"id":111,"type":"private"},"text":"/cerezsil"}}'
bekle 10 "any(c['yontem']=='sendMessage' and 'silindi' in c['govde'].get('text','') for c in k)" && [ ! -e "$T/veri/video/cerezler.txt" ] && echo "  GEÇTİ: /cerezsil" || kaldi "/cerezsil"

echo "-- Panelden gönderme"
F="$T/gonder.txt"; echo "panelden merhaba" > "$F"
curl $A -F "dosya=@$F;filename=panel-deneme.txt" "$API/api/telegram/yukle?sohbet=-100" | grep -q '"isler"' || kaldi "panel yükleme isteği"
bekle 20 "any(c['yontem']=='sendDocument' and c['govde'].get('document','').endswith('panel-deneme.txt') and c.get('document_var') for c in k)" && echo "  GEÇTİ: bilgisayardan seçilen dosya gruba gitti" || { kayit; kaldi "panel yükleme"; }
sleep 1
[ -z "$(find "$T/veri/telegram/gonderilecek" -mindepth 1)" ] && echo "  GEÇTİ: geçici kopya silindi" || kaldi "geçici kopya kaldı"
mkdir -p "$T/Sunucu/Belgeler"; echo "telefondaki dosya" > "$T/Sunucu/Belgeler/not.txt"
curl $A -X POST -H 'Content-Type: application/json' -d '{"yol":"Belgeler/not.txt","sohbet":-100}' $API/api/telegram/gonder | grep -q '"id"' || kaldi "gonder isteği"
bekle 20 "any(c['yontem']=='sendDocument' and c['govde'].get('document','').endswith('not.txt') for c in k)" && echo "  GEÇTİ: telefondaki dosya gruba gitti" || kaldi "telefondaki dosya"
[ -f "$T/Sunucu/Belgeler/not.txt" ] && echo "  GEÇTİ: telefondaki dosya yerinde kaldı" || kaldi "telefondaki dosya silindi"
curl $A -X POST -H 'Content-Type: application/json' -d '{"yol":"Belgeler/not.txt","sohbet":-555}' $API/api/telegram/gonder | grep -q 'hata' && echo "  GEÇTİ: listede olmayan gruba gönderilmedi" || kaldi "bilinmeyen grup"

echo "-- Komutlar ve yabancı mesajı"
ekle '{"message":{"message_id":20,"from":{"id":111},"chat":{"id":-100,"type":"supergroup","title":"Deneme Grubu"},"text":"/durum@deneme_bot"}}'
bekle 10 "any(c['yontem']=='sendMessage' and 'Redmi Sunucu' in c['govde'].get('text','') and c['govde'].get('chat_id')==-100 for c in k)" && echo "  GEÇTİ: /durum yanıtlandı" || kaldi "/durum"
ONCE="$(curl $A $API/api/telegram | python3 -c 'import json,sys; print(len(json.load(sys.stdin)["isler"]))')"
ekle '{"message":{"message_id":21,"from":{"id":999},"chat":{"id":-100,"type":"supergroup","title":"Deneme Grubu"},"text":"http://127.0.0.1:8765/deneme.zip"}}'
sleep 3
SONRA="$(curl $A $API/api/telegram | python3 -c 'import json,sys; print(len(json.load(sys.stdin)["isler"]))')"
[ "$ONCE" = "$SONRA" ] && echo "  GEÇTİ: gruptaki başkasının linki işlenmedi" || kaldi "yabancı link işlendi"

echo "-- Kapatma"
curl $A -X POST -H 'Content-Type: application/json' -d '{"aktif":false}' $API/api/telegram/ayar | grep -q tamam || kaldi "kapatma"
for _ in $(seq 1 10); do curl $A $API/api/telegram | grep -q '"durum":"kapali"' && break; sleep 1; done
curl $A $API/api/telegram | grep -q '"durum":"kapali"' && echo "  GEÇTİ: bot kapatıldı" || kaldi "kapanmadı"
sleep 1
pgrep -f "sahte_telegram.py --local" >/dev/null && kaldi "sunucu süreci kapanmadı" || echo "  GEÇTİ: bot sunucusu süreci durdu"
echo "TELEGRAM TESTİ TAMAM"
