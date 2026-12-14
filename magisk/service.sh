#!/system/bin/sh
# Açılışta Magisk tarafından root olarak çalıştırılır.
MODDIR=${0%/*}
VERI=/data/adb/redmi-sunucu
mkdir -p "$VERI"

# Açılışın bitmesini bekle
until [ "$(getprop sys.boot_completed)" = "1" ]; do sleep 5; done
# Dahili depolamanın hazır olmasını bekle (en fazla 2 dakika)
i=0
while [ ! -d /sdcard/Android ] && [ $i -lt 24 ]; do sleep 5; i=$((i+1)); done

# Sunucu ayarları (istenmezse $VERI/ayar-yok-<ad> dosyası oluşturulabilir):
# - Uyku kilidi: ekran kapalıyken işlemci uyuyup sunucu donmasın
[ -f "$VERI/ayar-yok-uyku-kilidi" ] || echo redmi-sunucu > /sys/power/wake_lock 2>/dev/null
# - Doze kapalı: Android ekran kapalıyken ağı kısmasın
[ -f "$VERI/ayar-yok-doze" ] || dumpsys deviceidle disable >/dev/null 2>&1
# - Kablosuz ADB: her açılışta 5555 portunda açık olsun (kablo gerekmesin)
if [ ! -f "$VERI/ayar-yok-kablosuz-adb" ] && [ "$(getprop service.adb.tcp.port)" != "5555" ]; then
  setprop service.adb.tcp.port 5555
  stop adbd; start adbd
fi

# Güncellemeyi geri alma: customize.sh yeni sürümü kurarken çalışan sürümü $VERI/onceki-modul'e
# yedekleyip deneme-surum yazar. Yeni sürüm 2 dakika sağlam çalışınca kendisi deneme-tamam yazar.
# 10 dakikada yazılmazsa eski sürüm geri konur ve telefon yeniden başlatılır (bir kez).
if [ -f "$VERI/deneme-surum" ] && [ -f "$VERI/onceki-modul/redmi-sunucu" ]; then
  rm -f "$VERI/deneme-tamam"
  (
    i=0
    while [ $i -lt 60 ] && [ ! -f "$VERI/deneme-tamam" ]; do sleep 10; i=$((i+1)); done
    if [ -f "$VERI/deneme-tamam" ]; then
      rm -f "$VERI/deneme-surum" "$VERI/deneme-tamam"
      rm -rf "$VERI/bozuk-modul"
    else
      YENI=$(cat "$VERI/deneme-surum")
      ESKI=$(grep '^version=' "$VERI/onceki-modul/module.prop" | cut -d= -f2)
      rm -f "$VERI/deneme-surum"
      rm -rf "$VERI/geri-modul" "$VERI/bozuk-modul"
      if cp -a "$VERI/onceki-modul" "$VERI/geri-modul" && mv "$MODDIR" "$VERI/bozuk-modul" && mv "$VERI/geri-modul" "$MODDIR"; then
        echo "$YENI|$ESKI|$(date +%s)" > "$VERI/geri-alindi"
        echo "--- $(date) $YENI 10 dk içinde sağlam açılmadı, $ESKI geri kondu" >> "$VERI/cikti.txt"
        sync; sleep 2; reboot
      else
        echo "--- $(date) geri alma başarısız" >> "$VERI/cikti.txt"
      fi
    fi
  ) &
fi

(
  while true; do
    # Çıktı dosyası büyümesin
    if [ -f "$VERI/cikti.txt" ] && [ "$(wc -c < "$VERI/cikti.txt")" -gt 1048576 ]; then
      mv -f "$VERI/cikti.txt" "$VERI/cikti.eski.txt"
    fi
    echo "--- $(date) başlatılıyor" >> "$VERI/cikti.txt"
    "$MODDIR/redmi-sunucu" calistir --ayar "$VERI/ayar.toml" >> "$VERI/cikti.txt" 2>&1 &
    P=$!
    # Düşük bellekte Android'in öldürmemesi için
    echo -1000 > /proc/$P/oom_score_adj 2>/dev/null
    wait $P
    echo "--- $(date) durdu (kod $?), 5 sn sonra yeniden" >> "$VERI/cikti.txt"
    sleep 5
  done
) &
