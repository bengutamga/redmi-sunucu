#!/usr/bin/env bash
# Panel API uçtan uca testi. Kullanım: api_test.sh http://127.0.0.1:8080 kullanici sifre
set -eu  # pipefail yok: "curl | grep -q" büyük yanıtlarda SIGPIPE ile yanlış hata verir
BASE="$1"; KUL="$2"; SIF="$3"
GECICI="$(mktemp -d)"
trap 'rm -rf "$GECICI"' EXIT
GECTI=0; KALDI=0
ok()   { echo "  GEÇTİ: $1"; GECTI=$((GECTI+1)); }
fail() { echo "  KALDI: $1"; KALDI=$((KALDI+1)); }
kod()  { curl -s -o /dev/null -w '%{http_code}' "$@"; }
A=(-u "$KUL:$SIF")

echo "== API testi: $BASE"
[ "$(curl -s "$BASE/saglik")" = "tamam" ] && ok "sağlık ucu" || fail "sağlık ucu"
[ "$(kod "$BASE/")" = "401" ] && ok "girişsiz 401" || fail "girişsiz 401"
[ "$(kod -u "$KUL:yanlis" "$BASE/api/durum")" = "401" ] && ok "yanlış şifre 401" || fail "yanlış şifre 401"
# Not: "curl | grep -q" pipefail ile büyük yanıtlarda SIGPIPE verir; önce değişkene al.
PANEL="$(curl -s "${A[@]}" "$BASE/")"
grep -q "Redmi Sunucu" <<< "$PANEL" && ok "panel sayfası" || fail "panel sayfası"
curl -s "${A[@]}" "$BASE/api/durum" | grep -q '"surum"' && ok "durum JSON" || fail "durum JSON"

