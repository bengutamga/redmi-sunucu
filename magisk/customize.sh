#!/system/bin/sh
# Magisk kurulum betiği
# Dil: panelde seçilen (dil.txt) ya da telefonun dili; Türkçe değilse İngilizce.
DIL=$(cat /data/adb/redmi-sunucu/dil.txt 2>/dev/null)
case "$DIL" in
  tr|en) ;;
  *) case "$(getprop persist.sys.locale)$(getprop ro.product.locale)" in tr*) DIL=tr ;; *) DIL=en ;; esac ;;
esac
yaz() { if [ "$DIL" = tr ]; then ui_print "$1"; else ui_print "$2"; fi; }
if [ "$ARCH" != "arm64" ]; then
  if [ "$DIL" = tr ]; then abort "! Bu modül sadece arm64 telefonlar içindir (bu cihaz: $ARCH)"; else abort "! This module is for arm64 phones only (this device: $ARCH)"; fi
fi
set_perm "$MODPATH/redmi-sunucu" 0 0 0755
set_perm "$MODPATH/service.sh" 0 0 0755
for f in tailscaled tailscale aria2c telegram-bot-api syncthing 7zz rclone video/ld-musl video/qjs video/ffmpeg video/python/bin/python; do
  [ -f "$MODPATH/$f" ] && set_perm "$MODPATH/$f" 0 0 0755
done
mkdir -p /data/adb/redmi-sunucu
chmod 700 /data/adb/redmi-sunucu
# Güncellemeyi geri alma: çalışan sürümü yedekle; yeni sürüm sağlam açılmazsa service.sh bunu geri koyar.
VERI=/data/adb/redmi-sunucu
ESKI=/data/adb/modules/redmi-sunucu
if [ -f "$ESKI/redmi-sunucu" ] && [ -f "$ESKI/module.prop" ]; then
  YENI_S=$(grep '^version=' "$MODPATH/module.prop" | cut -d= -f2)
  ESKI_S=$(grep '^version=' "$ESKI/module.prop" | cut -d= -f2)
  if [ -n "$YENI_S" ] && [ "$YENI_S" != "$ESKI_S" ]; then
    # Çalışan sürüm henüz onaylanmamış bir denemeyse eski yedek korunur.
    if [ "$(cat "$VERI/deneme-surum" 2>/dev/null)" != "$ESKI_S" ] || [ ! -f "$VERI/onceki-modul/redmi-sunucu" ]; then
      rm -rf "$VERI/onceki-modul"
      cp -a "$ESKI" "$VERI/onceki-modul" || rm -rf "$VERI/onceki-modul"
    fi
    if [ -f "$VERI/onceki-modul/redmi-sunucu" ]; then
      echo "$YENI_S" > "$VERI/deneme-surum"
      yaz "- Yedek: $ESKI_S. Yeni sürüm 10 dakikada sağlam açılmazsa geri dönülür." "- Backup: $ESKI_S. If the new version does not start properly within 10 minutes, it rolls back."
    fi
  fi
fi
yaz "- Redmi Sunucu kuruldu." "- Redmi Sunucu installed."
yaz "- Ayarlar: /data/adb/redmi-sunucu/ayar.toml" "- Settings: /data/adb/redmi-sunucu/ayar.toml"
yaz "- Telefonu yeniden başlatın. Panel: http://TELEFON_IP:8080" "- Restart the phone. Panel: http://PHONE_IP:8080"
yaz "- Şifre: su -c /data/adb/modules/redmi-sunucu/redmi-sunucu sifre" "- Password: su -c /data/adb/modules/redmi-sunucu/redmi-sunucu sifre"