echo "-- Başka siteden istek (CSRF)"
HOSTPORT="${BASE#*://}"; HOSTPORT="${HOSTPORT%%/*}"
[ "$(kod "${A[@]}" -X POST -H 'Origin: https://kotu.example' "$BASE/api/telegram/sahip-sifirla")" = "403" ] && ok "yabancı Origin 403" || fail "yabancı Origin 403"
[ "$(kod "${A[@]}" -X POST -H 'Referer: https://kotu.example/x' "$BASE/api/video/temizle")" = "403" ] && ok "yabancı Referer 403" || fail "yabancı Referer 403"
[ "$(kod "${A[@]}" -H 'Origin: https://kotu.example' -F "dosya=@/dev/null;filename=x.txt" "$BASE/api/yukle?yol=")" = "403" ] && ok "yabancı siteden yükleme 403" || fail "yabancı siteden yükleme 403"
[ "$(kod "${A[@]}" -X POST -H "Origin: http://$HOSTPORT" "$BASE/api/video/temizle")" = "200" ] && ok "panelin kendi Origin'i 200" || fail "panelin kendi Origin'i 200"
[ "$(kod "${A[@]}" -H 'Origin: https://kotu.example' "$BASE/api/durum")" = "200" ] && ok "okuma (GET) etkilenmez" || fail "okuma (GET) etkilenmez"

head -c 3145728 /dev/urandom > "$GECICI/buyuk.bin"
[ "$(kod "${A[@]}" -F "dosya=@$GECICI/buyuk.bin" "$BASE/api/yukle?yol=")" = "200" ] && ok "3 MB yükleme" || fail "3 MB yükleme"
curl -s "${A[@]}" "$BASE/api/dosyalar?yol=" | grep -q '"buyuk.bin"' && ok "listede görünüyor" || fail "listede görünüyor"
curl -s "${A[@]}" -o "$GECICI/geri.bin" "$BASE/api/indir?yol=buyuk.bin"
cmp -s "$GECICI/buyuk.bin" "$GECICI/geri.bin" && ok "indirilen dosya aynı" || fail "indirilen dosya aynı"

echo "-- HTTP Range (video oynatma ve sarma için)"
basl() { curl -s -D - -o /dev/null "$@" | tr -d '\r'; }
[ "$(kod "${A[@]}" -H 'Range: bytes=0-99' "$BASE/api/indir?yol=buyuk.bin")" = "206" ] && ok "Range 206" || fail "Range 206"
cmp -s <(curl -s "${A[@]}" -H 'Range: bytes=0-99' "$BASE/api/indir?yol=buyuk.bin") <(head -c 100 "$GECICI/buyuk.bin") && ok "ilk 100 bayt doğru" || fail "ilk 100 bayt"
cmp -s <(curl -s "${A[@]}" -H 'Range: bytes=1048576-' "$BASE/api/indir?yol=buyuk.bin") <(tail -c +1048577 "$GECICI/buyuk.bin") && ok "ortadan sona doğru" || fail "ortadan sona"
cmp -s <(curl -s "${A[@]}" -H 'Range: bytes=-100' "$BASE/api/indir?yol=buyuk.bin") <(tail -c 100 "$GECICI/buyuk.bin") && ok "son 100 bayt doğru" || fail "son 100 bayt"
basl "${A[@]}" -H 'Range: bytes=1048576-' "$BASE/api/indir?yol=buyuk.bin" | grep -qi '^content-range: bytes 1048576-3145727/3145728$' && ok "Content-Range başlığı" || fail "Content-Range başlığı"
[ "$(kod "${A[@]}" -H 'Range: bytes=99999999-' "$BASE/api/indir?yol=buyuk.bin")" = "416" ] && ok "dosya dışı aralık 416" || fail "416"
head -c 2000 /dev/urandom > "$GECICI/film.mp4"
kod "${A[@]}" -F "dosya=@$GECICI/film.mp4" "$BASE/api/yukle?yol=" >/dev/null
H="$(basl "${A[@]}" "$BASE/api/indir?gor=1&yol=film.mp4")"
grep -qi '^content-type: video/mp4' <<< "$H" && grep -qi '^accept-ranges: bytes' <<< "$H" && grep -qi '^content-disposition: inline' <<< "$H" && ok "oynatma başlıkları (video/mp4, inline)" || fail "oynatma başlıkları"
basl "${A[@]}" "$BASE/api/indir?yol=film.mp4" | grep -qi '^content-disposition: attachment' && ok "normal indirme attachment" || fail "attachment"
echo "<script>alert(1)</script>" > "$GECICI/x.html"
kod "${A[@]}" -F "dosya=@$GECICI/x.html" "$BASE/api/yukle?yol=" >/dev/null
basl "${A[@]}" "$BASE/api/indir?gor=1&yol=x.html" | grep -qi '^content-type: application/octet-stream' && ok "html dosyası sayfa olarak açılmıyor" || fail "html güvenliği"
kod "${A[@]}" -H 'Content-Type: application/json' -d '{"yol":"film.mp4"}' "$BASE/api/sil" >/dev/null
kod "${A[@]}" -H 'Content-Type: application/json' -d '{"yol":"x.html"}' "$BASE/api/sil" >/dev/null

echo "merhaba" > "$GECICI/ğüş dosya.txt"
[ "$(kod "${A[@]}" -F "dosya=@$GECICI/ğüş dosya.txt" "$BASE/api/yukle?yol=")" = "200" ] && ok "Türkçe adlı yükleme" || fail "Türkçe adlı yükleme"
[ "$(curl -s "${A[@]}" "$BASE/api/indir?yol=%C4%9F%C3%BC%C5%9F%20dosya.txt")" = "merhaba" ] && ok "Türkçe adlı indirme" || fail "Türkçe adlı indirme"

[ "$(kod "${A[@]}" -H 'Content-Type: application/json' -d '{"yol":"","ad":"klasor1"}' "$BASE/api/klasor")" = "200" ] && ok "klasör oluşturma" || fail "klasör oluşturma"
[ "$(kod "${A[@]}" -F "dosya=@$GECICI/buyuk.bin" "$BASE/api/yukle?yol=klasor1")" = "200" ] && ok "alt klasöre yükleme" || fail "alt klasöre yükleme"
curl -s "${A[@]}" "$BASE/api/dosyalar?yol=klasor1" | grep -q '"buyuk.bin"' && ok "alt klasör listesi" || fail "alt klasör listesi"

[ "$(kod "${A[@]}" "$BASE/api/dosyalar?yol=..")" = "400" ] && ok "klasör dışına çıkış engelli" || fail "klasör dışına çıkış engelli"
[ "$(kod "${A[@]}" "$BASE/api/indir?yol=../../../../etc/passwd")" = "400" ] && ok "passwd okuma engelli" || fail "passwd okuma engelli"
[ "$(kod "${A[@]}" -F "dosya=@$GECICI/buyuk.bin" "$BASE/api/yukle?yol=../")" = "400" ] && ok "dışarı yükleme engelli" || fail "dışarı yükleme engelli"

[ "$(kod "${A[@]}" -H 'Content-Type: application/json' -d '{"yol":""}' "$BASE/api/sil")" = "400" ] && ok "kök silme engelli" || fail "kök silme engelli"
[ "$(kod "${A[@]}" -H 'Content-Type: application/json' -d '{"yol":"klasor1"}' "$BASE/api/sil")" = "200" ] && ok "klasör silme" || fail "klasör silme"
[ "$(kod "${A[@]}" -H 'Content-Type: application/json' -d '{"yol":"buyuk.bin"}' "$BASE/api/sil")" = "200" ] && ok "dosya silme" || fail "dosya silme"
curl -s "${A[@]}" "$BASE/api/dosyalar?yol=" | grep -q '"buyuk.bin"' && fail "silinen dosya hâlâ listede" || ok "silinen dosya listede yok"

# Kasa klasörü bu makinede oluşturulur; sunucu başka cihazdaysa (emülatör) bu bölüm atlanır, orada emulator_test.sh kendisi dener.
if [ "${KASA_YEREL:-0}" = 1 ]; then
echo "-- Projeler (Beyin kasasındaki proje kartları)"
KASA="$GECICI/kasa"; mkdir -p "$KASA/P/Lan" "$KASA/.cop"
printf -- '---\ntur: proje-karti\nad: "LanBeam"\nplatform: "Android + Windows"\ndurum: yayında\nindir: https://ornek.example/r\nnot: "[[LanBeam]]"\n---\n# Kart\n' > "$KASA/P/Lan/LanBeam-Kart.md"
printf '# LanBeam ayrinti\n[[Claudesuz-Rehber]]\n' > "$KASA/P/Lan/LanBeam.md"
printf -- '---\ntur: proje-karti\nad: Silinmis\n---\n' > "$KASA/.cop/Eski-Kart.md"
printf '# Rehber metni\n' > "$KASA/P/Claudesuz-Rehber.md"
[ "$(kod "${A[@]}" -H 'Content-Type: application/json' -d "{\"aktif\":false,\"kok\":\"$KASA\"}" "$BASE/api/beyin")" = "200" ] && ok "kasa klasörü ayarlandı" || fail "kasa klasörü ayarı"
PJ="$(curl -s "${A[@]}" "$BASE/api/projeler")"
grep -q '"ad":"LanBeam"' <<< "$PJ" && grep -q '"not_yol":"P/Lan/LanBeam.md"' <<< "$PJ" && grep -q '"rehber_yol":"P/Claudesuz-Rehber.md"' <<< "$PJ" && ok "proje kartı listelendi" || fail "proje kartı listesi: $PJ"
grep -q 'Silinmis' <<< "$PJ" && fail "çöpteki kart listelendi" || ok "gizli klasördeki kart yok"
curl -s "${A[@]}" "$BASE/api/projeler/not?yol=P/Lan/LanBeam-Kart.md" | grep -q '# Kart' && ok "kart notu okundu" || fail "kart notu"
curl -s "${A[@]}" "$BASE/api/projeler/not?ad=claudesuz-rehber" | grep -q 'Rehber metni' && ok "[[bağlantı]] adıyla not bulundu" || fail "adla not"
[ "$(kod "${A[@]}" "$BASE/api/projeler/not?yol=../../../../etc/passwd.md")" = "400" ] && ok "kasa dışı not engelli" || fail "kasa dışı not"
[ "$(kod "${A[@]}" "$BASE/api/projeler/not?yol=.cop/Eski-Kart.md")" = "400" ] && ok "gizli klasör notu engelli" || fail "gizli klasör notu"
[ "$(kod "$BASE/api/projeler")" = "401" ] && ok "girişsiz projeler 401" || fail "girişsiz projeler"
fi

RAPOR="$(curl -s "${A[@]}" "$BASE/api/hata-raporu")"
grep -q "HATA RAPORU" <<< "$RAPOR" && ok "hata raporu" || fail "hata raporu"
curl -s "${A[@]}" "$BASE/api/gunluk" | grep -q "Yüklendi" && ok "günlük kayıtları" || fail "günlük kayıtları"

echo "== Sonuç: $GECTI geçti, $KALDI kaldı"
[ "$KALDI" -eq 0 ]
